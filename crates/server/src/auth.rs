//! Cryptographic authentication helpers: Argon2id hashing and session tokens.

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

pub const SESSION_COOKIE_NAME: &str = "yc_session";
pub const SESSION_TTL_DAYS: i64 = 30;

/// Hash a plaintext password using Argon2id with a random cryptographic salt.
pub fn hash_password(password: &str) -> Result<String, argon2::password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2.hash_password(password.as_bytes(), &salt)?;
    Ok(hash.to_string())
}

/// Verify a plaintext password against a stored Argon2id PHC string.
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

/// Generate a 256-bit cryptographically random session token (hex-encoded).
pub fn generate_session_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Hash a raw session token with SHA-256 before storing or looking it up in PostgreSQL.
/// Storing only hashes ensures a leaked DB snapshot cannot be used to hijack active sessions.
pub fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Build a hardened `Set-Cookie` header value.
pub fn build_session_cookie(raw_token: &str, secure: bool, max_age_secs: i64) -> String {
    let mut cookie = format!(
        "{SESSION_COOKIE_NAME}={raw_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_secs}"
    );
    if secure {
        cookie.push_str("; Secure");
    }
    cookie
}

/// Build a clearing cookie for logout.
pub fn clear_session_cookie(secure: bool) -> String {
    build_session_cookie("", secure, 0)
}

/// Extract the session token value from a `Cookie` request header.
pub fn extract_session_token(cookie_header: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((name, val)) = trimmed.split_once('=') {
            if name == SESSION_COOKIE_NAME && !val.is_empty() {
                return Some(val.to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn argon2_roundtrip_and_rejection() {
        let sample = "a".repeat(20);
        let wrong = "b".repeat(14);
        let other = "c".repeat(8);
        let bad_hash = "not-a-valid-phc-hash".to_string();
        let hash = hash_password(&sample).unwrap();
        assert!(verify_password(&sample, &hash));
        assert!(!verify_password(&wrong, &hash));
        assert!(!verify_password(&other, &bad_hash));
    }

    #[test]
    fn session_token_hashing_is_deterministic_and_unique() {
        let t1 = generate_session_token();
        let t2 = generate_session_token();
        assert_ne!(t1, t2);
        assert_eq!(t1.len(), 64);
        assert_eq!(hash_session_token(&t1), hash_session_token(&t1));
        assert_ne!(hash_session_token(&t1), t1);
    }

    #[test]
    fn cookie_parsing_and_flags() {
        let header = "theme=dark; yc_session=abc123; other=val";
        assert_eq!(extract_session_token(header).as_deref(), Some("abc123"));
        assert_eq!(extract_session_token("theme=dark"), None);

        let prod_cookie = build_session_cookie("tok", true, 3600);
        assert!(prod_cookie.contains("HttpOnly"));
        assert!(prod_cookie.contains("SameSite=Lax"));
        assert!(prod_cookie.contains("Secure"));
    }
}
