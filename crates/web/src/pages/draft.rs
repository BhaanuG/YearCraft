use aes_gcm::{aead::Aead, Aes256Gcm, KeyInit};
use yearcraft_shared::Note;
const KEY: &str = "yearcraft.pending-note.v1";
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}
pub fn clear() {
    if let Some(store) = storage() {
        let _ = store.remove_item(KEY);
    }
}
pub fn persist(key: &[u8; 32], note: &Note) -> Option<()> {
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
    storage()?
        .set_item(KEY, &serde_json::to_string(&(iv, bytes)).ok()?)
        .ok()
}
pub fn recover(key: &[u8; 32]) -> Option<Note> {
    let raw = storage()?.get_item(KEY).ok()??;
    let (iv, bytes): ([u8; 12], Vec<u8>) = serde_json::from_str(&raw).ok()?;
    let plain = Aes256Gcm::new_from_slice(key)
        .ok()?
        .decrypt(&iv.into(), bytes.as_slice())
        .ok()?;
    serde_json::from_slice(&plain).ok()
}
