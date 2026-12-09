//! Fonts installed on the computer for shape text: found in the usual font folders (read in the
//! background at start, only the name and style tables), loaded into egui when first used.
//!
//! A font that is missing is replaced by a font of the same widths if one is installed (Calibri
//! by Carlito, Arial by Liberation Sans, …: see [`SUBSTITUTES`]); the name in the drawing stays.
//! Otherwise, and while a font is not loaded yet, the built-in font is used.

use std::collections::BTreeMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

impl crate::ShapeApp {
    /// The font a text without its own font is shown in, with "(Standard)": the first face of
    /// the proportional family (egui's Ubuntu Light, or the system font put before it).
    pub(crate) fn builtin_font(&self) -> String {
        let first = self
            .last_ctx
            .as_ref()
            .and_then(|c| c.fonts(|f| f.definitions().families.get(&egui::FontFamily::Proportional).and_then(|v| v.first().cloned())));
        let name = match first.as_deref() {
            None | Some("Ubuntu-Light") => "Ubuntu Light".to_string(),
            Some("system-ui") => {
                if cfg!(windows) {
                    "Segoe UI".to_string()
                } else {
                    "DejaVu Sans".to_string()
                }
            }
            Some(n) => n.replace(['-', '_'], " "),
        };
        format!("{name} ({})", self.t("fmt.font_builtin"))
    }
}

/// One face in a font file.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub path: PathBuf,
    /// Face index in a collection (.ttc), else 0.
    pub index: u32,
    pub family: String,
    pub weight: u16,
    pub italic: bool,
}

/// The faces of a family: regular, bold, italic, bold italic.
#[derive(Clone, Debug, Default)]
pub struct Family {
    pub faces: [Option<Face>; 4],
}

fn slot(bold: bool, italic: bool) -> usize {
    usize::from(bold) + 2 * usize::from(italic)
}

#[derive(Default)]
struct Inner {
    /// All families by name, once the search is done.
    families: Option<BTreeMap<String, Family>>,
    /// Face keys handed to egui, with the pass they were handed over in.
    loaded: BTreeMap<String, u64>,
    /// The pass in which fonts were last handed to egui (one per pass, so none is lost).
    last_set: Option<u64>,
    /// How many fonts were handed to egui so far.
    loads: u64,
}

/// Fonts of the same widths for common fonts that are often missing on Linux (so text breaks at
/// the same places), in the order they are tried.
pub const SUBSTITUTES: &[(&str, &[&str])] = &[
    ("Calibri", &["Carlito"]),
    ("Cambria", &["Caladea"]),
    ("Arial", &["Liberation Sans", "Arimo", "Helvetica"]),
    ("Helvetica", &["Arial", "Liberation Sans", "Arimo"]),
    ("Times New Roman", &["Liberation Serif", "Tinos"]),
    ("Courier New", &["Liberation Mono", "Cousine"]),
];

/// The installed family for `name`: by its name (also in other letter case), else a substitute.
fn lookup<'a>(families: &'a BTreeMap<String, Family>, name: &str) -> Option<&'a Family> {
    let by = |n: &str| families.get(n).or_else(|| families.iter().find(|(k, _)| k.eq_ignore_ascii_case(n)).map(|(_, f)| f));
    by(name).or_else(|| SUBSTITUTES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name.trim())).and_then(|(_, subs)| subs.iter().find_map(|s| by(s))))
}

/// The installed fonts; cheap to clone, shared with the search thread.
#[derive(Clone, Default)]
pub struct FontStore {
    inner: Arc<Mutex<Inner>>,
}

impl FontStore {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Start looking for installed fonts in the background.
    pub fn start(&self) {
        let me = self.clone();
        let spawned = std::thread::Builder::new().name("shapepilot-fonts".into()).spawn(move || {
            let found = scan(&font_dirs());
            me.lock().families = Some(found);
        });
        if spawned.is_err() {
            self.lock().families = Some(BTreeMap::new());
        }
    }

    /// Family names, sorted; empty while the search runs.
    pub fn names(&self) -> Vec<String> {
        self.lock().families.as_ref().map(|f| f.keys().cloned().collect()).unwrap_or_default()
    }

    /// How many fonts were handed to egui so far (output waits until it stops changing).
    pub fn loads(&self) -> u64 {
        self.lock().loads
    }

    /// Whether the search is done.
    pub fn ready(&self) -> bool {
        self.lock().families.is_some()
    }

