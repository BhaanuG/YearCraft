//! Pure-Rust, platform-independent encrypted local vault core (native + WASM).
//!
//! Uses strictly audited RustCrypto primitives (zero custom cryptography):
//! - **AES-256-GCM** authenticated encryption with fresh 96-bit nonces and AAD
//! - **Argon2id** key derivation with unique 16-byte random salts
//! - **Dual key wrapping** (separate vault passphrase + recovery key) wrapping a
//!   random 256-bit Data Encryption Key (DEK) completely independent of account login
//! - **Versioned encrypted backups** with tampering & cross-account swap detection
//!
//! Callers supply cryptographically secure random bytes from the platform CSPRNG
//! (`window.crypto.getRandomValues` on WASM, OS CSPRNG on native).

use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit,
};
use argon2::{Algorithm, Argon2, Params, Version};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

pub const VAULT_SCHEMA_VERSION: u32 = 1;
pub const DEK_LEN: usize = 32;
pub const NONCE_LEN: usize = 12;
pub const SALT_LEN: usize = 16;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VaultError {
    #[error("Unsupported vault schema version: {0}")]
    UnsupportedVersion(u32),
    #[error("Invalid KDF parameters")]
    InvalidKdfParams,
    #[error("Vault belongs to a different account")]
    WrongAccount,
    #[error("Key derivation failed")]
    KeyDerivationFailed,
    #[error("Encryption failed")]
    EncryptionFailed,
    #[error("Decryption failed — wrong key, wrong account, or tampered data")]
    DecryptionFailed,
    #[error("Serialization failed")]
    SerializationFailed,
}

/// Argon2id parameters stored alongside the vault header (never secret).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultKdfParams {
    /// Memory cost in KiB (recommended production default: 65536 = 64 MiB).
    pub m_cost_kib: u32,
    /// Iteration count (recommended production default: 3).
    pub t_cost: u32,
    /// Parallelism lanes (1 for maximum WASM/browser portability).
    pub p_cost: u32,
}

impl VaultKdfParams {
    /// Production default tuned for browser/PWA WASM and mobile devices.
    pub fn recommended() -> Self {
        Self {
            m_cost_kib: 65_536,
            t_cost: 3,
            p_cost: 1,
        }
    }

    #[cfg(test)]
    pub fn fast_for_test() -> Self {
        Self {
            m_cost_kib: 256,
            t_cost: 1,
            p_cost: 1,
        }
    }

    /// Enforce strict lower AND upper bounds so untrusted/corrupted vault metadata
    /// cannot weaken encryption or trigger unbounded Argon2id memory/CPU consumption (DoS).
    fn validate(self) -> Result<Params, VaultError> {
        const MIN_MEM_KIB: u32 = if cfg!(test) { 128 } else { 19_456 }; // 19 MiB OWASP floor in production
        const MIN_T_COST: u32 = if cfg!(test) { 1 } else { 2 };
        const MAX_MEM_KIB: u32 = 262_144; // 256 MiB hard cap
        const MAX_T_COST: u32 = 10;
        const MAX_P_COST: u32 = 4;
        if !(MIN_MEM_KIB..=MAX_MEM_KIB).contains(&self.m_cost_kib)
            || !(MIN_T_COST..=MAX_T_COST).contains(&self.t_cost)
            || !(1..=MAX_P_COST).contains(&self.p_cost)
        {
            return Err(VaultError::InvalidKdfParams);
        }
        Params::new(self.m_cost_kib, self.t_cost, self.p_cost, Some(DEK_LEN))
            .map_err(|_| VaultError::InvalidKdfParams)
    }

    /// Explicitly check OWASP production KDF minimums regardless of test cfg.
    pub fn meets_production_minimum(self) -> bool {
        (19_456..=262_144).contains(&self.m_cost_kib)
            && (2..=10).contains(&self.t_cost)
            && (1..=4).contains(&self.p_cost)
    }
}

/// Wrapped key blob (never contains plaintext key material).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WrappedKey {
    pub salt: [u8; SALT_LEN],
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

/// Public vault metadata persisted in IndexedDB / SQLite (safe to inspect without keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHeader {
    pub vault_id: Uuid,
    pub user_id: Uuid,
    pub schema_version: u32,
    pub created_at: DateTime<Utc>,
    pub kdf: VaultKdfParams,
    pub wrapped_dek_passphrase: WrappedKey,
    pub wrapped_dek_recovery: WrappedKey,
}

