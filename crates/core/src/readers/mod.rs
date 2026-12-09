//! Built-in CLI readers and the generic command reader.

mod parse;
mod path;
mod run;

use std::time::Duration;

use chrono::{DateTime, SecondsFormat, Utc};

use crate::model::{ProviderConfig, ProviderSnapshot};

use parse::{
    login_or_message, parse_antigravity, parse_claude, parse_mapped, CodexState, GrokState, Parsed,
};
use path::find_program;
use run::{converse, run_collect, Program};

pub struct ReadReport {
    pub snapshot: ProviderSnapshot,
    pub hold: bool,
    pub log: String,
}

pub fn read_provider(provider: &ProviderConfig, now: DateTime<Utc>) -> ReadReport {
    let windows = cfg!(windows);
    let path_env = std::env::var("PATH").unwrap_or_default();
    let pathext = std::env::var("PATHEXT").unwrap_or_else(|_| {
        if windows {
            ".COM;.EXE;.BAT;.CMD".into()
        } else {
            String::new()
        }
    });
    let command = provider.command.as_ref();
    let program_name = command
        .map(|item| item.program.as_str())
        .unwrap_or("missing");
    let extra = command.map(|item| item.paths.clone()).unwrap_or_default();
    let Some(found) = find_program(
        program_name,
        &extra,
        &path_env,
        &pathext,
        windows,
        |path| path.is_file(),
        |key| std::env::var(key).ok(),
    ) else {
        return report(
            provider,
            Parsed::issue("not-installed", None, false),
            "",
            now,
        );
    };
    let args = builtin_args(&provider.reader)
        .unwrap_or_else(|| command.map(|item| item.args.clone()).unwrap_or_default());
    let env = command
        .map(|item| {
            item.env
                .iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|text| (key.clone(), text.to_string()))
                })
                .collect()
        })
        .unwrap_or_default();
    let program = Program {
        program: found.display().to_string(),
        args,
        env,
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
    let log = format!("stdout:\n{}\nstderr:\n{}", output.stdout, output.stderr);
    report(provider, parsed, &log, now)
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
}
