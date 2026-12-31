//! Shared shapes for settings, providers and the snapshot the widget draws.

use serde::{Deserialize, Serialize};

pub const BUILTIN_READERS: &[&str] = &[
    "builtin:claude-code",
    "builtin:codex",
    "builtin:antigravity",
    "builtin:grok",
];

pub const TRAY_ACTIONS: &[&str] = &[
    "toggle-widget",
    "bring-back",
    "refresh-all",
    "check-updates",
    "open-settings",
    "open-config-folder",
    "reload-config",
    "open-log",
    "quit",
];

pub const LAYOUTS: &[&str] = &["compact", "minimal"];

/// Layouts that existed in earlier builds and the layout that replaces each of them.
/// A user file that still names one loads with the replacement instead of being rejected.
pub const RETIRED_LAYOUTS: &[(&str, &str)] = &[("cards", "compact")];
pub const MOTIONS: &[&str] = &["full", "calm", "off"];
pub const DOCKS: &[&str] = &["top-left", "top-right", "bottom-left", "bottom-right", "free"];
pub const TASKBAR_PLACES: &[&str] = &["on-taskbar", "above-taskbar"];
pub const BRIDGE_PREFER: &[&str] = &["stable", "testing", "any"];

pub const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("reactor", "Reactor"),
    ("amber", "Amber"),
    ("aurora", "Aurora"),
    ("crimson", "Crimson"),
    ("graphite", "Graphite"),
];

pub const THEME_TOKENS: &[&str] = &[
    "bg-0",
    "bg-1",
    "panel-rgb",
    "accent-rgb",
    "accent-3-rgb",
    "text-1",
    "text-2",
    "text-3",
];

pub fn is_known_action(action: &str) -> bool {
    if TRAY_ACTIONS.contains(&action) {
        return true;
    }
    match action.strip_prefix("refresh:") {
        Some(id) if is_id(id) => true,
        _ => false,
    }
}

pub fn is_id(id: &str) -> bool {
    let mut chars = id.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit() => {}
        _ => return false,
    }
    id.len() <= 41
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WindowSettings {
    pub always_on_top: bool,
    pub dock: String,
    pub margin: i32,
    pub lock_position: bool,
    pub scale: f64,
    pub opacity: f64,
    pub click_through: bool,
    pub show_header: bool,
    /// The widget is a one-line bar at the bottom of the screen (the dock button).
    #[serde(default)]
    pub taskbar_dock: bool,
    /// Where that bar goes: `on-taskbar` (over the taskbar's empty part) or `above-taskbar`.
    #[serde(default = "default_taskbar_place")]
    pub taskbar_place: String,
    /// The window's height follows its content; only the width is the user's.
    #[serde(default = "default_true")]
    pub auto_height: bool,
}

fn default_true() -> bool {
    true
}

fn default_taskbar_place() -> String {
    "above-taskbar".into()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefreshSettings {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub on_start: bool,
    pub start_retries_minutes: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BridgeSettings {
    pub enabled: bool,
    pub ports: Vec<u16>,
    pub prefer: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StartCounterSettings {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_start_counter_providers")]
    pub providers: Vec<String>,
}

impl Default for StartCounterSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            providers: default_start_counter_providers(),
        }
    }
}

fn default_start_counter_providers() -> Vec<String> {
    vec![
        "claude-code".into(),
        "codex".into(),
        "antigravity".into(),
        "grok".into(),
    ]
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub window: WindowSettings,
    pub refresh: RefreshSettings,
    pub layout: String,
    pub theme: String,
    pub motion: String,
    pub low_threshold: f64,
    pub start_with_windows: bool,
    pub providers: Vec<String>,
    pub bridge: BridgeSettings,
    pub demo: bool,
    /// Ask GitHub for a newer build (start + every 6 hours). The Update button needs it.
    #[serde(default = "default_true")]
    pub check_updates: bool,
    /// Login folder per provider id (`setup.loginFolder`). A missing or empty entry keeps
    /// the CLI's own default folder.
    #[serde(default)]
    pub login_folders: std::collections::BTreeMap<String, String>,
    /// Opt-in: send a tiny message once when a provider's 5-hour window is idle (0% used,
    /// no active countdown) to start its 5-hour reset timer.
    #[serde(default)]
    pub start_counter: StartCounterSettings,
}

