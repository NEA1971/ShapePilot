//! Formatted text on screen, in the PDF and in the editor: each paragraph laid out with its own
//! alignment and bullet, the parts with their own font, size, colour, style and raise; text along
//! a shape's outline; hyperlinks as marks for the PDF.

use std::cell::Cell;
use std::sync::Arc;

use egui::epaint::text::{Galley, LayoutJob, TextFormat};
use egui::{Align, Color32, Pos2, Rect, Stroke, pos2, vec2};

use crate::fonts::FontStore;
use crate::rich::{CharFmt, Hyperlink, Rich, Script};
use crate::shapes::{self, Shape};
use crate::style::{HAlign, TextStyle, VAlign};

thread_local! {
    /// Text fields are shaded (in the text editor).
    static SHADE_FIELDS: Cell<bool> = const { Cell::new(false) };
}

/// Run `f` with the text fields shaded grey, as the editor shows them.
pub(crate) fn with_fields_shaded<R>(f: impl FnOnce() -> R) -> R {
    SHADE_FIELDS.with(|c| c.set(true));
    let r = f();
    SHADE_FIELDS.with(|c| c.set(false));
    r
}

/// Colour of text that is a link.
pub(crate) const LINK_BLUE: Color32 = Color32::from_rgb(0, 102, 204);

/// A text laid out: the text itself, the bold strokes painted again a little to the right for
/// fonts without a bold face, the bullets and where the links are (galley coordinates).
pub(crate) struct Laid {
    pub galley: Arc<Galley>,
    pub overlay: Option<Arc<Galley>>,
    pub bullets: Vec<(egui::Vec2, Arc<Galley>)>,
    pub links: Vec<(Rect, Hyperlink)>,
    /// Size of the text at the base format, px.
    pub base_px: f32,
}

/// The egui format of a part with format `f` on `base`, at `mm` px per mm; and whether bold has
/// to be faked.
pub(crate) fn text_format(painter: &egui::Painter, fonts: &FontStore, base: &TextStyle, f: &CharFmt, mm: f32) -> (TextFormat, bool) {
    let t = f.apply(base);
    let small = if f.script() == Script::Normal { 1.0 } else { 0.65 };
    let px = (t.size_mm() as f32 * mm * small).max(0.5);
    let (font, italic, fake_bold) = crate::format::text_font(painter.ctx(), fonts, &t, px);
    let col = if f.link.is_some() { LINK_BLUE } else { crate::format::color(t.color, 255) };
    let deco = Stroke::new((px / small * 0.06).max(1.0), col);
    let mut fmt = TextFormat { font_id: font, color: col, italics: italic, extra_letter_spacing: px * (t.spacing as f32) / 100.0, ..Default::default() };
    if t.underline || f.link.is_some() {
        fmt.underline = deco;
    }
    if t.strike {
        fmt.strikethrough = deco;
    }
    if f.field.is_some() && SHADE_FIELDS.with(Cell::get) {
        fmt.background = Color32::from_gray(222);
    }
    fmt.valign = match f.script() {
        Script::Super => Align::TOP,
        _ => Align::BOTTOM,
    };
    (fmt, fake_bold)
}

