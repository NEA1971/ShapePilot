//! Protection and signatures (1.19): passwords kept only as check values, drawings encrypted with
//! the password to open them, and personal signing keys for checking and releasing versions.
//!
//! - Passwords become keys with Argon2id (memory-hard, so guessing is slow); a password itself is
//!   never stored.
//! - An encrypted drawing is [`ENC_MAGIC`], a 16-byte salt, a 12-byte nonce and the drawing file
//!   (the ZIP) encrypted with ChaCha20-Poly1305; a wrong password or a changed byte fails to open.
//! - A personal key ([`KeyFile`]) is an Ed25519 key pair; its secret half is kept encrypted with the
//!   key's own password. Signatures say who signed and fail when what was signed changed.
//!
//! - Signatures with a company ID card (1.19.1) are in [`crate::certs`]; a [`Signer`] covers both.
//!
//! Nothing here is written by hand: the algorithms come from the RustCrypto and dalek crates.

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::ed25519::signature::{Signer as _, Verifier as _};
use serde::{Deserialize, Serialize};
use sha2::Digest;

/// The start of an encrypted drawing file.
pub const ENC_MAGIC: &[u8] = b"SHAPEPILOT-ENC1\n";
const SALT: usize = 16;
const NONCE: usize = 12;

/// What went wrong reading something protected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failed {
    /// The password does not fit (or the data was changed).
    WrongPassword,
    /// Not readable at all.
    Broken,
    /// The system gave no random numbers.
    NoRandom,
}

fn random<const N: usize>() -> Result<[u8; N], Failed> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|_| Failed::NoRandom)?;
    Ok(b)
}

/// The 32-byte key of `password` with `salt` (Argon2id, default cost).
fn derive(password: &str, salt: &[u8]) -> Result<[u8; 32], Failed> {
    let mut out = [0u8; 32];
    argon2::Argon2::default().hash_password_into(password.as_bytes(), salt, &mut out).map_err(|_| Failed::Broken)?;
    Ok(out)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| s.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

/// SHA-256 of `b`, as hex.
pub fn sha256_hex(b: &[u8]) -> String {
    hex(&sha2::Sha256::digest(b))
}

/// Equal without stopping at the first difference.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// The check value of a password ("argon2id$<salt>$<hash>"), to keep instead of it.
pub fn verifier(password: &str) -> Result<String, Failed> {
    let salt = random::<SALT>()?;
    let h = derive(password, &salt)?;
    Ok(format!("argon2id${}${}", hex(&salt), hex(&h)))
}

/// Whether `password` fits the check value `v`.
pub fn check(v: &str, password: &str) -> bool {
    let mut it = v.split('$');
    let (Some("argon2id"), Some(salt), Some(hash)) = (it.next(), it.next().and_then(unhex), it.next().and_then(unhex)) else { return false };
    derive(password, &salt).is_ok_and(|h| same(&h, &hash))
}

/// Whether `bytes` is an encrypted drawing.
pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.starts_with(ENC_MAGIC)
}

/// `data` encrypted with `password`.
pub fn encrypt(data: &[u8], password: &str) -> Result<Vec<u8>, Failed> {
    let salt = random::<SALT>()?;
    let nonce = random::<NONCE>()?;
    let key = derive(password, &salt)?;
    let ct = ChaCha20Poly1305::new(Key::from_slice(&key)).encrypt(Nonce::from_slice(&nonce), data).map_err(|_| Failed::Broken)?;
    let mut out = Vec::with_capacity(ENC_MAGIC.len() + SALT + NONCE + ct.len());
    out.extend_from_slice(ENC_MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    Ok(out)
}

/// `data` encrypted with a key (not a password), the nonce in front.
pub fn seal(data: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Failed> {
    let nonce = random::<NONCE>()?;
    let ct = ChaCha20Poly1305::new(Key::from_slice(key)).encrypt(Nonce::from_slice(&nonce), data).map_err(|_| Failed::Broken)?;
    Ok([nonce.as_slice(), &ct].concat())
}

/// What [`seal`] encrypted.
pub fn unseal(bytes: &[u8], key: &[u8; 32]) -> Result<Vec<u8>, Failed> {
    let (nonce, ct) = bytes.split_at_checked(NONCE).ok_or(Failed::Broken)?;
    ChaCha20Poly1305::new(Key::from_slice(key)).decrypt(Nonce::from_slice(nonce), ct).map_err(|_| Failed::WrongPassword)
}

/// A new identifier nobody else has (a random UUID, version 4).
pub fn uuid() -> Option<String> {
    let mut b = random::<16>().ok()?;
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h = hex(&b);
    Some([h.get(0..8)?, h.get(8..12)?, h.get(12..16)?, h.get(16..20)?, h.get(20..)?].join("-"))
}

/// The data of an encrypted drawing.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>, Failed> {
    let rest = bytes.strip_prefix(ENC_MAGIC).ok_or(Failed::Broken)?;
    if rest.len() < SALT + NONCE + 16 {
        return Err(Failed::Broken);
    }
    let (salt, rest) = rest.split_at(SALT);
    let (nonce, ct) = rest.split_at(NONCE);
    let key = derive(password, salt)?;
    ChaCha20Poly1305::new(Key::from_slice(&key)).decrypt(Nonce::from_slice(nonce), ct).map_err(|_| Failed::WrongPassword)
}

/// A personal signing key as kept on disk: the public half, the secret half encrypted with the
/// key's password, the owner's name (fixed when the key is made).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyFile {
    pub format: u32,
    pub kind: String,
    pub name: String,
    pub created: String,
    pub public: String,
    pub salt: String,
    pub nonce: String,
    pub secret: String,
}

