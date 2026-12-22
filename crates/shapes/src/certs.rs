//! Certificates (1.19.1): signatures made with a company ID card. The card holds an X.509
//! certificate and its private key; ShapePilot keeps the certificate with the signature, so the
//! signature can be checked anywhere, also without the card.
//!
//! - Supported keys: RSA (PKCS#1 v1.5 with SHA-256) and ECDSA on P-256 (SHA-256) or P-384
//!   (SHA-384); the ECDSA signature is kept as r‖s, as Windows gives it.
//! - Whether the issuer is trusted is not decided here (that needs the system's certificate
//!   store); this module reads what the certificate says and checks signatures with it.
//!
//! Nothing here is written by hand: parsing and checking come from the RustCrypto crates.

use der::Decode as _;
use der::Encode as _;
use der::oid::ObjectIdentifier;
use sha2::Digest as _;
use x509_cert::Certificate;
use x509_cert::ext::pkix::KeyUsage;

/// RSA with PKCS#1 v1.5 padding and SHA-256.
pub const ALG_RSA: &str = "rsa-sha256";
/// ECDSA on P-256 with SHA-256 (signature r‖s).
pub const ALG_P256: &str = "ecdsa-p256-sha256";
/// ECDSA on P-384 with SHA-384 (signature r‖s).
pub const ALG_P384: &str = "ecdsa-p384-sha384";

/// Longest certificate read (DER bytes).
pub const MAX_CERT: usize = 16 * 1024;

/// What ShapePilot shows of a certificate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CertInfo {
    /// The whole subject, "CN=…, O=…".
    pub subject: String,
    /// The common name (the person's name on a company ID card).
    pub name: String,
    pub given: String,
    pub surname: String,
    /// The subject's serial number attribute (a personnel or card number), and e-mail.
    pub serial_attr: String,
    pub email: String,
    /// The whole issuer, and its common name.
    pub issuer: String,
    pub issuer_name: String,
    /// The certificate's serial number, hex.
    pub serial: String,
    /// Valid from and until, "2026-12-22 14:05" (UTC).
    pub not_before: String,
    pub not_after: String,
    /// SHA-256 of the certificate, hex in groups ("3F2A 91C0 …").
    pub fingerprint: String,
    /// The algorithm ShapePilot signs with for this key; empty when the key is not supported.
    pub alg: String,
    /// The certificate allows signing (key usage "digital signature" or "non-repudiation", or
    /// no key usage given).
    pub may_sign: bool,
}

impl CertInfo {
    /// Valid at `at` ("2026-12-22 14:05"; compared as text, which the format allows).
    pub fn valid_at(&self, at: &str) -> bool {
        let at = at.trim();
        !at.is_empty() && self.not_before.as_str() <= at && at <= self.not_after.as_str()
    }

    /// The name to show: the common name, else given name and surname, else the subject.
    pub fn display_name(&self) -> String {
        let n = self.name.trim();
        if !n.is_empty() {
            return n.to_string();
        }
        let gs = format!("{} {}", self.given.trim(), self.surname.trim());
        if gs.trim().is_empty() { self.subject.clone() } else { gs.trim().to_string() }
    }
}

fn oid(s: &str) -> Option<ObjectIdentifier> {
    ObjectIdentifier::new(s).ok()
}

/// The text of attribute `id` ("2.5.4.42") in `name`.
fn attr(name: &x509_cert::name::Name, id: &str) -> String {
    let Some(id) = oid(id) else { return String::new() };
    for a in name.iter() {
        if a.oid == id {
            if let Ok(s) = a.value.decode_as::<x509_cert::ext::pkix::name::DirectoryString>() {
                return s.value().into_owned();
            }
            if let Ok(s) = a.value.decode_as::<der::asn1::Ia5StringRef<'_>>() {
                return s.to_string();
            }
            if let Ok(s) = a.value.decode_as::<der::asn1::PrintableStringRef<'_>>() {
                return s.to_string();
            }
            if let Ok(s) = a.value.decode_as::<der::asn1::Utf8StringRef<'_>>() {
                return s.to_string();
            }
        }
    }
    String::new()
}

fn time_text(t: &x509_cert::time::Time) -> String {
    let d = t.to_date_time();
    format!("{:04}-{:02}-{:02} {:02}:{:02}", d.year(), d.month(), d.day(), d.hour(), d.minutes())
}

/// A short, readable SHA-256 of `der`: groups of four hex digits, all 64.
pub fn cert_fingerprint(der: &[u8]) -> String {
    let h = crate::secure::hex(&sha2::Sha256::digest(der)).to_uppercase();
    h.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c).to_string()).collect::<Vec<_>>().join(" ")
}