/// Lay out `text` with `rich` on base format `base` at `mm` px per mm, wrapped at `wrap` px
/// (infinite: each paragraph on its lines). Rows are placed between 0 and the wrap width (or the
/// widest paragraph) as each paragraph's alignment says.
pub(crate) fn lay_out(painter: &egui::Painter, fonts: &FontStore, base: &TextStyle, text: &str, rich: &Rich, mm: f32, wrap: f32) -> Laid {
    let chars: Vec<char> = text.chars().collect();
    let secs = rich.sections(chars.len());
    let paras = crate::rich::para_ranges(text);
    let base_px = (base.size_mm() as f32 * mm).max(0.5);
    let indent = base_px * 1.2;
    let mut any_fake = false;
    let mut parts: Vec<(Arc<Galley>, Arc<Galley>, bool, HAlign)> = Vec::new();
    let mut job_all = LayoutJob::default();
    for (k, (pa, pb)) in paras.iter().enumerate() {
        let pf = rich.para(k);
        let mut job = LayoutJob::default();
        let mut over = LayoutJob::default();
        for (a, b, f) in &secs {
            let (x, y) = ((*a).max(*pa), (*b).min(*pb));
            if x >= y {
                continue;
            }
            let piece: String = chars.get(x..y).unwrap_or(&[]).iter().collect();
            let (fmt, fake) = text_format(painter, fonts, base, f, mm);
            any_fake |= fake;
            let mut o = fmt.clone();
            if !fake {
                o.color = Color32::TRANSPARENT;
            }
            o.underline = Stroke::NONE;
            o.strikethrough = Stroke::NONE;
            job.append(&piece, 0.0, fmt);
            over.append(&piece, 0.0, o);
        }
        if job.text.is_empty() {
            // An empty paragraph is as high as the text before it.
            let (fmt, _) = text_format(painter, fonts, base, &rich.typing_fmt(*pa), mm);
            job.append("", 0.0, fmt.clone());
            over.append("", 0.0, fmt);
        }
        let w = if wrap.is_finite() { (wrap - if pf.bullet { indent } else { 0.0 }).max(base_px) } else { f32::INFINITY };
        for j in [&mut job, &mut over] {
            j.wrap.max_width = w;
            j.halign = Align::LEFT;
        }
        if k > 0 {
            job_all.append("\n", 0.0, job.sections.first().map(|s| s.format.clone()).unwrap_or_default());
        }
        for s in &job.sections {
            let r = s.byte_range.start.0..s.byte_range.end.0;
            job_all.append(job.text.get(r).unwrap_or(""), 0.0, s.format.clone());
        }
        let g = painter.layout_job(job);
        let o = painter.layout_job(over);
        parts.push((g, o, pf.bullet, pf.halign.unwrap_or(base.halign)));
    }
    let width = if wrap.is_finite() {
        wrap
    } else {
        parts.iter().map(|(g, _, b, _)| g.rows.iter().map(|r| r.row.size.x).fold(0.0, f32::max) + if *b { indent } else { 0.0 }).fold(0.0, f32::max)
    };
    let shift = |g: &Galley, bullet: bool, align: HAlign| -> Galley {
        let mut g = g.clone();
        let room = width - if bullet { indent } else { 0.0 };
        for r in &mut g.rows {
            let rw = r.row.size.x;
            let dx = match align {
                HAlign::Left => 0.0,
                HAlign::Center => ((room - rw) / 2.0).max(0.0),
                HAlign::Right => (room - rw).max(0.0),
            };
            r.pos.x += dx + if bullet { indent } else { 0.0 };
        }
        g
    };
    let ppp = painter.ctx().pixels_per_point();
    let mut main: Vec<Arc<Galley>> = Vec::new();
    let mut overs: Vec<Arc<Galley>> = Vec::new();
    let mut bullets = Vec::new();
    let mut y = 0.0;
    for (g, o, bullet, align) in &parts {
        let gs = shift(g, *bullet, *align);
        if *bullet && let Some(first) = gs.rows.first() {
            let (fmt, _) = text_format(painter, fonts, base, &CharFmt::default(), mm);
            let b = painter.layout_job(LayoutJob::simple_format("•".into(), fmt));
            bullets.push((vec2(first.pos.x - indent, y + first.pos.y), b));
        }
        y += gs.rect.height();
        main.push(Arc::new(gs));
        overs.push(Arc::new(shift(o, *bullet, *align)));
    }
    let job_all = Arc::new(job_all);
    let galley = Arc::new(Galley::concat(job_all.clone(), &main, ppp));
    let overlay = any_fake.then(|| Arc::new(Galley::concat(job_all, &overs, ppp)));
    // Where the links are: the glyphs of each linked part, row by row.
    let mut links: Vec<(Rect, Hyperlink)> = Vec::new();
    if rich.runs.iter().any(|s| s.f.link.is_some()) {
        let mut c = 0;
        for r in &galley.rows {
            for gl in &r.row.glyphs {
                if let Some(l) = secs.iter().find(|(a, b, _)| *a <= c && c < *b).and_then(|(_, _, f)| f.link.clone()) {
                    let q = Rect::from_min_size(pos2(r.pos.x + gl.pos.x, r.pos.y), vec2(gl.advance_width, r.row.size.y));
                    match links.last_mut() {
                        Some((rect, last)) if *last == l && (rect.max.x - q.min.x).abs() < 1.0 && (rect.min.y - q.min.y).abs() < 0.5 => *rect = rect.union(q),
                        _ => links.push((q, l)),
                    }
                }
                c += 1;
            }
            if r.ends_with_newline {
                c += 1;
            }
        }
    }
    Laid { galley, overlay, bullets, links, base_px }
}

