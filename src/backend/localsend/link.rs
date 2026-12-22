// One encrypted connection to one device. LocalSend certificates are self-signed, so there is no authority to
// ask; what is checked instead is that the certificate is exactly the one the device showed when the menu found
// it, and that it holds that certificate's key. A machine that has since taken over the address fails here,
// before a name or a byte of any file has been sent.
use super::discover::Device;
use super::identity::{self, Identity};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring, verify_tls12_signature, verify_tls13_signature, CryptoProvider};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, SocketAddrV4, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

const CONNECT: Duration = Duration::from_secs(5);
// How long one read or write sleeps before the cancel flag is looked at again.
const TICK: Duration = Duration::from_millis(200);
// A connection that moves nothing for this long is gone.
pub(super) const STALLED: Duration = Duration::from_secs(30);
const MAX_HEAD: usize = 32 * 1024;
const MAX_BODY: usize = 8 * 1024 * 1024;

pub(super) const CANCELLED: &str = "Send cancelled.";
const WRONG_DEVICE: &str = "filefinder: this is another certificate";

/// Whose certificate a connection takes: a device's first one, whatever it is, or exactly the one it showed then.
pub(super) enum Trust {
    FirstMeeting,
    Only(String),
}

/// Why a connection was not made; `plain` is a device that answered without encryption.
pub(super) struct Refused {
    pub reason: String,
    pub plain: bool,
}

