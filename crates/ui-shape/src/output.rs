//! PDF export and printing.
//!
//! Each page is painted exactly as on screen (frame, shapes) into shapes that are not shown, at
//! [`Z`] units per mm, and these are written as vector PDF: lines and fills as paths, text as
//! embedded font glyphs at the places egui laid them out. The PDF page is the sheet itself (1:1,
//! no margins); for printing the sheet is put on the paper (1:1 or fitted into the printable area).
//!
//! Printing goes through CUPS (`lpstat`, `lp`). On Windows the Windows print dialog chooses the
//! printer, and each page goes to it as a picture ([`crate::raster`], `shapepilot-winprint`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use egui::epaint::ClippedShape;
use egui::{Color32, Pos2, RichText, Shape as EShape, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use craft_pdf::write::backend as kr;
use craft_pdf::write::{Metadata, Writer};
use kr::geom::{PathBuilder, Point, Transform};
use kr::num::NormalizedF32;
use kr::page::PageSettings;
use kr::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use kr::surface::Surface;
use kr::text::{GlyphId, KrillaGlyph};

use crate::shapes::Shape;
use crate::style::Rgb;
use crate::{ShapeApp, tr};

/// Capture units per mm.
pub const Z: f32 = 10.0;
/// PDF points per mm.
pub const PT_PER_MM: f32 = 72.0 / 25.4;
/// Margin assumed when the printer does not tell its own, mm.
pub const DEFAULT_MARGIN: f32 = 5.0;
/// Frames an output waits at most for fonts to load.
const MAX_TRIES: u32 = 30;

/// Colours of the output.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMode {
    #[default]
    Color,
    Gray,
    /// Lines and text black, fills white.
    Mono,
}

/// Which pages.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pages {
    #[default]
    All,
    Current,
    Range,
}

/// Paper sizes for printing, portrait mm.
pub const PAPERS: [(&str, f32, f32); 8] =
    [("A5", 148.0, 210.0), ("A4", 210.0, 297.0), ("A3", 297.0, 420.0), ("A2", 420.0, 594.0), ("A1", 594.0, 841.0), ("A0", 841.0, 1189.0), ("Letter", 215.9, 279.4), ("Legal", 215.9, 355.6)];

/// Print settings kept between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PrintPrefs {
    pub printer: String,
    pub paper: String,
    pub fit: bool,
    pub color: ColorMode,
    /// Margins set by hand (left, top, right, bottom mm), used when the printer's are not known
    /// or `manual` is on.
    pub margins: [f32; 4],
    pub manual: bool,
}

impl Default for PrintPrefs {
    fn default() -> Self {
        PrintPrefs { printer: String::new(), paper: String::new(), fit: true, color: ColorMode::Color, margins: [DEFAULT_MARGIN; 4], manual: false }
    }
}

/// The PDF export window.
#[derive(Clone, Debug, PartialEq)]
pub struct PdfDlg {
    pub pages: Pages,
    pub from: usize,
    pub to: usize,
    pub color: ColorMode,
}

/// The print window.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintDlg {
    pub printers: Vec<String>,
    pub prefs: PrintPrefs,
    pub pages: Pages,
    pub from: usize,
    pub to: usize,
    pub copies: u32,
    /// Margins of the printer for the paper, if known (left, top, right, bottom mm).
    pub found: Option<[f32; 4]>,
    /// For which printer and paper `found` was read.
    pub found_for: (String, String),
}

/// What to do with the PDF once all fonts are there.
#[derive(Clone, Debug, PartialEq)]
enum Goal {
    File(PathBuf),
    Print { printer: String, paper: String, copies: u32, paper_mm: (f32, f32), fit: bool, margins: [f32; 4] },
    /// Windows: open the PDF in the default program.
    Open,
    /// Windows: the pages as pictures to the printer chosen in the Windows print dialog (kept in
    /// [`WIN_PRINTER`]).
    WinPrint { device: shapepilot_winprint::Device, fit: bool },
}

thread_local! {
    /// The printer of a Windows print job waiting for its fonts.
    static WIN_PRINTER: std::cell::RefCell<Option<shapepilot_winprint::Printer>> = const { std::cell::RefCell::new(None) };
}

/// Highest resolution of a page picture for the printer, dots per inch.
const WIN_DPI: f32 = 300.0;

/// How a page lies on the printer's paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinPage {
    /// Picture pixels per mm of the sheet.
    pub z: f32,
    /// Turned a quarter (landscape sheet on portrait paper or the other way round).
    pub turn: bool,
    /// Where the picture goes, device pixels from the printable area's corner: x, y, width, height.
    pub dest: (i32, i32, i32, i32),
}

/// Place a sheet (mm) on the printer's paper: originally (centred) or fitted into the printable part.
pub fn win_page(sheet: (f32, f32), d: &shapepilot_winprint::Device, fit: bool) -> WinPage {
    let paper = d.paper_mm();
    let turn = (sheet.0 > sheet.1 && paper.0 < paper.1) || (sheet.0 < sheet.1 && paper.0 > paper.1);
    let placed = if turn { (sheet.1, sheet.0) } else { sheet };
    let (s, (x, y), _) = place(placed, paper, d.margins_mm(), fit);
    let (kx, ky) = (d.dpi.0.max(1) as f32 / 25.4, d.dpi.1.max(1) as f32 / 25.4);
    let z = s * (d.dpi.0.max(1) as f32).min(WIN_DPI) / 25.4;
    let dest = ((x * kx).round() as i32 - d.offset.0, (y * ky).round() as i32 - d.offset.1, (placed.0 * s * kx).round() as i32, (placed.1 * s * ky).round() as i32);
    WinPage { z, turn, dest }
}

/// An output waiting for fonts.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    goal: Goal,
    /// The manual (or a part of it) instead of the drawing's pages.
    book: Option<crate::handbook::Part>,
    pages: Vec<usize>,
    color: ColorMode,
    tries: u32,
    loads: u64,
}

/// Output state.
#[derive(Clone, Debug, Default)]
pub struct Output {
    pub pdf: Option<PdfDlg>,
    pub print: Option<PrintDlg>,
    pub job: Option<Job>,
    pub prefs: PrintPrefs,
    /// The page view (Seitenansicht).
    pub preview: Option<crate::preview::Preview>,
}

/// A colour in the output.
pub(crate) fn map_color(c: Color32, mode: ColorMode, fill: bool) -> (Rgb, f32) {
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    let alpha = f32::from(a) / 255.0;
    let lum = || (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)).round().clamp(0.0, 255.0) as u8;
    let rgb = match mode {
        ColorMode::Color => [r, g, b],
        ColorMode::Gray => {
            let l = lum();
            [l, l, l]
        }
        ColorMode::Mono => {
            if fill {
                let l = lum();
                [l, l, l]
            } else if r > 250 && g > 250 && b > 250 {
                [255, 255, 255]
            } else {
                [0, 0, 0]
            }
        }
    };
    (rgb, alpha)
}

/// A shape's format for the colour mode (black and white: fills white, lines and text black).
pub(crate) fn styled(s: &Shape, mode: ColorMode) -> Shape {
    let mut s = s.clone();
    match mode {
        ColorMode::Color | ColorMode::Gray => {}
        ColorMode::Mono => {
            let f = |st: &mut crate::style::Style| {
                if st.fill.is_some() {
                    st.fill = Some(crate::style::WHITE);
                }
                st.gradient = None;
                if let Some(p) = &mut st.pattern {
                    p.color = crate::style::BLACK;
                }
                if st.line.is_some() {
                    st.line = Some(crate::style::BLACK);
                }
                st.text.color = crate::style::BLACK;
            };
            s.restyle(&f);
        }
    }
    s
}

fn paint(rgb: Rgb) -> kr::paint::Paint {
    kr::color::rgb::Color::new(rgb[0], rgb[1], rgb[2]).into()
}

fn opacity(a: f32) -> NormalizedF32 {
    NormalizedF32::new(a.clamp(0.0, 1.0)).unwrap_or(NormalizedF32::ONE)
}

/// Glyph lookup of a font: Unicode → glyph id.
#[derive(Clone, Debug, Default)]
pub struct Cmap(HashMap<u32, u16>);

impl Cmap {
    pub fn glyph(&self, c: char) -> Option<u16> {
        self.0.get(&u32::from(c)).copied().filter(|g| *g != 0)
    }
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*b.get(i)?, *b.get(i + 1)?, *b.get(i + 2)?, *b.get(i + 3)?]))
}

