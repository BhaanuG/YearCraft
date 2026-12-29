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
    headers.insert(
        "content-security-policy",
        HeaderValue::from_static(
            "default-src 'self'; \
             script-src 'self' 'wasm-unsafe-eval'; \
             style-src 'self' 'unsafe-inline' https://fonts.googleapis.com; \
             font-src 'self' https://fonts.gstatic.com; \
             img-src 'self' https: data:; \
             connect-src 'self'; \
             frame-ancestors 'none'; \
             base-uri 'self'; \
             form-action 'self'",
        ),
    );

    res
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
            let allowed = std::env::var("CORS_ALLOWED_ORIGINS")
                .unwrap_or_else(|_| "http://127.0.0.1:3000,http://localhost:3000".to_string());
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
        assert_eq!(
            bad_res.headers().get("x-frame-options").unwrap(),
            "DENY"
        );
        assert_eq!(
            bad_res.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert!(bad_res.headers().get("content-security-policy").is_some());

        // 2. Allowed origin passes until rate limit triggers 429
        for expected in [StatusCode::OK, StatusCode::OK, StatusCode::TOO_MANY_REQUESTS] {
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
