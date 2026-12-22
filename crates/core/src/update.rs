//! Update check and self-update (owner's decision 2026-12-10, see `docs/decisions.md`).
//!
//! A release build (`AI_LIMITS_CHANNEL=release`, made by the release workflow) compares its
//! build number with the newest GitHub Release and replaces its own executable with the
//! release's one. A build from source (dev or any other branch) compares its commit with
//! the branch on GitHub; updating it runs `scripts/update.mjs`, which fetches and rebuilds.
//! The only hosts are `api.github.com` and GitHub's release downloads.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const REPO: &str = "kte-source/AI-Limits-Desktop-Counter";
pub const RELEASE_EXE: &str = "ai-limits-desktop-counter.exe";
pub const RELEASE_SHA: &str = "ai-limits-desktop-counter.exe.sha256";
const USER_AGENT: &str = "ai-limits-desktop-counter-updater";
/// A release executable is a few MB; anything far bigger is not ours.
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

/// What the widget shows about updates.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateInfo {
    /// A newer build is there: the Update button shows.
    pub available: bool,
    /// The newer build's label, e.g. `build-261210.6` or `dev-261210.1 · 1a2b3c4`.
    pub label: Option<String>,
    /// `release` (download) or `source` (fetch and build).
    pub kind: Option<String>,
    /// An update is being downloaded or started.
    pub busy: bool,
    /// Why the last update (not check) failed (short; the full line is in the log).
    pub error: Option<String>,
    /// GitHub is being asked right now.
    pub checking: bool,
    /// When GitHub last answered (RFC 3339).
    pub checked_at: Option<String>,
    /// Why the last check failed. An update found earlier stays available.
    pub check_error: Option<String>,
}

impl UpdateInfo {
    /// Records what a check found, and when. A failure keeps an update found earlier and
    /// the time of the last answer.
    pub fn record_check(&mut self, result: &Result<Option<Found>, String>, at: &str) {
        self.checking = false;
        match result {
            Ok(found) => {
                self.available = found.is_some();
                self.label = found.as_ref().map(|item| item.label().to_string());
                self.kind = found.as_ref().map(|item| item.kind().to_string());
                self.error = None;
                self.checked_at = Some(at.to_string());
                self.check_error = None;
            }
            Err(err) => self.check_error = Some(err.clone()),
        }
    }
}

/// Where this executable came from, fixed at build time.
#[derive(Debug, Clone, PartialEq)]
pub enum Channel {
    /// A GitHub Release executable.
    Release,
    /// Built from a git checkout of `branch` at `commit`.
    Source { branch: String, commit: String },
    /// Built without git information: no update check.
    Unknown,
}

/// `channel` is `AI_LIMITS_CHANNEL`, `branch` and `commit` what build.rs read from git.
pub fn channel_from(channel: &str, branch: &str, commit: &str) -> Channel {
    if channel == "release" {
        return Channel::Release;
    }
    let branch = branch.trim();
    let commit = commit.trim();
    if branch.is_empty() || !is_hex(commit) {
        return Channel::Unknown;
    }
    Channel::Source {
        branch: branch.to_string(),
        commit: commit.to_string(),
    }
}

fn is_hex(text: &str) -> bool {
    (40..=64).contains(&text.len()) && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// A newer build that can be installed.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    Release {
        label: String,
        exe_url: String,
        sha_url: String,
    },
    Source {
        label: String,
        branch: String,
    },
}

impl Found {
    pub fn label(&self) -> &str {
        match self {
            Found::Release { label, .. } | Found::Source { label, .. } => label,
        }
    }
    pub fn kind(&self) -> &'static str {
        match self {
            Found::Release { .. } => "release",
            Found::Source { .. } => "source",
        }
    }
}

/// `261210.5` or `build-261210.5` -> (261210, 5).
pub fn parse_build(text: &str) -> Option<(u32, u32)> {
    let text = text.trim();
    let text = text.strip_prefix("build-").unwrap_or(text);
    let (date, count) = text.split_once('.')?;
    if date.len() != 6 {
        return None;
    }
    Some((date.parse().ok()?, count.parse().ok()?))
}

