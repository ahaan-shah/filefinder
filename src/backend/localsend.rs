// Sends files to LocalSend devices on this network, speaking the app's own protocol (v2) from here: find the
// devices, ask one to take the files, and stream them once a person there has said yes. Every byte goes over
// TLS held to the certificate that device showed when it was found (localsend/link.rs), a device with encryption
// switched off is never offered, and no port is opened on this machine.
mod discover;
mod files;
mod identity;
mod link;
#[cfg(test)]
mod tests;

pub use discover::Device;

use crate::jsondoc::{self, Json};
use link::{Link, CANCELLED, STALLED};
use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

// The other side waits for a person to press Accept.
const ACCEPT: Duration = Duration::from_secs(180);
const CHUNK: usize = 256 * 1024;

/// How far a send has got, for the operations row.
pub struct Progress<'a> {
    pub done: usize,
    pub total: usize,
    pub file: &'a str,
    pub bytes: u64,
    pub total_bytes: u64,
}

// The last look's devices, so a send goes to exactly the one the menu offered, held to the certificate it showed.
static KNOWN: Mutex<Vec<Device>> = Mutex::new(Vec::new());

fn known() -> std::sync::MutexGuard<'static, Vec<Device>> {
    KNOWN.lock().unwrap_or_else(|held| held.into_inner())
}

/// The devices answering right now, and the reason when there are none; `heard` gets the list as it grows.
pub fn devices(heard: impl FnMut(&[Device])) -> Result<(Vec<Device>, String), String> {
    let found = discover::look(false, heard)?;
    let reason = match (found.devices.is_empty(), found.unencrypted) {
        (false, _) => "",
        (true, true) => "a device here has encryption turned off",
        (true, false) => "no devices found, is LocalSend open on the other one?",
    };
    known().clone_from(&found.devices);
    Ok((found.devices, reason.into()))
}

fn device(id: &str) -> Result<Device, String> {
    let held = |devices: &[Device]| devices.iter().find(|device| device.id == id).cloned();
    if let Some(device) = held(&known()) {
        return Ok(device);
    }
    held(&devices(|_| ())?.0).ok_or_else(|| "That device is not answering on this network any more.".into())
}