impl Settings {
    pub fn get_bool(&self, path: &str) -> Option<bool> {
        Some(match path {
            "window.alwaysOnTop" => self.window.always_on_top,
            "window.lockPosition" => self.window.lock_position,
            "window.clickThrough" => self.window.click_through,
            "window.showHeader" => self.window.show_header,
            "window.taskbarDock" => self.window.taskbar_dock,
            "window.autoHeight" => self.window.auto_height,
            "refresh.enabled" => self.refresh.enabled,
            "startCounter.enabled" => self.start_counter.enabled,
            "checkUpdates" => self.check_updates,
            "refresh.onStart" => self.refresh.on_start,
            "startWithWindows" => self.start_with_windows,
            "bridge.enabled" => self.bridge.enabled,
            "demo" => self.demo,
            _ => return None,
        })
    }

    pub fn set_bool(&mut self, path: &str, value: bool) -> bool {
        match path {
            "window.alwaysOnTop" => self.window.always_on_top = value,
            "window.lockPosition" => self.window.lock_position = value,
            "window.clickThrough" => self.window.click_through = value,
            "window.showHeader" => self.window.show_header = value,
            "window.taskbarDock" => self.window.taskbar_dock = value,
            "window.autoHeight" => self.window.auto_height = value,
            "refresh.enabled" => self.refresh.enabled = value,
            "startCounter.enabled" => self.start_counter.enabled = value,
            "checkUpdates" => self.check_updates = value,
            "refresh.onStart" => self.refresh.on_start = value,
            "startWithWindows" => self.start_with_windows = value,
            "bridge.enabled" => self.bridge.enabled = value,
            "demo" => self.demo = value,
            _ => return false,
        }
        true
    }

    pub fn get_choice(&self, path: &str) -> Option<String> {
        Some(match path {
            "window.dock" => self.window.dock.clone(),
            "window.taskbarPlace" => self.window.taskbar_place.clone(),
            "layout" => self.layout.clone(),
            "theme" => self.theme.clone(),
            "motion" => self.motion.clone(),
            "bridge.prefer" => self.bridge.prefer.clone(),
            _ => return None,
        })
    }

