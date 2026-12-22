// Finds LocalSend devices on this network by asking for them: every address beside this one is tried on the
// app's port, and each that answers is asked its name over TLS. Everything here goes out. No port is opened, so
// a firewall has nothing to let in, and nothing is announced, so no other device learns this one is looking.
use super::link::{fingerprint, Link, Trust};
use crate::jsondoc::{self, Json};
use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(super) const PORT: u16 = 53317;
// A phone asleep on Wi-Fi can take most of a second to notice it was called.
const KNOCK: Duration = Duration::from_millis(1000);
const ASK: Duration = Duration::from_millis(1500);
// Bounds on how much of a network is tried, and on what it can make this process hold.
const MAX_ADDRESSES: usize = 512;
const MAX_DEVICES: usize = 32;
const MAX_ALIAS: usize = 48;

/// One device that can take files: `id` is the SHA-256 of its certificate, which a send then insists on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub address: SocketAddrV4,
}

#[derive(Debug, Default)]
pub struct Found {
    pub devices: Vec<Device>,
    /// Something answered on the port without encryption, which is never sent to.
    pub unencrypted: bool,
}

/// What this machine calls itself on the receiving screen.
pub(super) fn alias() -> String {
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    match clean(&host) {
        host if host.is_empty() => "filefinder".into(),
        host => format!("{host} (filefinder)"),
    }
}

/// The `info` object a transfer request opens with.
pub(super) fn info(fingerprint: &str) -> String {
    format!(
        r#"{{"alias":"{}","version":"2.1","deviceModel":"Linux","deviceType":"desktop","fingerprint":"{fingerprint}","port":{PORT},"protocol":"https","download":false}}"#,
        crate::json::escape(&alias()),
    )
}

/// A name from the network, safe to draw: no control or direction-changing characters, one line, bounded.
pub(super) fn clean(name: &str) -> String {
    let kept: String = name
        .chars()
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .filter(|c| {
            !c.is_control()
                && !matches!(*c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
        })
        .take(MAX_ALIAS)
        .collect();
    kept.trim().to_string()
}

/// The addresses beside one of this machine's own: its whole network, or the 256 around it on a larger one.
pub(super) fn neighbours(own: Ipv4Addr, mask: Ipv4Addr) -> impl Iterator<Item = Ipv4Addr> {
    let (own, mask) = (u32::from(own), u32::from(mask) | 0xffff_ff00);
    // The first and last address of a network belong to no device.
    (own & mask..=own | !mask).filter(move |at| *at != own & mask && *at != own | !mask).map(Ipv4Addr::from)
}

// Only addresses a home or office network hands out are ever tried.
fn local(address: Ipv4Addr) -> bool {
    address.is_private() || address.is_link_local()
}

/// Asks one device for its name. None when it is no LocalSend, Err when it answers without encryption.
pub(super) fn ask(socket: TcpStream, address: SocketAddrV4) -> Result<Option<Device>, ()> {
    let still = AtomicBool::new(false);
    let mut link = match Link::over(socket, address, &address.ip().to_string(), Trust::FirstMeeting, ASK, &still) {
        Ok(link) => link,
        Err(error) => return if error.plain { Err(()) } else { Ok(None) },
    };
    let Some(certificate) = link.certificate() else { return Ok(None) };
    let id = fingerprint(&certificate);
    let answer = link.get("/api/localsend/v2/info").and_then(|()| link.answer(ASK));
    let named = answer.ok().filter(|answer| answer.status == 200).and_then(|answer| {
        let doc = jsondoc::parse(std::str::from_utf8(&answer.body).ok()?).ok()?;
        doc.get("alias").and_then(Json::as_str).map(clean)
    });
    Ok(named.map(|name| Device { id, name: if name.is_empty() { address.ip().to_string() } else { name }, address }))
}

/// Looks once, calling `heard` with the list each time it grows. `include_self` is for the end-to-end test,
/// whose LocalSend runs on this same machine.
pub fn look(include_self: bool, mut heard: impl FnMut(&[Device])) -> Result<Found, String> {
    let networks: Vec<_> = net::addresses().into_iter().filter(|(own, _)| local(*own)).collect();
    if networks.is_empty() {
        return Err("this computer is not on a network".into());
    }
    let own: Vec<Ipv4Addr> = networks.iter().map(|(own, _)| *own).collect();
    let mut addresses: Vec<Ipv4Addr> = networks
        .iter()
        .flat_map(|(own, mask)| neighbours(*own, *mask))
        .filter(|address| include_self || !own.contains(address))
        .collect();
    addresses.truncate(MAX_ADDRESSES);
    let (say, answers) = mpsc::channel();
    let mut asked = 0;
    let mut found = Found::default();
    let mut take = |answer: Result<Option<Device>, ()>, found: &mut Found| match answer {
        Ok(Some(device)) if !found.devices.iter().any(|held| held.id == device.id) => {
            found.devices.push(device);
            found.devices.sort_by(|a, b| {
                a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.address.cmp(&b.address))
            });
            heard(&found.devices);
        }
        Err(()) => found.unencrypted = true,
        _ => {}
    };
    net::knock(&addresses, PORT, KNOCK, |socket, address| {
        if asked < MAX_DEVICES {
            asked += 1;
            let say = say.clone();
            std::thread::spawn(move || {
                let _ = say.send(ask(socket, SocketAddrV4::new(address, PORT)));
            });
        }
    }, || {
        for answer in answers.try_iter() {
            take(answer, &mut found);
        }
    });
    drop(say);
    let until = Instant::now() + ASK * 2;
    while let Ok(answer) = answers.recv_timeout(until.saturating_duration_since(Instant::now())) {
        take(answer, &mut found);
    }
    Ok(found)
}

