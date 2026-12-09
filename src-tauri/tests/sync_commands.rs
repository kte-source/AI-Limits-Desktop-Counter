//! A synchronous Tauri command runs on the main thread. Creating a webview window there
//! deadlocks on Windows, so every command that may open a window must be `async`.

#[test]
fn sync_commands_never_open_windows() {
    let source = include_str!("../src/lib.rs");
    let mut offenders = Vec::new();
    for (index, _) in source.match_indices("#[tauri::command]\n") {
        let rest = &source[index..];
        let end = rest.find("\n}\n").unwrap_or(rest.len());
        let body = &rest[..end];
        let name = body
            .lines()
            .find_map(|line| line.trim_start().strip_prefix("fn "))
            .and_then(|line| line.split('(').next())
            .unwrap_or("?");
        if ["open_settings", "WebviewWindowBuilder"].iter().any(|call| body.contains(call)) {
            offenders.push(name.to_string());
        }
    }
    assert!(offenders.is_empty(), "sync commands that open a window: {offenders:?}");
}
