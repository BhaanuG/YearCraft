//! Browser-only fixture. No route or test trigger is added to the application.
use leptos::prelude::*;
use leptos_router::components::Router;
use yearcraft_web::{components::AuthModal, AuthState};

#[wasm_bindgen::prelude::wasm_bindgen]
pub fn mount_dialog() {
    leptos::mount::mount_to_body(|| {
        let auth = AuthState::new();
        provide_context(auth);
        view! {<Router>
            <button on:click=move |_| auth.auth_modal_open.set(true)>"Open account"</button>
            <AuthModal/>
        </Router>}
    });
}
