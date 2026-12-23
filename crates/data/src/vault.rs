//! Secrets in the settings, encrypted. The key is made once and lies in the key store of the
//! system (Windows Credential Manager, GNOME Keyring or another Secret Service), so the settings
//! alone are worth nothing. The store may ask the user to unlock it: call from a background
//! thread.

use std::sync::Mutex;

use cadcraft_shapes::secure;

const SERVICE: &str = "io.github.nea1971.ShapePilot";
const ENTRY: &str = "settings-key";

static KEY: Mutex<Option<[u8; 32]>> = Mutex::new(None);

/// The key of this computer, made at the first use. One at a time: two threads must not make two.
fn key() -> Result<[u8; 32], String> {
    let mut k = KEY.lock().map_err(|e| e.to_string())?;
    if let Some(k) = *k {
        return Ok(k);
    }
    let e = keyring::Entry::new(SERVICE, ENTRY).map_err(|e| e.to_string())?;
    let read = |t: &str| secure::unhex(t.trim()).and_then(|b| <[u8; 32]>::try_from(b).ok());
    let found = match e.get_password() {
        Ok(t) => read(&t).ok_or("the key in the key store is damaged")?,
        Err(keyring::Error::NoEntry) => {
            let mut b = [0u8; 32];
            getrandom::fill(&mut b).map_err(|e| e.to_string())?;
            e.set_password(&secure::hex(&b)).map_err(|e| e.to_string())?;
            // Only a key that can be read again is of use.
            e.get_password().ok().and_then(|t| read(&t)).filter(|x| *x == b).ok_or("the key store did not keep the key")?
        }
        Err(e) => return Err(e.to_string()),
    };
    *k = Some(found);
    Ok(found)
}

/// Use this key instead of the system's (tests).
pub fn use_key(k: [u8; 32]) {
    if let Ok(mut x) = KEY.lock() {
        *x = Some(k);
    }
}

/// `text` encrypted; empty stays empty.
pub fn seal(text: &str) -> Result<String, String> {
    if text.is_empty() {
        return Ok(String::new());
    }
    secure::seal(text.as_bytes(), &key()?).map(|b| secure::hex(&b)).map_err(|e| format!("{e:?}"))
}

/// What [`seal`] encrypted.
pub fn open(sealed: &str) -> Result<String, String> {
    if sealed.is_empty() {
        return Ok(String::new());
    }
    let b = secure::unhex(sealed).ok_or("unreadable")?;
    let t = secure::unseal(&b, &key()?).map_err(|e| format!("{e:?}"))?;
    String::from_utf8(t).map_err(|e| e.to_string())
}
