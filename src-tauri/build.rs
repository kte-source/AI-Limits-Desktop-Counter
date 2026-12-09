fn main() {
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
            ]),
        ),
    )
    .expect("failed to run tauri-build");
}