    pub fn set_choice(&mut self, path: &str, value: &str) -> bool {
        let ok = match path {
            "window.dock" => DOCKS.contains(&value),
            "window.taskbarPlace" => TASKBAR_PLACES.contains(&value),
            "layout" => LAYOUTS.contains(&value),
            "motion" => MOTIONS.contains(&value),
            "bridge.prefer" => BRIDGE_PREFER.contains(&value),
            "theme" => is_id(value),
            _ => return false,
        };
        if !ok {
            return false;
        }
        match path {
            "window.dock" => self.window.dock = value.to_string(),
            "window.taskbarPlace" => self.window.taskbar_place = value.to_string(),
            "layout" => self.layout = value.to_string(),
            "motion" => self.motion = value.to_string(),
            "bridge.prefer" => self.bridge.prefer = value.to_string(),
            "theme" => self.theme = value.to_string(),
            _ => return false,
        }
        true
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CommandConfig {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub paths: Vec<String>,
    #[serde(default)]
    pub env: serde_json::Map<String, serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub tile: String,
    pub color: String,
    pub reader: String,
    #[serde(default)]
    pub command: Option<CommandConfig>,
    #[serde(default = "default_timeout")]
    pub timeout_seconds: u64,
    /// Arguments passed to `command.program` to send a tiny single-turn message when
    /// auto-starting an idle 5-hour counter. `Some(vec![])` disables it for this provider;
    /// `None` uses the built-in reader's default if one exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_counter_args: Option<Vec<String>>,
    #[serde(default)]
    pub links: serde_json::Map<String, serde_json::Value>,
    #[serde(default)]
    pub map: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<ProviderSetup>,
}

/// Steps a provider file gives the user: how to install its CLI and log in, as text and,
/// optionally, as commands the setup panel runs in a visible terminal on a click.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderSetup {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login: Option<String>,
    /// The "Install" button: a command run in a new terminal window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install_command: Option<SetupCommand>,
    /// The "Log in" button: the provider's own program (`command`) with these arguments,
    /// run in a new terminal window. An empty list starts the program alone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_args: Option<Vec<String>>,
    /// The environment variable that moves the CLI's login folder. The setup panel offers a
    /// folder field only for providers that name one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub login_folder: Option<LoginFolderSpec>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LoginFolderSpec {
    /// e.g. `CODEX_HOME`.
    pub env: String,
    /// The CLI's own folder, shown when the field is empty (e.g. `%USERPROFILE%\\.codex`).
    pub default: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetupCommand {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_timeout() -> u64 {
    30
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum TrayItem {
    Action { label: String, action: String },
    Separator,
    Toggle { label: String, setting: String },
    Choice {
        label: String,
        setting: String,
        options: Vec<String>,
    },
    Submenu { label: String, items: Vec<TrayItem> },
    Open { label: String, target: String },
    Command {
        label: String,
        command: String,
        #[serde(default)]
        args: Vec<String>,
        #[serde(default)]
        cwd: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrayConfig {
    pub left_click: String,
    pub items: Vec<TrayItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub tokens: Vec<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WindowReading {
    pub id: String,
    pub label: String,
    pub used: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MoneyReading {
    pub id: String,
    pub label: String,
    pub currency: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spent: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub balance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resets_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Issue {
    pub code: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSnapshot {
    pub id: String,
    pub name: String,
    pub tile: String,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub windows: Vec<WindowReading>,
    #[serde(default)]
    pub money: Vec<MoneyReading>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<Issue>,
    #[serde(default)]
    pub stale: bool,
    #[serde(default = "installed_by_default")]
    pub installed: bool,
}

fn installed_by_default() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeInfo {
    pub connected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(default)]
    pub others: Vec<String>,
    pub read_only: bool,
}

impl BridgeInfo {
    pub fn disconnected() -> Self {
        Self {
            connected: false,
            instance: None,
            label: None,
            port: None,
            others: Vec::new(),
            read_only: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub tile: String,
    pub installed: bool,
    /// `builtin:<id>` or `command`.
    pub reader: String,
    /// The program the reader runs, as written in the provider file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<ProviderSetup>,
    #[serde(default)]
    pub links: serde_json::Map<String, serde_json::Value>,
    /// Whether this provider has a command to auto-start an idle 5-hour counter.
    #[serde(default)]
    pub supports_start_counter: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub providers: Vec<ProviderSnapshot>,
    pub catalog: Vec<CatalogEntry>,
    pub notices: Vec<String>,
    pub settings: Settings,
    pub themes: Vec<Theme>,
    pub bridge: BridgeInfo,
    pub version_label: String,
    pub demo: bool,
    pub as_of: String,
    /// `demo`, `bridge` or `none`.
    pub source: String,
    /// A newer build and the Update button's state.
    #[serde(default)]
    pub update: crate::update::UpdateInfo,
    /// Channel, branch, and test-build badge metadata for this executable.
    #[serde(default)]
    pub build: crate::version::BuildInfo,
}

/// Drop anything that must never reach the log or the UI.
pub fn redact(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    let key = "x-aos-token";
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(at) = lower.find(key) else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..at + key.len()]);
        let after = &rest[at + key.len()..];
        let trimmed = after.trim_start_matches([':', ' ', '=']);
        let skipped = after.len() - trimmed.len();
        out.push_str(&rest[at + key.len()..at + key.len() + skipped]);
        let end = trimmed
            .find(|c: char| c == '\n' || c == '\r' || c == ',' || c == ' ' || c == '"' || c == '}')
            .unwrap_or(trimmed.len());
        out.push_str("redacted");
        rest = &trimmed[end..];
    }
    out
}
