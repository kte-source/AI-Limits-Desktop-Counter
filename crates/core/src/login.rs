//! A provider's login folder: the user picks a folder in the setup panel, and the CLI's
//! Log in and every read get it through the provider's environment variable (`CODEX_HOME`,
//! `CLAUDE_CONFIG_DIR`, `GROK_HOME`). Empty keeps the CLI's own default folder.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::model::{CommandConfig, ProviderConfig};
use crate::readers::expand_vars;

/// The folder a provider should use, after `%VARIABLE%` expansion.
#[derive(Debug, Clone, PartialEq)]
pub struct LoginFolder {
    pub env: String,
    pub path: PathBuf,
}

/// The login folder the user set for `provider`. `Ok(None)` when none is set or the
/// provider has no `setup.loginFolder` (the CLI then uses its default). `Err` names what is
/// wrong with the value, for the provider's row.
pub fn login_folder(
    provider: &ProviderConfig,
    folders: &BTreeMap<String, String>,
    env_var: impl Fn(&str) -> Option<String>,
) -> Result<Option<LoginFolder>, String> {
    let Some(spec) = provider.setup.as_ref().and_then(|setup| setup.login_folder.as_ref()) else {
        return Ok(None);
    };
    let Some(raw) = folders.get(&provider.id).map(|value| value.trim()) else {
        return Ok(None);
    };
    if raw.is_empty() {
        return Ok(None);
    }
    if raw.contains('"') {
        return Err(format!("login folder {raw} contains a quote"));
    }
    let expanded = expand_vars(raw, &env_var);
    if expanded.contains('%') {
        return Err(format!("login folder {raw} names an unknown %variable%"));
    }
    if !is_absolute(&expanded) {
        return Err(format!("login folder {raw} is not a full path"));
    }
    Ok(Some(LoginFolder {
        env: spec.env.clone(),
        path: PathBuf::from(expanded),
    }))
}

/// A copy of `provider` whose command sets the login folder's variable.
pub fn with_login_folder(provider: &ProviderConfig, folder: &LoginFolder) -> ProviderConfig {
    let mut copy = provider.clone();
    let command = copy.command.get_or_insert_with(|| CommandConfig {
        program: provider.id.clone(),
        args: Vec::new(),
        paths: Vec::new(),
        env: serde_json::Map::new(),
    });
    command.env.retain(|key, _| !key.eq_ignore_ascii_case(&folder.env));
    command.env.insert(
        folder.env.clone(),
        serde_json::Value::String(folder.path.display().to_string()),
    );
    copy
}

/// A drive path (`D:\x`, `D:/x`), a share (`\\server\x`) or, off Windows, `/x`.
fn is_absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    let drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/');
    drive || path.starts_with("\\\\") || (!cfg!(windows) && path.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{load_config, repo_defaults_dir};
    use std::path::Path;

    fn provider(id: &str) -> ProviderConfig {
        load_config(&repo_defaults_dir(), Path::new("/this/does/not/exist"))
            .providers
            .into_iter()
            .find(|item| item.id == id)
            .unwrap()
    }

    fn env(key: &str) -> Option<String> {
        (key == "USERPROFILE").then(|| "C:\\Users\\me".to_string())
    }

    fn set(id: &str, value: &str) -> BTreeMap<String, String> {
        BTreeMap::from([(id.to_string(), value.to_string())])
    }

    #[test]
    fn default_providers_name_their_login_variables() {
        let spec = |id: &str| {
            provider(id)
                .setup
                .and_then(|setup| setup.login_folder)
                .map(|spec| spec.env)
        };
        assert_eq!(spec("claude-code").as_deref(), Some("CLAUDE_CONFIG_DIR"));
        assert_eq!(spec("codex").as_deref(), Some("CODEX_HOME"));
        assert_eq!(spec("grok").as_deref(), Some("GROK_HOME"));
        // agy documents no such variable.
        assert_eq!(spec("antigravity"), None);
    }

    #[test]
    fn empty_or_missing_keeps_the_default() {
        let codex = provider("codex");
        assert_eq!(login_folder(&codex, &BTreeMap::new(), env), Ok(None));
        assert_eq!(login_folder(&codex, &set("codex", "  "), env), Ok(None));
        // Another provider's folder does not leak.
        assert_eq!(login_folder(&codex, &set("grok", "D:\\x"), env), Ok(None));
    }

    #[test]
    fn a_provider_without_a_variable_ignores_the_folder() {
        let agy = provider("antigravity");
        assert_eq!(login_folder(&agy, &set("antigravity", "D:\\x"), env), Ok(None));
    }

    #[test]
    fn a_folder_sets_the_variable_and_expands_it() {
        let codex = provider("codex");
        let folder = login_folder(&codex, &set("codex", "%USERPROFILE%\\.codex-work"), env)
            .unwrap()
            .unwrap();
        assert_eq!(folder.env, "CODEX_HOME");
        assert_eq!(folder.path, PathBuf::from("C:\\Users\\me\\.codex-work"));
        let changed = with_login_folder(&codex, &folder);
        let command = changed.command.unwrap();
        assert_eq!(command.env["CODEX_HOME"], "C:\\Users\\me\\.codex-work");
        assert_eq!(command.program, codex.command.unwrap().program);
    }

    #[test]
    fn the_folder_replaces_a_variable_from_the_provider_file() {
        let mut codex = provider("codex");
        codex
            .command
            .as_mut()
            .unwrap()
            .env
            .insert("codex_home".into(), "D:\\old".into());
        let folder = login_folder(&codex, &set("codex", "D:\\Logins\\codex"), env)
            .unwrap()
            .unwrap();
        let env_map = with_login_folder(&codex, &folder).command.unwrap().env;
        assert_eq!(env_map.len(), 1);
        assert_eq!(env_map["CODEX_HOME"], "D:\\Logins\\codex");
    }

    #[test]
    fn bad_folders_say_why() {
        let codex = provider("codex");
        for (value, reason) in [
            ("logins\\codex", "not a full path"),
            ("D:\\a\"b", "quote"),
            ("%NOPE%\\codex", "unknown %variable%"),
        ] {
            let err = login_folder(&codex, &set("codex", value), env).unwrap_err();
            assert!(err.contains(reason), "{value}: {err}");
        }
        assert!(login_folder(&codex, &set("codex", "\\\\server\\share\\codex"), env).is_ok());
        assert!(login_folder(&codex, &set("codex", "D:/Logins/codex"), env).is_ok());
    }
}
