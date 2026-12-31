//! Load defaults, merge the user's files, and reject a broken file without crashing.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde_json::Value;

use crate::model::{
    is_id, BridgeSettings, ProviderConfig, RefreshSettings, Settings, Theme, TrayConfig, WindowSettings,
    BUILTIN_THEMES, RETIRED_LAYOUTS, THEME_TOKENS,
};

const SETTINGS_SCHEMA: &str = include_str!("../../../schemas/settings.schema.json");
const TRAY_SCHEMA: &str = include_str!("../../../schemas/tray.schema.json");
const PROVIDER_SCHEMA: &str = include_str!("../../../schemas/provider.schema.json");
const THEME_SCHEMA: &str = include_str!("../../../schemas/theme.schema.json");

const EMBEDDED_SETTINGS: &str = include_str!("../../../config/defaults/settings.json");
const EMBEDDED_TRAY: &str = include_str!("../../../config/defaults/tray.json");
const EMBEDDED_CLAUDE: &str = include_str!("../../../config/defaults/providers/claude-code.json");
const EMBEDDED_CODEX: &str = include_str!("../../../config/defaults/providers/codex.json");
const EMBEDDED_ANTIGRAVITY: &str = include_str!("../../../config/defaults/providers/antigravity.json");
const EMBEDDED_GROK: &str = include_str!("../../../config/defaults/providers/grok.json");
const EMBEDDED_FOREST: &str = include_str!("../../../config/defaults/themes/forest.json");
const EMBEDDED_GOLD: &str = include_str!("../../../config/defaults/themes/gold.json");

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub settings: Settings,
    pub tray: TrayConfig,
    pub providers: Vec<ProviderConfig>,
    pub themes: Vec<Theme>,
    pub notices: Vec<String>,
    /// Lines for the log only: what was changed while loading (e.g. a retired layout).
    pub migrations: Vec<String>,
}

pub fn load_config(defaults_dir: &Path, user_dir: &Path) -> AppConfig {
    let mut notices = Vec::new();
    let mut migrations = Vec::new();
    let settings_value = resolve_object(
        "settings.json",
        &defaults_dir.join("settings.json"),
        EMBEDDED_SETTINGS,
        user_dir.join("settings.json"),
        SETTINGS_SCHEMA,
        &mut notices,
        &mut migrations,
    );
    let tray_value = resolve_object(
        "tray.json",
        &defaults_dir.join("tray.json"),
        EMBEDDED_TRAY,
        user_dir.join("tray.json"),
        TRAY_SCHEMA,
        &mut notices,
        &mut migrations,
    );
    let mut providers = provider_values(defaults_dir, &mut notices);
    apply_user_providers(&mut providers, &user_dir.join("providers"), &mut notices);
    let mut themes = theme_values(defaults_dir, &mut notices);
    apply_user_themes(&mut themes, &user_dir.join("themes"), &mut notices);

    let settings = match serde_json::from_value::<Settings>(settings_value) {
        Ok(settings) => settings,
        Err(err) => {
            notices.push(format!("settings.json: {err}"));
            fallback_settings()
        }
    };
    let tray = match serde_json::from_value::<TrayConfig>(tray_value) {
        Ok(tray) => tray,
        Err(err) => {
            notices.push(format!("tray.json: {err}"));
            fallback_tray()
        }
    };
    let mut providers = deserialize_providers(providers, &mut notices);
    providers.sort_by(|a, b| a.id.cmp(&b.id));
    let themes = deserialize_themes(themes, &mut notices);

    for id in &settings.providers {
        if !providers.iter().any(|provider| &provider.id == id) {
            notices.push(format!("settings.json: unknown provider '{id}'"));
        }
    }

    // Stable order for the widget follows settings, not the file names.
    let order = settings.providers.clone();
    providers.sort_by_key(|provider| {
        order
            .iter()
            .position(|id| id == &provider.id)
            .unwrap_or(usize::MAX)
    });

    AppConfig {
        settings,
        tray,
        providers,
        themes,
        notices,
        migrations,
    }
}

pub fn save_settings(dir: &Path, settings: &Settings) -> Result<(), String> {
    let value = serde_json::to_value(settings).map_err(|err| err.to_string())?;
    if let Some(err) = schema_error(SETTINGS_SCHEMA, &value) {
        return Err(format!("settings.json: {err}"));
    }
    fs::create_dir_all(dir).map_err(|err| err.to_string())?;
    let text = serde_json::to_string_pretty(settings).map_err(|err| err.to_string())? + "\n";
    let tmp = dir.join(".settings.json.tmp");
    fs::write(&tmp, text).map_err(|err| err.to_string())?;
    fs::rename(&tmp, dir.join("settings.json")).map_err(|err| err.to_string())?;
    Ok(())
}

