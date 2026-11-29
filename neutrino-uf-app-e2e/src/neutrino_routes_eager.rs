//! Eager `/secrets` routes — no Lazy (hydrate_body panics with nested Lazy).

use leptos::prelude::*;
use leptos_router::{
    components::{ParentRoute, Route},
    path,
};
use neutrino_app::{
    AclManagePage, NeutrinoVerifiedGuardRouteView, SecretDetailPage, SecretsListPage,
};

/// Same paths as production [`neutrino_app::NeutrinoRoutes`], without `Lazy`.
#[component(transparent)]
pub fn NeutrinoRoutesEager() -> impl leptos_router::MatchNestedRoutes + Clone {
    neutrino_app::ensure_help_steps_linked();
    view! {
        <ParentRoute path=path!("secrets") view=NeutrinoVerifiedGuardRouteView>
            <Route path=path!("") view=SecretsListPage />
            <Route path=path!("acl") view=AclManagePage />
            <Route path=path!(":id") view=SecretDetailPage />
        </ParentRoute>
    }
    .into_inner()
}