/// The algorithm for the certificate's key: RSA, P-256 or P-384; empty otherwise.
fn key_alg(cert: &Certificate) -> String {
    let spki = cert.tbs_certificate().subject_public_key_info();
    let alg = &spki.algorithm;
    if Some(alg.oid) == oid("1.2.840.113549.1.1.1") {
        return ALG_RSA.into();
    }
    if Some(alg.oid) == oid("1.2.840.10045.2.1") {
        let curve = alg.parameters.as_ref().and_then(|p| p.decode_as::<ObjectIdentifier>().ok());
        if curve.is_some() && curve == oid("1.2.840.10045.3.1.7") {
            return ALG_P256.into();
        }
        if curve.is_some() && curve == oid("1.3.132.0.34") {
            return ALG_P384.into();
        }
    }
    String::new()
}

/// What `der` (a certificate) says; `None` when it is not one.
pub fn cert_info(der: &[u8]) -> Option<CertInfo> {
    if der.is_empty() || der.len() > MAX_CERT {
        return None;
    }
    let cert = Certificate::from_der(der).ok()?;
    let tbs = cert.tbs_certificate();
    let subject = tbs.subject();
    let issuer = tbs.issuer();
    let may_sign = match tbs.get_extension::<KeyUsage>() {
        Ok(Some((_, ku))) => ku.digital_signature() || ku.non_repudiation(),
        Ok(None) => true,
        Err(_) => false,
    };
    Some(CertInfo {
        subject: subject.to_string(),
        name: attr(subject, "2.5.4.3"),
        given: attr(subject, "2.5.4.42"),
        surname: attr(subject, "2.5.4.4"),
        serial_attr: attr(subject, "2.5.4.5"),
        email: attr(subject, "1.2.840.113549.1.9.1"),
        issuer: issuer.to_string(),
        issuer_name: attr(issuer, "2.5.4.3"),
        serial: crate::secure::hex(tbs.serial_number().as_bytes()).to_uppercase(),
        not_before: time_text(&tbs.validity().not_before),
        not_after: time_text(&tbs.validity().not_after),
        fingerprint: cert_fingerprint(der),
        alg: key_alg(&cert),
        may_sign,
    })
}

/// The hash `alg` signs over `msg`.
pub fn hash(alg: &str, msg: &[u8]) -> Vec<u8> {
    if alg == ALG_P384 { sha2::Sha384::digest(msg).to_vec() } else { sha2::Sha256::digest(msg).to_vec() }
}

/// Whether `sig` is the signature of `msg` by the key in certificate `der`, with `alg`.
pub fn verify(der: &[u8], alg: &str, msg: &[u8], sig: &[u8]) -> bool {
    if der.len() > MAX_CERT {
        return false;
    }
    let Ok(cert) = Certificate::from_der(der) else { return false };
    if key_alg(&cert) != alg {
        return false;
    }
    let spki = cert.tbs_certificate().subject_public_key_info();
    let h = hash(alg, msg);
    match alg {
        ALG_RSA => {
            let Ok(spki_der) = spki.to_der() else { return false };
            let Ok(r) = spki::SubjectPublicKeyInfoRef::try_from(spki_der.as_slice()) else { return false };
            let Ok(key) = rsa::PublicKey::try_from(r) else { return false };
            key.verify(rsa::Pkcs1v15Sign::new::<sha2::Sha256>(), &h, sig).is_ok()
        }
        ALG_P256 => {
            use p256::ecdsa::signature::hazmat::PrehashVerifier as _;
            let Some(bytes) = spki.subject_public_key.as_bytes() else { return false };
            let (Ok(key), Ok(s)) = (p256::ecdsa::VerifyingKey::from_sec1_bytes(bytes), p256::ecdsa::Signature::from_slice(sig)) else { return false };
            key.verify_prehash(&h, &s).is_ok()
        }
        ALG_P384 => {
            use p384::ecdsa::signature::hazmat::PrehashVerifier as _;
            let Some(bytes) = spki.subject_public_key.as_bytes() else { return false };
            let (Ok(key), Ok(s)) = (p384::ecdsa::VerifyingKey::from_sec1_bytes(bytes), p384::ecdsa::Signature::from_slice(sig)) else { return false };
            key.verify_prehash(&h, &s).is_ok()
        }
        _ => false,
    }
}

/// The words of a name, small and sorted: "Kiesel, Dieter" and "Dieter Kiesel" give the same.
pub fn name_words(name: &str) -> Vec<String> {
    let mut w: Vec<String> = name.split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).map(str::to_lowercase).collect();
    w.sort();
    w.dedup();
    w
}

/// The same person by name (words in any order, case ignored); an empty name matches nothing.
pub fn same_name(a: &str, b: &str) -> bool {
    let wa = name_words(a);
    !wa.is_empty() && wa == name_words(b)
}

