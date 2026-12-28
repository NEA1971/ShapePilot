//! The ShapePilot drawing file (.spdx, templates .sptx): a ZIP with indented JSON so it can be read
//! and compared with a text editor.
//!
//! - `document.json`: format and program version, template flag, drawing properties, active page,
//!   the page files in order
//! - `pages/seite-N.json`: one page (name, settings with guides and construction lines, frame name,
//!   view, shapes with their format)
//! - `frames.json`: the drawing's frame templates
//! - `media/<id>`: the pictures the shapes show (see [`crate::media`])
//!
//! Reading never panics: broken files give an error text, values are clamped to safe ranges, a
//! file from a newer version is read as far as it is understood (with a warning).

use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::frames::{DocProps, FrameTemplate};
use crate::page::{PageSettings, View};
use crate::shapes::Shape;
use crate::stencil::Master;

/// Version of the file layout written by this program.
pub const FORMAT: u32 = 1;
/// Drawing file extension.
pub const EXT: &str = "spdx";
/// Template file extension.
pub const TEMPLATE_EXT: &str = "sptx";

/// Largest part read from a file (unpacked), against broken or hostile files.
const MAX_PART: u64 = 256 << 20;

/// `document.json`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub format: u32,
    /// The program that wrote the file, e.g. "ShapePilot 0.5.6".
    pub program: String,
    pub template: bool,
    /// Index of the active page.
    pub current: usize,
    pub props: DocProps,
    /// Page files in order.
    pub pages: Vec<String>,
    /// The drawing's styles.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub styles: Vec<crate::sheet::StyleDef>,
    /// Styles and layers protected against changes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub protect: bool,
    /// The drawing's shape data sets.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub data_sets: Vec<crate::shapes::DataSet>,
    /// The drawing's reports.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reports: Vec<crate::table::ReportDef>,
    /// The tables outside the drawing its shapes are linked to (1.21).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<crate::link::Source>,
    /// What those tables held last, for the ones changes are written back to (1.21.2).
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub seen: std::collections::BTreeMap<String, crate::link::Seen>,
    /// What was written into them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_log: Vec<crate::link::LogLine>,
    /// How dimensions look (1.22).
    #[serde(skip_serializing_if = "crate::dim::DimStyle::is_default")]
    pub dims: crate::dim::DimStyle,
    /// The colour of safety related interfaces (1.22.22), none for their own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub safety: Option<crate::style::Rgb>,
    /// A version opened to look at ("Version 0.2 Entwurf"): the window holds no file.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub view_only: String,
    /// 1.19.2: with `view_only`, the version looked at (who created, checked, released it and the
    /// signatures), for the band of the viewer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_version: Option<Box<crate::versions::Version>>,
    /// The check value of the password that guards protection (1.19), empty for none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub guard: String,
}

impl Default for Meta {
    fn default() -> Self {
        Meta { format: FORMAT, program: String::new(), template: false, current: 0, props: DocProps::default(), pages: Vec::new(), styles: Vec::new(), protect: false, data_sets: Vec::new(), reports: Vec::new(), sources: Vec::new(), seen: Default::default(), table_log: Vec::new(), dims: Default::default(), safety: None, view_only: String::new(), view_version: None, guard: String::new() }
    }
}

/// One page file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PageFile {
    pub name: String,
    pub settings: PageSettings,
    pub frame: Option<String>,
    pub view: Option<View>,
    pub shapes: Vec<Shape>,
}

/// A whole drawing.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Drawing {
    pub meta: Meta,
    pub pages: Vec<PageFile>,
    pub frames: Vec<FrameTemplate>,
    /// The document stencil: masters used in the drawing.
    pub masters: Vec<Master>,
    /// The drawing's versions ([`crate::versions`]).
    pub history: crate::versions::History,
}

fn page_name(i: usize) -> String {
    format!("pages/seite-{}.json", i + 1)
}

