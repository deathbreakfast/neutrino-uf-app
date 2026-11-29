//! The Versions tab: every stored version, who stored it and when, never a value.

use std::collections::HashMap;
use std::sync::Arc;

use leptos::prelude::*;
use orbital_data::{DataRecord, DataValue};
use uf_product::components::{Caption1, Persona, PersonaConfig};
use uf_product::primitives::*;

use crate::server::SecretVersion;

fn version_record(v: &SecretVersion) -> DataRecord {
    let fields: HashMap<String, DataValue> = HashMap::from([
        (
            "version".into(),
            DataValue::Text(format!("Version {}", v.version)),
        ),
        ("by".into(), DataValue::Text(v.stored_by.clone())),
        ("when".into(), DataValue::Text(v.stored_at.clone())),
        ("status".into(), DataValue::Text(String::new())),
    ]);
    DataRecord::new(v.version.to_string(), fields)
}

fn columns(versions: Arc<Vec<SecretVersion>>) -> Vec<DataTableColumnDef> {
    let find = {
        let versions = Arc::clone(&versions);
        move |id: &str| {
            versions
                .iter()
                .find(|v| v.version.to_string() == id)
                .cloned()
        }
    };
    let by_find = find.clone();
    let by_view = Arc::new(move |record: DataRecord| {
        by_find(&record.id).map_or_else(
            || ().into_any(),
            |v| view! { <Persona config=PersonaConfig::named(v.stored_by) /> }.into_any(),
        )
    });
    let when_find = find.clone();
    let when_view = Arc::new(move |record: DataRecord| {
        when_find(&record.id).map_or_else(
            || ().into_any(),
            |v| view! { <Timestamp value=v.stored_at /> }.into_any(),
        )
    });
    let status_view = Arc::new(move |record: DataRecord| {
        find(&record.id).map_or_else(
            || ().into_any(),
            |v| {
                if v.current {
                    view! {
                        <Badge appearance=BadgeAppearance::Tint color=BadgeColor::Success>"Current"</Badge>
                    }
                    .into_any()
                } else {
                    view! {
                        <Flex gap=FlexGap::Small align=FlexAlign::Center>
                            <Caption1>"Replaced"</Caption1>
                            {v.replaced_at.map(|at| view! {
                                <Timestamp value=at style=TimestampStyle::Date />
                            })}
                        </Flex>
                    }
                    .into_any()
                }
            },
        )
    });
    vec![
        DataTableColumnDef::new("version", "Version"),
        DataTableColumnDef::new("by", "Stored by").with_cell_view(by_view),
        DataTableColumnDef::new("when", "When").with_cell_view(when_view),
        DataTableColumnDef::new("status", "Status")
            .with_sortable(false)
            .with_cell_view(status_view),
    ]
}

#[component]
/// Versions newest first: number, who stored it, when, and whether it's current.
pub(super) fn VersionsTab(versions: Vec<SecretVersion>) -> impl IntoView {
    let rows = RwSignal::new(
        versions
            .iter()
            .map(version_record)
            .map(DataTableRowModel::new)
            .collect::<Vec<_>>(),
    );
    let versions = Arc::new(versions);
    view! {
        <div id="secret-page-versions" data-testid="neutrino-secret-versions">
            <Flex vertical=true gap=FlexGap::Medium>
                <Caption1>"Read value reads the current version. Older values stay sealed in the history."</Caption1>
                <DataTable
                    data_source=DataTableSource::Client(rows)
                    columns=columns(versions)
                    paging=PagingMode::None
                    sortable=false
                    toolbar_config=DataTableToolbarConfig {
                        quick_search: false,
                        filter_panel: false,
                        column_picker: false,
                        pivot: false,
                        export_menu: false,
                    }
                />
            </Flex>
        </div>
    }
}
