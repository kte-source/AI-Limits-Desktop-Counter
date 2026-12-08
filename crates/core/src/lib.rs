//! Core of the desktop counter: config, the snapshot, and the AgenticOS bridge.
//! The Tauri shell and the readers that spawn CLIs sit outside this crate.

mod bridge;
mod command;
mod config;
mod dock;
mod model;
mod snapshot;
mod version;

pub use bridge::{
    choose_instance, map_limits, probe, probe_port, read_limits, refresh_provider, BridgeError, Instance,
};
pub use command::{prepare_command, quote_cmd_arg, CREATE_NO_WINDOW};
pub use config::{
    config_dir_from, copy_missing, dir_stamp, export_embedded, load_config, repo_defaults_dir, save_settings,
    user_config_dir,
    AppConfig,
};
pub use dock::{dock_position, Dock, Rect};
pub use model::*;
pub use snapshot::{assemble, embedded_demo, DemoFile};
pub use version::{embedded_version_label, read_version_label};
