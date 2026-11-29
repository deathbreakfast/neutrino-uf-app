//! The Activity tab, for the secret's owners and See activity holders: who read
//! it, tried to, or changed it, with Gauge's access changes merged in by time.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use orbital_data::{DataRecord, DataValue};
use uf_product::components::{Persona, PersonaConfig};
use uf_product::primitives::*;

use crate::components::{error_copy, ErrorCopyBar, KeepsDialog};
use crate::server::{list_secret_activity_entries, ActivityEntry};

/// The keeps notice, with the owner-only wording for this tab.
const ACTIVITY_NOTICE: &str = "Neutrino records who stored, read, rotated or deleted this secret, \
     refused reads included, and when. The secret's owners, and people they give See activity \
     to, can read this.";

fn entry_record(e: &ActivityEntry) -> DataRecord {
    let fields: HashMap<String, DataValue> = HashMap::from([
        ("when".into(), DataValue::Text(e.at.clone())),
        ("who".into(), DataValue::Text(e.who.clone())),
        ("what".into(), DataValue::Text(e.what.clone())),
        (
            "result".into(),
            DataValue::Text(if e.refused { "Refused" } else { "Done" }.into()),
        ),
    ]);
    DataRecord::new(e.key.clone(), fields)
}

/// The rows the table shows: every entry, or only reads and refused reads.
fn shown(entries: &[ActivityEntry], reads_only: bool) -> Vec<ActivityEntry> {
    entries
        .iter()
        .filter(|e| !reads_only || e.read)
        .cloned()
        .collect()
}

fn columns(entries: RwSignal<Vec<ActivityEntry>>) -> Vec<DataTableColumnDef> {
    let find =
        move |key: &str| entries.with_untracked(|rows| rows.iter().find(|e| e.key == key).cloned());
    let when_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| view! { <Timestamp value=e.at /> }.into_any(),
        )
    });
    let who_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| view! { <Persona config=PersonaConfig::named(e.who) /> }.into_any(),
        )
    });
    let result_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |e| {
                let (color, label) = if e.refused {
                    (BadgeColor::Danger, "Refused")
                } else {
                    (BadgeColor::Success, "Done")
                };
                view! { <Badge appearance=BadgeAppearance::Tint color=color>{label}</Badge> }
                    .into_any()
            },
        )
    });
    vec![
        DataTableColumnDef::new("when", "When").with_cell_view(when_view),
        DataTableColumnDef::new("who", "Who").with_cell_view(who_view),
        DataTableColumnDef::new("what", "What"),
        DataTableColumnDef::new("result", "Result").with_cell_view(result_view),
    ]
}

#[component]
/// Activity for one secret with search, a Reads only filter and paging. The
/// filter works on the loaded rows, so ticking it never refetches.
pub(super) fn ActivityTab(
    /// The secret's id.
    #[prop(into)]
    secret_id: Signal<String>,
) -> impl IntoView {
    let loaded = LocalResource::new(move || {
        let id = secret_id.get();
        async move { list_secret_activity_entries(id).await }
    });
    let entries = RwSignal::new(Vec::<ActivityEntry>::new());
    let table_rows = RwSignal::new(Vec::<DataTableRowModel>::new());
    let reads_only = RwSignal::new(false);
    let loading = RwSignal::new(true);
    let load_error = RwSignal::new(Option::<ServerFnError>::None);
    let keeps_open = RwSignal::new(false);

    Effect::new(move |_| match loaded.get() {
        None => loading.set(true),
        Some(Ok(rows)) => {
            entries.set(rows);
            load_error.set(None);
            loading.set(false);
        }
        Some(Err(err)) => {
            load_error.set(Some(err));
            loading.set(false);
        }
    });
    Effect::new(move |_| {
        let rows = entries.with(|all| shown(all, reads_only.get()));
        table_rows.set(
            rows.iter()
                .map(entry_record)
                .map(DataTableRowModel::new)
                .collect(),
        );
    });

    view! {
        <div id="secret-page-activity" data-testid="neutrino-secret-activity">
            <Flex vertical=true gap=FlexGap::Medium>
                <div data-testid="neutrino-activity-keeps">
                    <MessageBar intent=MessageBarIntent::Info layout=MessageBarLayout::Multiline>
                        <MessageBarBody>
                            {ACTIVITY_NOTICE}" "
                            <span on:click=move |_| keeps_open.set(true)>
                                <Link inline=true>"What Neutrino keeps"</Link>
                            </span>
                        </MessageBarBody>
                    </MessageBar>
                    <KeepsDialog open=keeps_open />
                </div>
                {move || load_error.get().map(|err| view! {
                    <ErrorCopyBar copy=error_copy(&err) on_retry=Callback::new(move |()| loaded.refetch()) />
                })}
                <DataTable
                    data_source=DataTableSource::Client(table_rows)
                    columns=columns(entries)
                    paging=PagingMode::Paged
                    sortable=false
                    loading=loading
                    loading_style=DataTableLoadingStyle::SkeletonRows(4)
                    toolbar_config=DataTableToolbarConfig {
                        quick_search: true,
                        filter_panel: false,
                        column_picker: false,
                        pivot: false,
                        export_menu: false,
                    }
                    locale=DataTableLocale {
                        quick_search_placeholder: "Search by person or action".into(),
                        ..DataTableLocale::default()
                    }
                >
                    <DataTableToolbarEnd slot>
                        <span data-testid="neutrino-activity-reads-only">
                            <Checkbox checked=reads_only label="Reads only".to_string() />
                        </span>
                    </DataTableToolbarEnd>
                </DataTable>
            </Flex>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &str, read: bool) -> ActivityEntry {
        ActivityEntry {
            key: key.into(),
            at: "2026-10-12T09:40:00Z".into(),
            who: "Mara Lindqvist".into(),
            what: "Read version 2".into(),
            refused: false,
            read,
        }
    }

    #[test]
    fn reads_only_keeps_reads_happy() {
        let all = vec![entry("a", true), entry("b", false), entry("c", true)];
        let keys: Vec<String> = shown(&all, true).into_iter().map(|e| e.key).collect();
        assert_eq!(keys, vec!["a", "c"]);
        assert_eq!(shown(&all, false).len(), 3);
    }

    #[test]
    fn reads_only_on_access_changes_is_empty_sad() {
        assert!(shown(&[entry("g1", false)], true).is_empty());
    }

    #[test]
    fn notice_uses_the_owner_only_wording() {
        assert!(ACTIVITY_NOTICE.ends_with(
            "The secret's owners, and people they give See activity to, can read this."
        ));
    }
}
