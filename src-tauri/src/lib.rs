//! Tauri shell: frameless widget window, tray menu, and the AgenticOS poll.
//! Limit numbers come from `ai-limits-core`. This file only hosts them.

use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

#[cfg(windows)]
use ai_limits_core::CREATE_NEW_CONSOLE;
use ai_limits_core::{
    after_failure, after_success, assemble, choose_instance, copy_missing, dir_stamp,
    bar_rect, build_info, dock_position, evaluate_counter_start, fit_height as fit_height_rect, due, embedded_demo, embedded_version_label, export_embedded, load_cache,
    load_config, locate_program, merge_reading, build_command, probe, terminal_line, read_limits, read_provider_in,
    read_version_label, redact, refresh_provider as bridge_refresh, save_cache,
    save_settings as write_settings, slot_at_start, start_counter_args, start_counter_in, startup_command, user_config_dir, is_id, AppConfig,
    BarPlace, BarSpot, bar_spot_for, FULL_WIDTH, BridgeInfo, CacheRow, CounterAction, Dock, Instance, Issue, ProviderConfig, ProviderSnapshot, Rect, Settings, Slot,
    Snapshot, TrayItem, Watchdog, channel_from, check_update, download_release, remove_leftovers, source_root,
    swap_executable, write_release_marker, Channel, Found, UpdateInfo,
};
use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, PhysicalSize, RunEvent, State, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, WindowEvent,
};

struct Model {
    config: AppConfig,
    instances: Vec<Instance>,
    limits: Value,
    status: Value,
    bridge_notice: Option<String>,
    extra_notices: Vec<String>,
    stamp: u64,
    version: String,
    was_connected: bool,
}

#[derive(Clone)]
struct CommandLaunch {
    program: String,
    args: Vec<String>,
    cwd: Option<String>,
}

struct Host {
    user: PathBuf,
    defaults: PathBuf,
    model: Mutex<Model>,
    io: Mutex<()>,
    tray_open: Mutex<HashMap<String, String>>,
    tray_command: Mutex<HashMap<String, CommandLaunch>>,
    expected_pos: Mutex<Option<(i32, i32)>>,
    /// The bar's size from its last own placement (physical px).
    expected_size: Mutex<Option<(u32, u32)>>,
    window_ready: std::sync::atomic::AtomicBool,
    /// The bar of the dock button is drawn over the taskbar (kept above it on Windows).
    bar_on_taskbar: std::sync::atomic::AtomicBool,
    /// Window x when a drag of the bar started.
    bar_drag_from: Mutex<Option<i32>>,
    /// The widget window while it is registered as an app bar (the strip above the taskbar
    /// reserves its screen space on Windows).
    app_bar: Mutex<Option<isize>>,
    cli: Mutex<Vec<CacheRow>>,
    /// Serializes CLI reads without blocking a snapshot paint.
    cli_gate: Mutex<()>,
    /// The last update check and what it found.
    update: Mutex<UpdateState>,
    /// When the widget page last sent a heartbeat (ms since the epoch, 0: not yet).
    heartbeat_ms: std::sync::atomic::AtomicU64,
    /// The user hid the widget (minimize button or tray): a recovery leaves it hidden.
    user_hidden: std::sync::atomic::AtomicBool,
    /// Display sleep, monitor changes and a lost page (`ai_limits_core::Watchdog`).
    watchdog: Mutex<Watchdog>,
    /// The next bar placement goes to the monitor saved in `taskbar.json`.
    restore_monitor: std::sync::atomic::AtomicBool,
    /// Placements the bar made itself in a short time, so it does not fight Windows.
    bar_fixes: Mutex<(std::time::Instant, u32)>,
    /// The widget's window handle, read once: asking Tauri for it later needs the window's
    /// thread, which may be the thing that hangs.
    #[cfg_attr(not(windows), allow(dead_code))]
    widget_hwnd: std::sync::atomic::AtomicIsize,
}

/// What the window's thread is doing, for the log when it stops answering.
static UI_STEP: Mutex<&'static str> = Mutex::new("starting");