/// Signs a hash with a key kept elsewhere (a company ID card); gives the signature or why not.
pub type SignHash = Box<dyn Fn(&[u8]) -> Result<Vec<u8>, String>>;

enum How {
    Personal(ed25519_dalek::SigningKey),
    Card(SignHash),
}

/// A key that is unlocked and can sign: a personal key, or a certificate whose private key is on
/// a company ID card (1.19.1).
pub struct Signer {
    how: How,
    pub name: String,
    /// Personal key: the public half, as hex. Card: the SHA-256 of the certificate, as hex.
    pub public: String,
    /// The certificate (DER), empty for a personal key.
    pub cert: Vec<u8>,
    /// The algorithm ([`crate::certs::ALG_RSA`] …), empty for a personal key (Ed25519).
    pub alg: String,
    /// Why the last signature failed (shown to the user).
    error: std::cell::RefCell<String>,
}

impl std::fmt::Debug for Signer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signer({}, {})", self.name, fingerprint(&self.public))
    }
}

impl KeyFile {
    /// A new key for `name`, protected by `password`.
    pub fn create(name: &str, created: &str, password: &str) -> Result<KeyFile, Failed> {
        let seed = random::<32>()?;
        let key = ed25519_dalek::SigningKey::from_bytes(&seed);
        let salt = random::<SALT>()?;
        let nonce = random::<NONCE>()?;
        let k = derive(password, &salt)?;
        let ct = ChaCha20Poly1305::new(Key::from_slice(&k)).encrypt(Nonce::from_slice(&nonce), seed.as_slice()).map_err(|_| Failed::Broken)?;
        Ok(KeyFile {
            format: 1,
            kind: "ed25519".into(),
            name: name.trim().to_string(),
            created: created.to_string(),
            public: hex(&key.verifying_key().to_bytes()),
            salt: hex(&salt),
            nonce: hex(&nonce),
            secret: hex(&ct),
        })
    }

    /// The key, if `password` fits.
    pub fn unlock(&self, password: &str) -> Result<Signer, Failed> {
        let (Some(salt), Some(nonce), Some(ct)) = (unhex(&self.salt), unhex(&self.nonce), unhex(&self.secret)) else { return Err(Failed::Broken) };
        if nonce.len() != NONCE {
            return Err(Failed::Broken);
        }
        let k = derive(password, &salt)?;
        let seed = ChaCha20Poly1305::new(Key::from_slice(&k)).decrypt(Nonce::from_slice(&nonce), ct.as_slice()).map_err(|_| Failed::WrongPassword)?;
        let seed: [u8; 32] = seed.try_into().map_err(|_| Failed::Broken)?;
        let key = ed25519_dalek::SigningKey::from_bytes(&seed);
        if hex(&key.verifying_key().to_bytes()) != self.public {
            return Err(Failed::Broken);
        }
        Ok(Signer::personal(key, self.name.clone(), self.public.clone()))
    }

    /// A key file read from text: `None` when it is not one.
    pub fn parse(text: &str) -> Option<KeyFile> {
        let k: KeyFile = serde_json::from_str(text).ok()?;
        (k.kind == "ed25519" && unhex(&k.public).is_some_and(|p| p.len() == 32) && !k.name.trim().is_empty()).then_some(k)
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// With a new password (the old one must fit).
    pub fn repassword(&self, old: &str, new: &str) -> Result<KeyFile, Failed> {
        let s = self.unlock(old)?;
        let How::Personal(key) = &s.how else { return Err(Failed::Broken) };
        let seed = key.to_bytes();
        let salt = random::<SALT>()?;
        let nonce = random::<NONCE>()?;
        let k = derive(new, &salt)?;
        let ct = ChaCha20Poly1305::new(Key::from_slice(&k)).encrypt(Nonce::from_slice(&nonce), seed.as_slice()).map_err(|_| Failed::Broken)?;
        Ok(KeyFile { salt: hex(&salt), nonce: hex(&nonce), secret: hex(&ct), ..self.clone() })
    }
}

impl Signer {
    fn personal(key: ed25519_dalek::SigningKey, name: String, public: String) -> Signer {
        Signer { how: How::Personal(key), name, public, cert: Vec::new(), alg: String::new(), error: Default::default() }
    }

