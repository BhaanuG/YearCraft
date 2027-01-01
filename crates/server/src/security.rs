//! HTTP security headers, CSRF Origin verification, and auth rate limiting.

use axum::{
    body::Body,
    http::{header, HeaderValue, Method, Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// Attach hardened security headers to every HTTP response.
pub async fn security_headers(req: Request<Body>, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();

    headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("x-frame-options", HeaderValue::from_static("DENY"));
    headers.insert(
        "referrer-policy",
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(
        "permissions-policy",
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    let policy = "default-src 'self'; \
             script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; \
             style-src 'self' 'unsafe-inline'; \
             font-src 'self'; \
             img-src 'self' https: data:; \
             connect-src 'self'; \
             frame-ancestors 'none'; \
             base-uri 'self'; \
             form-action 'self'";
    headers.insert(
        "content-security-policy",
        if auth_only_mode() {
            HeaderValue::from_str(
                &policy.replace("img-src 'self' https: data:", "img-src 'self' data:"),
            )
            .expect("static local policy")
        } else {
            HeaderValue::from_static(policy)
        },
    );

    res
}

pub fn production() -> bool {
    std::env::var("APP_ENV").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "production" | "prod" | "staging"
        )
    })
}

pub fn secure_origin(value: &str) -> bool {
    url::Url::parse(value)
        .is_ok_and(|u| u.scheme() == "https" && u.origin().ascii_serialization() == value)
}

#[test]
fn deployment_origins() {
    assert!(secure_origin("https://example.org"));
    for bad in [
        "",
        "http://example.org",
        "https://user@example.org",
        "https://example.org/path",
        "https://example.org?x=1",
        "null",
    ] {
        assert!(!secure_origin(bad));
    }
}

/// Constant-time byte comparison to prevent timing side-channels on access tokens.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Minimal zero-dependency RFC 4648 base64 decoder for HTTP Basic Auth headers.
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn val(b: u8) -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity((clean.len() / 4) * 3);
    for chunk in clean.chunks(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

/// Optional HTTP Basic Auth gate protecting private staging instances across ALL routes
/// (including `/api/auth/register` and static assets), except `/healthz` and `/readyz`.
/// Activated when `STAGING_ACCESS_TOKEN` is set to a non-empty value.
pub async fn private_staging_gate(req: Request<Body>, next: Next) -> Response {
    let expected = match std::env::var("STAGING_ACCESS_TOKEN") {
        Ok(v) if !v.trim().is_empty() => v,
        _ => return next.run(req).await,
    };

    let path = req.uri().path();
    if matches!(path, "/healthz" | "/readyz" | "/api/health") {
        return next.run(req).await;
    }

    if let Some(auth_hdr) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(encoded) = auth_hdr.strip_prefix("Basic ") {
            if let Some(decoded) = decode_base64(encoded.trim()) {
                if let Ok(pair) = std::str::from_utf8(&decoded) {
                    if let Some((_, password)) = pair.split_once(':') {
                        if ct_eq(password.as_bytes(), expected.trim().as_bytes()) {
                            return next.run(req).await;
                        }
                    }
                }
            }
        }
    }

    (
        StatusCode::UNAUTHORIZED,
        [(
            header::WWW_AUTHENTICATE,
            HeaderValue::from_static(r#"Basic realm="YearCraft Private Staging", charset="UTF-8""#),
        )],
        "Private staging environment — authentication required.",
    )
        .into_response()
}

#[test]
fn basic_auth_and_ct_eq_tests() {
    assert!(ct_eq(b"secret-token-123", b"secret-token-123"));
    assert!(!ct_eq(b"secret-token-123", b"secret-token-124"));
    assert!(!ct_eq(b"short", b"longer"));
    assert_eq!(decode_base64("dXNlcjpwYXNz"), Some(b"user:pass".to_vec()));
    assert_eq!(decode_base64("YWJjOjEyMw=="), Some(b"abc:123".to_vec()));
    assert!(decode_base64("bad!").is_none());
}

/// Check whether the server is running in local-first authentication-only mode (`AUTH_ONLY_MODE=true`).
pub fn auth_only_mode() -> bool {
    std::env::var("AUTH_ONLY_MODE")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"))
}

/// Returns true if the given request path is allowed when `AUTH_ONLY_MODE=true`.
pub fn is_allowed_in_auth_only(path: &str, method: &Method) -> bool {
    if !path.starts_with("/api/") {
        return true;
    }
    matches!(path, "/api/health")
        || path.starts_with("/api/auth/")
        || (path == "/api/account" && *method == Method::DELETE)
}

/// Middleware rejecting all personal-data `/api/*` endpoints in `AUTH_ONLY_MODE=true`
/// so personal records are never silently stored on the cloud backend.
pub async fn auth_only_gate(req: Request<Body>, next: Next) -> Response {
    if auth_only_mode() && !is_allowed_in_auth_only(req.uri().path(), req.method()) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({
                "error": "Personal records are stored locally in your encrypted vault. This server runs in authentication-only mode."
            })),
        )
            .into_response();
    }
    next.run(req).await
}