fn ui_step(name: &'static str) {
    *lock(&UI_STEP) = name;
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// The log is kept to about this size; the older part goes to `log.1.txt`.
const LOG_LIMIT: u64 = 5 * 1024 * 1024;

#[derive(Default)]
struct UpdateState {
    info: UpdateInfo,
    found: Option<Found>,
}

enum Refresh {
    /// Background pass: probe the bridge, run CLIs that are due.
    None,
    All,
    One(String),
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

fn parse_stamp(value: &Option<String>) -> Option<chrono::DateTime<Utc>> {
    value
        .as_deref()
        .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
        .map(|time| time.with_timezone(&Utc))
}

fn stamp(time: chrono::DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn slot_from(row: &CacheRow, fallback: chrono::DateTime<Utc>) -> Slot {
    Slot {
        attempts: row.attempts,
        hold: row.hold,
        next_at: parse_stamp(&row.next_at),
        started_at: parse_stamp(&row.started_at).unwrap_or(fallback),
    }
}

fn store_slot(row: &mut CacheRow, slot: &Slot) {
    row.attempts = slot.attempts;
    row.hold = slot.hold;
    row.started_at = Some(stamp(slot.started_at));
    row.next_at = slot.next_at.map(stamp);
}

fn blank_snapshot(provider: &ProviderConfig) -> ProviderSnapshot {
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

fn apply_startup(user: &Path, enabled: bool) {
    let exe = std::env::current_exe()
        .map(|path| path.display().to_string())
        .unwrap_or_default();
    let command = startup_command(&exe);
    #[cfg(windows)]
    {
        if let Err(err) = write_run_key(enabled, &command) {
            log_line(user, &format!("start with Windows: {err}"));
        }
    }
    #[cfg(not(windows))]
    {
        let _ = command;
        if enabled {
            log_line(user, "Start with Windows applies only on Windows.");
        }
    }
}

#[cfg(windows)]
fn write_run_key(enabled: bool, command: &str) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
        .map_err(|err| err.to_string())?;
    let name = "AI Limits Desktop Counter";
    if enabled {
        key.set_value(name, &command)
            .map_err(|err| err.to_string())?;
    } else if let Err(err) = key.delete_value(name) {
        if err.kind() != std::io::ErrorKind::NotFound {
            return Err(err.to_string());
        }
    }
    Ok(())
}

fn log_line(dir: &Path, message: &str) {
    let message = redact(message);
    let stamp = Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true);
    let line = format!("{stamp} {message}\n");
    eprintln!("{stamp} {message}");
    let path = dir.join("log.txt");
    if fs::metadata(&path).is_ok_and(|meta| meta.len() > LOG_LIMIT) {
        let _ = fs::rename(&path, dir.join("log.1.txt"));
    }
    if let Ok(mut file) = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = file.write_all(line.as_bytes());
    }
}

fn defaults_dir(app: &AppHandle) -> PathBuf {
    if let Ok(resource) = app.path().resource_dir() {
        let bundled = resource.join("defaults");
        if bundled.join("settings.json").exists() {
            return bundled;
        }
        if resource.join("settings.json").exists() {
            return resource;
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../config/defaults")
}

fn version_label(app: &AppHandle) -> String {
    // A release executable carries its own build number. A version.json next to it (the
    // folder's config\ of a main checkout or ZIP) can be older after a self-update, which
    // would make the widget offer the same update again after every restart.
    if build_channel() == Channel::Release {
        return embedded_version_label();
    }
    let mut candidates = Vec::new();
    if let Ok(resource) = app.path().resource_dir() {
        candidates.push(resource.join("version.json"));
        candidates.push(resource.join("../config/version.json"));
    }
    candidates.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../config/version.json"));
    for path in candidates {
        if path.exists() {
            return read_version_label(&path);
        }
    }
    embedded_version_label()
}

impl Host {
    fn assemble(self: &Host) -> Snapshot {
        let model = lock(&self.model);
        let prefer = model.config.settings.bridge.prefer.clone();
        let chosen = choose_instance(&model.instances, &prefer).cloned();
        let others = model
            .instances
            .iter()
            .filter(|item| chosen.as_ref().map(|picked| picked.port) != Some(item.port))
            .map(|item| item.label.clone())
            .collect();
        let connected = chosen.is_some() && model.config.settings.bridge.enabled;
        let info = BridgeInfo {
            connected,
            instance: chosen.as_ref().map(|item| item.instance.clone()),
            label: chosen.as_ref().map(|item| item.label.clone()),
            port: chosen.as_ref().map(|item| item.port),
            others,
            read_only: chosen
                .as_ref()
                .map(|item| !item.has_token())
                .unwrap_or(true),
        };
        let limits = if connected { Some(&model.limits) } else { None };
        let status = if connected { Some(&model.status) } else { None };
        let cli: Vec<ProviderSnapshot> = lock(&self.cli)
            .iter()
            .map(|row| row.snapshot.clone())
            .collect();
        let mut snapshot = assemble(
            &model.config,
            Some(&embedded_demo()),
            limits,
            status,
            info,
            model.bridge_notice.clone(),
            &cli,
            &model.version,
            Utc::now(),
        );
        snapshot.notices.extend(model.extra_notices.iter().cloned());
        snapshot.update = lock(&self.update).info.clone();
        // The number compiled in, not the folder's version.json: after a failed build the
        // folder can be ahead of the program that is running.
        snapshot.build = build_info(&build_channel(), &embedded_version_label());
        snapshot
    }

    fn sync(self: &Host, refresh: Refresh) -> Snapshot {
        let _io = lock(&self.io);
        self.sync_bridge(&refresh);
        drop(_io);
        self.read_clis(&refresh);
        self.assemble()
    }

    fn sync_bridge(self: &Host, refresh: &Refresh) {
        let ports = {
            // Read the stamp and release the lock before reloading or locking again:
            // `std::sync::Mutex` is not reentrant, and holding the first guard here
            // deadlocked the app on its first check (the window stayed on "Loading").
            let known = lock(&self.model).stamp;
            if dir_stamp(&self.user) != known {
                self.reload_from_disk();
            }
            let model = lock(&self.model);
            if model.config.settings.bridge.enabled {
                model.config.settings.bridge.ports.clone()
            } else {
                Vec::new()
            }
        };
        let found = if ports.is_empty() {
            Vec::new()
        } else {
            probe(&ports)
        };
        let mut refresh_errors = Vec::new();
        if matches!(refresh, Refresh::All | Refresh::One(_)) {
            let (prefer, ids) = {
                let model = lock(&self.model);
                (
                    model.config.settings.bridge.prefer.clone(),
                    model.config.settings.providers.clone(),
                )
            };
            if let Some(instance) = choose_instance(&found, &prefer) {
                if instance.has_token() {
                    let targets: Vec<String> = match &refresh {
                        Refresh::One(id) => vec![id.clone()],
                        _ => ids,
                    };
                    for id in targets {
                        if let Err(err) = bridge_refresh(instance, &id) {
                            refresh_errors.push(format!("{id}: {}", redact(&err.to_string())));
                        }
                    }
                } else {
                    refresh_errors.push(
                        "AgenticOS did not share a refresh token; showing its latest limits."
                            .into(),
                    );
                }
            }
        }
        let read = if let Some(instance) = {
            let prefer = lock(&self.model).config.settings.bridge.prefer.clone();
            choose_instance(&found, &prefer).cloned()
        } {
            match read_limits(&instance) {
                Ok(pair) => Some(pair),
                Err(err) => {
                    refresh_errors.push(redact(&err.to_string()));
                    None
                }
            }
        } else {
            None
        };
        {
            let mut model = lock(&self.model);
            let connected = !found.is_empty() && model.config.settings.bridge.enabled;
            if connected != model.was_connected {
                let label = choose_instance(&found, &model.config.settings.bridge.prefer)
                    .map(|item| format!("{} on port {}", item.label, item.port))
                    .unwrap_or_else(|| "none".into());
                log_line(
                    &self.user,
                    &if connected {
                        format!("AgenticOS bridge connected: {label}")
                    } else {
                        "AgenticOS bridge disconnected".into()
                    },
                );
            }
            model.was_connected = connected;
            model.instances = found;
            if let Some((limits, status)) = read {
                model.limits = limits;
                model.status = status;
            } else if !connected {
                model.limits = Value::Null;
                model.status = Value::Null;
            }
            model.bridge_notice = refresh_errors.into_iter().next();
        }
    }

    fn read_clis(self: &Host, refresh: &Refresh) {
        let _gate = lock(&self.cli_gate);
        let now = Utc::now();
        let (skip, refresh_settings, start_counter_settings, providers, selected, folders) = {
            let model = lock(&self.model);
            let connected = model.was_connected && model.config.settings.bridge.enabled;
            (
                model.config.settings.demo || connected,
                model.config.settings.refresh.clone(),
                model.config.settings.start_counter.clone(),
                model.config.providers.clone(),
                model.config.settings.providers.clone(),
                model.config.settings.login_folders.clone(),
            )
        };
        if skip {
            return;
        }
        let mut planned: Vec<(ProviderConfig, Slot)> = Vec::new();
        {
            let mut rows = lock(&self.cli);
            let mut changed = false;
            for id in &selected {
                let Some(provider) = providers.iter().find(|item| &item.id == id).cloned() else {
                    continue;
                };
                if !rows.iter().any(|row| &row.snapshot.id == id) {
                    rows.push(CacheRow {
                        snapshot: blank_snapshot(&provider),
                        hold: false,
                        attempts: 0,
                        started_at: None,
                        next_at: None,
                        counter_start_flag: 0,
                        counter_start_at: None,
                    });
                }
                let index = rows
                    .iter()
                    .position(|row| &row.snapshot.id == id)
                    .expect("row was just inserted");
                if rows[index].started_at.is_none() {
                    store_slot(
                        &mut rows[index],
                        &slot_at_start(
                            now,
                            refresh_settings.on_start,
                            refresh_settings.enabled,
                            refresh_settings.interval_minutes,
                        ),
                    );
                    changed = true;
                }
                let manual = match refresh {
                    Refresh::All => true,
                    Refresh::One(target) => target == id,
                    _ => false,
                };
                if manual {
                    rows[index].hold = false;
                }
                let slot = slot_from(&rows[index], now);
                if manual || due(now, &slot) {
                    planned.push((provider, slot));
                }
            }
            if changed {
                if let Err(err) = save_cache(&self.user, &rows) {
                    log_line(&self.user, &format!("cache.json: {err}"));
                }
            }
        }
        if !planned.is_empty() {
            refresh_registry_path();
        }
        for (provider, slot) in planned {
            let id = provider.id.clone();
            let report = read_provider_in(&provider, &folders, now);
            // Waits count from the end of this read: the ones before it in the same pass can
            // take longer than the first retry.
            let ended = Utc::now();
            if let Some(issue) = &report.snapshot.issue {
                let detail = issue.detail.clone().unwrap_or_default();
                log_line(&self.user, &format!("{id}: {} {detail}", issue.code));
            } else {
                log_line(&self.user, &format!("{id}: ok"));
            }
            if !report.log.is_empty() {
                log_line(&self.user, &format!("{id} output\n{}", report.log));
            }
            let (should_start, cache_saved) = {
                let mut rows = lock(&self.cli);
                let mut should_start = false;
                if let Some(row) = rows.iter_mut().find(|row| row.snapshot.id == id) {
                    let previous = row.snapshot.clone();
                    row.snapshot = merge_reading(Some(&previous), report.snapshot);
                    let next = if row.snapshot.issue.is_none() {
                        after_success(
                            ended,
                            &slot,
                            refresh_settings.enabled,
                            refresh_settings.interval_minutes,
                        )
                    } else {
                        after_failure(
                            ended,
                            &slot,
                            !report.hold,
                            &refresh_settings.start_retries_minutes,
                            refresh_settings.enabled,
                            refresh_settings.interval_minutes,
                        )
                    };
                    store_slot(row, &next);

                    let supported = start_counter_args(&provider).is_some();
                    let enabled_for_provider = start_counter_settings.enabled
                        && supported
                        && start_counter_settings.providers.iter().any(|p| p == &id);
                    match evaluate_counter_start(
                        &row.snapshot,
                        row.counter_start_flag,
                        enabled_for_provider,
                        ended,
                    ) {
                        CounterAction::Skip { next_flag } => {
                            if row.counter_start_flag != next_flag {
                                log_line(
                                    &self.user,
                                    &format!("{id}: 5h counter guard reset to {next_flag}"),
                                );
                            }
                            row.counter_start_flag = next_flag;
                        }
                        CounterAction::Start { next_flag } => {
                            row.counter_start_flag = next_flag;
                            row.counter_start_at = Some(stamp(ended));
                            should_start = true;
                        }
                    }
                }
                let saved = match save_cache(&self.user, &rows) {
                    Ok(()) => true,
                    Err(err) => {
                        log_line(&self.user, &format!("cache.json: {err}"));
                        false
                    }
                };
                (should_start, saved)
            };

            if should_start && !cache_saved {
                log_line(
                    &self.user,
                    &format!("{id}: skipping 5h counter start because cache.json could not be saved"),
                );
                continue;
            }
            if should_start {
                log_line(
                    &self.user,
                    &format!("{id}: 5h window is idle, starting 5h counter (guard=1)"),
                );
                let start_report = start_counter_in(&provider, &folders);
                if !start_report.log.is_empty() {
                    log_line(
                        &self.user,
                        &format!("{id} start-counter output\n{}", start_report.log),
                    );
                }
                if start_report.ok {
                    log_line(
                        &self.user,
                        &format!("{id}: start-counter ok, re-reading limits"),
                    );
                    let followup_now = Utc::now();
                    let followup = read_provider_in(&provider, &folders, followup_now);
                    let followup_ended = Utc::now();
                    if let Some(issue) = &followup.snapshot.issue {
                        let detail = issue.detail.clone().unwrap_or_default();
                        log_line(&self.user, &format!("{id}: {} {detail}", issue.code));
                    } else {
                        log_line(&self.user, &format!("{id}: ok (after start-counter)"));
                    }
                    if !followup.log.is_empty() {
                        log_line(&self.user, &format!("{id} output\n{}", followup.log));
                    }
                    let mut rows = lock(&self.cli);
                    if let Some(row) = rows.iter_mut().find(|row| row.snapshot.id == id) {
                        let previous = row.snapshot.clone();
                        row.snapshot = merge_reading(Some(&previous), followup.snapshot);
                        let next = if row.snapshot.issue.is_none() {
                            after_success(
                                followup_ended,
                                &slot,
                                refresh_settings.enabled,
                                refresh_settings.interval_minutes,
                            )
                        } else {
                            after_failure(
                                followup_ended,
                                &slot,
                                !followup.hold,
                                &refresh_settings.start_retries_minutes,
                                refresh_settings.enabled,
                                refresh_settings.interval_minutes,
                            )
                        };
                        store_slot(row, &next);
                        // Pass enabled_for_provider = false: a follow-up read may reset the
                        // guard to 0 if the 5h timer is now active, or leave it at 1 if still
                        // idle, and can never trigger another mini-message.
                        if let CounterAction::Skip { next_flag } = evaluate_counter_start(
                            &row.snapshot,
                            row.counter_start_flag,
                            false,
                            followup_ended,
                        ) {
                            if row.counter_start_flag != next_flag {
                                log_line(
                                    &self.user,
                                    &format!("{id}: 5h counter active after start (guard={next_flag})"),
                                );
                            }
                            row.counter_start_flag = next_flag;
                        }
                    }
                    if let Err(err) = save_cache(&self.user, &rows) {
                        log_line(&self.user, &format!("cache.json: {err}"));
                    }
                } else {
                    let reason = start_report.error.unwrap_or_else(|| "failed".into());
                    log_line(&self.user, &format!("{id}: start-counter failed: {reason}"));
                    let mut rows = lock(&self.cli);
                    if let Some(row) = rows.iter_mut().find(|row| row.snapshot.id == id) {
                        // Keep cached good windows intact and leave counter_start_flag at 1
                        // so a failing start never loops.
                        row.snapshot.issue = Some(Issue {
                            code: "message".into(),
                            detail: Some(format!("start 5h counter failed: {reason}")),
                        });
                    }
                    if let Err(err) = save_cache(&self.user, &rows) {
                        log_line(&self.user, &format!("cache.json: {err}"));
                    }
                }
            }
        }
    }

    fn cli_wait(self: &Host) -> Duration {
        let now = Utc::now();
        let cap = Duration::from_secs(15);
        let skip = {
            let model = lock(&self.model);
            model.config.settings.demo
                || (model.was_connected && model.config.settings.bridge.enabled)
        };
        if skip {
            return cap;
        }
        let rows = lock(&self.cli);
        let mut wait = cap;
        for row in rows.iter() {
            if row.hold {
                continue;
            }
            let Some(at) = parse_stamp(&row.next_at) else {
                continue;
            };
            if at <= now {
                return Duration::from_millis(200);
            }
            let secs = (at - now).num_seconds().clamp(1, 15) as u64;
            wait = wait.min(Duration::from_secs(secs));
        }
        wait
    }

    fn reload_from_disk(self: &Host) {
        let loaded = load_config(&self.defaults, &self.user);
        let mut model = lock(&self.model);
        for line in loaded.notices.iter().chain(loaded.migrations.iter()) {
            log_line(&self.user, line);
        }
        model.config = loaded;
        model.stamp = dir_stamp(&self.user);
    }
}

/// Where this executable came from (set by build.rs).
fn build_channel() -> Channel {
    channel_from(
        env!("AI_LIMITS_BUILT_CHANNEL"),
        env!("AI_LIMITS_BUILT_BRANCH"),
        env!("AI_LIMITS_BUILT_COMMIT"),
    )
}

const UPDATE_FIRST_CHECK: std::time::Duration = std::time::Duration::from_secs(20);
const UPDATE_EVERY: std::time::Duration = std::time::Duration::from_secs(6 * 3600);
const UPDATE_RETRY: std::time::Duration = std::time::Duration::from_secs(3600);

/// Asks GitHub for a newer build 20 s after the start and then every 6 hours, while
/// `checkUpdates` is on. The answer only shows the Update button; nothing is installed
/// until the user presses it.
fn watch_updates(app: AppHandle, host: std::sync::Arc<Host>) {
    let channel = build_channel();
    log_line(&host.user, &format!("update channel: {}", describe_channel(&channel)));
    if channel == Channel::Unknown {
        return;
    }
    std::thread::spawn(move || {
        let mut next = std::time::Instant::now() + UPDATE_FIRST_CHECK;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(30));
            if std::time::Instant::now() < next || lock(&host.update).info.busy {
                continue;
            }
            if !lock(&host.model).config.settings.check_updates {
                next = std::time::Instant::now() + UPDATE_RETRY;
                continue;
            }
            let ok = run_update_check(&app, &host, &channel);
            next = std::time::Instant::now() + if ok { UPDATE_EVERY } else { UPDATE_RETRY };
        }
    });
}

/// Asks GitHub once and shows the answer: the Update button, and the line in Settings.
/// Returns whether GitHub answered. Does nothing while a check or an update is running.
fn run_update_check(app: &AppHandle, host: &std::sync::Arc<Host>, channel: &Channel) -> bool {
    {
        let mut state = lock(&host.update);
        if state.info.busy || state.info.checking {
            return true;
        }
        state.info.checking = true;
    }
    emit(app, &host.assemble());
    let own = lock(&host.model).version.clone();
    let result = check_update(channel, &own);
    match &result {
        Ok(Some(found)) => log_line(&host.user, &format!("update available: {}", found.label())),
        Ok(None) => log_line(&host.user, "update check: this is the newest build"),
        Err(err) => log_line(&host.user, &format!("update check failed: {err}")),
    }
    let ok = result.is_ok();
    {
        let mut state = lock(&host.update);
        state
            .info
            .record_check(&result, &Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
        if let Ok(found) = result {
            state.found = found;
        }
    }
    emit(app, &host.assemble());
    ok
}

/// Check now in Settings. Asks also when the automatic check is off: the user clicked it.
/// A failed check is part of the snapshot (`update.checkError`).
#[tauri::command(async)]
fn check_updates(app: AppHandle, host: State<std::sync::Arc<Host>>) -> Snapshot {
    run_update_check(&app, host.inner(), &build_channel());
    host.assemble()
}

fn describe_channel(channel: &Channel) -> String {
    match channel {
        Channel::Release => "GitHub releases".into(),
        Channel::Source { branch, commit } => {
            format!("source, branch {branch} at {}", commit.chars().take(7).collect::<String>())
        }
        Channel::Unknown => "none (built without git information, no update check)".into(),
    }
}

/// The Update button. A release build downloads the new executable, checks its SHA-256,
/// puts it in place of the running one and restarts. A build from source opens a visible
/// terminal with `scripts/update.mjs <branch>`, which fetches, rebuilds and restarts.
#[tauri::command(async)]
fn apply_update(app: AppHandle, host: State<std::sync::Arc<Host>>) -> Result<Snapshot, String> {
    let host = host.inner().clone();
    let found = {
        let mut state = lock(&host.update);
        if state.info.busy {
            return Err("An update is already running.".into());
        }
        let Some(found) = state.found.clone() else {
            return Err("No update is available.".into());
        };
        state.info.busy = true;
        state.info.error = None;
        found
    };
    emit(&app, &host.assemble());
    log_line(&host.user, &format!("update: installing {}", found.label()));
    let result = install_update(&app, &host, &found);
    let mut state = lock(&host.update);
    state.info.busy = false;
    if let Err(err) = &result {
        log_line(&host.user, &format!("update failed: {err}"));
        state.info.error = Some(err.clone());
    }
    drop(state);
    let snapshot = host.assemble();
    emit(&app, &snapshot);
    result.map(|_| snapshot)
}

fn install_update(app: &AppHandle, host: &std::sync::Arc<Host>, found: &Found) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|err| format!("the program's own path is unknown: {err}"))?;
    match found {
        Found::Release { exe_url, sha_url, .. } => {
            let bytes = download_release(exe_url, sha_url)?;
            swap_executable(&exe, &bytes)?;
            // get-release.ps1 (Setup.cmd, Update-Stable.cmd) compares this tag with GitHub's.
            if let Err(err) = write_release_marker(&exe, found.label()) {
                log_line(&host.user, &format!("update: {err}"));
            }
            log_line(&host.user, &format!("update: {} is in place, restarting", found.label()));
            release_space(host);
            std::process::Command::new(&exe)
                .spawn()
                .map_err(|err| format!("the new version is installed but did not start: {err}. Start it again by hand."))?;
            app.exit(0);
            Ok(())
        }
        Found::Source { branch, .. } => {
            refresh_registry_path();
            let root = source_root(&exe).ok_or("the source folder with scripts/update.mjs was not found")?;
            let node = locate_program("node", &[]).ok_or("Node.js was not found. Install it, then try again.")?;
            let script = root.join("scripts").join("update.mjs");
            log_line(&host.user, &format!("update: {} {} {branch}", node.display(), script.display()));
            open_terminal(
                "Update AI Limits",
                &node.display().to_string(),
                &[script.display().to_string(), branch.clone()],
                &[],
            )
        }
    }
}