thread_local! {
    /// Whether link marks are painted (while a PDF is being made).
    static LINK_MARKS: Cell<bool> = const { Cell::new(false) };
}

/// A link on a part of a page, carried in the painted shapes to the PDF writer.
pub(crate) struct LinkMark {
    pub quad: [Pos2; 4],
    pub link: Hyperlink,
}

/// Paint link marks from now on (true) or no more.
pub(crate) fn set_link_marks(on: bool) {
    LINK_MARKS.with(|c| c.set(on));
}

fn mark(painter: &egui::Painter, quad: [Pos2; 4], link: &Hyperlink) {
    if !LINK_MARKS.with(Cell::get) || link.is_empty() {
        return;
    }
    let rect = Rect::from_points(&quad);
    let cb = egui::epaint::PaintCallback { rect, callback: Arc::new(LinkMark { quad, link: link.clone() }) };
    painter.add(egui::Shape::Callback(cb));
}

/// Marks for the links of a whole shape (its box).
pub(crate) fn mark_shape_links(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2) {
    if !LINK_MARKS.with(Cell::get) || s.rich.links.is_empty() {
        return;
    }
    let (x0, y0, x1, y1) = s.bounds();
    let pts = [to((x0, y1)), to((x1, y1)), to((x1, y0)), to((x0, y0))];
    for l in &s.rich.links {
        mark(painter, pts, l);
    }
}

/// The text of a shape with its formats, in its text block (the whole shape unless moved), or
/// along its outline.
/// Text drawn larger than this many points is laid out smaller and shown enlarged (1.15.5:
/// very high zoom stays quick; the letters get a little soft).
const BIG_TEXT_PX: f32 = 200.0;

pub(crate) fn paint_text(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) {
    let t = &s.style.text;
    let biggest = s.rich.runs.iter().filter_map(|r| r.f.size_pt).map(|v| v * crate::style::MM_PER_PT).fold(t.size_mm(), f64::max) as f32 * zoom;
    let clip = painter.clip_rect();
    // On the screen only (pictures for print and PDF are taken from one layer).
    if biggest > BIG_TEXT_PX && clip.is_positive() && biggest.is_finite() {
        let exp = (biggest / BIG_TEXT_PX).log2().ceil().clamp(1.0, 16.0) as i32;
        let k = 2f32.powi(exp);
        let ctx = painter.ctx();
        let parent = painter.layer_id();
        let layer = egui::LayerId::new(parent.order, egui::Id::new(("sp_big_text", parent.id, exp)));
        ctx.set_transform_layer(layer, egui::emath::TSTransform::from_scaling(k));
        ctx.set_sublayer(parent, layer);
        let small = Rect::from_min_max(pos2(clip.min.x / k, clip.min.y / k), pos2(clip.max.x / k, clip.max.y / k));
        let p2 = egui::Painter::new(ctx.clone(), layer, small);
        let to2 = |p: shapes::P| {
            let q = to(p);
            pos2(q.x / k, q.y / k)
        };
        paint_text_at(&p2, s, &to2, zoom / k, fonts);
        return;
    }
    paint_text_at(painter, s, to, zoom, fonts);
}

fn paint_text_at(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) {
    let t = &s.style.text;
    if (t.size_mm() as f32) * zoom < 2.0 && s.rich.runs.iter().all(|r| r.f.size_pt.is_none_or(|v| v * crate::style::MM_PER_PT * f64::from(zoom) < 2.0)) {
        return;
    }
    if s.rich.path.is_some() {
        paint_along(painter, s, to, zoom, fonts);
        return;
    }
    let Some(pl) = place(painter, s, to, zoom, fonts) else { return };
    let quads = pl.link_quads();
    let (laid, pos, ang) = (pl.laid, pl.pos, pl.ang);
    let r0 = pl.rot;
    let rot = |v: egui::Vec2| r0.call(v);
    let (m, flat, gw, gh) = (pl.m, pl.flat, pl.gw, pl.gh);
    let f = s.text_frame();
    let galley = laid.galley.clone();
    // Background: the whole block, or around the text when the block has no height.
    if let Some(bg) = t.bg
        && !s.text.trim().is_empty()
    {
        let pts: Vec<Pos2> = if flat {
            let r = Rect::from_min_max(pos2(0.0, 0.0), pos2(gw, gh)).expand((m as f32 * zoom).max(1.0));
            [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].iter().map(|q| pos + rot(q.to_vec2())).collect()
        } else {
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, y)| to(f.to_page((x * f.w / 2.0, y * f.h / 2.0)))).collect()
        };
        painter.add(egui::Shape::convex_polygon(pts, crate::format::color(bg, 255), Stroke::NONE));
    }
    for (at, b) in &laid.bullets {
        painter.add(egui::epaint::TextShape::new(pos + rot(*at), b.clone(), Color32::BLACK).with_angle(ang));
    }
    if let Some(o) = &laid.overlay {
        let d = rot(vec2((laid.base_px * 0.045).max(0.6), 0.0));
        painter.add(egui::epaint::TextShape::new(pos + d, o.clone(), Color32::TRANSPARENT).with_angle(ang));
    }
    painter.add(egui::epaint::TextShape::new(pos, galley, crate::format::color(t.color, 255)).with_angle(ang));
    for (q, l) in quads {
        mark(painter, q, &l);
    }
}

