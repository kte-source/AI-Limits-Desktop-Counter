//! Hidden child processes: see `spawn` for how nothing they start can show a window.

use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::spawn::{spawn, Proc, Spawned};

type Stdin = Option<Box<dyn Write + Send>>;

#[derive(Debug, Clone)]
pub struct Program {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub timeout: Duration,
}

#[derive(Debug, Clone)]
pub struct Output {
    pub stdout: String,
    pub stderr: String,
    pub code: Option<i32>,
    pub timed_out: bool,
    /// Set when the read could not be hidden as usual; goes to the log.
    pub note: Option<String>,
}

#[derive(Debug)]
pub enum Converse {
    Send(Vec<String>),
    Wait,
    Done,
}

pub fn run_collect(program: &Program, _windows: bool) -> Result<Output, String> {
    let mut spawned = start(program)?;
    drop(spawned.stdin.take());
    collect(program, spawned, None)
}

pub fn converse(
    program: &Program,
    _windows: bool,
    talk: &mut dyn FnMut(Option<&str>) -> Converse,
) -> Result<Output, String> {
    let mut spawned = start(program)?;
    let mut stdin = spawned.stdin.take();
    let send = |stdin: &mut Stdin, lines: &[String]| -> Result<(), String> {
        let Some(stdin) = stdin.as_mut() else {
            return Err("the process has no stdin".into());
        };
        for line in lines {
            stdin
                .write_all(line.as_bytes())
                .map_err(|err| err.to_string())?;
            stdin.write_all(b"\n").map_err(|err| err.to_string())?;
        }
        stdin.flush().map_err(|err| err.to_string())
    };
    match talk(None) {
        Converse::Send(lines) => send(&mut stdin, &lines)?,
        Converse::Done => drop(stdin.take()),
        Converse::Wait => {}
    }
    collect(program, spawned, Some((&mut stdin, talk)))
}

fn start(program: &Program) -> Result<Spawned, String> {
    spawn(&program.program, &program.args, &program.env)
}

fn collect(
    program: &Program,
    spawned: Spawned,
    mut talk: Option<(&mut Stdin, &mut dyn FnMut(Option<&str>) -> Converse)>,
) -> Result<Output, String> {
    let Spawned {
        stdout,
        stderr,
        mut child,
        note,
        ..
    } = spawned;
    let child = &mut child;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            match line {
                Ok(line) => {
                    if tx.send(line).is_err() {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
    });
    let err_buf = Arc::new(Mutex::new(String::new()));
    let err_for_thread = Arc::clone(&err_buf);
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        let mut sink = err_for_thread.lock().unwrap_or_else(|err| err.into_inner());
        for line in reader.lines().flatten() {
            sink.push_str(&line);
            sink.push('\n');
        }
    });

    let started = Instant::now();
    let mut out = String::new();
    let mut timed_out = false;
    let mut finished = false;
    while started.elapsed() < program.timeout && !finished {
        let left = program.timeout.saturating_sub(started.elapsed());
        let slice = left.min(Duration::from_millis(50));
        match rx.recv_timeout(slice) {
            Ok(line) => {
                out.push_str(&line);
                out.push('\n');
                if let Some((stdin, talk)) = talk.as_mut() {
                    match talk(Some(&line)) {
                        Converse::Send(lines) => {
                            if let Some(stdin) = stdin.as_mut() {
                                for line in &lines {
                                    let _ = stdin.write_all(line.as_bytes());
                                    let _ = stdin.write_all(b"\n");
                                }
                                let _ = stdin.flush();
                            }
                        }
                        Converse::Done => finished = true,
                        Converse::Wait => {}
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if let Some(code) = child.try_wait()? {
                    let stderr = locked(&err_buf);
                    return Ok(Output {
                        stdout: cap(&out),
                        stderr: cap(&stderr),
                        code,
                        timed_out: false,
                        note,
                    });
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if started.elapsed() >= program.timeout && !finished {
        timed_out = true;
    }
    if finished || timed_out {
        // A JSON-RPC server (`codex app-server`, `grok agent stdio`) keeps running while its
        // stdin is open: close it, give the process a moment to leave, then stop it. Waiting
        // for it to exit on its own would hang every later read.
        if let Some((stdin, _)) = talk.as_mut() {
            drop(stdin.take());
        }
        stop(child, Duration::from_millis(if timed_out { 0 } else { 1500 }));
    }
    let code = child.wait()?;
    let stderr = locked(&err_buf);
    Ok(Output {
        stdout: cap(&out),
        stderr: cap(&stderr),
        code,
        timed_out,
        note,
    })
}

/// Waits up to `grace` for the process to exit, then kills it (with its children on
/// Windows, where a `.cmd` shim leaves the real CLI running under `cmd.exe`).
fn stop(child: &mut Proc, grace: Duration) {
    let until = Instant::now() + grace;
    while Instant::now() < until {
        if let Ok(Some(_)) = child.try_wait() {
            return;
        }
        thread::sleep(Duration::from_millis(25));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .creation_flags(crate::command::CREATE_NO_WINDOW)
            .status();
    }
    child.kill();
}

fn locked(buf: &Mutex<String>) -> String {
    buf.lock().unwrap_or_else(|err| err.into_inner()).clone()
}

fn cap(text: &str) -> String {
    const LIMIT: usize = 64 * 1024;
    if text.len() <= LIMIT {
        text.to_string()
    } else {
        format!("{}\n… truncated", &text[..LIMIT])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_short_command_returns_its_stdout() {
        let output = run_collect(
            &Program {
                program: "/bin/echo".into(),
                args: vec!["hello-limits".into()],
                env: Vec::new(),
                timeout: Duration::from_secs(2),
            },
            false,
        )
        .unwrap();
        assert_eq!(output.stdout.trim(), "hello-limits");
        assert!(!output.timed_out);
    }

    #[test]
    #[cfg(unix)]
    fn a_command_that_overruns_is_a_timeout() {
        let output = run_collect(
            &Program {
                program: "/bin/sleep".into(),
                args: vec!["5".into()],
                env: Vec::new(),
                timeout: Duration::from_millis(200),
            },
            false,
        )
        .unwrap();
        assert!(output.timed_out);
    }
}
