//! Pictures in a drawing: the image files themselves, kept once per content and referred to by
//! shapes ([`Picture`]). Files (.spdx, stencils) carry them as `media/<id>` entries; while the
//! program runs they live in one store for the whole process (one drawing per window and
//! process), so undo, copies and masters can refer to them freely.
//!
//! The id is a hash of the content plus the format, e.g. `3f2a9c0d11e4b5a7.png`: the same picture
//! inserted twice is stored once.

use std::collections::{BTreeSet, HashMap};
use std::io::{Read, Write};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use serde::{Deserialize, Serialize};

use crate::shapes::Shape;

/// Largest picture file kept, bytes.
pub const MAX_BYTES: usize = 200 << 20;
/// Folder of the pictures in a file.
pub const DIR: &str = "media/";

/// A picture on a shape: the shape's box shows it, less what is cropped away.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Picture {
    /// The picture in the store ([`get`]).
    pub id: String,
    /// Size of the picture in pixels.
    pub px: (u32, u32),
    /// Parts cut away at the left, bottom, right and top, as parts of the whole picture (0–1).
    pub crop: [f64; 4],
}

impl Picture {
    /// A picture without cropping.
    pub fn new(id: &str, px: (u32, u32)) -> Picture {
        Picture { id: id.to_string(), px, crop: [0.0; 4] }
    }

    /// Whether some of it is cropped away.
    pub fn cropped(&self) -> bool {
        self.crop.iter().any(|c| *c > 1e-9)
    }

    /// Bring values into safe ranges (they may come from a file): at least 2 % stays visible
    /// each way.
    pub fn sanitize(&mut self) {
        self.id.truncate(64);
        for c in &mut self.crop {
            *c = if c.is_finite() { c.clamp(0.0, 0.98) } else { 0.0 };
        }
        for (a, b) in [(0, 2), (1, 3)] {
            let over = self.crop[a] + self.crop[b] - 0.98;
            if over > 0.0 {
                self.crop[a] = (self.crop[a] - over / 2.0).max(0.0);
                self.crop[b] = (self.crop[b] - over / 2.0).max(0.0);
            }
        }
        self.px = (self.px.0.min(1_000_000), self.px.1.min(1_000_000));
    }

    /// The visible part as parts of the whole picture: left, bottom, right, top (y up).
    pub fn visible(&self) -> [f64; 4] {
        [self.crop[0], self.crop[1], 1.0 - self.crop[2], 1.0 - self.crop[3]]
    }
}

/// Something from another program that this one keeps but cannot show (an EMF picture, an
/// embedded Excel table …): shown as a placeholder, written back unchanged on export to Visio.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Foreign {
    /// The attributes of Visio's ForeignData element (ForeignType, ObjectType …), as they were.
    pub attrs: Vec<(String, String)>,
    /// The data in the store ([`get`]).
    pub data: String,
    /// The picture an embedded object shows (in the store), if it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<String>,
    /// Parts cut away at the left, bottom, right and top, as for a [`Picture`].
    pub crop: [f64; 4],
    /// The placeholder's own label (not written back as text).
    pub label: String,
}

impl Foreign {
    /// Bring values into safe ranges (they may come from a file).
    pub fn sanitize(&mut self) {
        self.attrs.truncate(50);
        for (k, v) in &mut self.attrs {
            k.truncate(100);
            v.truncate(1000);
        }
        self.data.truncate(64);
        let mut p = Picture { crop: self.crop, ..Picture::default() };
        p.sanitize();
        self.crop = p.crop;
        self.label.truncate(200);
    }

    /// The Visio foreign type (EnhMetaFile, Object …).
    pub fn kind(&self) -> &str {
        self.attrs.iter().find(|(k, _)| k == "ForeignType").map_or("", |(_, v)| v.as_str())
    }
}

/// Formats kept without being shown (see [`Foreign`]).
pub const RAW_EXTS: [&str; 9] = ["emf", "wmf", "bin", "xlsx", "xlsm", "docx", "pptx", "vsdx", "dat"];

