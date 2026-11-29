//! Secrets list page: the vault as a DataTable, a scope filter from
//! `?scope_prefix=`, Create secret and Read value. Rotate and Delete live on the
//! secret's own page.

mod dialogs;
mod table;

pub(crate) use table::secret_href;

use dialogs::CreateSecretDialog;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_query_map};
use orbital_core_components::{Tag, TagAppearance, TagSize};
use table::SecretsTable;
use uf_product::components::{Caption1, ContentContainer, SpacingSize, Title3};
use uf_product::primitives::{
    Button, ButtonAppearance, Flex, FlexAlign, FlexGap, FlexJustify, FlexWrap, MessageBar,
    MessageBarActions, MessageBarBody, MessageBarIntent, MessageBarLayout, MessageBarTitle,
};

use crate::components::RequestAccessButton;
use crate::help_steps::SecretsTourDialogs;
use crate::pages::secret_actions::ReadValueDialog;
use crate::pages::step_up::{spawn_with_fresh_totp, spawn_with_step_up, StepUpAsk, StepUpCall};
use crate::server::{
    create_vault_secret, get_vault_abilities, list_vault_choices, list_vault_secrets,
    reveal_vault_secret, RevealedVaultSecret, VaultChoices, VaultSecretRow,
};

/// The `scope_prefix` query value, trimmed; `None` when absent or blank.
fn scope_prefix_from(raw: Option<String>) -> Option<String> {
    raw.map(|p| p.trim().to_string()).filter(|p| !p.is_empty())
}

