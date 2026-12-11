//! Find a CLI without spawning `where` (that flashes a console window).

use std::path::{Path, PathBuf};

pub fn find_program(
    program: &str,
    extra: &[String],
    path_env: &str,
    pathext: &str,
    windows: bool,
    exists: impl Fn(&Path) -> bool,
    env_var: impl Fn(&str) -> Option<String>,
) -> Option<PathBuf> {
    let names = candidate_names(program, pathext, windows);
    // Same order as AgenticOS: the bare command on PATH first, then the provider's paths.
    // On Windows a real executable (`.exe`, `.com`) anywhere on PATH wins over a `.cmd`
    // shim: AgenticOS spawns the bare name, which only ever starts an executable, and a
    // same-named npm shim can be a different tool (an old `grok.cmd` has no billing call).
    let expanded_program = expand(program, &env_var);
    if expanded_program.contains('\\') || expanded_program.contains('/') {
        for name in candidate_names(&expanded_program, pathext, windows) {
            let path = PathBuf::from(&name);
            if exists(&path) {
                return Some(path);
            }
        }
        return None;
    }
    let dirs: Vec<&str> = path_env
        .split(if windows { ';' } else { ':' })
        .filter(|dir| !dir.is_empty())
        .collect();
    if windows {
        let binaries: Vec<String> = names
            .iter()
            .filter(|name| {
                let lower = name.to_ascii_lowercase();
                lower.ends_with(".exe") || lower.ends_with(".com")
            })
            .cloned()
            .collect();
        for dir in &dirs {
            if let Some(found) = look_in(Path::new(dir), &binaries, &exists) {
                return Some(found);
            }
        }
    }
    for dir in &dirs {
        if let Some(found) = look_in(Path::new(dir), &names, &exists) {
            return Some(found);
        }
    }
    let mut expanded_extra: Vec<String> = extra.iter().map(|entry| expand(entry, &env_var)).collect();
    // Named shims go after named executables, for the same reason as on PATH.
    expanded_extra.sort_by_key(|entry| {
        let lower = entry.to_ascii_lowercase();
        lower.ends_with(".cmd") || lower.ends_with(".bat")
    });
    for dir in &expanded_extra {
        // An entry may name the program file itself (`%USERPROFILE%\.local\bin\claude.exe`).
        let as_file = Path::new(dir);
        if as_file.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| stem.eq_ignore_ascii_case(program))
            && exists(as_file)
        {
            return Some(as_file.to_path_buf());
        }
        if let Some(found) = look_in(Path::new(dir), &names, &exists) {
            return Some(found);
        }
    }
    None
}

fn look_in(dir: &Path, names: &[String], exists: &impl Fn(&Path) -> bool) -> Option<PathBuf> {
    for name in names {
        let path = dir.join(name);
        if exists(&path) {
            return Some(path);
        }
    }
    None
}

fn candidate_names(program: &str, pathext: &str, windows: bool) -> Vec<String> {
    if !windows {
        return vec![program.to_string()];
    }
    let has_ext = Path::new(program).extension().is_some();
    if has_ext {
        return vec![program.to_string()];
    }
    // Never the bare name on Windows: npm puts an extensionless shell script (`codex`)
    // next to `codex.cmd`, and starting it fails with "not a valid Win32 application".
    let mut names = Vec::new();
    for ext in pathext.split(';') {
        let ext = ext.trim().trim_start_matches('.');
        if ext.is_empty() {
            continue;
        }
        names.push(format!("{program}.{ext}"));
    }
    names
}

pub fn expand_vars(input: &str, env_var: &impl Fn(&str) -> Option<String>) -> String {
    expand(input, env_var)
}

fn expand(input: &str, env_var: &impl Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '%' {
            if let Some(end) = chars[i + 1..].iter().position(|c| *c == '%') {
                let key: String = chars[i + 1..i + 1 + end].iter().collect();
                if let Some(value) = env_var(&key) {
                    out.push_str(&value);
                    i += end + 2;
                    continue;
                }
            }
        }
        if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
            if let Some(end) = chars[i + 2..].iter().position(|c| *c == '}') {
                let key: String = chars[i + 2..i + 2 + end].iter().collect();
                if let Some(value) = env_var(&key) {
                    out.push_str(&value);
                    i += end + 3;
                    continue;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn an_extra_path_and_pathext_find_a_cmd_shim() {
        let dir = PathBuf::from("tools");
        let file = dir.join("claude.CMD");
        let present = HashSet::from([file.clone()]);
        let found = find_program(
            "claude",
            &[dir.display().to_string()],
            "",
            ".COM;.EXE;.BAT;.CMD",
            true,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(file));
    }

    #[test]
    fn a_percent_variable_is_expanded_before_the_lookup() {
        let file = Path::new("home")
            .join(".local")
            .join("bin")
            .join("claude.EXE");
        let present = HashSet::from([file.clone()]);
        let sep = std::path::MAIN_SEPARATOR;
        let template = format!("%USERPROFILE%{sep}.local{sep}bin");
        let found = find_program(
            "claude",
            &[template],
            "",
            ".EXE",
            true,
            |path| present.contains(path),
            |key| (key == "USERPROFILE").then(|| "home".to_string()),
        );
        assert_eq!(found, Some(file));
    }

    #[test]
    fn an_extra_path_may_name_the_program_file() {
        let file = Path::new("home").join(".local").join("bin").join("claude.exe");
        let present = HashSet::from([file.clone()]);
        let found = find_program(
            "claude",
            &[file.display().to_string()],
            "",
            ".EXE",
            true,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(file));
    }

    #[test]
    fn path_entries_are_scanned_when_the_extra_paths_miss() {
        let present = HashSet::from([PathBuf::from("/opt/bin/agy")]);
        let found = find_program(
            "agy",
            &[],
            "/usr/bin:/opt/bin",
            "",
            false,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(PathBuf::from("/opt/bin/agy")));
    }

    #[test]
    fn an_executable_on_path_wins_over_shims_like_in_agenticos() {
        // An npm `grok.cmd` (another tool) earlier on PATH and in the extra paths must not
        // shadow the real `grok.exe`.
        let npm = PathBuf::from("npm");
        let real = PathBuf::from("grokbin");
        let shim = npm.join("grok.cmd");
        let exe = real.join("grok.exe");
        let present = HashSet::from([shim.clone(), exe.clone()]);
        let found = find_program(
            "grok",
            &[shim.display().to_string()],
            "npm;grokbin",
            ".com;.exe;.bat;.cmd",
            true,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(exe));
    }

    #[test]
    fn path_comes_before_the_extra_paths() {
        let present = HashSet::from([PathBuf::from("/opt/bin/grok"), PathBuf::from("/extra/grok")]);
        let found = find_program(
            "grok",
            &["/extra".to_string()],
            "/opt/bin",
            "",
            false,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(PathBuf::from("/opt/bin/grok")));
    }

    #[test]
    fn an_extensionless_npm_script_is_skipped_on_windows() {
        let npm = PathBuf::from("npm");
        let script = npm.join("codex");
        let shim = npm.join("codex.cmd");
        let present = HashSet::from([script, shim.clone()]);
        let found = find_program(
            "codex",
            &[],
            "npm",
            ".com;.exe;.bat;.cmd",
            true,
            |path| present.contains(path),
            |_| None,
        );
        assert_eq!(found, Some(shim));
    }
}