/// Keep data of another program (format `ext` from [`RAW_EXTS`], else "dat"); its id, or `None`
/// if too large.
pub fn put_raw(bytes: Vec<u8>, ext: &str) -> Option<String> {
    if bytes.len() > MAX_BYTES || bytes.is_empty() {
        return None;
    }
    let ext = ext.to_ascii_lowercase();
    let ext = if RAW_EXTS.contains(&ext.as_str()) { ext } else { "dat".to_string() };
    let id = format!("{:016x}.{ext}", hash(&bytes));
    store().entry(id.clone()).or_insert_with(|| Arc::new(bytes));
    Some(id)
}

/// Whether a stored item is a picture this program can show (not [`RAW_EXTS`] data).
pub fn is_picture(id: &str) -> bool {
    !RAW_EXTS.contains(&format_of(id))
}

/// The format of picture bytes by their first bytes, as a file extension.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        Some("png")
    } else if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("gif")
    } else if b.starts_with(b"BM") && b.len() > 26 {
        Some("bmp")
    } else if b.len() > 12 && b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        Some("webp")
    } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        Some("tif")
    } else if b.starts_with(crate::vecpic::MAGIC) {
        Some("spv")
    } else {
        None
    }
}

/// The size of a picture in pixels from its header, without decoding it (`None` if unknown).
pub fn dims(b: &[u8]) -> Option<(u32, u32)> {
    let be16 = |i: usize| b.get(i..i + 2).map(|x| u32::from(u16::from_be_bytes([x[0], x[1]])));
    let le16 = |i: usize| b.get(i..i + 2).map(|x| u32::from(u16::from_le_bytes([x[0], x[1]])));
    let be32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]));
    let le32 = |i: usize| b.get(i..i + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    let le24 = |i: usize| b.get(i..i + 3).map(|x| u32::from(x[0]) | u32::from(x[1]) << 8 | u32::from(x[2]) << 16);
    let size = match sniff(b)? {
        "png" => (be32(16)?, be32(20)?),
        "spv" => (le32(4)?, le32(8)?),
        "gif" => (le16(6)?, le16(8)?),
        "bmp" => (le32(18)?, (le32(22)? as i32).unsigned_abs()),
        "jpg" => {
            // Walk the segments to the frame header (SOF0–SOF15 without DHT, JPG, DAC).
            let mut i = 2;
            loop {
                if *b.get(i)? != 0xFF {
                    return None;
                }
                let m = *b.get(i + 1)?;
                if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
                    break (be16(i + 7)?, be16(i + 5)?);
                }
                i += 2 + be16(i + 2)? as usize;
            }
        }
        "webp" => match b.get(12..16)? {
            b"VP8X" => (le24(24)? + 1, le24(27)? + 1),
            b"VP8L" => {
                let v = le32(21)?;
                ((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1)
            }
            b"VP8 " => (le16(26)? & 0x3FFF, le16(28)? & 0x3FFF),
            _ => return None,
        },
        _ => return None,
    };
    (size.0 > 0 && size.1 > 0).then_some(size)
}

/// Whether an id is one this program gives out (hex hash, dot, format): safe as a file name.
pub fn valid_id(id: &str) -> bool {
    let Some((hash, ext)) = id.split_once('.') else { return false };
    hash.len() == 16 && hash.bytes().all(|c| c.is_ascii_hexdigit()) && (matches!(ext, "png" | "jpg" | "gif" | "bmp" | "webp" | "tif" | "spv") || RAW_EXTS.contains(&ext))
}

/// The format of a stored picture (its id's extension).
pub fn format_of(id: &str) -> &str {
    id.rsplit_once('.').map_or("", |(_, e)| e)
}