/// A shape's text laid out and placed: the galley's top left corner and turn on screen.
struct Placed {
    laid: Laid,
    pos: Pos2,
    ang: f32,
    rot: Rot,
    m: f64,
    flat: bool,
    gw: f32,
    gh: f32,
}

/// Turning by an angle (its sine and cosine).
#[derive(Clone, Copy)]
struct Rot(f32, f32);

impl Rot {
    fn call(&self, v: egui::Vec2) -> egui::Vec2 {
        vec2(v.x * self.1 - v.y * self.0, v.x * self.0 + v.y * self.1)
    }
}

impl Placed {
    /// The links on parts of the text as corners on screen.
    fn link_quads(&self) -> Vec<([Pos2; 4], Hyperlink)> {
        let r = self.rot;
        self.laid.links.iter().map(|(q, l)| ([q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()].map(|p| self.pos + r.call(p.to_vec2())), l.clone())).collect()
    }
}

/// The links on words of a shape's text, with where they are on screen.
pub(crate) fn word_links(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) -> Vec<([Pos2; 4], Hyperlink)> {
    if s.text.is_empty() || !s.rich.runs.iter().any(|r| r.f.link.is_some()) {
        return Vec::new();
    }
    if s.rich.path.is_some() {
        return along_quads(painter, s, to, zoom, fonts).into_iter().filter_map(|(i, q)| s.rich.fmt_at(i).link.map(|l| (q, l))).collect();
    }
    place(painter, s, to, zoom, fonts).map(|p| p.link_quads()).unwrap_or_default()
}

/// Characters `a..b` of a galley as boxes, one for each row they are on.
pub(crate) fn char_boxes(galley: &Galley, a: usize, b: usize) -> Vec<Rect> {
    let mut v: Vec<Rect> = Vec::new();
    let mut c = 0;
    for r in &galley.rows {
        let mut row: Option<Rect> = None;
        for gl in &r.row.glyphs {
            if a <= c && c < b {
                let q = Rect::from_min_size(pos2(r.pos.x + gl.pos.x, r.pos.y), vec2(gl.advance_width, r.row.size.y));
                row = Some(row.map_or(q, |x| x.union(q)));
            }
            c += 1;
        }
        v.extend(row);
        if r.ends_with_newline {
            c += 1;
        }
        if c >= b {
            break;
        }
    }
    v
}

/// Where characters `ranges` of a shape's text are on screen: the range's number and corners.
pub(crate) fn range_quads(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore, ranges: &[(usize, usize)]) -> Vec<(usize, [Pos2; 4])> {
    // Very large text is laid out smaller, as when it is painted.
    let k = (s.style.text.size_mm() as f32 * zoom / BIG_TEXT_PX).max(1.0);
    let small = |p: shapes::P| {
        let q = to(p);
        pos2(q.x / k, q.y / k)
    };
    let mut v = Vec::new();
    if s.rich.path.is_some() {
        for (i, q) in along_quads(painter, s, &small, zoom / k, fonts) {
            if let Some(n) = ranges.iter().position(|(a, b)| *a <= i && i < *b) {
                v.push((n, q));
            }
        }
    } else if let Some(pl) = place(painter, s, &small, zoom / k, fonts) {
        for (n, (a, b)) in ranges.iter().enumerate() {
            for r in char_boxes(&pl.laid.galley, *a, *b) {
                v.push((n, [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|p| pl.pos + pl.rot.call(p.to_vec2()))));
            }
        }
    }
    for (_, q) in &mut v {
        for p in q.iter_mut() {
            *p = pos2(p.x * k, p.y * k);
        }
    }
    v
}

