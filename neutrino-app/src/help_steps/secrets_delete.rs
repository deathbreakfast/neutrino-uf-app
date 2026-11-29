//! Delete action and dialog spotlight steps (`/secrets/:id`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::{help_stack, SecretsTourDialogs};

fn open_delete_teaching() {
    if let Some(dialogs) = use_context::<SecretsTourDialogs>() {
        dialogs.delete_open.set(true);
    }
}

/// Delete secret, in the secret page's ⋯ menu.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secrets-delete",
    title = "Delete a secret",
    spotlight = "secret-page-actions",
    position = "bottom",
    order = 220
)]
#[component]
pub fn SecretsDeleteHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-delete",
        "Delete secret is in the ⋯ menu, next to Rename. Prefer Rotate when apps still need a value at this scope path.",
        None,
        &[],
    )
}

/// Delete dialog confirm.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secrets-delete-confirm",
    title = "Confirm delete",
    spotlight = "secrets-delete-confirm",
    position = "top",
    order = 230
)]
#[component]
pub fn SecretsDeleteConfirmHelp() -> impl IntoView {
    Effect::new(move |_| {
        open_delete_teaching();
    });
    help_stack(
        "help-step-secrets-delete-confirm",
        "Typing the name confirms it. Every version goes; the activity stays, with your name on the delete.",
        None,
        &[],
    )
}
