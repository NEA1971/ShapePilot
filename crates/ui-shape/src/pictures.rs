//! Showing pictures: each picture is decoded once in the background and shown as a texture of at
//! most [`MAX_SIDE`] pixels (the file itself stays unchanged in the drawing). For PDF output the
//! shapes carry a key instead of a texture, so the PDF gets the original file ([`pdf_key`]).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use egui::{Color32, ColorImage, TextureId};

use crate::ShapeApp;
use crate::media;
use crate::shapes::{self, Kind, Shape};

/// Longest side of a picture on the screen, pixels.
pub const MAX_SIDE: u32 = 2048;
/// Most pixels of a picture that is decoded at all (against broken or hostile files).
const MAX_PIXELS: u64 = 400_000_000;

enum Slot {
    Loading,
    Ready(egui::TextureHandle),
    Failed,
}

#[derive(Default)]
struct Cache {
    slots: HashMap<String, Slot>,
    /// PDF keys: `TextureId::User(n)` → picture id.
    keys: Vec<String>,
}

fn cache() -> MutexGuard<'static, Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(Cache::default())).lock().unwrap_or_else(PoisonError::into_inner)
}

/// The texture of picture `id`, once it is decoded (asked for in the background on first use).
pub fn texture(ctx: &egui::Context, id: &str) -> Option<TextureId> {
    let mut c = cache();
    match c.slots.get(id) {
        Some(Slot::Ready(h)) => return Some(h.id()),
        Some(Slot::Loading | Slot::Failed) => return None,
        None => {}
    }
    let Some(bytes) = media::get(id) else {
        c.slots.insert(id.to_string(), Slot::Failed);
        return None;
    };
    c.slots.insert(id.to_string(), Slot::Loading);
    drop(c);
    let (ctx2, key) = (ctx.clone(), id.to_string());
    let spawned = std::thread::Builder::new().name("shapepilot-picture".into()).spawn(move || {
        let slot = match decode(&bytes, MAX_SIDE) {
            Some((img, _)) => Slot::Ready(ctx2.load_texture(format!("sp-picture-{key}"), img, egui::TextureOptions::LINEAR)),
            None => Slot::Failed,
        };
        cache().slots.insert(key, slot);
        ctx2.request_repaint();
    });
    if spawned.is_err() {
        cache().slots.insert(id.to_string(), Slot::Failed);
    }
    None
}

/// Whether picture `id` could not be read.
pub fn failed(id: &str) -> bool {
    matches!(cache().slots.get(id), Some(Slot::Failed))
}

/// The stand-in texture id a PDF capture uses for picture `id`.
pub fn pdf_key(id: &str) -> TextureId {
    let mut c = cache();
    let n = match c.keys.iter().position(|k| k == id) {
        Some(n) => n,
        None => {
            c.keys.push(id.to_string());
            c.keys.len() - 1
        }
    };
    TextureId::User(n as u64 | (1 << 62))
}

/// The picture behind a [`pdf_key`].
pub fn of_pdf_key(t: TextureId) -> Option<String> {
    match t {
        TextureId::User(n) if n & (1 << 62) != 0 => cache().keys.get((n & !(1 << 62)) as usize).cloned(),
        _ => None,
    }
}

/// The picture shown with texture `t` (a screen texture or a [`pdf_key`]).
pub fn of_texture(t: TextureId) -> Option<String> {
    if let Some(id) = of_pdf_key(t) {
        return Some(id);
    }
    cache().slots.iter().find(|(_, s)| matches!(s, Slot::Ready(h) if h.id() == t)).map(|(k, _)| k.clone())
}

/// Whether a picture is still being read.
pub fn loading() -> bool {
    cache().slots.values().any(|s| matches!(s, Slot::Loading))
}

