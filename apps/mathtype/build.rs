//! Embeds the product icon into the Windows executable as the resource an exe,
//! shortcut and `DefaultIcon` registry value all read. Other targets build nothing.
//!
//! `rc.exe` ships with the Windows SDK that the `windows-latest` runner and a normal
//! Rust MSVC install already have. It is not on `PATH`, so the script looks it up through
//! the registry and the usual Kits directories. A missing `rc.exe` is an error: a release
//! build that silently ships the default icon is exactly what issue #72 is about.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=../../assets/brand/icon.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("../../assets/brand/icon.ico");
    let icon = fs::canonicalize(&icon).expect("assets/brand/icon.ico exists in the repository");

    // The resource compiler is run inside OUT_DIR with a bare file name, so the path
    // needs no escaping and works whichever slash the canonical path came back with.
    fs::copy(&icon, out.join("icon.ico")).expect("copy icon.ico into OUT_DIR");
    let rc = out.join("icon.rc");
    fs::write(&rc, "1 ICON \"icon.ico\"\n").expect("write icon.rc");

    let rc_exe = find_rc().expect("rc.exe from the Windows SDK");
    let output = std::process::Command::new(rc_exe)
        .current_dir(&out)
        .args(["/nologo", "/fo", "icon.res", "icon.rc"])
        .output()
        .expect("run rc.exe");
    let log = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.status.success(), "rc.exe failed:\n{log}");
    // rc.exe only warns about an input it cannot open and still exits 0, so a missing
    // output is the real failure signal here.
    assert!(
        out.join("icon.res").is_file(),
        "rc.exe wrote no resource:\n{log}"
    );

    println!("cargo:rustc-link-arg={}", out.join("icon.res").display());
}

/// `rc.exe` under the Windows Kit for the target architecture, newest version first.
/// An ARM64 Windows host can run the x64 compiler under emulation, so the ARM64
/// target falls back to it when the SDK ships no ARM64 resource compiler.
fn find_rc() -> Option<PathBuf> {
    let archs: &[&str] = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("aarch64") => &["arm64", "x64"],
        Ok("x86") => &["x86", "x64"],
        _ => &["x64"],
    };
    let roots = [
        env::var_os("ProgramFiles(x86)").map(PathBuf::from),
        env::var_os("ProgramFiles").map(PathBuf::from),
    ];
    let mut kits: Vec<PathBuf> = roots
        .into_iter()
        .flatten()
        .map(|p| p.join("Windows Kits").join("10").join("bin"))
        .filter(|p| p.is_dir())
        .collect();
    kits.sort();
    let mut candidates = Vec::new();
    for kit in kits {
        let mut versions: Vec<PathBuf> = fs::read_dir(&kit)
            .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.is_dir())
            .collect();
        versions.sort();
        for version in versions.into_iter().rev() {
            for arch in archs {
                candidates.push(version.join(arch).join("rc.exe"));
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}
