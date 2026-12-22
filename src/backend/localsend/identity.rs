// This computer's own LocalSend certificate. The app proves itself to a sender and asks the same back, so a
// device can tell that files come from the filefinder it has met before. The key is made here, once, and kept
// in a file only this user can read; a file anyone else could have read or replaced is thrown away for a new one.
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use std::io::{Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const O_NOFOLLOW: i32 = 0o400000;
const MAX_FILE: u64 = 8 * 1024;

#[derive(Clone)]
pub(super) struct Identity {
    key: Vec<u8>,
    certificate: Vec<u8>,
}

impl Identity {
    pub fn certificate(&self) -> CertificateDer<'static> {
        CertificateDer::from(self.certificate.clone())
    }

    pub fn key(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key.clone()))
    }

    pub fn fingerprint(&self) -> String {
        super::link::fingerprint(&self.certificate)
    }
}

pub(super) fn own() -> Result<&'static Identity, String> {
    static OWN: OnceLock<Result<Identity, String>> = OnceLock::new();
    OWN.get_or_init(|| {
        // A test run keeps its key to itself, never in the state folder of whoever runs it.
        let home = if cfg!(test) { None } else { crate::uistore::state_home().ok() };
        let path = home.map(|dir| dir.join("filefinder").join("localsend-identity"));
        if let Some(held) = path.as_deref().and_then(load) {
            return Ok(held);
        }
        let made = make().ok_or("LocalSend could not make this computer's key.")?;
        // Unsaved, it still works until filefinder closes; the next start is simply a new sender.
        if let Some(path) = &path {
            let _ = save(path, &made);
        }
        Ok(made)
    })
    .as_ref()
    .map_err(Clone::clone)
}

// The file is the key's length in four bytes, the key, then the certificate.
pub(super) fn load(path: &Path) -> Option<Identity> {
    let file = std::fs::OpenOptions::new().read(true).custom_flags(O_NOFOLLOW).open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.mode() & 0o077 != 0 || meta.nlink() != 1 {
        return None;
    }
    let mut held = Vec::new();
    file.take(MAX_FILE).read_to_end(&mut held).ok()?;
    let size = u32::from_le_bytes(held.get(..4)?.try_into().ok()?) as usize;
    let key = held.get(4..4 + size)?.to_vec();
    let certificate = held.get(4 + size..)?.to_vec();
    // A key that does not parse or a certificate that is not its own is no identity.
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key, &SystemRandom::new()).ok()?;
    let public = pair.public_key().as_ref();
    certificate.windows(public.len()).any(|part| part == public).then_some(Identity { key, certificate })
}

pub(super) fn save(path: &Path, identity: &Identity) -> std::io::Result<()> {
    let parent = path.parent().map(PathBuf::from).unwrap_or_default();
    crate::uistore::make_dir(&parent).map_err(std::io::Error::other)?;
    let temp = parent.join(format!(".localsend-identity.{}", std::process::id()));
    let _ = std::fs::remove_file(&temp);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&temp)?;
    let written = file
        .write_all(&(identity.key.len() as u32).to_le_bytes())
        .and_then(|()| file.write_all(&identity.key))
        .and_then(|()| file.write_all(&identity.certificate))
        .and_then(|()| std::fs::rename(&temp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

// One DER value: its tag, its length, its content.
fn der(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    match content.len() {
        short @ 0..=127 => out.push(short as u8),
        long @ 128..=255 => out.extend([0x81, long as u8]),
        long => out.extend([0x82, (long >> 8) as u8, long as u8]),
    }
    out.extend_from_slice(content);
    out
}

/// A fresh P-256 key and the smallest self-signed certificate (X.509 v3) that carries it.
pub(super) fn make() -> Option<Identity> {
    const SEQUENCE: u8 = 0x30;
    const SET: u8 = 0x31;
    const ECDSA_WITH_SHA256: &[u8] = &[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 4, 3, 2];
    const EC_PUBLIC_KEY: &[u8] = &[0x06, 7, 0x2a, 0x86, 0x48, 0xce, 0x3d, 2, 1];
    const PRIME256V1: &[u8] = &[0x06, 8, 0x2a, 0x86, 0x48, 0xce, 0x3d, 3, 1, 7];
    const COMMON_NAME: &[u8] = &[0x06, 3, 0x55, 4, 3];
    let random = SystemRandom::new();
    let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &random).ok()?;
    let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, key.as_ref(), &random).ok()?;
    let bits = |bytes: &[u8]| der(0x03, &[&[0][..], bytes].concat());
    let algorithm = der(SEQUENCE, ECDSA_WITH_SHA256);
    let name = der(SEQUENCE, &der(SET, &der(SEQUENCE, &[COMMON_NAME, &der(0x0c, b"filefinder")].concat())));
    let mut serial = [0u8; 16];
    ring::rand::SecureRandom::fill(&random, &mut serial).ok()?;
    // Positive and never zero-led, as DER asks of an integer.
    serial[0] = serial[0] & 0x7f | 0x40;
    let body = der(
        SEQUENCE,
        &[
            der(0xa0, &der(0x02, &[2])),
            der(0x02, &serial),
            algorithm.clone(),
            name.clone(),
            der(SEQUENCE, &[der(0x17, b"200101000000Z"), der(0x18, b"20991231235959Z")].concat()),
            name,
            der(SEQUENCE, &[der(SEQUENCE, &[EC_PUBLIC_KEY, PRIME256V1].concat()), bits(pair.public_key().as_ref())].concat()),
        ]
        .concat(),
    );
    let signature = pair.sign(&random, &body).ok()?;
    let certificate = der(SEQUENCE, &[body, algorithm, bits(signature.as_ref())].concat());
    Some(Identity { key: key.as_ref().to_vec(), certificate })
}
