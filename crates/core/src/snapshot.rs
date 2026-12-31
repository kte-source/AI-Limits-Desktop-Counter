//! Build the snapshot the widget draws from demo data, the bridge, or nothing.

use chrono::{DateTime, SecondsFormat, Utc};
use serde::Deserialize;
use serde_json::Value;

use crate::bridge::map_limits;
use crate::config::AppConfig;
use crate::model::{BridgeInfo, CatalogEntry, ProviderConfig, ProviderSnapshot, Snapshot};

#[derive(Debug, Clone, Deserialize)]
pub struct DemoFile {
    #[serde(rename = "asOf")]
    pub as_of: String,
    pub providers: Vec<ProviderSnapshot>,
}

const EMBEDDED_DEMO: &str = include_str!("../../../config/fixtures/demo.json");

pub fn embedded_demo() -> DemoFile {
    serde_json::from_str(EMBEDDED_DEMO).expect("demo fixture is valid")
}

pub fn assemble(
    config: &AppConfig,
    demo: Option<&DemoFile>,
    limits: Option<&Value>,
    status: Option<&Value>,
    bridge: BridgeInfo,
    bridge_notice: Option<String>,
    cli: &[ProviderSnapshot],
    version_label: &str,
    now: DateTime<Utc>,
) -> Snapshot {
    let mut notices = config.notices.clone();
    if let Some(notice) = bridge_notice {
        notices.push(notice);
    }
    let demo_on = config.settings.demo;
    let (providers, as_of, source) = if demo_on {
        match demo {
            Some(file) => (
                order_by(file.providers.clone(), &config.settings.providers),
                file.as_of.clone(),
                "demo",
            ),
            None => {
                notices.push("demo fixture is missing".into());
                (Vec::new(), stamp(now), "demo")
            }
        }
    } else if bridge.connected {
        let providers = match limits {
            Some(limits) => map_limits(
                limits,
                status.unwrap_or(&Value::Null),
                &config.providers,
                &config.settings.providers,
                now,
            ),
            None => {
                notices.push("AgenticOS answered, but its limits were not read".into());
                empty_providers(config)
            }
        };
        (providers, stamp(now), "bridge")
    } else if cli.is_empty() {
        (empty_providers(config), stamp(now), "none")
    } else {
        (from_cli(config, cli), stamp(now), "cli")
    };
    let catalog = catalog_of(config, &providers);
    Snapshot {
        providers,
        catalog,
        notices,
        settings: config.settings.clone(),
        themes: config.themes.clone(),
        bridge,
        version_label: version_label.to_string(),
        demo: demo_on,
        as_of,
        source: source.to_string(),
        update: Default::default(),
        build: Default::default(),
    }
}

fn order_by(providers: Vec<ProviderSnapshot>, order: &[String]) -> Vec<ProviderSnapshot> {
    order
        .iter()
        .filter_map(|id| {
            providers
                .iter()
                .find(|provider| &provider.id == id)
                .cloned()
        })
        .collect()
}

fn catalog_of(config: &AppConfig, providers: &[ProviderSnapshot]) -> Vec<CatalogEntry> {
    config
        .providers
        .iter()
        .map(|provider| CatalogEntry {
            id: provider.id.clone(),
            name: provider.name.clone(),
            tile: provider.tile.clone(),
            installed: providers
                .iter()
                .find(|snapshot| snapshot.id == provider.id)
                .map(|snapshot| snapshot.installed)
                .unwrap_or(true),
            reader: provider.reader.clone(),
            program: provider.command.as_ref().map(|command| command.program.clone()),
            setup: provider.setup.clone(),
            links: provider.links.clone(),
            supports_start_counter: crate::readers::start_counter_args(provider).is_some(),
        })
        .collect()
}

fn from_cli(config: &AppConfig, cli: &[ProviderSnapshot]) -> Vec<ProviderSnapshot> {
    config
        .settings
        .providers
        .iter()
        .filter_map(|id| {
            if let Some(row) = cli.iter().find(|row| &row.id == id) {
                Some(row.clone())
            } else {
                config
                    .providers
                    .iter()
                    .find(|provider| &provider.id == id)
                    .map(empty_provider)
            }
        })
        .collect()
}

