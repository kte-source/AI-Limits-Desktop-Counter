//! How a child process is started. Windows console shims must not flash a window.

/// `CREATE_NO_WINDOW`. Applied on Windows when the process is spawned.
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn spaces_in_a_shim_path_are_quoted() {
        let (_, wrapped) = prepare_command(r"C:\Program Files\claude.cmd", &[], true);
        assert!(wrapped[3].contains(r#""C:\Program Files\claude.cmd""#));
    }
}
