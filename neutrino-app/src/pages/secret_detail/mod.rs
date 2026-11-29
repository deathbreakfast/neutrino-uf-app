//! The secret's own page at `/secrets/:id`: breadcrumb, name, version and scope,
//! the actions the caller holds, a Details card, then Versions, Activity (owners
//! and See activity holders) and Access (owners) tabs.
//!
//! Switching tabs or opening a dialog never reloads the page: the selected tab is
//! a local signal outside every resource key, and the dialogs sit outside the
//! page's `Transition`. Only a saved rotate or rename refetches, and the
//! `Transition` keeps the loaded page on screen while it does.

mod activity;
mod rename;
mod versions;

use activity::ActivityTab;
use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_params_map};
use orbital_core_components::Title2;
use rename::RenameDialog;
use uf_product::components::{Caption1, ContentContainer, EmptyState, SkeletonItemSize};
use uf_product::primitives::*;
use versions::VersionsTab;

use crate::components::{error_copy, ErrorCopyBar};
use crate::help_steps::SecretsTourDialogs;
use crate::pages::access::AccessCard;
use crate::pages::secret_actions::{
    DeleteDialog, NotifyFailed, NotifyFailedBar, ReadValueDialog, RotateDialog,
};
use crate::pages::step_up::{spawn_with_fresh_totp, StepUpAsk, StepUpCall};
use crate::server::{
    error_tags, get_secret_page, request_secret_reveal, reveal_vault_secret, LastRead,
    RevealedVaultSecret, RotateOutcome, SecretPageData, VaultSecretRow, WhoWhen,
};

