//! Read value and its dialog (`/secrets`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::{help_stack, SecretsTourDialogs};

fn open_reveal_teaching() {
    if let Some(dialogs) = use_context::<SecretsTourDialogs>() {
        dialogs.reveal_open.set(true);
    }
}

/// Read value row button.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-reveal",
    title = "Read a value",
    spotlight = "secrets-action-reveal",
    position = "left",
    order = 160
)]
#[component]
pub fn SecretsRevealHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-reveal",
        "Shows the current value after you confirm with your authenticator code. Neutrino records the read.",
        None,
        &[],
    )
}

/// Read value dialog value region (empty during the tour; it never reads by itself).
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-reveal-value",
    title = "The value",
    spotlight = "secrets-reveal-plaintext",
    position = "top",
    order = 170
)]
#[component]
pub fn SecretsRevealValueHelp() -> impl IntoView {
    Effect::new(move |_| {
        open_reveal_teaching();
    });
    help_stack(
        "help-step-secrets-reveal-value",
        "The value shows here as text for a minute, then hides. Copy it if you need it.",
        Some("The tour opens the dialog empty; it never reads a value."),
        &[],
    )
}

/// Read value dialog Close.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-reveal-close",
    title = "Done",
    spotlight = "secrets-reveal-close",
    position = "top",
    order = 180
)]
#[component]
pub fn SecretsRevealCloseHelp() -> impl IntoView {
    Effect::new(move |_| {
        open_reveal_teaching();
    });
    help_stack(
        "help-step-secrets-reveal-close",
        "Done closes the dialog and clears the value from the screen.",
        None,
        &[],
    )
}