fn emit(app: &AppHandle, snapshot: &Snapshot) {
    let _ = app.emit("snapshot", snapshot);
}

fn publish(app: &AppHandle, snapshot: Snapshot, apply: bool) {
    emit(app, &snapshot);
    if !apply {
        return;
    }
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
            apply_window(&app, host.inner());
            if let Err(err) = rebuild_tray(&app, host.inner()) {
                log_line(&host.user, &format!("tray: {err}"));
            }
        }
    });
}

/// Answers at once from what is in memory. The background thread probes AgenticOS and
/// pushes a `snapshot` event when it is done, so a slow or blocked local port never keeps
/// the window on "Loading".
#[tauri::command(async)]
fn snapshot(host: State<std::sync::Arc<Host>>) -> Snapshot {
    host.assemble()
}

#[tauri::command(async)]
fn save_settings(
    app: AppHandle,
    host: State<std::sync::Arc<Host>>,
    settings: Settings,
) -> Result<Snapshot, String> {
    let previous = lock(&host.model).config.settings.start_with_windows;
    write_settings(&host.user, &settings)?;
    {
        let mut model = lock(&host.model);
        model.config.settings = settings.clone();
        model.stamp = dir_stamp(&host.user);
    }
    if settings.refresh.enabled {
        let now = Utc::now();
        let mut rows = lock(&host.cli);
        for row in rows.iter_mut() {
            if !row.hold && row.next_at.is_none() {
                row.next_at = Some(stamp(now));
            }
        }
    }
    if previous != settings.start_with_windows {
        apply_startup(&host.user, settings.start_with_windows);
    }
    let snapshot = host.assemble();
    publish(&app, snapshot.clone(), true);
    Ok(snapshot)
}

#[tauri::command(async)]
fn refresh(app: AppHandle, host: State<std::sync::Arc<Host>>) -> Snapshot {
    let snapshot = host.sync(Refresh::All);
    emit(&app, &snapshot);
    snapshot
}

#[tauri::command(async)]
fn refresh_provider(app: AppHandle, host: State<std::sync::Arc<Host>>, id: String) -> Snapshot {
    let snapshot = host.sync(Refresh::One(id));
    emit(&app, &snapshot);
    snapshot
}

#[tauri::command(async)]
fn reload_config(app: AppHandle, host: State<std::sync::Arc<Host>>) -> Snapshot {
    host.reload_from_disk();
    let snapshot = host.sync(Refresh::None);
    publish(&app, snapshot.clone(), true);
    snapshot
}

#[tauri::command(async)]
fn open_config_folder(host: State<std::sync::Arc<Host>>) -> Result<Snapshot, String> {
    fs::create_dir_all(&host.user).map_err(|err| err.to_string())?;
    open_path(&host.user)?;
    Ok(host.assemble())
}

#[tauri::command(async)]
fn open_log(host: State<std::sync::Arc<Host>>) -> Result<Snapshot, String> {
    let path = host.user.join("log.txt");
    if !path.exists() {
        let _ = fs::write(&path, "");
    }
    open_path(&path)?;
    Ok(host.assemble())
}

/// Right-click on the widget: the same menu as the tray icon, at the cursor.
#[tauri::command]
fn show_menu(app: AppHandle) -> Result<(), String> {
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let Some(host) = handle.try_state::<std::sync::Arc<Host>>() else { return };
        let host = host.inner().clone();
        let result = build_menu(&handle, &host).and_then(|menu| {
            let window = handle.get_webview_window("widget").ok_or_else(|| "no widget window".to_string())?;
            window.popup_menu(&menu).map_err(|err| err.to_string())
        });
        if let Err(err) = result {
            log_line(&host.user, &format!("context menu: {err}"));
            remember_notice(&host, format!("Could not open the menu: {err}"));
            emit(&handle, &host.assemble());
        }
    })
    .map_err(|err| err.to_string())
}

/// Clicking a provider's name: open settings at that provider's setup steps.
///
/// Must stay `async`: a synchronous command runs on the main thread, and building a
/// webview window there deadlocks on Windows (WebView2 waits for the event loop the
/// command is blocking). The whole app froze after the settings window appeared.
#[tauri::command(async)]
fn open_provider_setup(app: AppHandle, id: String) -> Result<(), String> {
    if !is_id(&id) {
        return Err(format!("unknown provider '{id}'"));
    }
    open_settings_at(&app, SettingsSpot::Provider(&id));
    Ok(())
}

/// Opens a link from a provider file (`links` in providers/<id>.json). The page never
/// passes a URL itself, so it cannot open anything the config does not list.
#[tauri::command(async)]
fn open_provider_link(host: State<std::sync::Arc<Host>>, id: String, key: String) -> Result<(), String> {
    let target = {
        let model = lock(&host.model);
        model
            .config
            .providers
            .iter()
            .find(|provider| provider.id == id)
            .and_then(|provider| provider.links.get(&key))
            .and_then(|value| value.as_str())
            .map(str::to_string)
    };
    let Some(target) = target.filter(|url| url.starts_with("https://")) else {
        return Err(format!("{id} has no https link '{key}'"));
    };
    open_path(Path::new(&target)).map_err(|err| {
        log_line(&host.user, &format!("open {target}: {err}"));
        err
    })
}

/// The PATH saved in the Windows registry (user and machine). A CLI installed from the
/// setup panel lands there, and the widget's own PATH is from when it started.
fn refresh_registry_path() {
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
        use winreg::RegKey;
        let read = |root, key: &str| -> String {
            RegKey::predef(root)
                .open_subkey(key)
                .and_then(|key| key.get_value::<String, _>("Path"))
                .unwrap_or_default()
        };
        let machine = read(
            HKEY_LOCAL_MACHINE,
            r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment",
        );
        let user = read(HKEY_CURRENT_USER, "Environment");
        ai_limits_core::set_extra_path(&format!("{machine};{user}"));
    }
}

/// The Install and Log in buttons of a provider's setup panel. The page passes only the
/// provider id and the step; the command comes from the provider file (`setup`). It runs
/// in a new, visible terminal that stays open, so the user sees prompts, progress and the
/// browser login, and closes it when done.
#[tauri::command(async)]
fn run_provider_setup(host: State<std::sync::Arc<Host>>, id: String, step: String) -> Result<(), String> {
    let (provider, folders) = {
        let model = lock(&host.model);
        (
            model.config.providers.iter().find(|provider| provider.id == id).cloned(),
            model.config.settings.login_folders.clone(),
        )
    };
    let Some(provider) = provider else {
        return Err(format!("unknown provider '{id}'"));
    };
    let result = login_folder_for(&provider, &folders, &step)
        .and_then(|provider| setup_launch(&provider, &step)).and_then(|(title, program, args, env)| {
        log_line(&host.user, &format!("{id}: {step}: {program} {}", args.join(" ")));
        open_terminal(&title, &program, &args, &env)
    });
    if let Err(err) = &result {
        log_line(&host.user, &format!("{id}: {step} failed: {err}"));
    }
    result
}