pub fn config_dir_from(windows_appdata: Option<&Path>, config_home: &Path, windows: bool) -> PathBuf {
    if windows {
        if let Some(appdata) = windows_appdata {
            return appdata.join("AI Limits Desktop Counter");
        }
    }
    config_home.join("ai-limits-desktop-counter")
}

pub fn user_config_dir() -> PathBuf {
    if cfg!(windows) {
        let appdata = std::env::var_os("APPDATA").map(PathBuf::from);
        return config_dir_from(appdata.as_deref(), Path::new("."), true);
    }
    let home = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    config_dir_from(None, &home, false)
}

pub fn export_embedded(dir: &Path) -> Result<(), String> {
    let files = [
        ("settings.json", EMBEDDED_SETTINGS),
        ("tray.json", EMBEDDED_TRAY),
        ("providers/claude-code.json", EMBEDDED_CLAUDE),
        ("providers/codex.json", EMBEDDED_CODEX),
        ("providers/antigravity.json", EMBEDDED_ANTIGRAVITY),
        ("providers/grok.json", EMBEDDED_GROK),
        ("themes/forest.json", EMBEDDED_FOREST),
        ("themes/gold.json", EMBEDDED_GOLD),
    ];
    for (name, text) in files {
        let path = dir.join(name);
        if path.exists() {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        fs::write(path, text).map_err(|err| err.to_string())?;
    }
    Ok(())
}

pub fn copy_missing(from: &Path, to: &Path) -> Result<Vec<String>, String> {
    if !from.exists() {
        return Ok(Vec::new());
    }
    let mut copied = Vec::new();
    copy_tree(from, to, from, &mut copied)?;
    Ok(copied)
}

fn copy_tree(from: &Path, to: &Path, root: &Path, copied: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(from).map_err(|err| err.to_string())? {
        let entry = entry.map_err(|err| err.to_string())?;
        let path = entry.path();
        let rel = path.strip_prefix(root).unwrap_or(&path);
        let dest = to.join(rel);
        if path.is_dir() {
            copy_tree(&path, to, root, copied)?;
            continue;
        }
        if dest.exists() {
            continue;
        }
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        fs::copy(&path, &dest).map_err(|err| err.to_string())?;
        copied.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(())
}

/// Files in the user folder that hold the app's state, not configuration.
const STATE_FILES: &[&str] = &["cache.json", "window.json", "taskbar.json"];

pub fn dir_stamp(dir: &Path) -> u64 {
    let mut stamp = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            // The app's own state files change on every read or move; only the
            // configuration counts, or the whole config reloads every minute.
            let state = current == dir
                && path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| STATE_FILES.contains(&name) || name.starts_with('.'));
            if state {
                continue;
            }
            let modified = entry
                .metadata()
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|duration| duration.as_millis() as u64)
                .unwrap_or(0);
            stamp = stamp.wrapping_add(modified).wrapping_add(path.as_os_str().len() as u64);
        }
    }
    stamp
}

fn resolve_object(
    name: &str,
    default_path: &Path,
    embedded: &str,
    user_path: PathBuf,
    schema: &str,
    notices: &mut Vec<String>,
    migrations: &mut Vec<String>,
) -> Value {
    let mut base = read_json_value(default_path).unwrap_or_else(|| parse_embedded(name, embedded, notices));
    strip_schema(&mut base);
    if let Some(err) = schema_error(schema, &base) {
        notices.push(format!("defaults/{name}: {err}"));
        base = parse_embedded(name, embedded, notices);
        strip_schema(&mut base);
    }
    if user_path.exists() {
        match fs::read_to_string(&user_path) {
            Ok(text) => match serde_json::from_str::<Value>(&text) {
                Ok(mut user) => {
                    migrate_user_file(name, &mut user, migrations);
                    let mut merged = base.clone();
                    merge(&mut merged, &user);
                    strip_schema(&mut merged);
                    if let Some(err) = schema_error(schema, &merged) {
                        notices.push(format!("{name}: {err}"));
                    } else {
                        base = merged;
                    }
                }
                Err(err) => notices.push(format!("{name}: line {}: {err}", err.line())),
            },
            Err(err) => notices.push(format!("{name}: {err}")),
        }
    }
    base
}

