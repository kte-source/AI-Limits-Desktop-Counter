//! Starting a reader's process so that nothing it starts can show a window.
//!
//! `CREATE_NO_WINDOW` hides the CLI's own console, but a CLI may start helpers of its own
//! with a new console (an updater, a background daemon, PowerShell), and those flash on
//! screen for a moment at every refresh. On Windows a read therefore runs on a desktop of
//! its own that is never shown: every window a process there creates, its descendants'
//! included, stays invisible. If that desktop cannot be created, the read runs on the
//! normal desktop as before and the reason goes to the log (`Spawned::note`).

use std::io::{Read, Write};

pub struct Spawned {
    pub stdin: Option<Box<dyn Write + Send>>,
    pub stdout: Box<dyn Read + Send>,
    pub stderr: Box<dyn Read + Send>,
    pub child: Proc,
    pub note: Option<String>,
}

#[cfg(not(windows))]
pub fn spawn(program: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>) -> Result<Spawned, String> {
    use std::process::Stdio;
    let mut command = crate::command::build_command(program, args);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in env {
        command.env(key, value);
    }
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = command.spawn().map_err(|err| err.to_string())?;
    let stdin = child
        .stdin
        .take()
        .map(|pipe| Box::new(pipe) as Box<dyn Write + Send>);
    let stdout = Box::new(child.stdout.take().ok_or("the process has no stdout")?);
    let stderr = Box::new(child.stderr.take().ok_or("the process has no stderr")?);
    Ok(Spawned {
        stdin,
        stdout,
        stderr,
        child: Proc(child),
        note: None,
    })
}

#[cfg(not(windows))]
pub struct Proc(std::process::Child);

#[cfg(not(windows))]
impl Proc {
    #[allow(dead_code)]
    pub fn id(&self) -> u32 {
        self.0.id()
    }

    /// `Some(code)` once the process has exited.
    pub fn try_wait(&mut self) -> Result<Option<Option<i32>>, String> {
        self.0
            .try_wait()
            .map(|status| status.map(|status| status.code()))
            .map_err(|err| err.to_string())
    }

    pub fn wait(&mut self) -> Result<Option<i32>, String> {
        self.0
            .wait()
            .map(|status| status.code())
            .map_err(|err| err.to_string())
    }

    pub fn kill(&mut self) {
        let _ = self.0.kill();
    }
}

#[cfg(windows)]
pub use win::{spawn, Proc};