    /// Whether `bold` / `italic` have their own face in `family` (else egui draws the regular
    /// face, italic slanted).
    pub fn has(&self, family: &str, bold: bool, italic: bool) -> bool {
        self.lock().families.as_ref().and_then(|f| lookup(f, family)).is_some_and(|f| f.faces[slot(bold, italic)].is_some())
    }

    /// The egui family for `family` in the given style: the best face is loaded on first use. Until
    /// it is in egui's fonts (from the next frame) or if the font is missing: `None`, so the
    /// built-in font is used.
    pub fn family(&self, ctx: &egui::Context, family: &str, bold: bool, italic: bool) -> Option<egui::FontFamily> {
        if family.is_empty() {
            return None;
        }
        let face = {
            let inner = self.lock();
            let fam = lookup(inner.families.as_ref()?, family)?;
            let want = slot(bold, italic);
            // The asked face, else without italic, else regular.
            [want, slot(bold, false), 0].into_iter().find_map(|i| fam.faces[i].clone())?
        };
        let key = format!("sp:{}#{}", face.path.display(), face.index);
        let fam_id = egui::FontFamily::Name(key.clone().into());
        let known = ctx.fonts(|f| f.definitions().families.contains_key(&fam_id));
        if known {
            return Some(fam_id);
        }
        let pass = ctx.cumulative_pass_nr();
        let mut inner = self.lock();
        // Asked for and not there yet; asked again if the fonts were replaced meanwhile.
        if inner.loaded.get(&key).is_some_and(|p| pass <= p + 3) || inner.last_set == Some(pass) {
            ctx.request_repaint();
            return None;
        }
        inner.loaded.insert(key.clone(), pass);
        inner.last_set = Some(pass);
        inner.loads += 1;
        drop(inner);
        ctx.request_repaint();
        let Ok(bytes) = std::fs::read(&face.path) else {
            // Not readable: do not try again.
            self.lock().loaded.insert(key, u64::MAX / 2);
            return None;
        };
        let mut defs = ctx.fonts(|f| f.definitions().clone());
        let fallback = defs.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
        defs.font_data.insert(key.clone(), Arc::new(egui::FontData::from_blob(Arc::new(bytes), face.index)));
        let mut chain = vec![key];
        chain.extend(fallback);
        defs.families.insert(fam_id, chain);
        ctx.set_fonts(defs);
        None
    }
}

/// The folders fonts are installed in on this system.
pub fn font_dirs() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let mut v = Vec::new();
    if cfg!(windows) {
        if let Some(w) = std::env::var_os("WINDIR") {
            v.push(PathBuf::from(w).join("Fonts"));
        } else {
            v.push(PathBuf::from("C:\\Windows\\Fonts"));
        }
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        v.push(PathBuf::from("/System/Library/Fonts"));
        v.push(PathBuf::from("/Library/Fonts"));
        if let Some(h) = &home {
            v.push(h.join("Library").join("Fonts"));
        }
    } else {
        v.push(PathBuf::from("/usr/share/fonts"));
        v.push(PathBuf::from("/usr/local/share/fonts"));
        if let Some(d) = std::env::var_os("XDG_DATA_HOME") {
            v.push(PathBuf::from(d).join("fonts"));
        }
        if let Some(h) = &home {
            v.push(h.join(".local").join("share").join("fonts"));
            v.push(h.join(".fonts"));
        }
    }
    v
}

/// All families in `dirs` (and their subfolders).
pub fn scan(dirs: &[PathBuf]) -> BTreeMap<String, Family> {
    let mut files = Vec::new();
    for d in dirs {
        walk(d, 0, &mut files);
    }
    files.sort();
    files.dedup();
    let mut faces = Vec::new();
    for f in files.iter().take(20_000) {
        faces.extend(read_faces(f));
    }
    group(faces)
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if depth < 6 {
                walk(&p, depth + 1, out);
            }
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| matches!(x.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc")) {
            out.push(p);
        }
    }
}

/// Sort faces into families: per style the face closest to normal weight (400) or bold (700).
pub fn group(faces: Vec<Face>) -> BTreeMap<String, Family> {
    let mut m: BTreeMap<String, Family> = BTreeMap::new();
    for f in faces {
        let bold = f.weight >= 600;
        let target = if bold { 700 } else { 400 };
        if !(300..=900).contains(&f.weight) {
            continue;
        }
        let fam = m.entry(f.family.clone()).or_default();
        let s = slot(bold, f.italic);
        let better = fam.faces[s].as_ref().is_none_or(|o| f.weight.abs_diff(target) < o.weight.abs_diff(target));
        if better {
            fam.faces[s] = Some(f);
        }
    }
    // A family needs a regular face: take the next best one.
    for fam in m.values_mut() {
        if fam.faces[0].is_none() {
            fam.faces[0] = fam.faces.iter().flatten().next().cloned();
        }
    }
    m.retain(|_, f| f.faces[0].is_some());
    m
}