/// Read the character map of face `index` of a font file (formats 4 and 12).
pub fn read_cmap(data: &[u8], index: u32) -> Option<Cmap> {
    let base = if data.get(0..4) == Some(b"ttcf") { u32_at(data, 12 + 4 * index as usize)? as usize } else { 0 };
    let n = usize::from(u16_at(data, base + 4)?);
    let mut table = None;
    for i in 0..n.min(200) {
        let r = base + 12 + 16 * i;
        if data.get(r..r + 4)? == b"cmap" {
            table = Some(u32_at(data, r + 8)? as usize);
        }
    }
    let t = table?;
    let count = usize::from(u16_at(data, t + 2)?);
    let mut best: Option<(u8, usize)> = None;
    for i in 0..count.min(64) {
        let r = t + 4 + 8 * i;
        let (plat, enc, off) = (u16_at(data, r)?, u16_at(data, r + 2)?, u32_at(data, r + 4)? as usize);
        let format = u16_at(data, t + off)?;
        let rank = match (plat, enc, format) {
            (3, 10, 12) | (0, 4, 12) | (0, 6, 12) => 0,
            (3, 1, 4) | (0, 3, 4) | (0, 1, 4) | (0, 0, 4) => 1,
            _ => continue,
        };
        if best.is_none_or(|b| rank < b.0) {
            best = Some((rank, t + off));
        }
    }
    let (_, s) = best?;
    let mut map = HashMap::new();
    match u16_at(data, s)? {
        4 => {
            let segs = usize::from(u16_at(data, s + 6)? / 2);
            let ends = s + 14;
            let starts = ends + 2 * segs + 2;
            let deltas = starts + 2 * segs;
            let ranges = deltas + 2 * segs;
            for i in 0..segs {
                let (end, start) = (u16_at(data, ends + 2 * i)?, u16_at(data, starts + 2 * i)?);
                let delta = u16_at(data, deltas + 2 * i)?;
                let ro = usize::from(u16_at(data, ranges + 2 * i)?);
                if start > end || start == 0xFFFF {
                    continue;
                }
                for c in start..=end {
                    let g = if ro == 0 {
                        c.wrapping_add(delta)
                    } else {
                        let at = ranges + 2 * i + ro + 2 * usize::from(c - start);
                        match u16_at(data, at) {
                            Some(0) | None => 0,
                            Some(g) => g.wrapping_add(delta),
                        }
                    };
                    if g != 0 {
                        map.insert(u32::from(c), g);
                    }
                }
            }
        }
        12 => {
            let groups = (u32_at(data, s + 12)? as usize).min(100_000);
            for i in 0..groups {
                let r = s + 16 + 12 * i;
                let (a, b, g) = (u32_at(data, r)?, u32_at(data, r + 4)?, u32_at(data, r + 8)?);
                if b < a || b - a > 0x10FFFF {
                    continue;
                }
                for (k, c) in (a..=b.min(0x10FFFF)).enumerate() {
                    if let Ok(gid) = u16::try_from(g as usize + k) {
                        map.insert(c, gid);
                    }
                }
                if map.len() > 300_000 {
                    break;
                }
            }
        }
        _ => return None,
    }
    Some(Cmap(map))
}

/// A font ready for the PDF: the embedded font, its character map and egui's tweaks.
struct PdfFont {
    font: kr::text::Font,
    cmap: Cmap,
    scale: f32,
    y_off: f32,
    y_off_factor: f32,
}

/// Fonts of the egui definitions, loaded on first use.
struct FontCache {
    defs: egui::FontDefinitions,
    fonts: HashMap<String, Option<PdfFont>>,
    /// Links met on the page being written (capture units).
    links: Vec<([Pos2; 4], crate::rich::Hyperlink)>,
}

impl FontCache {
    fn get(&mut self, name: &str) -> Option<&PdfFont> {
        if !self.fonts.contains_key(name) {
            let made = self.defs.font_data.get(name).and_then(|fd| {
                let bytes: &[u8] = (*fd.font).as_ref();
                let cmap = read_cmap(bytes, fd.index)?;
                let font = craft_pdf::write::font(bytes, fd.index, None).ok()?;
                Some(PdfFont { font, cmap, scale: fd.tweak.scale, y_off: fd.tweak.y_offset, y_off_factor: fd.tweak.y_offset_factor })
            });
            self.fonts.insert(name.to_string(), made);
        }
        self.fonts.get(name).and_then(Option::as_ref)
    }

    /// The first font of `family` that has `c`.
    fn for_char(&mut self, family: &egui::FontFamily, c: char) -> Option<String> {
        let chain = self.defs.families.get(family).cloned().unwrap_or_default();
        chain.into_iter().find(|n| self.get(n).is_some_and(|f| f.cmap.glyph(c).is_some()))
    }
}

/// One output page: its size in points, how capture units map onto it, and what to draw.
pub struct OutPage {
    pub size_pt: (f32, f32),
    pub xf: Transform,
    /// The shapes, each with the rectangle it is clipped to (viewports clip what they show).
    pub shapes: Vec<ClippedShape>,
}

/// Write pages as PDF.
/// A link address as a URI: web addresses as they are, files as file:// addresses.
fn link_uri(a: &str) -> String {
    let a = a.trim();
    if a.contains("://") || a.starts_with("mailto:") {
        return a.to_string();
    }
    let p = a.replace('\\', "/");
    if p.starts_with('/') { format!("file://{p}") } else if p.get(1..2) == Some(":") { format!("file:///{p}") } else { p }
}

/// Write pages as PDF; `targets` are the names of the pages, for links to them.
pub fn write_pdf(defs: egui::FontDefinitions, pages: Vec<OutPage>, meta: Metadata, mode: ColorMode, targets: &[String]) -> Result<Vec<u8>, String> {
    craft_pdf::write::guard(|| -> Result<Vec<u8>, craft_pdf::write::WriteError> {
        let settings = kr::SerializeSettings { xmp_metadata: false, enable_tagging: false, ..kr::SerializeSettings::default() };
        let mut writer = Writer::new(settings, meta);
        let mut cache = FontCache { defs, fonts: HashMap::new(), links: Vec::new() };
        for p in &pages {
            let Some(ps) = PageSettings::from_wh(p.size_pt.0.max(1.0), p.size_pt.1.max(1.0)) else { continue };
            let mut page = writer.document_mut().start_page_with(ps);
            let mut s = page.surface();
            s.push_transform(&p.xf);
            for c in &p.shapes {
                // A real clip (a viewport): only what lies inside it.
                let r = c.clip_rect;
                let clip = (r.is_finite() && r.is_positive()).then(|| {
                    let mut pb = PathBuilder::new();
                    pb.move_to(r.min.x, r.min.y);
                    pb.line_to(r.max.x, r.min.y);
                    pb.line_to(r.max.x, r.max.y);
                    pb.line_to(r.min.x, r.max.y);
                    pb.close();
                    pb.finish()
                });
                match clip.flatten() {
                    Some(path) => {
                        s.push_clip_path(&path, &FillRule::NonZero);
                        emit(&mut s, &c.shape, &mut cache, mode);
                        s.pop();
                    }
                    None => emit(&mut s, &c.shape, &mut cache, mode),
                }
            }
            s.pop();
            s.finish();
            // Links: a web address or file opens, a page of the drawing is jumped to.
            let xf = &p.xf;
            let map = |q: Pos2| (xf.sx() * q.x + xf.kx() * q.y + xf.tx(), xf.ky() * q.x + xf.sy() * q.y + xf.ty());
            for (quad, l) in std::mem::take(&mut cache.links) {
                let pts = quad.map(map);
                let (x0, x1) = (pts.iter().map(|q| q.0).fold(f32::INFINITY, f32::min), pts.iter().map(|q| q.0).fold(f32::NEG_INFINITY, f32::max));
                let (y0, y1) = (pts.iter().map(|q| q.1).fold(f32::INFINITY, f32::min), pts.iter().map(|q| q.1).fold(f32::NEG_INFINITY, f32::max));
                let Some(rect) = kr::geom::Rect::from_ltrb(x0, y0, x1.max(x0 + 0.5), y1.max(y0 + 0.5)) else { continue };
                let target = match targets.iter().position(|n| !l.page.trim().is_empty() && n == l.page.trim()) {
                    Some(k) if l.address.trim().is_empty() => kr::annotation::Target::Destination(kr::destination::Destination::Xyz(kr::destination::XyzDestination::new(k, Point::from_xy(0.0, 0.0)))),
                    _ if !l.address.trim().is_empty() => kr::annotation::Target::Action(kr::action::Action::Link(kr::action::LinkAction::new(link_uri(&l.address)))),
                    _ => continue,
                };
                page.add_annotation(kr::annotation::LinkAnnotation::new(rect, target).into());
            }
            page.finish();
        }
        writer.finish()
    })
    .map_err(|e| e.to_string())
}

fn stroke_of(width: f32, c: Color32, mode: ColorMode) -> Option<Stroke> {
    if width <= 0.0 || c.a() == 0 {
        return None;
    }
    let (rgb, a) = map_color(c, mode, false);
    Some(Stroke { paint: paint(rgb), width, miter_limit: 4.0, line_cap: LineCap::Butt, line_join: LineJoin::Miter, opacity: opacity(a), dash: None })
}

fn fill_of(c: Color32, mode: ColorMode) -> Option<Fill> {
    if c.a() == 0 {
        return None;
    }
    let (rgb, a) = map_color(c, mode, true);
    Some(Fill { paint: paint(rgb), opacity: opacity(a), rule: FillRule::NonZero })
}

fn poly(s: &mut Surface<'_>, pts: &[Pos2], closed: bool, fill: Option<Fill>, stroke: Option<Stroke>) {
    if pts.len() < 2 || (fill.is_none() && stroke.is_none()) || pts.iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(pts[0].x, pts[0].y);
    for p in &pts[1..] {
        pb.line_to(p.x, p.y);
    }
    if closed {
        pb.close();
    }
    let Some(path) = pb.finish() else { return };
    s.set_fill(if closed { fill } else { None });
    s.set_stroke(stroke);
    s.draw_path(&path);
}

