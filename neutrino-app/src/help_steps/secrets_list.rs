//! Spotlight steps for the secrets list (`/secrets`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::help_stack;

/// Centered intro: what Neutrino holds and the words the app uses.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-intro",
    title = "Welcome to Neutrino",
    order = 10
)]
#[component]
pub fn SecretsIntroHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-intro",
        "Neutrino keeps the passwords and tokens your apps use, sealed. Anyone you let see a secret sees its name and history; reading the value is a separate step, and every read is recorded.",
        None,
        &[
            "Secret: one named password or token",
            "Version: each stored value; Rotate adds one",
            "Read value: shows the current value, and records that you read it",
        ],
    )
}

/// Page title.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-page-title",
    title = "Secrets",
    spotlight = "secrets-page-title",
    position = "bottom",
    order = 20
)]
#[component]
pub fn SecretsPageTitleHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-page-title",
        "Every secret you can see is listed here. Open one to rotate, rename or delete it, see its versions, and check who read it.",
        None,
        &[],
    )
}

/// Create secret button.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-create",
    title = "Add a secret",
    spotlight = "secrets-create-button",
    position = "left",
    order = 40
)]
#[component]
pub fn SecretsCreateHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-create",
        "Store a new password or token. You become its owner and can give others access.",
        None,
        &[],
    )
}

/// The table: search, filters and rows that open a secret.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-table",
    title = "Find a secret",
    spotlight = "secrets-table",
    position = "top",
    order = 50
)]
#[component]
pub fn SecretsTableHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-table",
        "Search by name, scope path or kind, or filter by a column. Click a row to open that secret's page.",
        Some("Changed shows who stored the current value. Hover a time to see it in UTC."),
        &[],
    )
}

/// Left-nav Secrets link.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-nav-secrets",
    title = "Secrets in the menu",
    spotlight = "secrets-nav-secrets",
    position = "right",
    order = 240
)]
#[component]
pub fn SecretsNavSecretsHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-nav-secrets",
        "Comes back to this list from any secret's page.",
        None,
        &[],
    )
}

/// Left-nav Access link.
#[help_spotlight_step(
    route = "/secrets",
    feature_highlight = "secrets-nav-acl",
    title = "Access in the menu",
    spotlight = "secrets-nav-acl",
    position = "right",
    order = 250
)]
#[component]
pub fn SecretsNavAclHelp() -> impl IntoView {
    help_stack(
        "help-step-secrets-nav-acl",
        "Give and remove access to any secret you own, one secret at a time.",
        Some("Help, then Replay, restarts this page's tour."),
        &[],
    )
}