type Launch = (String, String, Vec<String>, Vec<(String, String)>);

/// The provider with its login folder applied (Log in only). Log in creates the folder, so
/// the CLI signs in there and later reads find the login.
fn login_folder_for(
    provider: &ProviderConfig,
    folders: &std::collections::BTreeMap<String, String>,
    step: &str,
) -> Result<ProviderConfig, String> {
    if step != "login" {
        return Ok(provider.clone());
    }
    match ai_limits_core::login_folder(provider, folders, |key| std::env::var(key).ok())? {
        None => Ok(provider.clone()),
        Some(folder) => {
            std::fs::create_dir_all(&folder.path)
                .map_err(|err| format!("cannot create {}: {err}", folder.path.display()))?;
            Ok(ai_limits_core::with_login_folder(provider, &folder))
        }
    }
}

fn setup_launch(provider: &ProviderConfig, step: &str) -> Result<Launch, String> {
    refresh_registry_path();
    let setup = provider.setup.as_ref();
    let env: Vec<(String, String)> = provider
        .command
        .as_ref()
        .map(|command| {
            command
                .env
                .iter()
                .filter_map(|(key, value)| value.as_str().map(|text| (key.clone(), text.to_string())))
                .collect()
        })
        .unwrap_or_default();
    match step {
        "install" => {
            let install = setup
                .and_then(|setup| setup.install_command.as_ref())
                .ok_or_else(|| format!("{} has no install command", provider.name))?;
            if locate_program(&install.program, &[]).is_none() {
                return Err(format!("{} was not found on this computer", install.program));
            }
            Ok((
                format!("Install {}", provider.name),
                install.program.clone(),
                install.args.clone(),
                Vec::new(),
            ))
        }
        "login" => {
            let args = setup
                .and_then(|setup| setup.login_args.clone())
                .ok_or_else(|| format!("{} has no log in command", provider.name))?;
            let command = provider
                .command
                .as_ref()
                .ok_or_else(|| format!("{} has no program", provider.name))?;
            let found = locate_program(&command.program, &command.paths).ok_or_else(|| {
                format!("{} is not installed. Install it first.", command.program)
            })?;
            Ok((
                format!("Log in {}", provider.name),
                found.display().to_string(),
                args,
                env,
            ))
        }
        other => Err(format!("unknown setup step '{other}'")),
    }
}

fn open_terminal(title: &str, program: &str, args: &[String], env: &[(String, String)]) -> Result<(), String> {
    let line = terminal_line(title, program, args)?;
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut command = std::process::Command::new("cmd.exe");
        command.raw_arg(&line).creation_flags(CREATE_NEW_CONSOLE);
        if let Some(home) = std::env::var_os("USERPROFILE") {
            command.current_dir(home);
        }
        for (key, value) in env {
            command.env(key, value);
        }
        if let Some(path) = ai_limits_core::child_path() {
            command.env("PATH", path);
        }
        command.spawn().map(|_| ()).map_err(|err| err.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = (line, env);
        Err("Opening a terminal works only on Windows.".into())
    }
}

fn open_path(path: &Path) -> Result<(), String> {
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

fn run_hidden(launch: &CommandLaunch) -> Result<(), String> {
    let mut command = build_command(&launch.program, &launch.args);
    if let Some(cwd) = &launch.cwd {
        command.current_dir(cwd);
    }
    let output = command.output().map_err(|err| err.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        let line = err.lines().next().unwrap_or("").trim();
        Err(format!(
            "exit {}: {line}",
            output.status.code().unwrap_or(1)
        ))
    }
}

fn toggle_widget(app: &AppHandle) {
    ui_step("show or hide the widget");
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    let Some(host) = app.try_state::<std::sync::Arc<Host>>() else {
        return;
    };
    let host = host.inner();
    let shown = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    if shown && !host.user_hidden.load(std::sync::atomic::Ordering::Relaxed) {
        let _ = window.hide();
        host.user_hidden
            .store(true, std::sync::atomic::Ordering::Relaxed);
        release_space(host);
        return;
    }
    // Showing it again also repairs what display sleep may have broken (a forgotten app
    // bar, another monitor, a lost page).
    let stale = now_ms().saturating_sub(host.heartbeat_ms.load(std::sync::atomic::Ordering::Relaxed))
        > 60_000;
    recover_widget(app, host, "shown from the tray", stale, true);
}

/// Places the widget again from scratch: a fresh app bar for the strip, the monitor it was
/// on, shown unless the user hid it (or `show` asks for it), and the page reloaded when
/// `reload` is set.
fn recover_widget(app: &AppHandle, host: &Host, reason: &str, reload: bool, show: bool) {
    ui_step("recover the widget");
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    if show {
        host.user_hidden
            .store(false, std::sync::atomic::Ordering::Relaxed);
    }
    if host.user_hidden.load(std::sync::atomic::Ordering::Relaxed) {
        log_line(&host.user, &format!("{reason}: the widget stays hidden (hidden by the user)"));
        return;
    }
    log_line(
        &host.user,
        &format!("{reason}: placing the widget again{}", if reload { " and reloading its page" } else { "" }),
    );
    lock(&host.watchdog).recovered(now_ms());
    *lock(&host.bar_fixes) = (std::time::Instant::now(), 0);
    // The shell may have dropped the app bar with the display; register it anew.
    release_space(host);
    host.restore_monitor
        .store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = window.unminimize();
    let _ = window.show();
    apply_window(app, host);
    if show {
        let _ = window.set_focus();
    }
    if reload {
        host.heartbeat_ms
            .store(now_ms(), std::sync::atomic::Ordering::Relaxed);
        if let Err(err) = window.reload() {
            log_line(&host.user, &format!("could not reload the widget page: {err}"));
        }
    }
}

/// The page is alive. Only the widget window counts.
#[tauri::command(async)]
fn heartbeat(window: WebviewWindow, host: State<std::sync::Arc<Host>>) {
    if window.label() == "widget" {
        host.heartbeat_ms
            .store(now_ms(), std::sync::atomic::Ordering::Relaxed);
    }
}

fn open_settings(app: &AppHandle) {
    open_settings_at(app, SettingsSpot::Top);
}

/// The part of the settings window to show.
enum SettingsSpot<'a> {
    Top,
    Provider(&'a str),
    Updates,
}

fn open_settings_at(app: &AppHandle, spot: SettingsSpot) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        match spot {
            SettingsSpot::Top => {}
            SettingsSpot::Provider(id) => {
                let _ = app.emit_to("settings", "focus-provider", id.to_string());
            }
            SettingsSpot::Updates => {
                let _ = app.emit_to("settings", "focus-updates", ());
            }
        }
        return;
    }
    let url = match spot {
        SettingsSpot::Provider(id) => format!("index.html?view=settings&provider={id}"),
        SettingsSpot::Updates => "index.html?view=settings&section=updates".to_string(),
        SettingsSpot::Top => "index.html?view=settings".to_string(),
    };
    let built = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App(url.into()))
        .title("AI Limits Settings")
        .inner_size(560.0, 780.0)
        .min_inner_size(420.0, 480.0)
        .resizable(true)
        .background_color(tauri::window::Color(4, 7, 12, 255))
        .build();
    if let Err(err) = built {
        if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
            let host = host.inner().clone();
            log_line(&host.user, &format!("settings window: {err}"));
            remember_notice(&host, format!("Could not open settings: {err}"));
            emit(app, &host.assemble());
        }
    }
}

fn apply_window(app: &AppHandle, host: &Host) {
    ui_step("apply window settings");
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    let settings = lock(&host.model).config.settings.clone();
    let _ = window.set_always_on_top(settings.window.always_on_top || settings.window.taskbar_dock);
    let _ = window.set_ignore_cursor_events(settings.window.click_through);
    place_window(&window, host, &settings);
    host.window_ready
        .store(true, std::sync::atomic::Ordering::Relaxed);
}

fn place_window(window: &WebviewWindow, host: &Host, settings: &Settings) {
    ui_step("place the window");
    let restore = host
        .restore_monitor
        .swap(false, std::sync::atomic::Ordering::Relaxed);
    let saved = if restore && settings.window.taskbar_dock {
        read_bar_monitor(&host.user).and_then(|(x, y)| {
            window
                .available_monitors()
                .ok()?
                .into_iter()
                .find(|m| m.position().x == x && m.position().y == y)
        })
    } else {
        None
    };
    let monitor = saved
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else { return };
    if settings.window.taskbar_dock {
        place_bar(window, host, settings, &monitor);
        return;
    }
    host.bar_on_taskbar
        .store(false, std::sync::atomic::Ordering::Relaxed);
    release_space(host);
    let _ = window.set_min_size(Some(LogicalSize::new(MIN_WIDTH, MIN_HEIGHT)));
    let work = monitor.work_area();
    let scale = monitor.scale_factor();
    let saved = read_placement(&host.user);
    let size = saved
        .as_ref()
        .map(|place| PhysicalSize::new(place.width, place.height))
        .unwrap_or_else(|| window.outer_size().unwrap_or(PhysicalSize::new(320, 420)));
    // The page draws the panel `SHELL_INSET` CSS px inside the window (room for the resize
    // handles) and zooms by `window.scale`, so the visible gap is the setting only if the
    // window itself sits that much closer to the edge.
    let inset = SHELL_INSET * settings.window.scale.clamp(0.75, 2.0);
    let margin = ((settings.window.margin as f64 - inset) * scale).round() as i32;
    let dock = Dock::parse(&settings.window.dock);
    let pos = if matches!(dock, Dock::Free) {
        if let Some(place) = saved {
            (place.x, place.y)
        } else {
            dock_position(
                work_rect(&work),
                size.width as i32,
                size.height as i32,
                margin,
                Dock::BottomRight,
            )
        }
    } else {
        dock_position(
            work_rect(&work),
            size.width as i32,
            size.height as i32,
            margin,
            dock,
        )
    };
    // Move first, then resize: a resize event saves the window's position with its size,
    // and it must not save the bar's position when the widget leaves the taskbar.
    *lock(&host.expected_pos) = Some(pos);
    let _ = window.set_position(PhysicalPosition::new(pos.0, pos.1));
    let _ = window.set_size(size);
}

/// `minWidth` / `minHeight` of the widget window in `tauri.conf.json`.
const MIN_WIDTH: f64 = 200.0;
const MIN_HEIGHT: f64 = 72.0;

