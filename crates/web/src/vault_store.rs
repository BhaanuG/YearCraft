//! Browser IndexedDB encrypted vault adapter (Phase 3b).
//!
//! - Uses strictly `yearcraft-shared::vault` (AES-256-GCM + Argon2id + AAD + dual key wrapping).
//! - Stores ONLY `VaultHeader` and `VaultEnvelope` (ciphertext, 96-bit nonce, authenticated metadata).
//! - NEVER persists plaintext personal records or raw DEKs.
//! - Uses transactional IndexedDB `readwrite` operations to prevent partial record updates.
//! - Uses `window.crypto.getRandomValues` for all CSPRNG randomness and fails closed on errors.
//! - Requests `navigator.storage.persist()` best-effort without assuming approval.
//! - Enforces `user_id` + `vault_id` isolation and wipes in-memory keys on lock / logout / switch.

use leptos::prelude::*;
#[cfg(feature = "hydrate")]
use serde::{de::DeserializeOwned, Serialize};
use uuid::Uuid;
#[cfg(feature = "hydrate")]
use yearcraft_shared::vault::{
    self, VaultBackup, VaultEnvelope, VaultKdfParams, DEK_LEN, NONCE_LEN, SALT_LEN,
};
use yearcraft_shared::vault::{VaultHeader, VaultKey};

#[cfg(feature = "hydrate")]
const DB_NAME: &str = "yearcraft-vault-v1";
#[cfg(feature = "hydrate")]
const DB_VERSION: u32 = 1;
#[cfg(feature = "hydrate")]
const STORE_HEADERS: &str = "headers";
#[cfg(feature = "hydrate")]
const STORE_RECORDS: &str = "records";

/// Key format for `records` store guaranteeing strict account + collection + record isolation.
pub fn record_storage_key(user_id: Uuid, collection: &str, record_id: &str) -> String {
    format!("{user_id}|{collection}|{record_id}")
}

/// Generate a human-readable high-entropy recovery key (64 hex chars = 256 bits).
#[cfg(feature = "hydrate")]
pub fn generate_recovery_key() -> Result<String, String> {
    let mut bytes = [0u8; 32];
    fill_random(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(feature = "hydrate")]
fn fill_random(buf: &mut [u8]) -> Result<(), String> {
    let crypto = web_sys::window()
        .ok_or("Window unavailable")?
        .crypto()
        .map_err(|_| "Web Crypto unavailable")?;
    crypto
        .get_random_values_with_u8_array(buf)
        .map(|_| ())
        .map_err(|_| "CSPRNG failed — aborting operation safely".into())
}

#[cfg(feature = "hydrate")]
pub async fn request_persistent_storage() -> bool {
    let Some(win) = web_sys::window() else {
        return false;
    };
    let manager = win.navigator().storage();
    let Ok(promise) = manager.persist() else {
        return false;
    };
    match wasm_bindgen_futures::JsFuture::from(promise).await {
        Ok(val) => val.as_bool().unwrap_or(false),
        Err(_) => false,
    }
}

#[cfg(feature = "hydrate")]
async fn open_db() -> Result<web_sys::IdbDatabase, String> {
    use wasm_bindgen::{closure::Closure, JsCast};
    let idb = web_sys::window()
        .ok_or("Window unavailable")?
        .indexed_db()
        .map_err(|_| "IndexedDB unavailable in this browser")?
        .ok_or("IndexedDB not supported")?;

    let req = idb
        .open_with_u32(DB_NAME, DB_VERSION)
        .map_err(|_| "Failed to open vault database")?;

    let req_upgrade = req.clone();
    let on_upgrade = Closure::once_into_js(move || {
        if let Ok(result) = req_upgrade.result() {
            if let Ok(db) = result.dyn_into::<web_sys::IdbDatabase>() {
                let names = db.object_store_names();
                if !names.contains(STORE_HEADERS) {
                    let _ = db.create_object_store(STORE_HEADERS);
                }
                if !names.contains(STORE_RECORDS) {
                    let _ = db.create_object_store(STORE_RECORDS);
                }
            }
        }
    });
    req.set_onupgradeneeded(Some(on_upgrade.unchecked_ref()));

    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let req_ok = req.clone();
        let reject_ok = reject.clone();
        let ok_cb = Closure::once_into_js(move || match req_ok.result() {
            Ok(v) => {
                let _ = resolve.call1(&wasm_bindgen::JsValue::NULL, &v);
            }
            Err(e) => {
                let _ = reject_ok.call1(&wasm_bindgen::JsValue::NULL, &e);
            }
        });
        let err_cb = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("IndexedDB open rejected"),
            );
        });
        req.set_onsuccess(Some(ok_cb.unchecked_ref()));
        req.set_onerror(Some(err_cb.unchecked_ref()));
    });

    let val = wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Could not open encrypted vault storage".to_string())?;
    val.dyn_into::<web_sys::IdbDatabase>()
        .map_err(|_| "Invalid IndexedDB handle".into())
}

