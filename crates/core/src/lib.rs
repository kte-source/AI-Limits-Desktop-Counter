//! Core of the desktop counter: config, the snapshot, the AgenticOS bridge, and CLI readers.

mod bridge;
mod cache;
mod command;
mod config;
mod counter;
mod dock;
mod login;
mod model;
mod readers;
mod schedule;
mod snapshot;
mod startup;
mod update;
mod version;
mod watchdog;

pub use bridge::{
    choose_instance, map_limits, probe, probe_port, read_limits, refresh_provider, BridgeError,
    Instance,
};
pub use cache::{load_cache, merge_reading, save_cache, CacheRow};
pub use command::{build_command, prepare_command, quote_cmd_arg, terminal_line, CREATE_NEW_CONSOLE, CREATE_NO_WINDOW};
pub use config::{
    config_dir_from, copy_missing, dir_stamp, export_embedded, load_config, repo_defaults_dir,
    save_settings, user_config_dir, AppConfig,
};
pub use counter::{classify_five_hour, evaluate_counter_start, CounterAction, FiveHourState};
pub use dock::{bar_rect, bar_spot_for, bottom_taskbar, FULL_WIDTH, dock_position, fit_height, settle_band, strip_band, BarPlace, BarSpot, Dock, Rect, STRIP_HEIGHT};
pub use model::*;
pub use login::{login_folder, with_login_folder, LoginFolder};
pub use readers::{
    child_path, locate_program, read_provider, read_provider_in, set_extra_path, start_counter,
    start_counter_args, start_counter_in, ReadReport, StartCounterReport,
};
pub use schedule::{after_failure, after_success, due, slot_at_start, Slot};
pub use snapshot::{assemble, embedded_demo, DemoFile};
pub use startup::startup_command;
pub use watchdog::{Observation, WatchAction, Watchdog};
pub use version::{build_info, embedded_version_label, read_version_label, BuildInfo};
pub use update::{
    channel_from, check as check_update, download_release, remove_leftovers, source_root, swap_executable,
    write_release_marker,
    Channel, Found, UpdateInfo,
};