/// Fit height: the page measured its content (`height` CSS px, the whole window) and the
/// window takes that height, keeping the edge it is docked to. Off while the bar is docked
/// or the setting is off.
#[tauri::command(async)]
fn fit_height(app: AppHandle, host: State<std::sync::Arc<Host>>, height: f64) -> Result<(), String> {
    if !height.is_finite() || height <= 0.0 {
        return Err(format!("bad height {height}"));
    }
    let settings = lock(&host.model).config.settings.clone();
    if settings.window.taskbar_dock || !settings.window.auto_height {
        return Ok(());
    }
    let window = app
        .get_webview_window("widget")
        .ok_or("the widget window is gone")?;
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
        .ok_or("no monitor")?;
    let scale = monitor.scale_factor();
    let outer = window.outer_size().map_err(|err| err.to_string())?;
    let inner = window.inner_size().map_err(|err| err.to_string())?;
    let pos = window.outer_position().map_err(|err| err.to_string())?;
    let frame = outer.height as i32 - inner.height as i32;
    let want = (height * scale).ceil() as i32 + frame.max(0);
    if (want - outer.height as i32).abs() <= 1 {
        return Ok(());
    }
    let slack = (SHELL_INSET * settings.window.scale.clamp(0.75, 2.0) * scale).round() as i32;
    let min_h = (MIN_HEIGHT * scale).round() as i32;
    let (y, h) = fit_height_rect(
        work_rect(monitor.work_area()),
        pos.y,
        outer.height as i32,
        want,
        min_h,
        slack,
        Dock::parse(&settings.window.dock),
    );
    if h == outer.height as i32 && y == pos.y {
        return Ok(());
    }
    let size = PhysicalSize::new(inner.width, (h - frame.max(0)).max(1) as u32);
    // Grow after moving and shrink before moving, so the window never hangs off the screen
    // in between.
    let grow = h > outer.height as i32;
    if !grow {
        window.set_size(size).map_err(|err| err.to_string())?;
    }
    if y != pos.y {
        *lock(&host.expected_pos) = Some((pos.x, y));
        window
            .set_position(PhysicalPosition::new(pos.x, y))
            .map_err(|err| err.to_string())?;
    }
    if grow {
        window.set_size(size).map_err(|err| err.to_string())?;
    }
    // The resize event may have saved the old position; save the final placement.
    write_placement(
        &host.user,
        &Placement {
            width: outer.width,
            height: h as u32,
            x: pos.x,
            y,
        },
    );
    Ok(())
}

/// The minimize button: hides the widget. The tray icon (left click, or Show / hide)
/// brings it back.
#[tauri::command(async)]
fn hide_widget(app: AppHandle) -> Result<(), String> {
    let window = app
        .get_webview_window("widget")
        .ok_or("the widget window is gone")?;
    window.hide().map_err(|err| err.to_string())?;
    if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
        host.user_hidden
            .store(true, std::sync::atomic::Ordering::Relaxed);
        release_space(host.inner());
    }
    Ok(())
}

/// The dock button: a one-line bar over the taskbar's empty part, or just above it. The
/// free window's size and position in `window.json` are left alone, so undocking brings
/// them back.
fn place_bar(window: &WebviewWindow, host: &Host, settings: &Settings, monitor: &tauri::Monitor) {
    ui_step("place the bar");
    let scale = monitor.scale_factor();
    let place = BarPlace::parse(&settings.window.taskbar_place);
    if place == BarPlace::OnTaskbar {
        // Give the reserved strip back first, so the work area shows the real taskbar.
        release_space(host);
    }
    let saved = read_bar_spot(&host.user, place);
    let (mut rect, used) = bar_rect(
        monitor_rect(monitor),
        work_rect(monitor.work_area()),
        scale,
        place,
        saved,
    );
    if used != place {
        log_line(
            &host.user,
            "no taskbar along the bottom edge (hidden or on another edge): the bar goes above the bottom edge",
        );
    }
    host.bar_on_taskbar.store(
        used == BarPlace::OnTaskbar,
        std::sync::atomic::Ordering::Relaxed,
    );
    if used == BarPlace::AboveTaskbar {
        match reserve_space(window, host, monitor_rect(monitor), rect.h) {
            Ok(Some(band)) => {
                rect.y = band.y;
                rect.h = band.h;
            }
            Ok(None) => {}
            Err(err) => {
                log_line(&host.user, &format!("could not reserve the strip's screen space: {err}"));
                remember_notice(host, format!("Could not reserve space for the strip: {err}"));
            }
        }
    } else {
        release_space(host);
    }
    let _ = window.set_min_size(None::<PhysicalSize<u32>>);
    *lock(&host.expected_pos) = Some((rect.x, rect.y));
    *lock(&host.expected_size) = Some((rect.w as u32, rect.h as u32));
    let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
    let _ = window.set_size(PhysicalSize::new(rect.w as u32, rect.h as u32));
    let _ = window.set_always_on_top(true);
    let origin = (monitor.position().x, monitor.position().y);
    if read_bar_monitor(&host.user) != Some(origin) {
        write_bar_monitor(&host.user, origin);
    }
}

/// Registers the strip as an app bar along the monitor's bottom edge (Windows), so
/// maximized and snapped windows stop above it, like they do for the taskbar. Returns the
/// band the shell gave it. Elsewhere it does nothing.
#[cfg(windows)]
fn reserve_space(window: &WebviewWindow, host: &Host, monitor: Rect, height: i32) -> Result<Option<Rect>, String> {
    use ai_limits_core::{settle_band, strip_band};
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::Shell::{
        SHAppBarMessage, ABE_BOTTOM, ABM_NEW, ABM_QUERYPOS, ABM_SETPOS,
    };
    let hwnd = window.hwnd().map_err(|err| err.to_string())?.0 as isize;
    // The shell calls below wait for Explorer, and Windows can run other work of this
    // thread meanwhile: never hold a lock across them.
    let registered = *lock(&host.app_bar);
    if registered != Some(hwnd) {
        if let Some(old) = registered {
            ui_step("app bar: remove the old one");
            app_bar_remove(old);
        }
        let mut data = app_bar_data(hwnd);
        ui_step("app bar: register");
        if unsafe { SHAppBarMessage(ABM_NEW, &mut data) } == 0 {
                        *lock(&host.app_bar) = None;
            return Err("the shell refused to register it".into());
        }
        *lock(&host.app_bar) = Some(hwnd);
        log_line(&host.user, "strip registered as an app bar (screen space reserved)");
    }
    let band = strip_band(monitor, height);
    let mut data = app_bar_data(hwnd);
    data.uEdge = ABE_BOTTOM;
    data.rc = RECT {
        left: band.x,
        top: band.y,
        right: band.x + band.w,
        bottom: band.y + band.h,
    };
    ui_step("app bar: ask for a position");
    unsafe { SHAppBarMessage(ABM_QUERYPOS, &mut data) };
    let queried = Rect {
        x: data.rc.left,
        y: data.rc.top,
        w: data.rc.right - data.rc.left,
        h: data.rc.bottom - data.rc.top,
    };
    let band = settle_band(queried, height);
    data.rc = RECT {
        left: band.x,
        top: band.y,
        right: band.x + band.w,
        bottom: band.y + band.h,
    };
    ui_step("app bar: set the position");
    unsafe { SHAppBarMessage(ABM_SETPOS, &mut data) };
    ui_step("app bar: placed, moving the window");
        let given = Rect {
        x: data.rc.left,
        y: data.rc.top,
        w: data.rc.right - data.rc.left,
        h: data.rc.bottom - data.rc.top,
    };
    Ok(Some(settle_band(given, height)))
}

#[cfg(not(windows))]
fn reserve_space(_window: &WebviewWindow, _host: &Host, _monitor: Rect, _height: i32) -> Result<Option<Rect>, String> {
    Ok(None)
}

#[cfg(windows)]
fn app_bar_data(hwnd: isize) -> windows_sys::Win32::UI::Shell::APPBARDATA {
    let mut data: windows_sys::Win32::UI::Shell::APPBARDATA = unsafe { std::mem::zeroed() };
    data.cbSize = std::mem::size_of::<windows_sys::Win32::UI::Shell::APPBARDATA>() as u32;
    data.hWnd = hwnd as windows_sys::Win32::Foundation::HWND;
    data
}

#[cfg(windows)]
fn app_bar_remove(hwnd: isize) {
    let mut data = app_bar_data(hwnd);
    unsafe { windows_sys::Win32::UI::Shell::SHAppBarMessage(windows_sys::Win32::UI::Shell::ABM_REMOVE, &mut data) };
}

/// Gives the strip's reserved screen space back: on undock, on the taskbar, hidden, quit.
fn release_space(host: &Host) {
    let registered = lock(&host.app_bar).take();
    #[cfg(windows)]
    if let Some(hwnd) = registered {
        ui_step("app bar: remove");
        app_bar_remove(hwnd);
                log_line(&host.user, "strip app bar removed (screen space given back)");
    }
    #[cfg(not(windows))]
    let _ = registered;
}

fn monitor_rect(monitor: &tauri::Monitor) -> Rect {
    Rect {
        x: monitor.position().x,
        y: monitor.position().y,
        w: monitor.size().width as i32,
        h: monitor.size().height as i32,
    }
}

