//! Build label from `config/version.json`. The running app has no git checkout,
//! so it shows the build number. The tag workflow turns a main release into `build-YYMMDD.X`.

use std::fs;
use std::path::Path;

pub const EMBEDDED_VERSION: &str = include_str!("../../../config/version.json");

pub fn label_from_json(text: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(text).unwrap_or(serde_json::Value::Null);
    value
        .get("build")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("000000.0")
        .to_string()
}

pub fn read_version_label(path: &Path) -> String {
    fs::read_to_string(path)
        .map(|text| label_from_json(&text))
        .unwrap_or_else(|_| label_from_json(EMBEDDED_VERSION))
}

pub fn embedded_version_label() -> String {
    label_from_json(EMBEDDED_VERSION)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_build_number_is_the_label() {
        // Every merge bumps the build, so check the shape rather than a fixed number.
        let label = embedded_version_label();
        let (date, count) = label.split_once('.').expect("YYMMDD.X");
        assert_eq!(date.len(), 6);
        assert!(date.chars().all(|c| c.is_ascii_digit()));
        assert!(!count.is_empty() && count.chars().all(|c| c.is_ascii_digit()));
        assert_ne!(label, "000000.0");
    }

    #[test]
    fn a_missing_build_falls_back() {
        assert_eq!(label_from_json("{}"), "000000.0");
    }
}