/// The file contents of `d`.
pub fn write(d: &Drawing) -> Result<Vec<u8>, String> {
    let mut meta = d.meta.clone();
    meta.format = FORMAT;
    meta.pages = (0..d.pages.len()).map(page_name).collect();
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut part = |name: &str, text: String| -> Result<(), String> {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    part("document.json", json(&meta)?)?;
    for (i, p) in d.pages.iter().enumerate() {
        part(&page_name(i), json(p)?)?;
    }
    part("frames.json", json(&d.frames)?)?;
    part("masters.json", json(&d.masters)?)?;
    // The versions: their list and the parts they use.
    if !d.history.versions.is_empty() || d.history.last != (0, 0) {
        part("versions.json", json(&d.history)?)?;
        for k in d.history.used_blobs() {
            if let Some(text) = d.history.blobs.get(&k)
                && crate::versions::valid_key(&k)
            {
                part(&format!("versions/{k}.json"), text.clone())?;
            }
        }
    }
    let mut ids = media_ids(d);
    ids.extend(d.history.media());
    crate::media::write_zip(&mut z, &ids)?;
    let cur = z.finish().map_err(|e| e.to_string())?;
    Ok(cur.into_inner())
}

/// The pictures the drawing shows: on shapes and masters, behind pages and the logo.
pub fn media_ids(d: &Drawing) -> std::collections::BTreeSet<String> {
    let mut ids = crate::media::used(d.pages.iter().flat_map(|p| p.shapes.iter()).chain(d.masters.iter().map(|m| &m.shape)));
    // Pictures behind pages.
    for p in &d.pages {
        if let Some(id) = p.settings.background.as_ref().and_then(|b| b.picture.as_ref()).map(|pic| pic.id.clone()) {
            ids.insert(id);
        }
    }
    // The drawing's logo, shown by logo placeholders.
    if crate::media::get(&d.meta.props.logo).is_some() {
        ids.insert(d.meta.props.logo.clone());
    }
    ids
}

/// Indented JSON.
fn json<T: Serialize>(v: &T) -> Result<String, String> {
    serde_json::to_string_pretty(v).map_err(|e| e.to_string())
}

/// Read a drawing; warnings (e.g. a newer file) are returned with it.
pub fn read(bytes: &[u8]) -> Result<(Drawing, Vec<String>), String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("keine ShapePilot-Datei ({e})"))?;
    let mut text = |name: &str| -> Option<String> {
        let f = z.by_name(name).ok()?;
        let mut s = String::new();
        f.take(MAX_PART).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let mut warnings = Vec::new();
    let meta_text = text("document.json").ok_or("document.json fehlt")?;
    let mut meta: Meta = serde_json::from_str(&meta_text).map_err(|e| format!("document.json: {e}"))?;
    if meta.format > FORMAT {
        warnings.push(format!("newer:{}", meta.program));
    }
    let names = if meta.pages.is_empty() { (0..1000).map(page_name).collect::<Vec<_>>() } else { meta.pages.clone() };
    let mut pages = Vec::new();
    for n in names.iter().take(1000) {
        let Some(t) = text(n) else {
            if meta.pages.is_empty() {
                break;
            }
            warnings.push(format!("missing:{n}"));
            continue;
        };
        match serde_json::from_str::<PageFile>(&t) {
            Ok(mut p) => {
                p.settings.sanitize();
                for s in &mut p.shapes {
                    s.sanitize();
                }
                if let Some(v) = &mut p.view
                    && !(v.zoom.is_finite() && v.zoom > 0.0 && v.center.0.is_finite() && v.center.1.is_finite())
                {
                    p.view = None;
                }
                pages.push(p);
            }
            Err(e) => warnings.push(format!("page:{n}: {e}")),
        }
    }
    if pages.is_empty() {
        pages.push(PageFile { name: "Seite-1".into(), ..PageFile::default() });
    }
    let mut frames: Vec<FrameTemplate> = text("frames.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    frames.truncate(200);
    for f in &mut frames {
        f.sanitize();
    }
    let mut masters: Vec<Master> = text("masters.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    masters.truncate(10_000);
    for m in &mut masters {
        m.shape.sanitize();
    }
    meta.current = meta.current.min(pages.len() - 1);
    // The versions; a version whose parts are missing is dropped with a warning.
    let mut history: crate::versions::History = text("versions.json").and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    history.sanitize();
    for k in history.used_blobs() {
        if crate::versions::valid_key(&k)
            && let Some(t) = text(&format!("versions/{k}.json"))
        {
            history.blobs.insert(k, t);
        }
    }
    let before = history.versions.len();
    let blobs = history.blobs.clone();
    history.versions.retain(|v| {
        std::iter::once(&v.parts.meta).chain(&v.parts.pages).chain([&v.parts.frames, &v.parts.masters]).all(|k| blobs.contains_key(k))
    });
    if history.versions.len() < before {
        warnings.push(format!("versions:{}", before - history.versions.len()));
    }
    crate::media::read_zip(&mut z);
    Ok((Drawing { meta, pages, frames, masters, history }, warnings))
}

/// Where the copy of the previous version goes when saving.
#[derive(Clone, Debug, PartialEq)]
pub enum Backup {
    None,
    /// `Name.spdx.bak` next to the file.
    Beside,
    /// `Name.spdx.bak` in this folder.
    Dir(PathBuf),
}

/// `path` with `suffix` added to its name (`a.spdx` → `a.spdx.tmp`).
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    PathBuf::from(s)
}

/// Write `bytes` to `path` safely: first to `path.tmp`, then renamed over the file; before that the
/// file there is copied as backup. Returns a warning if only the backup failed.
pub fn save_file(path: &Path, bytes: &[u8], backup: &Backup) -> Result<Option<String>, String> {
    let tmp = with_suffix(path, ".tmp");
    let written = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()
    })();
    if let Err(e) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    let mut warning = None;
    if path.is_file() {
        let target = match backup {
            Backup::None => None,
            Backup::Beside => Some(with_suffix(path, ".bak")),
            Backup::Dir(d) => {
                let _ = std::fs::create_dir_all(d);
                path.file_name().map(|n| with_suffix(&d.join(n), ".bak"))
            }
        };
        if let Some(t) = target
            && let Err(e) = std::fs::copy(path, &t)
        {
            warning = Some(format!("{}: {e}", t.display()));
        }
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(warning)
}

