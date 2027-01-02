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
mod browser {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(catch,js_name=ycVault)]
        async fn transact(owner: &str, epoch: u32, command: &str) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_name=ycVaultEpoch)]
        pub fn epoch() -> u32;
        #[wasm_bindgen(js_name=ycVaultLock)]
        pub fn broadcast_lock();
        #[wasm_bindgen(js_name=ycVaultWatch)]
        fn watch(callback: JsValue);
        #[wasm_bindgen(js_name=ycLedgerDownload)]
        pub fn download_ledger(csv: &str);
        #[wasm_bindgen(js_name=ycLedgerDownload)]
        pub fn download_calendar(ics: &str, calendar: bool);
        #[wasm_bindgen(catch,js_name=ycVaultDownload)]
        pub fn download_archive(archive: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(catch,js_name=ycVisionImage)]
        pub async fn vision_image(file: web_sys::File) -> Result<JsValue, JsValue>;
    }

    type Rows = BTreeMap<String, String>;
    #[derive(serde::Deserialize)]
    pub struct Snapshot {
        header: Option<String>,
        pub revision: Option<String>,
        rows: Rows,
    }

    thread_local! {
        static SESSION:std::cell::Cell<Option<VaultContext>>=const {std::cell::Cell::new(None)};
    }

    pub async fn execute<T: DeserializeOwned>(
        method: &str,
        path: &str,
        body: serde_json::Value,
    ) -> Result<T, String> {
        let ctx = SESSION.with(|s| s.get()).ok_or("Vault unavailable")?;
        let stamp = epoch();
        if !ctx.unlocked.get_untracked() {
            return Err("Unlock your local vault first.".into());
        }
        let snapshot = ctx.checked(stamp, "snapshot").await?;
        let header = ctx.header.get_value().ok_or("Vault locked")?;
        let owner = ctx.user()?;
        let prefix = format!("{owner}|");
        let (response, changes) = ctx.with_key(stamp, |key| {
            let mut rows = yearcraft_shared::local::Records::new();
            for (address, raw) in &snapshot.rows {
                let name = address.strip_prefix(&prefix).ok_or("Account mismatch")?;
                let value = decode::<serde_json::Value>(&header, key, address, raw)?;
                if value.get("user_id").is_some_and(|v| v != &json!(owner)) {
                    return Err("Invalid record owner".into());
                }
                rows.insert(name.to_owned(), value);
            }
            let default_zone = crate::environment::browser_timezone();
            let zone = rows
                .get("environment|default")
                .and_then(|p| p["timezone"].as_str())
                .unwrap_or(&default_zone);
            let today = chrono::Utc::now()
                .with_timezone(
                    &zone
                        .parse::<chrono_tz::Tz>()
                        .map_err(|_| "Invalid timezone")?,
                )
                .date_naive();
            rows.entry("environment|default".into()).or_insert_with(|| {
                json!(yearcraft_shared::environment::EnvironmentPreferences {
                    timezone: default_zone,
                    ..Default::default()
                })
            });
            let mut repo = yearcraft_shared::local::Repository {
                owner,
                today,
                rows: rows.clone(),
            };
            let response = serde_json::from_value::<T>(repo.apply(method, path, body)?)
                .map_err(|_| "Incompatible response. Nothing saved.")?;
            let mut changes = BTreeMap::new();
            for (address, value) in &repo.rows {
                if rows.get(address) == Some(value) {
                    continue;
                }
                let (kind, id) = address.split_once('|').ok_or("Missing record ID")?;
                let mut nonce = [0; NONCE_LEN];
                fill_random(&mut nonce)?;
                let encrypted =
                    vault::encrypt_record(key, &header, kind, id, nonce, encode(value)?.as_bytes())
                        .map_err(|_| "Encryption failed")?;
                changes.insert(format!("{prefix}{address}"), Some(encode(&encrypted)?));
            }
            for deleted in rows.keys().filter(|k| !repo.rows.contains_key(*k)) {
                changes.insert(format!("{prefix}{deleted}"), None);
            }
            Ok((response, changes))
        })?;
        if !changes.is_empty() {
            ctx.commit(stamp,json!({"mode":"commit","expected":snapshot.header,"revision":snapshot.revision,"rows":changes})).await?;
        }
        if !ctx.current(stamp) {
            return Err("Session changed".into());
        }
        Ok(response)
    }
    impl VaultContext {
        pub fn listen(self) {
            SESSION.with(|s| s.set(Some(self)));
            let callback = Closure::<dyn Fn()>::new(move || {
                self.clear();
                self.generation.set(epoch());
            });
            watch(callback.into_js_value());
        }
        pub fn current(self, stamp: u32) -> bool {
            epoch() == stamp && self.active_user.try_get_untracked().flatten().is_some()
        }
        pub fn user(self) -> Result<Uuid, String> {
            self.active_user
                .try_get_untracked()
                .flatten()
                .ok_or_else(|| "No active account".into())
        }
        fn with_key<T>(
            self,
            stamp: u32,
            use_key: impl FnOnce(&VaultKey) -> Result<T, String>,
        ) -> Result<T, String> {
            if !self.current(stamp) {
                return Err("Session changed".into());
            }
            self.key
                .with_value(|k| use_key(k.as_ref().ok_or("Vault locked")?))
        }
        async fn read(self, stamp: u32, mode: &str) -> Result<Snapshot, String> {
            let owner = self.user()?;
            let value = transact(&owner.to_string(), stamp, &json!({"mode":mode}).to_string())
                .await
                .map_err(|_| "Vault storage unavailable")?;
            if !self.current(stamp) {
                return Err("Session changed".into());
            }
            serde_json::from_str(&value.as_string().ok_or("Storage error")?)
                .map_err(|_| "Corrupt vault data".into())
        }
        pub async fn load_header(self, stamp: u32) -> Result<Option<VaultHeader>, String> {
            let s = self.read(stamp, "header").await?;
            let header: Option<VaultHeader> = s
                .header
                .map(|v| serde_json::from_str(&v))
                .transpose()
                .map_err(|_| "Vault header corrupted")?;
            if let Some(h) = &header {
                if h.user_id != self.user()?
                    || h.schema_version != vault::VAULT_SCHEMA_VERSION
                    || !h.kdf.meets_production_minimum()
                {
                    return Err("Invalid vault owner, version or key settings".into());
                }
            }
            Ok(header)
        }
        async fn commit(self, stamp: u32, command: serde_json::Value) -> Result<(), String> {
            let owner = self.user()?;
            if !self.current(stamp) {
                return Err("Session changed".into());
            }
            transact(&owner.to_string(), stamp, &command.to_string())
                .await
                .map_err(|e| e.as_string().unwrap_or_else(|| "Vault write failed".into()))?;
            if !self.current(stamp) {
                return Err("Session changed. Check storage before retrying.".into());
            }
            Ok(())
        }
        async fn checked(self, stamp: u32, mode: &str) -> Result<Snapshot, String> {
            let s = self.read(stamp, mode).await?;
            let h = self.header.get_value().ok_or("Vault locked")?;
            if h.user_id != self.user()? || s.header.as_deref() != Some(&encode(&h)?) {
                self.clear();
                return Err("Vault changed. Reload before retrying.".into());
            }
            self.with_key(stamp, |_| Ok(s))
        }
    }

    fn encode<T: Serialize>(v: &T) -> Result<String, String> {
        serde_json::to_string(v).map_err(|_| "Serialization failed".into())
    }

    fn decode<T: DeserializeOwned>(
        header: &VaultHeader,
        key: &VaultKey,
        address: &str,
        raw: &str,
    ) -> Result<T, String> {
        let env: VaultEnvelope =
            serde_json::from_str(raw).map_err(|_| "Invalid record envelope")?;
        if env.collection.is_empty()
            || env.record_id.is_empty()
            || env.collection.contains('|')
            || env.record_id.contains('|')
            || env.collection == "_backup"
            || record_storage_key(header.user_id, &env.collection, &env.record_id) != address
        {
            return Err("Record address mismatch".into());
        }
        let plain =
            vault::decrypt_record(key, header, &env).map_err(|_| "Record authentication failed")?;
        serde_json::from_slice(&plain).map_err(|_| "Invalid record payload".into())
    }

    pub async fn create_and_store_vault(
        ctx: VaultContext,
        stamp: u32,
        passphrase: &str,
    ) -> Result<(VaultHeader, VaultKey, String), String> {
        let user_id = ctx.user()?;
        let s = ctx.read(stamp, "snapshot").await?;
        if s.header.is_some() || !s.rows.is_empty() {
            return Err("Vault already exists".into());
        }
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
        let json = encode(&header)?;
        ctx.commit(
            stamp,
            json!({"mode":"commit","revision":s.revision,"expected":null,"header":json,"rows":{}}),
        )
        .await?;
        Ok((header, key, recovery_key))
    }

    pub async fn rotate(ctx: VaultContext, stamp: u32, pw: &str) -> Result<VaultHeader, String> {
        let s = ctx.checked(stamp, "header").await?;
        let h = ctx.header.get_value().ok_or("Vault locked")?;
        let mut salt = [0; SALT_LEN];
        let mut nonce = [0; NONCE_LEN];
        fill_random(&mut salt)?;
        fill_random(&mut nonce)?;
        let updated = ctx.with_key(stamp, |key| {
            vault::rewrap_passphrase(&h, key, pw.as_bytes(), salt, nonce).map_err(|e| e.to_string())
        })?;
        ctx.commit(stamp,json!({"mode":"commit","expected":s.header,"revision":s.revision,"header":encode(&updated)?,"rows":{}})).await?;
        Ok(updated)
    }

    pub async fn export_user_backup(ctx: VaultContext, stamp: u32) -> Result<VaultBackup, String> {
        let s = ctx.checked(stamp, "snapshot").await?;
        let h = ctx.header.get_value().ok_or("Vault locked")?;
        ctx.with_key(stamp, |key| {
            for (address, raw) in &s.rows {
                decode::<serde_json::Value>(&h, key, address, raw)?;
            }
            let mut nonce = [0; NONCE_LEN];
            fill_random(&mut nonce)?;
            // Authenticate both wrapping slots, including the recovery key metadata.
            let bytes = encode(&(&h, &s.rows))?;
            vault::export_backup(&h, key, nonce, bytes.as_bytes()).map_err(|e| e.to_string())
        })
    }

    fn confirm(message: &str) -> Result<(), String> {
        if web_sys::window().and_then(|w| w.confirm_with_message(message).ok()) == Some(true) {
            Ok(())
        } else {
            Err("Cancelled. Nothing changed.".into())
        }
    }

    pub async fn restore_user_backup(
        ctx: VaultContext,
        stamp: u32,
        backup: &VaultBackup,
        pw: &str,
        recovery: bool,
    ) -> Result<(VaultHeader, usize), String> {
        let s = ctx.read(stamp, "snapshot").await?;
        if s.header.is_some() {
            ctx.with_key(stamp, |_| Ok(()))?;
        }
        if backup.header.schema_version != vault::VAULT_SCHEMA_VERSION
            || !backup.header.kdf.meets_production_minimum()
            || backup.envelope.collection != "_backup"
            || backup.envelope.record_id != "snapshot"
        {
            return Err("Invalid backup version or settings".into());
        }
        let owner = ctx.user()?;
        let (key, plain) = vault::restore_account_archive(backup, owner, pw.as_bytes(), recovery)
            .map_err(|_| "Backup or credential invalid for this account")?;
        let rows = match serde_json::from_slice::<(VaultHeader,Rows)>(&plain) {
            Ok((bound,rows)) if bound==backup.header=>rows,
            // Legacy exports omitted the header. Require an independent local match.
            Err(_) if s.header.as_deref()==Some(&encode(&backup.header)?) =>
                serde_json::from_slice::<Rows>(&plain).map_err(|_|"Invalid backup contents")?,
            _=>return Err("Backup header cannot be verified. Legacy exports require the original local header.".into()),
        };
        let prefix = format!("{owner}|");
        let mut candidate = yearcraft_shared::local::Repository {
            owner,
            today: chrono::Utc::now().date_naive(),
            rows: Default::default(),
        };
        for (address, raw) in &rows {
            let name = address.strip_prefix(&prefix).ok_or("Invalid account")?;
            candidate
                .rows
                .insert(name.to_owned(), decode(&backup.header, &key, address, raw)?);
        }
        candidate.validate_archive()?;
        drop(candidate);
        drop(key);
        let count = rows.len();
        confirm(&format!("Replace all {} current local records with {count} records from this backup? This cannot be undone.",s.rows.len()))?;
        ctx.commit(stamp,json!({"mode":"commit","expected":s.header,"revision":s.revision,"replace":true,"header":encode(&backup.header)?,"rows":rows})).await?;
        Ok((backup.header.clone(), count))
    }

    pub async fn wipe_user_vault(ctx: VaultContext, stamp: u32) -> Result<usize, String> {
        let s = ctx.checked(stamp, "snapshot").await?;
        confirm("Permanently delete this account's encrypted vault and all its local records on this device?")?;
        ctx.commit(stamp,json!({"mode":"commit","expected":s.header,"revision":s.revision,"replace":true,"header":null,"rows":{}})).await?;
        Ok(s.rows.len())
    }
}
#[cfg(feature = "hydrate")]
pub use browser::*;

