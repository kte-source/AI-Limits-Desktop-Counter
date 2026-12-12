//! How a child process is started. Windows console shims must not flash a window.

/// `CREATE_NO_WINDOW`. Applied on Windows when the process is spawned.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// `CREATE_NEW_CONSOLE`. A setup step (install, log in) runs in its own visible window.
pub const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

/// The raw argument string for `cmd.exe` that opens a console which runs one command and
/// stays open (`/k`), so the user can read the result, answer prompts and finish a login.
///
/// `/s` strips the outer pair of quotes, so quoted words inside keep their meaning and a
/// `|` inside quotes is not a pipe. Characters `cmd` would still expand or that break the
/// quoting (`"`, `%`, `!`, control characters) are refused rather than escaped.
pub fn terminal_line(title: &str, program: &str, args: &[String]) -> Result<String, String> {
    if program.trim().is_empty() {
        return Err("no program to run".into());
    }
    for part in std::iter::once(program).chain(args.iter().map(String::as_str)) {
        if part.chars().any(|c| matches!(c, '"' | '%' | '!') || c.is_control()) {
            return Err(format!("unsupported character in '{part}'"));
        }
    }
    let safe_title: String = title
        .chars()
        .map(|c| if c.is_alphanumeric() || matches!(c, ' ' | '-' | '.') { c } else { ' ' })
        .collect();
    let mut inner = quote_cmd_arg(program);
    for arg in args {
        inner.push(' ');
        inner.push_str(&quote_cmd_arg(arg));
    }
    Ok(format!("/d /s /k \"title {} & {inner}\"", safe_title.trim()))
}