#[derive(Debug)]
struct Pinned {
    // The expected SHA-256 in lower-case hex; None on a first meeting, which only ever reads a name.
    id: Option<String>,
    provider: Arc<CryptoProvider>,
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        certificate: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if self.id.as_ref().map_or(true, |id| fingerprint(certificate) == *id) {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General(WRONG_DEVICE.into()))
        }
    }

    // The certificate alone is public; these two prove the device holds its key, so neither is skipped.
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, certificate, signed, &self.provider.signature_verification_algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        certificate: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, certificate, signed, &self.provider.signature_verification_algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// SHA-256 of a certificate as lower-case hex, the way LocalSend spells a fingerprint.
pub(super) fn fingerprint(certificate: &[u8]) -> String {
    use std::fmt::Write;
    let digest = ::ring::digest::digest(&::ring::digest::SHA256, certificate);
    digest.as_ref().iter().fold(String::with_capacity(64), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[derive(Debug)]
pub(super) struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

pub(super) struct Link<'a> {
    stream: StreamOwned<ClientConnection, TcpStream>,
    host: SocketAddr,
    cancel: &'a AtomicBool,
    /// Whether the device will take another request on this connection.
    pub open: bool,
}

fn patient(kind: ErrorKind) -> bool {
    matches!(kind, ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted)
}

impl<'a> Link<'a> {
    pub fn connect(device: &Device, cancel: &'a AtomicBool) -> Result<Self, String> {
        let socket = TcpStream::connect_timeout(&SocketAddr::V4(device.address), CONNECT)
            .map_err(|_| format!("{} is not answering on this network any more.", device.name))?;
        Self::over(socket, device.address, &device.name, Trust::Only(device.id.clone()), CONNECT * 2, cancel)
            .map_err(|refused| refused.reason)
    }

    /// Secures a connected socket. The handshake finishes before anything is written, so a wrong device is refused
    /// with nothing said to it.
    pub fn over(
        socket: TcpStream,
        address: SocketAddrV4,
        called: &str,
        trust: Trust,
        limit: Duration,
        cancel: &'a AtomicBool,
    ) -> Result<Self, Refused> {
        let refused = |reason: String| Refused { reason, plain: false };
        let _ = socket.set_nodelay(true);
        let _ = socket.set_read_timeout(Some(TICK));
        let _ = socket.set_write_timeout(Some(TICK));
        let own = identity::own().map_err(refused)?;
        let id = match trust {
            Trust::FirstMeeting => None,
            Trust::Only(id) => Some(id),
        };
        let session = session(own, id, address)
            .map_err(|error| refused(format!("{called} could not be reached securely: {error}.")))?;
        let host = SocketAddr::V4(address);
        let mut link = Self { stream: StreamOwned::new(session, socket), host, cancel, open: true };
        let started = Instant::now();
        while link.stream.conn.is_handshaking() {
            if cancel.load(Ordering::Relaxed) {
                return Err(refused(CANCELLED.into()));
            }
            let Err(error) = link.stream.conn.complete_io(&mut link.stream.sock) else { continue };
            if patient(error.kind()) {
                if started.elapsed() < limit {
                    continue;
                }
                return Err(refused(format!("{called} is not answering on this network any more.")));
            }
            if error.to_string().contains(WRONG_DEVICE) {
                return Err(refused(format!("{called} did not prove it is that device, so nothing was sent.")));
            }
            let plain = error
                .get_ref()
                .and_then(|inner| inner.downcast_ref::<rustls::Error>())
                .is_some_and(|inner| matches!(inner, rustls::Error::InvalidMessage(_)));
            let reason = format!("{called} could not be reached securely: {}.", crate::error::io_message(&error));
            return Err(Refused { reason, plain });
        }
        Ok(link)
    }

    /// The certificate the device showed, once the handshake has proved it holds the key.
    pub fn certificate(&self) -> Option<Vec<u8>> {
        self.stream.conn.peer_certificates().and_then(|chain| chain.first()).map(|first| first.to_vec())
    }

    pub fn get(&mut self, path: &str) -> Result<(), String> {
        let head = format!("GET {path} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", self.host);
        self.write(head.as_bytes())
    }

    /// Writes one request head; `length` is what the body that follows will hold.
    pub fn head(&mut self, path: &str, kind: &str, length: u64) -> Result<(), String> {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: keep-alive\r\n\r\n",
            self.host
        );
        self.write(head.as_bytes())
    }

    pub fn write(&mut self, mut bytes: &[u8]) -> Result<(), String> {
        let mut moved = Instant::now();
        while !bytes.is_empty() {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            match self.stream.write(bytes) {
                Ok(0) => return Err("the connection closed".into()),
                Ok(size) => {
                    bytes = &bytes[size..];
                    moved = Instant::now();
                }
                Err(error) if patient(error.kind()) && moved.elapsed() < STALLED => {}
                Err(error) => {
                    self.open = false;
                    return Err(crate::error::io_message(&error).to_string());
                }
            }
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), String> {
        let started = Instant::now();
        while self.stream.conn.wants_write() {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            match self.stream.flush() {
                Ok(()) => {}
                Err(error) if patient(error.kind()) && started.elapsed() < STALLED => {}
                Err(error) => {
                    self.open = false;
                    return Err(crate::error::io_message(&error).to_string());
                }
            }
        }
        Ok(())
    }

    // Zero bytes is the end of the stream; a device that closes without saying goodbye reads the same.
    fn read(&mut self, into: &mut [u8], until: Instant) -> Result<usize, String> {
        loop {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(CANCELLED.into());
            }
            match self.stream.read(into) {
                Ok(size) => return Ok(size),
                Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(0),
                Err(error) if patient(error.kind()) => {
                    if Instant::now() >= until {
                        self.open = false;
                        return Err("it did not answer in time".into());
                    }
                }
                Err(error) => {
                    self.open = false;
                    return Err(crate::error::io_message(&error).to_string());
                }
            }
        }
    }

    pub fn answer(&mut self, limit: Duration) -> Result<Response, String> {
        // A write the device cut short still has its refusal waiting to be read.
        let sent = self.flush();
        let until = Instant::now() + limit;
        let answer = read_response(|into| self.read(into, until));
        match answer {
            Ok((response, keep)) => {
                self.open &= keep && sent.is_ok();
                Ok(response)
            }
            Err(error) => {
                self.open = false;
                Err(match sent {
                    Err(first) if first == CANCELLED => first,
                    _ => error,
                })
            }
        }
    }
}