/// True when `remote` is a later build than `own`. An unreadable own build counts as old.
pub fn is_newer(own: &str, remote: &str) -> bool {
    match (parse_build(own), parse_build(remote)) {
        (Some(own), Some(remote)) => remote > own,
        (None, Some(_)) => true,
        _ => false,
    }
}

/// The newest release from `GET /repos/{repo}/releases/latest`, if it is newer than `own`.
pub fn release_update(own: &str, latest: &Value) -> Result<Option<Found>, String> {
    let tag = latest
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or("the latest release has no tag")?;
    if parse_build(tag).is_none() {
        return Err(format!("the latest release tag '{tag}' is not a build number"));
    }
    if !is_newer(own, tag) {
        return Ok(None);
    }
    let asset = |name: &str| {
        latest
            .get("assets")
            .and_then(Value::as_array)
            .and_then(|assets| {
                assets
                    .iter()
                    .find(|asset| asset.get("name").and_then(Value::as_str) == Some(name))
            })
            .and_then(|asset| asset.get("browser_download_url").and_then(Value::as_str))
            .filter(|url| url.starts_with("https://github.com/"))
            .map(str::to_string)
    };
    let exe_url = asset(RELEASE_EXE).ok_or_else(|| format!("{tag} has no {RELEASE_EXE}"))?;
    let sha_url = asset(RELEASE_SHA).ok_or_else(|| format!("{tag} has no {RELEASE_SHA}"))?;
    Ok(Some(Found::Release {
        label: format!("build-{}", tag.trim_start_matches("build-")),
        exe_url,
        sha_url,
    }))
}