fn circle_pts(c: Pos2, r: f32) -> Vec<Pos2> {
    (0..32).map(|i| c + r * egui::Vec2::angled(i as f32 / 32.0 * std::f32::consts::TAU)).collect()
}

fn emit(s: &mut Surface<'_>, sh: &EShape, cache: &mut FontCache, mode: ColorMode) {
    match sh {
        EShape::Vec(v) => {
            for x in v {
                emit(s, x, cache, mode);
            }
        }
        EShape::LineSegment { points, stroke } => poly(s, points, false, None, stroke_of(stroke.width, stroke.color, mode)),
        EShape::Path(p) => {
            let stroke = match &p.stroke.color {
                egui::epaint::ColorMode::Solid(c) => stroke_of(p.stroke.width, *c, mode),
                _ => None,
            };
            poly(s, &p.points, p.closed, fill_of(p.fill, mode), stroke);
        }
        EShape::Circle(c) => {
            let pts = circle_pts(c.center, c.radius);
            poly(s, &pts, true, fill_of(c.fill, mode), stroke_of(c.stroke.width, c.stroke.color, mode));
        }
        EShape::Rect(r) => {
            let q = r.rect;
            let pts = [q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()];
            poly(s, &pts, true, fill_of(r.fill, mode), stroke_of(r.stroke.width, r.stroke.color, mode));
        }
        EShape::Text(t) => text(s, t, cache, mode),
        EShape::Callback(cb) => {
            if let Some(m) = cb.callback.downcast_ref::<crate::richtext::LinkMark>() {
                cache.links.push((m.quad, m.link.clone()));
            }
        }
        EShape::Mesh(m) if m.texture_id != egui::TextureId::default() => picture(s, m),
        EShape::Mesh(m) => mesh(s, m, mode),
        _ => {}
    }
}

/// A picture (a mesh of two triangles with a picture key, see [`crate::pictures::pdf_key`]): the
/// original file, placed so its texture corners land on the mesh corners, clipped to the mesh.
fn picture(s: &mut Surface<'_>, m: &egui::epaint::Mesh) {
    let Some(id) = crate::pictures::of_pdf_key(m.texture_id) else { return };
    let Some(bytes) = crate::media::get(&id) else { return };
    let [Some(a), Some(b), Some(_), Some(d)] = [0, 1, 2, 3].map(|i| m.vertices.get(i)) else { return };
    let (du, dv) = (b.uv.x - a.uv.x, d.uv.y - a.uv.y);
    if du.abs() < 1e-6 || dv.abs() < 1e-6 {
        return;
    }
    // Page position of texture point (u, v): o + u·ex + v·ey.
    let ex = (b.pos - a.pos) / du;
    let ey = (d.pos - a.pos) / dv;
    let o = a.pos - ex * a.uv.x - ey * a.uv.y;
    if ![ex.x, ex.y, ey.x, ey.y, o.x, o.y].iter().all(|v| v.is_finite()) {
        return;
    }
    let data = || kr::Data::from(bytes.to_vec());
    let image = match crate::media::format_of(&id) {
        "png" => kr::image::Image::from_png(data(), true).ok(),
        "jpg" => kr::image::Image::from_jpeg(data(), true).ok(),
        "gif" => kr::image::Image::from_gif(data(), true).ok(),
        "webp" => kr::image::Image::from_webp(data(), true).ok(),
        _ => None,
    }
    .or_else(|| crate::pictures::rgba(&bytes).map(|(px, (w, h))| kr::image::Image::from_rgba8(px, w, h)));
    let (Some(image), Some(size)) = (image, kr::geom::Size::from_wh(1.0, 1.0)) else { return };
    let mut pb = PathBuilder::new();
    let corners: Vec<Pos2> = m.vertices.iter().take(4).map(|v| v.pos).collect();
    pb.move_to(corners[0].x, corners[0].y);
    for p in &corners[1..] {
        pb.line_to(p.x, p.y);
    }
    pb.close();
    let Some(clip) = pb.finish() else { return };
    let alpha = f32::from(a.color.a()) / 255.0;
    s.push_clip_path(&clip, &FillRule::NonZero);
    if alpha < 0.999 {
        s.push_opacity(opacity(alpha));
    }
    s.push_transform(&Transform::from_row(ex.x, ex.y, ey.x, ey.y, o.x, o.y));
    s.draw_image(image, size);
    s.pop();
    if alpha < 0.999 {
        s.pop();
    }
    s.pop();
}

