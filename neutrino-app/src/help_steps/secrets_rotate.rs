//! Rotate action and dialog spotlight steps (`/secrets/:id`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::{help_stack, SecretsTourDialogs};

fn open_rotate_teaching() {
    if let Some(dialogs) = use_context::<SecretsTourDialogs>() {
        dialogs.rotate_open.set(true);
    }
}

/// Rotate, in the secret page's header.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secrets-rotate",
    title = "Rotate a value",
    spotlight = "secret-page-actions",
    position = "bottom",
    order = 190
)]
#[component]
pub fn SecretsRotateHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-rotate",
        "Stores a new value as the next version, after a leak or a planned key swap. Apps get it the next time they read the secret.",
        None,
        &[],
    )
}

/// Rotate dialog: the new value.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secrets-rotate-plaintext",
    title = "New value",
    spotlight = "secrets-rotate-plaintext",
    position = "bottom",
    order = 200
)]
#[component]
pub fn SecretsRotatePlaintextHelp() -> impl IntoView {
    Effect::new(move |_| {
        open_rotate_teaching();
    });
    help_stack(
        "help-step-secrets-rotate-plaintext",
        "Paste the new value. It's sealed as soon as you save.",
        None,
        &[],
    )
}

/// Rotate dialog: submit.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secrets-rotate-submit",
    title = "Save rotation",
    spotlight = "secrets-rotate-submit",
    position = "top",
    order = 210
)]
#[component]
pub fn SecretsRotateSubmitHelp() -> impl IntoView {
    Effect::new(move |_| {
        open_rotate_teaching();
    });
    help_stack(
        "help-step-secrets-rotate-submit",
        "The old value stays sealed in Versions; Read value only ever returns the current one.",
        None,
        &[],
    )
}