/// A picture of lines and areas, its visible part `v`, kept once worked out.
pub(crate) fn vector(id: &str, v: [f64; 4]) -> Option<std::sync::Arc<cadcraft_shapes::vecpic::VecPic>> {
    type Kept = Vec<(String, [f64; 4], std::sync::Arc<cadcraft_shapes::vecpic::VecPic>)>;
    static KEPT: OnceLock<Mutex<Kept>> = OnceLock::new();
    let mut kept = KEPT.get_or_init(|| Mutex::new(Vec::new())).lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(k) = kept.iter().find(|k| k.0 == id && k.1 == v) {
        return Some(k.2.clone());
    }
    let mut p = cadcraft_shapes::vecpic::VecPic::read(&media::get(id)?)?;
    p.pieces = p.visible(v);
    p.w *= v[2] - v[0];
    p.h *= v[3] - v[1];
    let p = std::sync::Arc::new(p);
    // The latest few are enough: cropping makes new ones all the time.
    if kept.len() >= 24 {
        kept.remove(0);
    }
    kept.push((id.to_string(), v, p.clone()));
    Some(p)
}

/// A picture of lines and areas as pixels, for programs that know no other pictures.
fn vector_pixels(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    use resvg::tiny_skia as sk;
    let p = cadcraft_shapes::vecpic::VecPic::read(bytes)?;
    let (w, h) = p.px();
    let mut pm = sk::Pixmap::new(w, h)?;
    let k = f64::from(w) / p.w;
    let at = |q: &[f32; 2]| ((f64::from(q[0]) * k) as f32, (f64::from(h) - f64::from(q[1]) * k) as f32);
    for q in &p.pieces {
        let mut paint = sk::Paint { anti_alias: q.width.is_some(), ..sk::Paint::default() };
        paint.set_color_rgba8(q.color[0], q.color[1], q.color[2], q.alpha);
        let mut pb = sk::PathBuilder::new();
        match q.width {
            Some(lw) => {
                for (i, x) in q.pts.iter().map(at).enumerate() {
                    if i == 0 { pb.move_to(x.0, x.1) } else { pb.line_to(x.0, x.1) }
                }
                let stroke = sk::Stroke { width: (f64::from(lw) * k).max(1.0) as f32, line_cap: sk::LineCap::Round, line_join: sk::LineJoin::Round, ..sk::Stroke::default() };
                if let Some(path) = pb.finish() {
                    pm.stroke_path(&path, &paint, &stroke, sk::Transform::identity(), None);
                }
            }
            None => {
                for t in q.pts.chunks_exact(3) {
                    for (i, x) in t.iter().map(at).enumerate() {
                        if i == 0 { pb.move_to(x.0, x.1) } else { pb.line_to(x.0, x.1) }
                    }
                    pb.close();
                }
                if let Some(path) = pb.finish() {
                    pm.fill_path(&path, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
                }
            }
        }
    }
    let px = pm.pixels().iter().flat_map(|c| { let c = c.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect();
    Some((px, (w, h)))
}

/// RGBA pixels of a picture (first frame), and its size.
pub fn rgba(bytes: &[u8]) -> Option<(Vec<u8>, (u32, u32))> {
    if media::sniff(bytes) == Some("spv") {
        return vector_pixels(bytes);
    }
    let (w, h, px) = match media::sniff(bytes)? {
        "gif" => {
            let mut o = gif::DecodeOptions::new();
            o.set_color_output(gif::ColorOutput::RGBA);
            let mut d = o.read_info(bytes).ok()?;
            let (w, h) = (u32::from(d.width()), u32::from(d.height()));
            if u64::from(w) * u64::from(h) > MAX_PIXELS {
                return None;
            }
            let f = d.read_next_frame().ok()??;
            // The first frame on the whole canvas.
            let mut px = vec![0u8; (w * h * 4) as usize];
            let (fl, ft, fw, fh) = (u32::from(f.left), u32::from(f.top), u32::from(f.width), u32::from(f.height));
            for y in 0..fh.min(h.saturating_sub(ft)) {
                for x in 0..fw.min(w.saturating_sub(fl)) {
                    let s = ((y * fw + x) * 4) as usize;
                    let t = (((y + ft) * w + x + fl) * 4) as usize;
                    if let (Some(src), Some(dst)) = (f.buffer.get(s..s + 4), px.get_mut(t..t + 4)) {
                        dst.copy_from_slice(src);
                    }
                }
            }
            (w, h, px)
        }
        "webp" => {
            let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).ok()?;
            let (w, h) = d.dimensions();
            if u64::from(w) * u64::from(h) > MAX_PIXELS {
                return None;
            }
            let mut buf = vec![0u8; d.output_buffer_size()?];
            d.read_image(&mut buf).ok()?;
            let px = if d.has_alpha() { buf } else { buf.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect() };
            (w, h, px)
        }
        _ => {
            let r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
            let (w, h) = r.into_dimensions().ok()?;
            if u64::from(w) * u64::from(h) > MAX_PIXELS {
                return None;
            }
            let img = image::load_from_memory(bytes).ok()?.to_rgba8();
            (img.width(), img.height(), img.into_raw())
        }
    };
    (w > 0 && h > 0 && px.len() == (w as usize) * (h as usize) * 4).then_some((px, (w, h)))
}

/// The file type icon for `path` (the same as in the file manager; Visio and other files a grey
/// sheet), as a texture.
pub(crate) fn file_icon(ctx: &egui::Context, path: &std::path::Path) -> Option<TextureId> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let (kind, bytes): (&str, &[u8]) = match ext.as_str() {
        "spdx" => ("drawing", include_bytes!("../../../assets/file-icons/shapepilot-drawing-64.png")),
        "sptx" => ("template", include_bytes!("../../../assets/file-icons/shapepilot-template-64.png")),
        "spss" => ("stencil", include_bytes!("../../../assets/file-icons/shapepilot-stencil-64.png")),
        _ => ("other", include_bytes!("../../../assets/file-icons/shapepilot-other-64.png")),
    };
    let key = egui::Id::new(("sp_file_icon", kind));
    if let Some(t) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(key)) {
        return Some(t.id());
    }
    let (img, _) = decode(bytes, 64)?;
    let t = ctx.load_texture(format!("sp-file-icon-{kind}"), img, egui::TextureOptions::LINEAR);
    let id = t.id();
    ctx.data_mut(|d| d.insert_temp(key, t));
    Some(id)
}