/// A mesh (a gradient fill) as one PDF mesh shading: each triangle a patch with its corners'
/// colours, so the PDF viewer blends them smoothly and without seams.
fn mesh(s: &mut Surface<'_>, m: &egui::epaint::Mesh, mode: ColorMode) {
    let mut patches = Vec::new();
    let (mut lo, mut hi) = (pos2(f32::INFINITY, f32::INFINITY), pos2(f32::NEG_INFINITY, f32::NEG_INFINITY));
    for t in m.indices.chunks_exact(3) {
        let v = |i: u32| m.vertices.get(i as usize);
        let (Some(a), Some(b), Some(c)) = (v(t[0]), v(t[1]), v(t[2])) else { continue };
        if [a.pos, b.pos, c.pos].iter().any(|p| !p.x.is_finite() || !p.y.is_finite()) {
            continue;
        }
        for p in [a.pos, b.pos, c.pos] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        // A triangle is a patch whose fourth corner sits on the third.
        let at = |p: Pos2, q: Pos2, f: f32| (p.x + (q.x - p.x) * f, p.y + (q.y - p.y) * f);
        let (pa, pb, pc) = (a.pos, b.pos, c.pos);
        let points = [
            at(pa, pb, 0.0),
            at(pa, pb, 1.0 / 3.0),
            at(pa, pb, 2.0 / 3.0),
            at(pb, pc, 0.0),
            at(pb, pc, 1.0 / 3.0),
            at(pb, pc, 2.0 / 3.0),
            at(pc, pc, 0.0),
            at(pc, pc, 0.0),
            at(pc, pc, 0.0),
            at(pc, pa, 0.0),
            at(pc, pa, 1.0 / 3.0),
            at(pc, pa, 2.0 / 3.0),
        ];
        let corner = |c: Color32| {
            let (rgb, a) = map_color(c, mode, true);
            (kr::color::Color::from(kr::color::rgb::Color::new(rgb[0], rgb[1], rgb[2])), opacity(a))
        };
        let (ca, cb, cc) = (corner(a.color), corner(b.color), corner(c.color));
        patches.push(kr::paint::MeshPatch { points, colors: [ca.0, cb.0, cc.0.clone(), cc.0], opacities: [ca.1, cb.1, cc.1, cc.1] });
    }
    if patches.is_empty() || !(lo.x < hi.x && lo.y < hi.y) {
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(lo.x, lo.y);
    pb.line_to(hi.x, lo.y);
    pb.line_to(hi.x, hi.y);
    pb.line_to(lo.x, hi.y);
    pb.close();
    let Some(path) = pb.finish() else { return };
    let paint: kr::paint::Paint = kr::paint::MeshGradient { patches, transform: Transform::identity(), anti_alias: false }.into();
    s.set_fill(Some(Fill { paint, opacity: NormalizedF32::ONE, rule: FillRule::NonZero }));
    s.set_stroke(None);
    s.draw_path(&path);
}

/// Whether `g` is a later letter of the ligature that ends at `end`. egui puts each letter on whole
/// units, so it may be off by a little more than one.
fn in_ligature(g: &egui::epaint::text::Glyph, end: f32) -> bool {
    g.advance_width == 0.0 && (g.pos.x - end).abs() < 2.0 && !g.chr.is_whitespace()
}

/// Text: each row's glyphs at egui's positions, each part in its own format, in the font egui
/// used (the first in the family that has the character).
fn text(s: &mut Surface<'_>, t: &egui::epaint::TextShape, cache: &mut FontCache, mode: ColorMode) {
    let job = &t.galley.job;
    if job.sections.is_empty() {
        return;
    }
    // The part (section) each character belongs to.
    let section_of = |byte: usize| job.sections.iter().position(|sec| sec.byte_range.start.0 <= byte && byte < sec.byte_range.end.0).unwrap_or(0);
    let starts: Vec<usize> = job.text.char_indices().map(|(b, _)| b).collect();
    let fill_for = |c: Color32| -> Option<Fill> {
        let color = t.override_text_color.unwrap_or(if c == Color32::PLACEHOLDER { t.fallback_color } else { c });
        let fill = fill_of(color, if mode == ColorMode::Mono { ColorMode::Gray } else { mode })?;
        Some(if mode == ColorMode::Mono { Fill { paint: paint(map_color(color, ColorMode::Mono, false).0), ..fill } } else { fill })
    };
    let (sn, cs) = t.angle.sin_cos();
    // Galley space → page: turned by the angle around the text position.
    s.push_transform(&Transform::from_row(cs, sn, -sn, cs, t.pos.x, t.pos.y));
    let mut ci = 0;
    for row in &t.galley.rows {
        let glyphs = &row.row.glyphs;
        let secs: Vec<usize> = (0..glyphs.len()).map(|k| section_of(starts.get(ci + k).copied().unwrap_or(usize::MAX))).collect();
        ci += glyphs.len() + usize::from(row.ends_with_newline);
        let mut i = 0;
        while i < glyphs.len() {
            let c = glyphs[i].chr;
            let sec = secs.get(i).copied().unwrap_or(0);
            let Some(fmt) = job.sections.get(sec).map(|x| &x.format) else { break };
            let size = fmt.font_id.size;
            if c.is_whitespace() || size <= 0.0 || !size.is_finite() {
                i += 1;
                continue;
            }
            let Some(name) = cache.for_char(&fmt.font_id.family, c) else {
                i += 1;
                continue;
            };
            // A run of glyphs in the same part and font.
            let mut j = i + 1;
            while j < glyphs.len() && secs.get(j) == Some(&sec) && !glyphs[j].chr.is_whitespace() && cache.for_char(&fmt.font_id.family, glyphs[j].chr).as_deref() == Some(name.as_str()) {
                j += 1;
            }
            let (Some(f), Some(fill)) = (cache.get(&name), fill_for(fmt.color)) else {
                i = j;
                continue;
            };
            let fs = size * f.scale;
            let run: String = glyphs[i..j].iter().map(|g| g.chr).collect();
            let mut kg = Vec::with_capacity(j - i);
            let mut byte = 0;
            // egui shapes ligatures (ff, fi, fl): the first character then has the width of the
            // whole ligature and the others none, placed at its end. Here each character is its own glyph, so the
            // ligature's width is shared out among them.
            let mut k = i;
            while k < j {
                let start = glyphs[k].pos.x;
                let mut e = k + 1;
                let lig_end = start + glyphs[k].advance_width;
                while e < j && in_ligature(&glyphs[e], lig_end) {
                    e += 1;
                }
                let end = if e < j { glyphs[e].pos.x } else { lig_end };
                let each = (end - start) / (e - k) as f32;
                for g in &glyphs[k..e] {
                    let gid = f.cmap.glyph(g.chr).unwrap_or(0);
                    let len = g.chr.len_utf8();
                    kg.push(KrillaGlyph::new(GlyphId::new(u32::from(gid)), each / fs, 0.0, 0.0, 0.0, byte..byte + len, None));
                    byte += len;
                }
                k = e;
            }
            let first = &glyphs[i];
            let x = row.pos.x + first.pos.x;
            let y = row.pos.y + first.pos.y + f.y_off_factor * size + f.y_off;
            let font = f.font.clone();
            s.set_stroke(None);
            s.set_fill(Some(fill));
            if fmt.italics {
                // Slanted from the baseline.
                s.push_transform(&Transform::from_row(1.0, 0.0, -0.2, 1.0, 0.2 * y, 0.0));
                s.draw_glyphs(Point::from_xy(x, y), &kg, font, &run, fs, false);
                s.pop();
            } else {
                s.draw_glyphs(Point::from_xy(x, y), &kg, font, &run, fs, false);
            }
            i = j;
        }
        // Underline and strikethrough of each part over its glyphs.
        let mut a = 0;
        while a < glyphs.len() {
            let sec = secs.get(a).copied().unwrap_or(0);
            let mut b = a + 1;
            while b < glyphs.len() && secs.get(b) == Some(&sec) {
                b += 1;
            }
            if let (Some(fmt), Some(ga), Some(gb)) = (job.sections.get(sec).map(|x| &x.format), glyphs.get(a), glyphs.get(b - 1)) {
                let size = fmt.font_id.size;
                let color = if fmt.color == Color32::PLACEHOLDER { t.fallback_color } else { fmt.color };
                let (x0, x1) = (row.pos.x + ga.pos.x, row.pos.x + gb.pos.x + gb.advance_width);
                let base = row.pos.y + ga.pos.y;
                for (st, dy) in [(fmt.underline, 0.12 * size), (fmt.strikethrough, -0.28 * size)] {
                    if st.width > 0.0 && st.color.a() > 0 {
                        poly(s, &[pos2(x0, base + dy), pos2(x1, base + dy)], false, None, stroke_of(st.width, if st.color == Color32::PLACEHOLDER { color } else { st.color }, mode));
                    }
                }
            }
            a = b;
        }
    }
    s.pop();
}

/// Printers known to CUPS and the default one.
pub fn printers() -> (Vec<String>, Option<String>) {
    let run = |args: &[&str]| std::process::Command::new("lpstat").args(args).env("LC_ALL", "C").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).to_string());
    let list: Vec<String> = run(&["-e"]).map(|t| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect()).unwrap_or_default();
    let default = run(&["-d"]).and_then(|t| t.split(':').nth(1).map(|s| s.trim().to_string())).filter(|d| !d.is_empty() && list.contains(d));
    (list, default)
}

/// The paper a printer uses by default ("A4", …), from `lpoptions`.
pub fn printer_paper(printer: &str) -> Option<String> {
    let out = std::process::Command::new("lpoptions").args(["-p", printer]).env("LC_ALL", "C").output().ok()?;
    let t = String::from_utf8_lossy(&out.stdout).to_lowercase();
    let media = t.split_whitespace().find_map(|w| w.strip_prefix("media="))?.to_string();
    PAPERS.iter().map(|p| p.0).find(|n| media.contains(&n.to_lowercase())).map(String::from)
}

/// The printable area of `paper` on `printer` from its CUPS description (PPD), as margins left,
/// top, right, bottom in mm (portrait); `None` if it cannot be told for sure.
pub fn printer_margins(printer: &str, paper: &str) -> Option<[f32; 4]> {
    let dirs = ["/etc/cups/ppd", "/usr/local/etc/cups/ppd"];
    let text = dirs.iter().find_map(|d| std::fs::read_to_string(Path::new(d).join(format!("{printer}.ppd"))).ok())?;
    ppd_margins(&text, paper)
}

/// Margins from a PPD's `*ImageableArea` and `*PaperDimension` for `paper`.
pub fn ppd_margins(ppd: &str, paper: &str) -> Option<[f32; 4]> {
    let value = |key: &str| -> Option<Vec<f32>> {
        ppd.lines().find_map(|l| {
            let rest = l.strip_prefix(key)?.trim_start();
            let (name, v) = rest.split_once(':')?;
            let name = name.split('/').next()?.trim();
            if !name.eq_ignore_ascii_case(paper) {
                return None;
            }
            let nums: Vec<f32> = v.trim().trim_matches('"').split_whitespace().filter_map(|n| n.parse().ok()).collect();
            Some(nums)
        })
    };
    let area = value("*ImageableArea")?;
    let dim = value("*PaperDimension")?;
    let (&[llx, lly, urx, ury], &[w, h]) = (area.as_slice(), dim.as_slice()) else { return None };
    let mm = |pt: f32| (pt / PT_PER_MM).max(0.0);
    let m = [mm(llx), mm(h - ury), mm(w - urx), mm(lly)];
    m.iter().all(|v| v.is_finite() && *v < 100.0).then_some(m)
}

/// Where the sheet goes on the paper: scale and offset (mm), and whether it fits in the printable
/// area. `paper` and `margins` already in the orientation of the sheet.
pub fn place(sheet: (f32, f32), paper: (f32, f32), margins: [f32; 4], fit: bool) -> (f32, (f32, f32), bool) {
    let [l, t, r, b] = margins;
    let (aw, ah) = ((paper.0 - l - r).max(1.0), (paper.1 - t - b).max(1.0));
    let s = if fit { (aw / sheet.0).min(ah / sheet.1) } else { 1.0 };
    let (w, h) = (sheet.0 * s, sheet.1 * s);
    let (x, y) = if fit { (l + (aw - w) / 2.0, t + (ah - h) / 2.0) } else { ((paper.0 - w) / 2.0, (paper.1 - h) / 2.0) };
    let inside = x >= l - 0.01 && y >= t - 0.01 && x + w <= paper.0 - r + 0.01 && y + h <= paper.1 - b + 0.01;
    (s, (x, y), inside)
}

/// Paper and margins turned like the sheet (landscape sheet → landscape paper). Margins of turned
/// paper: the larger of opposite sides, since the printer may turn either way.
pub fn oriented(sheet: (f32, f32), paper: (f32, f32), m: [f32; 4]) -> ((f32, f32), [f32; 4]) {
    let land = sheet.0 > sheet.1;
    if land == (paper.0 > paper.1) {
        (paper, m)
    } else {
        let (h, v) = (m[1].max(m[3]), m[0].max(m[2]));
        ((paper.1, paper.0), [h, v, h, v])
    }
}

impl ShapeApp {
    /// Data of page `i`: settings and shapes (the active page from the live state), frame and
    /// title blocks in place.
    fn page_data(&self, i: usize) -> Option<(crate::page::PageSettings, Vec<Shape>)> {
        let e = self.pages.get(i)?;
        let (settings, mut shapes) = if i == self.current { (self.page.clone(), self.closed_shapes()) } else { (e.settings.clone(), e.shapes.clone()) };
        crate::frames::fit_layout(&mut shapes, settings.size_mm());
        for s in &mut shapes {
            if crate::frames::has_logo(s) {
                crate::frames::put_logo(s, &self.doc.logo, self.doc.logo_px);
            }
        }
        // Texts of title blocks fit into their cells.
        if let Some(c) = &self.last_ctx {
            shapes.iter_mut().for_each(|s| crate::headui::fitted(c, &self.fonts, s));
        }
        Some((settings, shapes))
    }