/// Unwrapped 256-bit Data Encryption Key held in memory only while the vault is unlocked.
/// Explicitly zeroed when dropped.
pub struct VaultKey {
    bytes: [u8; DEK_LEN],
}

impl VaultKey {
    pub fn from_bytes(bytes: [u8; DEK_LEN]) -> Self {
        Self { bytes }
    }

    pub fn as_bytes(&self) -> &[u8; DEK_LEN] {
        &self.bytes
    }
}

impl Drop for VaultKey {
    fn drop(&mut self) {
        zeroize::Zeroize::zeroize(&mut self.bytes);
    }
}

/// Authenticated encrypted record envelope stored in IndexedDB / OPFS / SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultEnvelope {
    pub schema_version: u32,
    pub vault_id: Uuid,
    pub user_id: Uuid,
    pub collection: String,
    pub record_id: String,
    pub nonce: [u8; NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

/// Portable encrypted backup containing header + encrypted JSON vault snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultBackup {
    pub format: String,
    pub header: VaultHeader,
    pub envelope: VaultEnvelope,
}

fn derive_kek(
    secret: &[u8],
    salt: &[u8; SALT_LEN],
    kdf: VaultKdfParams,
) -> Result<zeroize::Zeroizing<[u8; DEK_LEN]>, VaultError> {
    let params = kdf.validate()?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut out = zeroize::Zeroizing::new([0u8; DEK_LEN]);
    argon2
        .hash_password_into(secret, salt, out.as_mut_slice())
        .map_err(|_| VaultError::KeyDerivationFailed)?;
    Ok(out)
}

fn wrap_aad(vault_id: Uuid, user_id: Uuid, purpose: &str, schema_version: u32) -> Vec<u8> {
    format!("yearcraft-vault-key|v{schema_version}|{vault_id}|{user_id}|{purpose}").into_bytes()
}

fn record_aad(
    vault_id: Uuid,
    user_id: Uuid,
    collection: &str,
    record_id: &str,
    schema_version: u32,
) -> Vec<u8> {
    format!("yearcraft-vault-rec|v{schema_version}|{vault_id}|{user_id}|{collection}|{record_id}")
        .into_bytes()
}

fn wrap_dek(
    dek: &[u8; DEK_LEN],
    secret: &[u8],
    salt: [u8; SALT_LEN],
    nonce: [u8; NONCE_LEN],
    kdf: VaultKdfParams,
    aad: &[u8],
) -> Result<WrappedKey, VaultError> {
    let kek = derive_kek(secret, &salt, kdf)?;
    let cipher =
        Aes256Gcm::new_from_slice(kek.as_slice()).map_err(|_| VaultError::EncryptionFailed)?;
    let ciphertext = cipher
        .encrypt(
            &nonce.into(),
            Payload {
                msg: dek.as_slice(),
                aad,
            },
        )
        .map_err(|_| VaultError::EncryptionFailed)?;
    Ok(WrappedKey {
        salt,
        nonce,
        ciphertext,
    })
}

fn unwrap_dek(
    wrapped: &WrappedKey,
    secret: &[u8],
    kdf: VaultKdfParams,
    aad: &[u8],
) -> Result<VaultKey, VaultError> {
    let kek = derive_kek(secret, &wrapped.salt, kdf)?;
    let cipher =
        Aes256Gcm::new_from_slice(kek.as_slice()).map_err(|_| VaultError::DecryptionFailed)?;
    let plain = zeroize::Zeroizing::new(
        cipher
            .decrypt(
                &wrapped.nonce.into(),
                Payload {
                    msg: wrapped.ciphertext.as_slice(),
                    aad,
                },
            )
            .map_err(|_| VaultError::DecryptionFailed)?,
    );
    if plain.len() != DEK_LEN {
        return Err(VaultError::DecryptionFailed);
    }
    let mut bytes = [0u8; DEK_LEN];
    bytes.copy_from_slice(&plain);
    Ok(VaultKey::from_bytes(bytes))
}

