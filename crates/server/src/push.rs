//! Standards-compliant VAPID Web Push delivery & persistent wellness scheduler.
//! - RFC 8291 HTTP-ECE payload encryption + RFC 8292 VAPID ES256 signing via `sad-web-push`.
//! - Strict SSRF protection on push endpoints (HTTPS only, blocks loopback/private/link-local/metadata hosts).
//! - Atomic PostgreSQL job claiming (`FOR UPDATE SKIP LOCKED`) with persistent `next_due_at`.
//! - Automatic cleanup of expired/revoked push subscriptions (`404` / `410`).
//! - Private keys are read strictly from `VAPID_PRIVATE_KEY` and are never logged or exposed.

use std::net::IpAddr;
use std::time::Duration;
use yearcraft_shared::wellness::select_next_wellness_prompt;

/// Expose only the base64url VAPID public key to authenticated browsers for `pushManager.subscribe`.
pub fn vapid_public_key() -> Option<String> {
    std::env::var("VAPID_PUBLIC_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn vapid_private_key() -> Option<String> {
    std::env::var("VAPID_PRIVATE_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn vapid_subject() -> String {
    std::env::var("VAPID_SUBJECT")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with("mailto:") || s.starts_with("https://"))
        .unwrap_or_else(|| "mailto:admin@yearcraft.local".to_string())
}

/// Validate a push endpoint URL against SSRF, plaintext HTTP, custom ports,
/// IPv4-mapped IPv6, loopback/private/metadata IPs, and unknown hosts.
pub fn validate_push_endpoint(raw: &str) -> Result<(), &'static str> {
    let parsed = url::Url::parse(raw.trim()).map_err(|_| "Invalid push endpoint URL.")?;
    if parsed.scheme() != "https" {
        return Err("Push endpoint must use HTTPS.");
    }
    if parsed.port().is_some_and(|p| p != 443) {
        return Err("Push endpoint must use standard HTTPS port 443.");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Push endpoint must not include credentials.");
    }
    let host = parsed
        .host_str()
        .ok_or("Push endpoint must include a host.")?
        .to_ascii_lowercase();

    // Reject literal IP addresses outright (including IPv4-mapped IPv6).
    let stripped = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = stripped.parse::<IpAddr>() {
        if is_disallowed_ip(ip) {
            return Err("Private or loopback IP push endpoints are not allowed.");
        }
        return Err("Raw IP push endpoints are not allowed.");
    }

    // Strict allowlist of standard Web Push service domains (eliminates DNS-rebinding SSRF).
    let allowed = host == "fcm.googleapis.com"
        || host == "android.googleapis.com"
        || host == "updates.push.services.mozilla.com"
        || host == "push.services.mozilla.com"
        || host.ends_with(".push.services.mozilla.com")
        || host.ends_with(".notify.windows.com")
        || host == "web.push.apple.com"
        || host.ends_with(".push.apple.com");
    if !allowed {
        return Err("Push endpoint host is not a recognized Web Push provider.");
    }
    Ok(())
}

fn is_disallowed_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let oct = v4.octets();
            let is_cgnat = oct[0] == 100 && (64..=127).contains(&oct[1]);
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || is_cgnat
        }
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_disallowed_ip(IpAddr::V4(mapped));
            }
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ((v6.segments()[0] & 0xfe00) == 0xfc00) // unique local fc00::/7
                || ((v6.segments()[0] & 0xffc0) == 0xfe80) // link-local fe80::/10
        }
    }
}

/// Dispatch one encrypted Web Push notification via `sad-web-push`.
/// Returns `Ok(true)` on delivery, `Ok(false)` if subscription is expired (`404`/`410`) and should be deleted.
pub async fn send_encrypted_push(
    endpoint: &str,
    p256dh: &str,
    auth: &str,
    payload_json: &str,
) -> Result<bool, String> {
    use sad_web_push::{
        ContentEncoding, HyperWebPushClient, SubscriptionInfo, VapidSignatureBuilder,
        WebPushClient, WebPushError, WebPushMessageBuilder,
    };

    validate_push_endpoint(endpoint).map_err(|e| e.to_string())?;
    let priv_key =
        vapid_private_key().ok_or_else(|| "VAPID_PRIVATE_KEY is not configured.".to_string())?;

    let sub = SubscriptionInfo::new(endpoint, p256dh, auth);
    let mut sig_builder = VapidSignatureBuilder::from_base64(&priv_key, &sub)
        .map_err(|_| "Invalid VAPID private key configuration.".to_string())?;
    sig_builder.add_claim("sub", vapid_subject());
    let sig = sig_builder
        .build()
        .map_err(|_| "Failed to sign VAPID JWT.".to_string())?;

    let mut msg_builder = WebPushMessageBuilder::new(&sub);
    msg_builder.set_payload(ContentEncoding::Aes128Gcm, payload_json.as_bytes());
    msg_builder.set_vapid_signature(sig);
    msg_builder.set_ttl(3600);
    let msg = msg_builder
        .build()
        .map_err(|_| "Failed to encrypt Web Push payload.".to_string())?;

    let client = HyperWebPushClient::new()
        .map_err(|_| "Failed to initialize Web Push client.".to_string())?;
    match client.send(msg).await {
        Ok(()) => Ok(true),
        Err(WebPushError::EndpointNotFound(_)) | Err(WebPushError::EndpointNotValid(_)) => {
            Ok(false)
        }
        Err(_) => Err("Push service rejected delivery.".to_string()),
    }
}

