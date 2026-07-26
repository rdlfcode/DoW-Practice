//! localStorage persistence.
//!
//! Every read goes through [`SavedState::load`], which already treats unparseable or
//! wrong-version blobs as "start fresh" rather than panicking — see `dow-core`'s docs on why
//! that matters more than preserving a corrupt value.

use dow_core::SavedState;

const STORAGE_KEY: &str = "dow-practice-v1";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

pub fn load() -> SavedState {
    let Some(storage) = storage() else {
        return SavedState::default();
    };
    match storage.get_item(STORAGE_KEY) {
        Ok(Some(raw)) => SavedState::load(&raw),
        _ => SavedState::default(),
    }
}

pub fn save(state: &SavedState) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(STORAGE_KEY, &state.save());
    }
}

pub fn clear() {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(STORAGE_KEY);
    }
}
