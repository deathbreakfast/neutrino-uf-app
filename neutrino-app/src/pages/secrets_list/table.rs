//! The secrets list: a DataTable with search and filters on wide screens, a card
//! list below Md so nothing is cut off on a phone. Rows open the secret's page.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use leptos_router::hooks::use_navigate;
use orbital_data::{DataRecord, DataValue};
use uf_product::components::{Caption1, SkeletonItemSize};
use uf_product::primitives::*;

use crate::components::{error_copy, ErrorCopyBar};
use crate::server::{SecretListEntry, VaultSecretRow};

/// `/secrets/{id}`.
pub(crate) fn secret_href(id: &str) -> String {
    format!("/secrets/{id}")
}

/// Search text matches a secret's name, scope path or kind (any case).
fn matches_search(entry: &SecretListEntry, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    q.is_empty()
        || [
            &entry.secret.name,
            &entry.secret.scope_path,
            &entry.secret.kind,
        ]
        .iter()
        .any(|field| field.to_lowercase().contains(&q))
}

fn entry_record(entry: &SecretListEntry) -> DataRecord {
    let s = &entry.secret;
    let fields: HashMap<String, DataValue> = HashMap::from([
        ("name".into(), DataValue::Text(s.name.clone())),
        ("scope".into(), DataValue::Text(s.scope_path.clone())),
        ("kind".into(), DataValue::Text(s.kind.clone())),
        (
            "version".into(),
            DataValue::Text(format!("v{}", s.current_version)),
        ),
        ("changed".into(), DataValue::Text(entry.changed_at.clone())),
        ("actions".into(), DataValue::Text(String::new())),
    ]);
    DataRecord::new(s.id.clone(), fields)
}

/// Read value, for people who may read this secret's value.
fn read_value_button(
    entry: &SecretListEntry,
    on_reveal: Callback<VaultSecretRow>,
    spotlight: bool,
) -> AnyView {
    if !entry.can_read {
        return ().into_any();
    }
    let row = entry.secret.clone();
    let label = format!("Read value of {}", row.name);
    let button = view! {
        <Button
            appearance=ButtonAppearance::Subtle
            size=ButtonSize::Small
            attr:aria-label=label
            on_click=Callback::new(move |_| on_reveal.run(row.clone()))
        >
            "Read value"
        </Button>
    };
    if spotlight {
        view! { <div id="secrets-action-reveal">{button}</div> }.into_any()
    } else {
        button.into_any()
    }
}

fn changed_view(entry: &SecretListEntry) -> impl IntoView {
    let at = entry.changed_at.clone();
    let by = entry.changed_by.clone();
    view! {
        <Flex vertical=true gap=FlexGap::Size(0)>
            <Timestamp value=at />
            {by.map(|who| view! { <Caption1>{who}</Caption1> })}
        </Flex>
    }
}

fn columns(
    entries: RwSignal<Vec<SecretListEntry>>,
    on_reveal: Callback<VaultSecretRow>,
) -> Vec<DataTableColumnDef> {
    let find = move |id: &str| {
        entries.with_untracked(|rows| rows.iter().find(|e| e.secret.id == id).cloned())
    };
    let first_reader = move || {
        entries.with_untracked(|rows| {
            rows.iter()
                .find(|e| e.can_read)
                .map(|e| e.secret.id.clone())
        })
    };
    let name_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| {
                let testid = format!("neutrino-secret-row-{}", e.secret.name);
                view! {
                    <span data-testid=testid>
                        <Text weight=TextWeight::Semibold>{e.secret.name}</Text>
                    </span>
                }
                .into_any()
            },
        )
    });
    let scope_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| view! { <Caption1>{e.secret.scope_path}</Caption1> }.into_any(),
        )
    });
    let version_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| {
                view! {
                    <span data-testid=format!("neutrino-secret-version-{}", e.secret.name)>
                        {format!("v{}", e.secret.current_version)}
                    </span>
                }
                .into_any()
            },
        )
    });
    let changed_cell = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(|| ().into_any(), |e| changed_view(&e).into_any())
    });
    let actions_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| {
                let spotlight = first_reader().as_deref() == Some(e.secret.id.as_str());
                view! {
                    <span data-testid=format!("neutrino-secret-actions-{}", e.secret.name)>
                        {read_value_button(&e, on_reveal, spotlight)}
                    </span>
                }
                .into_any()
            },
        )
    });
    vec![
        DataTableColumnDef::new("name", "Name").with_cell_view(name_view),
        DataTableColumnDef::new("scope", "Scope").with_cell_view(scope_view),
        DataTableColumnDef::new("kind", "Kind"),
        DataTableColumnDef::new("version", "Version").with_cell_view(version_view),
        DataTableColumnDef::new("changed", "Changed").with_cell_view(changed_cell),
        DataTableColumnDef::new("actions", "Actions")
            .with_sortable(false)
            .with_cell_view(actions_view),
    ]
}