    /// Paint page `i` into shapes that are not shown, at [`Z`] units per mm, y down from the top
    /// left corner of the sheet.
    pub(crate) fn capture_page(&self, ctx: &egui::Context, i: usize, mode: ColorMode, salt: u64) -> ((f32, f32), Vec<ClippedShape>) {
        self.capture_page_at(ctx, i, mode, salt, Z, true)
    }

    /// Paint page `i` at `z` units per mm; `exact` as for PDF (concave fills as one path, pictures
    /// as keys), otherwise as on the screen.
    pub(crate) fn capture_page_at(&self, ctx: &egui::Context, i: usize, mode: ColorMode, salt: u64, z: f32, exact: bool) -> ((f32, f32), Vec<ClippedShape>) {
        let Some((settings, shapes)) = self.page_data(i) else { return ((0.0, 0.0), Vec::new()) };
        let (w, h) = settings.size_mm();
        let layer = egui::LayerId::new(egui::Order::Background, egui::Id::new(("sp_capture", i, salt)));
        // Never on the screen: clipped to nothing (viewports keep their clips aside).
        let painter = crate::viewport::capture_painter(ctx, layer);
        let to = |p: (f32, f32)| pos2(p.0 * z, (h - p.1) * z);
        let info = self.page_info_for(i, &settings);
        let to64 = |p: crate::shapes::P| to((p.0 as f32, p.1 as f32));
        let routing = settings.routing;
        let jumps = crate::route::jumps(&shapes, &routing);
        // What lies behind the page (picture, PDF page, background sheet).
        self.paint_background(&painter, i, &to64, z, Some(mode), exact, 0);
        for s in &shapes {
            // Shapes on layers that are not printed stay off paper and PDF.
            if !settings.layers.printed(&s.layers) {
                continue;
            }
            if let Some(t) = &s.frame {
                let o = ((s.pin.0 - s.w / 2.0) as f32, (s.pin.1 - s.h / 2.0) as f32);
                crate::pages::paint_frame_on(&painter, t, (s.w as f32, s.h as f32), &self.doc, &info, z, |p| to((p.0 + o.0, p.1 + o.1)), self.doc_lang());
                continue;
            }
            let j = jumps.get(&s.id).map(|list| crate::format::Jumps { list, routing: &routing });
            let coloured = crate::sheetui::layer_colored(&settings.layers, s);
            let one = styled(coloured.as_ref().unwrap_or(s), mode);
            crate::format::paint_shape_jumping(&painter, &one, &to64, z, &self.fonts, false, exact, j);
            // A viewport: what it shows (clipped to it), then its line on top.
            if one.viewport.is_some() {
                self.paint_viewport(&painter, &one, &to64, z, Some(mode), exact, i, 0);
                let mut edge = one.clone();
                edge.style.fill = None;
                edge.style.gradient = None;
                edge.style.pattern = None;
                edge.text.clear();
                crate::format::paint_shape_jumping(&painter, &edge, &to64, z, &self.fonts, false, exact, None);
            }
        }
        let out = crate::viewport::captured(ctx, layer);
        ((w, h), out)
    }

    /// The pages an output covers.
    fn chosen(&self, pages: Pages, from: usize, to: usize) -> Vec<usize> {
        let n = self.pages.len();
        // Background sheets are no pages of their own.
        let list: Vec<usize> = match pages {
            Pages::All => (0..n).collect(),
            Pages::Current => vec![self.current.min(n.saturating_sub(1))],
            Pages::Range => {
                let (a, b) = (from.clamp(1, n.max(1)), to.clamp(1, n.max(1)));
                (a.min(b) - 1..a.max(b)).collect()
            }
        };
        // The active page is printed even as a background sheet, when asked for alone.
        if pages == Pages::Current {
            return list;
        }
        list.into_iter().filter(|&i| !self.is_bg_sheet(i)).collect()
    }

    fn metadata(&self) -> Metadata {
        let d = &self.doc;
        let some = |s: &str| (!s.trim().is_empty()).then(|| s.trim().to_string());
        Metadata {
            creator: format!("ShapePilot {}", self.version),
            producer: "ShapePilot".into(),
            title: some(&d.title).or_else(|| Some(self.doc_name())),
            authors: some(&d.author).into_iter().collect(),
            description: some(&d.subtitle),
            ..Metadata::default()
        }
    }

    /// Open the PDF export window.
    pub(crate) fn open_pdf_dialog(&mut self) {
        self.output.pdf = Some(PdfDlg { pages: Pages::All, from: 1, to: self.pages.len(), color: ColorMode::Color });
    }

    /// Open the print window.
    pub(crate) fn open_print_dialog(&mut self) {
        let mut prefs = self.output.prefs.clone();
        let (printers, default) = if cfg!(windows) { (Vec::new(), None) } else { printers() };
        if !printers.contains(&prefs.printer) {
            prefs.printer = default.or_else(|| printers.first().cloned()).unwrap_or_default();
        }
        if !PAPERS.iter().any(|p| p.0 == prefs.paper) {
            prefs.paper = printer_paper(&prefs.printer).unwrap_or_else(|| "A4".into());
        }
        let mut d = PrintDlg { printers, prefs, pages: Pages::All, from: 1, to: self.pages.len(), copies: 1, found: None, found_for: (String::new(), String::new()) };
        refresh_margins(&mut d);
        self.output.print = Some(d);
    }

    /// The manual (or a part of it) as PDF: saved where the user says, or opened in the PDF viewer
    /// to print it from there.
    pub(crate) fn book_output(&mut self, part: crate::handbook::Part, open: bool) {
        let lang = self.lang;
        let goal = if open {
            Goal::Open
        } else {
            let name = match part {
                crate::handbook::Part::Commands => tr(lang, "help.file_commands"),
                crate::handbook::Part::Formulas => tr(lang, "help.file_formulas"),
                _ => tr(lang, "help.book_file"),
            };
            let ask = crate::docfile::FileAsk {
                save: true,
                title: tr(lang, "help.save_pdf").trim_end_matches('…').to_string(),
                dir: None,
                // With the version it describes.
                name: format!("{}_{}.pdf", name.replace(' ', "-"), self.version.split_whitespace().next().unwrap_or_default()),
                filters: vec![("PDF".into(), vec!["pdf".into()])],
            };
            let Some(f) = self.file_dialog.as_ref().and_then(|fd| fd(&ask)) else { return };
            Goal::File(if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { f } else { crate::doc::with_suffix(&f, ".pdf") })
        };
        self.output.job = Some(Job { goal, pages: Vec::new(), color: ColorMode::Color, tries: 0, loads: u64::MAX, book: Some(part) });
    }

    /// The export and print windows, and an output waiting for its fonts.
    pub(crate) fn output_windows(&mut self, ctx: &egui::Context) {
        self.pdf_window(ctx);
        self.print_window(ctx);
        self.run_job(ctx);
    }