/// `taskbar.json` in the user folder: the bar's spot per place, after the user moved or
/// resized it.
fn read_bar_spot(dir: &Path, place: BarPlace) -> Option<BarSpot> {
    let text = fs::read_to_string(dir.join("taskbar.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let spot = value.get(place.key())?;
    let offset = spot.get("offset")?.as_i64()?;
    if spot.get("full").and_then(Value::as_bool) == Some(true) {
        return Some(BarSpot {
            offset: i32::try_from(offset).ok()?,
            width: FULL_WIDTH,
        });
    }
    let width = spot.get("width")?.as_i64()?;
    Some(BarSpot {
        offset: i32::try_from(offset).ok()?,
        width: i32::try_from(width).ok()?.max(1),
    })
}

fn write_bar_spot(dir: &Path, place: BarPlace, spot: BarSpot) {
    let mut value = fs::read_to_string(dir.join("taskbar.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    value[place.key()] = if spot.width == FULL_WIDTH {
        serde_json::json!({ "offset": spot.offset, "full": true })
    } else {
        serde_json::json!({ "offset": spot.offset, "width": spot.width })
    };
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        if let Err(err) = fs::write(dir.join("taskbar.json"), text) {
            log_line(dir, &format!("could not save taskbar.json: {err}"));
        }
    }
}

/// The monitor the bar is on (its top-left corner), so it goes back there after the
/// displays wake up and Windows moved it elsewhere.
fn read_bar_monitor(dir: &Path) -> Option<(i32, i32)> {
    let text = fs::read_to_string(dir.join("taskbar.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let monitor = value.get("monitor")?;
    let x = i32::try_from(monitor.get("x")?.as_i64()?).ok()?;
    let y = i32::try_from(monitor.get("y")?.as_i64()?).ok()?;
    Some((x, y))
}

fn write_bar_monitor(dir: &Path, origin: (i32, i32)) {
    let mut value = fs::read_to_string(dir.join("taskbar.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({}));
    value["monitor"] = serde_json::json!({ "x": origin.0, "y": origin.1 });
    if let Ok(text) = serde_json::to_string_pretty(&value) {
        if let Err(err) = fs::write(dir.join("taskbar.json"), text) {
            log_line(dir, &format!("could not save taskbar.json: {err}"));
        }
    }
}

/// True while monitors come and go (display sleep): nothing but the watchdog's recovery
/// should move or remember the bar then.
fn displays_settling(host: &Host) -> bool {
    let dog = lock(&host.watchdog);
    if dog.settling() {
        return true;
    }
    #[cfg(windows)]
    if let Some(known) = dog.displays() {
        return known != displays_now().as_slice();
    }
    false
}

/// The place the bar is in now (`OnTaskbar` falls back when there is no bottom taskbar).
fn bar_place_now(host: &Host) -> BarPlace {
    if host.bar_on_taskbar.load(std::sync::atomic::Ordering::Relaxed) {
        BarPlace::OnTaskbar
    } else {
        BarPlace::AboveTaskbar
    }
}

/// Saves where the bar is after the user moved or resized it.
fn remember_bar(window: &WebviewWindow, host: &Host) {
    if displays_settling(host) {
        return;
    }
    let (Ok(pos), Ok(size)) = (window.outer_position(), window.outer_size()) else {
        return;
    };
    // A height other than the bar's own means Windows resized it (a DPI change); a user
    // only drags its ends. Such a size is never saved.
    if lock(&host.expected_size).is_some_and(|(_, h)| (h as i64 - size.height as i64).abs() > 4) {
        return;
    }
    let Some(monitor) = window.current_monitor().ok().flatten() else {
        return;
    };
    let place = bar_place_now(host);
    let spot = bar_spot_for(
        place,
        monitor_rect(&monitor),
        work_rect(monitor.work_area()),
        pos.x,
        size.width as i32,
    );
    if read_bar_spot(&host.user, place) != Some(spot) {
        log_line(
            &host.user,
            &format!(
                "bar saved at offset {}, {}",
                spot.offset,
                if spot.width == FULL_WIDTH { "full width".to_string() } else { format!("width {}", spot.width) }
            ),
        );
        write_bar_spot(&host.user, place, spot);
    }
}

/// One more placement the bar makes by itself; false after five in ten seconds, so it
/// does not fight Windows.
fn bar_fix_allowed(host: &Host) -> bool {
    let mut fixes = lock(&host.bar_fixes);
    if fixes.0.elapsed() > Duration::from_secs(10) {
        *fixes = (std::time::Instant::now(), 0);
    }
    fixes.1 += 1;
    if fixes.1 == 6 {
        log_line(&host.user, "Windows keeps moving the bar: leaving it until the displays settle");
    }
    fixes.1 <= 5
}

/// The bar changed size. Its own placement and a user's drag of an end are fine; a size
/// Windows chose (a DPI change when it lands on another monitor, a display that is waking
/// up) changes its height too, and is never saved: the bar is placed again instead.
fn on_bar_resized(app: &AppHandle, host: &Host, size: PhysicalSize<u32>) {
    ui_step("bar resized");
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    if displays_settling(host) {
        return;
    }
    let expected = *lock(&host.expected_size);
    let near = |a: u32, b: u32| (a as i64 - b as i64).abs() <= 4;
    if let Some((w, h)) = expected {
        if near(w, size.width) && near(h, size.height) {
            return;
        }
        if !near(h, size.height) {
            log_line(
                &host.user,
                &format!("Windows resized the bar to {}x{} (expected {w}x{h}): placing it again", size.width, size.height),
            );
            if bar_fix_allowed(host) {
                let settings = lock(&host.model).config.settings.clone();
                place_window(&window, host, &settings);
            }
            return;
        }
    }
    remember_bar(&window, host);
}

fn taskbar_docked(host: &Host) -> bool {
    lock(&host.model).config.settings.window.taskbar_dock
}

/// Dragging the bar moves it sideways only. The page sends how far the pointer went since
/// the drag started, in physical pixels; `start` and `end` bracket the drag.
#[tauri::command(async)]
fn drag_bar(app: AppHandle, host: State<std::sync::Arc<Host>>, phase: String, dx: f64) -> Result<(), String> {
    let window = app
        .get_webview_window("widget")
        .ok_or_else(|| "no widget window".to_string())?;
    if !taskbar_docked(&host) || lock(&host.model).config.settings.window.lock_position {
        return Ok(());
    }
    let pos = window.outer_position().map_err(|err| err.to_string())?;
    match phase.as_str() {
        "start" => {
            *lock(&host.bar_drag_from) = Some(pos.x);
        }
        "move" | "end" => {
            let Some(from) = *lock(&host.bar_drag_from) else {
                return Ok(());
            };
            let x = from + dx.round() as i32;
            *lock(&host.expected_pos) = Some((x, pos.y));
            window
                .set_position(PhysicalPosition::new(x, pos.y))
                .map_err(|err| err.to_string())?;
            if phase == "end" {
                *lock(&host.bar_drag_from) = None;
                remember_bar(&window, &host);
                // Clamp to the taskbar or work area and pick up a monitor change.
                let settings = lock(&host.model).config.settings.clone();
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if let (Some(window), Some(host)) = (
                        handle.get_webview_window("widget"),
                        handle.try_state::<std::sync::Arc<Host>>(),
                    ) {
                        place_window(&window, host.inner(), &settings);
                    }
                });
            }
        }
        other => return Err(format!("unknown drag phase '{other}'")),
    }
    Ok(())
}

/// Every monitor's rectangle, straight from Windows (no call into the window's thread).
#[cfg(windows)]
fn displays_now() -> Vec<Rect> {
    use windows_sys::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
    unsafe extern "system" fn add(_: HMONITOR, _: HDC, rect: *mut RECT, data: LPARAM) -> BOOL {
        let list = &mut *(data as *mut Vec<Rect>);
        let r = &*rect;
        list.push(Rect {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        });
        1
    }
    let mut list: Vec<Rect> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(add),
            &mut list as *mut Vec<Rect> as LPARAM,
        )
    };
    list.sort_by_key(|r| (r.x, r.y, r.w, r.h));
    list
}

/// When the screens sleep Windows may drop the monitors, move the widget, forget the
/// strip's app bar or lose the page. Every 2 s this looks with plain Win32 calls (which
/// work even if the window's thread hangs) and lets `Watchdog` decide: place the widget
/// again once the displays settle, reload a silent page, or restart a hung app.
#[cfg(windows)]
fn watch_displays(app: AppHandle, host: std::sync::Arc<Host>) {
    use ai_limits_core::{Observation, WatchAction};
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsWindowVisible};
    /// A posted task that waits this long is logged with the thread's last step.
    const PING_WAIT_MS: u64 = 10_000;
    /// After this long (and `UI_SILENT_POLLS` more polls) the app restarts itself. Long
    /// enough for an open tray menu or a window drag.
    const STALL_RESTART_MS: u64 = 60_000;
    let pong = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    std::thread::spawn(move || {
        let mut last_displays: Option<Vec<Rect>> = None;
        let mut ping_sent = 0u64;
        let mut stall_logged = false;
        loop {
            std::thread::sleep(Duration::from_secs(2));
            if !host.window_ready.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            let raw = host.widget_hwnd.load(std::sync::atomic::Ordering::Relaxed);
            if raw == 0 {
                continue;
            }
            let hwnd = raw as HWND;
            let displays = displays_now();
            if last_displays.as_ref() != Some(&displays) {
                if last_displays.is_some() {
                    log_line(&host.user, &format!("displays: {} ({:?})", displays.len(), displays));
                }
                last_displays = Some(displays.clone());
            }
            // Windows still answers for a thread that waits inside a call, so ask the event
            // loop itself: a posted task must run (tray menu clicks go the same way).
            let now = now_ms();
            let ui_answers = if ping_sent == 0 || pong.load(std::sync::atomic::Ordering::Relaxed) >= ping_sent {
                if stall_logged && ping_sent != 0 {
                    log_line(&host.user, &format!("the window's thread answers again after {} s", now.saturating_sub(ping_sent) / 1000));
                }
                stall_logged = false;
                ping_sent = now;
                let pong = pong.clone();
                let _ = app.run_on_main_thread(move || {
                    ui_step("waiting for events");
                    pong.store(now_ms(), std::sync::atomic::Ordering::Relaxed);
                });
                true
            } else {
                let waited = now.saturating_sub(ping_sent);
                if waited >= PING_WAIT_MS && !stall_logged {
                    stall_logged = true;
                    log_line(
                        &host.user,
                        &format!(
                            "the window's thread has not answered for {} s (last step: {})",
                            waited / 1000,
                            *lock(&UI_STEP)
                        ),
                    );
                }
                waited < STALL_RESTART_MS
            };
            let visible = unsafe { IsWindowVisible(hwnd) } != 0 && unsafe { IsIconic(hwnd) } == 0;
            let hidden_by_user = host.user_hidden.load(std::sync::atomic::Ordering::Relaxed);
            let window = if visible {
                let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                (unsafe { GetWindowRect(hwnd, &mut r) } != 0).then(|| Rect {
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                })
            } else if hidden_by_user {
                None
            } else {
                // Hidden or minimized, but not by the user: treat it as lost.
                Some(Rect { x: -32000, y: -32000, w: 1, h: 1 })
            };
            let beat = host.heartbeat_ms.load(std::sync::atomic::Ordering::Relaxed);
            let seen = Observation {
                now_ms: now,
                displays,
                window,
                ui_answers,
                heartbeat_ms: (beat > 0).then_some(beat),
            };
            let actions = lock(&host.watchdog).step(&seen);
            for action in actions {
                match action {
                    WatchAction::Recover(reason) => {
                        let app2 = app.clone();
                        let _ = app.run_on_main_thread(move || {
                            if let Some(host) = app2.try_state::<std::sync::Arc<Host>>() {
                                recover_widget(&app2, host.inner(), &reason, false, false);
                            }
                        });
                    }
                    WatchAction::ReloadPage(reason) => {
                        log_line(&host.user, &format!("{reason}: reloading it"));
                        host.heartbeat_ms
                            .store(now_ms(), std::sync::atomic::Ordering::Relaxed);
                        let app2 = app.clone();
                        let _ = app.run_on_main_thread(move || {
                            if let Some(window) = app2.get_webview_window("widget") {
                                if let Err(err) = window.reload() {
                                    if let Some(host) = app2.try_state::<std::sync::Arc<Host>>() {
                                        log_line(&host.user, &format!("could not reload the widget page: {err}"));
                                    }
                                }
                            }
                        });
                    }
                    WatchAction::Restart(reason) => restart_app(&host, &reason),
                }
            }
        }
    });
}

/// The window's thread hangs, so nothing can be fixed from inside: start a new copy and
/// leave. Windows drops the old app bar with the old window.
#[cfg(windows)]
fn restart_app(host: &Host, reason: &str) {
    log_line(&host.user, &format!("{reason}: restarting the app"));
    match std::env::current_exe() {
        Ok(exe) => {
            if let Err(err) = std::process::Command::new(&exe).spawn() {
                log_line(&host.user, &format!("could not restart {}: {err}", exe.display()));
                return;
            }
            std::process::exit(0);
        }
        Err(err) => log_line(&host.user, &format!("could not find the executable to restart: {err}")),
    }
}

/// Windows lets the taskbar come back above every topmost window when it is clicked, and a
/// full-screen app should not have the bar on top of it. A light poll keeps the bar above
/// the taskbar and steps it back behind a full-screen window.
#[cfg(windows)]
fn keep_bar_on_taskbar(app: AppHandle, host: std::sync::Arc<Host>) {
    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindow, GetWindowRect, SetWindowPos, GW_HWNDPREV,
        HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    };

    fn class_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        String::from_utf16_lossy(&buf[..len.max(0) as usize])
    }

    fn is_shell(class: &str) -> bool {
        matches!(
            class,
            "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW"
        )
    }

    std::thread::spawn(move || {
        let mut behind = false;
        loop {
            std::thread::sleep(Duration::from_millis(250));
            let on_taskbar = host.bar_on_taskbar.load(std::sync::atomic::Ordering::Relaxed);
            let reserved = lock(&host.app_bar).is_some();
            if !(on_taskbar || reserved) || !taskbar_docked(&host) {
                behind = false;
                continue;
            }
            let Some(window) = app.get_webview_window("widget") else {
                continue;
            };
            let Ok(raw) = window.hwnd() else { continue };
            let ours = raw.0 as HWND;
            let monitor_size = window
                .current_monitor()
                .ok()
                .flatten()
                .map(|m| (*m.position(), *m.size()));
            let fg = unsafe { GetForegroundWindow() };
            if fg.is_null() || fg == ours {
                continue;
            }
            let class = class_of(fg);
            let mut rect = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let full_screen = !is_shell(&class)
                && unsafe { GetWindowRect(fg, &mut rect) } != 0
                && monitor_size.is_some_and(|(pos, size)| {
                    rect.left <= pos.x
                        && rect.top <= pos.y
                        && rect.right >= pos.x + size.width as i32
                        && rect.bottom >= pos.y + size.height as i32
                });
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            if full_screen {
                if !behind {
                    unsafe { SetWindowPos(ours, HWND_NOTOPMOST, 0, 0, 0, 0, flags) };
                    behind = true;
                }
                continue;
            }
            // Is a taskbar window above ours in the z-order? (Only the bar over the taskbar
            // cares; the strip just comes back on top after a full-screen app.)
            let mut covered = false;
            let mut above = unsafe { GetWindow(ours, GW_HWNDPREV) };
            while on_taskbar && !above.is_null() {
                if matches!(class_of(above).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
                    covered = true;
                    break;
                }
                above = unsafe { GetWindow(above, GW_HWNDPREV) };
            }
            if covered || behind {
                unsafe { SetWindowPos(ours, HWND_TOPMOST, 0, 0, 0, 0, flags) };
                behind = false;
            }
        }
    });
}