#[cfg(feature = "hydrate")]
async fn idb_get_str(store_name: &str, key: &str) -> Result<Option<String>, String> {
    use wasm_bindgen::{closure::Closure, JsCast};
    let db = open_db().await?;
    let tx = db
        .transaction_with_str_and_mode(store_name, web_sys::IdbTransactionMode::Readonly)
        .map_err(|_| "Read transaction failed")?;
    let store = tx.object_store(store_name).map_err(|_| "Store missing")?;
    let req = store
        .get(&wasm_bindgen::JsValue::from_str(key))
        .map_err(|_| "Get request failed")?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let r = req.clone();
        let reject_ok = reject.clone();
        let ok = Closure::once_into_js(move || match r.result() {
            Ok(v) => {
                let _ = resolve.call1(&wasm_bindgen::JsValue::NULL, &v);
            }
            Err(e) => {
                let _ = reject_ok.call1(&wasm_bindgen::JsValue::NULL, &e);
            }
        });
        let err = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("IndexedDB read failed"),
            );
        });
        req.set_onsuccess(Some(ok.unchecked_ref()));
        req.set_onerror(Some(err.unchecked_ref()));
    });
    let val = wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Vault read failed".to_string())?;
    if val.is_undefined() || val.is_null() {
        Ok(None)
    } else {
        Ok(val.as_string())
    }
}

#[cfg(feature = "hydrate")]
async fn idb_put_str(store_name: &str, key: &str, value: &str) -> Result<(), String> {
    use wasm_bindgen::{closure::Closure, JsCast};
    let db = open_db().await?;
    let tx = db
        .transaction_with_str_and_mode(store_name, web_sys::IdbTransactionMode::Readwrite)
        .map_err(|_| "Write transaction failed")?;
    let store = tx.object_store(store_name).map_err(|_| "Store missing")?;
    let req = store
        .put_with_key(
            &wasm_bindgen::JsValue::from_str(value),
            &wasm_bindgen::JsValue::from_str(key),
        )
        .map_err(|_| "Storage quota exceeded or write rejected")?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let ok = Closure::once_into_js(move || {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        });
        let err = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("Write rejected (quota or storage error)"),
            );
        });
        req.set_onsuccess(Some(ok.unchecked_ref()));
        req.set_onerror(Some(err.unchecked_ref()));
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Encrypted write failed (existing data preserved)".to_string())?;
    Ok(())
}

#[cfg(feature = "hydrate")]
async fn idb_delete_key(store_name: &str, key: &str) -> Result<(), String> {
    use wasm_bindgen::{closure::Closure, JsCast};
    let db = open_db().await?;
    let tx = db
        .transaction_with_str_and_mode(store_name, web_sys::IdbTransactionMode::Readwrite)
        .map_err(|_| "Delete transaction failed")?;
    let store = tx.object_store(store_name).map_err(|_| "Store missing")?;
    let req = store
        .delete(&wasm_bindgen::JsValue::from_str(key))
        .map_err(|_| "Delete request failed")?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let ok = Closure::once_into_js(move || {
            let _ = resolve.call0(&wasm_bindgen::JsValue::NULL);
        });
        let err = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("Delete failed"),
            );
        });
        req.set_onsuccess(Some(ok.unchecked_ref()));
        req.set_onerror(Some(err.unchecked_ref()));
    });
    wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Delete failed".to_string())?;
    Ok(())
}

#[cfg(feature = "hydrate")]
async fn idb_all_keys(store_name: &str) -> Result<Vec<String>, String> {
    use wasm_bindgen::{closure::Closure, JsCast};
    let db = open_db().await?;
    let tx = db
        .transaction_with_str_and_mode(store_name, web_sys::IdbTransactionMode::Readonly)
        .map_err(|_| "Key scan failed")?;
    let store = tx.object_store(store_name).map_err(|_| "Store missing")?;
    let req = store.get_all_keys().map_err(|_| "getAllKeys failed")?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let r = req.clone();
        let reject_ok = reject.clone();
        let ok = Closure::once_into_js(move || match r.result() {
            Ok(v) => {
                let _ = resolve.call1(&wasm_bindgen::JsValue::NULL, &v);
            }
            Err(e) => {
                let _ = reject_ok.call1(&wasm_bindgen::JsValue::NULL, &e);
            }
        });
        let err = Closure::once_into_js(move || {
            let _ = reject.call1(
                &wasm_bindgen::JsValue::NULL,
                &wasm_bindgen::JsValue::from_str("Key scan rejected"),
            );
        });
        req.set_onsuccess(Some(ok.unchecked_ref()));
        req.set_onerror(Some(err.unchecked_ref()));
    });
    let val = wasm_bindgen_futures::JsFuture::from(promise)
        .await
        .map_err(|_| "Vault key scan failed".to_string())?;
    let arr = js_sys::Array::from(&val);
    Ok(arr.iter().filter_map(|v| v.as_string()).collect())
}

