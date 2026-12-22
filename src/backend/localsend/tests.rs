use super::discover::{ask, clean, neighbours, Device};
use super::identity;
use super::link::{fingerprint, read_response};
use super::*;
use crate::backend::testdir::TestDir;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use std::io::Write;
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, Mutex};
use std::time::Instant;

// A self-signed pair made for these tests alone, as the app makes its own.
const CERTIFICATE: &[u8] = include_bytes!("test-cert.der");
const KEY: &[u8] = include_bytes!("test-key.der");

type Seen = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// A device on this machine: answers each request with what `answer` says for its path, and keeps what it was sent.
fn device(answer: impl Fn(&str) -> String + Send + Sync + 'static) -> (Device, Seen) {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let SocketAddr::V4(address) = listener.local_addr().unwrap() else { unreachable!() };
    let seen = Seen::default();
    let (kept, answer) = (seen.clone(), Arc::new(answer));
    std::thread::spawn(move || {
        for socket in listener.incoming().flatten() {
            let (kept, answer) = (kept.clone(), answer.clone());
            std::thread::spawn(move || serve(socket, &kept, &*answer));
        }
    });
    (Device { id: fingerprint(CERTIFICATE), name: "Clean Lemon".into(), address }, seen)
}

fn serve(socket: TcpStream, kept: &Seen, answer: &dyn Fn(&str) -> String) {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(
            vec![CertificateDer::from(CERTIFICATE.to_vec())],
            PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY.to_vec())),
        )
        .unwrap();
    let mut stream = StreamOwned::new(ServerConnection::new(Arc::new(config)).unwrap(), socket);
    loop {
        let mut head = Vec::new();
        let mut byte = [0u8];
        while !head.ends_with(b"\r\n\r\n") {
            match stream.read(&mut byte) {
                Ok(1) => head.push(byte[0]),
                _ => return,
            }
        }
        let head = String::from_utf8(head).unwrap();
        let path = head.split(' ').nth(1).unwrap().to_string();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .and_then(|text| text.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; length];
        if stream.read_exact(&mut body).is_err() {
            return;
        }
        kept.lock().unwrap().push((path.clone(), body));
        if stream.write_all(answer(&path).as_bytes()).and_then(|()| stream.flush()).is_err() {
            return;
        }
    }
}

fn ok(body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}", body.len())
}

fn code(status: u16) -> String {
    format!("HTTP/1.1 {status} No\r\ncontent-length: 0\r\n\r\n")
}

fn yes() -> AtomicBool {
    AtomicBool::new(false)
}

#[test]
fn files_and_a_folder_arrive_whole_with_their_own_tokens() {
    let dir = TestDir::new("localsend-send");
    let photo = dir.file("a photo.jpg", "x".repeat(700_000).as_str());
    let folder = dir.dir("trip");
    dir.file("trip/day \"1\".txt", "hello");
    dir.file("outside", "secret");
    std::os::unix::fs::symlink(dir.join("outside"), folder.join("link")).unwrap();
    let (target, seen) = device(|path| {
        if path.ends_with("prepare-upload") {
            ok(r#"{"sessionId":"s 1","files":{"0":"tok/0","1":"tok1"}}"#)
        } else {
            code(200)
        }
    });
    let items = files::gather(&[photo.to_string_lossy().into(), folder.to_string_lossy().into()]).unwrap();
    let mut last = (0, 0);
    transfer(&target, &items, &yes(), |now| last = (now.bytes, now.total_bytes)).unwrap();
    assert_eq!(last, (700_005, 700_005));
    let seen = seen.lock().unwrap();
    let paths: Vec<_> = seen.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "/api/localsend/v2/prepare-upload",
            "/api/localsend/v2/upload?sessionId=s%201&fileId=0&token=tok%2F0",
            "/api/localsend/v2/upload?sessionId=s%201&fileId=1&token=tok1",
        ]
    );
    let asked = jsondoc::parse(std::str::from_utf8(&seen[0].1).unwrap()).unwrap();
    let files = asked.get("files").unwrap();
    assert_eq!(files.as_object().unwrap().len(), 2, "the link out of the folder is left behind");
    assert_eq!(files.get("0").unwrap().get("fileType").unwrap().as_str(), Some("image/jpeg"));
    assert_eq!(files.get("1").unwrap().get("fileName").unwrap().as_str(), Some("trip/day \"1\".txt"));
    assert_eq!(seen[1].1.len(), 700_000);
    assert_eq!(seen[2].1, b"hello");
}

