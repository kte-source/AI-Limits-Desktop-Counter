//! Last good CLI readings. This file lives in the user's app data, never in the repo.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::model::{Issue, ProviderSnapshot};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CacheRow {
    pub snapshot: ProviderSnapshot,
    #[serde(default)]
    pub hold: bool,
    #[serde(default)]
    pub attempts: u32,
    #[serde(default)]
    pub started_at: Option<String>,
    #[serde(default)]
    pub next_at: Option<String>,
    /// 1/0 anti-loop guard for auto-starting the 5-hour counter:
    /// 0 = ready for the next idle cycle; 1 = already sent for this idle cycle.
    #[serde(default)]
    pub counter_start_flag: u8,
    /// RFC3339 timestamp of when the auto-start mini-message was last triggered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_start_at: Option<String>,
    /// Why the last start did not work. Shown on the row after every read until the window runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub counter_start_error: Option<Issue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
struct CacheFile {
    providers: Vec<CacheRow>,
}

pub fn load_cache(dir: &Path) -> Result<Vec<CacheRow>, String> {
    let path = dir.join("cache.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = fs::read_to_string(&path).map_err(|err| err.to_string())?;
    let file: CacheFile =
        serde_json::from_str(&text).map_err(|err| format!("cache.json: {err}"))?;
    Ok(file.providers)
}

/// Keep the last good windows when a later read fails. A missing subscription clears
/// them. A missing program is marked not installed.
pub fn merge_reading(
    previous: Option<&ProviderSnapshot>,
    mut fresh: ProviderSnapshot,
) -> ProviderSnapshot {
    let code = fresh.issue.as_ref().map(|item| item.code.as_str());
    if code == Some("no-subscription") {
        fresh.windows.clear();
        fresh.money.clear();
        fresh.stale = false;
        return fresh;
    }
    if code == Some("not-installed") {
        fresh.windows.clear();
        fresh.money.clear();
        fresh.installed = false;
        fresh.stale = false;
        return fresh;
    }
    let failed = fresh.windows.is_empty() && fresh.money.is_empty() && fresh.issue.is_some();
    if failed {
        if let Some(previous) = previous {
            if !previous.windows.is_empty() || !previous.money.is_empty() {
                let mut kept = previous.clone();
                kept.issue = fresh.issue;
                kept.stale = true;
                kept.installed = true;
                return kept;
            }
        }
    }
    fresh
}

pub fn save_cache(dir: &Path, rows: &[CacheRow]) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let text = serde_json::to_string_pretty(&CacheFile {
        providers: rows.to_vec(),
    })
    .map_err(|err| err.to_string())?
        + "\n";
    let tmp = dir.join(".cache.json.tmp");
    fs::write(&tmp, text).map_err(|err| err.to_string())?;
    fs::rename(&tmp, dir.join("cache.json")).map_err(|err| err.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Issue, ProviderSnapshot};

    fn row() -> CacheRow {
        CacheRow {
            snapshot: ProviderSnapshot {
                id: "claude-code".into(),
                name: "Anthropic".into(),
                tile: "AN".into(),
                color: "217, 89, 38".into(),
                plan: Some("Max".into()),
                updated_at: Some("2026-01-01T10:00:00Z".into()),
                windows: Vec::new(),
                money: Vec::new(),
                issue: Some(Issue {
                    code: "timeout".into(),
                    detail: None,
                }),
                stale: true,
                installed: true,
            },
            hold: false,
            attempts: 1,
            started_at: Some("2026-01-01T10:00:00Z".into()),
            next_at: Some("2026-01-01T10:01:00Z".into()),
            counter_start_flag: 1,
            counter_start_at: Some("2026-01-01T09:59:00Z".into()),
            counter_start_error: None,
        }
    }

    #[test]
    fn the_cache_round_trips_and_a_missing_file_is_empty() {
        let dir = std::env::temp_dir().join(format!("ai-limits-cache-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        assert!(load_cache(&dir).unwrap().is_empty());
        save_cache(&dir, &[row()]).unwrap();
        let loaded = load_cache(&dir).unwrap();
        assert_eq!(loaded[0].snapshot.id, "claude-code");
        assert!(loaded[0].snapshot.stale);
        assert_eq!(loaded[0].attempts, 1);
        assert_eq!(loaded[0].counter_start_flag, 1);
        assert_eq!(
            loaded[0].counter_start_at.as_deref(),
            Some("2026-01-01T09:59:00Z")
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn older_cache_without_counter_fields_loads_with_zero_flag() {
        let dir = std::env::temp_dir().join(format!("ai-limits-cache-old-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("cache.json"),
            r#"{"providers":[{"snapshot":{"id":"codex","name":"OpenAI","tile":"OA","color":"25, 158, 112","windows":[],"money":[],"stale":false,"installed":true},"hold":false,"attempts":0}]}"#,
        )
        .unwrap();
        let loaded = load_cache(&dir).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].counter_start_flag, 0);
        assert_eq!(loaded[0].counter_start_at, None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_timeout_keeps_the_last_windows_and_marks_them_stale() {
        let mut previous = row().snapshot;
        previous.windows.push(crate::model::WindowReading {
            id: "five_hour".into(),
            label: "5 h window".into(),
            used: 0.2,
            resets_at: None,
        });
        previous.issue = None;
        previous.stale = false;
        let fresh = ProviderSnapshot {
            issue: Some(Issue {
                code: "timeout".into(),
                detail: None,
            }),
            windows: Vec::new(),
            stale: false,
            ..previous.clone()
        };
        let merged = merge_reading(Some(&previous), fresh);
        assert_eq!(merged.windows.len(), 1);
        assert!(merged.stale);
        assert_eq!(merged.issue.unwrap().code, "timeout");
    }

    #[test]
    fn no_subscription_clears_old_windows() {
        let mut previous = row().snapshot;
        previous.windows.push(crate::model::WindowReading {
            id: "five_hour".into(),
            label: "5 h window".into(),
            used: 0.2,
            resets_at: None,
        });
        let fresh = ProviderSnapshot {
            issue: Some(Issue {
                code: "no-subscription".into(),
                detail: None,
            }),
            windows: previous.windows.clone(),
            ..previous.clone()
        };
        let merged = merge_reading(Some(&previous), fresh);
        assert!(merged.windows.is_empty());
        assert!(!merged.stale);
    }
}