#[component]
/// Lists the vault's secrets; each row opens the secret's page.
#[allow(clippy::too_many_lines)] // dialog signal graph lives with the page shell
pub fn SecretsListPage() -> impl IntoView {
    let query = use_query_map();
    let navigate = use_navigate();
    let scope_prefix = Memo::new(move |_| scope_prefix_from(query.with(|q| q.get("scope_prefix"))));

    let refresh_trigger = RwSignal::new(0u32);
    let secrets = Resource::new(
        move || (refresh_trigger.get(), scope_prefix.get()),
        |(_, prefix)| list_vault_secrets(prefix),
    );
    let abilities = Resource::new(|| (), |()| get_vault_abilities());
    // Set from an Effect so the server render and the first client render agree
    // (both start without Create); reading the resource here outside a
    // Transition would hydrate different markup than the server sent.
    let can_write_flag = RwSignal::new(false);
    Effect::new(move |_| {
        can_write_flag.set(
            abilities
                .get()
                .is_some_and(|a| a.is_ok_and(|a| a.can_write)),
        );
    });
    let can_write = Signal::from(can_write_flag);

    let create_open = RwSignal::new(false);
    let new_name = RwSignal::new(String::new());
    let new_scope = RwSignal::new(String::new());
    let new_kind = RwSignal::new(String::new());
    let new_plaintext = RwSignal::new(String::new());
    let create_error = RwSignal::new(Option::<ServerFnError>::None);
    let create_submitting = RwSignal::new(false);
    // Loaded the first time the dialog opens, so the list itself doesn't wait on it.
    let choices = LocalResource::new(move || {
        let open = create_open.get();
        async move {
            if open {
                list_vault_choices().await.ok()
            } else {
                None
            }
        }
    });
    let loaded_choices = RwSignal::new(VaultChoices::default());
    Effect::new(move |_| {
        if let Some(Some(c)) = choices.get() {
            loaded_choices.set(c);
        }
    });

    let reveal_open = RwSignal::new(false);
    let reveal_target = RwSignal::new(Option::<VaultSecretRow>::None);
    let reveal_b64 = RwSignal::new(String::new());
    let reveal_error = RwSignal::new(Option::<ServerFnError>::None);
    let reveal_loading = RwSignal::new(false);

    provide_context(SecretsTourDialogs {
        create_open,
        reveal_open,
        rotate_open: RwSignal::new(false),
        delete_open: RwSignal::new(false),
    });

    let open_create = Callback::new(move |()| {
        create_error.set(None);
        create_open.set(true);
    });

    let on_cancel_create = move |_| {
        create_open.set(false);
        create_error.set(None);
        new_plaintext.set(String::new());
    };

    let after_create = {
        let navigate = navigate.clone();
        Callback::new(move |row: VaultSecretRow| {
            create_open.set(false);
            new_plaintext.set(String::new());
            navigate(&secret_href(&row.id), Default::default());
        })
    };
    let on_submit_create = move |_| {
        let name = new_name.get_untracked();
        let scope_path = new_scope.get_untracked();
        let kind = new_kind.get_untracked();
        let plaintext = new_plaintext.get_untracked();
        let call = StepUpCall::new(create_error, create_submitting, after_create);
        let ask = if name.trim().is_empty() {
            StepUpAsk::vault("store this secret")
        } else {
            StepUpAsk::vault(format!("store {}", name.trim()))
        };
        spawn_with_step_up(ask, call, move || {
            create_vault_secret(
                name.clone(),
                scope_path.clone(),
                kind.clone(),
                plaintext.clone(),
            )
        });
    };

    let read_value = Callback::new(move |row: VaultSecretRow| {
        reveal_b64.set(String::new());
        let call = StepUpCall::new(
            reveal_error,
            reveal_loading,
            Callback::new(move |mut p: RevealedVaultSecret| {
                reveal_b64.set(std::mem::take(&mut p.plaintext_b64));
            }),
        );
        spawn_with_fresh_totp(
            StepUpAsk::vault(format!("read {}", row.name)),
            call,
            move |totp_code| reveal_vault_secret(row.id.clone(), totp_code),
        );
    });

    let on_reveal_row = Callback::new(move |row: VaultSecretRow| {
        reveal_target.set(Some(row.clone()));
        reveal_error.set(None);
        reveal_open.set(true);
        read_value.run(row);
    });

    let clear_scope = move |_| navigate("/secrets", Default::default());

    view! {
        <div data-testid="neutrino-secrets-list-page">
        <ContentContainer>
            <Flex vertical=true gap=SpacingSize::Size240.flex_gap()>
                <Flex justify=FlexJustify::SpaceBetween align=FlexAlign::Center gap=FlexGap::Medium wrap=FlexWrap::Wrap>
                    <div id="secrets-page-title">
                        <Flex vertical=true gap=FlexGap::Small>
                            <Title3>"Secrets"</Title3>
                            <Caption1>
                                {move || if can_write.get() {
                                    "The passwords and tokens your apps use. Open one to see its versions, activity and who has access."
                                } else {
                                    "You can see these secrets but not their values. Open one to find out who can give you access."
                                }}
                            </Caption1>
                        </Flex>
                    </div>
                    <Show when=move || can_write.get()>
                        <div id="secrets-create-button" data-testid="neutrino-create-secret-btn">
                            <Button
                                appearance=ButtonAppearance::Primary
                                on_click=Callback::new(move |_| open_create.run(()))
                            >
                                "Create secret"
                            </Button>
                        </div>
                    </Show>
                </Flex>

                <Transition fallback=|| ()>
                    {move || abilities.get().map(|a| {
                        matches!(a, Ok(a) if !a.can_write).then(|| view! {
                            <div data-testid="neutrino-ask-create-bar">
                                <MessageBar intent=MessageBarIntent::Info layout=MessageBarLayout::Multiline>
                                    <MessageBarBody>
                                        <MessageBarTitle>"Adding secrets needs SecretsWrite"</MessageBarTitle>
                                        "Request it, or ask someone who can add secrets to store this one for you."
                                    </MessageBarBody>
                                    <MessageBarActions>
                                        <RequestAccessButton permission="SecretsWrite".to_string() />
                                    </MessageBarActions>
                                </MessageBar>
                            </div>
                        })
                    })}
                </Transition>

                {move || {
                    let clear_scope = clear_scope.clone();
                    scope_prefix.get().map(move |prefix| view! {
                    <div data-testid="neutrino-scope-filter">
                        <Flex gap=FlexGap::Small align=FlexAlign::Center wrap=FlexWrap::Wrap>
                            <Caption1>"Showing secrets under"</Caption1>
                            <Tag
                                appearance=TagAppearance::Brand
                                size=TagSize::Small
                                dismissible=true
                                dismiss_label="Show every secret"
                                on_dismiss=clear_scope
                            >
                                {prefix}
                            </Tag>
                        </Flex>
                    </div>
                })
                }}

                <CreateSecretDialog
                    open=create_open
                    new_name=new_name
                    new_scope=new_scope
                    new_kind=new_kind
                    new_plaintext=new_plaintext
                    create_error=create_error
                    create_submitting=create_submitting
                    choices=loaded_choices.into()
                    on_cancel=Callback::new(on_cancel_create)
                    on_submit=Callback::new(on_submit_create)
                />
                <ReadValueDialog
                    open=reveal_open
                    target=reveal_target
                    value_b64=reveal_b64
                    loading=reveal_loading
                    error=reveal_error
                    on_read_again=read_value
                />

                <SecretsTable
                    secrets=secrets
                    can_write=can_write
                    on_reveal=on_reveal_row
                    on_create=open_create
                />
            </Flex>
        </ContentContainer>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::scope_prefix_from;

    #[test]
    fn scope_prefix_is_trimmed_happy() {
        assert_eq!(
            scope_prefix_from(Some(" /gluon/ ".into())).as_deref(),
            Some("/gluon/")
        );
    }

    #[test]
    fn blank_scope_prefix_means_every_secret_sad() {
        assert_eq!(scope_prefix_from(None), None);
        assert_eq!(scope_prefix_from(Some("  ".into())), None);
    }
}