#[cfg(windows)]
mod win {
    use std::ffi::{OsStr, OsString};
    use std::fs::File;
    use std::io::{Read, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{null, null_mut};
    use std::sync::{Mutex, OnceLock};

    use windows_sys::Win32::Foundation::{
        GetLastError, SetHandleInformation, GENERIC_ALL, HANDLE, HANDLE_FLAG_INHERIT, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
    use windows_sys::Win32::System::Pipes::CreatePipe;
    use windows_sys::Win32::System::StationsAndDesktops::CreateDesktopW;
    use windows_sys::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, GetExitCodeProcess,
        InitializeProcThreadAttributeList, TerminateProcess, UpdateProcThreadAttribute,
        WaitForSingleObject, INFINITE, PROCESS_INFORMATION, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
        STARTUPINFOEXW,
    };

    use super::Spawned;
    use crate::command::{prepare_command, quote_windows_arg, CREATE_NO_WINDOW};

    const DESKTOP: &str = "AiLimitsHiddenReads";
    const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;

    /// Our pipe ends are inheritable only between `CreatePipe` and `CreateProcessW`;
    /// reads that start at the same time must not pick up each other's ends.
    static SPAWNING: Mutex<()> = Mutex::new(());

    fn wide(text: &OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn last_error(what: &str) -> String {
        format!("{what} failed (Windows error {})", unsafe {
            GetLastError()
        })
    }

    /// The hidden desktop's name, created once and kept open while the app runs.
    fn hidden_desktop() -> Result<Vec<u16>, String> {
        static MADE: OnceLock<Result<(), String>> = OnceLock::new();
        let made = MADE.get_or_init(|| {
            let name = wide(OsStr::new(DESKTOP));
            // Opens the desktop if another copy of the app already created it. The handle
            // is never closed: the desktop must outlive every read.
            let handle =
                unsafe { CreateDesktopW(name.as_ptr(), null(), null(), 0, GENERIC_ALL, null()) };
            if handle.is_null() {
                Err(last_error("creating the hidden desktop"))
            } else {
                Ok(())
            }
        });
        // A name without a window station means the process's own one, where
        // `CreateDesktopW` made it (`WinSta0` for a signed-in user).
        made.clone().map(|_| wide(OsStr::new(DESKTOP)))
    }

    fn pipe(sa: &SECURITY_ATTRIBUTES) -> Result<(OwnedHandle, OwnedHandle), String> {
        let mut read: HANDLE = null_mut();
        let mut write: HANDLE = null_mut();
        if unsafe { CreatePipe(&mut read, &mut write, sa, 0) } == 0 {
            return Err(last_error("CreatePipe"));
        }
        Ok(unsafe {
            (
                OwnedHandle::from_raw_handle(read),
                OwnedHandle::from_raw_handle(write),
            )
        })
    }

    fn keep_private(handle: &OwnedHandle) -> Result<(), String> {
        if unsafe { SetHandleInformation(handle.as_raw_handle() as HANDLE, HANDLE_FLAG_INHERIT, 0) }
            == 0
        {
            return Err(last_error("SetHandleInformation"));
        }
        Ok(())
    }

    /// The parent's environment with `overrides` applied (names compared without case),
    /// as a Unicode environment block.
    fn environment(overrides: &[(String, String)]) -> Vec<u16> {
        let mut vars: Vec<(OsString, OsString)> = std::env::vars_os()
            .filter(|(key, _)| {
                let key = key.to_string_lossy();
                !overrides.iter().any(|(name, _)| name.eq_ignore_ascii_case(&key))
            })
            .collect();
        vars.extend(overrides.iter().map(|(key, value)| (key.into(), value.into())));
        vars.sort_by_key(|(key, _)| key.to_string_lossy().to_uppercase());
        let mut block = Vec::new();
        for (key, value) in vars {
            block.extend(key.encode_wide());
            block.push(u16::from(b'='));
            block.extend(value.encode_wide());
            block.push(0);
        }
        block.push(0);
        block
    }

    pub fn spawn(program: &str, args: &[String], env: &[(String, String)], cwd: Option<&std::path::Path>) -> Result<Spawned, String> {
        let (bin, prepared) = prepare_command(program, args, true);
        let line = if bin == "cmd.exe" && bin != program {
            // The `.cmd` shim line goes raw, as in `build_command`.
            format!("cmd.exe {}", prepared.join(" "))
        } else {
            std::iter::once(quote_windows_arg(&bin))
                .chain(prepared.iter().map(|arg| quote_windows_arg(arg)))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let environment = environment(env);
        let hidden = hidden_desktop().and_then(|mut desktop| {
            create(&line, &environment, cwd, Some(&mut desktop))
                .map_err(|err| format!("starting it on the hidden desktop failed: {err}"))
        });
        match hidden {
            Ok(spawned) => Ok(spawned),
            Err(reason) => {
                let mut spawned = create(&line, &environment, cwd, None)?;
                spawned.note = Some(format!("{reason}; the read ran on the normal desktop"));
                Ok(spawned)
            }
        }
    }

    fn create(line: &str, environment: &[u16], cwd: Option<&std::path::Path>, desktop: Option<&mut Vec<u16>>) -> Result<Spawned, String> {
        let mut command_line = wide(OsStr::new(line));
        let mut environment = environment.to_vec();
        let cwd = cwd.map(|path| wide(path.as_os_str()));
        let _guard = SPAWNING.lock().unwrap_or_else(|err| err.into_inner());
        let sa = SECURITY_ATTRIBUTES {
            nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: null_mut(),
            bInheritHandle: 1,
        };
        let (in_read, in_write) = pipe(&sa)?;
        let (out_read, out_write) = pipe(&sa)?;
        let (err_read, err_write) = pipe(&sa)?;
        keep_private(&in_write)?;
        keep_private(&out_read)?;
        keep_private(&err_read)?;

        // Only these three handles reach the child, whatever else is inheritable.
        let inherit: [HANDLE; 3] = [
            in_read.as_raw_handle() as HANDLE,
            out_write.as_raw_handle() as HANDLE,
            err_write.as_raw_handle() as HANDLE,
        ];
        let mut size = 0usize;
        unsafe { InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut size) };
        let mut list = vec![0u8; size.max(64)];
        let list_ptr = list.as_mut_ptr().cast();
        if unsafe { InitializeProcThreadAttributeList(list_ptr, 1, 0, &mut size) } == 0 {
            return Err(last_error("InitializeProcThreadAttributeList"));
        }
        let updated = unsafe {
            UpdateProcThreadAttribute(
                list_ptr,
                0,
                PROC_THREAD_ATTRIBUTE_HANDLE_LIST as usize,
                inherit.as_ptr().cast(),
                std::mem::size_of_val(&inherit),
                null_mut(),
                null(),
            )
        };
        if updated == 0 {
            let err = last_error("UpdateProcThreadAttribute");
            unsafe { DeleteProcThreadAttributeList(list_ptr) };
            return Err(err);
        }

        let mut info: STARTUPINFOEXW = unsafe { std::mem::zeroed() };
        info.StartupInfo.cb = std::mem::size_of::<STARTUPINFOEXW>() as u32;
        info.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        info.StartupInfo.hStdInput = inherit[0];
        info.StartupInfo.hStdOutput = inherit[1];
        info.StartupInfo.hStdError = inherit[2];
        info.StartupInfo.lpDesktop = desktop.map_or(null_mut(), |name| name.as_mut_ptr());
        info.lpAttributeList = list_ptr;

        let mut process: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };
        let created = unsafe {
            CreateProcessW(
                null(),
                command_line.as_mut_ptr(),
                null(),
                null(),
                1,
                CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                environment.as_mut_ptr().cast(),
                cwd.as_ref().map_or(null(), |path| path.as_ptr()),
                &info.StartupInfo,
                &mut process,
            )
        };
        let created_err = (created == 0).then(std::io::Error::last_os_error);
        unsafe { DeleteProcThreadAttributeList(list_ptr) };
        // The child holds its own copies now; ours must close or the pipes never end.
        drop((in_read, out_write, err_write));
        drop(_guard);
        if let Some(err) = created_err {
            return Err(err.to_string());
        }
        unsafe { drop(OwnedHandle::from_raw_handle(process.hThread as _)) };
        Ok(Spawned {
            stdin: Some(Box::new(File::from(in_write)) as Box<dyn Write + Send>),
            stdout: Box::new(File::from(out_read)) as Box<dyn Read + Send>,
            stderr: Box::new(File::from(err_read)) as Box<dyn Read + Send>,
            child: Proc {
                handle: unsafe { OwnedHandle::from_raw_handle(process.hProcess as _) },
                pid: process.dwProcessId,
            },
            note: None,
        })
    }

    pub struct Proc {
        handle: OwnedHandle,
        pid: u32,
    }

    impl Proc {
        pub fn id(&self) -> u32 {
            self.pid
        }

        fn wait_for(&mut self, millis: u32) -> Result<Option<Option<i32>>, String> {
            let handle = self.handle.as_raw_handle() as HANDLE;
            if unsafe { WaitForSingleObject(handle, millis) } != WAIT_OBJECT_0 {
                return Ok(None);
            }
            let mut code = 0u32;
            if unsafe { GetExitCodeProcess(handle, &mut code) } == 0 {
                return Err(last_error("GetExitCodeProcess"));
            }
            Ok(Some(Some(code as i32)))
        }

        /// `Some(code)` once the process has exited.
        pub fn try_wait(&mut self) -> Result<Option<Option<i32>>, String> {
            self.wait_for(0)
        }

        pub fn wait(&mut self) -> Result<Option<i32>, String> {
            match self.wait_for(INFINITE)? {
                Some(code) => Ok(code),
                None => Err(last_error("WaitForSingleObject")),
            }
        }

        pub fn kill(&mut self) {
            unsafe { TerminateProcess(self.handle.as_raw_handle() as HANDLE, 1) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        program: &str,
        args: &[&str],
        env: &[(String, String)],
    ) -> (String, Option<i32>, Option<String>) {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
        let mut spawned = spawn(program, &args, env, None).unwrap();
        drop(spawned.stdin.take());
        let mut out = String::new();
        spawned.stdout.read_to_string(&mut out).unwrap();
        let code = spawned.child.wait().unwrap();
        (out, code, spawned.note)
    }

    #[test]
    #[cfg(windows)]
    fn a_hidden_read_returns_output_exit_code_and_environment() {
        let env = vec![("AI_LIMITS_TEST_VALUE".to_string(), "hidden-ok".to_string())];
        let (out, code, note) = run(
            "cmd.exe",
            &["/d", "/c", "echo", "%AI_LIMITS_TEST_VALUE%&exit", "3"],
            &env,
        );
        assert_eq!(note, None, "the hidden desktop should be available");
        assert!(out.contains("hidden-ok"), "{out}");
        assert_eq!(code, Some(3));
    }

    #[test]
    #[cfg(windows)]
    fn a_cmd_shim_runs_on_the_hidden_desktop() {
        let dir = std::env::temp_dir().join(format!("ai-limits-shim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let shim = dir.join("fake cli.cmd");
        std::fs::write(&shim, "@echo off\r\necho shim:%1\r\n").unwrap();
        let (out, code, _) = run(&shim.display().to_string(), &["--version"], &[]);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(out.contains("shim:--version"), "{out}");
        assert_eq!(code, Some(0));
    }

    #[test]
    #[cfg(windows)]
    fn stdin_reaches_the_child() {
        let mut spawned = spawn("findstr", &["x".to_string()], &[], None).unwrap();
        let mut stdin = spawned.stdin.take().unwrap();
        stdin.write_all(b"axb\r\nnope\r\n").unwrap();
        drop(stdin);
        let mut out = String::new();
        spawned.stdout.read_to_string(&mut out).unwrap();
        assert_eq!(out.trim(), "axb");
        assert_eq!(spawned.child.wait().unwrap(), Some(0));
    }

    #[test]
    #[cfg(unix)]
    fn a_process_returns_output_and_exit_code() {
        let env = vec![("AI_LIMITS_TEST_VALUE".to_string(), "plain-ok".to_string())];
        let (out, code, note) = run(
            "/bin/sh",
            &["-c", "echo $AI_LIMITS_TEST_VALUE; exit 3"],
            &env,
        );
        assert_eq!(out.trim(), "plain-ok");
        assert_eq!(code, Some(3));
        assert_eq!(note, None);
    }
}