/// A picture as an image of at most `max` pixels on its longer side, and its full size.
pub fn decode(bytes: &[u8], max: u32) -> Option<(ColorImage, (u32, u32))> {
    let (px, (w, h)) = rgba(bytes)?;
    let img = image::RgbaImage::from_raw(w, h, px)?;
    let k = (f64::from(max) / f64::from(w.max(h))).min(1.0);
    let img = if k < 1.0 {
        let (nw, nh) = (((f64::from(w) * k).round() as u32).max(1), ((f64::from(h) * k).round() as u32).max(1));
        image::imageops::thumbnail(&img, nw, nh)
    } else {
        img
    };
    let size = [img.width() as usize, img.height() as usize];
    Some((ColorImage::from_rgba_unmultiplied(size, img.as_raw()), (w, h)))
}

/// Picture bytes as PNG (for pictures pasted as pixels).
pub fn png_of(img: &ColorImage) -> Option<Vec<u8>> {
    let [w, h] = img.size;
    let raw: Vec<u8> = img.pixels.iter().flat_map(|c: &Color32| c.to_srgba_unmultiplied()).collect();
    let buf = image::RgbaImage::from_raw(w as u32, h as u32, raw)?;
    let mut out = std::io::Cursor::new(Vec::new());
    buf.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Longer side of a logo made from an SVG file, pixels.
const LOGO_SIDE: f32 = 2000.0;

/// Whether bytes look like an SVG drawing.
pub fn is_svg(b: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&b[..b.len().min(4096)]).to_ascii_lowercase();
    head.contains("<svg")
}

/// An SVG drawing as PNG bytes, [`LOGO_SIDE`] pixels on its longer side.
pub fn svg_png(b: &[u8]) -> Option<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_data(b, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).ok()?;
    let size = tree.size();
    let long = size.width().max(size.height());
    if !(long.is_finite() && long > 0.0) {
        return None;
    }
    let k = LOGO_SIDE / long;
    let w = ((size.width() * k).round() as u32).max(1);
    let h = ((size.height() * k).round() as u32).max(1);
    let mut pm = resvg::tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(k, k), &mut pm.as_mut());
    let img = ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data());
    png_of(&img)
}