fn session(own: &Identity, id: Option<String>, address: SocketAddrV4) -> Result<ClientConnection, rustls::Error> {
    // Deprecated only for lacking post-quantum key exchange, which LocalSend does not speak either.
    #[allow(deprecated)]
    let provider = Arc::new(ring::default_provider());
    let config = ClientConfig::builder_with_provider(provider.clone())
        .with_safe_default_protocol_versions()?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pinned { id, provider }))
        .with_client_auth_cert(vec![own.certificate()], own.key())?;
    ClientConnection::new(Arc::new(config), ServerName::IpAddress(IpAddr::V4(*address.ip()).into()))
}

/// One HTTP/1.1 answer off a reader that hands back 0 at its end, and whether the connection may be used again.
pub(super) fn read_response(
    mut read: impl FnMut(&mut [u8]) -> Result<usize, String>,
) -> Result<(Response, bool), String> {
    const BROKEN: &str = "it sent an answer that could not be read";
    let mut held: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut more = |held: &mut Vec<u8>| -> Result<bool, String> {
        let size = read(&mut chunk)?;
        held.extend_from_slice(&chunk[..size]);
        Ok(size > 0)
    };
    loop {
        let end = loop {
            if let Some(at) = held.windows(4).position(|w| w == b"\r\n\r\n") {
                break at;
            }
            if held.len() > MAX_HEAD || !more(&mut held)? {
                return Err(BROKEN.into());
            }
        };
        let head = String::from_utf8_lossy(&held[..end]).into_owned();
        held.drain(..end + 4);
        let mut lines = head.split("\r\n");
        let status: u16 = lines
            .next()
            .filter(|line| line.starts_with("HTTP/1."))
            .and_then(|line| line.split(' ').nth(1))
            .and_then(|code| code.parse().ok())
            .ok_or(BROKEN)?;
        let field = |name: &str| {
            head.split("\r\n").skip(1).find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_ascii_lowercase())
            })
        };
        if (100..200).contains(&status) {
            continue;
        }
        let keep = field("connection").map_or(true, |value| value != "close");
        if status == 204 || status == 304 {
            return Ok((Response { status, body: Vec::new() }, keep));
        }
        if field("transfer-encoding").map_or(false, |value| value.contains("chunked")) {
            let mut body = Vec::new();
            loop {
                let line = loop {
                    if let Some(at) = held.windows(2).position(|w| w == b"\r\n") {
                        break at;
                    }
                    if held.len() > MAX_HEAD || !more(&mut held)? {
                        return Err(BROKEN.into());
                    }
                };
                let size = std::str::from_utf8(&held[..line])
                    .ok()
                    .and_then(|text| usize::from_str_radix(text.split(';').next()?.trim(), 16).ok())
                    .filter(|size| *size <= MAX_BODY && body.len() + size <= MAX_BODY)
                    .ok_or(BROKEN)?;
                held.drain(..line + 2);
                while held.len() < size + 2 {
                    if !more(&mut held)? {
                        return Err(BROKEN.into());
                    }
                }
                body.extend_from_slice(&held[..size]);
                held.drain(..size + 2);
                if size == 0 {
                    return Ok((Response { status, body }, keep));
                }
            }
        }
        let length = match field("content-length") {
            Some(text) => Some(text.parse::<usize>().ok().filter(|size| *size <= MAX_BODY).ok_or(BROKEN)?),
            None => None,
        };
        while length.map_or(true, |length| held.len() < length) {
            if held.len() > MAX_BODY {
                return Err(BROKEN.into());
            }
            if !more(&mut held)? {
                if length.is_some() {
                    return Err(BROKEN.into());
                }
                break;
            }
        }
        if let Some(length) = length {
            held.truncate(length);
        }
        return Ok((Response { status, body: held }, keep && length.is_some()));
    }
}