/// Each placed character of text along an outline: its number and its corners on screen.
fn along_quads(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) -> Vec<(usize, [Pos2; 4])> {
    let Some(pt) = s.rich.path else { return Vec::new() };
    let gl = glyphs(painter, s, zoom, fonts);
    let widths: Vec<f64> = gl.iter().map(|g| g.2).collect();
    let ascent = s.style.text.size_mm() * 0.75;
    let at = crate::rich::along(&s.outline(), !s.is_open(), &widths, ascent, &pt);
    let mut v = Vec::new();
    for (i, ((g, _, w), place)) in gl.into_iter().zip(at).enumerate() {
        let Some((p, deg)) = place else { continue };
        let ang = -(deg as f32).to_radians();
        let r = Rot(ang.sin(), ang.cos());
        let base = g.rows.first().and_then(|row| row.row.glyphs.first().map(|q| row.pos.y + q.pos.y)).unwrap_or(g.size().y * 0.8);
        let tl = to(p) + r.call(vec2(-(w as f32) * zoom / 2.0, -base));
        let q = Rect::from_min_size(Pos2::ZERO, vec2((w as f32) * zoom, g.size().y));
        v.push((i, [q.left_top(), q.right_top(), q.right_bottom(), q.left_bottom()].map(|c| tl + r.call(c.to_vec2()))));
    }
    v
}

/// Whether screen point `p` is inside the four corners `q` (in either turning direction).
pub(crate) fn inside_quad(q: &[Pos2; 4], p: Pos2) -> bool {
    let side = |a: Pos2, b: Pos2| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
    let s: Vec<f32> = (0..4).map(|i| side(q[i], q[(i + 1) % 4])).collect();
    s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
}

/// Text at screen point `at` aligned as `align`, turned by `ang` radians (clockwise) about it.
pub(crate) fn text_turned(painter: &egui::Painter, at: Pos2, align: egui::Align2, text: &str, font: egui::FontId, color: Color32, ang: f32) {
    if ang.abs() < 1e-4 {
        painter.text(at, align, text, font, color);
        return;
    }
    let g = painter.layout_no_wrap(text.to_string(), font, color);
    let sz = g.size();
    let off = vec2(-sz.x * align.x().to_factor(), -sz.y * align.y().to_factor());
    let (sn, cs) = ang.sin_cos();
    let r = vec2(off.x * cs - off.y * sn, off.x * sn + off.y * cs);
    painter.add(egui::epaint::TextShape::new(at + r, g, color).with_angle(ang));
}

/// How far the page's x axis is turned on screen at page point `at` (radians, clockwise): 0
/// unless the view is turned (Ansicht drehen).
pub(crate) fn screen_turn(to: &impl Fn(shapes::P) -> Pos2, at: shapes::P) -> f32 {
    let d = to((at.0 + 1.0, at.1)) - to(at);
    if d.x.is_finite() && d.y.is_finite() && d.length_sq() > 0.0 { d.y.atan2(d.x) } else { 0.0 }
}

fn place(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) -> Option<Placed> {
    let t = &s.style.text;
    let f = s.text_frame();
    // A block without height (a line) holds the text on its middle; only a set block wraps.
    let flat = f.h <= 1e-9;
    let own = s.tb.is_some();
    let m = t.margin.min(f.w / 2.0).min(if flat { f64::INFINITY } else { f.h / 2.0 });
    let base_px = t.size_mm() as f32 * zoom;
    let wrap = if (flat && !own) || !t.wrap { f32::INFINITY } else { (((f.w - 2.0 * m) as f32) * zoom).max(base_px) };
    let laid = lay_out(painter, fonts, t, &s.text, &s.rich, zoom, wrap);
    let galley = laid.galley.clone();
    let gw = if wrap.is_finite() { wrap } else { galley.rect.max.x.max(0.0) };
    let centred = flat && !own;
    // Left edge of the block, in px from the anchor.
    let (ax, dx) = match (centred, wrap.is_finite(), t.halign) {
        (true, _, _) => (0.0, -gw / 2.0),
        (false, true, _) | (false, false, HAlign::Left) => (-f.w / 2.0 + m, 0.0),
        (false, false, HAlign::Center) => (0.0, -gw / 2.0),
        (false, false, HAlign::Right) => (f.w / 2.0 - m, -gw),
    };
    let gh = galley.size().y;
    let (ay, off) = match (flat, t.valign) {
        (true, _) | (false, VAlign::Middle) => (0.0, -gh / 2.0),
        (false, VAlign::Top) => (f.h / 2.0 - m, 0.0),
        (false, VAlign::Bottom) => (-f.h / 2.0 + m, -gh),
    };
    let anchor = to(f.to_page((ax, ay)));
    let ang = -(f.angle as f32).to_radians() + screen_turn(to, f.c);
    let rot = Rot(ang.sin(), ang.cos());
    let pos = anchor + rot.call(vec2(dx, off));
    Some(Placed { laid, pos, ang, rot, m, flat, gw, gh })
}