/// A logo file (picture or SVG, which becomes PNG) put in the picture store: its id and size in
/// pixels; `None` for an empty path or a file that cannot be read.
pub fn load_logo(p: &std::path::Path) -> Option<(String, (u32, u32))> {
    if p.as_os_str().is_empty() {
        return None;
    }
    let bytes = match std::fs::metadata(p) {
        Ok(m) if m.is_file() && m.len() <= media::MAX_BYTES as u64 => std::fs::read(p).ok()?,
        _ => return None,
    };
    let bytes = if media::sniff(&bytes).is_none() && is_svg(&bytes) { svg_png(&bytes)? } else { bytes };
    let (_, px) = rgba(&bytes)?;
    let id = media::put(bytes)?;
    Some((id, px))
}

/// The resolution stored in a picture, dots per inch (PNG pHYs, JPEG JFIF), if any.
pub fn dpi(bytes: &[u8]) -> Option<f64> {
    match media::sniff(bytes)? {
        "png" => {
            // Chunks after the 8-byte signature: length, type, data, CRC.
            let mut i = 8;
            while i + 8 <= bytes.len() {
                let len = u32::from_be_bytes(bytes.get(i..i + 4)?.try_into().ok()?) as usize;
                let kind = bytes.get(i + 4..i + 8)?;
                if kind == b"pHYs" {
                    let d = bytes.get(i + 8..i + 17)?;
                    let x = u32::from_be_bytes(d.get(0..4)?.try_into().ok()?);
                    // Unit 1 = per metre.
                    return (d[8] == 1 && x > 0).then_some(f64::from(x) * 0.0254);
                }
                if kind == b"IDAT" {
                    return None;
                }
                i += 12 + len;
            }
            None
        }
        "jpg" => {
            // APP0 segment: marker, length, "JFIF\0", version, unit, X density.
            let d = bytes.get(2..20)?;
            if d.get(0..2)? != [0xFF, 0xE0].as_slice() || d.get(4..9)? != b"JFIF\0".as_slice() {
                return None;
            }
            let unit = *d.get(11)?;
            let x = f64::from(u16::from_be_bytes([*d.get(12)?, *d.get(13)?]));
            match unit {
                1 if x > 0.0 => Some(x),
                2 if x > 0.0 => Some(x * 2.54),
                _ => None,
            }
        }
        _ => None,
    }
    .filter(|d| (20.0..=4800.0).contains(d))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(w: u32, h: u32) -> Vec<u8> {
        let raw: Vec<u8> = (0..w * h).flat_map(|_| [10u8, 20, 30, 255]).collect();
        let img = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &raw);
        png_of(&img).unwrap_or_default()
    }

    #[test]
    fn pictures_decode_and_shrink() {
        let b = png(40, 10);
        let Some((img, size)) = decode(&b, 20) else { panic!("decoded") };
        assert_eq!(size, (40, 10));
        assert_eq!(img.size, [20, 5]);
        assert_eq!(img.pixels.first().map(|c| c.to_srgba_unmultiplied()), Some([10, 20, 30, 255]));
        assert!(decode(b"\x89PNG broken", 20).is_none());
    }

    #[test]
    fn pdf_keys_lead_back_to_the_picture() {
        let k = pdf_key("0123456789abcdef.png");
        assert_eq!(of_pdf_key(k).as_deref(), Some("0123456789abcdef.png"));
        assert_eq!(pdf_key("0123456789abcdef.png"), k);
        assert_eq!(of_pdf_key(TextureId::Managed(0)), None);
    }
}

// ---------------------------------------------------------------------------------------------
// Pictures in the drawing: inserting (file, clipboard, dropped files) and cropping.


/// Picture files offered in Einfügen › Bild.
pub const EXTS: [&str; 8] = ["png", "jpg", "jpeg", "gif", "bmp", "webp", "tif", "tiff"];
/// Resolution assumed when a picture says none, dots per inch.
pub const DEFAULT_DPI: f64 = 96.0;
/// How much of the page a new picture may take at most.
const PAGE_PART: f64 = 0.9;