/// Reads parts of a file.
struct Src {
    file: std::fs::File,
    len: u64,
}

impl Src {
    fn at(&mut self, off: u64, len: usize) -> Option<Vec<u8>> {
        if off.checked_add(len as u64)? > self.len || len > 4 << 20 {
            return None;
        }
        self.file.seek(SeekFrom::Start(off)).ok()?;
        let mut b = vec![0; len];
        self.file.read_exact(&mut b).ok()?;
        Some(b)
    }
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]))
}

/// The faces in a font file (several in a collection); unreadable files give none.
pub fn read_faces(path: &Path) -> Vec<Face> {
    let Ok(file) = std::fs::File::open(path) else { return Vec::new() };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    let mut src = Src { file, len };
    let Some(head) = src.at(0, 12) else { return Vec::new() };
    let offsets: Vec<u32> = if head.get(0..4) == Some(b"ttcf") {
        let n = u32_at(&head, 8).unwrap_or(0).min(64) as usize;
        src.at(12, 4 * n).map(|b| (0..n).filter_map(|i| u32_at(&b, 4 * i)).collect()).unwrap_or_default()
    } else {
        vec![0]
    };
    offsets
        .iter()
        .enumerate()
        .filter_map(|(i, off)| {
            let info = face_info(&mut src, u64::from(*off))?;
            Some(Face { path: path.to_path_buf(), index: i as u32, family: info.0, weight: info.1, italic: info.2 })
        })
        .collect()
}

/// Family name, weight and italic of the face whose table directory is at `off`; `None` for
/// condensed or expanded faces and symbol fonts without a usable name.
fn face_info(src: &mut Src, off: u64) -> Option<(String, u16, bool)> {
    let head = src.at(off, 12)?;
    let n = usize::from(u16_at(&head, 4)?.min(200));
    let dir = src.at(off + 12, 16 * n)?;
    let mut name = None;
    let mut os2 = None;
    for i in 0..n {
        let r = 16 * i;
        let tag = dir.get(r..r + 4)?;
        let (o, l) = (u64::from(u32_at(&dir, r + 8)?), u32_at(&dir, r + 12)? as usize);
        match tag {
            b"name" => name = Some((o, l)),
            b"OS/2" => os2 = Some((o, l)),
            _ => {}
        }
    }
    let (no, nl) = name?;
    let nt = src.at(no, nl.min(1 << 20))?;
    let fam = name_string(&nt, 16).or_else(|| name_string(&nt, 1))?;
    let sub = name_string(&nt, 17).or_else(|| name_string(&nt, 2)).unwrap_or_default().to_lowercase();
    let (mut weight, mut italic, mut width) = (if sub.contains("bold") { 700 } else { 400 }, sub.contains("italic") || sub.contains("oblique"), 5);
    if let Some((oo, ol)) = os2
        && let Some(t) = src.at(oo, ol.min(128))
    {
        if let (Some(w), Some(wd)) = (u16_at(&t, 4), u16_at(&t, 6)) {
            weight = w;
            width = wd;
        }
        if let Some(fs) = u16_at(&t, 62) {
            italic = italic || fs & 1 != 0 || fs & (1 << 9) != 0;
        }
    }
    if width != 5 && width != 0 {
        return None;
    }
    let fam = fam.trim().to_string();
    (!fam.is_empty() && !fam.starts_with('.')).then_some((fam, weight, italic))
}

