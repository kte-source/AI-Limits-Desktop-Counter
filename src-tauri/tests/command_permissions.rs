//! A command the page may call needs an entry in `build.rs` and an `allow-*` permission in
//! the capability file; without them the call is refused at run time, which no other test
//! sees.

#[test]
fn every_command_is_listed_and_allowed() {
    let source = include_str!("../src/lib.rs");
    let build = include_str!("../build.rs");
    let capability = include_str!("../capabilities/default.json");
    let start = source
        .find("generate_handler![")
        .expect("no generate_handler! in lib.rs");
    let rest = &source[start + "generate_handler![".len()..];
    let list = &rest[..rest.find(']').expect("unclosed generate_handler!")];
    let mut missing = Vec::new();
    for name in list.split(',').map(str::trim).filter(|name| !name.is_empty()) {
        if !build.contains(&format!("\"{name}\"")) {
            missing.push(format!("{name} (build.rs)"));
        }
        let permission = format!("\"allow-{}\"", name.replace('_', "-"));
        if !capability.contains(&permission) {
            missing.push(format!("{name} (capabilities/default.json)"));
        }
    }
    assert!(missing.is_empty(), "commands without permission: {missing:?}");
}
