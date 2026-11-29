//! Create dialog for the secrets list page: the scope path suggests the vault's
//! existing scopes and Kind picks from known kinds. Read value, Rotate and Delete live in
//! [`crate::pages::secret_actions`] so the secret's own page can share them.

use leptos::ev::MouseEvent;
use leptos::prelude::*;
use uf_product::components::Caption1;
use uf_product::components::SpacingSize;
use uf_product::primitives::{
    Button, ButtonAppearance, Combobox, ComboboxAppearance, ComboboxBind, ComboboxOption, Dialog,
    DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Flex, Input,
    InputAppearance, InputType, Select,
};

use crate::components::{ErrorBar, KeepsNotice, KeepsWhat};
use crate::server::VaultChoices;

#[component]
#[allow(clippy::too_many_lines)] // Orbital Dialog field markup
pub(super) fn CreateSecretDialog(
    open: RwSignal<bool>,
    new_name: RwSignal<String>,
    new_scope: RwSignal<String>,
    new_kind: RwSignal<String>,
    new_plaintext: RwSignal<String>,
    create_error: RwSignal<Option<ServerFnError>>,
    create_submitting: RwSignal<bool>,
    /// Scope paths and kinds already in the vault.
    choices: Signal<VaultChoices>,
    on_cancel: Callback<MouseEvent>,
    on_submit: Callback<MouseEvent>,
) -> impl IntoView {
    view! {
        <Dialog open=open>
            <DialogSurface>
                <div data-testid="neutrino-create-secret-dialog">
                <DialogBody>
                    <DialogTitle>"Create secret"</DialogTitle>
                    <DialogContent>
                        <Flex vertical=true gap=SpacingSize::Size120.flex_gap()>
                            <Field label="Name">
                                <div id="secrets-create-name" data-testid="neutrino-create-name">
                                    <Input bind=new_name appearance=InputAppearance::with_placeholder("my-api-token") />
                                </div>
                            </Field>
                            <Field label="Scope path">
                                <div id="secrets-create-scope" data-testid="neutrino-create-scope">
                                    <Combobox
                                        bind=ComboboxBind::new(new_scope, RwSignal::new(Vec::<String>::new()))
                                        appearance=ComboboxAppearance {
                                            placeholder: "/gluon/provider_account/...".to_string().into(),
                                            ..Default::default()
                                        }
                                    >
                                        {move || choices.get().scopes.into_iter().map(|scope| view! {
                                            <ComboboxOption text=scope />
                                        }).collect_view()}
                                    </Combobox>
                                </div>
                                <Caption1>"Apps find the secret by this path. It can't change later."</Caption1>
                            </Field>
                            <Field label="Kind">
                                <div id="secrets-create-kind" data-testid="neutrino-create-kind">
                                    <Select bind=new_kind>
                                        <option value="" disabled=true>"Choose a kind"</option>
                                        {move || choices.get().kinds.into_iter().map(|kind| view! {
                                            <option value=kind.clone()>{kind.clone()}</option>
                                        }).collect_view()}
                                    </Select>
                                </div>
                            </Field>
                            <Field label="Value">
                                <div id="secrets-create-plaintext" data-testid="neutrino-create-plaintext">
                                <Input
                                    bind=new_plaintext
                                    appearance=InputAppearance {
                                        input_type: Signal::from(InputType::Password),
                                        placeholder: "secret value".into(),
                                        ..Default::default()
                                    }
                                />
                                </div>
                                <Caption1>"Sealed as soon as you create it. Nobody sees it again without Read the value access."</Caption1>
                            </Field>
                            <KeepsNotice what=KeepsWhat::Create />
                            <ErrorBar error=create_error testid="neutrino-create-error" />
                        </Flex>
                    </DialogContent>
                    <DialogActions>
                        <div id="secrets-create-cancel" data-testid="neutrino-create-cancel">
                            <Button appearance=ButtonAppearance::Secondary on_click=on_cancel>
                                "Cancel"
                            </Button>
                        </div>
                        <div id="secrets-create-submit" data-testid="neutrino-create-submit">
                        <Button
                            appearance=ButtonAppearance::Primary
                            on_click=on_submit
                            disabled=Signal::derive(move || create_submitting.get())
                        >
                            {move || if create_submitting.get() { "Creating…" } else { "Create secret" }}
                        </Button>
                        </div>
                    </DialogActions>
                </DialogBody>
                </div>
            </DialogSurface>
        </Dialog>
    }
}