pub fn quote_cmd_arg(value: &str) -> String {
    if value.is_empty() {
        return "\"\"".to_string();
    }
    if !value.chars().any(|c| matches!(c, ' ' | '"' | '\t' | '&' | '|' | '<' | '>' | '^')) {
        return value.to_string();
    }
    let mut out = String::from("\"");
    for c in value.chars() {
        if c == '"' {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// One argument quoted the way Windows programs split their command line (the rules the
/// Microsoft C runtime and Rust's standard library use).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn quote_windows_arg(value: &str) -> String {
    if !value.is_empty() && !value.chars().any(|c| matches!(c, ' ' | '\t' | '\n' | '\x0b' | '"')) {
        return value.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for c in value.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
    out
}

/// When `windows` is set, `.cmd` and `.bat` shims run through `cmd.exe /d /s /c`.
pub fn prepare_command(program: &str, args: &[String], windows: bool) -> (String, Vec<String>) {
    let lower = program.to_ascii_lowercase();
    let shim = windows && (lower.ends_with(".cmd") || lower.ends_with(".bat"));
    if !shim {
        return (program.to_string(), args.to_vec());
    }
    let mut inner = quote_cmd_arg(program);
    for arg in args {
        inner.push(' ');
        inner.push_str(&quote_cmd_arg(arg));
    }
    // `/S` strips one surrounding pair of quotes from the command string.
    let wrapped = format!("\"{inner}\"");
    (
        "cmd.exe".to_string(),
        vec!["/d".to_string(), "/s".to_string(), "/c".to_string(), wrapped],
    )
}

/// A `std::process::Command` for `program` and `args`, hidden on Windows.
///
/// A `.cmd` or `.bat` shim (npm installs `codex.cmd`, Antigravity ships `agy.cmd`) runs
/// through `cmd.exe /d /s /c "<line>"`. The line is passed raw: the standard argument
/// quoting would turn its quotes into `\"`, which `cmd.exe` does not understand, and the
/// shim would never start.
pub fn build_command(program: &str, args: &[String]) -> std::process::Command {
    let windows = cfg!(windows);
    let (bin, prepared) = prepare_command(program, args, windows);
    let mut command = std::process::Command::new(&bin);
    let shim = windows && bin == "cmd.exe" && bin != program;
    if shim {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.raw_arg(prepared.join(" "));
        }
    } else {
        command.args(&prepared);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_arguments_are_quoted_like_the_c_runtime_reads_them() {
        assert_eq!(quote_windows_arg("plain"), "plain");
        assert_eq!(quote_windows_arg(""), "\"\"");
        assert_eq!(quote_windows_arg(r"C:\Program Files\x.exe"), r#""C:\Program Files\x.exe""#);
        assert_eq!(quote_windows_arg(r#"say "hi""#), r#""say \"hi\"""#);
        assert_eq!(quote_windows_arg(r"ends\"), r"ends\");
        assert_eq!(quote_windows_arg(r"a b\"), r#""a b\\""#);
        assert_eq!(quote_windows_arg(r#"a\"b"#), r#""a\\\"b""#);
    }

    #[test]
    fn create_no_window_flag_is_the_windows_value() {
        assert_eq!(CREATE_NO_WINDOW, 0x08000000);
    }

    #[test]
    fn cmd_shims_are_wrapped_only_on_windows() {
        let args = vec!["-p".to_string(), "/usage".to_string()];
        let (program, wrapped) = prepare_command(r"C:\Tools\claude.cmd", &args, true);
        assert_eq!(program, "cmd.exe");
        assert_eq!(&wrapped[..3], &["/d".to_string(), "/s".to_string(), "/c".to_string()]);
        assert!(wrapped[3].contains(r"C:\Tools\claude.cmd"));
        assert!(wrapped[3].contains("/usage"));
        let (plain, same) = prepare_command("claude", &args, false);
        assert_eq!(plain, "claude");
        assert_eq!(same, args);
    }

    #[test]
    fn a_terminal_line_quotes_words_with_spaces_and_pipes() {
        let args: Vec<String> = ["-NoProfile", "-Command", "irm https://example.com/install.ps1 | iex"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let line = terminal_line("Install Example", "powershell", &args).unwrap();
        assert_eq!(
            line,
            r#"/d /s /k "title Install Example & powershell -NoProfile -Command "irm https://example.com/install.ps1 | iex"""#
        );
    }

    #[test]
    fn a_terminal_line_quotes_a_program_path_with_spaces() {
        let line = terminal_line("Log in", r"C:\Program Files\cli\my cli.exe", &["login".into()]).unwrap();
        assert!(line.contains(r#"& "C:\Program Files\cli\my cli.exe" login""#), "{line}");
    }

    #[test]
    fn a_terminal_line_refuses_characters_cmd_would_expand() {
        assert!(terminal_line("x", "winget", &["%PATH%".into()]).is_err());
        assert!(terminal_line("x", "winget", &["a\"b".into()]).is_err());
        assert!(terminal_line("x", "winget", &["boom!".into()]).is_err());
        assert!(terminal_line("x", "", &[]).is_err());
    }

    #[test]
    fn a_terminal_title_cannot_inject_commands() {
        let line = terminal_line("A & del x | y", "agy", &[]).unwrap();
        assert!(line.starts_with(r#"/d /s /k "title A   del x   y & agy""#), "{line}");
    }

    #[test]
    fn a_shim_line_keeps_plain_quotes_for_cmd() {
        let args = vec!["app-server".to_string()];
        let (_, wrapped) = prepare_command(r"C:\Users\me\AppData\Roaming\npm\codex.cmd", &args, true);
        assert_eq!(
            wrapped.join(" "),
            r#"/d /s /c "C:\Users\me\AppData\Roaming\npm\codex.cmd app-server""#
        );
        assert!(!wrapped.join(" ").contains(r#"\""#));
    }

    #[test]
    fn spaces_in_a_shim_path_are_quoted() {
        let (_, wrapped) = prepare_command(r"C:\Program Files\claude.cmd", &[], true);
        assert!(wrapped[3].contains(r#""C:\Program Files\claude.cmd""#));
    }
}