/// Transparent border around the panel, in CSS px before `window.scale` (`.shell` padding
/// in `src/styles/app.css`).
const SHELL_INSET: f64 = 8.0;

fn work_rect(work: &tauri::PhysicalRect<i32, u32>) -> Rect {
    Rect {
        x: work.position.x,
        y: work.position.y,
        w: work.size.width as i32,
        h: work.size.height as i32,
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct Placement {
    width: u32,
    height: u32,
    x: i32,
    y: i32,
}

fn read_placement(dir: &Path) -> Option<Placement> {
    let text = fs::read_to_string(dir.join("window.json")).ok()?;
    serde_json::from_str(&text).ok()
}

fn write_placement(dir: &Path, placement: &Placement) {
    if let Ok(text) = serde_json::to_string_pretty(placement) {
        let _ = fs::write(dir.join("window.json"), text);
    }
}

fn on_window_moved(app: &AppHandle, host: &Host, x: i32, y: i32) {
    ui_step("window moved");
    if !host.window_ready.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let expected = *lock(&host.expected_pos);
    if let Some((ex, ey)) = expected {
        if (ex - x).abs() <= 4 && (ey - y).abs() <= 4 {
            return;
        }
    }
    if taskbar_docked(host) {
        on_bar_moved(app, host, y);
        return;
    }
    let mut model = lock(&host.model);
    if model.config.settings.window.lock_position {
        drop(model);
        if let Some(window) = app.get_webview_window("widget") {
            if let Some(pos) = expected {
                *lock(&host.expected_pos) = Some(pos);
                let _ = window.set_position(PhysicalPosition::new(pos.0, pos.1));
            }
        }
        return;
    }
    if model.config.settings.window.dock != "free" {
        model.config.settings.window.dock = "free".into();
        if let Err(err) = write_settings(&host.user, &model.config.settings) {
            log_line(&host.user, &format!("could not save dock: {err}"));
        }
        model.stamp = dir_stamp(&host.user);
    }
    let settings = model.config.settings.clone();
    drop(model);
    if let Some(window) = app.get_webview_window("widget") {
        if let Ok(size) = window.outer_size() {
            write_placement(
                &host.user,
                &Placement {
                    width: size.width,
                    height: size.height,
                    x,
                    y,
                },
            );
        }
    }
    let snapshot = host.assemble();
    emit(app, &snapshot);
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
            let _ = rebuild_tray(&app, host.inner());
        }
    });
    let _ = settings;
}

/// The bar moved by something other than our own placement (a left-edge resize, or the
/// system): keep it on its row and remember where it is.
fn on_bar_moved(app: &AppHandle, host: &Host, y: i32) {
    ui_step("bar moved");
    let Some(window) = app.get_webview_window("widget") else {
        return;
    };
    if displays_settling(host) {
        return;
    }
    let expected = *lock(&host.expected_pos);
    let off_row = expected.is_some_and(|(_, ey)| (ey - y).abs() > 4);
    let locked = lock(&host.model).config.settings.window.lock_position;
    if off_row || locked {
        // Windows can keep moving it back (a monitor that is going away): stop after a few
        // tries, and let the watchdog place it once the displays settle.
        if !bar_fix_allowed(host) {
            return;
        }
        let settings = lock(&host.model).config.settings.clone();
        if locked {
            if let Some(pos) = expected {
                let _ = window.set_position(PhysicalPosition::new(pos.0, pos.1));
            }
        } else {
            place_window(&window, host, &settings);
        }
        return;
    }
    remember_bar(&window, host);
}

/// The menu from `tray.json`, used by the tray icon and by a right-click on the widget.
/// Both menus give their items the same ids, so `dispatch` handles either.
fn build_menu(app: &AppHandle, host: &Host) -> Result<Menu<tauri::Wry>, String> {
    let (config, settings) = {
        let model = lock(&host.model);
        (model.config.tray.clone(), model.config.settings.clone())
    };
    let menu = Menu::new(app).map_err(|err| err.to_string())?;
    let mut opens = HashMap::new();
    let mut commands = HashMap::new();
    append_items(
        app,
        &menu,
        &config.items,
        &settings,
        &mut opens,
        &mut commands,
        "root",
    )?;
    *lock(&host.tray_open) = opens;
    *lock(&host.tray_command) = commands;
    Ok(menu)
}

