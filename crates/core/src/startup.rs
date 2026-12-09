//! The command line stored for "start with Windows". The registry write is in the shell.

/// Quote an executable path the way the Run key expects it.
pub fn startup_command(exe: &str) -> String {
    if exe.chars().any(|c| c.is_whitespace()) {
        format!("\"{exe}\"")
    } else {
        exe.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_spaces_is_quoted() {
        assert_eq!(
            startup_command(
                r"C:\Program Files\AI Limits Desktop Counter\ai-limits-desktop-counter.exe"
            ),
            r#""C:\Program Files\AI Limits Desktop Counter\ai-limits-desktop-counter.exe""#
        );
    }

    #[test]
    fn a_path_without_spaces_stays_plain() {
        assert_eq!(
            startup_command(r"C:\Tools\ai-limits-desktop-counter.exe"),
            r"C:\Tools\ai-limits-desktop-counter.exe"
        );
    }
}