/// Test certificates made for ShapePilot's tests ("Muster Anna", self-signed) and their keys.
#[cfg(test)]
pub(crate) mod testdata {
    pub const RSA: &[u8] = include_bytes!("testdata/test_rsa.der");
    pub const RSA_KEY: &[u8] = include_bytes!("testdata/test_rsa_key.der");
    pub const RSA_ENC: &[u8] = include_bytes!("testdata/test_rsa_enc.der");
    pub const P256: &[u8] = include_bytes!("testdata/test_p256.der");
    pub const P256_KEY: &[u8] = include_bytes!("testdata/test_p256_key.der");
    pub const P384: &[u8] = include_bytes!("testdata/test_p384.der");
    pub const P384_KEY: &[u8] = include_bytes!("testdata/test_p384_key.der");

    /// A card that signs with the test key of `cert`.
    pub fn card(cert: &[u8]) -> crate::secure::Signer {
        use p256::pkcs8::DecodePrivateKey as _;
        let f: crate::secure::SignHash = if cert == RSA {
            Box::new(|h: &[u8]| {
                let k = rsa::PrivateKey::from_pkcs8_der(RSA_KEY).map_err(|e| e.to_string())?;
                k.sign(rsa::Pkcs1v15Sign::new::<sha2::Sha256>(), h).map_err(|e| e.to_string())
            })
        } else if cert == P256 {
            Box::new(|h: &[u8]| {
                use p256::ecdsa::signature::hazmat::PrehashSigner as _;
                let k = p256::ecdsa::SigningKey::from_pkcs8_der(P256_KEY).map_err(|e| e.to_string())?;
                let s: p256::ecdsa::Signature = k.sign_prehash(h).map_err(|e| e.to_string())?;
                Ok(s.to_bytes().to_vec())
            })
        } else {
            Box::new(|h: &[u8]| {
                use p384::ecdsa::signature::hazmat::PrehashSigner as _;
                let k = p384::ecdsa::SigningKey::from_pkcs8_der(P384_KEY).map_err(|e| e.to_string())?;
                let s: p384::ecdsa::Signature = k.sign_prehash(h).map_err(|e| e.to_string())?;
                Ok(s.to_bytes().to_vec())
            })
        };
        crate::secure::Signer::card(cert.to_vec(), f).expect("test card")
    }
}

#[cfg(test)]
mod tests {
    use super::testdata::*;
    use super::*;

    #[test]
    fn certificates_are_read() {
        let i = cert_info(RSA).expect("rsa");
        assert_eq!((i.name.as_str(), i.given.as_str(), i.surname.as_str()), ("Muster Anna", "Anna", "Muster"));
        assert_eq!((i.serial_attr.as_str(), i.email.as_str(), i.serial.as_str()), ("T0001", "anna.muster@example.com", "1001"));
        assert_eq!(i.issuer_name, "Muster Anna");
        assert!(i.may_sign && i.alg == ALG_RSA);
        assert!(i.not_before < i.not_after && i.valid_at(&i.not_before) && !i.valid_at("2000-01-01 00:00"));
        assert_eq!(i.fingerprint.len(), 79);
        assert_eq!(cert_info(P256).map(|i| i.alg), Some(ALG_P256.to_string()));
        assert_eq!(cert_info(P384).map(|i| i.alg), Some(ALG_P384.to_string()));
        assert_eq!(cert_info(RSA_ENC).map(|i| i.may_sign), Some(false));
        assert!(cert_info(b"no certificate").is_none());
    }

    #[test]
    fn card_signatures_verify() {
        for cert in [RSA, P256, P384] {
            let s = card(cert);
            assert!(s.is_card());
            let sig = s.sign(b"release 1.0").and_then(|h| crate::secure::unhex(&h)).expect("signed");
            assert!(verify(cert, &s.alg, b"release 1.0", &sig), "{}", s.alg);
            assert!(!verify(cert, &s.alg, b"release 1.1", &sig));
            let other = if cert == RSA { P256 } else { RSA };
            assert!(!verify(other, &s.alg, b"release 1.0", &sig));
        }
        let refused = crate::secure::Signer::card(RSA.to_vec(), Box::new(|_| Err("PIN abgebrochen".into()))).expect("signer");
        assert!(refused.sign(b"x").is_none());
        assert_eq!(refused.error(), "PIN abgebrochen");
    }

    #[test]
    fn names_match_in_any_order() {
        assert!(same_name("Kiesel Dieter", "Dieter Kiesel"));
        assert!(same_name("Kiesel, Dieter", "dieter KIESEL"));
        assert!(!same_name("Kiesel Dieter", "Dieter Kiesling"));
        assert!(!same_name("", ""));
    }
}
