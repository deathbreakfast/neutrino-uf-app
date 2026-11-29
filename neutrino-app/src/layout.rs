//! Orbital shell layout for the Neutrino app (`NeutrinoAppLayout`).
//!
//! Wraps routed pages with the Unified Field app bar, auth menu, and left nav.
//! Mount via [`crate::NeutrinoVerifiedGuardRouteView`] inside [`crate::NeutrinoRoutes`].

use lepton_shell::AppBarUserMenu;
use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_location;
use uf_integrations::{
    ShellAppBar, ShellAuthMenu, ShellLeftNav, UnifiedFieldAppBar, UnifiedFieldShellLayout,
};
use uf_product::components::{
    Navigation, NavigationBody, NavigationConfig, NavigationLink, NavigationMaterial,
};

use crate::AppMetadata;

/// Shell layout for the Neutrino app: app bar + left nav wrapping the routed page [`Outlet`].
#[component]
pub fn NeutrinoAppLayout() -> impl IntoView {
    let app_name = AppMetadata::name().to_string();
    let selected_value = RwSignal::new(None::<String>);
    let open_categories = RwSignal::new(Vec::<String>::new());
    // A secret's own page (`/secrets/:id`) belongs under Secrets in the nav.
    let location = use_location();
    Effect::new(move |_| {
        if is_secret_page(&location.pathname.get()) {
            selected_value.set(Some("/secrets".to_string()));
        }
    });

    view! {
        <div data-testid="neutrino-app-root">
        <UnifiedFieldShellLayout>
            <ShellAppBar slot>
                <UnifiedFieldAppBar
                    app_name=app_name
                    app_id=AppMetadata::id()
                    homepage_url="/".to_string()
                >
                    <ShellAuthMenu slot:auth_menu>
                        <AppBarUserMenu />
                    </ShellAuthMenu>
                </UnifiedFieldAppBar>
            </ShellAppBar>
            <ShellLeftNav slot>
                <Navigation config=NavigationConfig::new().with_selected_value(selected_value).with_open_categories(open_categories)>
                    <NavigationMaterial slot />
                    <NavigationBody slot>
                        <div id="secrets-nav-secrets">
                            <NavigationLink path="/secrets" value="/secrets" icon=icondata::AiKeyOutlined exact=true test_id="nav-secrets">"Secrets"</NavigationLink>
                        </div>
                        <div id="secrets-nav-acl">
                            <NavigationLink path="/secrets/acl" value="/secrets/acl" icon=icondata::AiTeamOutlined test_id="nav-secrets-acl">"Access"</NavigationLink>
                        </div>
                    </NavigationBody>
                </Navigation>
            </ShellLeftNav>
            <Outlet />
        </UnifiedFieldShellLayout>
        </div>
    }
}

/// `/secrets/<id>`, but not the list or the Access page.
fn is_secret_page(path: &str) -> bool {
    path.strip_prefix("/secrets/")
        .is_some_and(|rest| !rest.is_empty() && rest != "acl" && !rest.contains('/'))
}

#[cfg(test)]
mod tests {
    use super::is_secret_page;

    #[test]
    fn secret_pages_select_secrets_happy() {
        assert!(is_secret_page("/secrets/abc-123"));
    }

    #[test]
    fn list_and_access_are_not_secret_pages_sad() {
        assert!(!is_secret_page("/secrets"));
        assert!(!is_secret_page("/secrets/"));
        assert!(!is_secret_page("/secrets/acl"));
    }
}
