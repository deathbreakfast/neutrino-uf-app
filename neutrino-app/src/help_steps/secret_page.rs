//! Spotlight steps for one secret's page (`/secrets/:id`).

use leptos::prelude::*;
use uf_help_macros::help_spotlight_step;

use super::help_stack;

/// Name, version and scope path.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-title",
    title = "One secret",
    spotlight = "secret-page-title",
    position = "bottom",
    order = 10
)]
#[component]
pub fn SecretPageTitleHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-title",
        "Apps find this secret by the scope path under its name. The badge is the version Read value returns.",
        None,
        &[],
    )
}

/// Header actions.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-actions",
    title = "What you can do",
    spotlight = "secret-page-actions",
    position = "bottom",
    order = 20
)]
#[component]
pub fn SecretPageActionsHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-actions",
        "Only the actions your access allows appear here. Rename and Delete secret are in the ⋯ menu.",
        Some("If you can see the secret but not read it, ask its owner with Request Read the value."),
        &[],
    )
}

/// Details card.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-details",
    title = "Details",
    spotlight = "secret-page-details",
    position = "top",
    order = 60
)]
#[component]
pub fn SecretPageDetailsHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-details",
        "Who owns it, who created and last changed it, and when. Owners and people with See activity also see the last read.",
        Some("Hover any time to see it in UTC."),
        &[],
    )
}

/// Versions tab.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-versions",
    title = "Versions",
    spotlight = "secret-page-versions",
    position = "top",
    order = 70
)]
#[component]
pub fn SecretPageVersionsHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-versions",
        "Each rotate adds a version. Older values stay sealed; nobody can read them from here.",
        None,
        &[],
    )
}

/// Activity tab.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-activity",
    title = "Activity",
    spotlight = "secret-page-tabs",
    position = "bottom",
    order = 80
)]
#[component]
pub fn SecretPageActivityHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-activity",
        "Activity lists who read the value, who tried to and why it was refused, and every change to it or its access.",
        Some("Only the secret's owners, and people they give See activity, have this tab."),
        &[],
    )
}

/// Access tab.
#[help_spotlight_step(
    route = "/secrets/:id",
    feature_highlight = "secret-page-access",
    title = "Access",
    spotlight = "secret-page-tabs",
    position = "bottom",
    order = 90
)]
#[component]
pub fn SecretPageAccessHelp() -> impl IntoView {
    help_stack(
        "help-step-secret-page-access",
        "Owners give and remove access here, the same way as on the Access page.",
        None,
        &[],
    )
}