#[test]
fn auth_only_route_allowlist_blocks_personal_data() {
    assert!(is_allowed_in_auth_only("/api/auth/login", &Method::POST));
    assert!(is_allowed_in_auth_only("/api/auth/me", &Method::GET));
    assert!(is_allowed_in_auth_only("/api/account", &Method::DELETE));
    assert!(is_allowed_in_auth_only("/api/health", &Method::GET));
    assert!(is_allowed_in_auth_only("/Home.rs", &Method::GET));
    assert!(!is_allowed_in_auth_only("/api/tasks", &Method::POST));
    assert!(!is_allowed_in_auth_only(
        "/api/finances/transactions",
        &Method::POST
    ));
    assert!(!is_allowed_in_auth_only("/api/journal", &Method::PUT));
    assert!(!is_allowed_in_auth_only("/api/notes", &Method::PUT));
    assert!(!is_allowed_in_auth_only("/api/health-logs", &Method::PUT));
    assert!(!is_allowed_in_auth_only(
        "/api/intelligence/recommendations",
        &Method::GET
    ));
    assert!(!is_allowed_in_auth_only(
        "/api/account/export",
        &Method::GET
    ));
}

/// Check whether public registration is enabled (defaults to `true` unless explicitly set to `false`).
pub fn registration_enabled() -> bool {
    !std::env::var("REGISTRATION_ENABLED").is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "false" | "0" | "off"
        )
    })
}

/// Verify `Origin` header on state-changing `/api/*` requests to block cross-site request forgery.
pub async fn csrf_origin_check(req: Request<Body>, next: Next) -> Response {
    let is_mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );
    let is_api = req.uri().path().starts_with("/api/");

    if is_mutating && is_api {
        if let Some(origin) = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|v| v.to_str().ok())
        {
            let allowed = std::env::var("CORS_ALLOWED_ORIGINS").unwrap_or_else(|_| {
                if production() {
                    String::new()
                } else {
                    "http://127.0.0.1:3000,http://localhost:3000".to_string()
                }
            });
            let app_url = std::env::var("APP_URL").unwrap_or_default();

            if !is_origin_allowed(origin, &allowed, &app_url) {
                return (
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": "Cross-origin request rejected." })),
                )
                    .into_response();
            }
        }
    }

    next.run(req).await
}

pub fn is_origin_allowed(origin: &str, allowed_csv: &str, app_url: &str) -> bool {
    let normalized = origin.trim().trim_end_matches('/');
    if !app_url.trim().is_empty()
        && normalized.eq_ignore_ascii_case(app_url.trim().trim_end_matches('/'))
    {
        return true;
    }
    allowed_csv
        .split(',')
        .map(|s| s.trim().trim_end_matches('/'))
        .any(|a| !a.is_empty() && normalized.eq_ignore_ascii_case(a))
}

