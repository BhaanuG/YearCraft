//! Synchronous preferences for the existing controls, flushed in one encrypted batch per event.
use crate::{
    api,
    vault_store::{self, VaultContext},
    AuthState,
};
use leptos::prelude::*;
use std::{cell::RefCell, collections::BTreeMap};
type Values = BTreeMap<String, String>;
struct Cache {
    stamp: u32,
    auth: AuthState,
    saved: Values,
    current: Values,
    pending: bool,
}
thread_local! {static STATE:RefCell<Option<Cache>>=const{RefCell::new(None)};}
pub fn clear() {
    STATE.with(|s| *s.borrow_mut() = None);
}
pub async fn load(auth: AuthState, vault: VaultContext, stamp: u32) -> Result<(), String> {
    let values: Values = api::get_json("/api/local/companion").await?;
    if !vault.current(stamp) {
        return Err("Vault locked".into());
    }
    STATE.with(|s| {
        *s.borrow_mut() = Some(Cache {
            stamp,
            auth,
            current: values.clone(),
            saved: values,
            pending: false,
        })
    });
    Ok(())
}
pub struct Store(Option<web_sys::Storage>);
pub fn storage() -> Option<Store> {
    if api::local_mode() {
        Some(Store(None))
    } else {
        Some(Store(Some(web_sys::window()?.local_storage().ok()??)))
    }
}
impl Store {
    pub fn get_item(&self, key: &str) -> Result<Option<String>, wasm_bindgen::JsValue> {
        if let Some(s) = &self.0 {
            return s.get_item(key);
        }
        let stamp = vault_store::epoch();
        Ok(STATE.with(|s| {
            s.borrow()
                .as_ref()
                .filter(|c| c.stamp == stamp)?
                .current
                .get(key)
                .cloned()
        }))
    }
    pub fn set_item(&self, key: &str, v: &str) -> Result<(), wasm_bindgen::JsValue> {
        if let Some(s) = &self.0 {
            return s.set_item(key, v);
        }
        update(key, Some(v))
    }
    pub fn remove_item(&self, key: &str) -> Result<(), wasm_bindgen::JsValue> {
        if let Some(s) = &self.0 {
            return s.remove_item(key);
        }
        update(key, None)
    }
}
fn update(key: &str, value: Option<&str>) -> Result<(), wasm_bindgen::JsValue> {
    let stamp = vault_store::epoch();
    STATE.with(|state| {
        let mut slot = state.borrow_mut();
        let cache = slot
            .as_mut()
            .filter(|v| v.stamp == stamp)
            .ok_or("Vault locked")?;
        if let Some(v) = value {
            cache.current.insert(key.into(), v.into());
        } else {
            cache.current.remove(key);
        }
        if !cache.pending {
            cache.pending = true;
            api::spawn(flush(stamp));
        }
        Ok(())
    })
}
async fn flush(stamp: u32) {
    while vault_store::epoch() == stamp {
        let Some((before, after)) = STATE.with(|s| {
            let mut slot = s.borrow_mut();
            let cache = slot.as_mut().filter(|c| c.stamp == stamp)?;
            if cache.saved == cache.current {
                cache.pending = false;
                return None;
            }
            Some((cache.saved.clone(), cache.current.clone()))
        }) else {
            return;
        };
        let result = api::send_json::<_, serde_json::Value>(
            "PUT",
            "/api/local/companion",
            &(&before, &after),
        )
        .await;
        let failed = result.is_err();
        STATE.with(|s| {
            if let Some(cache) = s.borrow_mut().as_mut().filter(|c| c.stamp == stamp) {
                if let Err(error) = result {
                    cache.pending = false;
                    cache
                        .auth
                        .show_toast(format!("Companion settings not saved. {error}"));
                } else {
                    cache.saved = after;
                }
            }
        });
        if failed {
            return;
        }
    }
}