    fn pdf_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.output.pdf.clone() else { return };
        let lang = self.lang;
        let n = self.pages.len();
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new(tr(lang, "out.pdf_title")).id(egui::Id::new("sp_pdf_dlg")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            pages_ui(ui, lang, &mut d.pages, &mut d.from, &mut d.to, n);
            ui.add_space(6.0);
            color_ui(ui, lang, &mut d.color);
            ui.add_space(6.0);
            ui.label(RichText::new(tr(lang, "out.pdf_hint")).small().weak());
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "out.export")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            let stem = self.files.path.as_ref().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.t("file.untitled"));
            let ask = crate::docfile::FileAsk {
                save: true,
                title: tr(lang, "out.pdf_title").to_string(),
                dir: self.files.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)),
                name: format!("{stem}.pdf"),
                filters: vec![("PDF".into(), vec!["pdf".into()])],
            };
            if let Some(f) = self.file_dialog.as_ref().and_then(|fd| fd(&ask)) {
                let f = if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf")) { f } else { crate::doc::with_suffix(&f, ".pdf") };
                let pages = self.chosen(d.pages, d.from, d.to);
                self.output.job = Some(Job { goal: Goal::File(f), pages, color: d.color, tries: 0, loads: u64::MAX, book: None });
            }
        }
        self.output.pdf = if ok || cancel || !open { None } else { Some(d) };
    }

    fn print_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.output.print.clone() else { return };
        let lang = self.lang;
        let n = self.pages.len();
        let sheet = self.page.size_mm();
        let mut open = true;
        let (mut ok, mut cancel, mut look) = (false, false, false);
        egui::Window::new(tr(lang, "out.print_title")).id(egui::Id::new("sp_print_dlg")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    if cfg!(windows) {
                        ui.label(RichText::new(tr(lang, "out.windows_hint")).small());
                        ui.add_space(6.0);
                    } else {
                        egui::Grid::new("sp_print_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                            ui.label(tr(lang, "out.printer"));
                            if d.printers.is_empty() {
                                ui.label(RichText::new(tr(lang, "out.no_printer")).color(Color32::from_rgb(180, 40, 40)));
                            } else {
                                egui::ComboBox::from_id_salt("sp_printer").width(220.0).selected_text(d.prefs.printer.clone()).show_ui(ui, |ui| {
                                    for p in d.printers.clone() {
                                        ui.selectable_value(&mut d.prefs.printer, p.clone(), p);
                                    }
                                });
                            }
                            ui.end_row();
                            ui.label(tr(lang, "out.paper"));
                            egui::ComboBox::from_id_salt("sp_paper").width(100.0).selected_text(d.prefs.paper.clone()).show_ui(ui, |ui| {
                                for p in PAPERS {
                                    ui.selectable_value(&mut d.prefs.paper, p.0.to_string(), p.0);
                                }
                            });
                            ui.end_row();
                            ui.label(tr(lang, "out.copies"));
                            ui.add(egui::DragValue::new(&mut d.copies).range(1..=99));
                            ui.end_row();
                        });
                        ui.add_space(6.0);
                    }
                    pages_ui(ui, lang, &mut d.pages, &mut d.from, &mut d.to, n);
                    ui.add_space(6.0);
                    ui.strong(tr(lang, "out.size"));
                    ui.radio_value(&mut d.prefs.fit, false, tr(lang, "out.original"));
                    ui.radio_value(&mut d.prefs.fit, true, tr(lang, "out.fit"));
                    ui.add_space(6.0);
                    color_ui(ui, lang, &mut d.prefs.color);
                    if !cfg!(windows) {
                        ui.add_space(6.0);
                        ui.strong(tr(lang, "out.margin"));
                        match d.found {
                            Some(m) => {
                                ui.label(RichText::new(tr(lang, "out.margin_found").replace("{}", &margins_text(m))).small());
                                ui.checkbox(&mut d.prefs.manual, tr(lang, "out.margin_manual"));
                            }
                            None => {
                                ui.label(RichText::new(tr(lang, "out.margin_unknown")).small().color(Color32::from_rgb(170, 90, 0)));
                            }
                        }
                        if d.found.is_none() || d.prefs.manual {
                            ui.horizontal(|ui| {
                                for (k, label) in ["out.left", "out.top", "out.right", "out.bottom"].iter().enumerate() {
                                    ui.label(RichText::new(tr(lang, label)).small());
                                    ui.add(egui::DragValue::new(&mut d.prefs.margins[k]).range(0.0..=50.0).speed(0.1).suffix(" mm"));
                                }
                            });
                        }
                    }
                });
                if !cfg!(windows) {
                    ui.add_space(12.0);
                    let margins = effective_margins(&d);
                    preview_ui(ui, lang, sheet, paper_mm(&d.prefs.paper), margins, d.prefs.fit);
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                let print = if cfg!(windows) { tr(lang, "file.print") } else { tr(lang, "out.print") };
                ok = ui.add_enabled(cfg!(windows) || !d.printers.is_empty(), egui::Button::new(print)).clicked();
                look = ui.button(tr(lang, "out.preview")).on_hover_text(tr(lang, "out.preview_tip")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if (d.found_for.0 != d.prefs.printer || d.found_for.1 != d.prefs.paper) && !cfg!(windows) {
            refresh_margins(&mut d);
        }
        if look {
            self.output.prefs = d.prefs.clone();
            let pages = self.chosen(d.pages, d.from, d.to);
            self.output.print = None;
            self.preview_from_print(d, pages);
            return;
        }
        if ok {
            let pages = self.chosen(d.pages, d.from, d.to);
            let goal = if cfg!(windows) {
                // The Windows print dialog: printer, paper, orientation and copies.
                match shapepilot_winprint::Printer::choose() {
                    Ok(Some(p)) => {
                        let device = p.device();
                        if device.dpi.0 <= 0 || device.dpi.1 <= 0 || device.paper.0 <= 0 || device.paper.1 <= 0 {
                            self.files.error = Some(format!("{}\n{}", tr(lang, "out.print_failed"), tr(lang, "out.no_device")));
                            None
                        } else {
                            WIN_PRINTER.with(|c| *c.borrow_mut() = Some(p));
                            Some(Goal::WinPrint { device, fit: d.prefs.fit })
                        }
                    }
                    // Cancelled: back to our window.
                    Ok(None) => None,
                    Err(shapepilot_winprint::PrintError::NoPrinter) => {
                        self.files.error = Some(tr(lang, "out.no_printer_win").to_string());
                        None
                    }
                    Err(e) => {
                        self.files.error = Some(format!("{}\n{e}", tr(lang, "out.print_failed")));
                        None
                    }
                }
            } else {
                Some(Goal::Print { printer: d.prefs.printer.clone(), paper: d.prefs.paper.clone(), copies: d.copies, paper_mm: paper_mm(&d.prefs.paper), fit: d.prefs.fit, margins: effective_margins(&d) })
            };
            self.output.prefs = d.prefs.clone();
            match goal {
                Some(goal) => self.output.job = Some(Job { goal, pages, color: d.prefs.color, tries: 0, loads: u64::MAX, book: None }),
                None if cfg!(windows) && self.files.error.is_none() => {
                    self.output.print = Some(d);
                    return;
                }
                None => {}
            }
        }
        self.output.print = if ok || cancel || !open { None } else { Some(d) };
    }

    /// Paint the pages until no font is loading any more, then write or print.
    fn run_job(&mut self, ctx: &egui::Context) {
        let Some(mut job) = self.output.job.take() else { return };
        let loads = self.fonts.loads();
        let mut captured = Vec::new();
        // Links only go into a PDF file.
        crate::richtext::set_link_marks(matches!(job.goal, Goal::File(_) | Goal::Open));
        if let Some(part) = job.book {
            let (date, _) = crate::frames::today_now(if self.lang == crate::Lang::De { crate::frames::DateFmt::De } else { crate::frames::DateFmt::Iso });
            captured = crate::handbook::pages(ctx, self.lang, part, &self.version, &date);
        }
        for (k, i) in job.pages.iter().enumerate() {
            captured.push(match &job.goal {
                Goal::WinPrint { device, fit } => {
                    let sheet = self.page_data(*i).map(|d| d.0.size_mm()).unwrap_or((210.0, 297.0));
                    let wp = win_page(sheet, device, *fit);
                    self.capture_page_at(ctx, *i, job.color, k as u64, wp.z, false)
                }
                _ => self.capture_page(ctx, *i, job.color, k as u64),
            });
        }
        crate::richtext::set_link_marks(false);
        let pictures = matches!(job.goal, Goal::WinPrint { .. }) && crate::pictures::loading();
        if (loads != job.loads || self.fonts.loads() != loads || pictures) && job.tries < MAX_TRIES {
            // Fonts were asked for: they are there from a later frame.
            job.tries += 1;
            job.loads = self.fonts.loads();
            self.output.job = Some(job);
            ctx.request_repaint();
            return;
        }
        if let Goal::WinPrint { device, fit } = job.goal {
            let title = self.doc_name();
            let lang = self.lang;
            match WIN_PRINTER.with(|c| c.borrow_mut().take()) {
                Some(p) => match win_print(ctx, p, &title, captured, &device, fit, job.color) {
                    Ok(()) => self.set_status(tr(lang, "out.printed_win").to_string()),
                    Err(e) => self.files.error = Some(format!("{}\n{e}", tr(lang, "out.print_failed"))),
                },
                None => self.files.error = Some(tr(lang, "out.print_failed").to_string()),
            }
            return;
        }
        let defs = ctx.fonts(|f| f.definitions().clone());
        let k = PT_PER_MM / Z;
        let pages: Vec<OutPage> = match &job.goal {
            Goal::File(_) | Goal::Open | Goal::WinPrint { .. } => captured.into_iter().map(|((w, h), shapes)| OutPage { size_pt: (w * PT_PER_MM, h * PT_PER_MM), xf: Transform::from_scale(k, k), shapes }).collect(),
            Goal::Print { paper_mm, fit, margins, .. } => captured
                .into_iter()
                .map(|((w, h), shapes)| {
                    let (paper, m) = oriented((w, h), *paper_mm, *margins);
                    let (s, (x, y), _) = place((w, h), paper, m, *fit);
                    OutPage { size_pt: (paper.0 * PT_PER_MM, paper.1 * PT_PER_MM), xf: Transform::from_row(k * s, 0.0, 0.0, k * s, x * PT_PER_MM, y * PT_PER_MM), shapes }
                })
                .collect(),
        };
        let lang = self.lang;
        let targets: Vec<String> = job.pages.iter().map(|i| self.pages.get(*i).map(|e| e.name.clone()).unwrap_or_default()).collect();
        let meta = if job.book.is_some() {
            Metadata { creator: format!("ShapePilot {}", self.version), producer: "ShapePilot".into(), title: Some(tr(lang, "help.book_file").to_string()), ..Metadata::default() }
        } else {
            self.metadata()
        };
        let bytes = match write_pdf(defs, pages, meta, job.color, &targets) {
            Ok(b) => b,
            Err(e) => {
                self.files.error = Some(format!("{}\n{e}", tr(lang, "out.failed")));
                return;
            }
        };
        match job.goal {
            Goal::WinPrint { .. } => {}
            Goal::File(f) => match crate::doc::save_file(&f, &bytes, &crate::doc::Backup::None) {
                Ok(_) => self.set_status(tr(lang, "out.pdf_done").replace("{}", &crate::docfile::file_name(&f))),
                Err(e) => self.files.error = Some(format!("{}\n{}\n{e}", tr(lang, "out.failed"), f.display())),
            },
            Goal::Open => {
                let name = if job.book.is_some() { tr(lang, "help.book_file").to_string() } else { self.doc_name() };
                let f = std::env::temp_dir().join(format!("ShapePilot-{}-{}.pdf", std::process::id(), name.replace(['/', '\\', ':'], "_")));
                let opened = std::fs::write(&f, &bytes).map_err(|e| e.to_string()).and_then(|()| open_with_system(&f));
                match opened {
                    Ok(()) => self.set_status(tr(lang, "out.opened")),
                    Err(e) => self.files.error = Some(format!("{}\n{e}", tr(lang, "out.failed"))),
                }
            }
            Goal::Print { printer, paper, copies, .. } => {
                let f = std::env::temp_dir().join(format!("ShapePilot-print-{}.pdf", std::process::id()));
                let title = self.doc_name();
                let done = std::fs::write(&f, &bytes).map_err(|e| e.to_string()).and_then(|()| lp(&printer, &paper, copies, &title, &f));
                match done {
                    Ok(()) => self.set_status(tr(lang, "out.printed").replace("{}", &printer)),
                    Err(e) => self.files.error = Some(format!("{}\n{e}", tr(lang, "out.print_failed"))),
                }
            }
        }
    }
}