/// Create a new account-bound encrypted vault header using dual key wrapping.
#[allow(clippy::too_many_arguments)]
pub fn create_vault(
    user_id: Uuid,
    passphrase: &[u8],
    recovery_key: &[u8],
    kdf: VaultKdfParams,
    dek_bytes: [u8; DEK_LEN],
    pw_salt: [u8; SALT_LEN],
    pw_nonce: [u8; NONCE_LEN],
    rec_salt: [u8; SALT_LEN],
    rec_nonce: [u8; NONCE_LEN],
) -> Result<(VaultHeader, VaultKey), VaultError> {
    let vault_id = Uuid::new_v4();
    let wrapped_dek_passphrase = wrap_dek(
        &dek_bytes,
        passphrase,
        pw_salt,
        pw_nonce,
        kdf,
        &wrap_aad(vault_id, user_id, "passphrase", VAULT_SCHEMA_VERSION),
    )?;
    let wrapped_dek_recovery = wrap_dek(
        &dek_bytes,
        recovery_key,
        rec_salt,
        rec_nonce,
        kdf,
        &wrap_aad(vault_id, user_id, "recovery", VAULT_SCHEMA_VERSION),
    )?;
    let header = VaultHeader {
        vault_id,
        user_id,
        schema_version: VAULT_SCHEMA_VERSION,
        created_at: Utc::now(),
        kdf,
        wrapped_dek_passphrase,
        wrapped_dek_recovery,
    };
    Ok((header, VaultKey::from_bytes(dek_bytes)))
}

pub fn unlock_with_passphrase(
    header: &VaultHeader,
    passphrase: &[u8],
) -> Result<VaultKey, VaultError> {
    if header.schema_version != VAULT_SCHEMA_VERSION {
        return Err(VaultError::UnsupportedVersion(header.schema_version));
    }
    unwrap_dek(
        &header.wrapped_dek_passphrase,
        passphrase,
        header.kdf,
        &wrap_aad(
            header.vault_id,
            header.user_id,
            "passphrase",
            header.schema_version,
        ),
    )
}

pub fn unlock_with_recovery_key(
    header: &VaultHeader,
    recovery_key: &[u8],
) -> Result<VaultKey, VaultError> {
    if header.schema_version != VAULT_SCHEMA_VERSION {
        return Err(VaultError::UnsupportedVersion(header.schema_version));
    }
    unwrap_dek(
        &header.wrapped_dek_recovery,
        recovery_key,
        header.kdf,
        &wrap_aad(
            header.vault_id,
            header.user_id,
            "recovery",
            header.schema_version,
        ),
    )
}

/// Rotate the vault passphrase without re-encrypting any stored records.
pub fn rewrap_passphrase(
    header: &VaultHeader,
    dek: &VaultKey,
    new_passphrase: &[u8],
    new_salt: [u8; SALT_LEN],
    new_nonce: [u8; NONCE_LEN],
) -> Result<VaultHeader, VaultError> {
    let mut updated = header.clone();
    updated.wrapped_dek_passphrase = wrap_dek(
        dek.as_bytes(),
        new_passphrase,
        new_salt,
        new_nonce,
        header.kdf,
        &wrap_aad(
            header.vault_id,
            header.user_id,
            "passphrase",
            header.schema_version,
        ),
    )?;
    Ok(updated)
}

pub fn encrypt_record(
    dek: &VaultKey,
    header: &VaultHeader,
    collection: &str,
    record_id: &str,
    nonce: [u8; NONCE_LEN],
    plaintext: &[u8],
) -> Result<VaultEnvelope, VaultError> {
    let cipher =
        Aes256Gcm::new_from_slice(dek.as_bytes()).map_err(|_| VaultError::EncryptionFailed)?;
    let aad = record_aad(
        header.vault_id,
        header.user_id,
        collection,
        record_id,
        header.schema_version,
    );
    let ciphertext = cipher
        .encrypt(
            &nonce.into(),
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| VaultError::EncryptionFailed)?;
    Ok(VaultEnvelope {
        schema_version: header.schema_version,
        vault_id: header.vault_id,
        user_id: header.user_id,
        collection: collection.to_string(),
        record_id: record_id.to_string(),
        nonce,
        ciphertext,
    })
}

pub fn decrypt_record(
    dek: &VaultKey,
    header: &VaultHeader,
    envelope: &VaultEnvelope,
) -> Result<Vec<u8>, VaultError> {
    if envelope.schema_version != VAULT_SCHEMA_VERSION {
        return Err(VaultError::UnsupportedVersion(envelope.schema_version));
    }
    if envelope.vault_id != header.vault_id || envelope.user_id != header.user_id {
        return Err(VaultError::DecryptionFailed);
    }
    let cipher =
        Aes256Gcm::new_from_slice(dek.as_bytes()).map_err(|_| VaultError::DecryptionFailed)?;
    let aad = record_aad(
        envelope.vault_id,
        envelope.user_id,
        &envelope.collection,
        &envelope.record_id,
        envelope.schema_version,
    );
    cipher
        .decrypt(
            &envelope.nonce.into(),
            Payload {
                msg: envelope.ciphertext.as_slice(),
                aad: &aad,
            },
        )
        .map_err(|_| VaultError::DecryptionFailed)
}

