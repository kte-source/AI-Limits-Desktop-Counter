//! Build label from `config/version.json`. The running app has no git checkout,
//! so it shows the build number. The tag workflow turns a main release into `build-YYMMDD.X`.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::update::Channel;

pub const EMBEDDED_VERSION: &str = include_str!("../../../config/version.json");

/// Channel, branch, and test-build badge metadata for the running executable.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct BuildInfo {
    /// `release`, `source`, or `unknown`.
    pub channel: String,
    /// Branch name (`main`, `dev`, or a test branch name), when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// Short commit hash (7 characters) for source builds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// Short badge label for test builds (`dev-YYMMDD.X` on `dev`, or the branch name on any
    /// other non-`main` branch). Absent on `main` (release or source) and unknown builds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_label: Option<String>,
}

/// Derives UI-facing build metadata from the compile-time channel and build number.
pub fn build_info(channel: &Channel, build: &str) -> BuildInfo {
    let build = build.trim();
    match channel {
        Channel::Release => BuildInfo {
            channel: "release".into(),
            branch: Some("main".into()),
            commit: None,
            test_label: None,
        },
        Channel::Source { branch, commit } => {
            let short: String = commit.chars().take(7).collect();
            let test_label = match branch.as_str() {
                "main" => None,
                "dev" => Some(if build.is_empty() {
                    "dev".into()
                } else {
                    format!("dev-{build}")
                }),
                other => Some(other.to_string()),
            };
            BuildInfo {
                channel: "source".into(),
                branch: Some(branch.clone()),
                commit: if short.is_empty() { None } else { Some(short) },
                test_label,
            }
        }
        Channel::Unknown => BuildInfo {
            channel: "unknown".into(),
            branch: None,
            commit: None,
            test_label: None,
        },
    }
}

pub fn label_from_json(text: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    value
        .get("build")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("000000.0")
        .to_string()
}

pub fn read_version_label(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|text| label_from_json(&text))
        .unwrap_or_else(|_| label_from_json(EMBEDDED_VERSION))
}

pub fn embedded_version_label() -> String {
    label_from_json(EMBEDDED_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_build_number_is_the_label() {
        // Every merge bumps the build, so check the shape rather than a fixed number.
        let label = embedded_version_label();
        let (date, count) = label.split_once('.').expect("YYMMDD.X");
        assert_eq!(date.len(), 6);
        assert!(date.chars().all(|c| c.is_ascii_digit()));
        assert!(!count.is_empty() && count.chars().all(|c| c.is_ascii_digit()));
        assert_ne!(label, "000000.0");
    }

    #[test]
    fn a_missing_build_falls_back() {
        assert_eq!(label_from_json("{}"), "000000.0");
    }

    #[test]
    fn main_builds_carry_branch_without_test_badge() {
        let release = build_info(&Channel::Release, "261228.0");
        assert_eq!(release.channel, "release");
        assert_eq!(release.branch.as_deref(), Some("main"));
        assert_eq!(release.commit, None);
        assert_eq!(release.test_label, None);

        let main_source = build_info(
            &Channel::Source {
                branch: "main".into(),
                commit: "abcdef1234567890abcdef1234567890abcdef12".into(),
            },
            "261228.0",
        );
        assert_eq!(main_source.channel, "source");
        assert_eq!(main_source.branch.as_deref(), Some("main"));
        assert_eq!(main_source.commit.as_deref(), Some("abcdef1"));
        assert_eq!(main_source.test_label, None);
    }

    #[test]
    fn dev_and_test_branches_produce_test_badge_labels() {
        let dev = build_info(
            &Channel::Source {
                branch: "dev".into(),
                commit: "1234567890abcdef1234567890abcdef12345678".into(),
            },
            "261228.0",
        );
        assert_eq!(dev.channel, "source");
        assert_eq!(dev.branch.as_deref(), Some("dev"));
        assert_eq!(dev.commit.as_deref(), Some("1234567"));
        assert_eq!(dev.test_label.as_deref(), Some("dev-261228.0"));

        let branch = build_info(
            &Channel::Source {
                branch: "fix/bar-badge".into(),
                commit: "fedcba9876543210fedcba9876543210fedcba98".into(),
            },
            "261228.0",
        );
        assert_eq!(branch.channel, "source");
        assert_eq!(branch.branch.as_deref(), Some("fix/bar-badge"));
        assert_eq!(branch.commit.as_deref(), Some("fedcba9"));
        assert_eq!(branch.test_label.as_deref(), Some("fix/bar-badge"));

        let unknown = build_info(&Channel::Unknown, "261228.0");
        assert_eq!(unknown.channel, "unknown");
        assert_eq!(unknown.branch, None);
        assert_eq!(unknown.test_label, None);
    }
}