/// Size on paper (mm) of a picture of `px` pixels at `dpi`, made smaller to fit `page` (mm).
pub fn paper_size(px: (u32, u32), dpi: f64, page: (f64, f64)) -> (f64, f64) {
    let (w, h) = (f64::from(px.0.max(1)) / dpi * 25.4, f64::from(px.1.max(1)) / dpi * 25.4);
    let k = (page.0 * PAGE_PART / w).min(page.1 * PAGE_PART / h).min(1.0);
    (w * k, h * k)
}

impl ShapeApp {
    /// Einfügen › Bild…: a picture file from the file dialog, in the middle of the view.
    pub(crate) fn insert_picture_dialog(&mut self) {
        let ask = crate::docfile::FileAsk {
            save: false,
            title: self.t("picture.choose"),
            dir: None,
            name: String::new(),
            filters: vec![(self.t("picture.filter"), EXTS.iter().map(|e| (*e).to_string()).collect())],
        };
        if let Some(p) = self.ask_file(&ask) {
            self.insert_picture_file(&p, None);
        }
    }

    /// The file dialog for a logo (pictures and SVG).
    pub(crate) fn ask_logo_file(&self) -> Option<std::path::PathBuf> {
        let mut exts: Vec<String> = EXTS.iter().map(|e| (*e).to_string()).collect();
        exts.push("svg".into());
        let ask = crate::docfile::FileAsk { save: false, title: self.t("logo.choose_title"), dir: None, name: String::new(), filters: vec![(self.t("logo.filter"), exts)] };
        self.ask_file(&ask)
    }

    /// Hochladen… in the drawing properties: a logo file for the drawing (props being edited).
    pub(crate) fn upload_logo(&mut self, props: &mut crate::frames::DocProps) {
        let Some(p) = self.ask_logo_file() else { return };
        match load_logo(&p) {
            Some((id, px)) => {
                props.logo = id;
                props.logo_px = px;
            }
            None => self.files.error = Some(format!("{}\n{}", self.t("picture.unreadable"), p.display())),
        }
    }

    /// Drawing properties for a new drawing: language, date format and logo as set in Optionen.
    pub(crate) fn new_props(&self) -> crate::frames::DocProps {
        let mut p = crate::frames::DocProps { english: self.default_english, date_fmt: self.default_date, oldest_top: self.default_oldest_top, ..Default::default() };
        if let Some((id, px)) = load_logo(std::path::Path::new(self.default_logo.trim())) {
            p.logo = id;
            p.logo_px = px;
        }
        p
    }

