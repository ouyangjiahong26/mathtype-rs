//! The command line's own surface: the name it reports, the version it prints, and the usage line.

use std::process::Command;

/// The binary under test, named by Cargo after the `[[bin]]` target.
const BIN: &str = env!("CARGO_BIN_EXE_mathtype-rs");

#[test]
fn version_prints_the_binary_name_and_package_version() {
    let output = Command::new(BIN)
        .arg("--version")
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        format!("mathtype-rs {}", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn help_names_the_command_by_the_new_name() {
    let output = Command::new(BIN)
        .arg("--help")
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    let first = stdout.lines().next().unwrap_or_default();
    assert!(
        first.starts_with("mathtype-rs [options]"),
        "usage line: {first}"
    );
}
