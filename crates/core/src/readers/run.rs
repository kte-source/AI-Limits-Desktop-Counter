//! Hidden child processes: see `spawn` for how nothing they start can show a window.

use std::io::{BufRead, BufReader, Write};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use super::spawn::{spawn, Proc, Spawned};

/// How long to wait for the rest of the output once the CLI itself has exited. A helper it
/// started (an updater, a daemon) may keep stdout or stderr open much longer than that.
const DRAIN: Duration = Duration::from_millis(500);

type Stdin = Option<Box<dyn Write + Send>>;

#[derive(Debug, Clone)]
pub struct Program {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Working folder; `None` keeps the app's own.
    pub cwd: Option<std::path::PathBuf>,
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
    spawn(
        &program.program,
        &program.args,
        &program.env,
        program.cwd.as_deref(),
    )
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
    // Dropped when stderr ends, which tells `stderr_text` that nothing more will come.
    let (err_open, err_done) = std::sync::mpsc::channel::<()>();
    thread::spawn(move || {
        let _open = err_open;
        let reader = BufReader::new(stderr);
        for line in reader.lines().flatten() {
            // Locked per line: whoever reads the text must not wait for the end of stderr.
            let mut sink = err_for_thread.lock().unwrap_or_else(|err| err.into_inner());
            sink.push_str(&line);
            sink.push('\n');
        }
    });
    let stderr_text = || {
        let _ = err_done.recv_timeout(DRAIN);
        locked(&err_buf)
    };

    let started = Instant::now();
    let mut out = String::new();
    let mut timed_out = false;
    let mut finished = false;
    let mut exited: Option<(Option<i32>, Instant)> = None;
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
                match exited {
                    Some((_, at)) if at.elapsed() >= DRAIN => break,
                    Some(_) => {}
                    None => exited = child.try_wait()?.map(|code| (code, Instant::now())),
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                // stdout is closed; the process gets the rest of its time to exit.
                match child.try_wait()? {
                    Some(code) => {
                        exited = Some((code, Instant::now()));
                        break;
                    }
                    None => thread::sleep(slice.min(Duration::from_millis(25))),
                }
            }
        }
    }
    if exited.is_none() && !finished {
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
    let code = match exited {
        Some((code, _)) => code,
        None => child.wait()?,
    };
    let stderr = stderr_text();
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
        // Cut between characters: a slice inside one would panic.
        let mut end = LIMIT;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        format!("{}\n… truncated", &text[..end])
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
                cwd: None,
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
                cwd: None,
                timeout: Duration::from_millis(200),
            },
            false,
        )
        .unwrap();
        assert!(output.timed_out);
    }

    #[cfg(unix)]
    fn shell(script: &str, timeout: Duration) -> Program {
        Program {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: Vec::new(),
            cwd: None,
            timeout,
        }
    }

    #[test]
    #[cfg(unix)]
    fn a_helper_that_keeps_the_output_open_does_not_hold_the_read() {
        for keeps in [">/dev/null", "2>/dev/null", ""] {
            let started = Instant::now();
            let script = format!("echo oops >&2; sleep 8 {keeps} & echo hi");
            let output = run_collect(&shell(&script, Duration::from_secs(6)), false).unwrap();
            assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
            assert_eq!(output.stdout.trim(), "hi");
            assert_eq!(output.stderr.trim(), "oops");
            assert_eq!(output.code, Some(0));
            assert!(!output.timed_out);
        }
    }

    #[test]
    #[cfg(windows)]
    fn a_helper_that_keeps_stderr_open_does_not_hold_the_read() {
        let started = Instant::now();
        let output = run_collect(
            &Program {
                program: "cmd.exe".into(),
                args: vec![
                    "/d".into(),
                    "/c".into(),
                    "echo hi& start /b ping -n 20 127.0.0.1 >nul".into(),
                ],
                env: Vec::new(),
                cwd: None,
                timeout: Duration::from_secs(12),
            },
            true,
        )
        .unwrap();
        assert!(started.elapsed() < Duration::from_secs(10), "{:?}", started.elapsed());
        assert_eq!(output.stdout.trim(), "hi");
        assert!(!output.timed_out);
    }

    #[test]
    #[cfg(unix)]
    fn a_process_that_closes_its_output_still_times_out() {
        let started = Instant::now();
        let script = "echo hi; exec >/dev/null 2>&1; sleep 8";
        let output = run_collect(&shell(script, Duration::from_millis(500)), false).unwrap();
        assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
        assert_eq!(output.stdout.trim(), "hi");
        assert!(output.timed_out);
    }

    #[test]
    fn long_output_is_cut_between_characters() {
        let text = format!("a{}", "ż".repeat(40_000));
        let cut = cap(&text);
        assert!(cut.ends_with("… truncated"));
        assert!(cut.len() < text.len());
        assert_eq!(cap("short ż"), "short ż");
    }
}