/// Print captured pages (painted at their [`win_page`] size) as pictures, band by band.
fn win_print(ctx: &egui::Context, mut p: shapepilot_winprint::Printer, title: &str, pages: Vec<((f32, f32), Vec<ClippedShape>)>, d: &shapepilot_winprint::Device, fit: bool, mode: ColorMode) -> Result<(), String> {
    p.start(title)?;
    let ppp = ctx.pixels_per_point();
    for (sheet, shapes) in pages {
        let wp = win_page(sheet, d, fit);
        let (w, h) = (((sheet.0 * wp.z).ceil() as usize).max(1), ((sheet.1 * wp.z).ceil() as usize).max(1));
        let (clips, mut plain): (Vec<egui::Rect>, Vec<EShape>) = shapes.into_iter().map(|c| (c.clip_rect, c.shape)).unzip();
        crate::raster::map_shapes(&mut plain, mode);
        let clipped = clips.into_iter().zip(plain).map(|(r, shape)| ClippedShape::new(if r.is_finite() && r.is_positive() { r } else { egui::Rect::EVERYTHING }, shape)).collect();
        let prims = ctx.tessellate(clipped, ppp);
        // The font atlas after the tessellation (it holds every glyph of the page by now).
        let mut atlas = Some(crate::raster::Tex::new(&ctx.fonts(|f| f.image())));
        let mut pictures: HashMap<egui::TextureId, Option<crate::raster::Tex>> = HashMap::new();
        let mut texture = |t: egui::TextureId| -> Option<crate::raster::Tex> {
            if t == egui::TextureId::default() {
                return atlas.take();
            }
            pictures
                .entry(t)
                .or_insert_with(|| {
                    let id = crate::pictures::of_texture(t)?;
                    let bytes = crate::media::get(&id)?;
                    crate::pictures::decode(&bytes, 4096).map(|(img, _)| crate::raster::Tex::new(&img))
                })
                .take()
        };
        let scene = crate::raster::Scene::new(prims, (w, h), wp.turn, &mut texture);
        p.start_page()?;
        let (pw, ph) = (scene.width, scene.height);
        let rows = (8_000_000 / pw.max(1)).clamp(16, 1024);
        let (x, y, dw, dh) = wp.dest;
        let mut y0 = 0;
        while y0 < ph {
            let y1 = (y0 + rows).min(ph);
            let band = scene.band(y0, y1);
            let top = y + (y0 as f64 * f64::from(dh) / ph as f64).round() as i32;
            let bottom = y + (y1 as f64 * f64::from(dh) / ph as f64).round() as i32;
            p.picture(&band, pw as i32, (y1 - y0) as i32, (x, top, dw, (bottom - top).max(1)))?;
            y0 = y1;
        }
        p.end_page()?;
    }
    p.finish()
}

/// Send a PDF to a CUPS printer.
fn lp(printer: &str, paper: &str, copies: u32, title: &str, f: &Path) -> Result<(), String> {
    let out = std::process::Command::new("lp")
        .args(["-d", printer, "-n", &copies.clamp(1, 99).to_string(), "-t", title, "-o", &format!("media={paper}"), "-o", "print-scaling=none"])
        .arg(f)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("lp: {e}"))?;
    if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_string()) }
}

/// Open a file with the program the system uses for it.
fn open_with_system(f: &Path) -> Result<(), String> {
    let r = if cfg!(windows) {
        std::process::Command::new("explorer").arg(f).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(f).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(f).spawn()
    };
    r.map(|_| ()).map_err(|e| e.to_string())
}

pub(crate) fn paper_mm(name: &str) -> (f32, f32) {
    PAPERS.iter().find(|p| p.0 == name).map(|p| (p.1, p.2)).unwrap_or((210.0, 297.0))
}

fn margins_text(m: [f32; 4]) -> String {
    m.iter().map(|v| format!("{v:.1}").replace('.', ",")).collect::<Vec<_>>().join(" / ")
}

fn refresh_margins(d: &mut PrintDlg) {
    d.found = if d.prefs.printer.is_empty() { None } else { printer_margins(&d.prefs.printer, &d.prefs.paper) };
    d.found_for = (d.prefs.printer.clone(), d.prefs.paper.clone());
}

/// The margins in use: the printer's, or the ones set by hand.
pub(crate) fn effective_margins(d: &PrintDlg) -> [f32; 4] {
    match d.found {
        Some(m) if !d.prefs.manual => m,
        _ => d.prefs.margins,
    }
}

fn pages_ui(ui: &mut Ui, lang: crate::Lang, pages: &mut Pages, from: &mut usize, to: &mut usize, n: usize) {
    ui.strong(tr(lang, "out.pages"));
    ui.radio_value(pages, Pages::All, tr(lang, "out.all"));
    ui.radio_value(pages, Pages::Current, tr(lang, "out.current"));
    ui.horizontal(|ui| {
        ui.radio_value(pages, Pages::Range, tr(lang, "out.range"));
        ui.add_enabled(*pages == Pages::Range, egui::DragValue::new(from).range(1..=n.max(1)));
        ui.label("–");
        ui.add_enabled(*pages == Pages::Range, egui::DragValue::new(to).range(1..=n.max(1)));
    });
}

fn color_ui(ui: &mut Ui, lang: crate::Lang, c: &mut ColorMode) {
    ui.horizontal(|ui| {
        ui.label(tr(lang, "out.color"));
        ui.radio_value(c, ColorMode::Color, tr(lang, "out.color_full"));
        ui.radio_value(c, ColorMode::Gray, tr(lang, "out.gray"));
        ui.radio_value(c, ColorMode::Mono, tr(lang, "out.mono"));
    });
}