/// Rewrites values an earlier build wrote and this build no longer accepts, so an old
/// user file keeps loading. The file on disk is not changed; each rewrite is logged.
fn migrate_user_file(name: &str, value: &mut Value, migrations: &mut Vec<String>) {
    match name {
        "settings.json" => {
            if let Some(layout) = value.get("layout").and_then(|v| v.as_str()) {
                if let Some((_, next)) = RETIRED_LAYOUTS.iter().find(|(old, _)| *old == layout) {
                    migrations.push(format!("settings.json: layout '{layout}' was removed, using '{next}'"));
                    value["layout"] = Value::String((*next).to_string());
                }
            }
        }
        "tray.json" => {
            if let Some(items) = value.get_mut("items") {
                drop_retired_layout_options(items, migrations);
                add_tray_action(items, migrations, "toggle-widget", "bring-back", "Bring back widget");
                add_tray_action(items, migrations, "refresh-all", "check-updates", "Check for updates");
            }
        }
        _ => {}
    }
}

/// Tray files written before an action existed get it right after the `after` action, so
/// the user has it without editing files. A menu without `after` stays as it is.
fn add_tray_action(items: &mut Value, migrations: &mut Vec<String>, after: &str, action: &str, label: &str) {
    fn has(items: &[Value], action: &str) -> bool {
        items.iter().any(|item| {
            item.get("action").and_then(|v| v.as_str()) == Some(action)
                || item
                    .get("items")
                    .and_then(|v| v.as_array())
                    .is_some_and(|nested| has(nested, action))
        })
    }
    let Some(list) = items.as_array_mut() else { return };
    if has(list, action) {
        return;
    }
    let Some(at) = list
        .iter()
        .position(|item| item.get("action").and_then(|v| v.as_str()) == Some(after))
    else {
        return;
    };
    list.insert(
        at + 1,
        serde_json::json!({ "type": "action", "label": label, "action": action }),
    );
    migrations.push(format!("tray.json: added \"{label}\" after {after}"));
}

fn drop_retired_layout_options(items: &mut Value, migrations: &mut Vec<String>) {
    let Some(list) = items.as_array_mut() else { return };
    for item in list {
        if item.get("type").and_then(|v| v.as_str()) == Some("submenu") {
            if let Some(nested) = item.get_mut("items") {
                drop_retired_layout_options(nested, migrations);
            }
            continue;
        }
        if item.get("setting").and_then(|v| v.as_str()) != Some("layout") {
            continue;
        }
        if let Some(options) = item.get_mut("options").and_then(|v| v.as_array_mut()) {
            let before = options.len();
            options.retain(|option| {
                !option
                    .as_str()
                    .map(|text| RETIRED_LAYOUTS.iter().any(|(old, _)| *old == text))
                    .unwrap_or(false)
            });
            if options.len() != before {
                migrations.push("tray.json: removed a retired layout from the Layout menu".into());
            }
        }
    }
}

fn provider_values(defaults_dir: &Path, notices: &mut Vec<String>) -> Vec<Value> {
    let embedded = [
        ("claude-code.json", EMBEDDED_CLAUDE),
        ("codex.json", EMBEDDED_CODEX),
        ("antigravity.json", EMBEDDED_ANTIGRAVITY),
        ("grok.json", EMBEDDED_GROK),
    ];
    let mut files: Vec<(String, String)> = embedded
        .iter()
        .map(|(name, text)| ((*name).to_string(), (*text).to_string()))
        .collect();
    read_dir_json(&defaults_dir.join("providers"), &mut files);
    validate_named(files, PROVIDER_SCHEMA, "providers", notices)
}

fn theme_values(defaults_dir: &Path, notices: &mut Vec<String>) -> Vec<Value> {
    let mut files = vec![
        ("forest.json".to_string(), EMBEDDED_FOREST.to_string()),
        ("gold.json".to_string(), EMBEDDED_GOLD.to_string()),
    ];
    read_dir_json(&defaults_dir.join("themes"), &mut files);
    validate_named(files, THEME_SCHEMA, "themes", notices)
}

fn read_dir_json(dir: &Path, files: &mut Vec<(String, String)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        if let Some(slot) = files.iter_mut().find(|(existing, _)| existing == name) {
            slot.1 = text;
        } else {
            files.push((name.to_string(), text));
        }
    }
}