/// The socket calls std has no name for: this machine's own networks, and many connections tried at once.
mod net {
    use super::*;
    use crate::backend::child::{poll, PollFd};
    use std::ffi::c_void;
    use std::io::Error;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    const AF_INET: u16 = 2;
    // SOCK_STREAM | SOCK_NONBLOCK | SOCK_CLOEXEC.
    const STREAM: i32 = 1 | 0o4000 | 0o2000000;
    const SOL_SOCKET: i32 = 1;
    const SO_ERROR: i32 = 4;
    const EINPROGRESS: i32 = 115;
    const POLLOUT: i16 = 4;
    const IFF_UP: u32 = 0x1;
    const IFF_LOOPBACK: u32 = 0x8;
    const IFF_POINTOPOINT: u32 = 0x10;
    const IFF_RUNNING: u32 = 0x40;
    // Few enough open at once to stay well under the usual limit of 1,024 descriptors.
    const AT_ONCE: usize = 256;
    const TICK_MS: i32 = 25;

    // struct sockaddr_in; port and address are in network order.
    #[repr(C)]
    struct SockAddrIn {
        family: u16,
        port: [u8; 2],
        address: [u8; 4],
        zero: [u8; 8],
    }

    #[repr(C)]
    struct IfAddrs {
        next: *mut IfAddrs,
        name: *const std::os::raw::c_char,
        flags: u32,
        address: *const SockAddrIn,
        netmask: *const SockAddrIn,
        destination: *const c_void,
        data: *const c_void,
    }

    // std already links the system libc, so these are declared the way src/backend/child.rs declares its own.
    extern "C" {
        fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
        fn connect(fd: i32, address: *const SockAddrIn, len: u32) -> i32;
        fn getsockopt(fd: i32, level: i32, name: i32, value: *mut c_void, len: *mut u32) -> i32;
        fn getifaddrs(list: *mut *mut IfAddrs) -> i32;
        fn freeifaddrs(list: *mut IfAddrs);
    }

    /// The IPv4 address and mask of every network this machine is on; loopback and VPN tunnels carry no LocalSend.
    pub fn addresses() -> Vec<(Ipv4Addr, Ipv4Addr)> {
        let mut head: *mut IfAddrs = std::ptr::null_mut();
        if unsafe { getifaddrs(&mut head) } < 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut at = head;
        while !at.is_null() {
            let entry = unsafe { &*at };
            at = entry.next;
            let usable = entry.flags & (IFF_UP | IFF_RUNNING) == IFF_UP | IFF_RUNNING
                && entry.flags & (IFF_LOOPBACK | IFF_POINTOPOINT) == 0;
            if !usable
                || entry.address.is_null()
                || entry.netmask.is_null()
                || unsafe { (*entry.address).family } != AF_INET
            {
                continue;
            }
            let pair = unsafe { (Ipv4Addr::from((*entry.address).address), Ipv4Addr::from((*entry.netmask).address)) };
            if !out.contains(&pair) {
                out.push(pair);
            }
        }
        unsafe { freeifaddrs(head) };
        out
    }

    fn start(address: Ipv4Addr, port: u16) -> Option<OwnedFd> {
        let raw = unsafe { socket(AF_INET as i32, STREAM, 0) };
        if raw < 0 {
            return None;
        }
        let owned = unsafe { OwnedFd::from_raw_fd(raw) };
        let to = SockAddrIn { family: AF_INET, port: port.to_be_bytes(), address: address.octets(), zero: [0; 8] };
        let begun = unsafe { connect(raw, &to, std::mem::size_of::<SockAddrIn>() as u32) };
        (begun == 0 || Error::last_os_error().raw_os_error() == Some(EINPROGRESS)).then_some(owned)
    }

    fn joined(fd: &OwnedFd) -> bool {
        let mut fault: i32 = -1;
        let mut size = std::mem::size_of::<i32>() as u32;
        let read = unsafe { getsockopt(fd.as_raw_fd(), SOL_SOCKET, SO_ERROR, (&mut fault as *mut i32).cast(), &mut size) };
        read == 0 && fault == 0
    }

    /// Tries the port on every address, `limit` for each group of them; `opened` gets each one that answers, and
    /// `meanwhile` runs between looks.
    pub fn knock(
        addresses: &[Ipv4Addr],
        port: u16,
        limit: Duration,
        mut opened: impl FnMut(TcpStream, Ipv4Addr),
        mut meanwhile: impl FnMut(),
    ) {
        for group in addresses.chunks(AT_ONCE) {
            let mut waiting: Vec<(OwnedFd, Ipv4Addr)> =
                group.iter().filter_map(|address| Some((start(*address, port)?, *address))).collect();
            let until = Instant::now() + limit;
            while !waiting.is_empty() && Instant::now() < until {
                let mut polled: Vec<PollFd> =
                    waiting.iter().map(|(fd, _)| PollFd { fd: fd.as_raw_fd(), events: POLLOUT, revents: 0 }).collect();
                let ready = unsafe { poll(polled.as_mut_ptr(), polled.len(), TICK_MS) };
                meanwhile();
                if ready <= 0 {
                    continue;
                }
                let mut still = Vec::with_capacity(waiting.len());
                for ((fd, address), state) in waiting.into_iter().zip(&polled) {
                    if state.revents == 0 {
                        still.push((fd, address));
                    } else if joined(&fd) {
                        let socket = TcpStream::from(fd);
                        if socket.set_nonblocking(false).is_ok() {
                            opened(socket, address);
                        }
                    }
                }
                waiting = still;
            }
        }
        meanwhile();
    }
}