fn hash(b: &[u8]) -> u64 {
    // FNV-1a, with the length mixed in.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for x in b {
        h ^= u64::from(*x);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^ (b.len() as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

fn store() -> MutexGuard<'static, HashMap<String, Arc<Vec<u8>>>> {
    static STORE: OnceLock<Mutex<HashMap<String, Arc<Vec<u8>>>>> = OnceLock::new();
    STORE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keep a picture; its id, or `None` if the bytes are no picture this program knows or too large.
pub fn put(bytes: Vec<u8>) -> Option<String> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let ext = sniff(&bytes)?;
    let id = format!("{:016x}.{ext}", hash(&bytes));
    store().entry(id.clone()).or_insert_with(|| Arc::new(bytes));
    Some(id)
}

/// A kept picture.
pub fn get(id: &str) -> Option<Arc<Vec<u8>>> {
    store().get(id).cloned()
}

/// The ids of the pictures `shapes` use (groups included).
pub fn used<'a>(shapes: impl IntoIterator<Item = &'a Shape>) -> BTreeSet<String> {
    fn walk(s: &Shape, depth: usize, out: &mut BTreeSet<String>) {
        if let Some(p) = &s.image {
            out.insert(p.id.clone());
        }
        if let Some(f) = &s.foreign {
            out.insert(f.data.clone());
            out.extend(f.preview.clone());
        }
        if depth < crate::shapes::MAX_DEPTH {
            for c in &s.children {
                walk(c, depth + 1, out);
            }
        }
    }
    let mut out = BTreeSet::new();
    for s in shapes {
        walk(s, 0, &mut out);
    }
    out
}

/// Write the pictures `ids` into a ZIP being written (not compressed again: they are).
pub fn write_zip<W: Write + std::io::Seek>(z: &mut zip::ZipWriter<W>, ids: &BTreeSet<String>) -> Result<(), String> {
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for id in ids {
        let Some(bytes) = get(id) else { continue };
        if !valid_id(id) {
            continue;
        }
        z.start_file(format!("{DIR}{id}"), opt).map_err(|e| e.to_string())?;
        z.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Read the pictures of a ZIP into the store; how many there were.
pub fn read_zip<R: Read + std::io::Seek>(z: &mut zip::ZipArchive<R>) -> usize {
    let names: Vec<String> = z.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).filter(|n| n.starts_with(DIR)).collect();
    let mut n = 0;
    for name in names.iter().take(100_000) {
        let id = &name[DIR.len()..];
        if !valid_id(id) || get(id).is_some() {
            continue;
        }
        let Ok(f) = z.by_name(name) else { continue };
        let mut bytes = Vec::new();
        if f.take(MAX_BYTES as u64).read_to_end(&mut bytes).is_err() || (is_picture(id) && sniff(&bytes).is_none()) {
            continue;
        }
        store().insert(id.to_string(), Arc::new(bytes));
        n += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_are_kept_once_and_found_by_id() {
        let png = [0x89, b'P', b'N', b'G', 1, 2, 3].to_vec();
        let a = put(png.clone()).unwrap_or_default();
        assert_eq!(put(png.clone()), Some(a.clone()));
        assert!(valid_id(&a) && a.ends_with(".png"));
        assert_eq!(get(&a).as_deref(), Some(&png));
        assert_eq!(put(b"no picture".to_vec()), None);
        assert!(!valid_id("../x.png") && !valid_id("0123456789abcdef.exe"));
        assert_eq!(sniff(b"GIF89a...."), Some("gif"));
        assert_eq!(dims(b"GIF89a\x20\x00\x10\x00rest"), Some((32, 16)));
        let mut png_head = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png_head.extend_from_slice(&[0, 0, 1, 0, 0, 0, 0, 200]);
        assert_eq!(dims(&png_head), Some((256, 200)));
    }

    #[test]
    fn crop_stays_visible() {
        let mut p = Picture { crop: [0.7, f64::NAN, 0.6, 0.0], ..Picture::new("x", (10, 10)) };
        p.sanitize();
        assert!(p.crop[0] + p.crop[2] <= 0.98 + 1e-9 && p.crop[1] == 0.0);
        let v = p.visible();
        assert!(v[2] > v[0]);
    }
}
