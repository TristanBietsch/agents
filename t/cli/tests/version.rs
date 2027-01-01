//! Release 0.1.0: one version in Cargo.toml, main.hmn and full.hmn, and `t --version` prints it.

use std::path::Path;
use std::process::Command;

const RELEASE: &str = "0.1.0";

/// The value of the first `version = "..."` line, the way each file writes it.
fn version(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    let text = std::fs::read_to_string(&path).unwrap();
    let line = text
        .lines()
        .find(|l| l.trim().starts_with("version = \""))
        .unwrap_or_else(|| panic!("{file} has no version line"));
    line.trim()
        .trim_start_matches("version = \"")
        .trim_end_matches('"')
        .to_string()
}

#[test]
fn the_three_version_strings_match() {
    let all = [
        ("Cargo.toml", version("Cargo.toml")),
        ("main.hmn", version("../skills/t/main.hmn")),
        ("full.hmn", version("../skills/t/full.hmn")),
    ];
    for (file, v) in &all {
        assert_eq!(
            v, &all[0].1,
            "{file} says {v}, Cargo.toml says {}",
            all[0].1
        );
    }
    assert_eq!(all[0].1, RELEASE);
}

#[test]
fn version_prints_the_release() {
    for flag in ["--version", "-V"] {
        let o = Command::new(env!("CARGO_BIN_EXE_t"))
            .arg(flag)
            .env_clear()
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8(o.stdout).unwrap(),
            format!("t {RELEASE}\n")
        );
        assert!(o.stderr.is_empty());
        assert_eq!(o.status.code(), Some(0));
    }
}