pub fn export_backup(
    header: &VaultHeader,
    dek: &VaultKey,
    nonce: [u8; NONCE_LEN],
    snapshot_bytes: &[u8],
) -> Result<VaultBackup, VaultError> {
    let envelope = encrypt_record(dek, header, "_backup", "snapshot", nonce, snapshot_bytes)?;
    Ok(VaultBackup {
        format: "yearcraft-vault-backup-v1".into(),
        header: header.clone(),
        envelope,
    })
}

pub fn restore_backup_with_passphrase(
    backup: &VaultBackup,
    passphrase: &[u8],
) -> Result<(VaultKey, Vec<u8>), VaultError> {
    if backup.format != "yearcraft-vault-backup-v1" {
        return Err(VaultError::DecryptionFailed);
    }
    let dek = unlock_with_passphrase(&backup.header, passphrase)?;
    let plain = decrypt_record(&dek, &backup.header, &backup.envelope)?;
    Ok((dek, plain))
}

/// Restore an encrypted backup only after verifying account ownership, schema compatibility,
/// and authenticated GCM tag integrity.
pub fn restore_backup_for_user(
    backup: &VaultBackup,
    expected_user_id: Uuid,
    passphrase: &[u8],
) -> Result<(VaultKey, Vec<u8>), VaultError> {
    restore_account_archive(backup, expected_user_id, passphrase, false)
}