/// Reactive in-memory vault session state (never persists unwrapped DEK!).
#[derive(Clone, Copy)]
pub struct VaultContext {
    pub recovery: RwSignal<Option<String>>,
    pub generation: RwSignal<u32>,
    pub unlocked: RwSignal<bool>,
    pub has_vault: RwSignal<bool>,
    pub active_user: RwSignal<Option<Uuid>>,
    pub header: StoredValue<Option<VaultHeader>, LocalStorage>,
    pub key: StoredValue<Option<VaultKey>, LocalStorage>,
}

impl VaultContext {
    pub fn new() -> Self {
        Self {
            recovery: RwSignal::new(None),
            generation: RwSignal::new(0),
            unlocked: RwSignal::new(false),
            has_vault: RwSignal::new(false),
            active_user: RwSignal::new(None),
            header: StoredValue::new_local(None),
            key: StoredValue::new_local(None),
        }
    }

    /// Immediately lock vault and drop/zeroize the in-memory DEK.
    pub fn lock(&self) {
        #[cfg(feature = "hydrate")]
        broadcast_lock();
        #[cfg(not(feature = "hydrate"))]
        self.clear();
    }
    fn clear(&self) {
        self.recovery.set(None);
        self.key.set_value(None);
        self.unlocked.set(false);
    }

    /// Lock and detach on logout or account switch so no state leaks across users.
    pub fn reset_for_account(&self, user: Option<Uuid>) {
        if self.active_user.get_untracked().is_some() {
            self.lock();
        }
        self.clear();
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