fn validate_named(files: Vec<(String, String)>, schema: &str, folder: &str, notices: &mut Vec<String>) -> Vec<Value> {
    let mut out = Vec::new();
    for (name, text) in files {
        match serde_json::from_str::<Value>(&text) {
            Ok(mut value) => {
                strip_schema(&mut value);
                if let Some(err) = schema_error(schema, &value) {
                    notices.push(format!("{folder}/{name}: {err}"));
                } else {
                    out.push(value);
                }
            }
            Err(err) => notices.push(format!("{folder}/{name}: line {}: {err}", err.line())),
        }
    }
    out
}

fn apply_user_providers(base: &mut Vec<Value>, dir: &Path, notices: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("provider.json");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                notices.push(format!("providers/{name}: {err}"));
                continue;
            }
        };
        let mut value = match serde_json::from_str::<Value>(&text) {
            Ok(value) => value,
            Err(err) => {
                notices.push(format!("providers/{name}: line {}: {err}", err.line()));
                continue;
            }
        };
        strip_schema(&mut value);
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        if let Some(existing) = base.iter_mut().find(|item| item.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
            let mut merged = (*existing).clone();
            merge(&mut merged, &value);
            strip_schema(&mut merged);
            if let Some(err) = schema_error(PROVIDER_SCHEMA, &merged) {
                notices.push(format!("providers/{name}: {err}"));
            } else {
                *existing = merged;
            }
        } else if let Some(err) = schema_error(PROVIDER_SCHEMA, &value) {
            notices.push(format!("providers/{name}: {err}"));
        } else {
            base.push(value);
        }
    }
}

fn apply_user_themes(base: &mut Vec<Value>, dir: &Path, notices: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    for path in paths {
        if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("theme.json");
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) => {
                notices.push(format!("themes/{name}: {err}"));
                continue;
            }
        };
        let mut value = match serde_json::from_str::<Value>(&text) {
            Ok(value) => value,
            Err(err) => {
                notices.push(format!("themes/{name}: line {}: {err}", err.line()));
                continue;
            }
        };
        strip_schema(&mut value);
        if let Some(err) = schema_error(THEME_SCHEMA, &value) {
            notices.push(format!("themes/{name}: {err}"));
            continue;
        }
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("");
        if base.iter().any(|item| item.get("id").and_then(|v| v.as_str()) == Some(id)) {
            if let Some(existing) = base.iter_mut().find(|item| item.get("id").and_then(|v| v.as_str()) == Some(id)) {
                *existing = value;
            }
        } else {
            base.push(value);
        }
    }
}

fn deserialize_providers(values: Vec<Value>, notices: &mut Vec<String>) -> Vec<ProviderConfig> {
    let mut out = Vec::new();
    for value in values {
        let name = value.get("id").and_then(|v| v.as_str()).unwrap_or("provider").to_string();
        match serde_json::from_value::<ProviderConfig>(value) {
            Ok(provider) => {
                if !color_channels_ok(&provider.color) {
                    notices.push(format!("providers/{name}.json: color channels must be 0-255"));
                    continue;
                }
                if provider.reader == "command" && provider.map.is_none() {
                    notices.push(format!(
                        "providers/{}.json: command reader has no map, so it shows no data",
                        provider.id
                    ));
                }
                out.push(provider);
            }
            Err(err) => notices.push(format!("providers/{name}.json: {err}")),
        }
    }
    out
}

fn deserialize_themes(values: Vec<Value>, notices: &mut Vec<String>) -> Vec<Theme> {
    // Built-in themes live in tokens.css; include them first so Settings lists them
    // alongside themes/*.json (matching the browser preview).
    let mut out: Vec<Theme> = BUILTIN_THEMES
        .iter()
        .map(|(id, name)| Theme {
            id: (*id).to_string(),
            name: (*name).to_string(),
            tokens: Vec::new(),
        })
        .collect();
    for value in values {
        let id = value.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let name = value.get("name").and_then(|v| v.as_str()).unwrap_or(&id).to_string();
        if !is_id(&id) {
            notices.push(format!("themes/{id}.json: invalid id"));
            continue;
        }
        if BUILTIN_THEMES.iter().any(|(builtin, _)| *builtin == id) {
            notices.push(format!("themes/{id}.json: '{id}' is a built-in theme and was skipped"));
            continue;
        }
        let mut tokens = Vec::new();
        if let Some(map) = value.get("tokens").and_then(|v| v.as_object()) {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            for key in keys {
                if THEME_TOKENS.contains(&key.as_str()) {
                    if let Some(text) = map.get(key).and_then(|v| v.as_str()) {
                        if token_value_ok(text) {
                            tokens.push((key.clone(), text.to_string()));
                        } else {
                            notices.push(format!("themes/{id}.json: ignored token '{key}' with an unsupported value"));
                        }
                    }
                } else {
                    notices.push(format!("themes/{id}.json: ignored unknown token '{key}'"));
                }
            }
        }
        out.push(Theme { id, name, tokens });
    }
    out
}