#[test]
fn a_device_with_another_certificate_is_told_nothing() {
    let dir = TestDir::new("localsend-pin");
    let file = dir.file("private.txt", "private");
    let (mut target, seen) = device(|_| ok("{}"));
    target.id = "0".repeat(64);
    let items = files::gather(&[file.to_string_lossy().into()]).unwrap();
    let refusal = transfer(&target, &items, &yes(), |_| ()).unwrap_err();
    assert_eq!(refusal, "Clean Lemon did not prove it is that device, so nothing was sent.");
    assert!(seen.lock().unwrap().is_empty(), "not even the file's name left this machine");
}

#[test]
fn each_refusal_says_what_the_other_side_did() {
    let dir = TestDir::new("localsend-refusals");
    let items = files::gather(&[dir.file("a", "a").to_string_lossy().into()]).unwrap();
    for (status, says) in [(401, "PIN"), (403, "declined"), (409, "busy"), (429, "more requests"), (500, "error 500")] {
        let (target, _) = device(move |_| code(status));
        let refusal = transfer(&target, &items, &yes(), |_| ()).unwrap_err();
        assert!(refusal.starts_with("Clean Lemon ") && refusal.contains(says), "{refusal}");
    }
    let (target, _) = device(|_| code(204));
    assert_eq!(transfer(&target, &items, &yes(), |_| ()), Ok(()));
}