/// Name `id` from a name table: Windows English (UTF-16) first, then any Windows, then Mac Roman.
fn name_string(t: &[u8], id: u16) -> Option<String> {
    let count = usize::from(u16_at(t, 2)?);
    let store = usize::from(u16_at(t, 4)?);
    let mut best: Option<(u8, String)> = None;
    for i in 0..count.min(2000) {
        let r = 6 + 12 * i;
        let (plat, enc, lang, nid) = (u16_at(t, r)?, u16_at(t, r + 2)?, u16_at(t, r + 4)?, u16_at(t, r + 6)?);
        if nid != id {
            continue;
        }
        let (len, off) = (usize::from(u16_at(t, r + 8)?), usize::from(u16_at(t, r + 10)?));
        let Some(raw) = t.get(store + off..store + off + len) else { continue };
        let (rank, s) = match (plat, enc) {
            (3, 1 | 10) | (0, _) => {
                let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                (if plat == 3 && lang == 0x0409 { 0 } else { 1 }, String::from_utf16_lossy(&units))
            }
            (1, 0) => (2, raw.iter().map(|b| char::from(*b)).collect()),
            _ => continue,
        };
        if best.as_ref().is_none_or(|b| rank < b.0) {
            best = Some((rank, s));
        }
    }
    best.map(|b| b.1).filter(|s| !s.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minimal font file with a name table (family, subfamily) and an OS/2 table.
    fn fake_font(family: &str, sub: &str, weight: u16, fs_sel: u16) -> Vec<u8> {
        let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
        let (f, s) = (utf16(family), utf16(sub));
        let mut name = Vec::new();
        name.extend(0u16.to_be_bytes());
        name.extend(2u16.to_be_bytes());
        name.extend((6u16 + 24).to_be_bytes());
        for (id, off, len) in [(1u16, 0usize, f.len()), (2, f.len(), s.len())] {
            for v in [3u16, 1, 0x0409, id, len as u16, off as u16] {
                name.extend(v.to_be_bytes());
            }
        }
        name.extend(&f);
        name.extend(&s);
        let mut os2 = vec![0u8; 64];
        os2[4..6].copy_from_slice(&weight.to_be_bytes());
        os2[6..8].copy_from_slice(&5u16.to_be_bytes());
        os2[62..64].copy_from_slice(&fs_sel.to_be_bytes());
        let mut out = Vec::new();
        out.extend(0x0001_0000u32.to_be_bytes());
        out.extend(2u16.to_be_bytes());
        out.extend([0u8; 6]);
        let name_off = 12 + 32;
        let os2_off = name_off + name.len();
        for (tag, off, len) in [(b"name", name_off, name.len()), (b"OS/2", os2_off, os2.len())] {
            out.extend(tag);
            out.extend(0u32.to_be_bytes());
            out.extend((off as u32).to_be_bytes());
            out.extend((len as u32).to_be_bytes());
        }
        out.extend(name);
        out.extend(os2);
        out
    }

    #[test]
    fn reads_names_and_styles_and_groups_families() {
        let dir = std::env::temp_dir().join(format!("sp-fonts-{}", std::process::id()));
        let sub = dir.join("deep");
        let _ = std::fs::create_dir_all(&sub);
        let files = [
            ("a.ttf", fake_font("Test Sans", "Regular", 400, 0x40)),
            ("b.TTF", fake_font("Test Sans", "Bold", 700, 0x20)),
            ("deep/c.otf", fake_font("Test Sans", "Italic", 400, 1)),
            ("d.ttf", fake_font("Test Sans", "Light", 300, 0)),
            ("e.ttf", b"not a font".to_vec()),
            ("f.txt", fake_font("Other", "Regular", 400, 0)),
        ];
        for (n, b) in &files {
            let _ = std::fs::write(dir.join(n), b);
        }
        let fams = scan(std::slice::from_ref(&dir));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(fams.keys().cloned().collect::<Vec<_>>(), vec!["Test Sans".to_string()]);
        let f = &fams["Test Sans"];
        assert_eq!(f.faces[0].as_ref().map(|x| x.weight), Some(400), "regular beats light");
        assert!(f.faces[1].is_some() && f.faces[2].is_some() && f.faces[3].is_none());
        assert!(f.faces[2].as_ref().is_some_and(|x| x.italic));
    }

    #[test]
    fn missing_fonts_get_a_substitute() {
        let fam = |name: &str| {
            let face = Face { path: PathBuf::from(format!("/{name}.ttf")), index: 0, family: name.to_string(), weight: 400, italic: false };
            (name.to_string(), Family { faces: [Some(face), None, None, None] })
        };
        let all: BTreeMap<String, Family> = [fam("Carlito"), fam("Arial"), fam("Liberation Sans")].into_iter().collect();
        let path = |n: &str| lookup(&all, n).and_then(|f| f.faces[0].as_ref()).map(|f| f.family.clone());
        assert_eq!(path("Calibri").as_deref(), Some("Carlito"));
        assert_eq!(path("arial").as_deref(), Some("Arial"));
        assert_eq!(path("Helvetica").as_deref(), Some("Arial"));
        assert_eq!(path("Some Corporate Font"), None);
    }

    #[test]
    fn junk_does_not_crash() {
        assert!(name_string(&[0, 0, 0, 5, 0, 6], 1).is_none());
        assert!(name_string(&[], 1).is_none());
        let store = FontStore::default();
        assert!(!store.ready() && store.names().is_empty());
    }
}