/// Each character of a shape's text alone: its galley, whether bold is faked, and its advance in mm.
fn glyphs(painter: &egui::Painter, s: &Shape, zoom: f32, fonts: &FontStore) -> Vec<(Arc<Galley>, bool, f64)> {
    s.text
        .chars()
        .enumerate()
        .map(|(i, c)| {
            let c = if c == '\n' { ' ' } else { c };
            let (fmt, fake) = text_format(painter, fonts, &s.style.text, &s.rich.fmt_at(i), zoom);
            let g = painter.layout_job(LayoutJob::simple_format(c.to_string(), fmt));
            let sp = s.rich.fmt_at(i).apply(&s.style.text).spacing;
            let w = f64::from(g.size().x / zoom.max(1e-6)) + s.style.text.size_mm() * sp / 100.0;
            (g, fake, w)
        })
        .collect()
}

/// The advances (mm) of the characters of a shape's text and the height of the text above its
/// baseline (mm), for text along its outline.
pub(crate) fn advances(ctx: &egui::Context, s: &Shape, fonts: &FontStore) -> (Vec<f64>, f64) {
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::debug(), Rect::NOTHING);
    let z = 10.0;
    let w = glyphs(&painter, s, z, fonts).into_iter().map(|(_, _, w)| w).collect();
    (w, s.style.text.size_mm() * 0.75)
}

/// Text along the outline of a shape.
fn paint_along(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore) {
    let Some(pt) = s.rich.path else { return };
    let gl = glyphs(painter, s, zoom, fonts);
    let widths: Vec<f64> = gl.iter().map(|g| g.2).collect();
    let ascent = s.style.text.size_mm() * 0.75;
    let at = crate::rich::along(&s.outline(), !s.is_open(), &widths, ascent, &pt);
    for (i, ((g, fake, w), place)) in gl.into_iter().zip(at).enumerate() {
        let Some((p, deg)) = place else { continue };
        let ang = -(deg as f32).to_radians() + screen_turn(to, p);
        let (sn, cs) = ang.sin_cos();
        let rot = |v: egui::Vec2| vec2(v.x * cs - v.y * sn, v.x * sn + v.y * cs);
        let base = g.rows.first().and_then(|r| r.row.glyphs.first().map(|q| r.pos.y + q.pos.y)).unwrap_or(g.size().y * 0.8);
        let tl = to(p) + rot(vec2(-(w as f32) * zoom / 2.0, -base));
        if fake {
            painter.add(egui::epaint::TextShape::new(tl + rot(vec2((g.size().y * 0.04).max(0.6), 0.0)), g.clone(), Color32::BLACK).with_angle(ang));
        }
        if let Some(l) = s.rich.fmt_at(i).link {
            let r = Rect::from_min_size(Pos2::ZERO, g.size());
            mark(painter, [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()].map(|q| tl + rot(q.to_vec2())), &l);
        }
        painter.add(egui::epaint::TextShape::new(tl, g, Color32::BLACK).with_angle(ang));
    }
}

/// The shapes of a page with text along an outline turned into groups of single characters (for
/// the Visio export).
pub(crate) fn letters_for_export(ctx: &egui::Context, shapes: &[Shape], fonts: &FontStore) -> Vec<Shape> {
    shapes
        .iter()
        .map(|s| {
            if s.rich.path.is_some() && !s.text.trim().is_empty() {
                let (w, asc) = advances(ctx, s, fonts);
                crate::rich::path_group(s, &w, asc).unwrap_or_else(|| s.clone())
            } else if s.kind == crate::shapes::Kind::Group && s.leaves().iter().any(|l| l.rich.path.is_some()) {
                let mut g = s.clone();
                g.children = letters_for_export(ctx, &s.children, fonts);
                g
            } else {
                s.clone()
            }
        })
        .collect()
}
