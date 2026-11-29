//! Rename: the name and kind can change, the scope path can't, because apps find
//! the secret by it.

use leptos::prelude::*;
use uf_product::components::Caption1;
use uf_product::primitives::*;

use crate::components::ErrorBar;
use crate::pages::step_up::{spawn_with_step_up, StepUpAsk, StepUpCall};
use crate::server::{list_vault_choices, rename_vault_secret, VaultSecretRow, KNOWN_KINDS};

/// Kinds for the Select: the known and in-use kinds, plus the secret's own.
fn kind_options(mut kinds: Vec<String>, current: &str) -> Vec<String> {
    if kinds.is_empty() {
        kinds = KNOWN_KINDS.iter().map(ToString::to_string).collect();
    }
    if !current.is_empty() && !kinds.iter().any(|k| k == current) {
        kinds.push(current.to_string());
        kinds.sort();
    }
    kinds
}

#[component]
#[allow(clippy::too_many_lines)] // Orbital Dialog field markup
pub(super) fn RenameDialog(
    /// Open flag.
    open: RwSignal<bool>,
    /// The secret to rename.
    #[prop(into)]
    target: Signal<Option<VaultSecretRow>>,
    /// Runs after the new name is saved.
    on_saved: Callback<()>,
) -> impl IntoView {
    let name = RwSignal::new(String::new());
    let kind = RwSignal::new(String::new());
    let scope = RwSignal::new(String::new());
    let error = RwSignal::new(Option::<ServerFnError>::None);
    let saving = RwSignal::new(false);
    let kinds = LocalResource::new(move || {
        let is_open = open.get();
        async move {
            if is_open {
                list_vault_choices()
                    .await
                    .map(|c| c.kinds)
                    .unwrap_or_default()
            } else {
                Vec::new()
            }
        }
    });

    // Each opening starts from the secret as it is now.
    Effect::watch(
        move || open.get(),
        move |is_open, _, _| {
            if *is_open {
                if let Some(row) = target.get_untracked() {
                    name.set(row.name);
                    kind.set(row.kind);
                    scope.set(row.scope_path);
                }
                error.set(None);
            }
        },
        false,
    );

    let title = move || {
        target.with(|t| {
            t.as_ref()
                .map_or_else(|| "Rename".to_string(), |r| format!("Rename {}", r.name))
        })
    };
    let on_save = move |_| {
        let Some(row) = target.get_untracked() else {
            return;
        };
        let new_name = name.get_untracked();
        let new_kind = kind.get_untracked();
        let call = StepUpCall::new(
            error,
            saving,
            Callback::new(move |()| {
                open.set(false);
                on_saved.run(());
            }),
        );
        spawn_with_step_up(
            StepUpAsk::vault(format!("rename {}", row.name)),
            call,
            move || rename_vault_secret(row.id.clone(), new_name.clone(), new_kind.clone()),
        );
    };

    view! {
        <Dialog open=open>
            <DialogSurface>
                <div data-testid="neutrino-rename-dialog">
                <DialogBody>
                    <DialogTitle>{title}</DialogTitle>
                    <DialogContent>
                        <Flex vertical=true gap=FlexGap::Medium>
                            <Field label="Name">
                                <div data-testid="neutrino-rename-name">
                                    <Input bind=name />
                                </div>
                            </Field>
                            <Field label="Kind">
                                <div data-testid="neutrino-rename-kind">
                                    <Select bind=kind>
                                        {move || {
                                            let current = kind.get_untracked();
                                            let loaded = kinds.get().unwrap_or_default();
                                            kind_options(loaded, &current).into_iter().map(|k| view! {
                                                <option value=k.clone() selected=k == current>{k.clone()}</option>
                                            }).collect_view()
                                        }}
                                    </Select>
                                </div>
                            </Field>
                            <Field label="Scope path">
                                <div data-testid="neutrino-rename-scope">
                                    <Input
                                        bind=scope
                                        appearance=InputAppearance {
                                            disabled: Signal::from(true),
                                            ..Default::default()
                                        }
                                    />
                                </div>
                                <Caption1>
                                    "Apps find this secret by its scope path, so it can't change. To move it, create a new secret there."
                                </Caption1>
                            </Field>
                            <ErrorBar error=error testid="neutrino-rename-error" />
                        </Flex>
                    </DialogContent>
                    <DialogActions>
                        <Button
                            appearance=ButtonAppearance::Secondary
                            disabled=Signal::derive(move || saving.get())
                            on_click=Callback::new(move |_| open.set(false))
                        >
                            "Cancel"
                        </Button>
                        <div data-testid="neutrino-rename-save">
                            <Button
                                appearance=ButtonAppearance::Primary
                                disabled=Signal::derive(move || saving.get())
                                on_click=Callback::new(on_save)
                            >
                                {move || if saving.get() { "Saving…" } else { "Save" }}
                            </Button>
                        </div>
                    </DialogActions>
                </DialogBody>
                </div>
            </DialogSurface>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::kind_options;

    #[test]
    fn the_secrets_own_kind_is_always_offered_happy() {
        let kinds = kind_options(vec!["db_password".into()], "token");
        assert_eq!(kinds, vec!["db_password", "token"]);
    }

    #[test]
    fn no_loaded_kinds_falls_back_to_known_kinds_sad() {
        let kinds = kind_options(Vec::new(), "db_password");
        assert!(kinds.contains(&"smtp_password".to_string()));
        assert_eq!(kinds.iter().filter(|k| *k == "db_password").count(), 1);
    }
}