pub fn restore_account_archive(
    backup: &VaultBackup,
    expected_user_id: Uuid,
    secret: &[u8],
    recovery: bool,
) -> Result<(VaultKey, Vec<u8>), VaultError> {
    if backup.header.user_id != expected_user_id || backup.envelope.user_id != expected_user_id {
        return Err(VaultError::WrongAccount);
    }
    if backup.format != "yearcraft-vault-backup-v1"
        || backup.envelope.collection != "_backup"
        || backup.envelope.record_id != "snapshot"
    {
        return Err(VaultError::DecryptionFailed);
    }
    if !recovery {
        return restore_backup_with_passphrase(backup, secret);
    }
    let key = unlock_with_recovery_key(&backup.header, secret)?;
    let bytes = decrypt_record(&key, &backup.header, &backup.envelope)?;
    Ok((key, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_vault(user_id: Uuid) -> (VaultHeader, VaultKey) {
        create_vault(
            user_id,
            b"my-vault-passphrase-123!",
            b"recovery-key-9999-xxxx-yyyy",
            VaultKdfParams::fast_for_test(),
            [7u8; DEK_LEN],
            [1u8; SALT_LEN],
            [2u8; NONCE_LEN],
            [3u8; SALT_LEN],
            [4u8; NONCE_LEN],
        )
        .expect("vault created")
    }

    #[test]
    fn round_trip_encrypt_and_decrypt_record() {
        let (header, dek) = sample_vault(Uuid::new_v4());
        let secret = br#"{"title":"Private journal entry","amount":"42.50"}"#;
        let env = encrypt_record(
            &dek,
            &header,
            "journal",
            "2027-01-01",
            [9u8; NONCE_LEN],
            secret,
        )
        .expect("encrypt");
        let plain = decrypt_record(&dek, &header, &env).expect("decrypt");
        assert_eq!(plain, secret);
    }

    #[test]
    fn wrong_passphrase_fails_closed() {
        let (header, _) = sample_vault(Uuid::new_v4());
        assert_eq!(
            unlock_with_passphrase(&header, b"wrong-pass").err(),
            Some(VaultError::DecryptionFailed)
        );
    }

    #[test]
    fn wrong_recovery_key_fails_closed() {
        let (header, _) = sample_vault(Uuid::new_v4());
        assert_eq!(
            unlock_with_recovery_key(&header, b"wrong-recovery").err(),
            Some(VaultError::DecryptionFailed)
        );
    }

    #[test]
    fn ciphertext_tampering_is_detected() {
        let (header, dek) = sample_vault(Uuid::new_v4());
        let mut env = encrypt_record(
            &dek,
            &header,
            "finances",
            "tx-1",
            [10u8; NONCE_LEN],
            b"100.00",
        )
        .expect("encrypt");
        env.ciphertext[0] ^= 0x01;
        assert_eq!(
            decrypt_record(&dek, &header, &env),
            Err(VaultError::DecryptionFailed)
        );
    }

    #[test]
    fn cross_account_or_collection_swap_is_rejected() {
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let (header_a, dek_a) = sample_vault(owner_a);
        let (header_b, _) = sample_vault(owner_b);

        let mut env = encrypt_record(
            &dek_a,
            &header_a,
            "notes",
            "n1",
            [11u8; NONCE_LEN],
            b"secret",
        )
        .expect("encrypt");
        // Cross-account swap rejected.
        assert_eq!(
            decrypt_record(&dek_a, &header_b, &env),
            Err(VaultError::DecryptionFailed)
        );
        // Cross-collection swap rejected.
        env.collection = "tasks".into();
        assert_eq!(
            decrypt_record(&dek_a, &header_a, &env),
            Err(VaultError::DecryptionFailed)
        );
    }

    #[test]
    fn recovery_key_survives_passphrase_rotation() {
        let (header, _dek) = sample_vault(Uuid::new_v4());
        let recovered = unlock_with_recovery_key(&header, b"recovery-key-9999-xxxx-yyyy")
            .expect("unlock with recovery");
        let rotated = rewrap_passphrase(
            &header,
            &recovered,
            b"new-passphrase-456!",
            [12u8; SALT_LEN],
            [13u8; NONCE_LEN],
        )
        .expect("rewrap");

        assert!(unlock_with_passphrase(&rotated, b"my-vault-passphrase-123!").is_err());
        let unlocked = unlock_with_passphrase(&rotated, b"new-passphrase-456!").expect("new pw");
        assert_eq!(unlocked.as_bytes(), recovered.as_bytes());
    }

    #[test]
    fn encrypted_backup_export_and_restore_round_trip() {
        let (header, dek) = sample_vault(Uuid::new_v4());
        let payload = br#"{"tasks":[],"finances":[{"amount":"500.01"}]}"#;
        let backup = export_backup(&header, &dek, [14u8; NONCE_LEN], payload).expect("export");
        let (_restored_dek, restored_plain) =
            restore_backup_with_passphrase(&backup, b"my-vault-passphrase-123!").expect("restore");
        assert_eq!(restored_plain, payload);
        assert!(restore_backup_with_passphrase(&backup, b"wrong").is_err());
    }

    #[test]
    fn rejects_unbounded_kdf_params() {
        let too_high_mem = VaultKdfParams {
            m_cost_kib: 512_000,
            t_cost: 3,
            p_cost: 1,
        };
        assert_eq!(
            create_vault(
                Uuid::new_v4(),
                b"pass",
                b"rec",
                too_high_mem,
                [0u8; DEK_LEN],
                [1u8; SALT_LEN],
                [2u8; NONCE_LEN],
                [3u8; SALT_LEN],
                [4u8; NONCE_LEN],
            )
            .err(),
            Some(VaultError::InvalidKdfParams)
        );
        let too_high_iter = VaultKdfParams {
            m_cost_kib: 256,
            t_cost: 99,
            p_cost: 1,
        };
        assert_eq!(
            too_high_iter.validate().err(),
            Some(VaultError::InvalidKdfParams)
        );
        assert!(VaultKdfParams::recommended().meets_production_minimum());
        assert!(!VaultKdfParams::fast_for_test().meets_production_minimum());
    }

    #[test]
    fn restore_backup_rejects_wrong_account_ownership() {
        let owner_a = Uuid::new_v4();
        let owner_b = Uuid::new_v4();
        let (header, dek) = sample_vault(owner_a);
        let backup = export_backup(&header, &dek, [15u8; NONCE_LEN], b"{}").expect("export");
        assert_eq!(
            restore_backup_for_user(&backup, owner_b, b"my-vault-passphrase-123!").err(),
            Some(VaultError::WrongAccount)
        );
        assert!(restore_backup_for_user(&backup, owner_a, b"my-vault-passphrase-123!").is_ok());
        let recovery = b"recovery-key-9999-xxxx-yyyy";
        assert_eq!(
            restore_account_archive(&backup, owner_a, recovery, true)
                .unwrap()
                .1,
            b"{}"
        );
        assert!(restore_account_archive(&backup, owner_b, recovery, true).is_err());
        assert!(restore_account_archive(&backup, owner_a, b"wrong", true).is_err());
        let mut bad = backup.clone();
        bad.envelope.ciphertext[0] ^= 1;
        assert!(restore_account_archive(&bad, owner_a, recovery, true).is_err());
        bad = backup;
        bad.header.schema_version += 1;
        assert!(restore_account_archive(&bad, owner_a, recovery, true).is_err());
    }
}