/// One secret as a card, for screens below Md.
fn secret_card(entry: SecretListEntry, on_reveal: Callback<VaultSecretRow>) -> impl IntoView {
    let navigate = use_navigate();
    let href = secret_href(&entry.secret.id);
    let link_href = href.clone();
    let name = entry.secret.name.clone();
    let row_testid = format!("neutrino-secret-row-{name}");
    let actions_testid = format!("neutrino-secret-actions-{name}");
    let scope = entry.secret.scope_path.clone();
    let kind_line = format!("{} · v{}", entry.secret.kind, entry.secret.current_version);
    let changed = changed_view(&entry);
    let read_value = read_value_button(&entry, on_reveal, false);
    view! {
        <div data-testid="neutrino-secret-card">
            <Card>
                <CardHeader>
                    <CardHeaderDescription slot>{scope}</CardHeaderDescription>
                    <span data-testid=row_testid>
                        <Link href=link_href>{name}</Link>
                    </span>
                </CardHeader>
                <CardContent>
                    <Flex justify=FlexJustify::SpaceBetween align=FlexAlign::End gap=FlexGap::Medium wrap=FlexWrap::Wrap>
                        <Flex vertical=true gap=FlexGap::Small>
                            <Caption1>{kind_line}</Caption1>
                            {changed}
                        </Flex>
                        <Flex gap=FlexGap::Small>
                            <span data-testid=actions_testid>{read_value}</span>
                            <Button
                                appearance=ButtonAppearance::Secondary
                                size=ButtonSize::Small
                                on_click=Callback::new(move |_| navigate(&href, Default::default()))
                            >
                                "Open"
                            </Button>
                        </Flex>
                    </Flex>
                </CardContent>
            </Card>
        </div>
    }
}

/// What the list says when nothing matches the search.
fn no_match(search: RwSignal<String>) -> impl IntoView {
    view! {
        <div data-testid="neutrino-secrets-no-match">
            <Flex vertical=true align=FlexAlign::Center gap=FlexGap::Small>
                <Text weight=TextWeight::Semibold>
                    {move || format!("No secret matches “{}”", search.get().trim())}
                </Text>
                <Caption1>"Search looks at names, scope paths and kinds."</Caption1>
                <Button
                    appearance=ButtonAppearance::Secondary
                    on_click=Callback::new(move |_| search.set(String::new()))
                >
                    "Clear search"
                </Button>
            </Flex>
        </div>
    }
}

/// What the list says when the vault (or the scope filter) has no secrets.
fn no_secrets(can_write: Signal<bool>, on_create: Callback<()>) -> impl IntoView {
    view! {
        <div data-testid="neutrino-secrets-empty">
            <Flex vertical=true align=FlexAlign::Center gap=FlexGap::Small>
                <Text weight=TextWeight::Semibold>"No secrets yet"</Text>
                <Caption1>
                    "Store a password or token here so apps can read it without anyone pasting it into chat."
                </Caption1>
                <Show when=move || can_write.get()>
                    <Button
                        appearance=ButtonAppearance::Primary
                        on_click=Callback::new(move |_| on_create.run(()))
                    >
                        "Create secret"
                    </Button>
                </Show>
            </Flex>
        </div>
    }
}

