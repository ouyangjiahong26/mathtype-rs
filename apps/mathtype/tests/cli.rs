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

/// The Greek sheet: one picture per letter the panels offer, plus the notes a reviewer reads it
/// with. The letter count is the panels' own: 23 lower-case letters, the hook theta, and the ten
/// capitals.
#[test]
fn palette_sheet_writes_one_picture_per_greek_letter() {
    let dir = std::env::temp_dir().join(format!("mathtype-palette-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the sheet directory");
    // A picture a previous run wrote, with no panel entry behind it any more.
    let stale = dir.join("U+FFFF.png");
    std::fs::write(&stale, b"stale").expect("write the stale picture");
    let output = Command::new(BIN)
        .arg("palette-sheet")
        .arg(&dir)
        .output()
        .expect("run the command line");
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut pictures: Vec<std::path::PathBuf> = std::fs::read_dir(&dir)
        .expect("read the sheet directory")
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "png"))
        .collect();
    assert_eq!(pictures.len(), 50, "one picture per Greek letter");
    pictures.sort();
    assert!(
        pictures[0].ends_with("U+0391.png"),
        "the sheet starts at capital alpha"
    );
    assert!(
        pictures.last().unwrap().ends_with("U+03D2.png"),
        "the sheet ends at the hook upsilon"
    );
    for picture in &pictures {
        let bytes = std::fs::read(picture).expect("read a picture");
        assert_eq!(
            &bytes[..8],
            b"\x89PNG\r\n\x1a\n",
            "{} is not a PNG",
            picture.display()
        );
    }
    assert!(
        dir.join("README.txt").is_file(),
        "the sheet explains itself"
    );
    assert!(
        dir.join("font-report.txt").is_file(),
        "the sheet names the faces it drew with"
    );
    assert!(
        !stale.exists(),
        "a picture the panels no longer offer is gone"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn palette_sheet_without_a_directory_prints_its_usage() {
    let output = Command::new(BIN)
        .arg("palette-sheet")
        .output()
        .expect("run the command line");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("usage: mathtype-rs palette-sheet"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}
