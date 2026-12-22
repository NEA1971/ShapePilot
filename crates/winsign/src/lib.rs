//! Signing with a company ID card under Windows (1.19.1). The card's certificates are in the
//! Windows certificate store ("Eigene Zertifikate"); signing asks the card's software for the PIN
//! (Windows' own window or the card maker's), so ShapePilot never sees the PIN.
//!
//! - [`certificates`]: the certificates of the current user that have a private key.
//! - [`sign`]: a hash signed with the private key of a certificate (CNG; older card software
//!   through CryptoAPI).
//! - [`trusted`]: whether Windows trusts the certificate's issuer, at a given time.
//!
//! Besides winprint this is the one place in ShapePilot with `unsafe` code; it is kept small,
//! every handle is checked and released, and nothing here panics. On other systems every call says
//! that there is no card.

/// Why a card did not sign.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignError {
    /// Not under Windows.
    NotThere,
    /// The PIN window was cancelled.
    Cancelled,
    /// The certificate is not in the store any more.
    NotFound,
    /// The private key cannot be reached (card not inserted, wrong PIN, locked card).
    NoKey(String),
    /// The algorithm is not one ShapePilot signs with, or the card's software cannot do it.
    Unsupported,
    /// Anything else, with the Windows error code.
    Failed(String),
}

/// RSA with PKCS#1 v1.5 padding and SHA-256 (as `cadcraft_shapes::certs::ALG_RSA`).
pub const ALG_RSA: &str = "rsa-sha256";
/// ECDSA P-256 / SHA-256, signature r‖s.
pub const ALG_P256: &str = "ecdsa-p256-sha256";
/// ECDSA P-384 / SHA-384, signature r‖s.
pub const ALG_P384: &str = "ecdsa-p384-sha384";

/// Whether cards can be used here (Windows only).
pub fn available() -> bool {
    cfg!(windows)
}