/// High-level encrypted vault operations (strictly local — zero network calls).
#[cfg(feature = "hydrate")]
pub async fn load_header(user_id: Uuid) -> Result<Option<VaultHeader>, String> {
    match idb_get_str(STORE_HEADERS, &user_id.to_string()).await? {
        Some(raw) => serde_json::from_str(&raw)
            .map(Some)
            .map_err(|_| "Vault header corrupted".into()),
        None => Ok(None),
    }
}

#[cfg(feature = "hydrate")]
pub async fn create_and_store_vault(
    user_id: Uuid,
    passphrase: &str,
) -> Result<(VaultHeader, VaultKey, String), String> {
    let recovery_key = generate_recovery_key()?;
    let mut dek = [0u8; DEK_LEN];
    let mut pw_salt = [0u8; SALT_LEN];
    let mut pw_nonce = [0u8; NONCE_LEN];
    let mut rec_salt = [0u8; SALT_LEN];
    let mut rec_nonce = [0u8; NONCE_LEN];
    fill_random(&mut dek)?;
    fill_random(&mut pw_salt)?;
    fill_random(&mut pw_nonce)?;
    fill_random(&mut rec_salt)?;
    fill_random(&mut rec_nonce)?;

    let (header, key) = vault::create_vault(
        user_id,
        passphrase.as_bytes(),
        recovery_key.as_bytes(),
        VaultKdfParams::recommended(),
        dek,
        pw_salt,
        pw_nonce,
        rec_salt,
        rec_nonce,
    )
    .map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&header).map_err(|_| "Serialization failed")?;
    idb_put_str(STORE_HEADERS, &user_id.to_string(), &json).await?;
    let _ = request_persistent_storage().await;
    Ok((header, key, recovery_key))
}

#[cfg(feature = "hydrate")]
pub async fn rotate_and_store_passphrase(
    header: &VaultHeader,
    dek: &VaultKey,
    new_passphrase: &str,
) -> Result<VaultHeader, String> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    fill_random(&mut salt)?;
    fill_random(&mut nonce)?;
    let updated = vault::rewrap_passphrase(header, dek, new_passphrase.as_bytes(), salt, nonce)
        .map_err(|e| e.to_string())?;
    let json = serde_json::to_string(&updated).map_err(|_| "Serialization failed")?;
    idb_put_str(STORE_HEADERS, &updated.user_id.to_string(), &json).await?;
    Ok(updated)
}

#[cfg(feature = "hydrate")]
pub async fn put_encrypted<T: Serialize>(
    header: &VaultHeader,
    dek: &VaultKey,
    collection: &str,
    record_id: &str,
    value: &T,
) -> Result<(), String> {
    let mut nonce = [0u8; NONCE_LEN];
    fill_random(&mut nonce)?;
    let bytes = serde_json::to_vec(value).map_err(|_| "Serialization failed")?;
    let env = vault::encrypt_record(dek, header, collection, record_id, nonce, &bytes)
        .map_err(|e| e.to_string())?;
    let encoded = serde_json::to_string(&env).map_err(|_| "Serialization failed")?;
    let key = record_storage_key(header.user_id, collection, record_id);
    idb_put_str(STORE_RECORDS, &key, &encoded).await
}

#[cfg(feature = "hydrate")]
pub async fn get_encrypted<T: DeserializeOwned>(
    header: &VaultHeader,
    dek: &VaultKey,
    collection: &str,
    record_id: &str,
) -> Result<Option<T>, String> {
    let key = record_storage_key(header.user_id, collection, record_id);
    let Some(raw) = idb_get_str(STORE_RECORDS, &key).await? else {
        return Ok(None);
    };
    let env: VaultEnvelope = serde_json::from_str(&raw).map_err(|_| "Corrupted record envelope")?;
    let plain = vault::decrypt_record(dek, header, &env).map_err(|e| e.to_string())?;
    serde_json::from_slice(&plain)
        .map(Some)
        .map_err(|_| "Corrupted record payload".into())
}