/// Read a drawing file.
pub fn load_file(path: &Path) -> Result<(Drawing, Vec<String>), String> {
    load_file_with(path, None)
}

/// The error of [`load_file_with`] when the file is encrypted and no password was given.
pub const NEEDS_PASSWORD: &str = "encrypted";
/// … and when the password does not fit.
pub const WRONG_PASSWORD: &str = "wrong-password";

/// Read a drawing file, encrypted ones with `password`.
pub fn load_file_with(path: &Path, password: Option<&str>) -> Result<(Drawing, Vec<String>), String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if meta.len() > MAX_PART {
        return Err("Datei zu groß".into());
    }
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    read_with(&bytes, password)
}

/// Whether the file at `path` is an encrypted drawing.
pub fn is_encrypted_file(path: &Path) -> bool {
    let mut head = [0u8; 16];
    std::fs::File::open(path).and_then(|mut f| f.read_exact(&mut head)).is_ok() && crate::secure::is_encrypted(&head)
}

/// [`read`], encrypted drawings with `password`.
pub fn read_with(bytes: &[u8], password: Option<&str>) -> Result<(Drawing, Vec<String>), String> {
    if !crate::secure::is_encrypted(bytes) {
        return read(bytes);
    }
    let Some(pw) = password else { return Err(NEEDS_PASSWORD.into()) };
    match crate::secure::decrypt(bytes, pw) {
        Ok(plain) => read(&plain),
        Err(crate::secure::Failed::WrongPassword) => Err(WRONG_PASSWORD.into()),
        Err(_) => Err("verschlüsselte Datei beschädigt".into()),
    }
}

/// The file contents of `d`, encrypted with `password` when there is one.
pub fn write_with(d: &Drawing, password: Option<&str>) -> Result<Vec<u8>, String> {
    let plain = write(d)?;
    match password {
        Some(pw) => crate::secure::encrypt(&plain, pw).map_err(|e| format!("{e:?}")),
        None => Ok(plain),
    }
}

