use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};
use uuid::Uuid;
use yearcraft_shared::Note;

const PREFIX: &str = "yearcraft.pending-note.v2.";
const LEGACY: &str = "yearcraft.pending-note.v1";
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}
fn keys(store: &web_sys::Storage) -> Vec<String> {
    (0..store.length().unwrap_or_default())
        .filter_map(|i| store.key(i).ok().flatten())
        .filter(|s| s.starts_with(PREFIX))
        .collect()
}
fn legacy() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}
pub fn clear() {
    if let Some(store) = storage() {
        for k in keys(&store) {
            let _ = store.remove_item(&k);
        }
    }
    if let Some(store) = legacy() {
        let _ = store.remove_item(LEGACY);
    }
}
pub fn remove(id: &str) {
    if id == LEGACY {
        if let Some(store) = legacy() {
            let _ = store.remove_item(id);
        }
    } else if id.starts_with(PREFIX) {
        if let Some(store) = storage() {
            let _ = store.remove_item(id);
        }
    }
}
pub fn persist(key: &[u8; 32], note: &Note) -> Option<String> {
    let mut iv = [0u8; 12];
    web_sys::window()?
        .crypto()
        .ok()?
        .get_random_values_with_u8_array(&mut iv)
        .ok()?;
    let msg = serde_json::to_vec(note).ok()?;
    let bytes = Aes256Gcm::new_from_slice(key)
        .ok()?
        .encrypt(&iv.into(), msg.as_slice())
        .ok()?;
    let id = format!("{PREFIX}{}", Uuid::new_v4());
    let record = (iv, bytes);
    storage()?
        .set_item(&id, &serde_json::to_string(&record).ok()?)
        .ok()?;
    Some(id)
}
fn decode(key: &[u8; 32], raw: &str) -> Option<Note> {
    let (iv, bytes): ([u8; 12], Vec<u8>) = serde_json::from_str(raw).ok()?;
    let plain = Aes256Gcm::new_from_slice(key)
        .ok()?
        .decrypt(&iv.into(), bytes.as_slice())
        .ok()?;
    serde_json::from_slice(&plain).ok()
}
pub fn recover(key: &[u8; 32]) -> Vec<(String, Note)> {
    let mut out = Vec::new();
    if let Some(note) = legacy()
        .and_then(|s| s.get_item(LEGACY).ok().flatten())
        .and_then(|r| decode(key, &r))
    {
        out.push((LEGACY.into(), note))
    }
    if let Some(store) = storage() {
        for id in keys(&store) {
            if let Ok(Some(raw)) = store.get_item(&id) {
                if let Some(note) = decode(key, &raw) {
                    out.push((id, note))
                }
            }
        }
    }
    out
}