#[test]
fn a_refused_file_ends_the_session_on_the_other_side() {
    let dir = TestDir::new("localsend-midway");
    let items = files::gather(&[dir.file("a", "a").to_string_lossy().into()]).unwrap();
    let (target, seen) = device(|path| match path {
        path if path.ends_with("prepare-upload") => ok(r#"{"sessionId":"s","files":{"0":"t"}}"#),
        path if path.contains("/upload") => code(422),
        _ => code(200),
    });
    let refusal = transfer(&target, &items, &yes(), |_| ()).unwrap_err();
    assert!(refusal.contains("arrived damaged"), "{refusal}");
    assert_eq!(seen.lock().unwrap().last().unwrap().0, "/api/localsend/v2/cancel?sessionId=s");
}

#[test]
fn cancelling_while_the_other_side_decides_stops_at_once() {
    let dir = TestDir::new("localsend-cancel");
    let items = files::gather(&[dir.file("a", "a").to_string_lossy().into()]).unwrap();
    let (target, _) = device(|_| {
        std::thread::sleep(Duration::from_secs(20));
        code(200)
    });
    let cancel = Arc::new(AtomicBool::new(false));
    let press = cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        press.store(true, Ordering::Relaxed);
    });
    let started = Instant::now();
    assert_eq!(transfer(&target, &items, &cancel, |_| ()).unwrap_err(), "Send cancelled.");
    assert!(started.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_file_swapped_after_it_was_listed_is_not_sent() {
    let dir = TestDir::new("localsend-swap");
    let file = dir.file("a.txt", "mine");
    let items = files::gather(&[file.to_string_lossy().into()]).unwrap();
    std::fs::rename(&file, dir.join("old.txt")).unwrap();
    dir.file("a.txt", "swap");
    assert!(items[0].open().unwrap_err().contains("changed before it could be sent"));
}

#[test]
fn asking_a_device_reads_its_name_and_remembers_its_certificate() {
    let met = |target: &Device| ask(TcpStream::connect(target.address).unwrap(), target.address);
    let (target, seen) = device(|_| ok(r#"{"alias":"Nice\u202e Orange","fingerprint":"a claim nobody checks"}"#));
    let found = met(&target).unwrap().unwrap();
    assert_eq!((found.name.as_str(), &found.id, found.address), ("Nice Orange", &target.id, target.address));
    assert_eq!(seen.lock().unwrap()[0].0, "/api/localsend/v2/info");
    let (target, _) = device(|_| code(404));
    assert_eq!(met(&target), Ok(None), "something else on that port is not a device");
}

#[test]
fn a_device_without_encryption_is_noticed_and_never_offered() {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let SocketAddr::V4(address) = listener.local_addr().unwrap() else { unreachable!() };
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let _ = socket.read(&mut [0; 2048]);
        let _ = socket.write_all(b"HTTP/1.1 400 Bad Request\r\ncontent-length: 0\r\n\r\n");
    });
    assert_eq!(ask(TcpStream::connect(address).unwrap(), address), Err(()));
}

#[test]
fn only_the_addresses_beside_this_one_are_tried() {
    let around = |own: [u8; 4], mask: [u8; 4]| neighbours(own.into(), mask.into()).map(|at| at.octets()).collect::<Vec<_>>();
    let small = around([172, 20, 10, 2], [255, 255, 255, 240]);
    assert_eq!((small.len(), small[0], small[13]), (14, [172, 20, 10, 1], [172, 20, 10, 14]));
    let wide = around([10, 1, 2, 3], [255, 0, 0, 0]);
    assert_eq!((wide.len(), wide[0], wide[253]), (254, [10, 1, 2, 1], [10, 1, 2, 254]));
}

#[test]
fn this_computers_key_is_kept_private_and_refused_once_it_was_not() {
    let dir = TestDir::new("localsend-identity");
    let path = dir.join("state/localsend-identity");
    let made = identity::make().unwrap();
    identity::save(&path, &made).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(identity::load(&path).unwrap().fingerprint(), made.fingerprint());
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(identity::load(&path).is_none(), "others could read it");
    std::fs::write(&path, b"\xff\xff\xff\xffjunk").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert!(identity::load(&path).is_none());
}

#[test]
fn a_name_from_the_network_cannot_hide_or_reverse_itself() {
    assert_eq!(clean("Nice\u{202e}Orange\n\u{7}  "), "NiceOrange");
    assert_eq!(clean(&"a".repeat(500)).len(), 48);
}

#[test]
fn answers_are_read_by_length_by_chunk_and_never_without_bound() {
    let read = |text: &str| {
        let mut rest = text.as_bytes().to_vec();
        read_response(move |into| {
            let size = rest.len().min(into.len()).min(7);
            into[..size].copy_from_slice(&rest[..size]);
            rest.drain(..size);
            Ok(size)
        })
    };
    let (answer, keep) = read("HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nabcd\r\n2;x=1\r\nef\r\n0\r\n\r\n").unwrap();
    assert_eq!((answer.status, answer.body.as_slice(), keep), (200, &b"abcdef"[..], true));
    let (answer, keep) = read("HTTP/1.1 100 Continue\r\n\r\nHTTP/1.1 403 No\r\nConnection: close\r\nContent-Length: 2\r\n\r\nno").unwrap();
    assert_eq!((answer.status, answer.body.as_slice(), keep), (403, &b"no"[..], false));
    for bad in ["", "junk\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 99999999999\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nshort",
                "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nffffffffff\r\n"] {
        assert!(read(bad).is_err(), "{bad:?}");
    }
}

// Run by hand against the real app on this machine: FILEFINDER_LOCALSEND_E2E=<file or folder> cargo test -- --ignored.
#[test]
#[ignore = "needs a running LocalSend app that accepts files by itself"]
fn the_real_app_takes_a_send() {
    let path = std::env::var("FILEFINDER_LOCALSEND_E2E").expect("a path to send");
    let started = Instant::now();
    let found = discover::look(true, |_| ()).unwrap();
    println!("look took {:?}: {:?}", started.elapsed(), found);
    let target = found.devices.first().expect("the app answered");
    let started = Instant::now();
    transfer(target, &files::gather(&[path]).unwrap(), &yes(), |_| ()).unwrap();
    println!("send took {:?}", started.elapsed());
}