/// Extension of Visio drawings (opened by import).
pub const VISIO_EXT: &str = "vsdx";

/// Extensions of draw.io drawings (opened by import; .xml only when it holds one).
pub const DRAWIO_EXTS: [&str; 3] = ["drawio", "dio", "xml"];

/// Whether `path` is a drawing or template by its extension (Visio and draw.io drawings included).
pub fn is_drawing(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        e.eq_ignore_ascii_case(EXT) || e.eq_ignore_ascii_case(TEMPLATE_EXT) || e.eq_ignore_ascii_case(VISIO_EXT) || e.eq_ignore_ascii_case("drawio") || e.eq_ignore_ascii_case("dio")
    })
}

/// Whether `path` may be a draw.io drawing by its extension (.drawio, .dio, .xml).
pub fn is_drawio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| DRAWIO_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Whether `path` is a Visio drawing by its extension.
pub fn is_visio(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(VISIO_EXT))
}

/// Whether `path` is a template by its extension.
pub fn is_template(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(TEMPLATE_EXT))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::page::{CLine, Guide};
    use crate::shapes::Kind;

    fn sample() -> Drawing {
        let mut p1 = PageFile { name: "Grundriss".into(), frame: Some("A4 quer".into()), view: Some(View { center: (10.0, 20.0), zoom: 2.0, turn: 0 }), ..PageFile::default() };
        p1.settings.guides.push(Guide { vertical: true, pos: 42.0 });
        p1.settings.clines.push(CLine::new((1.0, 2.0), 30.0));
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.text = "Hallo ÄÖÜ".into();
        s.style.line_w = 0.5;
        s.style.text.bold = true;
        p1.shapes.push(s);
        p1.shapes.push(Shape::line(2, (0.0, 0.0), (5.0, 5.0)));
        let p2 = PageFile { name: "Seite 2".into(), ..PageFile::default() };
        let mut meta = Meta { program: "ShapePilot test".into(), current: 1, ..Meta::default() };
        meta.props.title = "Titel".into();
        let masters = crate::stencil::builtin(false).remove(1).masters.into_iter().take(2).collect();
        Drawing { meta, pages: vec![p1, p2], frames: FrameTemplate::presets().into_iter().take(2).collect(), masters, history: Default::default() }
    }

    #[test]
    fn round_trip() {
        let d = sample();
        let bytes = write(&d).unwrap_or_default();
        let (r, w) = read(&bytes).unwrap_or_default();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(r.pages, d.pages);
        assert_eq!(r.frames, d.frames);
        assert_eq!(r.masters, d.masters);
        assert_eq!(r.meta.props, d.meta.props);
        assert_eq!(r.meta.current, 1);
        assert_eq!(r.meta.pages, vec!["pages/seite-1.json".to_string(), "pages/seite-2.json".to_string()]);
    }

    #[test]
    fn versions_are_kept_in_the_file() {
        let mut d = sample();
        let u = crate::versions::User { login: "anna".into(), name: "Anna".into() };
        let mut h = crate::versions::History::default();
        h.create(&mut d, &u, "2026-12-21 10:00", "erste", true, None).ok();
        d.pages[1].name = "Neu".into();
        h.create(&mut d, &u, "2026-12-21 11:00", "zweite", false, None).ok();
        h.check(&mut d, &crate::versions::User { login: "bert".into(), name: "Bert".into() }, "2026-12-21 12:00", "", None).ok();
        d.history = h;
        let bytes = write(&d).unwrap_or_default();
        let (r, w) = read(&bytes).unwrap_or_default();
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(r.history, d.history);
        assert_eq!(r.history.drawing(0).map(|x| x.pages[1].name.clone()), Some("Seite 2".to_string()));
        assert!(r.history.unchanged(&r));
        // A version whose part is gone is dropped with a warning; the drawing still opens.
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
        let mut out = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let gone = format!("versions/{}.json", d.history.versions[0].parts.pages[1]);
        for i in 0..z.len() {
            let Ok(f) = z.by_index_raw(i) else { continue };
            if f.name().ok().as_deref() != Some(gone.as_str()) {
                let _ = out.raw_copy_file(f);
            }
        }
        let bytes = out.finish().map(Cursor::into_inner).unwrap_or_default();
        let (r, w) = read(&bytes).unwrap_or_default();
        assert_eq!(r.history.versions.len(), 1);
        assert_eq!(w, vec!["versions:1".to_string()]);
    }

    #[test]
    fn encrypted_files() {
        let d = sample();
        let bytes = write_with(&d, Some("auf")).unwrap_or_default();
        assert_eq!(read_with(&bytes, None).err().as_deref(), Some(NEEDS_PASSWORD));
        assert_eq!(read_with(&bytes, Some("zu")).err().as_deref(), Some(WRONG_PASSWORD));
        let (r, _) = read_with(&bytes, Some("auf")).unwrap_or_default();
        assert_eq!(r.pages, d.pages);
        let dir = std::env::temp_dir().join(format!("sp-enc-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("geheim.spdx");
        let _ = std::fs::write(&f, &bytes);
        assert!(is_encrypted_file(&f) && load_file(&f).is_err());
        assert!(load_file_with(&f, Some("auf")).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_is_readable_json() {
        let bytes = write(&sample()).unwrap_or_default();
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).expect("zip");
        let names: Vec<String> = z.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).collect();
        assert!(names.contains(&"document.json".to_string()) && names.contains(&"frames.json".to_string()));
        let mut s = String::new();
        z.by_name("pages/seite-1.json").expect("page").read_to_string(&mut s).expect("text");
        assert!(s.contains("\n  \"name\": \"Grundriss\""), "{s}");
        assert!(s.contains("Hallo ÄÖÜ"));
    }

    #[test]
    fn broken_and_newer_files() {
        assert!(read(b"no zip").is_err());
        assert!(read(&[]).is_err());
        // A newer file with unknown fields and a bad value.
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let o = zip::write::SimpleFileOptions::default();
        let _ = z.start_file("document.json", o);
        let _ = z.write_all(br#"{"format": 99, "program": "ShapePilot 9", "future": 1, "current": 7}"#);
        let _ = z.start_file("pages/seite-1.json", o);
        let _ = z.write_all(br#"{"name": "A", "shapes": [{"id": 1, "kind": "Rect", "pin": [0, 0], "w": 1e400, "h": 5, "angle": 0, "text": "", "style": {"line_w": -4}}], "view": {"center": [0, 0], "zoom": -1}}"#);
        let bytes = z.finish().map(Cursor::into_inner).unwrap_or_default();
        let (d, w) = read(&bytes).unwrap_or_default();
        assert!(w.iter().any(|x| x.starts_with("newer:")), "{w:?}");
        assert_eq!(d.pages.len(), 1);
        assert_eq!(d.meta.current, 0);
        assert!(d.pages[0].view.is_none());
        let s = &d.pages[0].shapes;
        assert!(s.is_empty() || (s[0].w.is_finite() && s[0].style.line_w >= 0.0), "{s:?}");
    }

    #[test]
    fn safe_save_and_backup() {
        let dir = std::env::temp_dir().join(format!("sp-doc-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("a.spdx");
        let bytes = write(&sample()).unwrap_or_default();
        assert_eq!(save_file(&f, &bytes, &Backup::Beside), Ok(None));
        assert!(!with_suffix(&f, ".bak").exists(), "nothing to back up the first time");
        assert_eq!(save_file(&f, b"second", &Backup::Beside), Ok(None));
        assert_eq!(std::fs::read(with_suffix(&f, ".bak")).unwrap_or_default(), bytes);
        let other = dir.join("backups");
        assert_eq!(save_file(&f, b"third", &Backup::Dir(other.clone())), Ok(None));
        assert_eq!(std::fs::read(other.join("a.spdx.bak")).unwrap_or_default(), b"second");
        assert!(!with_suffix(&f, ".tmp").exists());
        assert!(load_file(&f).is_err(), "not a drawing any more");
        assert!(is_drawing(&f) && !is_template(&f) && is_template(Path::new("x.SPTX")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
