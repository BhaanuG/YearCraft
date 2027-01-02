//! Lightweight typed HTTP API client for WASM hydration with same-origin HttpOnly cookies.

use serde::{de::DeserializeOwned, Serialize};

pub fn local_mode() -> bool {
    #[cfg(feature = "hydrate")]
    return web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.query_selector("meta[name=yc-storage]").ok().flatten())
        .and_then(|m| m.get_attribute("content"))
        .as_deref()
        != Some("server");
    #[cfg(not(feature = "hydrate"))]
    false
}

#[cfg(feature = "hydrate")]
pub fn offline_owner() -> Option<uuid::Uuid> {
    web_sys::window()?
        .document()?
        .document_element()?
        .get_attribute("data-offline-vault")?
        .parse()
        .ok()
}
#[cfg(feature = "hydrate")]
fn personal(url: &str) -> bool {
    offline_owner().is_some()
        || (local_mode() && !url.starts_with("/api/auth/") && url != "/api/account")
}

#[cfg(feature = "hydrate")]
use gloo_net::http::{Method, RequestBuilder};
#[cfg(feature = "hydrate")]
use web_sys::RequestCredentials;

#[cfg(feature = "hydrate")]
async fn extract_error(resp: gloo_net::http::Response) -> String {
    let status = resp.status();
    if let Ok(json) = resp.json::<serde_json::Value>().await {
        if let Some(msg) = json.get("error").and_then(|v| v.as_str()) {
            return msg.to_string();
        }
    }
    if status == 401 {
        "Please sign in to save your data.".to_string()
    } else {
        format!("Request failed (HTTP {status})")
    }
}

#[cfg(feature = "hydrate")]
pub async fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    if personal(url) {
        return crate::vault_store::execute("GET", url, serde_json::Value::Null).await;
    }
    let read = || {
        RequestBuilder::new(url)
            .method(Method::GET)
            .credentials(RequestCredentials::SameOrigin)
            .send()
    };
    let mut resp = read().await.map_err(|e| format!("Network error: {e}"))?;
    // A concurrent publication can outlast the server's bounded wait after undo.
    if url == "/api/intelligence/recommendations" && resp.status() == 503 && !personal(url) {
        resp = read().await.map_err(|e| format!("Network error: {e}"))?;
    }
    if !resp.ok() {
        return Err(extract_error(resp).await);
    }
    resp.json::<T>()
        .await
        .map_err(|e| format!("Invalid response: {e}"))
}

#[cfg(not(feature = "hydrate"))]
pub async fn get_json<T: DeserializeOwned>(_url: &str) -> Result<T, String> {
    Err("Client-only call".into())
}

#[cfg(feature = "hydrate")]
pub async fn send_json<B: Serialize, T: DeserializeOwned>(
    method: &str,
    url: &str,
    body: &B,
) -> Result<T, String> {
    if personal(url) {
        return crate::vault_store::execute(
            method,
            url,
            serde_json::to_value(body).map_err(|_| "Invalid local request")?,
        )
        .await;
    }
    let m = match method {
        "POST" => Method::POST,
        "PUT" => Method::PUT,
        "PATCH" => Method::PATCH,
        _ => Method::POST,
    };
    let req = RequestBuilder::new(url)
        .method(m)
        .credentials(RequestCredentials::SameOrigin)
        .header("content-type", "application/json")
        .json(body)
        .map_err(|e| format!("Serialize error: {e}"))?;
    let resp = req
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;
    if !resp.ok() {
        return Err(extract_error(resp).await);
    }
    resp.json::<T>()
        .await
        .map_err(|e| format!("Invalid response: {e}"))
}

#[cfg(not(feature = "hydrate"))]
pub async fn send_json<B: Serialize, T: DeserializeOwned>(
    _method: &str,
    _url: &str,
    _body: &B,
) -> Result<T, String> {
    Err("Client-only call".into())
}

#[cfg(feature = "hydrate")]
pub async fn send_empty(method: &str, url: &str) -> Result<(), String> {
    if personal(url) {
        return crate::vault_store::execute(method, url, serde_json::Value::Null).await;
    }
    let m = match method {
        "DELETE" => Method::DELETE,
        "POST" => Method::POST,
        _ => Method::DELETE,
    };
    let resp = RequestBuilder::new(url)
        .method(m)
        .credentials(RequestCredentials::SameOrigin)
        .send()
        .await
        .map_err(|e| format!("Network error: {e}"))?;
    if !resp.ok() {
        return Err(extract_error(resp).await);
    }
    Ok(())
}

#[cfg(not(feature = "hydrate"))]
pub async fn send_empty(_method: &str, _url: &str) -> Result<(), String> {
    Err("Client-only call".into())
}

/// Apply theme mode (`light` / `dark`), curated accent color, and reduced-motion on `<html>`.
#[cfg(feature = "hydrate")]
pub fn apply_theme_to_dom(theme_mode: &str, color_1: &str, _color_2: &str, reduced_motion: bool) {
    use wasm_bindgen::JsCast;
    let Some(window) = web_sys::window() else {
        return;
    };
    let Some(doc) = window.document() else {
        return;
    };
    let Some(root) = doc.document_element() else {
        return;
    };
    let _ = root.set_attribute("data-theme", theme_mode);
    let _ = root.set_attribute(
        "data-reduced-motion",
        if reduced_motion { "true" } else { "false" },
    );
    if let Ok(html_el) = root.dyn_into::<web_sys::HtmlElement>() {
        let style = html_el.style();
        // Map legacy pastel hex values cleanly to the refined botanical default accent.
        let lower = color_1.to_ascii_lowercase();
        let accent = match lower.as_str() {
            "#e0c3fc" | "#ffecd2" | "#d4fc79" | "#a1c4fd" | "#fbc2eb" => {
                if theme_mode == "dark" {
                    "#6da588"
                } else {
                    "#2d5a43"
                }
            }
            other => other,
        };
        let _ = style.set_property("--yc-accent", accent);
        let _ = style.set_property("--yc-accent-hover", accent);
        let _ = style.set_property(
            "--yc-accent-soft",
            &format!("color-mix(in srgb, {accent} 13%, transparent)"),
        );
    }
}

#[cfg(not(feature = "hydrate"))]
pub fn apply_theme_to_dom(
    _theme_mode: &str,
    _color_1: &str,
    _color_2: &str,
    _reduced_motion: bool,
) {
}

/// Spawn an async browser task on the WASM executor (no-op on SSR).
#[cfg(feature = "hydrate")]
pub fn spawn<F>(fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

#[cfg(not(feature = "hydrate"))]
pub fn spawn<F>(_fut: F)
where
    F: std::future::Future<Output = ()> + 'static,
{
}
