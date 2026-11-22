//! Background self-update: a newer release installs itself and the window only asks to restart.
//!
//! A packaged filefinder-gui checks the latest release a little after launch and then every few hours
//! through /usr/lib/filefinder/filefinder-update. When one is newer it installs it at once through
//! pkexec (the io.github.ahaan-shah.filefinder.update polkit action lets the local session do that
//! without a password) and then shows a Restart prompt. A version installed some other way, such as
//! pacman -Syu, raises the same prompt, because what is on disk no longer matches what runs.
//!
//! Development builds never update: only the copy at /usr/bin/filefinder-gui does, and
//! FILEFINDER_NO_UPDATE=1 turns it off there too.
use gpui::{App, Global};
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};

const HELPER: &str = "/usr/lib/filefinder/filefinder-update";
const INSTALLED_GUI: &str = "/usr/bin/filefinder-gui";
const INSTALLED_CLI: &str = "/usr/bin/filefinder";
// Let the first window settle and the network come up before the first check.
const FIRST_CHECK: Duration = Duration::from_secs(45);
const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
const RUNNING: &str = env!("CARGO_PKG_VERSION");

/// The installed version a restart would run, once it is newer than this process.
#[derive(Default)]
pub struct Update {
    pub ready: Option<String>,
}

impl Global for Update {}

/// The version waiting for a restart, if any.
pub fn ready(cx: &App) -> Option<String> {
    cx.try_global::<Update>().and_then(|update| update.ready.clone())
}

fn enabled() -> bool {
    if std::env::var_os("FILEFINDER_NO_UPDATE").is_some_and(|v| !v.is_empty() && v != "0") {
        return false;
    }
    let packaged = std::env::current_exe()
        .ok()
        .is_some_and(|exe| exe == Path::new(INSTALLED_GUI));
    packaged && Path::new(HELPER).exists()
}

/// Starts the background loop for this process; every window reads the one result.
pub fn start(cx: &mut App) {
    cx.set_global(Update::default());
    if !enabled() {
        return;
    }
    cx.spawn(async move |cx| {
        let mut wait = FIRST_CHECK;
        loop {
            cx.background_executor().timer(wait).await;
            wait = EVERY;
            // A plain thread, because a download can take minutes and GPUI's workers draw pictures.
            let (tx, rx) = async_channel::bounded(1);
            let spawned = std::thread::Builder::new()
                .name("filefinder-update".into())
                .spawn(move || {
                    let _ = tx.send_blocking(cycle());
                });
            if spawned.is_err() {
                continue;
            }
            let Ok(Some(version)) = rx.recv().await else {
                continue;
            };
            let _ = cx.update(|cx| {
                cx.global_mut::<Update>().ready = Some(version);
                cx.refresh_windows();
            });
            // Nothing more to do until the restart this prompt asks for.
            break;
        }
    })
    .detach();
}

/// "0.10.2" -> (0, 10, 2); anything else is unknown.
fn parse(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.trim().trim_start_matches('v').split('.');
    let mut next = || parts.next().and_then(|p| p.parse::<u32>().ok());
    Some((next()?, next()?, next().unwrap_or(0)))
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    matches!((parse(candidate), parse(current)), (Some(a), Some(b)) if a > b)
}

fn installed() -> Option<String> {
    let out = Command::new(INSTALLED_CLI)
        .arg("--version")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text.lines().next()?.trim().to_string();
    parse(&version).map(|_| version)
}

/// The private repository answers only a signed-in `gh`; a public one needs no token.
fn token() -> String {
    Command::new("gh")
        .args(["auth", "token"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Runs the helper with the token on stdin; Ok(true) when it did its job, Ok(false) for nothing newer.
fn helper(mut command: Command, token: &str) -> Result<bool, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{token}");
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(3) => Ok(false),
        _ => Err(String::from_utf8_lossy(&out.stderr).trim().to_string()),
    }
}

/// One check: the version to restart into, once one is installed.
fn cycle() -> Option<String> {
    // Already updated, by an earlier cycle in another window's process or by the package manager.
    if let Some(on_disk) = installed().filter(|v| is_newer(v, RUNNING)) {
        return Some(on_disk);
    }
    let token = token();
    let mut check = Command::new(HELPER);
    check.arg("check");
    match helper(check, &token) {
        Ok(true) => {}
        Ok(false) => return None,
        Err(error) => {
            eprintln!("filefinder: update check failed: {error}");
            return None;
        }
    }
    let mut install = Command::new("pkexec");
    install.args(["--disable-internal-agent", HELPER, "install"]);
    if let Err(error) = helper(install, &token) {
        eprintln!("filefinder: update install failed: {error}");
        return None;
    }
    installed().filter(|v| is_newer(v, RUNNING))
}

/// Starts the installed filefinder in `folder`, detached from this process, which then quits.
pub fn relaunch(folder: &str) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    let mut command = Command::new(INSTALLED_CLI);
    command.arg("--gui");
    if !folder.is_empty() && Path::new(folder).is_dir() {
        command.arg(folder);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_numerically() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(is_newer("v0.3.0", "0.2.0"));
        assert!(is_newer("1.0", "0.9.9"));
        assert!(!is_newer("0.2.0", "0.2.0"));
        assert!(!is_newer("0.1.9", "0.2.0"));
        assert!(!is_newer("garbage", "0.2.0"));
    }

    #[test]
    fn a_development_build_never_updates() {
        // Test binaries live under target/, never at /usr/bin/filefinder-gui.
        assert!(!enabled());
    }
}