/// Simple in-memory fixed-window rate limiter keyed by client IP hint.
#[derive(Clone)]
pub struct RateLimiter {
    max_requests: u32,
    window: Duration,
    buckets: Arc<Mutex<HashMap<String, (u32, Instant)>>>,
}

impl RateLimiter {
    pub fn new(max_requests: u32, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            buckets: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn allow(&self, key: &str) -> bool {
        let now = Instant::now();
        let mut map = self.buckets.lock().expect("rate limiter mutex poisoned");
        let entry = map.entry(key.to_string()).or_insert((0, now));
        if now.duration_since(entry.1) >= self.window {
            *entry = (1, now);
            return true;
        }
        if entry.0 >= self.max_requests {
            return false;
        }
        entry.0 += 1;
        true
    }
}

pub async fn auth_rate_limit(
    axum::extract::State(limiter): axum::extract::State<RateLimiter>,
    req: Request<Body>,
    next: Next,
) -> Response {
    if req.uri().path().starts_with("/api/auth/") {
        let ip = req
            .headers()
            .get("x-forwarded-for")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .unwrap_or("local")
            .trim()
            .to_string();

        if !limiter.allow(&ip) {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                [("retry-after", "60")],
                Json(json!({ "error": "Too many authentication attempts. Please wait and try again." })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{middleware, routing::post, Router};
    use tower::ServiceExt;

    #[test]
    fn csrf_origin_validation() {
        let allowed = "http://localhost:3000, https://yearcraft.app";
        assert!(is_origin_allowed("https://yearcraft.app", allowed, ""));
        assert!(is_origin_allowed("http://localhost:3000/", allowed, ""));
        assert!(!is_origin_allowed("https://evil.example", allowed, ""));
    }

    #[test]
    fn rate_limiter_blocks_after_threshold() {
        let rl = RateLimiter::new(3, Duration::from_secs(60));
        assert!(rl.allow("1.2.3.4"));
        assert!(rl.allow("1.2.3.4"));
        assert!(rl.allow("1.2.3.4"));
        assert!(!rl.allow("1.2.3.4"));
        assert!(rl.allow("5.6.7.8"));
    }

    #[tokio::test]
    async fn middleware_sets_security_headers_and_blocks_evil_csrf_origin() {
        let limiter = RateLimiter::new(2, Duration::from_secs(60));
        let app = Router::new()
            .route("/api/auth/login", post(|| async { StatusCode::OK }))
            .layer(middleware::from_fn_with_state(limiter, auth_rate_limit))
            .layer(middleware::from_fn(csrf_origin_check))
            .layer(middleware::from_fn(security_headers));

        // 1. Cross-origin POST rejected with 403
        let bad_req = Request::builder()
            .method(Method::POST)
            .uri("/api/auth/login")
            .header(header::ORIGIN, "https://evil.example")
            .body(Body::empty())
            .unwrap();
        let bad_res = app.clone().oneshot(bad_req).await.unwrap();
        assert_eq!(bad_res.status(), StatusCode::FORBIDDEN);
        assert_eq!(bad_res.headers().get("x-frame-options").unwrap(), "DENY");
        assert_eq!(
            bad_res.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert!(bad_res.headers().get("content-security-policy").is_some());

        // 2. Allowed origin passes until rate limit triggers 429
        for expected in [
            StatusCode::OK,
            StatusCode::OK,
            StatusCode::TOO_MANY_REQUESTS,
        ] {
            let req = Request::builder()
                .method(Method::POST)
                .uri("/api/auth/login")
                .header(header::ORIGIN, "http://localhost:3000")
                .header("x-forwarded-for", "203.0.113.10")
                .body(Body::empty())
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(res.status(), expected);
        }
    }
}