#[cfg(feature = "hydrate")]
pub async fn list_collection<T: DeserializeOwned>(
    header: &VaultHeader,
    dek: &VaultKey,
    collection: &str,
) -> Result<Vec<(String, T)>, String> {
    let prefix = format!("{}|{collection}|", header.user_id);
    let mut out = Vec::new();
    for key in idb_all_keys(STORE_RECORDS).await? {
        if let Some(rec_id) = key.strip_prefix(&prefix) {
            if let Some(item) = get_encrypted::<T>(header, dek, collection, rec_id).await? {
                out.push((rec_id.to_string(), item));
            }
        }
    }
    Ok(out)
}

#[cfg(feature = "hydrate")]
pub async fn export_user_backup(
    header: &VaultHeader,
    dek: &VaultKey,
) -> Result<VaultBackup, String> {
    let prefix = format!("{}|", header.user_id);
    let mut snapshot = serde_json::Map::new();
    for key in idb_all_keys(STORE_RECORDS).await? {
        if key.starts_with(&prefix) {
            if let Some(raw) = idb_get_str(STORE_RECORDS, &key).await? {
                snapshot.insert(key, serde_json::Value::String(raw));
            }
        }
    }
    let bytes = serde_json::to_vec(&snapshot).map_err(|_| "Backup serialization failed")?;
    let mut nonce = [0u8; NONCE_LEN];
    fill_random(&mut nonce)?;
    vault::export_backup(header, dek, nonce, &bytes).map_err(|e| e.to_string())
}

#[cfg(feature = "hydrate")]
pub async fn restore_user_backup(
    backup: &VaultBackup,
    passphrase: &str,
) -> Result<(VaultHeader, VaultKey, usize), String> {
    let (dek, plain) = vault::restore_backup_with_passphrase(backup, passphrase.as_bytes())
        .map_err(|e| e.to_string())?;
    let snapshot: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&plain).map_err(|_| "Corrupted backup snapshot")?;
    let header_json = serde_json::to_string(&backup.header).map_err(|_| "Serialization failed")?;
    idb_put_str(
        STORE_HEADERS,
        &backup.header.user_id.to_string(),
        &header_json,
    )
    .await?;
    let mut count = 0usize;
    for (k, v) in snapshot {
        if let Some(raw) = v.as_str() {
            idb_put_str(STORE_RECORDS, &k, raw).await?;
            count += 1;
        }
    }
    Ok((backup.header.clone(), dek, count))
}

#[cfg(feature = "hydrate")]
pub async fn wipe_user_vault(user_id: Uuid) -> Result<usize, String> {
    let prefix = format!("{user_id}|");
    let mut removed = 0usize;
    for key in idb_all_keys(STORE_RECORDS).await? {
        if key.starts_with(&prefix) {
            idb_delete_key(STORE_RECORDS, &key).await?;
            removed += 1;
        }
    }
    idb_delete_key(STORE_HEADERS, &user_id.to_string()).await?;
    Ok(removed)
}

/// Reactive in-memory vault session state (never persists unwrapped DEK!).
#[derive(Clone, Copy)]
pub struct VaultContext {
    pub unlocked: RwSignal<bool>,
    pub has_vault: RwSignal<bool>,
    pub active_user: RwSignal<Option<Uuid>>,
    pub header: StoredValue<Option<VaultHeader>, LocalStorage>,
    pub key: StoredValue<Option<VaultKey>, LocalStorage>,
}

impl VaultContext {
    pub fn new() -> Self {
        Self {
            unlocked: RwSignal::new(false),
            has_vault: RwSignal::new(false),
            active_user: RwSignal::new(None),
            header: StoredValue::new_local(None),
            key: StoredValue::new_local(None),
        }
    }

    /// Immediately lock vault and drop/zeroize the in-memory DEK.
    pub fn lock(&self) {
        self.key.set_value(None);
        self.unlocked.set(false);
    }

    /// Lock and detach on logout or account switch so no state leaks across users.
    pub fn reset_for_account(&self, user: Option<Uuid>) {
        self.key.set_value(None);
        self.header.set_value(None);
        self.unlocked.set(false);
        self.has_vault.set(false);
        self.active_user.set(user);
    }
}

impl Default for VaultContext {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_storage_key_isolates_accounts_and_collections() {
        let a = Uuid::nil();
        let b = Uuid::from_u128(1);
        assert_ne!(
            record_storage_key(a, "notes", "1"),
            record_storage_key(b, "notes", "1")
        );
        assert_ne!(
            record_storage_key(a, "notes", "1"),
            record_storage_key(a, "tasks", "1")
        );
    }
}