/// The certificates (DER) of the current user that have a private key; empty elsewhere.
pub fn certificates() -> Vec<Vec<u8>> {
    #[cfg(windows)]
    {
        win::certificates()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// `hash` (SHA-256, or SHA-384 for P-384) signed with the private key of `cert` (DER) by `alg`.
pub fn sign(cert: &[u8], hash: &[u8], alg: &str) -> Result<Vec<u8>, SignError> {
    if ![ALG_RSA, ALG_P256, ALG_P384].contains(&alg) {
        return Err(SignError::Unsupported);
    }
    #[cfg(windows)]
    {
        win::sign(cert, hash, alg)
    }
    #[cfg(not(windows))]
    {
        let _ = (cert, hash);
        Err(SignError::NotThere)
    }
}

/// Whether Windows trusts the issuer of `cert` (DER) at `at_unix` (seconds since 1970, UTC):
/// the chain leads to a trusted root and was valid then. No online revocation check. `None`
/// when that cannot be asked (not Windows).
pub fn trusted(cert: &[u8], at_unix: i64) -> Option<bool> {
    #[cfg(windows)]
    {
        Some(win::trusted(cert, at_unix))
    }
    #[cfg(not(windows))]
    {
        let _ = (cert, at_unix);
        None
    }
}

/// Seconds since 1970 (UTC) of "2026-12-22 14:05" (taken as UTC); `None` when not that form.
pub fn unix_time(text: &str) -> Option<i64> {
    let t = text.trim();
    let (date, time) = t.split_once(' ').unwrap_or((t, "00:00"));
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    let mut c = time.split(':').map(|x| x.parse::<i64>().ok());
    let (hh, mm) = (c.next().flatten().unwrap_or(0), c.next().flatten().unwrap_or(0));
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) || !(0..24).contains(&hh) || !(0..60).contains(&mm) {
        return None;
    }
    // Days from the civil date (H. Hinnant's algorithm).
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3600 + mm * 60)
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::Foundation::{FILETIME, GetLastError};
    use windows_sys::Win32::Security::Cryptography::{
        AT_KEYEXCHANGE, AT_SIGNATURE, BCRYPT_PAD_PKCS1, BCRYPT_PKCS1_PADDING_INFO, BCRYPT_SHA256_ALGORITHM, CALG_SHA_256, CERT_CHAIN_CONTEXT,
        CERT_CHAIN_PARA, CERT_CHAIN_POLICY_BASE, CERT_CHAIN_POLICY_PARA, CERT_CHAIN_POLICY_STATUS, CERT_CONTEXT, CERT_FIND_EXISTING,
        CERT_KEY_PROV_INFO_PROP_ID, CERT_NCRYPT_KEY_SPEC, CRYPT_ACQUIRE_PREFER_NCRYPT_KEY_FLAG, CertCloseStore, CertCreateCertificateContext,
        CertEnumCertificatesInStore, CertFindCertificateInStore, CertFreeCertificateChain, CertFreeCertificateContext, CertGetCertificateChain,
        CertGetCertificateContextProperty, CertOpenSystemStoreW, CertVerifyCertificateChainPolicy, CryptAcquireCertificatePrivateKey,
        CryptCreateHash, CryptDestroyHash, CryptReleaseContext, CryptSetHashParam, CryptSignHashW, HCERTSTORE, HP_HASHVAL,
        NCRYPT_WINDOW_HANDLE_PROPERTY, NCryptFreeObject, NCryptSetProperty, NCryptSignHash, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

    use super::{ALG_RSA, SignError};

    const ENC: u32 = X509_ASN_ENCODING | PKCS_7_ASN_ENCODING;
    const MAX_CERT: usize = 16 * 1024;
    const MAX_CERTS: usize = 200;

    /// HRESULTs and Win32 codes that mean "the user cancelled".
    fn cancelled(code: u32) -> bool {
        matches!(code, 0x8010_006E | 0x8009_0036 | 0x8007_04C7 | 1223)
    }

    fn failed(what: &str, code: u32) -> SignError {
        if cancelled(code) { SignError::Cancelled } else { SignError::Failed(format!("{what} 0x{code:08X}")) }
    }

    /// The user's personal store ("MY"), closed on drop.
    struct Store(HCERTSTORE);

    impl Store {
        fn open() -> Option<Store> {
            let name: Vec<u16> = "MY\0".encode_utf16().collect();
            // SAFETY: `name` is a NUL-terminated UTF-16 string that outlives the call; 0 means the
            // default provider.
            let h = unsafe { CertOpenSystemStoreW(0, name.as_ptr()) };
            (!h.is_null()).then_some(Store(h))
        }
    }

    impl Drop for Store {
        fn drop(&mut self) {
            // SAFETY: the handle came from CertOpenSystemStoreW and is closed once.
            unsafe {
                CertCloseStore(self.0, 0);
            }
        }
    }

    /// A certificate context, freed on drop.
    struct Ctx(*mut CERT_CONTEXT);

    impl Drop for Ctx {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the context came from a Cert* function that hands ownership to the caller
                // and is freed once.
                unsafe {
                    CertFreeCertificateContext(self.0);
                }
            }
        }
    }

    /// A context made from `der`; `None` when Windows cannot read it.
    fn context(der: &[u8]) -> Option<Ctx> {
        if der.is_empty() || der.len() > MAX_CERT {
            return None;
        }
        // SAFETY: `der` is a valid slice for the call; Windows copies what it needs.
        let c = unsafe { CertCreateCertificateContext(ENC, der.as_ptr(), der.len() as u32) };
        (!c.is_null()).then_some(Ctx(c))
    }

    pub fn certificates() -> Vec<Vec<u8>> {
        let Some(store) = Store::open() else { return Vec::new() };
        let mut out = Vec::new();
        let mut ctx: *mut CERT_CONTEXT = null_mut();
        loop {
            // SAFETY: the store is open; `ctx` is null or the context this enumeration returned last,
            // which the call frees.
            ctx = unsafe { CertEnumCertificatesInStore(store.0, ctx) };
            if ctx.is_null() {
                break;
            }
            let mut size = 0u32;
            // SAFETY: `ctx` is a valid context; only the size of the property is asked for.
            let has_key = unsafe { CertGetCertificateContextProperty(ctx, CERT_KEY_PROV_INFO_PROP_ID, null_mut(), &mut size) } != 0;
            // SAFETY: `ctx` is a valid, non-null context of the store.
            let (p, n) = unsafe { ((*ctx).pbCertEncoded, (*ctx).cbCertEncoded as usize) };
            if has_key && !p.is_null() && n > 0 && n <= MAX_CERT {
                // SAFETY: `p` points to `n` bytes owned by the context, alive until the next call.
                out.push(unsafe { std::slice::from_raw_parts(p, n) }.to_vec());
            }
            if out.len() >= MAX_CERTS {
                // SAFETY: the enumeration stops here, so the last context is freed by us.
                unsafe {
                    CertFreeCertificateContext(ctx);
                }
                break;
            }
        }
        out
    }

    /// A private key from CryptAcquireCertificatePrivateKey, released on drop when we own it.
    struct Key {
        handle: usize,
        ncrypt: bool,
        free: bool,
    }

    impl Drop for Key {
        fn drop(&mut self) {
            if self.free && self.handle != 0 {
                // SAFETY: the handle came from CryptAcquireCertificatePrivateKey with "caller frees"
                // set, and is released once with the matching function.
                unsafe {
                    if self.ncrypt {
                        NCryptFreeObject(self.handle);
                    } else {
                        CryptReleaseContext(self.handle, 0);
                    }
                }
            }
        }
    }

    pub fn sign(cert: &[u8], hash: &[u8], alg: &str) -> Result<Vec<u8>, SignError> {
        let store = Store::open().ok_or(SignError::NotFound)?;
        let probe = context(cert).ok_or(SignError::NotFound)?;
        // SAFETY: the store is open and `probe` a valid context; the result is ours to free.
        let found = Ctx(unsafe { CertFindCertificateInStore(store.0, ENC, 0, CERT_FIND_EXISTING, probe.0 as *const c_void, null()) });
        if found.0.is_null() {
            return Err(SignError::NotFound);
        }
        let (mut handle, mut spec, mut free) = (0usize, 0u32, 0i32);
        // SAFETY: `found` is a valid context; the out pointers point to local variables.
        let ok =
            unsafe { CryptAcquireCertificatePrivateKey(found.0, CRYPT_ACQUIRE_PREFER_NCRYPT_KEY_FLAG, null(), &mut handle, &mut spec, &mut free) };
        if ok == 0 {
            // SAFETY: reads the calling thread's last error.
            let code = unsafe { GetLastError() };
            return Err(if cancelled(code) { SignError::Cancelled } else { SignError::NoKey(format!("0x{code:08X}")) });
        }
        let key = Key { handle, ncrypt: spec == CERT_NCRYPT_KEY_SPEC, free: free != 0 };
        if key.ncrypt { sign_cng(&key, hash, alg) } else { sign_capi(&key, spec, hash, alg) }
    }

    fn sign_cng(key: &Key, hash: &[u8], alg: &str) -> Result<Vec<u8>, SignError> {
        // The PIN window belongs to ShapePilot's window, so it shows in front of it.
        // SAFETY: no arguments; returns a window handle or null.
        let hwnd = unsafe { GetForegroundWindow() };
        if !hwnd.is_null() {
            // SAFETY: the key handle is valid; the property value is the handle's bytes, read during
            // the call only. A failure only means the window may show elsewhere.
            unsafe {
                NCryptSetProperty(
                    key.handle,
                    NCRYPT_WINDOW_HANDLE_PROPERTY,
                    (&hwnd as *const _) as *const u8,
                    std::mem::size_of_val(&hwnd) as u32,
                    0,
                );
            }
        }
        let info = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let (pad, flags): (*const c_void, u32) =
            if alg == ALG_RSA { ((&info as *const BCRYPT_PKCS1_PADDING_INFO) as *const c_void, BCRYPT_PAD_PKCS1) } else { (null(), 0) };
        let mut len = 0u32;
        // SAFETY: valid key handle; `pad` points to `info` (alive here) or is null; `hash` is valid;
        // a null output asks for the size.
        let hr = unsafe { NCryptSignHash(key.handle, pad, hash.as_ptr(), hash.len() as u32, null_mut(), 0, &mut len, flags) };
        if hr != 0 {
            return Err(failed("NCryptSignHash", hr as u32));
        }
        if len == 0 || len > 4096 {
            return Err(SignError::Failed("NCryptSignHash size".into()));
        }
        let mut sig = vec![0u8; len as usize];
        // SAFETY: as above, with an output buffer of `len` bytes.
        let hr = unsafe { NCryptSignHash(key.handle, pad, hash.as_ptr(), hash.len() as u32, sig.as_mut_ptr(), len, &mut len, flags) };
        if hr != 0 {
            return Err(failed("NCryptSignHash", hr as u32));
        }
        sig.truncate(len as usize);
        Ok(sig)
    }

    /// Older card software (a CryptoAPI provider): RSA with SHA-256 only.
    fn sign_capi(key: &Key, spec: u32, hash: &[u8], alg: &str) -> Result<Vec<u8>, SignError> {
        if alg != ALG_RSA || (spec != AT_SIGNATURE && spec != AT_KEYEXCHANGE) || hash.len() != 32 {
            return Err(SignError::Unsupported);
        }
        let mut h = 0usize;
        // SAFETY: valid provider handle; `h` receives the hash handle.
        if unsafe { CryptCreateHash(key.handle, CALG_SHA_256, 0, 0, &mut h) } == 0 {
            return Err(SignError::Unsupported);
        }
        struct Hash(usize);
        impl Drop for Hash {
            fn drop(&mut self) {
                // SAFETY: the hash handle came from CryptCreateHash and is destroyed once.
                unsafe {
                    CryptDestroyHash(self.0);
                }
            }
        }
        let h = Hash(h);
        // SAFETY: valid hash handle; `hash` holds the 32 bytes of the SHA-256 value.
        if unsafe { CryptSetHashParam(h.0, HP_HASHVAL, hash.as_ptr(), 0) } == 0 {
            // SAFETY: reads the calling thread's last error.
            return Err(failed("CryptSetHashParam", unsafe { GetLastError() }));
        }
        let mut len = 0u32;
        // SAFETY: valid hash handle; a null output asks for the size.
        if unsafe { CryptSignHashW(h.0, spec, null(), 0, null_mut(), &mut len) } == 0 {
            // SAFETY: reads the calling thread's last error.
            return Err(failed("CryptSignHash", unsafe { GetLastError() }));
        }
        if len == 0 || len > 4096 {
            return Err(SignError::Failed("CryptSignHash size".into()));
        }
        let mut sig = vec![0u8; len as usize];
        // SAFETY: as above, with an output buffer of `len` bytes.
        if unsafe { CryptSignHashW(h.0, spec, null(), 0, sig.as_mut_ptr(), &mut len) } == 0 {
            // SAFETY: reads the calling thread's last error.
            return Err(failed("CryptSignHash", unsafe { GetLastError() }));
        }
        sig.truncate(len as usize);
        // CryptoAPI gives the signature little-endian.
        sig.reverse();
        Ok(sig)
    }

    pub fn trusted(cert: &[u8], at_unix: i64) -> bool {
        let Some(ctx) = context(cert) else { return false };
        let t = (at_unix.max(0) as u64 + 11_644_473_600) * 10_000_000;
        let ft = FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 };
        let para = CERT_CHAIN_PARA { cbSize: std::mem::size_of::<CERT_CHAIN_PARA>() as u32, ..Default::default() };
        let mut chain: *mut CERT_CHAIN_CONTEXT = null_mut();
        // SAFETY: null engine = the current user's; `ctx`, `ft` and `para` are valid for the call;
        // flags 0 = no revocation check; `chain` receives a chain we free below.
        let ok = unsafe { CertGetCertificateChain(null_mut(), ctx.0, &ft, null_mut(), &para, 0, null(), &mut chain) };
        if ok == 0 || chain.is_null() {
            return false;
        }
        let policy = CERT_CHAIN_POLICY_PARA { cbSize: std::mem::size_of::<CERT_CHAIN_POLICY_PARA>() as u32, ..Default::default() };
        let mut status = CERT_CHAIN_POLICY_STATUS { cbSize: std::mem::size_of::<CERT_CHAIN_POLICY_STATUS>() as u32, ..Default::default() };
        // SAFETY: `chain` is the valid chain from above; `policy` and `status` are valid structs.
        let ok = unsafe { CertVerifyCertificateChainPolicy(CERT_CHAIN_POLICY_BASE, chain, &policy, &mut status) };
        // SAFETY: the chain came from CertGetCertificateChain and is freed once.
        unsafe {
            CertFreeCertificateChain(chain);
        }
        ok != 0 && status.dwError == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_other_systems() {
        assert_eq!(unix_time("1970-01-01 00:00"), Some(0));
        assert_eq!(unix_time("2026-12-22 14:05"), Some(1_797_948_300));
        assert_eq!(unix_time("2000-02-29"), Some(951_782_400));
        assert_eq!(unix_time("nonsense"), None);
        assert_eq!(sign(b"x", &[0; 32], "md5"), Err(SignError::Unsupported));
        if !available() {
            assert!(certificates().is_empty());
            assert_eq!(sign(b"x", &[0; 32], ALG_RSA), Err(SignError::NotThere));
            assert_eq!(trusted(b"x", 0), None);
        }
    }
}
