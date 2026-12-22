// Sends files over Taildrop with Tailscale's own command. It is run by its full path with plain arguments, never
// through a shell, and only ever to a device this account's own daemon lists as able to take files right now:
// the list is read again at the moment of sending, and the address used is the one the daemon gave.
use super::localsend::Progress;
use filefinder::ui_logic_sd1::taildrop::{self as logic, Peer};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

// Where packages put it. PATH is not searched, so nothing in a home folder can stand in for it.
const PROGRAMS: [&str; 2] = ["/usr/bin/tailscale", "/usr/local/bin/tailscale"];
const STATUS_LIMIT: Duration = Duration::from_secs(5);
const MAX_STATUS: u64 = 8 * 1024 * 1024;
const MAX_ERROR: u64 = 8 * 1024;
const TICK: Duration = Duration::from_millis(100);
const SIGKILL: i32 = 9;

pub fn program() -> Option<&'static str> {
    PROGRAMS.into_iter().find(|path| {
        Path::new(path).metadata().is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    })
}

fn stop(child: &mut Child) {
    let _ = crate::procsignal::signal_group(child.id() as i32, SIGKILL);
    let _ = child.kill();
    let _ = child.wait();
}

// A pipe read on its own thread, bounded, so a child that talks a lot can neither block nor fill memory.
fn drain(pipe: Option<impl Read + Send + 'static>, limit: u64) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut held = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.by_ref().take(limit).read_to_end(&mut held);
            let _ = std::io::copy(&mut pipe, &mut std::io::sink());
        }
        String::from_utf8_lossy(&held).into_owned()
    })
}

struct Ran {
    code: i32,
    out: String,
    error: String,
}

fn run(program: &str, args: &[String], limit: Option<Duration>, cancel: &AtomicBool) -> Result<Ran, String> {
    let mut child = super::locale::command(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(|error| format!("Tailscale could not start: {}.", crate::error::io_message(&error)))?;
    let out = drain(child.stdout.take(), MAX_STATUS);
    let error = drain(child.stderr.take(), MAX_ERROR);
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(error) => {
                stop(&mut child);
                return Err(format!("Tailscale stopped: {}.", crate::error::io_message(&error)));
            }
        }
        if cancel.load(Ordering::Relaxed) {
            stop(&mut child);
            return Err("Send cancelled.".into());
        }
        if limit.is_some_and(|limit| started.elapsed() >= limit) {
            stop(&mut child);
            return Err("Tailscale did not answer in time.".into());
        }
        std::thread::sleep(TICK);
    };
    Ok(Ran {
        code: status.code().unwrap_or(-1),
        out: out.join().unwrap_or_default(),
        error: error.join().unwrap_or_default(),
    })
}

fn look(program: &str) -> Result<logic::Status, String> {
    let ran = run(program, &["status".into(), "--json".into()], Some(STATUS_LIMIT), &AtomicBool::new(false))?;
    Ok(logic::status(&ran.out, ran.code, &ran.error))
}

/// The devices that can take a file now, and the reason when there are none.
pub fn devices() -> Result<(Vec<Peer>, String), String> {
    let program = program().ok_or("Tailscale is not installed.")?;
    let status = look(program)?;
    let reason = match status.code.as_str() {
        "" => String::new(),
        "signedOut" => "Tailscale is signed out".into(),
        "stopped" => "Tailscale is off".into(),
        "disabled" => "file sharing is off for this Tailscale account".into(),
        "noPeers" if !status.away.is_empty() => format!("{} is offline", status.away),
        "noPeers" => "none of your devices are online".into(),
        _ if !status.reason.is_empty() => status.reason,
        _ => "Tailscale could not be checked".into(),
    };
    Ok((status.peers, reason))
}

/// The arguments of one send; `--` ends the options, so no name can be read as one.
fn arguments(paths: &[String], address: &str) -> Vec<String> {
    let mut args: Vec<String> = ["file", "cp", "--update-interval=0", "--"].map(String::from).into();
    args.extend(paths.iter().cloned());
    args.push(format!("{address}:"));
    args
}

pub fn send(
    id: &str,
    paths: &[String],
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress<'_>),
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("Taildrop was given nothing to send.".into());
    }
    let mut total_bytes = 0;
    for path in paths {
        let path = Path::new(path);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let meta = path.metadata().map_err(|error| format!("{name} could not be read: {}.", crate::error::io_message(&error)))?;
        if !path.is_absolute() {
            return Err("Taildrop was given a path it cannot send.".into());
        }
        if meta.is_dir() {
            return Err(format!("Taildrop cannot send folders. Compress {name} first."));
        }
        if !meta.is_file() {
            return Err(format!("{name} is not a file."));
        }
        total_bytes += meta.len();
    }
    let program = program().ok_or("Tailscale is not installed.")?;
    let status = look(program)?;
    let peer = logic::by_id(&status.peers, id).ok_or("That device is not online any more.")?;
    let first = paths[0].rsplit('/').next().unwrap_or_default();
    progress(Progress { done: 0, total: paths.len(), file: first, bytes: 0, total_bytes });
    let ran = run(program, &arguments(paths, &peer.address), None, cancel)?;
    if ran.code == 0 {
        return Ok(());
    }
    Err(explain(&peer.label, &ran.error))
}

// Sample input: "Access denied: file access denied\n\nUse 'sudo tailscale file cp ...'."
fn explain(peer: &str, error: &str) -> String {
    let said = error.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or_default();
    if error.contains("ccess denied") {
        return "Tailscale does not let this user send files yet. Run once: sudo tailscale set --operator=$USER".into();
    }
    if said.is_empty() {
        return format!("Taildrop could not send to {peer}.");
    }
    format!("Taildrop could not send to {peer}: {}.", said.trim_end_matches('.'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostile_name_stays_one_argument_after_the_options_end() {
        let paths = ["/home/a/--targets".to_string(), "/home/a/$(reboot); x".to_string()];
        assert_eq!(
            arguments(&paths, "100.64.0.9"),
            ["file", "cp", "--update-interval=0", "--", "/home/a/--targets", "/home/a/$(reboot); x", "100.64.0.9:"]
        );
    }

    #[test]
    fn folders_and_nothing_are_refused_before_tailscale_runs() {
        let dir = crate::backend::testdir::TestDir::new("taildrop-folder");
        let folder = dir.dir("photos").to_string_lossy().into_owned();
        let still = AtomicBool::new(false);
        let refusal = send("nodekey:x", &[folder], &still, |_| panic!("nothing was started")).unwrap_err();
        assert_eq!(refusal, "Taildrop cannot send folders. Compress photos first.");
        assert!(send("nodekey:x", &[], &still, |_| ()).is_err());
    }

    #[test]
    fn a_refusal_reads_as_a_sentence_and_a_missing_right_says_how_to_get_it() {
        assert!(explain("phone", "Access denied: file access denied\n\nUse 'sudo tailscale file cp'.").contains("--operator=$USER"));
        assert_eq!(explain("phone", "\nerror: peer is offline.\n"), "Taildrop could not send to phone: error: peer is offline.");
        assert_eq!(explain("phone", ""), "Taildrop could not send to phone.");
    }

    #[test]
    fn a_child_is_stopped_by_cancel_and_by_its_limit() {
        let sleep = ["60".to_string()];
        let started = Instant::now();
        assert!(run("/usr/bin/sleep", &sleep, None, &AtomicBool::new(true)).is_err());
        assert!(run("/usr/bin/sleep", &sleep, Some(Duration::from_millis(50)), &AtomicBool::new(false)).is_err());
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