fn empty_providers(config: &AppConfig) -> Vec<ProviderSnapshot> {
    config
        .settings
        .providers
        .iter()
        .filter_map(|id| config.providers.iter().find(|provider| &provider.id == id))
        .map(empty_provider)
        .collect()
}

fn empty_provider(provider: &ProviderConfig) -> ProviderSnapshot {
    ProviderSnapshot {
        id: provider.id.clone(),
        name: provider.name.clone(),
        tile: provider.tile.clone(),
        color: provider.color.clone(),
        plan: None,
        updated_at: None,
        windows: Vec::new(),
        money: Vec::new(),
        issue: None,
        stale: false,
        installed: true,
    }
}

fn stamp(now: DateTime<Utc>) -> String {
    now.to_rfc3339_opts(SecondsFormat::Secs, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{load_config, repo_defaults_dir};
    use crate::model::BridgeInfo;
    use chrono::TimeZone;
    use serde_json::json;
    use std::path::Path;

    fn config() -> AppConfig {
        load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"))
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 1, 1, 10, 0, 0).unwrap()
    }

    #[test]
    fn demo_mode_uses_the_fixture_and_not_invented_bridge_numbers() {
        let mut config = config();
        config.settings.demo = true;
        let demo = embedded_demo();
        let snap = assemble(
            &config,
            Some(&demo),
            Some(&json!({"claude-code": {"plan": "nope"}})),
            None,
            BridgeInfo::disconnected(),
            None,
            &[],
            "261208.0",
            now(),
        );
        assert_eq!(snap.source, "demo");
        assert_eq!(snap.providers.len(), 4);
        let google = snap
            .providers
            .iter()
            .find(|p| p.id == "antigravity")
            .unwrap();
        assert!((google.windows[0].used - 0.88).abs() < 0.001);
        assert_eq!(snap.as_of, "2026-01-01T10:00:00Z");
        assert!(snap.notices.is_empty(), "{:?}", snap.notices);
    }

    #[test]
    fn without_a_source_every_provider_has_no_data() {
        let config = config();
        let snap = assemble(
            &config,
            None,
            None,
            None,
            BridgeInfo::disconnected(),
            None,
            &[],
            "261208.0",
            now(),
        );
        assert_eq!(snap.source, "none");
        assert!(snap
            .providers
            .iter()
            .all(|p| p.windows.is_empty() && p.issue.is_none()));
        assert_eq!(snap.providers.len(), 4);
        let theme_ids: Vec<&str> = snap.themes.iter().map(|theme| theme.id.as_str()).collect();
        assert_eq!(
            theme_ids,
            vec!["reactor", "amber", "aurora", "crimson", "graphite", "forest", "gold"]
        );
    }

    #[test]
    fn cli_rows_show_when_the_bridge_is_down_and_demo_is_off() {
        let config = config();
        let mut row = empty_row();
        row.windows.push(crate::model::WindowReading {
            id: "five_hour".into(),
            label: "5 h window".into(),
            used: 0.5,
            resets_at: None,
        });
        let snap = assemble(
            &config,
            None,
            None,
            None,
            BridgeInfo::disconnected(),
            None,
            &[row],
            "261208.0",
            now(),
        );
        assert_eq!(snap.source, "cli");
        assert!((snap.providers[0].windows[0].used - 0.5).abs() < 0.001);

        let mut demo_config = config.clone();
        demo_config.settings.demo = true;
        let demo = assemble(
            &demo_config,
            Some(&embedded_demo()),
            None,
            None,
            BridgeInfo::disconnected(),
            None,
            &[],
            "261208.0",
            now(),
        );
        assert_eq!(demo.source, "demo");

        let mut info = BridgeInfo::disconnected();
        info.connected = true;
        let bridged = assemble(
            &config,
            None,
            Some(&json!({})),
            Some(&json!({})),
            info,
            None,
            &[empty_row()],
            "261208.0",
            now(),
        );
        assert_eq!(bridged.source, "bridge");
        assert!(bridged
            .providers
            .iter()
            .all(|provider| provider.windows.is_empty()));
    }

    fn empty_row() -> ProviderSnapshot {
        ProviderSnapshot {
            id: "claude-code".into(),
            name: "Anthropic".into(),
            tile: "AN".into(),
            color: "1, 2, 3".into(),
            plan: None,
            updated_at: None,
            windows: Vec::new(),
            money: Vec::new(),
            issue: None,
            stale: false,
            installed: true,
        }
    }
}
