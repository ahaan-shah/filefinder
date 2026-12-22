// The two ways a file leaves this machine for another device of the person's: LocalSend and Taildrop. Both are
// asked the same two things here, which devices are there and send these files to that one, and both answer on
// the same two lines, told apart by `via`.
use super::localsend::{self, Progress};
use super::opsreq::OpMsg;
use super::taildrop;
use crate::json::escape;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Via {
    LocalSend,
    Taildrop,
}

// How often a running send may redraw its row.
const REPORT: Duration = Duration::from_millis(120);

impl Via {
    // An older client names no way at all, and meant LocalSend.
    pub fn named(name: &str) -> Option<Self> {
        match name {
            "" | "localsend" => Some(Self::LocalSend),
            "taildrop" => Some(Self::Taildrop),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::LocalSend => "localsend",
            Self::Taildrop => "taildrop",
        }
    }

    pub fn send(self, peer: &str, paths: &[String], cancel: &AtomicBool, job: usize, tx: &Sender<OpMsg>) -> Result<(), String> {
        let mut last: Option<(Instant, usize)> = None;
        let report = |now: Progress<'_>| {
            if last.is_some_and(|(at, done)| done == now.done && at.elapsed() < REPORT) {
                return;
            }
            last = Some((Instant::now(), now.done));
            let _ = tx.send(OpMsg::JobEntries {
                id: job,
                done: now.done,
                total: now.total,
                file: now.file.to_string(),
                bytes: now.bytes,
                total_bytes: now.total_bytes,
                item_bytes: 0,
            });
        };
        match self {
            Self::LocalSend => localsend::send(peer, paths, cancel, report),
            Self::Taildrop => taildrop::send(peer, paths, cancel, report),
        }
    }

    // Sample: {"t":"localsendpeers","via":"localsend","id":3,"looking":false,"peers":[{"id":"<fingerprint>","name":"Clean Lemon","address":"192.168.21.23"}],"reason":""}
    fn peers_line(self, id: usize, looking: bool, rows: &[String], reason: &str) -> String {
        format!(
            r#"{{"t":"localsendpeers","via":"{}","id":{id},"looking":{looking},"peers":[{}],"reason":"{}"}}"#,
            self.name(),
            rows.join(","),
            escape(reason)
        )
    }

    /// Looks for devices, one line each time the list grows and a last one when the look is over.
    fn look(self, id: usize, mut say: impl FnMut(String)) {
        let row = |id: &str, name: &str, address: &str| {
            format!(r#"{{"id":"{}","name":"{}","address":"{}"}}"#, escape(id), escape(name), escape(address))
        };
        let near = |found: &[localsend::Device]| -> Vec<String> {
            found.iter().map(|d| row(&d.id, &d.name, &d.address.ip().to_string())).collect()
        };
        let answer = match self {
            Self::LocalSend => localsend::devices(|found| say(self.peers_line(id, true, &near(found), "")))
                .map(|(found, reason)| (near(&found), reason)),
            Self::Taildrop => taildrop::devices()
                .map(|(found, reason)| (found.iter().map(|p| row(&p.id, &p.label, &p.address)).collect(), reason)),
        };
        let (rows, reason) = answer.unwrap_or_else(|reason| (Vec::new(), reason));
        say(self.peers_line(id, false, &rows, &reason));
    }

    pub fn sent_line(self, id: usize, error: &str) -> String {
        format!(
            r#"{{"t":"localsendsent","via":"{}","id":{id},"ok":{},"reason":"{}"}}"#,
            self.name(),
            error.is_empty(),
            escape(error)
        )
    }
}

/// Looks for devices off the request thread; a look takes a second or two.
pub fn look(via: Via, id: usize, replies: Sender<OpMsg>) {
    std::thread::spawn(move || {
        via.look(id, |line| {
            let _ = replies.send(OpMsg::Meta { line });
        });
    });
}