pub fn send(
    id: &str,
    paths: &[String],
    cancel: &AtomicBool,
    progress: impl FnMut(Progress<'_>),
) -> Result<(), String> {
    if paths.is_empty() {
        return Err("LocalSend was given nothing to send.".into());
    }
    transfer(&device(id)?, &files::gather(paths)?, cancel, progress)
}

fn encoded(text: &str) -> String {
    text.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

fn transfer(
    device: &Device,
    items: &[files::Item],
    cancel: &AtomicBool,
    mut progress: impl FnMut(Progress<'_>),
) -> Result<(), String> {
    let name = &device.name;
    let mut link = Link::connect(device, cancel)?;
    let rows: Vec<String> = items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            format!(
                r#""{index}":{{"id":"{index}","fileName":"{}","size":{},"fileType":"{}"}}"#,
                crate::json::escape(&item.name),
                item.size,
                item.kind()
            )
        })
        .collect();
    let body = format!(r#"{{"info":{},"files":{{{}}}}}"#, discover::info(&identity::own()?.fingerprint()), rows.join(","));
    let failed = |reason: String| {
        if reason == CANCELLED {
            reason
        } else {
            format!("{name} could not be sent to: {}.", reason.trim_end_matches('.'))
        }
    };
    link.head("/api/localsend/v2/prepare-upload", "application/json", body.len() as u64).map_err(failed)?;
    link.write(body.as_bytes()).map_err(failed)?;
    let answer = link.answer(ACCEPT).map_err(|reason| match reason.as_str() {
        "it did not answer in time" => format!("{name} did not accept the files."),
        _ => failed(reason),
    })?;
    match answer.status {
        200 => {}
        // The other side already has everything, or was sent text only.
        204 => return Ok(()),
        401 => return Err(format!("{name} asks for a PIN, which only the LocalSend app can enter.")),
        403 => return Err(format!("{name} declined the files.")),
        409 => return Err(format!("{name} is busy with another transfer.")),
        429 => return Err(format!("{name} is refusing more requests for now.")),
        code => return Err(format!("{name} refused the files (error {code}).")),
    }
    let doc = std::str::from_utf8(&answer.body).ok().and_then(|text| jsondoc::parse(text).ok());
    let session = doc.as_ref().and_then(|doc| doc.get("sessionId")).and_then(Json::as_str).unwrap_or_default();
    let tokens = doc.as_ref().and_then(|doc| doc.get("files")).and_then(Json::as_object);
    let (Some(tokens), false) = (tokens, session.is_empty()) else {
        return Err(failed("its answer could not be read".into()));
    };
    let accepted: Vec<(usize, &str)> = tokens
        .iter()
        .filter_map(|(id, token)| Some((id.parse().ok().filter(|at| *at < items.len())?, token.as_str()?)))
        .collect();
    if accepted.is_empty() {
        return Err(format!("{name} declined the files."));
    }
    let total_bytes = accepted.iter().map(|(at, _)| items[*at].size).sum();
    let mut before = 0;
    for (done, (at, token)) in accepted.iter().enumerate() {
        let item = &items[*at];
        let path = format!(
            "/api/localsend/v2/upload?sessionId={}&fileId={at}&token={}",
            encoded(session),
            encoded(token)
        );
        let sent = upload(&mut link, device, cancel, item, &path, |bytes| {
            progress(Progress {
                done,
                total: accepted.len(),
                file: &item.name,
                bytes: before + bytes,
                total_bytes,
            })
        });
        if let Err(reason) = sent {
            // Told on a connection of its own, as this one may be halfway through a file.
            give_up(device, session);
            return Err(failed(reason));
        }
        before += item.size;
    }
    Ok(())
}

fn upload<'a>(
    link: &mut Link<'a>,
    device: &Device,
    cancel: &'a AtomicBool,
    item: &files::Item,
    path: &str,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut file = item.open()?;
    if !link.open {
        *link = Link::connect(device, cancel)?;
    }
    progress(0);
    // A kept connection the device has quietly closed is only noticed here, before a byte of the file is out.
    if link.head(path, item.kind(), item.size).is_err() {
        if cancel.load(Ordering::Relaxed) {
            return Err(CANCELLED.into());
        }
        *link = Link::connect(device, cancel)?;
        link.head(path, item.kind(), item.size)?;
    }
    let mut chunk = vec![0u8; CHUNK.min(item.size.max(1) as usize)];
    let mut sent = 0;
    let mut cut = None;
    while sent < item.size {
        let want = (item.size - sent).min(chunk.len() as u64) as usize;
        let size = file
            .read(&mut chunk[..want])
            .map_err(|error| format!("{} could not be read: {}", item.name, crate::error::io_message(&error)))?;
        if size == 0 {
            link.open = false;
            return Err(format!("{} changed while it was being sent", item.name));
        }
        if let Err(reason) = link.write(&chunk[..size]) {
            if reason == CANCELLED {
                return Err(reason);
            }
            // The device closed mid-file; its own answer says why better than the broken pipe does.
            cut = Some(reason);
            break;
        }
        sent += size as u64;
        progress(sent);
    }
    let answer = link.answer(STALLED);
    if let Some(reason) = cut {
        link.open = false;
        return Err(match answer {
            Ok(answer) => refused(answer.status),
            Err(_) => reason,
        });
    }
    match answer?.status {
        200 | 204 => Ok(()),
        code => Err(refused(code)),
    }
}

fn refused(code: u16) -> String {
    match code {
        403 => "it stopped accepting files".into(),
        409 => "it is busy with another transfer".into(),
        422 => "a file arrived damaged".into(),
        code => format!("it stopped with error {code}"),
    }
}

// Best effort: the other side also ends the session itself when nothing more arrives.
fn give_up(device: &Device, session: &str) {
    let still = AtomicBool::new(false);
    if let Ok(mut link) = Link::connect(device, &still) {
        let path = format!("/api/localsend/v2/cancel?sessionId={}", encoded(session));
        if link.head(&path, "application/json", 0).is_ok() {
            let _ = link.answer(Duration::from_secs(2));
        }
    }
}
