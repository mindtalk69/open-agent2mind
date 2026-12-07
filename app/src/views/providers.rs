//! Providers destination. Stub: replaced by its own task; the shell wiring and view id stay.

use gpui_kit::{prelude::*, *};

use super::placeholder::Placeholder;
use crate::state::AppState;

pub struct ProvidersView;

impl ProvidersView {
    pub fn new(_state: &Entity<AppState>, _window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for ProvidersView {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Placeholder::new("view-providers", "Providers")
    }
}