/// From `GET /repos/{repo}/compare/{own}...{branch}`: newer only when the branch is ahead
/// of the running commit (a local commit that GitHub does not have is never "updated" away).
pub fn source_update(branch: &str, compare: &Value, remote_build: Option<&str>) -> Option<Found> {
    let status = compare.get("status").and_then(Value::as_str)?;
    if status != "ahead" {
        return None;
    }
    let head = compare
        .get("commits")
        .and_then(Value::as_array)
        .and_then(|commits| commits.last())
        .and_then(|commit| commit.get("sha"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let short: String = head.chars().take(7).collect();
    let build = remote_build.and_then(|text| parse_build(text).map(|_| text.trim().to_string()));
    let mut label = match (branch, build) {
        ("main", Some(build)) => format!("build-{build}"),
        ("dev", Some(build)) => format!("dev-{build}"),
        (other, Some(build)) => format!("{other}-{build}"),
        (other, None) => other.to_string(),
    };
    if !short.is_empty() {
        label.push_str(&format!(" · {short}"));
    }
    Some(Found::Source {
        label,
        branch: branch.to_string(),
    })
}

/// The `build` field of `config/version.json` text.
pub fn build_of_version_json(text: &str) -> Option<String> {
    serde_json::from_str::<Value>(text)
        .ok()?
        .get("build")?
        .as_str()
        .map(str::to_string)
}

/// The hash in a `.sha256` file (`<hex>  <name>` or just `<hex>`).
pub fn parse_sha_file(text: &str) -> Option<String> {
    let first = text.split_whitespace().next()?.to_ascii_lowercase();
    (first.len() == 64 && first.chars().all(|c| c.is_ascii_hexdigit())).then_some(first)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `current` with `suffix` added to its file name (`x.exe` -> `x.exe.old`).
fn sibling(current: &Path, suffix: &str) -> PathBuf {
    let mut name = current.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    current.with_file_name(name)
}

/// Puts `bytes` in place of the executable at `current`. Windows lets a running program be
/// renamed but not overwritten, so the running one becomes `<name>.old` (removed at the next
/// start by [`remove_leftovers`]) and the new one takes its name. On failure the old file is
/// put back.
pub fn swap_executable(current: &Path, bytes: &[u8]) -> Result<(), String> {
    let new = sibling(current, ".new");
    let old = sibling(current, ".old");
    fs::write(&new, bytes).map_err(|err| format!("could not write {}: {err}", new.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&new, fs::Permissions::from_mode(0o755));
    }
    let _ = fs::remove_file(&old);
    if let Err(err) = fs::rename(current, &old) {
        let _ = fs::remove_file(&new);
        return Err(format!("could not move the running program aside: {err}"));
    }
    if let Err(err) = fs::rename(&new, current) {
        let _ = fs::rename(&old, current);
        let _ = fs::remove_file(&new);
        return Err(format!("could not put the new program in place: {err}"));
    }
    Ok(())
}

/// Written by `scripts/get-release.ps1` next to a downloaded release: its tag.
pub const RELEASE_MARKER: &str = "release.txt";

/// After a self-update, rewrites `release.txt` next to the executable with the new tag, so
/// `Setup.cmd` and `Update-Stable.cmd` do not download the same release again. Only an
/// existing marker is rewritten: an executable started from anywhere else gets no new file.
pub fn write_release_marker(current: &Path, tag: &str) -> Result<(), String> {
    let marker = current.with_file_name(RELEASE_MARKER);
    if !marker.is_file() {
        return Ok(());
    }
    fs::write(&marker, format!("{tag}\r\n"))
        .map_err(|err| format!("could not write {}: {err}", marker.display()))
}

/// Removes `<name>.old` and `<name>.new` left by an update. Returns what was removed.
pub fn remove_leftovers(current: &Path) -> Vec<PathBuf> {
    [".old", ".new"]
        .iter()
        .map(|suffix| sibling(current, suffix))
        .filter(|path| path.exists() && fs::remove_file(path).is_ok())
        .collect()
}

/// The checkout an executable built from source lives in: `<root>/target/release/x.exe`
/// or `<root>/bin/x.exe`, where `<root>/scripts/update.mjs` exists.
pub fn source_root(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .skip(1)
        .take(4)
        .find(|dir| dir.join("scripts").join("update.mjs").is_file())
        .map(Path::to_path_buf)
}

fn agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(timeout)
        .redirects(5)
        .user_agent(USER_AGENT)
        .build()
}

fn api(path: &str, accept: &str) -> Result<String, String> {
    let url = format!("https://api.github.com/repos/{REPO}{path}");
    let response = agent(Duration::from_secs(20))
        .get(&url)
        .set("accept", accept)
        .set("x-github-api-version", "2022-11-28")
        .call()
        .map_err(|err| match err {
            ureq::Error::Status(code, _) => format!("GitHub answered {code} for {path}"),
            other => format!("GitHub could not be reached: {other}"),
        })?;
    response
        .into_string()
        .map_err(|err| format!("GitHub's answer could not be read: {err}"))
}

fn api_json(path: &str) -> Result<Value, String> {
    let text = api(path, "application/vnd.github+json")?;
    serde_json::from_str(&text).map_err(|err| format!("GitHub's answer is not JSON: {err}"))
}

/// Asks GitHub whether a newer build exists for this channel.
pub fn check(channel: &Channel, own_build: &str) -> Result<Option<Found>, String> {
    match channel {
        Channel::Unknown => Err("this build has no git information, so there is nothing to compare".into()),
        Channel::Release => match api_json("/releases/latest") {
            Ok(latest) => release_update(own_build, &latest),
            // No release published yet.
            Err(err) if err.starts_with("GitHub answered 404") => Ok(None),
            Err(err) => Err(err),
        },
        Channel::Source { branch, commit } => {
            let compare = api_json(&format!("/compare/{commit}...{branch}"))?;
            let found = source_update(branch, &compare, None);
            if found.is_none() {
                return Ok(None);
            }
            // The label's build number is a nicety: a failure here still offers the update.
            let build = api(
                &format!("/contents/config/version.json?ref={branch}"),
                "application/vnd.github.raw",
            )
            .ok()
            .and_then(|text| build_of_version_json(&text));
            Ok(source_update(branch, &compare, build.as_deref()))
        }
    }
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let response = agent(Duration::from_secs(300))
        .get(url)
        .call()
        .map_err(|err| format!("download failed: {err}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_DOWNLOAD + 1)
        .read_to_end(&mut bytes)
        .map_err(|err| format!("download failed: {err}"))?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("the download is too large".into());
    }
    Ok(bytes)
}

/// Downloads a release executable and checks it against its `.sha256` file.
pub fn download_release(exe_url: &str, sha_url: &str) -> Result<Vec<u8>, String> {
    let sha_text = String::from_utf8(download(sha_url)?).map_err(|_| "the .sha256 file is not text".to_string())?;
    let expected = parse_sha_file(&sha_text).ok_or("the .sha256 file has no hash")?;
    let bytes = download(exe_url)?;
    let actual = sha256_hex(&bytes);
    if actual != expected {
        return Err(format!("the download is damaged (SHA-256 {actual}, expected {expected})"));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn build_numbers_compare_by_date_then_count() {
        assert_eq!(parse_build("build-261210.5"), Some((261210, 5)));
        assert_eq!(parse_build("261210.12"), Some((261210, 12)));
        assert_eq!(parse_build("v1.2"), None);
        assert!(is_newer("261210.5", "build-261210.10"));
        assert!(is_newer("261210.9", "261211.0"));
        assert!(!is_newer("261210.5", "build-261210.5"));
        assert!(!is_newer("261211.0", "build-261210.9"));
        assert!(is_newer("000000.x", "261210.0"));
        assert!(!is_newer("261210.0", "nonsense"));
    }

    #[test]
    fn channel_comes_from_build_time_values() {
        assert_eq!(channel_from("release", "", ""), Channel::Release);
        let commit = "a".repeat(64);
        assert_eq!(
            channel_from("", "dev", &commit),
            Channel::Source { branch: "dev".into(), commit: commit.clone() }
        );
        assert_eq!(channel_from("", "", &commit), Channel::Unknown);
        assert_eq!(channel_from("", "dev", "not-a-hash"), Channel::Unknown);
    }

    fn release(tag: &str) -> Value {
        json!({
            "tag_name": tag,
            "assets": [
                { "name": RELEASE_EXE, "browser_download_url": format!("https://github.com/{REPO}/releases/download/{tag}/{RELEASE_EXE}") },
                { "name": RELEASE_SHA, "browser_download_url": format!("https://github.com/{REPO}/releases/download/{tag}/{RELEASE_SHA}") }
            ]
        })
    }

    #[test]
    fn a_newer_release_is_offered_with_its_files() {
        let found = release_update("261210.5", &release("build-261210.6")).unwrap().unwrap();
        match found {
            Found::Release { label, exe_url, sha_url } => {
                assert_eq!(label, "build-261210.6");
                assert!(exe_url.ends_with("/build-261210.6/ai-limits-desktop-counter.exe"));
                assert!(sha_url.ends_with(".exe.sha256"));
            }
            other => panic!("unexpected {other:?}"),
        }
        assert_eq!(release_update("261210.6", &release("build-261210.6")).unwrap(), None);
    }

    #[test]
    fn a_check_records_its_answer_and_a_failure_keeps_the_found_update() {
        let mut info = UpdateInfo { checking: true, ..UpdateInfo::default() };
        info.record_check(&release_update("261210.6", &release("build-261210.6")), "2026-12-10T10:00:00Z");
        assert!(!info.checking && !info.available);
        assert_eq!(info.checked_at.as_deref(), Some("2026-12-10T10:00:00Z"));
        info.record_check(&release_update("261210.5", &release("build-261210.6")), "2026-12-10T11:00:00Z");
        assert!(info.available);
        assert_eq!(info.label.as_deref(), Some("build-261210.6"));
        info.checking = true;
        info.record_check(&Err("GitHub answered 403".into()), "2026-12-10T12:00:00Z");
        assert!(!info.checking && info.available);
        assert_eq!(info.checked_at.as_deref(), Some("2026-12-10T11:00:00Z"));
        assert_eq!(info.check_error.as_deref(), Some("GitHub answered 403"));
        assert_eq!(info.error, None);
    }

    #[test]
    fn a_build_without_git_information_says_why_it_cannot_check() {
        assert!(check(&Channel::Unknown, "261210.5").unwrap_err().contains("git information"));
    }

    #[test]
    fn a_release_without_the_executable_is_an_error() {
        let latest = json!({ "tag_name": "build-261211.0", "assets": [] });
        assert!(release_update("261210.0", &latest).unwrap_err().contains(RELEASE_EXE));
        let foreign = json!({ "tag_name": "build-261211.0", "assets": [
            { "name": RELEASE_EXE, "browser_download_url": "https://example.com/x.exe" },
            { "name": RELEASE_SHA, "browser_download_url": "https://example.com/x.sha256" }
        ]});
        assert!(release_update("261210.0", &foreign).is_err());
    }

    #[test]
    fn a_source_build_updates_only_when_the_branch_is_ahead() {
        let ahead = json!({ "status": "ahead", "commits": [{ "sha": "1111111aaaa" }, { "sha": "2222222bbbb" }] });
        let found = source_update("dev", &ahead, Some("261210.1")).unwrap();
        assert_eq!(found, Found::Source { label: "dev-261210.1 · 2222222".into(), branch: "dev".into() });
        assert_eq!(found.kind(), "source");
        let topic = source_update("claude/x", &ahead, None).unwrap();
        assert_eq!(topic.label(), "claude/x · 2222222");
        for status in ["identical", "behind", "diverged"] {
            assert_eq!(source_update("dev", &json!({ "status": status, "commits": [] }), None), None);
        }
    }

    #[test]
    fn sha_files_and_hashes() {
        let hash = sha256_hex(b"abc");
        assert_eq!(hash, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(parse_sha_file(&format!("{}  {RELEASE_EXE}\n", hash.to_uppercase())), Some(hash));
        assert_eq!(parse_sha_file("nope"), None);
        assert_eq!(build_of_version_json(r#"{ "build": "261210.6" }"#).as_deref(), Some("261210.6"));
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ai-limits-update-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn swapping_keeps_the_old_program_aside_until_the_next_start() {
        let dir = temp_dir("swap");
        let exe = dir.join(RELEASE_EXE);
        fs::write(&exe, b"old").unwrap();
        swap_executable(&exe, b"new").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(fs::read(sibling(&exe, ".old")).unwrap(), b"old");
        assert_eq!(remove_leftovers(&exe), vec![sibling(&exe, ".old")]);
        assert!(remove_leftovers(&exe).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_release_marker_follows_a_self_update() {
        let dir = temp_dir("marker");
        let exe = dir.join(RELEASE_EXE);
        write_release_marker(&exe, "build-261212.0").unwrap();
        assert!(!dir.join(RELEASE_MARKER).exists(), "no marker is created where none was");
        fs::write(dir.join(RELEASE_MARKER), "build-261211.0\r\n").unwrap();
        write_release_marker(&exe, "build-261212.0").unwrap();
        assert_eq!(fs::read_to_string(dir.join(RELEASE_MARKER)).unwrap().trim(), "build-261212.0");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_failed_swap_leaves_the_program_in_place() {
        let dir = temp_dir("swap-fail");
        let exe = dir.join(RELEASE_EXE);
        assert!(swap_executable(&exe, b"new").is_err());
        assert!(!sibling(&exe, ".new").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_source_root_is_found_from_target_or_bin() {
        let dir = temp_dir("root");
        fs::create_dir_all(dir.join("scripts")).unwrap();
        fs::write(dir.join("scripts/update.mjs"), "").unwrap();
        assert_eq!(source_root(&dir.join("target/release").join(RELEASE_EXE)), Some(dir.clone()));
        assert_eq!(source_root(&dir.join("bin").join(RELEASE_EXE)), Some(dir.clone()));
        assert_eq!(source_root(&temp_dir("elsewhere").join(RELEASE_EXE)), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