    /// Einfügen › Logo-Platzhalter: a box that shows the drawing's logo, in the middle of the view.
    pub(crate) fn insert_logo_placeholder(&mut self) {
        let c = (f64::from(self.canvas.view.center.0), f64::from(self.canvas.view.center.1));
        let (w, h) = (40.0, 15.0);
        let mut s = Shape::from_drag(0, Kind::Rect, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        s.logo = true;
        self.remember();
        s.id = self.new_id();
        s.style = crate::style::Style { fill: None, line: None, gradient: None, pattern: None, ..self.default_style.clone() };
        s.sanitize();
        let sid = s.id;
        self.shapes.push(s);
        self.sel = vec![sid];
    }

    /// Insert the picture in file `p` (at page point `at`, else in the middle of the view).
    pub(crate) fn insert_picture_file(&mut self, p: &std::path::Path, at: Option<shapes::P>) -> bool {
        let bytes = match std::fs::metadata(p) {
            Ok(m) if m.len() <= media::MAX_BYTES as u64 => std::fs::read(p).ok(),
            _ => None,
        };
        let done = bytes.is_some_and(|b| self.insert_picture_bytes(b, at));
        if !done {
            self.files.error = Some(format!("{}\n{}", self.t("picture.unreadable"), p.display()));
        }
        done
    }

    /// Insert a picture from its file contents: size from its pixels and resolution (fitting the
    /// page), no fill and no line, selected. False if it is no picture this program can read.
    pub(crate) fn insert_picture_bytes(&mut self, bytes: Vec<u8>, at: Option<shapes::P>) -> bool {
        let dpi = dpi(&bytes).unwrap_or(DEFAULT_DPI);
        let Some((_, px)) = rgba(&bytes) else { return false };
        let Some(id) = media::put(bytes) else { return false };
        let (pw, ph) = self.page.size_mm();
        let (w, h) = paper_size(px, dpi, (f64::from(pw), f64::from(ph)));
        let c = at.unwrap_or((f64::from(self.canvas.view.center.0), f64::from(self.canvas.view.center.1)));
        let mut s = Shape::from_drag(0, Kind::Rect, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        s.image = Some(media::Picture::new(&id, px));
        self.remember();
        s.id = self.new_id();
        s.style = crate::style::Style { fill: None, line: None, gradient: None, pattern: None, ..self.default_style.clone() };
        s.sanitize();
        let sid = s.id;
        self.shapes.push(s);
        self.sel = vec![sid];
        true
    }

    /// Files dropped on the window: pictures are inserted where the pointer is, drawings opened.
    pub(crate) fn dropped_files(&mut self, ctx: &egui::Context) {
        let files = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if files.is_empty() {
            return;
        }
        // The viewer: a view of a version takes nothing; the ShapePilot Viewer opens a drawing.
        if self.viewing() {
            if self.standalone
                && self.files.view_label.is_none()
                && let Some(p) = files.first().map(|f| f.path().to_path_buf())
            {
                self.open_path(&p, false);
            }
            return;
        }
        let mut at = self.canvas.cursor.map(|(x, y)| (f64::from(x), f64::from(y)));
        for f in files.iter().take(50) {
            let path = f.path().to_path_buf();
            if crate::doc::is_drawing(&path) || crate::doc::is_template(&path) {
                self.guard(crate::docfile::After::Open(Some(path)));
                continue;
            }
            if shapepilot_cad::is_cad(&path) {
                self.insert_cad_file(&path, at);
                break;
            }
            let bytes = match f.bytes() {
                Ok(b) if b.len() <= media::MAX_BYTES => b,
                _ => {
                    self.files.error = Some(format!("{}\n{}", self.t("picture.unreadable"), path.display()));
                    continue;
                }
            };
            if !self.insert_picture_bytes(bytes, at) {
                self.files.error = Some(format!("{}\n{}", self.t("picture.unreadable"), path.display()));
            }
            // Several pictures land a little apart.
            at = at.map(|p| (p.0 + 5.0, p.1 - 5.0));
        }
    }

    /// A picture pasted from the system clipboard (pixels: kept as PNG).
    pub(crate) fn paste_picture(&mut self, img: &ColorImage, at: Option<shapes::P>) {
        if let Some(png) = png_of(img)
            && self.insert_picture_bytes(png, at)
        {
            return;
        }
        self.status = Some(self.t("picture.unreadable"));
    }

    /// The selected picture shape, if exactly one is selected.
    pub(crate) fn selected_picture(&self) -> Option<&Shape> {
        match self.sel.as_slice() {
            [id] => self.shapes.iter().find(|s| s.id == *id && s.image.is_some()),
            _ => None,
        }
    }

    /// Zuschneiden: the handles of the selected picture move its edges until Enter, Esc or
    /// another selection.
    pub(crate) fn start_crop(&mut self) {
        let Some(s) = self.selected_picture().cloned() else {
            self.status = Some(self.t("picture.select_one"));
            return;
        };
        self.remember();
        self.crop = Some((s.id, s));
    }

    /// End cropping; `cancel` puts the picture back as it was.
    pub(crate) fn end_crop(&mut self, cancel: bool) {
        let Some((id, old)) = self.crop.take() else { return };
        if cancel && let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            *s = old;
        }
    }

    /// Zuschnitt zurücksetzen.
    pub(crate) fn reset_crop(&mut self) {
        let Some(id) = self.selected_picture().map(|s| s.id) else { return };
        self.remember();
        self.end_crop(false);
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            s.uncrop();
        }
    }

