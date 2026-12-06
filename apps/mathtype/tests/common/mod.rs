//! The editor binary as the tests start it.

use std::process::Command;

/// The binary under test, set to Chinese: the editor follows the system language, and the
/// messages these tests expect are the Chinese ones.
pub fn editor() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mathtype-rs"));
    command.env("LC_ALL", "zh_CN.UTF-8");
    command
}
