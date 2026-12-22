use std::path::Path;
use std::process::Command;

/// Where this executable comes from, for the update check: `AI_LIMITS_CHANNEL=release` is
/// set by the release workflow; a build from a git checkout records its branch and commit.
fn build_origin() {
    println!("cargo:rerun-if-env-changed=AI_LIMITS_CHANNEL");
    println!("cargo:rerun-if-env-changed=AI_LIMITS_BRANCH");
    println!("cargo:rerun-if-env-changed=AI_LIMITS_COMMIT");
    let git_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.git");
    for file in ["HEAD", "logs/HEAD"] {
        let path = git_dir.join(file);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
            .unwrap_or_default()
    };
    let channel = std::env::var("AI_LIMITS_CHANNEL").unwrap_or_default();
    let branch = std::env::var("AI_LIMITS_BRANCH")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| git(&["branch", "--show-current"]));
    let commit = std::env::var("AI_LIMITS_COMMIT")
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| git(&["rev-parse", "HEAD"]));
    println!("cargo:rustc-env=AI_LIMITS_BUILT_CHANNEL={channel}");
    println!("cargo:rustc-env=AI_LIMITS_BUILT_BRANCH={branch}");
    println!("cargo:rustc-env=AI_LIMITS_BUILT_COMMIT={commit}");
}

fn main() {
    build_origin();
    tauri_build::try_build(
        tauri_build::Attributes::new().app_manifest(
            tauri_build::AppManifest::new().commands(&[
                "snapshot",
                "save_settings",
                "refresh",
                "refresh_provider",
                "reload_config",
                "open_config_folder",
                "open_log",
                "show_menu",
                "open_provider_setup",
                "open_provider_link",
                "run_provider_setup",
                "drag_bar",
                "fit_height",
                "hide_widget",
                "apply_update",
                "check_updates",
                "heartbeat",
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