/// "Mara Lindqvist", "Mara Lindqvist and Kenji Watanabe", "A, B and C".
fn names_list(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// The View-only bar's sentence, naming the owners when the caller may see them.
fn owners_sentence(owners: &[String]) -> String {
    match owners {
        [] => {
            "The secret's owners manage access to it. Ask them if you need to read it.".to_string()
        }
        [one] => format!("{one} manages access to it. Ask them if you need to read it."),
        many => format!(
            "{} manage access to it. Ask them if you need to read it.",
            names_list(many)
        ),
    }
}

/// "Request sent to Kenji Watanabe", or to the owners when unnamed.
fn request_sent_sentence(owners: &[String]) -> String {
    if owners.is_empty() {
        "Request sent to the secret's owners".to_string()
    } else {
        format!("Request sent to {}", names_list(owners))
    }
}

fn is_not_found(err: &ServerFnError) -> bool {
    err.to_string().contains(error_tags::NOT_FOUND)
}

/// One labelled fact in the Details card.
fn fact(label: &'static str, testid: &'static str, value: AnyView) -> impl IntoView {
    view! {
        <div data-testid=testid>
            <Flex vertical=true gap=FlexGap::Size(0)>
                <Caption1>{label}</Caption1>
                {value}
            </Flex>
        </div>
    }
}

/// A name with the time beside it.
fn who_when(w: Option<WhoWhen>) -> AnyView {
    w.map_or_else(
        || view! { <Body1>"Not recorded"</Body1> }.into_any(),
        |w| {
            view! {
                <Flex gap=FlexGap::Small align=FlexAlign::Center wrap=FlexWrap::Wrap>
                    <Body1>{w.who}</Body1>
                    <Timestamp value=w.at />
                </Flex>
            }
            .into_any()
        },
    )
}

fn details_card(data: &SecretPageData, narrow: Signal<bool>) -> impl IntoView {
    let kind = data.secret.kind.clone();
    let version = data.secret.current_version;
    let owner = if data.owners.is_empty() {
        data.created
            .as_ref()
            .map_or_else(|| "Not listed".to_string(), |c| c.who.clone())
    } else {
        names_list(&data.owners)
    };
    let created = data.created.clone();
    let changed = data.changed.clone();
    let last_read = data.last_read.clone();
    view! {
        <div id="secret-page-details" data-testid="neutrino-secret-details">
            <Card>
                <CardHeader>"Details"</CardHeader>
                <CardContent>
                    {move || {
                        let cols = if narrow.get() { 1 } else { 3 };
                        let kind = kind.clone();
                        let owner = owner.clone();
                        let created = who_when(created.clone());
                        let changed = who_when(changed.clone());
                        let last_read = match last_read.clone() {
                            LastRead::Hidden => None,
                            LastRead::Never => Some(view! { <Body1>"Never"</Body1> }.into_any()),
                            LastRead::At(w) => Some(who_when(Some(w))),
                        };
                        view! {
                            <Grid config=GridConfig { cols, x_gap: 16, y_gap: 16 }>
                                {fact("Kind", "neutrino-fact-kind", view! { <Body1>{kind}</Body1> }.into_any())}
                                {fact("Current version", "neutrino-fact-version", view! { <Body1>{format!("Version {version}")}</Body1> }.into_any())}
                                {fact("Owner", "neutrino-fact-owner", view! { <Body1>{owner}</Body1> }.into_any())}
                                {fact("Created", "neutrino-fact-created", created)}
                                {fact("Last changed", "neutrino-fact-changed", changed)}
                                {last_read.map(|v| fact("Last read", "neutrino-fact-last-read", v))}
                            </Grid>
                        }
                    }}
                </CardContent>
            </Card>
        </div>
    }
}

fn page_skeleton() -> impl IntoView {
    view! {
        <div data-testid="neutrino-secret-page-loading">
            <Flex vertical=true gap=FlexGap::Large>
                <SkeletonItem size=Signal::from(SkeletonItemSize::S28) width="260px".to_string() />
                <SkeletonItem size=Signal::from(SkeletonItemSize::S16) width="420px".to_string() />
                <Card>
                    <CardContent>
                        <Flex vertical=true gap=FlexGap::Medium>
                            {(0..3).map(|_| view! {
                                <SkeletonItem size=Signal::from(SkeletonItemSize::S36) width="80%".to_string() />
                            }).collect_view()}
                        </Flex>
                    </CardContent>
                </Card>
            </Flex>
        </div>
    }
}

fn crumbs(current: String) -> impl IntoView {
    view! {
        <Breadcrumb>
            <BreadcrumbItem>
                <BreadcrumbButton href="/secrets".to_string()>"Secrets"</BreadcrumbButton>
            </BreadcrumbItem>
            <BreadcrumbDivider />
            <BreadcrumbItem>
                <BreadcrumbButton>{current}</BreadcrumbButton>
            </BreadcrumbItem>
        </Breadcrumb>
    }
}

fn not_found_view() -> impl IntoView {
    let navigate = use_navigate();
    view! {
        <Flex vertical=true gap=FlexGap::Large>
            {crumbs("Not found".to_string())}
            <div data-testid="neutrino-secret-not-found">
                <EmptyState
                    message="No secret at this link"
                    description="It may have been deleted, or you followed an old link."
                />
                <Flex justify=FlexJustify::Center>
                    <Button
                        appearance=ButtonAppearance::Primary
                        on_click=Callback::new(move |_| navigate("/secrets", Default::default()))
                    >
                        "Back to Secrets"
                    </Button>
                </Flex>
            </div>
        </Flex>
    }
}

#[component]
/// The secret's page: details, versions, activity and access for one secret.
#[allow(clippy::too_many_lines)] // the page shares one signal graph with its dialogs
pub fn SecretDetailPage() -> impl IntoView {
    let params = use_params_map();
    let navigate = use_navigate();
    let narrow = Signal::from(use_breakpoint_down(Breakpoint::Md));
    let secret_id = Memo::new(move |_| params.with(|p| p.get("id").unwrap_or_default()));
    let refresh = RwSignal::new(0u32);
    let page = Resource::new(
        move || (secret_id.get(), refresh.get()),
        |(id, _)| get_secret_page(id),
    );
    let reload = Callback::new(move |()| refresh.update(|n| *n += 1));

    // The tab lives outside every resource key, so switching never refetches.
    let tab = RwSignal::new("versions".to_string());
    // The loaded secret, kept through a refetch so dialogs keep their target.
    let current = Memo::new(
        move |prev: Option<&Option<VaultSecretRow>>| match page.get() {
            Some(Ok(data)) => Some(data.secret),
            _ => prev.cloned().flatten(),
        },
    );
    let secret_name = Signal::derive(move || {
        current.with(|c| c.as_ref().map(|r| r.name.clone()).unwrap_or_default())
    });

    let reveal_open = RwSignal::new(false);
    let reveal_target = RwSignal::new(Option::<VaultSecretRow>::None);
    let reveal_b64 = RwSignal::new(String::new());
    let reveal_error = RwSignal::new(Option::<ServerFnError>::None);
    let reveal_loading = RwSignal::new(false);
    let rotate_open = RwSignal::new(false);
    let rotate_target = RwSignal::new(Option::<VaultSecretRow>::None);
    let notify_failed = RwSignal::new(Option::<NotifyFailed>::None);
    let delete_open = RwSignal::new(false);
    let delete_target = RwSignal::new(Option::<VaultSecretRow>::None);
    let rename_open = RwSignal::new(false);
    let request_sent = RwSignal::new(false);
    let request_error = RwSignal::new(Option::<ServerFnError>::None);
    let request_busy = RwSignal::new(false);

    provide_context(SecretsTourDialogs {
        create_open: RwSignal::new(false),
        reveal_open,
        rotate_open,
        delete_open,
    });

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
    let open_reveal = move || {
        if let Some(row) = current.get_untracked() {
            reveal_target.set(Some(row.clone()));
            reveal_error.set(None);
            reveal_open.set(true);
            read_value.run(row);
        }
    };
    let open_rotate = move || {
        rotate_target.set(current.get_untracked());
        rotate_open.set(true);
    };
    let on_rotated = Callback::new(move |(row, outcome): (VaultSecretRow, RotateOutcome)| {
        rotate_target.set(None);
        notify_failed.set(outcome.notify_error.map(|_| NotifyFailed {
            secret_id: row.id,
            name: row.name,
            version: outcome.version,
        }));
        reload.run(());
    });
    let on_deleted = {
        let navigate = navigate.clone();
        Callback::new(move |()| {
            delete_target.set(None);
            navigate("/secrets", Default::default());
        })
    };
    let on_menu = move |value: String| {
        if value == "rename" {
            rename_open.set(true);
        } else if value == "delete" {
            delete_target.set(current.get_untracked());
            delete_open.set(true);
        }
    };
    let send_request = move || {
        let id = secret_id.get_untracked();
        request_busy.set(true);
        request_error.set(None);
        leptos::task::spawn_local_scoped(async move {
            match request_secret_reveal(id).await {
                Ok(()) => request_sent.set(true),
                Err(err) => request_error.set(Some(err)),
            }
            request_busy.set(false);
        });
    };

    let header = move |data: &SecretPageData| {
        let a = data.abilities;
        let name = data.secret.name.clone();
        let version = data.secret.current_version;
        let scope = data.secret.scope_path.clone();
        view! {
            <Flex justify=FlexJustify::SpaceBetween align=FlexAlign::Start gap=FlexGap::Medium wrap=FlexWrap::Wrap>
                <div id="secret-page-title" data-testid="neutrino-secret-title">
                    <Flex vertical=true gap=FlexGap::Small>
                        <Flex gap=FlexGap::Small align=FlexAlign::Center wrap=FlexWrap::Wrap>
                            <Title2>{name}</Title2>
                            <span data-testid="neutrino-secret-page-version">
                                <Badge appearance=BadgeAppearance::Tint color=BadgeColor::Brand>
                                    {format!("Version {version}")}
                                </Badge>
                            </span>
                        </Flex>
                        <span data-testid="neutrino-secret-scope"><Code text=scope /></span>
                    </Flex>
                </div>
                <div id="secret-page-actions" data-testid="neutrino-secret-actions">
                    <Flex gap=FlexGap::Small align=FlexAlign::Center>
                        {a.reveal.then(|| view! {
                            <Button
                                appearance=ButtonAppearance::Primary
                                attr:aria-label="Read value"
                                on_click=Callback::new(move |_| open_reveal())
                            >
                                "Read value"
                            </Button>
                        })}
                        {a.edit.then(|| view! {
                            <Button
                                appearance=ButtonAppearance::Secondary
                                attr:aria-label="Rotate"
                                on_click=Callback::new(move |_| open_rotate())
                            >
                                "Rotate"
                            </Button>
                        })}
                        {(a.edit || a.delete).then(|| view! {
                            <span data-testid="neutrino-secret-more">
                                <Menu on_select=on_menu>
                                    <MenuTrigger slot>
                                        <Button appearance=ButtonAppearance::Subtle attr:aria-label="More">"⋯"</Button>
                                    </MenuTrigger>
                                    {a.edit.then(|| view! { <MenuItem value="rename".to_string()>"Rename"</MenuItem> })}
                                    {a.delete.then(|| view! { <MenuItem value="delete".to_string()>"Delete secret"</MenuItem> })}
                                </Menu>
                            </span>
                        })}
                    </Flex>
                </div>
            </Flex>
        }
    };

    let ask_bar = move |data: &SecretPageData| {
        let sentence = owners_sentence(&data.owners);
        let sent = request_sent_sentence(&data.owners);
        data.abilities.view_only().then(|| view! {
            <div data-testid="neutrino-request-read-bar">
                {move || if request_sent.get() {
                    let sent = sent.clone();
                    view! {
                        <div data-testid="neutrino-request-read-sent">
                            <MessageBar intent=MessageBarIntent::Success>
                                <MessageBarBody>{sent}</MessageBarBody>
                            </MessageBar>
                        </div>
                    }.into_any()
                } else {
                    let sentence = sentence.clone();
                    view! {
                        <MessageBar intent=MessageBarIntent::Info layout=MessageBarLayout::Multiline>
                            <MessageBarBody>
                                <MessageBarTitle>"You can see this secret, not its value"</MessageBarTitle>
                                {sentence}
                            </MessageBarBody>
                            <MessageBarActions>
                                <Button
                                    appearance=ButtonAppearance::Secondary
                                    disabled=Signal::derive(move || request_busy.get())
                                    on_click=Callback::new(move |_| send_request())
                                >
                                    "Request Read the value"
                                </Button>
                            </MessageBarActions>
                        </MessageBar>
                    }.into_any()
                }}
                {move || request_error.get().map(|err| view! {
                    <ErrorCopyBar copy=error_copy(&err) on_retry=Callback::new(move |()| send_request()) />
                })}
            </div>
        })
    };

    let tabs = move |data: &SecretPageData| {
        let a = data.abilities;
        let versions = data.versions.clone();
        view! {
            <div id="secret-page-tabs" data-testid="neutrino-secret-tabs">
                <TabList selected_value=tab>
                    <Tab value="versions".to_string()>"Versions"</Tab>
                    {a.sees_activity().then(|| view! { <Tab value="activity".to_string()>"Activity"</Tab> })}
                    {a.maintain.then(|| view! { <Tab value="access".to_string()>"Access"</Tab> })}
                </TabList>
            </div>
            {move || match tab.get().as_str() {
                "activity" if a.sees_activity() => view! {
                    <ActivityTab secret_id=secret_id />
                }.into_any(),
                "access" if a.maintain => view! {
                    <AccessCard secret_id=secret_id secret_name=secret_name />
                }.into_any(),
                _ => view! { <VersionsTab versions=versions.clone() /> }.into_any(),
            }}
        }
    };

    let loaded = move |data: SecretPageData| {
        view! {
            <Flex vertical=true gap=FlexGap::Large>
                {crumbs(data.secret.name.clone())}
                {header(&data)}
                <NotifyFailedBar notice=notify_failed />
                {ask_bar(&data)}
                {details_card(&data, narrow)}
                {tabs(&data)}
            </Flex>
        }
    };

    view! {
        <ContentContainer data_testid="neutrino-secret-page">
            <Transition fallback=page_skeleton>
                {move || page.get().map(|result| match result {
                    Ok(data) => loaded(data).into_any(),
                    Err(err) if is_not_found(&err) => not_found_view().into_any(),
                    Err(err) => view! {
                        <Flex vertical=true gap=FlexGap::Large>
                            {crumbs(secret_name.get_untracked())}
                            <div data-testid="neutrino-secret-page-error">
                                <ErrorCopyBar copy=error_copy(&err) on_retry=reload />
                            </div>
                        </Flex>
                    }.into_any(),
                })}
            </Transition>
            <ReadValueDialog
                open=reveal_open
                target=reveal_target
                value_b64=reveal_b64
                loading=reveal_loading
                error=reveal_error
                on_read_again=read_value
            />
            <RotateDialog open=rotate_open target=rotate_target on_rotated=on_rotated />
            <DeleteDialog open=delete_open target=delete_target on_deleted=on_deleted />
            <RenameDialog open=rename_open target=current on_saved=reload />
        </ContentContainer>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owners_are_named_in_the_request_bar_happy() {
        let one = vec!["Kenji Watanabe".to_string()];
        assert_eq!(
            owners_sentence(&one),
            "Kenji Watanabe manages access to it. Ask them if you need to read it."
        );
        assert_eq!(
            request_sent_sentence(&one),
            "Request sent to Kenji Watanabe"
        );
        let two = vec!["Kenji Watanabe".to_string(), "Ines Okoro".to_string()];
        assert_eq!(names_list(&two), "Kenji Watanabe and Ines Okoro");
        assert!(owners_sentence(&two).starts_with("Kenji Watanabe and Ines Okoro manage"));
    }

    #[test]
    fn unnamed_owners_still_read_as_a_sentence_sad() {
        assert_eq!(
            owners_sentence(&[]),
            "The secret's owners manage access to it. Ask them if you need to read it."
        );
        assert_eq!(
            request_sent_sentence(&[]),
            "Request sent to the secret's owners"
        );
    }
}