    /// Originalgröße: the picture at its own size (cropping kept).
    pub(crate) fn picture_original_size(&mut self) {
        let Some(s) = self.selected_picture() else { return };
        let Some(pic) = s.image.clone() else { return };
        let dpi = media::get(&pic.id).and_then(|b| dpi(&b)).unwrap_or(DEFAULT_DPI);
        let (fw, fh) = (f64::from(pic.px.0) / dpi * 25.4, f64::from(pic.px.1) / dpi * 25.4);
        let v = pic.visible();
        let (w, h) = (fw * (v[2] - v[0]), fh * (v[3] - v[1]));
        let id = s.id;
        self.remember();
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            s.w = w;
            s.h = h;
        }
    }

    /// Keys and state while cropping: Enter ends, Esc cancels; another selection ends.
    pub(crate) fn crop_frame(&mut self, ctx: &egui::Context) {
        let Some((id, _)) = &self.crop else { return };
        if self.sel.as_slice() != [*id] || !self.shapes.iter().any(|s| s.id == *id) {
            self.crop = None;
            return;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            self.end_crop(false);
        } else if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.end_crop(true);
        }
    }

    /// While cropping: the whole picture faintly behind, its outline dashed.
    pub(crate) fn paint_crop(&self, painter: &egui::Painter, to: &impl Fn(shapes::P) -> egui::Pos2) {
        let Some((id, _)) = &self.crop else { return };
        let Some(s) = self.shapes.iter().find(|s| s.id == *id) else { return };
        let (Some(pic), Some((l, b, r, t))) = (&s.image, s.picture_box()) else { return };
        let corners: Vec<egui::Pos2> = [(l, b), (r, b), (r, t), (l, t)].iter().map(|p| to(s.to_page(*p))).collect();
        if let Some(tex) = texture(painter.ctx(), &pic.id) {
            let uv = [egui::pos2(0.0, 1.0), egui::pos2(1.0, 1.0), egui::pos2(1.0, 0.0), egui::pos2(0.0, 0.0)];
            let mut m = egui::epaint::Mesh::with_texture(tex);
            for (p, q) in corners.iter().zip(uv) {
                m.vertices.push(egui::epaint::Vertex { pos: *p, uv: q, color: Color32::from_white_alpha(90) });
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(m));
        }
        let mut ring = corners.clone();
        ring.push(corners[0]);
        painter.extend(egui::Shape::dashed_line(&ring, egui::Stroke::new(1.0, Color32::from_rgb(30, 120, 230)), 5.0, 3.0));
    }
}

#[cfg(test)]
mod size_tests {
    use super::*;

    #[test]
    fn new_pictures_fit_the_page() {
        let (w, h) = paper_size((960, 480), 96.0, (297.0, 210.0));
        assert!((w - 254.0).abs() < 1e-9 && (h - 127.0).abs() < 1e-9);
        let (w, h) = paper_size((9600, 4800), 96.0, (297.0, 210.0));
        assert!((w - 297.0 * 0.9).abs() < 1e-6 && (w / h - 2.0).abs() < 1e-9);
    }
}

impl ShapeApp {
    /// The picture section of the Format window: what the picture is, cropping, original size.
    pub(crate) fn picture_ui(&mut self, ui: &mut egui::Ui, s: &Shape) {
        let Some(pic) = &s.image else { return };
        let lang = self.lang;
        let cropping = self.crop.as_ref().is_some_and(|(id, _)| *id == s.id);
        let mut act = None;
        egui::CollapsingHeader::new(crate::tr(lang, "picture.section")).id_salt("fmt_picture").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            let bytes = media::get(&pic.id).map_or(0, |b| b.len());
            let kb = (bytes as f64 / 1024.0).ceil();
            let info = format!("{} · {} × {} px · {kb:.0} kB", media::format_of(&pic.id).to_uppercase(), pic.px.0, pic.px.1);
            ui.label(egui::RichText::new(info).small().weak());
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(cropping, crate::tr(lang, "insert.crop")).clicked() {
                    act = Some(if cropping { 3 } else { 0 });
                }
                if ui.add_enabled(pic.cropped(), egui::Button::new(crate::tr(lang, "picture.reset_crop"))).clicked() {
                    act = Some(1);
                }
                if ui.button(crate::tr(lang, "picture.original_size")).clicked() {
                    act = Some(2);
                }
            });
            if cropping {
                ui.label(egui::RichText::new(crate::tr(lang, "picture.crop_hint")).small().weak());
            }
        });
        match act {
            Some(0) => self.start_crop(),
            Some(1) => self.reset_crop(),
            Some(2) => self.picture_original_size(),
            Some(3) => self.end_crop(false),
            _ => {}
        }
    }
}
