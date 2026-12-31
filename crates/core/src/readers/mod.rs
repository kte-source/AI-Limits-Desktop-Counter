//! Built-in CLI readers and the generic command reader.

mod parse;
mod path;
mod run;
mod spawn;

use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};

use crate::model::{ProviderConfig, ProviderSnapshot};

use parse::{
    login_or_message, parse_antigravity, parse_claude, parse_mapped, CodexState, GrokState, Parsed,
};
pub(crate) use path::expand_vars;
use path::find_program;
use run::{converse, run_collect, Program};

pub struct ReadReport {
    pub snapshot: ProviderSnapshot,
    pub hold: bool,
    pub log: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartCounterReport {
    pub ok: bool,
    pub error: Option<String>,
    pub log: String,
}

/// Shortest time the mini-message gets, whatever the provider's read timeout is.
const START_TIMEOUT_SECONDS: u64 = 120;

static EXTRA_PATH: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// Extra folders searched after `PATH`, such as the PATH stored in the Windows registry:
/// a CLI installed after the widget started is then found without a restart. `%NAME%`
/// variables are expanded. Child processes get the combined PATH.
pub fn set_extra_path(value: &str) {
    let expanded = path::expand_vars(value, &|key: &str| std::env::var(key).ok());
    *EXTRA_PATH.write().unwrap_or_else(|err| err.into_inner()) = expanded;
}

fn search_path(windows: bool) -> String {
    let base = std::env::var("PATH").unwrap_or_default();
    let extra = EXTRA_PATH.read().unwrap_or_else(|err| err.into_inner()).clone();
    if extra.is_empty() {
        return base;
    }
    let sep = if windows { ';' } else { ':' };
    let mut seen: Vec<String> = Vec::new();
    for part in base.split(sep).chain(extra.split(sep)) {
        let trimmed = part.trim();
        if trimmed.is_empty() || seen.iter().any(|item| item.eq_ignore_ascii_case(trimmed)) {
            continue;
        }
        seen.push(trimmed.to_string());
    }
    seen.join(&sep.to_string())
}

/// Finds a program the way the readers do: the provider's `paths`, then the search PATH.
pub fn locate_program(program: &str, extra: &[String]) -> Option<std::path::PathBuf> {
    let windows = cfg!(windows);
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| {
        if windows {
            ".COM;.EXE;.BAT;.CMD".into()
        } else {
            String::new()
        }
    });
    find_program(
        program,
        extra,
        &search_path(windows),
        &pathext,
        windows,
        |path| path.is_file(),
        |key| std::env::var(key).ok(),
    )
}

/// The PATH a child process should get, when it differs from the widget's own.
pub fn child_path() -> Option<String> {
    let windows = cfg!(windows);
    let combined = search_path(windows);
    (combined != std::env::var("PATH").unwrap_or_default()).then_some(combined)
}

/// Reads `provider` in the login folder the user set for it (`settings.loginFolders`),
/// or in the CLI's default folder when none is set. A bad or missing folder is the row's
/// issue: the read does not fall back to the default login.
pub fn read_provider_in(
    provider: &ProviderConfig,
    folders: &std::collections::BTreeMap<String, String>,
    now: DateTime<Utc>,
) -> ReadReport {
    match crate::login::login_folder(provider, folders, |key| std::env::var(key).ok()) {
        Ok(None) => read_provider(provider, now),
        Ok(Some(folder)) if !folder.path.is_dir() => report(
            provider,
            Parsed::issue(
                "message",
                Some(format!(
                    "login folder {} does not exist. Click Log in to sign in there",
                    folder.path.display()
                )),
                true,
            ),
            "",
            now,
        ),
        Ok(Some(folder)) => {
            let mut report = read_provider(&crate::login::with_login_folder(provider, &folder), now);
            report.log = format!("{}={}\n{}", folder.env, folder.path.display(), report.log);
            report
        }
        Err(err) => report(provider, Parsed::issue("message", Some(err), true), "", now),
    }
}

