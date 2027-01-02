//! Local encrypted vault management panel (Phase 3b UI).
//!
//! Mounted inside Settings → Data & Account. Keeps all vault creation, unlock,
//! recovery-key verification, passphrase rotation, encrypted backup export/restore,
//! and local wipe strictly on-device with zero server uploads.

use crate::{api, vault_store::VaultContext, AuthState};
use leptos::prelude::*;

#[component]
pub fn LocalVaultPanel() -> impl IntoView {
    let auth = expect_context::<AuthState>();
    let vault = expect_context::<VaultContext>();
    let passphrase = RwSignal::new(String::new());
    let new_passphrase = RwSignal::new(String::new());
    let recovery_input = RwSignal::new(String::new());
    let generated_recovery = vault.recovery;
    let backup_json = RwSignal::new(String::new());
    let use_recovery = RwSignal::new(false);
    let status = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    // Restore locks the vault and unmounts Settings before queued button updates run.
    let unavailable = move || busy.try_get().unwrap_or(true);
    let locked_or_busy = move || unavailable() || !vault.unlocked.get();

    #[cfg(feature = "hydrate")]
    Effect::new(move |_| {
        let _ = vault.generation.get();
        if !vault.unlocked.get_untracked() && vault.has_vault.get_untracked() {
            status.set("Vault locked. Unlock again to continue.".into());
        }
        busy.set(false);
        passphrase.set(String::new());
        new_passphrase.set(String::new());
        recovery_input.set(String::new());
        generated_recovery.set(None);
        backup_json.set(String::new());
        if vault.active_user.get().is_some() {
            #[cfg(feature = "hydrate")]
            let stamp = crate::vault_store::epoch();
            api::spawn(async move {
                #[cfg(feature = "hydrate")]
                if !vault.current(stamp) {
                    return;
                }
                let result = vault.load_header(stamp).await;
                if !vault.current(stamp) {
                    return;
                }
                match result {
                    Ok(Some(hdr)) => {
                        vault.header.set_value(Some(hdr));
                        vault.has_vault.set(true);
                    }
                    Ok(None) => {
                        vault.has_vault.set(false);
                    }
                    Err(e) => status.set(e),
                }
            });
        }
    });

    let on_create = move |_| {
        let pw = passphrase.get_untracked();
        if pw.chars().count() < 10 {
            status.set("Choose a vault passphrase of at least 10 characters.".into());
            return;
        }
        let Some(uid) = auth.user_id.get_untracked() else {
            status.set("Sign in first to create your local encrypted vault.".into());
            return;
        };
        busy.set(true);
        status.set("Deriving Argon2id key on-device…".into());
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                if vault.user() != Ok(uid) {
                    return;
                }
                let result = crate::vault_store::create_and_store_vault(vault, stamp, &pw).await;
                if !vault.current(stamp) {
                    return;
                }
                match result {
                    Ok((hdr, key, rec_key)) => {
                        vault.header.set_value(Some(hdr));
                        if !vault.current(stamp) {
                            return;
                        }
                        vault.key.set_value(Some(key));
                        vault.has_vault.set(true);
                        vault.unlocked.set(true);
                        passphrase.set(String::new());
                        generated_recovery.set(Some(rec_key));
                        status.set("Encrypted local vault created and unlocked. Save your recovery key below.".into());
                    }
                    Err(e) => status.set(e),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = uid;
            busy.set(false);
        });
    };

    let on_unlock = move |_| {
        let pw = passphrase.get_untracked();
        if pw.is_empty() {
            status.set("Enter your vault passphrase.".into());
            return;
        }
        busy.set(true);
        status.set("Unlocking vault on-device…".into());
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                let Some(hdr) = vault.header.try_get_value().flatten() else {
                    status.set("No vault header found on this device.".into());
                    busy.set(false);
                    return;
                };
                match yearcraft_shared::vault::unlock_with_passphrase(&hdr, pw.as_bytes()) {
                    Ok(key) => {
                        if !vault.current(stamp) {
                            return;
                        }
                        vault.key.set_value(Some(key));
                        vault.unlocked.set(true);
                        passphrase.set(String::new());
                        status.set("Vault unlocked in memory.".into());
                    }
                    Err(e) => status.set(e.to_string()),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = pw;
            busy.set(false);
        });
    };

    let on_unlock_recovery = move |_| {
        let rec = recovery_input.get_untracked();
        if rec.trim().is_empty() {
            status.set("Enter your recovery key.".into());
            return;
        }
        busy.set(true);
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                let Some(hdr) = vault.header.try_get_value().flatten() else {
                    status.set("No vault header found.".into());
                    busy.set(false);
                    return;
                };
                match yearcraft_shared::vault::unlock_with_recovery_key(&hdr, rec.trim().as_bytes())
                {
                    Ok(key) => {
                        if !vault.current(stamp) {
                            return;
                        }
                        vault.key.set_value(Some(key));
                        vault.unlocked.set(true);
                        recovery_input.set(String::new());
                        status.set(
                            "Vault unlocked with recovery key. You can now rotate your passphrase."
                                .into(),
                        );
                    }
                    Err(e) => status.set(e.to_string()),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = rec;
            busy.set(false);
        });
    };

    let on_rotate = move |_| {
        let next_pw = new_passphrase.get_untracked();
        if next_pw.chars().count() < 10 {
            status.set("New passphrase must be at least 10 characters.".into());
            return;
        }
        busy.set(true);
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                let result = crate::vault_store::rotate(vault, stamp, &next_pw).await;
                if !vault.current(stamp) {
                    return;
                }
                match result {
                    Ok(updated) => {
                        vault.header.set_value(Some(updated));
                        new_passphrase.set(String::new());
                        status.set(
                            "Vault passphrase rotated cleanly — all encrypted records preserved."
                                .into(),
                        );
                    }
                    Err(e) => status.set(e),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = next_pw;
            busy.set(false);
        });
    };

    let on_export_backup = move |_| {
        busy.set(true);
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                let result = crate::vault_store::export_user_backup(vault, stamp).await;
                if !vault.current(stamp) {
                    return;
                }
                match result {
                    Ok(bk) => match serde_json::to_string(&bk) {
                        Ok(json) => {
                            let download = api::local_mode()
                                .then(|| crate::vault_store::download_archive(&json));
                            backup_json.set(json);
                            status.set(match download{
                                Some(Ok(()))=>"Encrypted backup prepared. Verify the downloaded file or copy the JSON below.",
                                Some(Err(_))=>"Download unavailable. Copy the encrypted JSON below and store it safely.",
                                None=>"Encrypted backup generated below. Store it somewhere safe offline."
                            }.into());
                        }
                        Err(_) => status.set("Could not encode backup.".into()),
                    },
                    Err(e) => status.set(e),
                }
            }
            busy.set(false);
        });
    };

    let on_restore_backup = move |_| {
        let raw = backup_json.get_untracked();
        let recovery = use_recovery.get_untracked();
        let pw = if recovery {
            recovery_input.get_untracked().trim().to_owned()
        } else {
            passphrase.get_untracked()
        };
        if raw.trim().is_empty() || pw.is_empty() {
            status.set("Paste an encrypted backup and enter its credential above.".into());
            return;
        }
        busy.set(true);
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                match serde_json::from_str::<yearcraft_shared::vault::VaultBackup>(&raw) {
                    Ok(bk) => match {
                        let result = crate::vault_store::restore_user_backup(
                            vault, stamp, &bk, &pw, recovery,
                        )
                        .await;
                        if !vault.current(stamp) {
                            return;
                        }
                        result
                    } {
                        Ok((hdr, count)) => {
                            vault.header.set_value(Some(hdr));
                            if !vault.current(stamp) {
                                return;
                            }
                            vault.has_vault.set(true);
                            passphrase.set(String::new());
                            backup_json.set(String::new());
                            use_recovery.set(false);
                            recovery_input.set(String::new());
                            busy.set(false);
                            vault.lock();
                            let _ = status.try_set(format!(
                                "Restored {count} encrypted record(s). Unlock again."
                            ));
                            return;
                        }
                        Err(e) => status.set(e),
                    },
                    Err(_) => status.set("Invalid encrypted backup JSON.".into()),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = (raw, pw, recovery);
            busy.set(false);
        });
    };

    let on_wipe = move |_| {
        let Some(uid) = auth.user_id.get_untracked() else {
            return;
        };
        busy.set(true);
        #[cfg(feature = "hydrate")]
        let stamp = crate::vault_store::epoch();
        api::spawn(async move {
            #[cfg(feature = "hydrate")]
            if !vault.current(stamp) {
                return;
            }
            #[cfg(feature = "hydrate")]
            {
                if vault.user() != Ok(uid) {
                    return;
                }
                let result = crate::vault_store::wipe_user_vault(vault, stamp).await;
                if !vault.current(stamp) {
                    return;
                }
                match result {
                    Ok(n) => {
                        vault.reset_for_account(Some(uid));
                        generated_recovery.set(None);
                        backup_json.set(String::new());
                        status.set(format!("Deleted {n} encrypted local record(s) and vault header from this browser."));
                    }
                    Err(e) => status.set(e),
                }
            }
            #[cfg(not(feature = "hydrate"))]
            let _ = uid;
            busy.set(false);
        });
    };

    view! {
        <div class="yc-autorig-panel yc-mt-3">
            <div class="yc-row-between" style="flex-wrap:wrap;gap:8px">
                <div>
                    <div class="yc-eyebrow">"On-Device Encryption (Local-First)"</div>
                    <h3 class="yc-mt-1">"Encrypted Local Vault (AES-256-GCM + Argon2id)"</h3>
                </div>
                <span class="yc-badge yc-badge-accent">
                    {move || if vault.unlocked.get() { "Unlocked" } else if vault.has_vault.get() { "Locked" } else { "Not set up" }}
                </span>
            </div>
            <p class="yc-subtle yc-mt-1" style="font-size:0.8rem">
                "Personal records encrypted here never leave your device. Clearing browser storage permanently deletes unbacked-up local records — always keep an encrypted backup and your recovery key."
            </p>

            <Show when=move || generated_recovery.get().is_some()>
                <div class="yc-custom-upload-box yc-mt-2" style="border-color:var(--yc-warning)">
                    <strong style="font-size:0.82rem">"Save this one-time recovery key now:"</strong>
                    <code style="display:block;word-break:break-all;margin-top:6px;font-size:0.78rem">
                        {move || generated_recovery.get().unwrap_or_default()}
                    </code>
                    <button type="button" class="yc-btn yc-btn-sm yc-mt-2" on:click=move |_| generated_recovery.set(None)>"I have saved it"</button>
                </div>
            </Show>

            <div class="yc-cash-grid yc-mt-2">
                <label class="yc-field">
                    <span>"Vault passphrase (separate from login)"</span>
                    <input type="password" class="yc-input" autocomplete="off" prop:value=passphrase on:input=move |ev| passphrase.set(event_target_value(&ev))/>
                </label>
                <div class="yc-row" style="align-items:flex-end;flex-wrap:wrap;gap:8px">
                    <Show
                        when=move || vault.has_vault.get()
                        fallback=move || view! {
                            <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" disabled=unavailable on:click=on_create>"Create local vault"</button>
                        }
                    >
                        <Show
                            when=move || vault.unlocked.get()
                            fallback=move || view! {
                                <button type="button" class="yc-btn yc-btn-sm yc-btn-primary" disabled=unavailable on:click=on_unlock>"Unlock vault"</button>
                            }
                        >
                            <button type="button" class="yc-btn yc-btn-sm" disabled=unavailable on:click=move |_| { vault.lock(); status.set("Vault locked — key wiped from memory.".into()); }>"Lock now"</button>
                        </Show>
                    </Show>
                </div>
            </div>

            <Show when=move || vault.has_vault.get() && !vault.unlocked.get()>
                <details class="yc-mt-2">
                    <summary style="font-size:0.82rem">"Unlock with recovery key"</summary>
                    <div class="yc-row yc-mt-1" style="flex-wrap:wrap;gap:8px">
                        <input type="password" aria-label="Vault recovery key" autocomplete="off" class="yc-input" style="flex:1;min-width:200px" placeholder="64-character recovery key" prop:value=recovery_input on:input=move |ev| recovery_input.set(event_target_value(&ev))/>
                        <button type="button" class="yc-btn yc-btn-sm" disabled=unavailable on:click=on_unlock_recovery>"Recover vault"</button>
                    </div>
                </details>
            </Show>

            <Show when=move || vault.unlocked.get() || !vault.has_vault.get()>
                <details class="yc-mt-2">
                    <summary style="font-size:0.82rem">"Rotate passphrase, backup & local wipe"</summary>
                    <p>"Losing both your vault passphrase and recovery key makes even an encrypted backup unreadable. Resetting your sign-in password cannot recover it."</p>
                    <label><input type="checkbox" bind:checked=use_recovery/>"Restore using a recovery key"</label>
                    <Show when=move || use_recovery.get()><label>"Backup recovery key"<input type="password" autocomplete="off" class="yc-input" bind:value=recovery_input/></label></Show>
                    <div class="yc-stack yc-mt-2" style="gap:10px">
                        <div class="yc-row" style="flex-wrap:wrap;gap:8px">
                            <input type="password" class="yc-input" style="flex:1;min-width:200px" placeholder="New vault passphrase (10+ chars)" prop:value=new_passphrase on:input=move |ev| new_passphrase.set(event_target_value(&ev))/>
                            <button type="button" class="yc-btn yc-btn-sm" disabled=locked_or_busy on:click=on_rotate>"Rotate passphrase"</button>
                        </div>
                        <div class="yc-row" style="flex-wrap:wrap;gap:8px">
                            <button type="button" class="yc-btn yc-btn-sm" disabled=locked_or_busy on:click=on_export_backup>"Export encrypted backup"</button>
                            <button type="button" class="yc-btn yc-btn-sm" disabled=unavailable on:click=on_restore_backup>"Restore from JSON"</button>
                            <button type="button" class="yc-btn yc-btn-sm yc-btn-ghost" disabled=locked_or_busy on:click=on_wipe>"Delete local vault"</button>
                        </div>
                        <label class="yc-field">
                            <span>"Encrypted backup JSON"</span>
                            <textarea class="yc-input" rows="3" prop:value=backup_json on:input=move |ev| backup_json.set(event_target_value(&ev))></textarea>
                        </label>
                    </div>
                </details>
            </Show>

            <p role="status" class="yc-subtle yc-mt-2" style="font-size:0.8rem">
                {move || status.try_get().unwrap_or_default()}
            </p>
        </div>
    }
}