fn token_value_ok(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 40
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '#' | ',' | '.' | '%' | ' ' | '-' | '(' | ')'))
}

fn color_channels_ok(color: &str) -> bool {
    let parts: Vec<_> = color.split(',').map(|part| part.trim().parse::<u16>()).collect();
    parts.len() == 3 && parts.iter().all(|part| part.as_ref().map(|n| *n <= 255).unwrap_or(false))
}

fn parse_embedded(name: &str, text: &str, notices: &mut Vec<String>) -> Value {
    match serde_json::from_str(text) {
        Ok(mut value) => {
            strip_schema(&mut value);
            value
        }
        Err(err) => {
            notices.push(format!("embedded {name}: {err}"));
            Value::Object(serde_json::Map::new())
        }
    }
}

fn read_json_value(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn strip_schema(value: &mut Value) {
    if let Some(map) = value.as_object_mut() {
        map.remove("$schema");
    }
}

fn merge(base: &mut Value, overlay: &Value) {
    match (base, overlay) {
        (Value::Object(base), Value::Object(overlay)) => {
            for (key, value) in overlay {
                if key == "$schema" {
                    continue;
                }
                if let Some(slot) = base.get_mut(key) {
                    if slot.is_object() && value.is_object() {
                        merge(slot, value);
                    } else {
                        *slot = value.clone();
                    }
                } else {
                    base.insert(key.clone(), value.clone());
                }
            }
        }
        (base, overlay) => *base = overlay.clone(),
    }
}

fn schema_error(schema_text: &str, instance: &Value) -> Option<String> {
    let schema: Value = serde_json::from_str(schema_text).ok()?;
    let validator = jsonschema::draft7::new(&schema).ok()?;
    let mut errors = validator.iter_errors(instance);
    errors.next().map(|err| {
        let path = err.instance_path.to_string();
        if path.is_empty() {
            err.to_string()
        } else {
            format!("{path}: {err}")
        }
    })
}

fn fallback_settings() -> Settings {
    serde_json::from_str::<Value>(EMBEDDED_SETTINGS)
        .ok()
        .map(|mut value| {
            strip_schema(&mut value);
            value
        })
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_else(hard_settings)
}

fn fallback_tray() -> TrayConfig {
    serde_json::from_str::<Value>(EMBEDDED_TRAY)
        .ok()
        .map(|mut value| {
            strip_schema(&mut value);
            value
        })
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or(TrayConfig {
            left_click: "toggle-widget".into(),
            items: Vec::new(),
        })
}

fn hard_settings() -> Settings {
    Settings {
        window: WindowSettings {
            always_on_top: true,
            dock: "bottom-right".into(),
            margin: 12,
            lock_position: false,
            scale: 1.0,
            opacity: 0.92,
            click_through: false,
            show_header: true,
            taskbar_dock: true,
            taskbar_place: "above-taskbar".into(),
            auto_height: true,
        },
        refresh: RefreshSettings {
            enabled: true,
            interval_minutes: 15,
            on_start: true,
            start_retries_minutes: vec![1, 3],
        },
        layout: "compact".into(),
        theme: "reactor".into(),
        motion: "full".into(),
        low_threshold: 0.15,
        start_with_windows: false,
        providers: vec![
            "claude-code".into(),
            "codex".into(),
            "antigravity".into(),
            "grok".into(),
        ],
        bridge: BridgeSettings {
            enabled: true,
            ports: vec![7700, 7701],
            prefer: "stable".into(),
        },
        demo: false,
        check_updates: true,
        login_folders: Default::default(),
        start_counter: Default::default(),
    }
}

pub fn repo_defaults_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../config/defaults")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH as EPOCH};

    fn scratch() -> PathBuf {
        let nanos = SystemTime::now().duration_since(EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("ailimits-cfg-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn shipped_defaults_load_four_providers_and_the_bridge() {
        let loaded = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert_eq!(loaded.settings.bridge.ports, vec![7700, 7701]);
        assert_eq!(loaded.settings.bridge.prefer, "stable");
        assert!(!loaded.settings.demo);
        assert_eq!(loaded.providers.len(), 4);
        assert_eq!(loaded.providers[0].id, "claude-code");
        let theme_ids: Vec<&str> = loaded.themes.iter().map(|theme| theme.id.as_str()).collect();
        assert_eq!(
            theme_ids,
            vec!["reactor", "amber", "aurora", "crimson", "graphite", "forest", "gold"]
        );
        assert!(loaded.themes[..5].iter().all(|theme| theme.tokens.is_empty()));
        assert!(loaded.themes[5..].iter().all(|theme| !theme.tokens.is_empty()));
        assert_eq!(loaded.tray.left_click, "toggle-widget");
    }

    #[test]
    fn a_user_theme_cannot_shadow_a_builtin_theme() {
        let dir = scratch();
        fs::create_dir_all(dir.join("themes")).unwrap();
        fs::write(
            dir.join("themes/reactor.json"),
            r##"{"id":"reactor","name":"Fake","tokens":{"bg-0":"#000000"}}"##,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.iter().any(|note| note.contains("built-in theme")));
        let reactors: Vec<_> = loaded.themes.iter().filter(|theme| theme.id == "reactor").collect();
        assert_eq!(reactors.len(), 1);
        assert_eq!(reactors[0].name, "Reactor");
        assert!(reactors[0].tokens.is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_broken_user_file_is_skipped_and_the_default_stays() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), "{ not json").unwrap();
        fs::write(dir.join("tray.json"), r#"{"leftClick":"quit","items":[{"type":"action","label":"Nope","action":"explode"}]}"#).unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.iter().any(|note| note.starts_with("settings.json:")));
        assert!(loaded.notices.iter().any(|note| note.starts_with("tray.json:")));
        assert_eq!(loaded.settings.layout, "compact");
        assert_eq!(loaded.tray.left_click, "toggle-widget");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_partial_user_file_fills_missing_keys_from_the_defaults() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), r#"{"layout":"minimal","window":{"opacity":0.5}}"#).unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert_eq!(loaded.settings.layout, "minimal");
        assert!((loaded.settings.window.opacity - 0.5).abs() < 0.001);
        assert_eq!(loaded.settings.window.dock, "bottom-right");
        assert_eq!(loaded.settings.refresh.interval_minutes, 15);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_files_do_not_change_the_stamp() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), "{}\n").unwrap();
        let first = dir_stamp(&dir);
        for name in ["cache.json", "window.json", "taskbar.json", ".settings.json.tmp"] {
            fs::write(dir.join(name), "{}\n").unwrap();
        }
        assert_eq!(first, dir_stamp(&dir));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_old_tray_file_gets_bring_back() {
        let dir = scratch();
        fs::write(
            dir.join("tray.json"),
            r#"{"leftClick":"toggle-widget","items":[
                {"type":"action","label":"Show / hide widget","action":"toggle-widget"},
                {"type":"action","label":"Quit","action":"quit"}
            ]}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        match &loaded.tray.items[1] {
            crate::model::TrayItem::Action { action, .. } => assert_eq!(action, "bring-back"),
            other => panic!("expected bring-back, got {other:?}"),
        }
        assert_eq!(loaded.tray.items.len(), 3);
        // A file that has it, or has no Show / hide item, stays as it is.
        fs::write(
            dir.join("tray.json"),
            r#"{"leftClick":"toggle-widget","items":[
                {"type":"action","label":"Quit","action":"quit"}
            ]}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert_eq!(loaded.tray.items.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_old_tray_file_gets_check_for_updates() {
        let dir = scratch();
        fs::write(
            dir.join("tray.json"),
            r#"{"leftClick":"toggle-widget","items":[
                {"type":"action","label":"Refresh now","action":"refresh-all"},
                {"type":"action","label":"Quit","action":"quit"}
            ]}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert_eq!(loaded.tray.items.len(), 3);
        match &loaded.tray.items[1] {
            crate::model::TrayItem::Action { action, .. } => assert_eq!(action, "check-updates"),
            other => panic!("expected check-updates, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_retired_cards_layout_loads_as_compact() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), r#"{"layout":"cards"}"#).unwrap();
        fs::write(
            dir.join("tray.json"),
            r#"{"leftClick":"toggle-widget","items":[
                {"type":"choice","label":"Layout","setting":"layout","options":["compact","cards","minimal"]},
                {"type":"submenu","label":"More","items":[
                    {"type":"choice","label":"Layout","setting":"layout","options":["cards","minimal"]}
                ]}
            ]}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert_eq!(loaded.settings.layout, "compact");
        assert!(loaded.migrations.iter().any(|line| line.contains("'cards'")));
        let options = |item: &crate::model::TrayItem| match item {
            crate::model::TrayItem::Choice { options, .. } => options.clone(),
            _ => Vec::new(),
        };
        assert_eq!(options(&loaded.tray.items[0]), vec!["compact", "minimal"]);
        match &loaded.tray.items[1] {
            crate::model::TrayItem::Submenu { items, .. } => assert_eq!(options(&items[0]), vec!["minimal"]),
            other => panic!("expected a submenu, got {other:?}"),
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_provider_file_can_describe_its_setup() {
        let dir = scratch();
        fs::create_dir_all(dir.join("providers")).unwrap();
        fs::write(
            dir.join("providers/my-cli.json"),
            r#"{"id":"my-cli","name":"My CLI","tile":"MC","color":"1, 2, 3","reader":"command",
                "command":{"program":"my-cli"},"map":{"windows":[]},"setup":{"install":"Install my-cli.","login":"Run my-cli login."}}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        let mine = loaded.providers.iter().find(|p| p.id == "my-cli").unwrap();
        assert_eq!(mine.setup.as_ref().and_then(|s| s.login.clone()).as_deref(), Some("Run my-cli login."));
        let shipped = loaded.providers.iter().find(|p| p.id == "claude-code").unwrap();
        assert!(shipped.setup.as_ref().and_then(|s| s.login.clone()).is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_provider_file_can_give_install_and_login_commands() {
        let dir = scratch();
        fs::create_dir_all(dir.join("providers")).unwrap();
        fs::write(
            dir.join("providers/my-cli.json"),
            r#"{"id":"my-cli","name":"My CLI","tile":"MC","color":"1, 2, 3","reader":"command",
                "command":{"program":"my-cli"},"map":{"windows":[]},
                "setup":{"installCommand":{"program":"winget","args":["install","My.Cli"]},"loginArgs":["login"]}}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        let mine = loaded.providers.iter().find(|p| p.id == "my-cli").unwrap();
        let setup = mine.setup.as_ref().unwrap();
        assert_eq!(setup.install_command.as_ref().unwrap().program, "winget");
        assert_eq!(setup.login_args.as_deref(), Some(&["login".to_string()][..]));
        for id in ["claude-code", "codex", "antigravity", "grok"] {
            let shipped = loaded.providers.iter().find(|p| p.id == id).unwrap();
            let setup = shipped.setup.as_ref().unwrap();
            assert!(setup.login_args.is_some(), "{id} has no log in command");
            if let Some(install) = &setup.install_command {
                crate::terminal_line("t", &install.program, &install.args).unwrap();
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bad_setup_command_is_a_notice_not_a_crash() {
        let dir = scratch();
        fs::create_dir_all(dir.join("providers")).unwrap();
        fs::write(
            dir.join("providers/claude-code.json"),
            r#"{"setup":{"installCommand":{"args":["no program"]}}}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(!loaded.notices.is_empty());
        assert!(loaded.providers.iter().any(|p| p.id == "claude-code"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_unknown_theme_token_is_ignored_with_a_notice() {
        let dir = scratch();
        fs::create_dir_all(dir.join("themes")).unwrap();
        fs::write(
            dir.join("themes/moss.json"),
            r##"{"id":"moss","name":"Moss","tokens":{"bg-0":"#001100","glow":"#fff"}}"##,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.themes.iter().any(|theme| theme.id == "moss"));
        let moss = loaded.themes.iter().find(|theme| theme.id == "moss").unwrap();
        assert_eq!(moss.tokens, vec![("bg-0".into(), "#001100".into())]);
        assert!(loaded.notices.iter().any(|note| note.contains("unknown token 'glow'")));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_user_provider_can_override_a_color() {
        let dir = scratch();
        fs::create_dir_all(dir.join("providers")).unwrap();
        fs::write(
            dir.join("providers/claude-code.json"),
            r#"{"id":"claude-code","name":"Anthropic","tile":"AN","color":"1, 2, 3","reader":"builtin:claude-code"}"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        let claude = loaded.providers.iter().find(|p| p.id == "claude-code").unwrap();
        assert_eq!(claude.color, "1, 2, 3");
        assert_eq!(claude.reader, "builtin:claude-code");
        assert_eq!(loaded.providers.len(), 4);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_settings_round_trips() {
        let dir = scratch();
        let loaded = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let mut settings = loaded.settings;
        settings.demo = true;
        save_settings(&dir, &settings).unwrap();
        let again = load_config(&repo_defaults_dir(), &dir);
        assert!(again.settings.demo);
        assert!(again.notices.is_empty(), "{:?}", again.notices);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn copy_missing_does_not_overwrite() {
        let from = scratch();
        let to = scratch();
        fs::write(from.join("settings.json"), "{}\n").unwrap();
        fs::create_dir_all(to.join("providers")).unwrap();
        fs::write(to.join("settings.json"), "keep\n").unwrap();
        let copied = copy_missing(&from, &to).unwrap();
        assert!(copied.iter().any(|name| name == "settings.json") == false);
        assert_eq!(fs::read_to_string(to.join("settings.json")).unwrap(), "keep\n");
        let _ = fs::remove_dir_all(&from);
        let _ = fs::remove_dir_all(&to);
    }

    #[test]
    fn windows_config_dir_uses_the_app_folder_name() {
        let dir = config_dir_from(Some(Path::new(r"C:\Users\me\AppData\Roaming")), Path::new("/tmp/config"), true);
        assert!(dir.ends_with("AI Limits Desktop Counter"));
        let linux = config_dir_from(None, Path::new("/tmp/config"), false);
        assert!(linux.ends_with("ai-limits-desktop-counter"));
    }

    #[test]
    fn dir_stamp_changes_when_a_file_changes() {
        let dir = scratch();
        fs::write(dir.join("settings.json"), "{}\n").unwrap();
        let first = dir_stamp(&dir);
        fs::write(dir.join("extra.json"), "{}\n").unwrap();
        let second = dir_stamp(&dir);
        assert_ne!(first, second);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn older_settings_without_start_counter_loads_with_default_off() {
        let dir = scratch();
        fs::write(
            dir.join("settings.json"),
            r#"{
              "window": {
                "alwaysOnTop": true,
                "dock": "bottom-right",
                "margin": 12,
                "lockPosition": false,
                "scale": 1.0,
                "opacity": 0.92,
                "clickThrough": false,
                "showHeader": true
              },
              "refresh": { "enabled": true, "intervalMinutes": 15, "onStart": true, "startRetriesMinutes": [1, 3] },
              "layout": "compact",
              "theme": "reactor",
              "motion": "full",
              "lowThreshold": 0.15,
              "startWithWindows": false,
              "providers": ["claude-code", "codex"],
              "bridge": { "enabled": true, "ports": [7700, 7701], "prefer": "stable" },
              "demo": false
            }"#,
        )
        .unwrap();
        let loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        assert!(!loaded.settings.start_counter.enabled);
        assert_eq!(
            loaded.settings.start_counter.providers,
            vec!["claude-code", "codex", "antigravity", "grok"]
        );
        // Validate the raw older file directly against settings.schema.json too.
        let raw: Value = serde_json::from_str(&fs::read_to_string(dir.join("settings.json")).unwrap()).unwrap();
        assert_eq!(schema_error(SETTINGS_SCHEMA, &raw), None);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn start_counter_settings_round_trip_and_provider_can_override_args() {
        let dir = scratch();
        fs::create_dir_all(dir.join("providers")).unwrap();
        fs::write(
            dir.join("providers/my-cli.json"),
            r#"{"id":"my-cli","name":"My CLI","tile":"MC","color":"1, 2, 3","reader":"command",
                "command":{"program":"my-cli"},"startCounterArgs":["ping","hi"],"map":{"windows":[]}}"#,
        )
        .unwrap();
        let mut loaded = load_config(&repo_defaults_dir(), &dir);
        assert!(loaded.notices.is_empty(), "{:?}", loaded.notices);
        let mine = loaded.providers.iter().find(|p| p.id == "my-cli").unwrap();
        assert_eq!(
            mine.start_counter_args.as_deref(),
            Some(&["ping".to_string(), "hi".to_string()][..])
        );

        loaded.settings.start_counter.enabled = true;
        loaded.settings.start_counter.providers = vec!["claude-code".into(), "my-cli".into()];
        save_settings(&dir, &loaded.settings).unwrap();
        let again = load_config(&repo_defaults_dir(), &dir);
        assert!(again.notices.is_empty(), "{:?}", again.notices);
        assert!(again.settings.start_counter.enabled);
        assert_eq!(again.settings.start_counter.providers, vec!["claude-code", "my-cli"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