/// Paper with the printable area (dashed) and the sheet on it, with the scale.
fn preview_ui(ui: &mut Ui, lang: crate::Lang, sheet: (f32, f32), paper: (f32, f32), margins: [f32; 4], fit: bool) {
    let (paper, m) = oriented(sheet, paper, margins);
    let (s, (x, y), inside) = place(sheet, paper, m, fit);
    ui.vertical(|ui| {
        let box_ = 220.0;
        let k = box_ / paper.0.max(paper.1);
        let (rect, _) = ui.allocate_exact_size(vec2(box_, box_), egui::Sense::hover());
        let o = rect.center() - vec2(paper.0 * k / 2.0, paper.1 * k / 2.0);
        let at = |px: f32, py: f32| o + vec2(px * k, py * k);
        let p = ui.painter();
        p.rect_filled(egui::Rect::from_min_max(at(0.0, 0.0), at(paper.0, paper.1)), 0.0, Color32::WHITE);
        p.rect_stroke(egui::Rect::from_min_max(at(0.0, 0.0), at(paper.0, paper.1)), 0.0, egui::Stroke::new(1.0, Color32::from_gray(120)), egui::StrokeKind::Inside);
        let area = [at(m[0], m[1]), at(paper.0 - m[2], m[1]), at(paper.0 - m[2], paper.1 - m[3]), at(m[0], paper.1 - m[3]), at(m[0], m[1])];
        for w in area.windows(2) {
            p.extend(EShape::dashed_line(&[w[0], w[1]], egui::Stroke::new(1.0, Color32::from_gray(150)), 4.0, 3.0));
        }
        let sheet_r = egui::Rect::from_min_max(at(x, y), at(x + sheet.0 * s, y + sheet.1 * s));
        p.rect_filled(sheet_r, 0.0, Color32::from_rgba_unmultiplied(70, 120, 200, 40));
        p.rect_stroke(sheet_r, 0.0, egui::Stroke::new(1.5, crate::widgets::accent()), egui::StrokeKind::Inside);
        ui.label(tr(lang, "out.scale").replace("{}", &format!("{:.0}", s * 100.0)));
        if !inside {
            ui.label(RichText::new(tr(lang, "out.clipped")).small().color(Color32::from_rgb(180, 40, 40)));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ligatures_are_known_at_every_size() {
        egui::Context::default().run_ui(egui::RawInput::default(), |ui| {
            for px in (20..400).map(|k| k as f32 * 0.31) {
                let g = ui.painter().layout_no_wrap("Klassifizierung Definition".into(), egui::FontId::proportional(px), egui::Color32::BLACK);
                let g = &g.rows[0].row.glyphs;
                for k in 1..g.len() {
                    if g[k].advance_width == 0.0 {
                        assert!(super::in_ligature(&g[k], g[k - 1].pos.x + g[k - 1].advance_width), "{px}: {:?}", g[k]);
                    }
                }
            }
        }).textures_delta.clear();
    }

    #[test]
    fn ppd_margins_are_read() {
        let ppd = "*PaperDimension A4/A4: \"595 842\"\n*ImageableArea Letter/Letter: \"18 36 594 756\"\n*ImageableArea A4/A4: \"14.17 28.35 581 828\"\n";
        let m = ppd_margins(ppd, "A4").unwrap_or([0.0; 4]);
        assert!((m[0] - 5.0).abs() < 0.05 && (m[3] - 10.0).abs() < 0.05, "{m:?}");
        assert!(ppd_margins(ppd, "A3").is_none());
        assert!(ppd_margins("", "A4").is_none());
    }

    #[test]
    fn fitting_keeps_everything_printable() {
        let (s, (x, y), inside) = place((420.0, 297.0), (297.0, 210.0), [5.0; 4], true);
        assert!(inside && s < 1.0 && x >= 4.99 && y >= 4.99, "{s} {x} {y}");
        assert!((s - (287.0_f32 / 420.0).min(200.0 / 297.0)).abs() < 1e-4);
        let (s, _, inside) = place((210.0, 297.0), (210.0, 297.0), [5.0; 4], false);
        assert_eq!(s, 1.0);
        assert!(!inside, "1:1 on the same paper loses the margins");
        let (p, m) = oriented((420.0, 297.0), (210.0, 297.0), [3.0, 4.0, 5.0, 6.0]);
        assert_eq!(p, (297.0, 210.0));
        assert_eq!(m, [6.0, 5.0, 6.0, 5.0]);
    }

    #[test]
    fn colours_for_print() {
        let red = Color32::from_rgb(255, 0, 0);
        assert_eq!(map_color(red, ColorMode::Color, false).0, [255, 0, 0]);
        let g = map_color(red, ColorMode::Gray, false).0;
        assert!(g[0] == g[1] && g[1] == g[2]);
        assert_eq!(map_color(red, ColorMode::Mono, false).0, [0, 0, 0]);
        assert_eq!(map_color(Color32::WHITE, ColorMode::Mono, false).0, [255, 255, 255]);
        let mut s = Shape::from_drag(1, crate::shapes::Kind::Rect, (0.0, 0.0), (1.0, 1.0));
        s.style.fill = Some([255, 0, 0]);
        s.style.line = Some([0, 0, 255]);
        let m = styled(&s, ColorMode::Mono);
        assert_eq!((m.style.fill, m.style.line), (Some(crate::style::WHITE), Some(crate::style::BLACK)));
    }

    #[test]
    fn cmap_of_a_small_font() {
        // A format 4 table with one segment 'A'..'C' → 10..12 and the end segment.
        let mut f = Vec::new();
        f.extend(0x0001_0000u32.to_be_bytes());
        f.extend(1u16.to_be_bytes());
        f.extend([0u8; 6]);
        let cmap_off = 12 + 16;
        f.extend(b"cmap");
        f.extend(0u32.to_be_bytes());
        f.extend((cmap_off as u32).to_be_bytes());
        f.extend(0u32.to_be_bytes());
        // cmap header: version, 1 subtable (3,1) at offset 12.
        for v in [0u16, 1, 3, 1] {
            f.extend(v.to_be_bytes());
        }
        f.extend(12u32.to_be_bytes());
        let segs = 2u16;
        for v in [4u16, 0, 0, segs * 2, 0, 0, 0] {
            f.extend(v.to_be_bytes());
        }
        for v in [0x43u16, 0xFFFF, 0, 0x41, 0xFFFF] {
            f.extend(v.to_be_bytes());
        }
        let delta = 10u16.wrapping_sub(0x41);
        for v in [delta, 1, 0, 0] {
            f.extend(v.to_be_bytes());
        }
        let m = read_cmap(&f, 0).unwrap_or_default();
        assert_eq!(m.glyph('A'), Some(10));
        assert_eq!(m.glyph('C'), Some(12));
        assert_eq!(m.glyph('D'), None);
        assert!(read_cmap(b"junk", 0).is_none());
    }

    #[test]
    fn pdf_with_frame_and_formats() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let [t, _] = crate::frames::frame_templates(false);
        a.use_frame(&t);
        let mut r = Shape::from_drag(0, crate::shapes::Kind::Rect, (30.0, 150.0), (110.0, 200.0));
        r.text = "Fett und kursiv ÄÖÜß".into();
        r.style.text.bold = true;
        r.style.text.italic = true;
        r.style.radius = 5.0;
        r.style.fill = Some([200, 230, 255]);
        a.add_shape(r, false);
        let mut e = Shape::from_drag(0, crate::shapes::Kind::Ellipse, (120.0, 150.0), (180.0, 190.0));
        e.style.fill = Some([255, 0, 0]);
        e.style.transparency = 50;
        e.text = "Unterstrichen".into();
        e.style.text.underline = true;
        a.add_shape(e, false);
        let mut l = Shape::line(0, (30.0, 100.0), (180.0, 130.0));
        l.style.dash = crate::style::Dash::DashDot;
        l.style.line_w = 0.5;
        l.style.end.kind = crate::style::EndKind::Filled;
        l.text = "Linie gedreht".into();
        a.add_shape(l, false);
        // add_shape gives new shapes the default format: set the sample's afterwards.
        let styles: Vec<crate::style::Style> = {
            let mut v = Vec::new();
            let mut r = crate::style::Style { radius: 5.0, fill: Some([200, 230, 255]), shadow: Some(crate::style::Shadow::default()), ..Default::default() };
            r.text.bold = true;
            r.text.italic = true;
            r.text.size_pt = 14.0;
            v.push(r);
            let mut e = crate::style::Style { fill: Some([255, 0, 0]), transparency: 50, ..Default::default() };
            e.text.underline = true;
            e.text.strike = true;
            v.push(e);
            let mut l = crate::style::Style { dash: crate::style::Dash::DashDot, line_w: 0.5, line: Some([0, 0, 200]), ..Default::default() };
            l.end.kind = crate::style::EndKind::Filled;
            l.begin.kind = crate::style::EndKind::Dot;
            v.push(l);
            v
        };
        for (s, st) in a.shapes.iter_mut().zip(styles) {
            s.style = st;
        }
        let ctx = egui::Context::default();
        let mut bytes = Vec::new();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let (size, shapes) = a.capture_page(ui.ctx(), 0, ColorMode::Color, 0);
            let defs = ui.ctx().fonts(|f| f.definitions().clone());
            let k = PT_PER_MM / Z;
            let page = OutPage { size_pt: (size.0 * PT_PER_MM, size.1 * PT_PER_MM), xf: Transform::from_scale(k, k), shapes };
            bytes = write_pdf(defs, vec![page], a.metadata(), ColorMode::Color, &[]).unwrap_or_default();
        }).textures_delta.clear();
        assert!(bytes.starts_with(b"%PDF") && bytes.len() > 5000, "{}", bytes.len());
    }

    #[test]
    fn pdf_of_a_drawing() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let mut s = Shape::from_drag(0, crate::shapes::Kind::Rect, (10.0, 10.0), (60.0, 40.0));
        s.text = "Hallo PDF".into();
        s.style.text.italic = true;
        s.style.text.underline = true;
        a.add_shape(s, false);
        a.add_shape(Shape::line(0, (0.0, 0.0), (100.0, 50.0)), false);
        let ctx = egui::Context::default();
        let mut bytes = Vec::new();
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let (size, shapes) = a.capture_page(ui.ctx(), 0, ColorMode::Color, 0);
            assert!(!shapes.is_empty());
            let defs = ui.ctx().fonts(|f| f.definitions().clone());
            let k = PT_PER_MM / Z;
            let page = OutPage { size_pt: (size.0 * PT_PER_MM, size.1 * PT_PER_MM), xf: Transform::from_scale(k, k), shapes };
            bytes = write_pdf(defs, vec![page], a.metadata(), ColorMode::Color, &[]).unwrap_or_default();
        }).textures_delta.clear();
        assert!(bytes.starts_with(b"%PDF"), "{}", bytes.len());
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.trim_end().ends_with("%%EOF") && bytes.len() > 1000, "{}", bytes.len());
    }
}