pub fn read_provider(provider: &ProviderConfig, now: DateTime<Utc>) -> ReadReport {
    let windows = cfg!(windows);
    let command = provider.command.as_ref();
    let program_name = command
        .map(|item| item.program.as_str())
        .unwrap_or("missing");
    let mut extra = command.map(|item| item.paths.clone()).unwrap_or_default();
    for path in builtin_paths(&provider.reader) {
        if !extra.iter().any(|item| item.eq_ignore_ascii_case(path)) {
            extra.push((*path).to_string());
        }
    }
    let Some(found) = locate_program(program_name, &extra) else {
        return report(
            provider,
            Parsed::issue("not-installed", None, false),
            "",
            now,
        );
    };
    let args = builtin_args(&provider.reader)
        .unwrap_or_else(|| command.map(|item| item.args.clone()).unwrap_or_default());
    let mut env: Vec<(String, String)> = command
        .map(|item| {
            item.env
                .iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|text| (key.clone(), text.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    add_builtin_env(&provider.reader, &mut env);
    if let Some(path) = child_path() {
        if !env.iter().any(|(key, _)| key.eq_ignore_ascii_case("PATH")) {
            env.push(("PATH".into(), path));
        }
    }
    let program = Program {
        program: found.display().to_string(),
        args,
        env,
        cwd: None,
        timeout: Duration::from_secs(provider.timeout_seconds.max(1)),
    };
    let (parsed, output) = match provider.reader.as_str() {
        "builtin:claude-code" => match run_collect(&program, windows) {
            Ok(output) => (parse_claude(&output.stdout, now), output),
            Err(err) => {
                return report(
                    provider,
                    Parsed::issue("message", Some(short_err(&err)), false),
                    &err,
                    now,
                )
            }
        },
        "builtin:antigravity" => match run_collect(&program, windows) {
            Ok(output) => (parse_antigravity(&output.stdout), output),
            Err(err) => {
                return report(
                    provider,
                    Parsed::issue("message", Some(short_err(&err)), false),
                    &err,
                    now,
                )
            }
        },
        "builtin:codex" => drive_codex(&program, windows),
        "builtin:grok" => drive_grok(&program, windows, now),
        "command" => match provider.map.as_ref() {
            Some(map) => match run_collect(&program, windows) {
                Ok(output) => (parse_mapped(&output.stdout, map), output),
                Err(err) => {
                    return report(
                        provider,
                        Parsed::issue("message", Some(short_err(&err)), false),
                        &err,
                        now,
                    )
                }
            },
            None => {
                return report(
                    provider,
                    Parsed::issue("message", Some("command reader needs a map".into()), false),
                    "",
                    now,
                )
            }
        },
        other => {
            return report(
                provider,
                Parsed::issue("message", Some(format!("unknown reader {other}")), false),
                "",
                now,
            )
        }
    };
    let parsed = fold_process(parsed, &output);
    let mut log = format!(
        "program: {}\nstdout:\n{}\nstderr:\n{}",
        found.display(),
        output.stdout,
        output.stderr
    );
    if let Some(note) = &output.note {
        log.push_str(&format!("\nnote: {note}"));
    }
    report(provider, parsed, &log, now)
}

/// Resolves the arguments used to send a tiny single-turn message ("hi") to start an idle
/// 5-hour counter.
///
/// - If the provider file specifies non-empty `startCounterArgs`, those win.
/// - If the provider file specifies `startCounterArgs: []`, auto-start is disabled for it.
/// - Otherwise, built-in providers fall back to their compiled defaults so installs with
///   older copied `providers/*.json` files work out of the box.
pub fn start_counter_args(provider: &ProviderConfig) -> Option<Vec<String>> {
    match &provider.start_counter_args {
        Some(args) if !args.is_empty() => Some(args.clone()),
        Some(_) => None,
        None => builtin_start_counter_args(&provider.reader),
    }
}

/// Sends the provider's tiny single-turn message in the configured login folder
/// (`settings.loginFolders`), or in the CLI's default folder when none is set.
/// A missing or invalid login folder fails cleanly without falling back to the default login.
pub fn start_counter_in(
    provider: &ProviderConfig,
    folders: &std::collections::BTreeMap<String, String>,
) -> StartCounterReport {
    match crate::login::login_folder(provider, folders, |key| std::env::var(key).ok()) {
        Ok(None) => start_counter(provider),
        Ok(Some(folder)) if !folder.path.is_dir() => StartCounterReport {
            ok: false,
            error: Some(format!(
                "login folder {} does not exist",
                folder.path.display()
            )),
            log: String::new(),
        },
        Ok(Some(folder)) => {
            let mut report = start_counter(&crate::login::with_login_folder(provider, &folder));
            report.log = format!("{}={}\n{}", folder.env, folder.path.display(), report.log);
            report
        }
        Err(err) => StartCounterReport {
            ok: false,
            error: Some(err),
            log: String::new(),
        },
    }
}

/// Runs the provider's mini-message command hidden on the invisible desktop (`run_collect`),
/// respecting `child_path()` and `add_builtin_env` (including `AGY_CLI_DISABLE_AUTO_UPDATE=true`).
pub fn start_counter(provider: &ProviderConfig) -> StartCounterReport {
    let windows = cfg!(windows);
    let Some(args) = start_counter_args(provider) else {
        return StartCounterReport {
            ok: false,
            error: Some("no start-counter command configured".into()),
            log: String::new(),
        };
    };
    let command = provider.command.as_ref();
    let program_name = command
        .map(|item| item.program.as_str())
        .unwrap_or("missing");
    let mut extra = command.map(|item| item.paths.clone()).unwrap_or_default();
    for path in builtin_paths(&provider.reader) {
        if !extra.iter().any(|item| item.eq_ignore_ascii_case(path)) {
            extra.push((*path).to_string());
        }
    }
    let Some(found) = locate_program(program_name, &extra) else {
        return StartCounterReport {
            ok: false,
            error: Some("not installed".into()),
            log: String::new(),
        };
    };
    // An empty folder: the CLI would otherwise read the project files (AGENTS.md, CLAUDE.md,
    // settings, hooks) of whatever folder the widget was started from, and act on them.
    let cwd = std::env::temp_dir().join("ai-limits-counter-start");
    if let Err(err) = std::fs::create_dir_all(&cwd) {
        return StartCounterReport {
            ok: false,
            error: Some(short_err(&format!("{}: {err}", cwd.display()))),
            log: String::new(),
        };
    }
    let mut env: Vec<(String, String)> = command
        .map(|item| {
            item.env
                .iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|text| (key.clone(), text.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    add_builtin_env(&provider.reader, &mut env);
    if let Some(path) = child_path() {
        if !env.iter().any(|(key, _)| key.eq_ignore_ascii_case("PATH")) {
            env.push(("PATH".into(), path));
        }
    }
    let program = Program {
        program: found.display().to_string(),
        args: args.clone(),
        env,
        cwd: Some(cwd),
        // A model answers slower than a limits command; a kill here would waste the message.
        timeout: Duration::from_secs(provider.timeout_seconds.max(START_TIMEOUT_SECONDS)),
    };
    let output = match run_collect(&program, windows) {
        Ok(output) => output,
        Err(err) => {
            return StartCounterReport {
                ok: false,
                error: Some(short_err(&err)),
                log: format!("program: {} {}\nerror: {err}", found.display(), args.join(" ")),
            };
        }
    };
    let mut log = format!(
        "program: {} {}\nexit: {:?}\nstdout:\n{}\nstderr:\n{}",
        found.display(),
        args.join(" "),
        output.code,
        output.stdout,
        output.stderr
    );
    if let Some(note) = &output.note {
        log.push_str(&format!("\nnote: {note}"));
    }
    if output.timed_out {
        return StartCounterReport {
            ok: false,
            error: Some("timeout".into()),
            log,
        };
    }
    let reported = reported_error(&output.stdout);
    if output.code == Some(0) && reported.is_none() {
        return StartCounterReport {
            ok: true,
            error: None,
            log,
        };
    }
    let detail = reported
        .or_else(|| error_line(&output.stderr))
        .or_else(|| first_line(&output.stdout));
    let reason = match (detail, output.code) {
        (Some(line), Some(0)) => line,
        (Some(line), code) => format!("exit {}: {line}", code.unwrap_or(1)),
        (None, code) => format!("exit {}", code.unwrap_or(1)),
    };
    StartCounterReport {
        ok: false,
        error: Some(short_err(&reason)),
        log,
    }
}

/// The failure a CLI reports in its JSON output, some of them with exit code 0: Claude Code's
/// `is_error`, Codex's `turn.failed`, Antigravity's `status`.
fn reported_error(stdout: &str) -> Option<String> {
    let whole = serde_json::from_str::<serde_json::Value>(stdout.trim()).ok();
    let lines = stdout
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok());
    whole.into_iter().chain(lines).find_map(|value| {
        let text = |pointer: &str| value.pointer(pointer).and_then(|item| item.as_str());
        let failed = value.get("is_error").and_then(|item| item.as_bool()) == Some(true)
            || text("/type") == Some("turn.failed")
            || text("/status").is_some_and(|status| {
                ["ERROR", "FAILED", "FAILURE"].contains(&status.to_ascii_uppercase().as_str())
            });
        failed.then(|| {
            text("/result")
                .or_else(|| text("/error/message"))
                .or_else(|| text("/error"))
                .or_else(|| text("/message"))
                .unwrap_or("the CLI reported an error")
                .to_string()
        })
    })
}

/// The line that says what went wrong: CLIs print warnings before it.
fn error_line(stderr: &str) -> Option<String> {
    stderr
        .lines()
        .find(|line| line.trim_start().to_ascii_lowercase().starts_with("error"))
        .map(|line| line.trim().to_string())
        .or_else(|| first_line(stderr))
}

fn drive_codex(program: &Program, windows: bool) -> (Parsed, run::Output) {
    let mut state = CodexState::new();
    match converse(program, windows, &mut |line| state.on_line(line)) {
        Ok(output) => {
            let parsed = if state.parsed.windows.is_empty() && state.parsed.issue.is_none() {
                process_issue(&output)
            } else {
                state.parsed
            };
            (parsed, output)
        }
        Err(err) => (
            Parsed::issue("message", Some(short_err(&err)), false),
            empty_output(),
        ),
    }
}

fn drive_grok(program: &Program, windows: bool, now: DateTime<Utc>) -> (Parsed, run::Output) {
    let mut state = GrokState::new(now);
    match converse(program, windows, &mut |line| state.on_line(line)) {
        Ok(output) => {
            let parsed = if state.parsed.windows.is_empty() && state.parsed.issue.is_none() {
                process_issue(&output)
            } else {
                state.parsed
            };
            (parsed, output)
        }
        Err(err) => (
            Parsed::issue("message", Some(short_err(&err)), false),
            empty_output(),
        ),
    }
}

fn fold_process(parsed: Parsed, output: &run::Output) -> Parsed {
    if output.timed_out && parsed.windows.is_empty() {
        return Parsed::issue("timeout", None, false);
    }
    if !parsed.windows.is_empty() || parsed.hold || parsed.issue.is_some() {
        return parsed;
    }
    process_issue(output)
}

fn process_issue(output: &run::Output) -> Parsed {
    if output.timed_out {
        return Parsed::issue("timeout", None, false);
    }
    let combined = format!("{}\n{}", output.stdout, output.stderr);
    if parse::logged_out(&combined) {
        return login_or_message(&combined);
    }
    if output.code.unwrap_or(0) != 0 {
        let detail = first_line(&output.stderr).or_else(|| first_line(&output.stdout));
        let text = match detail {
            Some(line) => format!("exit {}: {line}", output.code.unwrap_or(1)),
            None => format!("exit {}", output.code.unwrap_or(1)),
        };
        return Parsed::issue("message", Some(short_err(&text)), false);
    }
    Parsed::issue("message", Some("the CLI returned no limits".into()), false)
}

fn empty_output() -> run::Output {
    run::Output {
        stdout: String::new(),
        stderr: String::new(),
        code: None,
        timed_out: false,
        note: None,
    }
}

fn report(provider: &ProviderConfig, parsed: Parsed, log: &str, now: DateTime<Utc>) -> ReadReport {
    let has_numbers = !parsed.windows.is_empty() || !parsed.money.is_empty();
    ReadReport {
        snapshot: ProviderSnapshot {
            id: provider.id.clone(),
            name: provider.name.clone(),
            tile: provider.tile.clone(),
            color: provider.color.clone(),
            plan: parsed.plan,
            updated_at: has_numbers.then(|| now.to_rfc3339_opts(SecondsFormat::Secs, true)),
            windows: parsed.windows,
            money: parsed.money,
            issue: parsed.issue,
            stale: false,
            installed: parsed.installed,
        },
        hold: parsed.hold,
        log: log.to_string(),
    }
}

/// Where the official installers put each CLI on Windows (the same list AgenticOS uses).
/// Searched after the provider's own `paths`, so a `providers/*.json` copied before these
/// were shipped still finds the CLI when it is not on `PATH`.
fn builtin_paths(reader: &str) -> &'static [&'static str] {
    if !cfg!(windows) {
        return &[];
    }
    match reader {
        "builtin:claude-code" => &[r"%USERPROFILE%\.local\bin\claude.exe"],
        "builtin:codex" => &[r"%APPDATA%\npm\codex.cmd"],
        "builtin:antigravity" => &[r"%LOCALAPPDATA%\Programs\Antigravity\bin\agy.cmd"],
        "builtin:grok" => &[
            r"%USERPROFILE%\.grok\bin\grok.exe",
            r"%USERPROFILE%\.local\bin\grok.exe",
            r"%APPDATA%\npm\grok.cmd",
        ],
        _ => &[],
    }
}

/// Variables a built-in reader sets for its own reads; the provider's `env` wins.
/// `agy` starts its updater in a new console that flashes on screen, so its reads turn
/// the updater off (only the value "true" does). `agy` run by hand still updates.
fn add_builtin_env(reader: &str, env: &mut Vec<(String, String)>) {
    let builtin: &[(&str, &str)] = match reader {
        "builtin:antigravity" => &[("AGY_CLI_DISABLE_AUTO_UPDATE", "true")],
        _ => &[],
    };
    for (name, value) in builtin {
        if !env.iter().any(|(key, _)| key.eq_ignore_ascii_case(name)) {
            env.push(((*name).to_string(), (*value).to_string()));
        }
    }
}

fn builtin_args(reader: &str) -> Option<Vec<String>> {
    let args: &[&str] = match reader {
        "builtin:claude-code" => &[
            "-p",
            "/usage",
            "--output-format",
            "json",
            "--setting-sources",
            "project,local",
            "--no-session-persistence",
        ],
        "builtin:codex" => &["app-server"],
        "builtin:antigravity" => &["--print", "/usage", "--output-format", "json"],
        "builtin:grok" => &["agent", "stdio"],
        _ => return None,
    };
    Some(args.iter().map(|arg| (*arg).to_string()).collect())
}

/// `hi` as cheaply as each CLI allows. The user's own model and tools are not used where the
/// CLI can turn them off: a "hi" to a large model with every tool costs several times more.
fn builtin_start_counter_args(reader: &str) -> Option<Vec<String>> {
    let args: &[&str] = match reader {
        // `--tools=` is "no tools"; one argument, so no empty argument has to survive cmd.exe.
        "builtin:claude-code" => &[
            "-p",
            "hi",
            "--output-format",
            "json",
            "--model",
            "haiku",
            "--tools=",
            "--strict-mcp-config",
            "--setting-sources",
            "project,local",
            "--no-session-persistence",
        ],
        // The default model of Codex, not the one in config.toml: a model outside the
        // subscription's limit would not start the counter.
        "builtin:codex" => &[
            "exec",
            "--skip-git-repo-check",
            "--ephemeral",
            "--ignore-user-config",
            "--sandbox",
            "read-only",
            "--json",
            "hi",
        ],
        "builtin:antigravity" => &["--print", "hi", "--output-format", "json"],
        "builtin:grok" => &[
            "-p",
            "hi",
            "--output-format",
            "json",
            "--max-turns",
            "1",
            "--no-memory",
        ],
        _ => return None,
    };
    Some(args.iter().map(|arg| (*arg).to_string()).collect())
}

fn first_line(text: &str) -> Option<String> {
    text.lines()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.trim().chars().take(120).collect())
}

fn short_err(text: &str) -> String {
    text.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{load_config, repo_defaults_dir};
    use std::path::Path;

    #[test]
    fn a_missing_login_folder_is_the_rows_issue() {
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let codex = config.providers.iter().find(|item| item.id == "codex").unwrap();
        let missing = std::env::temp_dir().join("ai-limits-no-such-login-folder");
        let folders = std::collections::BTreeMap::from([(
            "codex".to_string(),
            missing.display().to_string(),
        )]);
        let report = read_provider_in(codex, &folders, Utc::now());
        let issue = report.snapshot.issue.unwrap();
        assert!(issue.detail.unwrap().contains("does not exist"));
        assert!(report.hold);
        let bad = std::collections::BTreeMap::from([("codex".to_string(), "relative\\x".to_string())]);
        let issue = read_provider_in(codex, &bad, Utc::now()).snapshot.issue.unwrap();
        assert!(issue.detail.unwrap().contains("not a full path"));
    }

    #[test]
    fn only_antigravity_reads_turn_the_updater_off() {
        let mut env = Vec::new();
        add_builtin_env("builtin:antigravity", &mut env);
        assert_eq!(
            env,
            vec![("AGY_CLI_DISABLE_AUTO_UPDATE".to_string(), "true".to_string())]
        );

        let own = ("agy_cli_disable_auto_update".to_string(), "false".to_string());
        let mut env = vec![own.clone()];
        add_builtin_env("builtin:antigravity", &mut env);
        assert_eq!(env, vec![own], "the provider's env wins");

        for reader in ["builtin:claude-code", "builtin:codex", "builtin:grok", "command"] {
            let mut env = Vec::new();
            add_builtin_env(reader, &mut env);
            assert!(env.is_empty(), "{reader}");
        }
    }

    #[test]
    fn a_missing_program_is_not_installed() {
        let mut config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let provider = config
            .providers
            .iter_mut()
            .find(|item| item.id == "claude-code")
            .unwrap();
        provider.command.as_mut().unwrap().program = "ai-limits-missing-cli".into();
        provider.command.as_mut().unwrap().paths.clear();
        let report = read_provider(provider, Utc::now());
        assert!(!report.snapshot.installed);
        assert_eq!(report.snapshot.issue.unwrap().code, "not-installed");
    }

    #[test]
    #[cfg(unix)]
    fn a_server_that_keeps_running_is_stopped_after_its_answer() {
        // Like `codex app-server`: answers, then waits for more input until stdin closes.
        let program = Program {
            program: "python3".into(),
            args: vec![
                "-c".into(),
                r#"
import sys, time
sys.stdin.readline()
sys.stdout.write('{"id":1,"result":{}}\n')
sys.stdout.flush()
sys.stdin.readline()
sys.stdin.readline()
sys.stdout.write('{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":10,"windowDurationMins":300,"resetsAt":1767261600}}}}\n')
sys.stdout.flush()
time.sleep(60)
"#
                .into(),
            ],
            env: Vec::new(),
            cwd: None,
            timeout: Duration::from_secs(20),
        };
        let started = std::time::Instant::now();
        let (parsed, _) = drive_codex(&program, false);
        assert!(parsed.issue.is_none(), "{:?}", parsed.issue);
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "the read waited {:?} for a server that never exits",
            started.elapsed()
        );
    }

    #[test]
    #[cfg(unix)]
    fn the_codex_state_machine_talks_to_a_local_process() {
        let program = Program {
            program: "python3".into(),
            args: vec![
                "-c".into(),
                r#"
import sys
sys.stdin.readline()
sys.stdout.write('{"id":1,"result":{}}\n')
sys.stdout.flush()
sys.stdin.readline()
sys.stdin.readline()
sys.stdout.write('{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":10,"windowDurationMins":300,"resetsAt":1767261600},"planType":"plus"}}}\n')
sys.stdout.flush()
"#
                .into(),
            ],
            env: Vec::new(),
            cwd: None,
            timeout: Duration::from_secs(5),
        };
        let (parsed, output) = drive_codex(&program, false);
        assert!(
            parsed.issue.is_none(),
            "{:?} {}",
            parsed.issue,
            output.stderr
        );
        assert!((parsed.windows[0].used - 0.10).abs() < 0.001);
    }

    #[test]
    fn start_counter_args_resolves_overrides_empty_and_builtins() {
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        for id in ["claude-code", "codex", "antigravity", "grok"] {
            let mut provider = config
                .providers
                .iter()
                .find(|item| item.id == id)
                .unwrap()
                .clone();
            // Provider files are copied to the user's folder once, so the shipped ones leave
            // the command out: a fix to the built-in one then reaches everybody.
            assert_eq!(provider.start_counter_args, None, "{id}");
            assert!(start_counter_args(&provider).is_some(), "{id} builtin");
            // Explicit empty list disables auto-start
            provider.start_counter_args = Some(Vec::new());
            assert_eq!(start_counter_args(&provider), None);
            // Custom override wins
            provider.start_counter_args = Some(vec!["custom".into(), "hi".into()]);
            assert_eq!(
                start_counter_args(&provider),
                Some(vec!["custom".into(), "hi".into()])
            );
        }
        // A generic command provider without startCounterArgs is unsupported
        let mut custom = config.providers[0].clone();
        custom.reader = "command".into();
        custom.start_counter_args = None;
        assert_eq!(start_counter_args(&custom), None);
    }

    #[test]
    fn a_failure_in_the_output_is_found_whatever_the_exit_code() {
        let claude = r#"{"is_error":true,"result":"You have hit your limit"}"#;
        assert_eq!(reported_error(claude).as_deref(), Some("You have hit your limit"));
        let codex = "{\"type\":\"turn.started\"}\n{\"type\":\"turn.failed\",\"error\":{\"message\":\"no quota\"}}";
        assert_eq!(reported_error(codex).as_deref(), Some("no quota"));
        assert_eq!(reported_error(r#"{"status":"ERROR"}"#).as_deref(), Some("the CLI reported an error"));
        assert_eq!(reported_error(r#"{"is_error":false,"result":"Hello"}"#), None);
        assert_eq!(reported_error("Hello"), None);
        assert_eq!(
            error_line("WARNING: old flag\nError: Not logged in").as_deref(),
            Some("Error: Not logged in")
        );
    }

    #[test]
    #[cfg(unix)]
    fn the_message_is_sent_from_an_empty_folder() {
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let mut provider = config.providers[0].clone();
        provider.command.as_mut().unwrap().program = "/bin/sh".into();
        provider.start_counter_args = Some(vec!["-c".into(), "pwd; ls -A".into()]);
        let report = start_counter(&provider);
        assert!(report.ok, "{report:?}");
        assert!(report.log.contains("ai-limits-counter-start\n\nstderr"), "{}", report.log);
    }

    #[test]
    fn start_counter_in_rejects_missing_or_relative_login_folder() {
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let codex = config.providers.iter().find(|item| item.id == "codex").unwrap();
        let missing = std::env::temp_dir().join("ai-limits-start-counter-no-folder");
        let folders = std::collections::BTreeMap::from([(
            "codex".to_string(),
            missing.display().to_string(),
        )]);
        let report = start_counter_in(codex, &folders);
        assert!(!report.ok);
        assert!(report.error.unwrap().contains("does not exist"));

        let relative = std::collections::BTreeMap::from([("codex".to_string(), "rel\\codex".to_string())]);
        let report = start_counter_in(codex, &relative);
        assert!(!report.ok);
        assert!(report.error.unwrap().contains("not a full path"));
    }

    #[test]
    #[cfg(windows)]
    fn start_counter_runs_hidden_and_passes_env_and_reports_failure() {
        let dir = std::env::temp_dir().join(format!("ai-limits-start-ok-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let mut agy = config
            .providers
            .iter()
            .find(|item| item.id == "antigravity")
            .unwrap()
            .clone();
        agy.command.as_mut().unwrap().program = "cmd.exe".into();
        agy.command.as_mut().unwrap().paths.clear();
        agy.start_counter_args = Some(vec![
            "/d".into(),
            "/c".into(),
            "echo".into(),
            "%AGY_CLI_DISABLE_AUTO_UPDATE%".into(),
        ]);
        let ok = start_counter(&agy);
        assert!(ok.ok, "{ok:?}");
        assert!(ok.log.contains("true"), "{}", ok.log);

        agy.start_counter_args = Some(vec!["/d".into(), "/c".into(), "echo boom 1>&2 & exit 2".into()]);
        let failed = start_counter(&agy);
        assert!(!failed.ok);
        let err = failed.error.unwrap();
        assert!(err.contains("exit 2") && err.contains("boom"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(unix)]
    fn start_counter_runs_hidden_and_reports_failure_unix() {
        let config = load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"));
        let mut agy = config
            .providers
            .iter()
            .find(|item| item.id == "antigravity")
            .unwrap()
            .clone();
        agy.command.as_mut().unwrap().program = "/bin/sh".into();
        agy.command.as_mut().unwrap().paths.clear();
        agy.start_counter_args = Some(vec!["-c".into(), "echo $AGY_CLI_DISABLE_AUTO_UPDATE".into()]);
        let ok = start_counter(&agy);
        assert!(ok.ok, "{ok:?}");
        assert!(ok.log.contains("true"), "{}", ok.log);

        agy.start_counter_args = Some(vec!["-c".into(), "echo boom >&2; exit 2".into()]);
        let failed = start_counter(&agy);
        assert!(!failed.ok);
        let err = failed.error.unwrap();
        assert!(err.contains("exit 2") && err.contains("boom"), "{err}");
    }
}
