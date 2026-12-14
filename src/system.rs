use std::fmt;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
#[cfg(target_os = "windows")]
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandError {
    pub message: String,
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

/// Starts an immediate forced shutdown when the timer fires.
pub fn shutdown_now() -> Result<(), CommandError> {
    run_shutdown(&["/s", "/f", "/t", "0"])
}

#[cfg(target_os = "windows")]
fn run_shutdown(args: &[&str]) -> Result<(), CommandError> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let output = Command::new("shutdown.exe")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| CommandError {
            message: format!("не удалось запустить shutdown.exe: {e}"),
        })?;

    if output.status.success() {
        Ok(())
    } else {
        let code = output.status.code().unwrap_or(-1);
        Err(CommandError {
            message: format!("система отклонила команду (код {code})"),
        })
    }
}

#[cfg(not(target_os = "windows"))]
fn run_shutdown(_args: &[&str]) -> Result<(), CommandError> {
    Err(CommandError {
        message: "программа рассчитана на Windows".to_owned(),
    })
}