    /// A signer for the certificate `cert` (DER), whose private key `sign` uses on the card.
    /// `None` when the certificate cannot be read or its key is not supported.
    pub fn card(cert: Vec<u8>, sign: SignHash) -> Option<Signer> {
        let info = crate::certs::cert_info(&cert)?;
        if info.alg.is_empty() {
            return None;
        }
        Some(Signer { how: How::Card(sign), name: info.display_name(), public: sha256_hex(&cert), cert, alg: info.alg, error: Default::default() })
    }

    /// Signed with a company ID card.
    pub fn is_card(&self) -> bool {
        matches!(self.how, How::Card(_))
    }

    /// The signature of `msg`, as hex; `None` when the card refused (see [`Signer::error`]).
    pub fn sign(&self, msg: &[u8]) -> Option<String> {
        match &self.how {
            How::Personal(key) => Some(hex(&key.sign(msg).to_bytes())),
            How::Card(f) => match f(&crate::certs::hash(&self.alg, msg)) {
                Ok(sig) if !sig.is_empty() => Some(hex(&sig)),
                Ok(_) => {
                    self.error.replace("empty signature".into());
                    None
                }
                Err(e) => {
                    self.error.replace(e);
                    None
                }
            },
        }
    }

    /// Why the last signature failed.
    pub fn error(&self) -> String {
        self.error.borrow().clone()
    }
}

/// Whether `sig` (hex) is the signature of `msg` by the key `public` (hex).
pub fn verify(public: &str, msg: &[u8], sig: &str) -> bool {
    let (Some(p), Some(s)) = (unhex(public), unhex(sig)) else { return false };
    let (Ok(p), Ok(s)) = (<[u8; 32]>::try_from(p.as_slice()), <[u8; 64]>::try_from(s.as_slice())) else { return false };
    let Ok(key) = ed25519_dalek::VerifyingKey::from_bytes(&p) else { return false };
    key.verify(msg, &ed25519_dalek::Signature::from_bytes(&s)).is_ok()
}

/// A short, readable form of a public key: "3F2A 91C0 …" (the first 16 hex digits of its hash).
pub fn fingerprint(public: &str) -> String {
    let h = sha256_hex(public.as_bytes()).to_uppercase();
    h.as_bytes().chunks(4).take(4).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords_and_encryption() {
        let v = verifier("geheim").unwrap_or_default();
        assert!(check(&v, "geheim") && !check(&v, "Geheim") && !check("x", "geheim"));
        let data = b"PK\x03\x04 a drawing".to_vec();
        let e = encrypt(&data, "pw").unwrap_or_default();
        assert!(is_encrypted(&e) && !is_encrypted(&data));
        assert_eq!(decrypt(&e, "pw"), Ok(data));
        assert_eq!(decrypt(&e, "PW"), Err(Failed::WrongPassword));
        let mut bad = e.clone();
        if let Some(b) = bad.last_mut() {
            *b ^= 1;
        }
        assert_eq!(decrypt(&bad, "pw"), Err(Failed::WrongPassword));
        assert_eq!(decrypt(b"nonsense", "pw"), Err(Failed::Broken));
    }

    #[test]
    fn keys_sign_and_verify() {
        let k = KeyFile::create("Anna Muster", "2026-12-21", "kw").expect("key");
        let back = KeyFile::parse(&k.to_text()).expect("parsed");
        assert_eq!(back, k);
        assert!(k.unlock("falsch").is_err());
        let s = k.unlock("kw").expect("unlocked");
        let sig = s.sign(b"release 1.0").unwrap_or_default();
        assert!(verify(&k.public, b"release 1.0", &sig));
        assert!(!verify(&k.public, b"release 1.1", &sig));
        let other = KeyFile::create("Bert", "2026-12-21", "x").expect("key");
        assert!(!verify(&other.public, b"release 1.0", &sig));
        let k2 = k.repassword("kw", "neu").expect("new password");
        assert!(k2.unlock("kw").is_err() && k2.unlock("neu").is_ok());
        assert_eq!(fingerprint(&k.public).len(), 19);
    }
}