#[component]
#[allow(clippy::too_many_lines)] // table, card list and their states share the loaded rows
pub(super) fn SecretsTable(
    secrets: Resource<Result<Vec<SecretListEntry>, ServerFnError>>,
    /// May create secrets (the empty state offers Create secret).
    #[prop(into)]
    can_write: Signal<bool>,
    on_reveal: Callback<VaultSecretRow>,
    on_create: Callback<()>,
) -> impl IntoView {
    let navigate = use_navigate();
    let entries = RwSignal::new(Vec::<SecretListEntry>::new());
    let table_rows = RwSignal::new(Vec::<DataTableRowModel>::new());
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(Option::<ServerFnError>::None);
    let search = RwSignal::new(String::new());
    let narrow = use_breakpoint_down(Breakpoint::Md);

    // Keep the last rows while a refresh loads, so the table never flashes empty.
    Effect::new(move |_| match secrets.get() {
        None => loading.set(true),
        Some(Ok(rows)) => {
            table_rows.set(
                rows.iter()
                    .map(entry_record)
                    .map(DataTableRowModel::new)
                    .collect(),
            );
            entries.set(rows);
            load_error.set(None);
            loading.set(false);
        }
        Some(Err(err)) => {
            load_error.set(Some(err));
            loading.set(false);
        }
    });

    let on_row_click = Callback::new(move |(id,): (String,)| {
        navigate(&secret_href(&id), Default::default());
    });

    let table = move || {
        view! {
            <div id="secrets-table" data-testid="neutrino-secrets-table">
                <DataTable
                    data_source=DataTableSource::Client(table_rows)
                    columns=columns(entries, on_reveal)
                    paging=PagingMode::None
                    loading=loading
                    loading_style=DataTableLoadingStyle::SkeletonRows(4)
                    quick_search=search
                    toolbar_config=DataTableToolbarConfig {
                        quick_search: true,
                        filter_panel: true,
                        column_picker: false,
                        pivot: false,
                        export_menu: false,
                    }
                    locale=DataTableLocale {
                        quick_search_placeholder: "Search by name, scope or kind".into(),
                        ..DataTableLocale::default()
                    }
                    data_table_events=DataTableEvents {
                        on_row_click: Some(on_row_click),
                        ..DataTableEvents::default()
                    }
                >
                    <DataTableEmptyView slot>{no_secrets(can_write, on_create)}</DataTableEmptyView>
                    <DataTableNoResultsView slot>{no_match(search)}</DataTableNoResultsView>
                </DataTable>
            </div>
        }
    };

    let cards = move || {
        let shown: Vec<SecretListEntry> = entries.with(|rows| {
            rows.iter()
                .filter(|e| search.with(|q| matches_search(e, q)))
                .cloned()
                .collect()
        });
        let any = entries.with(|rows| !rows.is_empty());
        view! {
            <Flex vertical=true gap=FlexGap::Medium>
                <SearchBox
                    bind=search
                    appearance=SearchBoxAppearance::with_placeholder("Search by name, scope or kind")
                />
                {if loading.get() && !any {
                    (0..3).map(|_| view! {
                        <SkeletonItem size=Signal::from(SkeletonItemSize::S48) width="100%".to_string() />
                    }).collect_view().into_any()
                } else if !any {
                    no_secrets(can_write, on_create).into_any()
                } else if shown.is_empty() {
                    no_match(search).into_any()
                } else {
                    shown.into_iter().map(|e| secret_card(e, on_reveal)).collect_view().into_any()
                }}
            </Flex>
        }
    };

    view! {
        <Flex vertical=true fill=true full_width=true gap=FlexGap::Medium>
            {move || load_error.get().map(|err| view! {
                <div data-testid="neutrino-secrets-load-error">
                    <ErrorCopyBar copy=error_copy(&err) on_retry=Callback::new(move |()| secrets.refetch()) />
                </div>
            })}
            {move || if narrow.get() { cards().into_any() } else { table().into_any() }}
        </Flex>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, scope: &str, kind: &str) -> SecretListEntry {
        SecretListEntry {
            secret: VaultSecretRow {
                id: format!("id-{name}"),
                name: name.into(),
                scope_path: scope.into(),
                kind: kind.into(),
                current_version: 2,
                created_at: "2026-08-14T07:52:00Z".into(),
            },
            can_read: true,
            changed_at: "2026-10-12T09:40:00Z".into(),
            changed_by: Some("Kenji Watanabe".into()),
        }
    }

    #[test]
    fn search_looks_at_name_scope_and_kind_happy() {
        let e = entry("orders-db-password", "/nucleus/cells/c1", "db_password");
        assert!(matches_search(&e, ""));
        assert!(matches_search(&e, "ORDERS"));
        assert!(matches_search(&e, "/nucleus"));
        assert!(matches_search(&e, "db_pass"));
    }

    #[test]
    fn search_misses_other_text_sad() {
        let e = entry("orders-db-password", "/nucleus/cells/c1", "db_password");
        assert!(!matches_search(&e, "gluon"));
        assert!(!matches_search(&e, "Kenji"));
    }

    #[test]
    fn rows_link_to_the_secret_page() {
        assert_eq!(secret_href("abc-123"), "/secrets/abc-123");
    }
}
