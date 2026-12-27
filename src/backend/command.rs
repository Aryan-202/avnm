//! Helpers for checking availability of and running external system commands.
//!
//! Exports [`crate::backend::command::command_exists`] and
//! [`crate::backend::command::run_command`].

use std::{io, process::Command};

/// Checks whether an executable is available on `PATH`.
///
/// # Arguments
///
/// * `name` - Command name to look up using `which`.
///
/// # Returns
///
/// `true` if `which` exits with a zero status code, or `false` if the command is not found or
/// spawning `which` fails.
///
/// # Side Effects
///
/// Spawns the external `which` process.
pub fn command_exists(name: &str) -> bool {
    Command::new("which")
        .arg(name)
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// Runs an external program and captures its standard output.
///
/// # Arguments
///
/// * `program` - Executable name or path to invoke.
/// * `args` - Command-line arguments passed to `program`.
///
/// # Returns
///
/// Standard output decoded with lossy UTF-8 conversion when the process exits successfully.
///
/// # Errors
///
/// Returns an [`io::Error`] if spawning `program` fails, or an [`io::Error`] with
/// [`io::ErrorKind::Other`] containing the program name and lossy UTF-8 standard error if the
/// process exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns the external process specified by `program`.
pub fn run_command(program: &str, args: &[&str]) -> Result<String, io::Error> {
    let output = Command::new(program).args(args).output()?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("{program} failed: {stderr}"),
        ))
    }
}