/// Spawn a durable, restart-safe background wellness push scheduler.
/// Uses PostgreSQL `next_due_at` + `FOR UPDATE SKIP LOCKED` so reminders never duplicate.
pub fn spawn_wellness_scheduler(pool: sqlx::PgPool) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(Duration::from_secs(30));
        loop {
            ticker.tick().await;
            if vapid_private_key().is_none() || vapid_public_key().is_none() {
                continue;
            }
            let _ = process_due_reminders(&pool).await;
        }
    });
}

async fn process_due_reminders(pool: &sqlx::PgPool) -> Result<(), sqlx::Error> {
    use sqlx::Row;

    let mut tx = pool.begin().await?;
    let due_rows = sqlx::query(
        r#"
        SELECT user_id, interval_minutes, rotation_index
        FROM wellness_prefs
        WHERE enabled = TRUE
          AND next_due_at <= NOW()
          AND (muted_until_unix IS NULL OR muted_until_unix <= EXTRACT(EPOCH FROM NOW())::BIGINT)
        ORDER BY next_due_at ASC
        LIMIT 25
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .fetch_all(&mut *tx)
    .await?;

    let mut claimed = Vec::new();
    for r in due_rows {
        let uid: uuid::Uuid = r.get("user_id");
        let interval_mins: i32 = r.get("interval_minutes");
        let rot: i32 = r.get("rotation_index");
        let safe_interval = interval_mins.clamp(5, 240);
        sqlx::query(
            r#"
            UPDATE wellness_prefs
            SET next_due_at = NOW() + make_interval(mins => $2),
                last_dispatched_at = NOW(),
                rotation_index = rotation_index + 1,
                updated_at = NOW()
            WHERE user_id = $1
            "#,
        )
        .bind(uid)
        .bind(safe_interval)
        .execute(&mut *tx)
        .await?;
        claimed.push((uid, rot as usize));
    }
    tx.commit().await?;

    let now_unix = chrono::Utc::now().timestamp();
    let today = chrono::Utc::now().date_naive();
    let local_hour = chrono::Local::now()
        .format("%H")
        .to_string()
        .parse::<u8>()
        .unwrap_or(12);

    for (uid, rotation) in claimed {
        let Ok(prefs) = yearcraft_db::get_wellness_prefs(pool, uid).await else {
            continue;
        };
        let Ok(targets) = yearcraft_db::get_personal_targets(pool, uid).await else {
            continue;
        };
        let water_today = yearcraft_db::get_health_log(pool, uid, today)
            .await
            .ok()
            .flatten()
            .map(|h| h.water_glasses)
            .unwrap_or(0);

        let Some(prompt) = select_next_wellness_prompt(
            local_hour,
            now_unix,
            rotation,
            &prefs,
            water_today,
            targets.water_target_glasses,
        ) else {
            continue;
        };

        let subs = sqlx::query(
            "SELECT endpoint, p256dh, auth_secret FROM push_subscriptions WHERE user_id = $1",
        )
        .bind(uid)
        .fetch_all(pool)
        .await?;

        if subs.is_empty() {
            continue;
        }

        // Generic privacy-safe payload (no sensitive health values in push body).
        let payload = serde_json::json!({
            "title": format!("Year Craft · {}", prompt.kind.label()),
            "body": prompt.message,
            "url": "/Health"
        })
        .to_string();

        for sub in subs {
            let endpoint: String = sub.get("endpoint");
            let p256dh: String = sub.get("p256dh");
            let auth: String = sub.get("auth_secret");
            match send_encrypted_push(&endpoint, &p256dh, &auth, &payload).await {
                Ok(true) => {}
                Ok(false) => {
                    // Subscription expired/unsubscribed — clean up automatically.
                    let _ = yearcraft_db::delete_push_subscription(pool, uid, &endpoint).await;
                }
                Err(_) => {
                    tracing::warn!("Web Push delivery failed for a subscription");
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssrf_guard_blocks_unsafe_push_endpoints() {
        assert!(validate_push_endpoint("http://fcm.googleapis.com/fcm/send/abc").is_err());
        assert!(validate_push_endpoint("https://fcm.googleapis.com:8443/fcm/send/abc").is_err());
        assert!(validate_push_endpoint("https://localhost/push").is_err());
        assert!(validate_push_endpoint("https://127.0.0.1/push").is_err());
        assert!(validate_push_endpoint("https://10.0.0.5/push").is_err());
        assert!(validate_push_endpoint("https://192.168.1.10/push").is_err());
        assert!(validate_push_endpoint("https://169.254.169.254/latest/meta-data").is_err());
        assert!(validate_push_endpoint("https://[::1]/push").is_err());
        assert!(validate_push_endpoint("https://[::ffff:127.0.0.1]/push").is_err());
        assert!(validate_push_endpoint("https://[::ffff:169.254.169.254]/push").is_err());
        assert!(validate_push_endpoint("https://evil.example.com/push").is_err());
        assert!(validate_push_endpoint("https://user:pass@fcm.googleapis.com/send").is_err());
        assert!(validate_push_endpoint("https://fcm.googleapis.com/fcm/send/test-id").is_ok());
        assert!(validate_push_endpoint("https://wns2-bl2p.notify.windows.com/w/?token=x").is_ok());
        assert!(validate_push_endpoint("https://web.push.apple.com/token").is_ok());
        assert!(
            validate_push_endpoint("https://updates.push.services.mozilla.com/wpush/v2/abc")
                .is_ok()
        );
    }
}