fn rebuild_tray(app: &AppHandle, host: &Host) -> Result<(), String> {
    ui_step("rebuild the tray menu");
    let menu = build_menu(app, host)?;
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png"))
        .map_err(|err| err.to_string())?;
    if let Some(tray) = app.tray_by_id("tray") {
        tray.set_menu(Some(menu)).map_err(|err| err.to_string())?;
        let _ = tray.set_icon(Some(icon));
    } else {
        let host_for_click = app.state::<std::sync::Arc<Host>>().inner().clone();
        TrayIconBuilder::with_id("tray")
            .icon(icon)
            .menu(&menu)
            .tooltip("AI Limits")
            .show_menu_on_left_click(false)
            .on_tray_icon_event(move |tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    let action = lock(&host_for_click.model).config.tray.left_click.clone();
                    dispatch(tray.app_handle(), &host_for_click, &action);
                }
            })
            .build(app)
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn append_items(
    app: &AppHandle,
    menu: &Menu<tauri::Wry>,
    items: &[TrayItem],
    settings: &Settings,
    opens: &mut HashMap<String, String>,
    commands: &mut HashMap<String, CommandLaunch>,
    prefix: &str,
) -> Result<(), String> {
    for (index, item) in items.iter().enumerate() {
        match item {
            TrayItem::Separator => {
                menu.append(&PredefinedMenuItem::separator(app).map_err(|err| err.to_string())?)
                    .map_err(|err| err.to_string())?;
            }
            TrayItem::Action { label, action } => {
                let id = format!("action:{prefix}:{index}:{action}");
                let entry = MenuItem::with_id(app, &id, label, true, None::<&str>)
                    .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Toggle { label, setting } => {
                let checked = settings.get_bool(setting).unwrap_or(false);
                let entry = CheckMenuItem::with_id(
                    app,
                    format!("toggle:{setting}"),
                    label,
                    true,
                    checked,
                    None::<&str>,
                )
                .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Choice {
                label,
                setting,
                options,
            } => {
                let current = settings.get_choice(setting).unwrap_or_default();
                let submenu =
                    Submenu::with_id(app, format!("submenu:{prefix}:{index}"), label, true)
                        .map_err(|err| err.to_string())?;
                for option in options {
                    let entry = CheckMenuItem::with_id(
                        app,
                        format!("choice:{setting}:{option}"),
                        option,
                        true,
                        option == &current,
                        None::<&str>,
                    )
                    .map_err(|err| err.to_string())?;
                    submenu.append(&entry).map_err(|err| err.to_string())?;
                }
                menu.append(&submenu).map_err(|err| err.to_string())?;
            }
            TrayItem::Submenu { label, items } => {
                let submenu =
                    Submenu::with_id(app, format!("submenu:{prefix}:{index}"), label, true)
                        .map_err(|err| err.to_string())?;
                append_submenu(
                    app,
                    &submenu,
                    items,
                    settings,
                    opens,
                    commands,
                    &format!("{prefix}-{index}"),
                )?;
                menu.append(&submenu).map_err(|err| err.to_string())?;
            }
            TrayItem::Open { label, target } => {
                let id = format!("open:{prefix}:{index}");
                opens.insert(id.clone(), target.clone());
                let entry = MenuItem::with_id(app, &id, label, true, None::<&str>)
                    .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Command {
                label,
                command,
                args,
                cwd,
            } => {
                let id = format!("command:{prefix}:{index}");
                commands.insert(
                    id.clone(),
                    CommandLaunch {
                        program: command.clone(),
                        args: args.clone(),
                        cwd: cwd.clone(),
                    },
                );
                let entry = MenuItem::with_id(app, &id, label, true, None::<&str>)
                    .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
        }
    }
    Ok(())
}

fn append_submenu(
    app: &AppHandle,
    menu: &Submenu<tauri::Wry>,
    items: &[TrayItem],
    settings: &Settings,
    opens: &mut HashMap<String, String>,
    commands: &mut HashMap<String, CommandLaunch>,
    prefix: &str,
) -> Result<(), String> {
    for (index, item) in items.iter().enumerate() {
        match item {
            TrayItem::Separator => {
                menu.append(&PredefinedMenuItem::separator(app).map_err(|err| err.to_string())?)
                    .map_err(|err| err.to_string())?;
            }
            TrayItem::Action { label, action } => {
                let entry = MenuItem::with_id(
                    app,
                    format!("action:{prefix}:{index}:{action}"),
                    label,
                    true,
                    None::<&str>,
                )
                .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Toggle { label, setting } => {
                let checked = settings.get_bool(setting).unwrap_or(false);
                let entry = CheckMenuItem::with_id(
                    app,
                    format!("toggle:{setting}"),
                    label,
                    true,
                    checked,
                    None::<&str>,
                )
                .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Choice {
                label,
                setting,
                options,
            } => {
                let current = settings.get_choice(setting).unwrap_or_default();
                let submenu =
                    Submenu::with_id(app, format!("submenu:{prefix}:{index}"), label, true)
                        .map_err(|err| err.to_string())?;
                for option in options {
                    let entry = CheckMenuItem::with_id(
                        app,
                        format!("choice:{setting}:{option}"),
                        option,
                        true,
                        option == &current,
                        None::<&str>,
                    )
                    .map_err(|err| err.to_string())?;
                    submenu.append(&entry).map_err(|err| err.to_string())?;
                }
                menu.append(&submenu).map_err(|err| err.to_string())?;
            }
            TrayItem::Submenu { label, items } => {
                let submenu =
                    Submenu::with_id(app, format!("submenu:{prefix}:{index}"), label, true)
                        .map_err(|err| err.to_string())?;
                append_submenu(
                    app,
                    &submenu,
                    items,
                    settings,
                    opens,
                    commands,
                    &format!("{prefix}-{index}"),
                )?;
                menu.append(&submenu).map_err(|err| err.to_string())?;
            }
            TrayItem::Open { label, target } => {
                let id = format!("open:{prefix}:{index}");
                opens.insert(id.clone(), target.clone());
                let entry = MenuItem::with_id(app, &id, label, true, None::<&str>)
                    .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
            TrayItem::Command {
                label,
                command,
                args,
                cwd,
            } => {
                let id = format!("command:{prefix}:{index}");
                commands.insert(
                    id.clone(),
                    CommandLaunch {
                        program: command.clone(),
                        args: args.clone(),
                        cwd: cwd.clone(),
                    },
                );
                let entry = MenuItem::with_id(app, &id, label, true, None::<&str>)
                    .map_err(|err| err.to_string())?;
                menu.append(&entry).map_err(|err| err.to_string())?;
            }
        }
    }
    Ok(())
}

fn dispatch(app: &AppHandle, host: &std::sync::Arc<Host>, id: &str) {
    ui_step("tray menu item");
    if let Some(action) = id.strip_prefix("action:") {
        let action = action.splitn(3, ':').nth(2).unwrap_or(action);
        run_action(app, host, action);
        return;
    }
    if let Some(setting) = id.strip_prefix("toggle:") {
        let mut model = lock(&host.model);
        let next = !model.config.settings.get_bool(setting).unwrap_or(false);
        if model.config.settings.set_bool(setting, next) {
            if let Err(err) = write_settings(&host.user, &model.config.settings) {
                log_line(&host.user, &format!("could not save {setting}: {err}"));
            } else {
                model.stamp = dir_stamp(&host.user);
            }
        } else {
            log_line(&host.user, &format!("unknown toggle {setting}"));
        }
        drop(model);
        let snapshot = host.assemble();
        publish(app, snapshot, true);
        return;
    }
    if let Some(rest) = id.strip_prefix("choice:") {
        if let Some((setting, value)) = rest.split_once(':') {
            let mut model = lock(&host.model);
            if model.config.settings.set_choice(setting, value) {
                if let Err(err) = write_settings(&host.user, &model.config.settings) {
                    log_line(&host.user, &format!("could not save {setting}: {err}"));
                } else {
                    model.stamp = dir_stamp(&host.user);
                }
            } else {
                log_line(&host.user, &format!("rejected {setting}={value}"));
            }
            drop(model);
            let snapshot = host.assemble();
            publish(app, snapshot, true);
        }
        return;
    }
    if let Some(target) = lock(&host.tray_open).get(id).cloned() {
        if let Err(err) = open_path(Path::new(&target)) {
            log_line(&host.user, &format!("open failed: {err}"));
            remember_notice(host, format!("Could not open {target}: {err}"));
            emit(app, &host.assemble());
        }
        return;
    }
    if let Some(launch) = lock(&host.tray_command).get(id).cloned() {
        let host = host.clone();
        let app = app.clone();
        std::thread::spawn(move || match run_hidden(&launch) {
            Ok(()) => log_line(&host.user, &format!("ran {}", launch.program)),
            Err(err) => {
                log_line(&host.user, &format!("{}: {err}", launch.program));
                remember_notice(&host, format!("{}: {err}", launch.program));
                emit(&app, &host.assemble());
            }
        });
    }
}

fn remember_notice(host: &Host, notice: String) {
    let mut model = lock(&host.model);
    model.extra_notices.push(notice);
    if model.extra_notices.len() > 8 {
        model.extra_notices.remove(0);
    }
}

fn run_action(app: &AppHandle, host: &std::sync::Arc<Host>, action: &str) {
    match action {
        "toggle-widget" => toggle_widget(app),
        "bring-back" => recover_widget(app, host, "Bring back widget", true, true),
        "open-settings" => open_settings(app),
        "quit" => app.exit(0),
        "open-config-folder" => {
            let _ = fs::create_dir_all(&host.user);
            if let Err(err) = open_path(&host.user) {
                remember_notice(host, format!("Could not open the config folder: {err}"));
                emit(app, &host.assemble());
            }
        }
        "open-log" => {
            let path = host.user.join("log.txt");
            if !path.exists() {
                let _ = fs::write(&path, "");
            }
            if let Err(err) = open_path(&path) {
                remember_notice(host, format!("Could not open the log: {err}"));
                emit(app, &host.assemble());
            }
        }
        "reload-config" => {
            let host = host.clone();
            let app = app.clone();
            std::thread::spawn(move || {
                host.reload_from_disk();
                let snapshot = host.sync(Refresh::None);
                publish(&app, snapshot, true);
            });
        }
        "refresh-all" => {
            let host = host.clone();
            let app = app.clone();
            std::thread::spawn(move || {
                let snapshot = host.sync(Refresh::All);
                emit(&app, &snapshot);
            });
        }
        "check-updates" => {
            // The answer shows in Settings, so a check that finds nothing is visible too.
            open_settings_at(app, SettingsSpot::Updates);
            let host = host.clone();
            let app = app.clone();
            std::thread::spawn(move || run_update_check(&app, &host, &build_channel()));
        }
        other if other.starts_with("refresh:") => {
            let id = other.trim_start_matches("refresh:").to_string();
            let host = host.clone();
            let app = app.clone();
            std::thread::spawn(move || {
                let snapshot = host.sync(Refresh::One(id));
                emit(&app, &snapshot);
            });
        }
        other => log_line(&host.user, &format!("unknown tray action {other}")),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let user = user_config_dir();
            let defaults = defaults_dir(app.handle());
            if defaults.exists() {
                if let Err(err) = copy_missing(&defaults, &user) {
                    log_line(&user, &format!("could not copy default config: {err}"));
                }
            }
            if let Err(err) = export_embedded(&user) {
                log_line(&user, &format!("could not write default config: {err}"));
            }
            let config = load_config(&defaults, &user);
            for line in config.notices.iter().chain(config.migrations.iter()) {
                log_line(&user, line);
            }
            let cli = match load_cache(&user) {
                Ok(rows) => rows,
                Err(err) => {
                    log_line(&user, &format!("cache.json: {err}"));
                    Vec::new()
                }
            };
            let host = std::sync::Arc::new(Host {
                user: user.clone(),
                defaults,
                model: Mutex::new(Model {
                    config,
                    instances: Vec::new(),
                    limits: Value::Null,
                    status: Value::Null,
                    bridge_notice: None,
                    extra_notices: Vec::new(),
                    stamp: dir_stamp(&user),
                    version: version_label(app.handle()),
                    was_connected: false,
                }),
                io: Mutex::new(()),
                tray_open: Mutex::new(HashMap::new()),
                tray_command: Mutex::new(HashMap::new()),
                expected_pos: Mutex::new(None),
                expected_size: Mutex::new(None),
                window_ready: std::sync::atomic::AtomicBool::new(false),
                bar_on_taskbar: std::sync::atomic::AtomicBool::new(false),
                bar_drag_from: Mutex::new(None),
                app_bar: Mutex::new(None),
                cli: Mutex::new(cli),
                cli_gate: Mutex::new(()),
                update: Mutex::new(UpdateState::default()),
                heartbeat_ms: std::sync::atomic::AtomicU64::new(0),
                user_hidden: std::sync::atomic::AtomicBool::new(false),
                watchdog: Mutex::new(Watchdog::new()),
                restore_monitor: std::sync::atomic::AtomicBool::new(true),
                bar_fixes: Mutex::new((std::time::Instant::now(), 0)),
                widget_hwnd: std::sync::atomic::AtomicIsize::new(0),
            });
            apply_startup(&user, lock(&host.model).config.settings.start_with_windows);
            app.manage(host.clone());
            if let Err(err) = rebuild_tray(app.handle(), &host) {
                log_line(&user, &format!("tray icon is not available: {err}"));
                remember_notice(&host, format!("Tray icon is not available: {err}"));
            }
            apply_window(app.handle(), &host);
            #[cfg(windows)]
            {
                if let Some(window) = app.get_webview_window("widget") {
                    if let Ok(hwnd) = window.hwnd() {
                        host.widget_hwnd
                            .store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
                    }
                }
                keep_bar_on_taskbar(app.handle().clone(), host.clone());
                watch_displays(app.handle().clone(), host.clone());
            }
            let app_handle = app.handle().clone();
            log_line(&user, &format!("started, build {}", lock(&host.model).version));
            if let Ok(exe) = std::env::current_exe() {
                for path in remove_leftovers(&exe) {
                    log_line(&user, &format!("update: removed {}", path.display()));
                }
            }
            watch_updates(app.handle().clone(), host.clone());
            std::thread::spawn(move || {
                let mut first = true;
                loop {
                    let started = std::time::Instant::now();
                    let snapshot = host.sync(Refresh::None);
                    if first {
                        log_line(
                            &host.user,
                            &format!(
                                "first background check took {} ms",
                                started.elapsed().as_millis()
                            ),
                        );
                        first = false;
                    }
                    emit(&app_handle, &snapshot);
                    std::thread::sleep(host.cli_wait());
                }
            });
            Ok(())
        })
        .on_menu_event(|app, event| {
            if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
                dispatch(app, host.inner(), event.id().as_ref());
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            save_settings,
            refresh,
            refresh_provider,
            reload_config,
            open_config_folder,
            open_log,
            show_menu,
            open_provider_setup,
            open_provider_link,
            run_provider_setup,
            drag_bar,
            fit_height,
            hide_widget,
            apply_update,
            check_updates,
            heartbeat
        ])
        .build(tauri::generate_context!())
        .expect("the widget failed to start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                if let Some(host) = app.try_state::<std::sync::Arc<Host>>() {
                    release_space(host.inner());
                }
                return;
            }
            if let RunEvent::WindowEvent { label, event, .. } = event {
                if label != "widget" {
                    return;
                }
                let Some(host) = app.try_state::<std::sync::Arc<Host>>() else {
                    return;
                };
                let host = host.inner().clone();
                match event {
                    WindowEvent::Moved(position) => {
                        on_window_moved(app, &host, position.x, position.y)
                    }
                    WindowEvent::Resized(size) => {
                        if !host.window_ready.load(std::sync::atomic::Ordering::Relaxed) {
                            return;
                        }
                        if taskbar_docked(&host) {
                            on_bar_resized(app, &host, size);
                            return;
                        }
                        let pos = app
                            .get_webview_window("widget")
                            .and_then(|window| window.outer_position().ok());
                        if let Some(pos) = pos {
                            write_placement(
                                &host.user,
                                &Placement {
                                    width: size.width,
                                    height: size.height,
                                    x: pos.x,
                                    y: pos.y,
                                },
                            );
                        }
                    }
                    _ => {}
                }
            }
        });
}
