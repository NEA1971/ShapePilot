//! Formatting shapes: drawing them with their fill, line, line ends, corners and text, the
//! Format window (fill, line, text), colour choice (palette, recent, custom colour, eyedropper),
//! the default format for new shapes and Format Painter.

use egui::{Color32, CursorIcon, FontId, Pos2, RichText, Sense, Shape as EShape, Stroke, Ui, pos2, vec2};

use crate::fonts::FontStore;
use crate::shapes::{self, Kind, Shape};
use crate::style::{self, Dash, EndKind, EndSize, GradKind, HAlign, LineCap, Mark, Rgb, Seg, Shadow, Style, VAlign};
use crate::{Lang, ShapeApp, pattern, tr};

/// Most recent colours kept.
const RECENT: usize = 8;
/// Text sizes offered in the list, pt.
pub(crate) const SIZES: [f64; 16] = [6.0, 7.0, 8.0, 9.0, 10.0, 11.0, 12.0, 14.0, 16.0, 18.0, 20.0, 24.0, 28.0, 36.0, 48.0, 72.0];

/// Which colour of a shape is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Fill,
    Line,
    Text,
    /// Background of the text block.
    TextBg,
    /// The end colour of a fill gradient.
    Gradient,
    /// The lines of a fill pattern.
    Pattern,
    /// The shadow colour.
    Shadow,
    /// Colours of the page settings (Einstellungen › Zeichnung): grid, major grid lines,
    /// construction lines.
    Grid,
    GridMajor,
    CLines,
    /// The colour of a layer in the Layer Properties window.
    Layer,
}

impl Target {
    /// The colour of this kind in `s` (`None` = no fill / no line).
    pub fn get(self, s: &Style) -> Option<Rgb> {
        match self {
            Target::Fill => s.fill,
            Target::Line => s.line,
            Target::Text => Some(s.text.color),
            Target::TextBg => s.text.bg,
            Target::Gradient => s.gradient.as_ref().map(style::Gradient::end_color),
            Target::Pattern => s.pattern.as_ref().map(|p| p.color),
            Target::Shadow => s.shadow.as_ref().map(|x| x.color),
            Target::Grid | Target::GridMajor | Target::CLines | Target::Layer => None,
        }
    }

    /// Whether this colours the page settings rather than shapes.
    pub fn is_setting(self) -> bool {
        matches!(self, Target::Grid | Target::GridMajor | Target::CLines)
    }

    /// The colour of a page setting, RGBA.
    pub fn of_page(self, p: &mut crate::page::PageSettings) -> Option<&mut [u8; 4]> {
        match self {
            Target::Grid => Some(&mut p.grid.color),
            Target::GridMajor => Some(&mut p.grid.major_color),
            Target::CLines => Some(&mut p.cline_color),
            _ => None,
        }
    }

    pub fn set(self, s: &mut Style, c: Option<Rgb>) {
        match self {
            Target::Fill => s.fill = c,
            Target::Line => s.line = c,
            Target::Text => {
                if let Some(c) = c {
                    s.text.color = c;
                }
            }
            Target::TextBg => s.text.bg = c,
            Target::Gradient => match c {
                Some(c) => s.gradient.get_or_insert_with(|| style::Gradient::two(s.fill.unwrap_or(style::WHITE), c)).set_end_color(c),
                None => s.gradient = None,
            },
            Target::Pattern => {
                if let (Some(p), Some(c)) = (&mut s.pattern, c) {
                    p.color = c;
                }
            }
            Target::Shadow => {
                if let (Some(sh), Some(c)) = (&mut s.shadow, c) {
                    sh.color = c;
                }
            }
            Target::Grid | Target::GridMajor | Target::CLines | Target::Layer => {}
        }
    }
}

/// The custom colour window.
#[derive(Clone, Debug, PartialEq)]
pub struct ColorDlg {
    pub target: Target,
    pub old: Rgb,
    pub h: f64,
    pub s: f64,
    pub v: f64,
    pub hex: String,
}

impl ColorDlg {
    pub fn new(target: Target, old: Rgb) -> Self {
        let (h, s, v) = style::to_hsv(old);
        ColorDlg { target, old, h, s, v, hex: style::to_hex(old) }
    }

    pub fn rgb(&self) -> Rgb {
        style::from_hsv(self.h, self.s, self.v)
    }

    fn set_rgb(&mut self, c: Rgb) {
        let (h, s, v) = style::to_hsv(c);
        // Keep the hue for greys.
        if s > 1e-9 {
            self.h = h;
        }
        self.s = s;
        self.v = v;
        self.hex = style::to_hex(c);
    }
}

/// The Format window state kept between frames.
#[derive(Clone, Debug, Default)]
pub struct FormatState {
    /// Colour being picked with the eyedropper.
    pub pipette: Option<Target>,
    /// Format Painter: the format taken up and whether it stays on after one use.
    pub painter: Option<(Style, bool)>,
    pub color_dlg: Option<ColorDlg>,
    /// Section to open (0 fill, 1 line, 2 text) on the next frame.
    pub focus: Option<usize>,
    /// Time of the last change (one undo step per second of editing).
    pub last_change: f64,
    pub recent: Vec<Rgb>,
    /// Open (true) or close (false) all sections on the next frame (bar menu).
    pub all: Option<bool>,
    /// The same for the frame being drawn.
    pub all_now: Option<bool>,
    /// Open or close all groups of the object properties on the next frame.
    pub props_all: Option<bool>,
    /// A connection point was picked on the page: open its list and show it there.
    pub conn_show: bool,
    /// The shape name being typed: shape, text so far, the page of a shape that has it already,
    /// and whether the box takes the keyboard with all selected next frame.
    pub name_edit: Option<(u64, String, Option<String>, bool)>,
}

/// A colour for egui.
pub fn color(c: Rgb, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], alpha)
}

/// The value all of `v` share, `None` if they differ (or there are none).
fn common<T: PartialEq>(v: &[&Style], f: impl Fn(&Style) -> T) -> Option<T> {
    let mut it = v.iter().map(|s| f(*s));
    let first = it.next()?;
    it.all(|x| x == first).then_some(first)
}

/// Cut a polyline (closed: back to the start) into dashes of `pattern` (screen lengths: dash,
/// gap, …).
pub fn dashes(pts: &[Pos2], closed: bool, pattern: &[f32]) -> Vec<Vec<Pos2>> {
    let mut path = pts.to_vec();
    if closed && let Some(f) = pts.first() {
        path.push(*f);
    }
    let total: f32 = pattern.iter().sum();
    if pattern.is_empty() || total < 0.5 || path.len() < 2 {
        return vec![path];
    }
    let mut out = Vec::new();
    let mut cur: Vec<Pos2> = Vec::new();
    let (mut k, mut left) = (0usize, pattern[0]);
    let mut on = true;
    if on {
        cur.push(path[0]);
    }
    let mut count = 0usize;
    for w in path.windows(2) {
        let (mut a, b) = (w[0], w[1]);
        let mut seg = a.distance(b);
        while seg > 1e-6 {
            count += 1;
            if count > 200_000 {
                return out;
            }
            let step = left.min(seg);
            let t = step / seg;
            let p = a + (b - a) * t;
            if on {
                cur.push(p);
            }
            seg -= step;
            left -= step;
            a = p;
            if left <= 1e-6 {
                if on && cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
                on = !on;
                k = (k + 1) % pattern.len();
                left = pattern[k].max(0.01);
                if on {
                    cur.push(a);
                }
            }
        }
    }
    if on && cur.len() > 1 {
        out.push(cur);
    }
    out
}

/// A polyline made safe to stroke: points closer than a tiny distance merged, and split where it
/// turns back sharply. The painter joins segments with mitres, which grow without limit at such
/// turns and showed as long spikes (e.g. on imported Visio shapes); the pieces meet with round
/// ends instead. Returns the pieces and whether the result is still one closed outline.
pub(crate) fn stroke_pieces(pts: &[Pos2], closed: bool) -> (Vec<Vec<Pos2>>, bool) {
    let mut p: Vec<Pos2> = Vec::with_capacity(pts.len());
    for q in pts {
        if !(q.x.is_finite() && q.y.is_finite()) {
            continue;
        }
        if p.last().is_none_or(|l: &Pos2| (*l - *q).length() > 0.05) {
            p.push(*q);
        }
    }
    if closed && p.len() > 2 && p.first().zip(p.last()).is_some_and(|(a, b)| (*a - *b).length() <= 0.05) {
        p.pop();
    }
    if p.len() < 2 {
        return (Vec::new(), false);
    }
    // A turn sharper than about 140° gets no mitre.
    let sharp = |a: Pos2, b: Pos2, c: Pos2| {
        let (u, v) = (b - a, c - b);
        let (lu, lv) = (u.length(), v.length());
        lu > 0.0 && lv > 0.0 && u.dot(v) / (lu * lv) < -0.766
    };
    let n = p.len();
    if closed && n > 2 {
        let splits: Vec<usize> = (0..n).filter(|&i| sharp(p[(i + n - 1) % n], p[i], p[(i + 1) % n])).collect();
        let Some(&first) = splits.first() else { return (vec![p], true) };
        // Walk once round, starting and ending at the first sharp corner.
        let ring: Vec<Pos2> = (0..=n).map(|k| p[(first + k) % n]).collect();
        let at: Vec<usize> = splits.iter().map(|s| (s + n - first) % n).chain([n]).collect();
        let mut out = Vec::new();
        let mut start = 0;
        for &e in at.iter().skip(1) {
            if e > start {
                out.push(ring[start..=e].to_vec());
            }
            start = e;
        }
        return (out, false);
    }
    let mut out = Vec::new();
    let mut cur = vec![p[0]];
    for i in 1..n {
        cur.push(p[i]);
        if i + 1 < n && sharp(p[i - 1], p[i], p[i + 1]) {
            out.push(std::mem::replace(&mut cur, vec![p[i]]));
        }
    }
    out.push(cur);
    (out, false)
}

/// How a line is drawn on screen: its pattern (screen lengths) and how dashes and open ends finish.
#[derive(Clone, Debug, Default)]
pub(crate) struct Look {
    pub segs: Vec<Seg>,
    pub cap: LineCap,
    /// Where the page's origin is on screen: straight pieces then take their dashes from their
    /// place on the page, so lines lying on each other have their dashes in the same places.
    pub origin: Option<Pos2>,
}

impl Look {
    pub(crate) fn of(st: &Style, zoom: f32) -> Look {
        let z = f64::from(zoom);
        let segs = st
            .dash
            .segments(st.line_w, st.dash_scale)
            .into_iter()
            .map(|g| match g {
                Seg::Dash(l) => Seg::Dash(l * z),
                Seg::Gap(l) => Seg::Gap((l * z).max(1.0)),
                Seg::Dot => Seg::Dot,
            })
            .collect();
        Look { segs, cap: st.cap, origin: None }
    }

    /// The same, with the dashes anchored on the page whose origin is at `origin` on screen.
    pub(crate) fn on_page(mut self, origin: Pos2) -> Look {
        self.origin = Some(origin);
        self
    }
}

/// Where the dashes (from, to) and the dots of `segs` lie along a path `total` long.
pub(crate) fn pattern_runs(total: f32, segs: &[Seg]) -> (Vec<(f32, f32)>, Vec<f32>) {
    let (mut dashes, mut dots) = (Vec::new(), Vec::new());
    let step: f64 = segs.iter().map(|g| if let Seg::Dash(l) | Seg::Gap(l) = g { *l } else { 0.0 }).sum();
    if segs.is_empty() || step < 0.5 || !total.is_finite() {
        dashes.push((0.0, total));
        return (dashes, dots);
    }
    let mut at = 0.0f32;
    let mut n = 0usize;
    'walk: loop {
        for g in segs {
            n += 1;
            if at > total || n > 200_000 {
                break 'walk;
            }
            match g {
                Seg::Dash(l) => {
                    let b = (at + *l as f32).min(total);
                    dashes.push((at, b));
                    at += *l as f32;
                }
                Seg::Dot => dots.push(at),
                Seg::Gap(l) => at += *l as f32,
            }
        }
    }
    (dashes, dots)
}

/// [`pattern_runs`] for a piece whose pattern is already `phase` long under way at its start.
pub(crate) fn pattern_runs_at(total: f32, segs: &[Seg], phase: f32) -> (Vec<(f32, f32)>, Vec<f32>) {
    let step: f64 = segs.iter().map(|g| if let Seg::Dash(l) | Seg::Gap(l) = g { *l } else { 0.0 }).sum();
    if !(phase.is_finite() && phase > 0.0) || step < 0.5 {
        return pattern_runs(total, segs);
    }
    let shift = phase.rem_euclid(step as f32);
    let (dashes, dots) = pattern_runs(total + shift, segs);
    let dashes = dashes.into_iter().filter_map(|(a, b)| (b > shift).then(|| ((a - shift).max(0.0), (b - shift).min(total)))).filter(|(a, b)| b >= a).collect();
    let dots = dots.into_iter().filter(|d| *d >= shift && *d - shift <= total).map(|d| d - shift).collect();
    (dashes, dots)
}

/// The pattern's length (screen) of `look`.
fn period(look: &Look) -> f32 {
    look.segs.iter().map(|g| if let Seg::Dash(l) | Seg::Gap(l) = g { *l as f32 } else { 0.0 }).sum()
}

/// A straight piece from `a` to `b` taken in the page's own direction (left to right, else bottom
/// to top on screen) and how far the pattern is under way at its start (from the page origin).
fn anchored(a: Pos2, b: Pos2, origin: Pos2) -> (Pos2, Pos2, f32) {
    let v = b - a;
    let flip = v.x < -1e-4 || (v.x.abs() <= 1e-4 && v.y > 0.0);
    let (a, b) = if flip { (b, a) } else { (a, b) };
    let u = (b - a).normalized();
    (a, b, (a - origin).dot(u))
}

/// Lengths along a polyline from its start, one per point.
fn lengths(pts: &[Pos2]) -> Vec<f32> {
    let mut out = Vec::with_capacity(pts.len());
    let mut d = 0.0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            d += pts[i - 1].distance(*p);
        }
        out.push(d);
    }
    out
}

/// The point at length `d` along the polyline, and the direction there.
fn point_at(pts: &[Pos2], cum: &[f32], d: f32) -> (Pos2, egui::Vec2) {
    let i = cum.partition_point(|c| *c < d).clamp(1, pts.len().saturating_sub(1).max(1));
    let (a, b) = (pts[i - 1], pts.get(i).copied().unwrap_or(pts[i - 1]));
    let len = cum.get(i).copied().unwrap_or(0.0) - cum[i - 1];
    let t = if len > 1e-6 { ((d - cum[i - 1]) / len).clamp(0.0, 1.0) } else { 0.0 };
    (a + (b - a) * t, (b - a).normalized())
}

/// The part of the polyline from length `a` to `b`.
fn sub_path(pts: &[Pos2], cum: &[f32], a: f32, b: f32) -> Vec<Pos2> {
    let mut out = vec![point_at(pts, cum, a).0];
    for (p, c) in pts.iter().zip(cum) {
        if *c > a && *c < b {
            out.push(*p);
        }
    }
    out.push(point_at(pts, cum, b).0);
    out
}

/// Stroke a polyline with a line style; `ends`: give the begin/end of an open line its line end
/// shape (not where an arrow sits).
fn stroke_path(painter: &egui::Painter, pts: Vec<Pos2>, closed: bool, stroke: Stroke, look: &Look, ends: [bool; 2]) {
    let (pieces, still_closed) = stroke_pieces(&pts, closed);
    if pieces.len() > 1 || (closed && !still_closed) {
        // Round the corners where the pieces meet (solid lines; dashes carry their own ends).
        if look.segs.is_empty() {
            for piece in &pieces {
                if let Some(q) = piece.first() {
                    painter.circle_filled(*q, stroke.width / 2.0, stroke.color);
                }
            }
        }
        let n = pieces.len();
        for (i, piece) in pieces.into_iter().enumerate() {
            stroke_path_plain(painter, piece, false, stroke, look, [ends[0] && i == 0, ends[1] && i + 1 == n]);
        }
        return;
    }
    if let Some(piece) = pieces.into_iter().next() {
        stroke_path_plain(painter, piece, still_closed, stroke, look, if still_closed { [false; 2] } else { ends });
    }
}

/// The end shape of a dash or line end at `p` going on in direction `dir` (outwards).
fn cap_at(painter: &egui::Painter, p: Pos2, dir: egui::Vec2, stroke: Stroke, cap: LineCap) {
    let r = stroke.width / 2.0;
    match cap {
        // "Eckig" lengthens the line itself (see the callers).
        LineCap::Flat | LineCap::Square => {
            let _ = dir;
        }
        LineCap::Round => {
            painter.circle_filled(p, r, stroke.color);
        }
    }
}

fn stroke_path_plain(painter: &egui::Painter, pts: Vec<Pos2>, closed: bool, stroke: Stroke, look: &Look, ends: [bool; 2]) {
    if pts.len() < 2 {
        return;
    }
    if look.segs.is_empty() {
        let mut pts = pts;
        let (first, second) = (pts[0], pts[1]);
        let n = pts.len();
        let (last, before) = (pts[n - 1], pts[n - 2]);
        // "Eckig": the line itself goes on by half its width (no seam at the end).
        if look.cap == LineCap::Square {
            let r = stroke.width / 2.0;
            if ends[0] {
                pts[0] = first + (first - second).normalized() * r;
            }
            if ends[1] {
                pts[n - 1] = last + (last - before).normalized() * r;
            }
        }
        painter.add(if closed { EShape::closed_line(pts, stroke) } else { EShape::line(pts, stroke) });
        if ends[0] {
            cap_at(painter, first, (first - second).normalized(), stroke, look.cap);
        }
        if ends[1] {
            cap_at(painter, last, (last - before).normalized(), stroke, look.cap);
        }
        return;
    }
    let mut path = pts;
    if closed && let Some(f) = path.first().copied() {
        path.push(f);
    }
    // Straight pieces each at least one pattern long: dashes from their place on the page.
    if let Some(origin) = look.origin {
        let per = period(look);
        if per > 0.5 && path.len() <= 256 && path.windows(2).all(|w| w[0].distance(w[1]) >= per) {
            for w in path.windows(2) {
                let (a, b, phase) = anchored(w[0], w[1], origin);
                let piece = vec![a, b];
                let cum = lengths(&piece);
                let total = cum.last().copied().unwrap_or(0.0);
                let (dashes, dots) = pattern_runs_at(total, &look.segs, phase);
                draw_runs(painter, &piece, &cum, &dashes, &dots, stroke, look);
            }
            return;
        }
    }
    let cum = lengths(&path);
    let total = cum.last().copied().unwrap_or(0.0);
    let (dashes, dots) = pattern_runs(total, &look.segs);
    draw_runs(painter, &path, &cum, &dashes, &dots, stroke, look);
}

/// Draw the dashes and dots found along `path`.
fn draw_runs(painter: &egui::Painter, path: &[Pos2], cum: &[f32], dashes: &[(f32, f32)], dots: &[f32], stroke: Stroke, look: &Look) {
    let path = path.to_vec();
    let cum = cum.to_vec();
    for &(a, b) in dashes {
        let (pa, da) = point_at(&path, &cum, a);
        let (pb, db) = point_at(&path, &cum, b);
        if b - a > 0.05 || look.cap == LineCap::Square {
            let mut d = sub_path(&path, &cum, a, b);
            // "Eckig": the dash itself is half a width longer at both ends.
            if look.cap == LineCap::Square {
                let r = stroke.width / 2.0;
                let n = d.len();
                d[0] = pa - da * r;
                d[n - 1] = pb + db * r;
            }
            if d.len() == 2 {
                painter.line_segment([d[0], d[1]], stroke);
            } else {
                painter.add(EShape::line(d, stroke));
            }
        }
        // Every dash gets the line end shape, also at the ends of an open line.
        cap_at(painter, pa, -da, stroke, look.cap);
        cap_at(painter, pb, db, stroke, look.cap);
    }
    for &d in dots {
        painter.circle_filled(point_at(&path, &cum, d).0, (stroke.width / 2.0).max(0.6), stroke.color);
    }
}

/// A Sprungverbinder: its two short pieces, each with its own line ends and its text at the outer
/// end (the way between is not drawn).
fn paint_hop(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore, look: &Look, w_px: f32) {
    let st = &s.style;
    let Some(pieces) = crate::glue::hop_pieces(s) else { return };
    for (a, b, h) in pieces {
        if let Some(c) = st.line {
            let col = color(c, 255);
            let mut pts = [a, b];
            for (end, at, next) in [(h.begin, 0, 1), (h.end, 1, 0)] {
                let (tip, from) = (pts[at], [a, b][next]);
                let Some((mark, cut)) = end.mark(st.line_w, tip, from) else { continue };
                let len = (from.0 - tip.0).hypot(from.1 - tip.1);
                if len > 1e-9 {
                    let f = (cut / len).min(0.45);
                    pts[at] = (tip.0 + (from.0 - tip.0) * f, tip.1 + (from.1 - tip.1) * f);
                }
                paint_mark(painter, &mark, to, col, Stroke::new(w_px, col), zoom);
            }
            let ends = [h.begin.kind == EndKind::None, h.end.kind == EndKind::None];
            stroke_path(painter, pts.iter().map(|p| to(*p)).collect(), false, Stroke::new(w_px, col), look, ends);
        }
        // The text just beyond the outer end, on the side the piece points to.
        let text = h.text.trim();
        let px = (st.text.size_pt * style::MM_PER_PT) as f32 * zoom;
        if text.is_empty() || !px.is_finite() || px < 2.0 {
            continue;
        }
        let (sa, sb) = (to(a), to(b));
        let u = (sb - sa).normalized();
        if !(u.x.is_finite() && u.y.is_finite()) {
            continue;
        }
        let gap = 1.5 * zoom;
        let align = if u.x.abs() >= u.y.abs() {
            if u.x > 0.0 { egui::Align2::LEFT_CENTER } else { egui::Align2::RIGHT_CENTER }
        } else if u.y > 0.0 {
            egui::Align2::CENTER_TOP
        } else {
            egui::Align2::CENTER_BOTTOM
        };
        let family = fonts.family(painter.ctx(), &st.text.font, st.text.bold, st.text.italic).unwrap_or(egui::FontFamily::Proportional);
        painter.text(sb + u * gap, align, text, FontId::new(px.min(2000.0), family), color(st.text.color, 255));
    }
}

/// The shadow of `s` (all members for a group): its outline moved by the offset in the shadow
/// colour, filled where the shape is filled.
fn paint_shadow(painter: &egui::Painter, s: &Shape, sh: &Shadow, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, exact: bool) {
    let moved = |p: shapes::P| to((p.0 + sh.dx, p.1 + sh.dy));
    let col = color(sh.color, sh.alpha());
    let leaves = if s.kind == Kind::Group { s.leaves() } else { vec![s.clone()] };
    for m in &leaves {
        let st = &m.style;
        let w_px = (st.line_w as f32 * zoom).max(1.0);
        let look = Look::of(st, zoom).on_page(moved((0.0, 0.0)));
        if let Some(pieces) = crate::glue::hop_pieces(m) {
            if st.line.is_some() {
                for (a, b, _) in pieces {
                    stroke_path(painter, vec![moved(a), moved(b)], false, Stroke::new(w_px, col), &look, [true; 2]);
                }
            }
            continue;
        }
        let pts: Vec<Pos2> = m.outline().into_iter().map(moved).collect();
        if m.is_open() {
            if st.line.is_some() {
                stroke_path(painter, pts, false, Stroke::new(w_px, col), &look, [st.begin.kind == EndKind::None, st.end.kind == EndKind::None]);
            }
            continue;
        }
        if st.filled() || m.image.is_some() {
            fill_polygon(painter, &pts, col, exact);
        }
        if st.line.is_some() {
            stroke_path(painter, pts, true, Stroke::new(w_px, col), &look, [false; 2]);
        }
    }
}

/// Paint one shape with its format (the text unless it is being edited). `exact` paints concave
/// fills as one path (for PDF) instead of triangles.
pub(crate) fn paint_shape(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore, editing: bool) {
    paint_shape_as(painter, s, to, zoom, fonts, editing, false);
}

pub(crate) fn paint_shape_as(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore, editing: bool, exact: bool) {
    paint_shape_jumping(painter, s, to, zoom, fonts, editing, exact, None);
}

/// The jumps of a connector where it crosses other lines, and how they look.
#[derive(Clone, Copy)]
pub(crate) struct Jumps<'a> {
    pub list: &'a [crate::route::Jump],
    pub routing: &'a crate::route::Routing,
}

/// [`paint_shape_as`] for a connector with jumps.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_shape_jumping(painter: &egui::Painter, s: &Shape, to: &impl Fn(shapes::P) -> Pos2, zoom: f32, fonts: &FontStore, editing: bool, exact: bool, jumps: Option<Jumps<'_>>) {
    // Hidden by its formula.
    if s.hidden {
        return;
    }
    // An interface: the line, over it the boxes with its number.
    let boxes = crate::iface::tags(s);
    if !boxes.is_empty() {
        let mut line = crate::iface::bare(s);
        if editing {
            // Its place for the editor, without the text.
            line.text = s.text.clone();
        }
        paint_shape_jumping(painter, &line, to, zoom, fonts, editing, exact, jumps);
        for b in &boxes {
            paint_shape_jumping(painter, b, to, zoom, fonts, false, exact, None);
        }
        return;
    }
    // A frame outside a page (stencil picture, preview): its two frame lines.
    if let Some(t) = &s.frame {
        let o = (s.pin.0 - s.w / 2.0, s.pin.1 - s.h / 2.0);
        let size = (s.w as f32, s.h as f32);
        let ink = Color32::from_gray(30);
        for (r, w) in [(t.outer_rect(size), 0.25f32), (t.frame_rect(size), t.line_mm)] {
            let Some((x0, y0, x1, y1)) = r else { continue };
            let p = |x: f32, y: f32| to((o.0 + f64::from(x), o.1 + f64::from(y)));
            let pts = vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)];
            painter.add(egui::Shape::closed_line(pts, egui::Stroke::new((w * zoom).max(1.0), ink)));
        }
        return;
    }
    // An EMF/WMF picture: what it shows instead of the grey placeholder.
    if let Some((parts, _)) = crate::emfview::picture_shapes(s) {
        for p in &parts {
            paint_shape_jumping(painter, p, to, zoom, fonts, false, exact, None);
        }
        return;
    }
    let st = &s.style;
    let w_px = (st.line_w as f32 * zoom).max(1.0);
    let look = Look::of(st, zoom).on_page(to((0.0, 0.0)));
    if let Some(sh) = &st.shadow {
        paint_shadow(painter, s, sh, to, zoom, exact);
    }
    match s.kind {
        Kind::Group => {
            for m in s.leaves() {
                paint_shape_as(painter, &m, to, zoom, fonts, false, exact);
            }
        }
        _ if s.link.as_ref().is_some_and(|l| l.hop.is_some()) => paint_hop(painter, s, to, zoom, fonts, &look, w_px),
        _ if s.is_open() => {
            if let Some(c) = st.line {
                let col = color(c, 255);
                let mut pts = s.outline();
                let n = pts.len();
                if n >= 2 {
                    for (end, at, next) in [(st.begin, 0, 1), (st.end, n - 1, n - 2)] {
                        let (tip, from) = (pts[at], pts[next]);
                        let Some((mark, cut)) = end.mark(st.line_w, tip, from) else { continue };
                        let len = (from.0 - tip.0).hypot(from.1 - tip.1);
                        if len > 1e-9 {
                            let f = (cut / len).min(0.45);
                            pts[at] = (tip.0 + (from.0 - tip.0) * f, tip.1 + (from.1 - tip.1) * f);
                        }
                        paint_mark(painter, &mark, to, col, Stroke::new(w_px, col), zoom);
                    }
                    let ends = [st.begin.kind == EndKind::None, st.end.kind == EndKind::None];
                    match jumps.filter(|j| !j.list.is_empty() && j.routing.jump != crate::route::JumpStyle::None) {
                        Some(j) => {
                            let arc = j.routing.jump == crate::route::JumpStyle::Arc;
                            let pieces = crate::route::with_jumps(&pts, j.list, j.routing.jump_mm() / 2.0, arc);
                            let n = pieces.len();
                            for (k, piece) in pieces.into_iter().enumerate() {
                                // Broken-off ends get the line's own cap.
                                let e = [if k == 0 { ends[0] } else { true }, if k + 1 == n { ends[1] } else { true }];
                                stroke_path(painter, piece.into_iter().map(to).collect(), false, Stroke::new(w_px, col), &look, e);
                            }
                        }
                        None => stroke_path(painter, pts.into_iter().map(to).collect(), false, Stroke::new(w_px, col), &look, ends),
                    }
                }
            }
        }
        _ => {
            let outline = s.outline();
            let pts: Vec<Pos2> = outline.iter().map(|p| to(*p)).collect();
            let holes = s.hole_paths();
            if !holes.is_empty() {
                // With holes: filled as one outline with cuts to the holes, the rings drawn apart.
                if let Some(c) = st.fill {
                    let one: Vec<Pos2> = crate::ops::bridged(&outline, &holes).into_iter().map(to).collect();
                    fill_polygon(painter, &one, color(c, st.fill_alpha()), exact);
                }
                fill_pattern(painter, s, &outline, &holes, to, zoom, exact);
                if let Some(c) = st.line {
                    stroke_path(painter, pts.clone(), true, Stroke::new(w_px, color(c, 255)), &look, [false; 2]);
                    for h in &holes {
                        stroke_path(painter, h.iter().map(|p| to(*p)).collect(), true, Stroke::new(w_px, color(c, 255)), &look, [false; 2]);
                    }
                }
            } else if let Some(pic) = &s.image {
                paint_picture(painter, s, pic, to, exact);
            } else {
                if let Some(c) = st.fill
                    && (st.gradient.is_none() || !gradient_fill(painter, s, &outline, to, if exact { GRADIENT_STEP_EXACT } else { GRADIENT_STEP }))
                {
                    fill_polygon(painter, &pts, color(c, st.fill_alpha()), exact);
                }
                fill_pattern(painter, s, &outline, &[], to, zoom, exact);
            }
            if holes.is_empty()
                && let Some(c) = st.line
            {
                stroke_path(painter, pts, true, Stroke::new(w_px, color(c, 255)), &look, [false; 2]);
            }
        }
    }
    if !s.text.is_empty() && !editing {
        crate::richtext::paint_text(painter, s, to, zoom, fonts);
    }
    crate::richtext::mark_shape_links(painter, s, to);
}

/// Closer than this on the screen (pixels) a pattern is a tint.
const PATTERN_MIN: f32 = 2.5;

/// The pattern of a shape over its fill: lines and dots cut off at the outline and the holes. On the
/// screen a tint of its colour when they would lie too close to tell apart.
fn fill_pattern(painter: &egui::Painter, s: &Shape, outline: &[shapes::P], holes: &[Vec<shapes::P>], to: &impl Fn(shapes::P) -> Pos2, zoom: f32, exact: bool) {
    let Some(p) = &s.style.pattern else { return };
    let alpha = s.style.fill_alpha();
    let near = p.families().iter().map(|f| if f.dashes.iter().any(|d| *d > 0.0) || f.dashes.is_empty() { f.delta.1.abs() } else { f.delta.0.hypot(f.delta.1) }).fold(f64::INFINITY, f64::min) as f32 * p.spacing as f32 * zoom;
    let pieces = (exact || near >= PATTERN_MIN)
        .then(|| {
            let rings: Vec<Vec<shapes::P>> = std::iter::once(outline).chain(holes.iter().map(Vec::as_slice)).map(|r| r.iter().map(|q| s.to_local(*q)).collect()).collect();
            // On the screen only what can be seen: its corners in the shape's box.
            let view = (!exact).then(|| seen(painter.clip_rect().expand(4.0), s, to)).flatten();
            p.pieces(&rings, view, if exact { 200_000 } else { 30_000 })
        })
        .flatten();
    let Some(pieces) = pieces else {
        let tint = color(p.color, (f64::from(alpha) * p.cover()).round() as u8);
        let one: Vec<Pos2> = if holes.is_empty() { outline.iter().map(|q| to(*q)).collect() } else { crate::ops::bridged(outline, holes).into_iter().map(to).collect() };
        fill_polygon(painter, &one, tint, exact);
        return;
    };
    let w = p.weight() as f32 * zoom;
    draw_pieces(painter, &pieces, w, color(p.color, alpha), exact, &|q| to(s.to_page(q)));
}

fn draw_pieces(painter: &egui::Painter, pieces: &[pattern::Piece], w: f32, col: Color32, exact: bool, to: &impl Fn(shapes::P) -> Pos2) {
    let stroke = Stroke::new(if exact { w } else { w.max(1.0) }, col);
    for x in pieces {
        match x {
            pattern::Piece::Line(a, b) => {
                painter.line_segment([to(*a), to(*b)], stroke);
            }
            pattern::Piece::Dot(a) => {
                painter.circle_filled(to(*a), if exact { w / 2.0 } else { (w / 2.0).max(0.8) }, col);
            }
        }
    }
}

/// The screen area `r` in the box of `s`, from its middle: left, bottom, right, top.
fn seen(r: egui::Rect, s: &Shape, to: &impl Fn(shapes::P) -> Pos2) -> Option<[f64; 4]> {
    // `to` is a plain scale, turn and shift: three points tell it.
    let at = |q: shapes::P| to(s.to_page(q));
    let (o, x, y) = (at((0.0, 0.0)), at((10.0, 0.0)), at((0.0, 10.0)));
    let (u, v) = ((x - o) / 10.0, (y - o) / 10.0);
    let det = f64::from(u.x) * f64::from(v.y) - f64::from(u.y) * f64::from(v.x);
    if !det.is_finite() || det.abs() < 1e-12 || !r.is_finite() {
        return None;
    }
    let mut b = [f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY];
    for c in [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()] {
        let d = c - o;
        let l = ((f64::from(d.x) * f64::from(v.y) - f64::from(d.y) * f64::from(v.x)) / det, (f64::from(u.x) * f64::from(d.y) - f64::from(u.y) * f64::from(d.x)) / det);
        b = [b[0].min(l.0), b[1].min(l.1), b[2].max(l.0), b[3].max(l.1)];
    }
    Some(b)
}

/// A small picture of a pattern (black on white), clickable.
fn pattern_swatch(ui: &mut Ui, size: egui::Vec2, p: &pattern::Pattern) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(r) {
        let painter = ui.painter_at(r);
        painter.rect_filled(r, 0.0, Color32::WHITE);
        // As large as on paper at about 100 %.
        let z = 3.6f32;
        let (w, h) = (f64::from(size.x / z) / 2.0, f64::from(size.y / z) / 2.0);
        let ring = vec![(-w, -h), (w, -h), (w, h), (-w, h)];
        let o = r.center();
        if let Some(v) = p.pieces(&[ring], None, 2000) {
            draw_pieces(&painter, &v, p.weight() as f32 * z, color(p.color, 255), false, &|q: shapes::P| pos2(o.x + q.0 as f32 * z, o.y - q.1 as f32 * z));
        }
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, ui.visuals().weak_text_color()), egui::StrokeKind::Inside);
    }
    resp
}

/// Whether a polygon is convex (either turning direction).
pub fn convex(pts: &[Pos2]) -> bool {
    let n = pts.len();
    if n < 4 {
        return true;
    }
    let mut sign = 0.0f32;
    for i in 0..n {
        let (a, b, c) = (pts[i], pts[(i + 1) % n], pts[(i + 2) % n]);
        let z = (b - a).x * (c - b).y - (b - a).y * (c - b).x;
        if z.abs() > 1e-6 {
            if sign != 0.0 && z.signum() != sign {
                return false;
            }
            sign = z.signum();
        }
    }
    true
}

/// Triangles of a simple polygon (ear clipping); `None` if it cannot be cut (e.g. it crosses itself).
pub fn triangulate(pts: &[Pos2]) -> Option<Vec<[usize; 3]>> {
    let n = pts.len();
    if n < 3 {
        return None;
    }
    let area: f32 = (0..n).map(|i| pts[i].x * pts[(i + 1) % n].y - pts[(i + 1) % n].x * pts[i].y).sum();
    let ccw = area > 0.0;
    let cross = |a: Pos2, b: Pos2, c: Pos2| (b - a).x * (c - a).y - (b - a).y * (c - a).x;
    let mut idx: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = 0;
    while idx.len() > 3 {
        guard += 1;
        if guard > n * n + 10 {
            return None;
        }
        let m = idx.len();
        let mut cut = None;
        for k in 0..m {
            let (i0, i1, i2) = (idx[(k + m - 1) % m], idx[k], idx[(k + 1) % m]);
            let (a, b, c) = (pts[i0], pts[i1], pts[i2]);
            let z = cross(a, b, c);
            if (z > 0.0) != ccw || z.abs() < 1e-9 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == i0 || j == i1 || j == i2 {
                    return false;
                }
                let p = pts[j];
                // Points repeated by the cuts to holes sit on a corner: not inside.
                if [a, b, c].iter().any(|q| (*q - p).length_sq() < 1e-8) {
                    return false;
                }
                let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
                if ccw { d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0 } else { d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0 }
            });
            if !inside {
                cut = Some((k, [i0, i1, i2]));
                break;
            }
        }
        let (k, t) = cut?;
        out.push(t);
        idx.remove(k);
    }
    out.push([idx[0], idx[1], idx[2]]);
    Some(out)
}

/// Triangles of a closed outline (filled even-odd, so an outline crossing itself fills like in
/// Visio): their corners and the corner numbers of each triangle; `None` if it cannot be cut.
pub fn tessellate(pts: &[shapes::P]) -> Option<(Vec<shapes::P>, Vec<[u32; 3]>)> {
    use lyon_tessellation::geometry_builder::{BuffersBuilder, VertexBuffers};
    use lyon_tessellation::math::point;
    use lyon_tessellation::path::Path;
    use lyon_tessellation::{FillOptions, FillTessellator, FillVertex};
    let first = *pts.first()?;
    if pts.len() < 3 || pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
        return None;
    }
    // Relative to the first point, so f32 keeps the precision far from the origin.
    let at = |p: shapes::P| point((p.0 - first.0) as f32, (p.1 - first.1) as f32);
    let mut path = Path::builder();
    path.begin(at(first));
    for p in &pts[1..] {
        path.line_to(at(*p));
    }
    path.end(true);
    let mut buffers: VertexBuffers<shapes::P, u32> = VertexBuffers::new();
    let done = FillTessellator::new().tessellate_path(
        &path.build(),
        &FillOptions::even_odd().with_tolerance(0.01),
        &mut BuffersBuilder::new(&mut buffers, |v: FillVertex<'_>| {
            let q = v.position();
            (f64::from(q.x) + first.0, f64::from(q.y) + first.1)
        }),
    );
    if done.is_err() || buffers.indices.len() < 3 {
        return None;
    }
    let tris = buffers.indices.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
    Some((buffers.vertices, tris))
}

/// Screen size of the small triangles a gradient is drawn with, px.
const GRADIENT_STEP: f32 = 6.0;
/// The same for PDF (capture units, 3 mm): the PDF viewer blends the colours itself.
const GRADIENT_STEP_EXACT: f32 = 30.0;
/// Most triangles of one gradient fill.
const GRADIENT_MAX_TRIANGLES: usize = 40_000;

/// Fill `s` (outline `outline` on the page) with its gradient: the outline cut into triangles,
/// those cut until they are small on the screen, each corner in the gradient's colour there.
/// False if the outline cannot be cut (the plain fill is drawn instead).
fn gradient_fill(painter: &egui::Painter, s: &Shape, outline: &[shapes::P], to: &impl Fn(shapes::P) -> Pos2, step: f32) -> bool {
    let Some((pts, tris)) = tessellate(outline) else { return false };
    let shade = |p: shapes::P| -> Color32 {
        let (c, o) = s.style.fill_at(s.to_local(p), s.w, s.h).unwrap_or((style::WHITE, 0.0));
        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], (o * 255.0).round().clamp(0.0, 255.0) as u8)
    };
    let start: Vec<[shapes::P; 3]> = tris
        .iter()
        .filter_map(|t| {
            let corner = |i: u32| pts.get(i as usize).copied();
            Some([corner(t[0])?, corner(t[1])?, corner(t[2])?])
        })
        .collect();
    let mut mesh = egui::epaint::Mesh::default();
    // A straight gradient is cut along its colours: between two of them each triangle blends
    // exactly, however large it is.
    let straight = s.style.gradient.as_ref().filter(|g| g.kind == style::GradKind::Linear && (g.balance - 0.5).abs() < 1e-9 && g.stops.windows(2).all(|w| w[1].pos - w[0].pos > 1e-6));
    let tris = match straight {
        Some(g) => g.stops.iter().fold(start, |v, stop| cut_at(v, &|p| g.t_at(s.to_local(p), s.w, s.h) - stop.pos)),
        None => refine(start, &|a, b| to(a).distance(to(b)), step, GRADIENT_MAX_TRIANGLES),
    };
    for t in tris {
        let base = mesh.vertices.len() as u32;
        for p in t {
            mesh.colored_vertex(to(p), shade(p));
        }
        mesh.add_triangle(base, base + 1, base + 2);
    }
    painter.add(EShape::mesh(mesh));
    true
}

/// Cut triangles along the line where `f` (straight across the plane) is 0.
fn cut_at(tris: Vec<[shapes::P; 3]>, f: &dyn Fn(shapes::P) -> f64) -> Vec<[shapes::P; 3]> {
    let mut out = Vec::with_capacity(tris.len());
    for t in tris {
        let v = t.map(f);
        // The corner that lies alone on its side.
        let alone = (0..3).find(|&k| {
            let (a, b, c) = (v[k], v[(k + 1) % 3], v[(k + 2) % 3]);
            (a > 1e-9 && b < -1e-9 && c < -1e-9) || (a < -1e-9 && b > 1e-9 && c > 1e-9)
        });
        let between = |i: usize, j: usize| {
            let k = v[i] / (v[i] - v[j]);
            (t[i].0 + (t[j].0 - t[i].0) * k, t[i].1 + (t[j].1 - t[i].1) * k)
        };
        if let Some(k) = alone {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let (p, q) = (between(k, i), between(k, j));
            out.extend([[t[k], p, q], [p, t[i], t[j]], [p, t[j], q]]);
        } else if let Some(k) = (0..3).find(|&k| v[k].abs() <= 1e-9 && v[(k + 1) % 3] * v[(k + 2) % 3] < -1e-18) {
            // The line runs through a corner.
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            let p = between(i, j);
            out.extend([[t[k], t[i], p], [t[k], p, t[j]]]);
        } else {
            out.push(t);
        }
    }
    out
}

/// The picture of a shape in its box, less what is cropped away, with the shape's transparency;
/// while it is being read (or if it cannot be) a grey area. For PDF (`exact`) the mesh carries a
/// key that leads the PDF writer to the original file.
fn paint_picture(painter: &egui::Painter, s: &Shape, pic: &crate::media::Picture, to: &impl Fn(shapes::P) -> Pos2, exact: bool) {
    let c = s.corners();
    let v = pic.visible();
    if crate::media::format_of(&pic.id) == "spv" {
        paint_vector(painter, s, pic, to, exact);
        return;
    }
    let (u0, u1, t0, t1) = (v[0] as f32, v[2] as f32, (1.0 - v[3]) as f32, (1.0 - v[1]) as f32);
    // Corners bottom left, bottom right, top right, top left; texture y runs down from the top.
    let uv = [pos2(u0, t1), pos2(u1, t1), pos2(u1, t0), pos2(u0, t0)];
    let alpha = s.style.fill_alpha();
    let tex = if exact { Some(crate::pictures::pdf_key(&pic.id)) } else { crate::pictures::texture(painter.ctx(), &pic.id) };
    let corners: Vec<Pos2> = c.iter().map(|p| to(*p)).collect();
    match tex {
        Some(t) => {
            let mut m = egui::epaint::Mesh::with_texture(t);
            for (p, q) in corners.iter().zip(uv) {
                m.vertices.push(egui::epaint::Vertex { pos: *p, uv: q, color: Color32::from_white_alpha(alpha) });
            }
            m.add_triangle(0, 1, 2);
            m.add_triangle(0, 2, 3);
            painter.add(EShape::mesh(m));
        }
        None => {
            let grey = Color32::from_rgba_unmultiplied(225, 225, 225, alpha);
            painter.add(EShape::convex_polygon(corners.clone(), grey, Stroke::NONE));
            if crate::pictures::failed(&pic.id) {
                let st = Stroke::new(1.0, Color32::from_gray(150));
                painter.line_segment([corners[0], corners[2]], st);
                painter.line_segment([corners[1], corners[3]], st);
            }
        }
    }
}

/// A picture of lines and areas (a CAD drawing, 1.22.2): drawn as such, so it is sharp at any size
/// and goes to paper and PDF as lines.
fn paint_vector(painter: &egui::Painter, s: &Shape, pic: &crate::media::Picture, to: &impl Fn(shapes::P) -> Pos2, exact: bool) {
    let corners = s.corners();
    let [a, b, _, d] = corners.map(to);
    let Some(p) = crate::pictures::vector(&pic.id, pic.visible()) else {
        painter.add(EShape::convex_polygon(corners.iter().map(|p| to(*p)).collect(), Color32::from_gray(225), Stroke::NONE));
        return;
    };
    let (ex, ey) = (b - a, d - a);
    // Line widths grow with the picture, as in the drawing it came from.
    let k = ex.length() / (p.w as f32).max(1e-6);
    paint_vec(painter, &p.pieces, a, [ex, ey], k, f32::from(s.style.fill_alpha()) / 255.0, exact);
}

/// Pieces of a picture of lines and areas from `a` along `ex` and `ey` (per unit of their points),
/// their widths times `k`, with opacity `own`.
pub(crate) fn paint_vec(painter: &egui::Painter, pieces: &[cadcraft_shapes::vecpic::Piece], a: Pos2, [ex, ey]: [egui::Vec2; 2], k: f32, own: f32, exact: bool) {
    let at = |q: &[f32; 2]| a + ex * q[0] + ey * q[1];
    // Page view and print paint with an empty clip: nothing is out of sight there.
    let clip = Some(painter.clip_rect()).filter(|c| c.is_positive()).map(|c| c.expand(4.0));
    let col = |p: &cadcraft_shapes::vecpic::Piece| Color32::from_rgba_unmultiplied(p.color[0], p.color[1], p.color[2], (f32::from(p.alpha) * own) as u8);
    let mut areas = egui::epaint::Mesh::default();
    for q in pieces {
        match q.width {
            None => {
                let c = col(q);
                for t in q.pts.chunks_exact(3) {
                    let n = areas.vertices.len() as u32;
                    for x in t {
                        areas.colored_vertex(at(x), c);
                    }
                    areas.add_triangle(n, n + 1, n + 2);
                }
            }
            Some(w) => {
                let w = if exact { w * k } else { (w * k).max(0.6) };
                let mut pts: Vec<Pos2> = Vec::with_capacity(q.pts.len());
                let mut r = egui::Rect::NOTHING;
                for x in &q.pts {
                    let x = at(x);
                    r.extend_with(x);
                    // On screen points closer than a third of a pixel say nothing.
                    if exact || pts.last().is_none_or(|l| l.distance_sq(x) > 0.1) {
                        pts.push(x);
                    }
                }
                if !exact && clip.is_some_and(|c| !r.expand(w).intersects(c)) {
                    continue;
                }
                if pts.len() < 2 {
                    pts.extend(q.pts.last().map(&at));
                }
                if !areas.is_empty() {
                    painter.add(EShape::mesh(std::mem::take(&mut areas)));
                }
                painter.add(EShape::line(pts, Stroke::new(w, col(q))));
            }
        }
    }
    if !areas.is_empty() {
        painter.add(EShape::mesh(areas));
    }
}

/// A small arrow pointing the way a linear gradient runs (`angle` clockwise from left to right
/// on the screen); an empty box when it is not known.
fn arrow_icon(ui: &mut Ui, angle: Option<f64>) {
    let (rect, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
    let Some(a) = angle else { return };
    let col = ui.visuals().text_color();
    let d = vec2(a.to_radians().cos() as f32, a.to_radians().sin() as f32);
    let c = rect.center();
    let (tail, tip) = (c - d * 5.5, c + d * 5.5);
    let stroke = Stroke::new(1.5, col);
    ui.painter().line_segment([tail, tip], stroke);
    let side = vec2(-d.y, d.x);
    ui.painter().line_segment([tip, tip - d * 4.0 + side * 3.5], stroke);
    ui.painter().line_segment([tip, tip - d * 4.0 - side * 3.5], stroke);
}

/// A triangle waiting to be cut, by the length of its longest side.
struct Piece(f32, [shapes::P; 3]);

impl PartialEq for Piece {
    fn eq(&self, o: &Self) -> bool {
        self.0.total_cmp(&o.0).is_eq()
    }
}
impl Eq for Piece {}
impl PartialOrd for Piece {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Piece {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&o.0)
    }
}

/// Cut triangles until no side is longer than `step` (measured with `len`, on the screen), at
/// most `max` triangles: always the triangle with the longest side is halved across that side,
/// so a limit makes the whole area evenly coarser instead of leaving parts uncut.
pub(crate) fn refine(tris: Vec<[shapes::P; 3]>, len: &dyn Fn(shapes::P, shapes::P) -> f32, step: f32, max: usize) -> Vec<[shapes::P; 3]> {
    // The longest side of a triangle: its length and the corner opposite it.
    let longest = |t: &[shapes::P; 3]| -> (f32, usize) {
        let sides = [len(t[1], t[2]), len(t[2], t[0]), len(t[0], t[1])];
        let mut k = 0;
        for i in 1..3 {
            if sides[i] > sides[k] {
                k = i;
            }
        }
        (if sides[k].is_finite() { sides[k] } else { 0.0 }, k)
    };
    let mut heap: std::collections::BinaryHeap<Piece> = tris.into_iter().map(|t| Piece(longest(&t).0, t)).collect();
    while heap.len() < max {
        let Some(Piece(l, t)) = heap.pop() else { break };
        if l <= step {
            heap.push(Piece(l, t));
            break;
        }
        // Halve across the longest side, from the corner opposite it.
        let k = longest(&t).1;
        let (o, a, b) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        for n in [[o, a, m], [o, m, b]] {
            heap.push(Piece(longest(&n).0, n));
        }
    }
    heap.into_iter().map(|p| p.1).collect()
}

/// Fill a polygon: convex ones directly, others as triangles (or, `exact`, as one path for PDF).
fn fill_polygon(painter: &egui::Painter, pts: &[Pos2], fill: Color32, exact: bool) {
    if convex(pts) || exact {
        painter.add(EShape::convex_polygon(pts.to_vec(), fill, Stroke::NONE));
        return;
    }
    let screen: Vec<shapes::P> = pts.iter().map(|p| (f64::from(p.x), f64::from(p.y))).collect();
    if let Some((corners, tris)) = tessellate(&screen) {
        let mut mesh = egui::epaint::Mesh::default();
        for p in corners {
            mesh.colored_vertex(pos2(p.0 as f32, p.1 as f32), fill);
        }
        for t in tris {
            mesh.add_triangle(t[0], t[1], t[2]);
        }
        painter.add(EShape::mesh(mesh));
        return;
    }
    match triangulate(pts) {
        Some(tris) => {
            let mut mesh = egui::epaint::Mesh::default();
            for p in pts {
                mesh.colored_vertex(*p, fill);
            }
            for t in tris {
                mesh.add_triangle(t[0] as u32, t[1] as u32, t[2] as u32);
            }
            painter.add(EShape::mesh(mesh));
        }
        None => {
            painter.add(EShape::convex_polygon(pts.to_vec(), fill, Stroke::NONE));
        }
    }
}

fn paint_mark(painter: &egui::Painter, m: &Mark, to: &impl Fn(shapes::P) -> Pos2, col: Color32, stroke: Stroke, zoom: f32) {
    match m {
        Mark::Open(p) => {
            painter.add(EShape::line(p.iter().map(|q| to(*q)).collect(), stroke));
        }
        Mark::Filled(p) => {
            painter.add(EShape::convex_polygon(p.iter().map(|q| to(*q)).collect(), col, Stroke::new(1.0, col)));
        }
        Mark::Dot(c, r) => {
            painter.circle_filled(to(*c), (*r as f32 * zoom).max(1.5), col);
        }
        Mark::Bar(a, b) => {
            painter.line_segment([to(*a), to(*b)], stroke);
        }
    }
}

/// The font for a shape's text at `px` screen size, and whether italic and bold have to be faked.
pub(crate) fn text_font(ctx: &egui::Context, fonts: &FontStore, t: &style::TextStyle, px: f32) -> (FontId, bool, bool) {
    match fonts.family(ctx, &t.font, t.bold, t.italic) {
        Some(fam) => (FontId::new(px, fam), t.italic && !fonts.has(&t.font, t.bold, true), t.bold && !fonts.has(&t.font, true, t.italic) && !fonts.has(&t.font, true, false)),
        None => (FontId::proportional(px), t.italic, t.bold),
    }
}

/// A colour swatch: filled, crossed out for no colour, a question mark for mixed values.
pub(crate) fn swatch(ui: &mut Ui, size: egui::Vec2, c: Option<Option<Rgb>>, selected: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    match c {
        Some(Some(c)) => {
            p.rect_filled(rect, 2.0, color(c, 255));
        }
        Some(None) => {
            p.rect_filled(rect, 2.0, Color32::WHITE);
            p.line_segment([rect.left_bottom(), rect.right_top()], Stroke::new(1.5, Color32::from_rgb(200, 40, 40)));
        }
        None => {
            p.rect_filled(rect, 2.0, Color32::from_gray(235));
            p.text(rect.center(), egui::Align2::CENTER_CENTER, "?", FontId::proportional(11.0), Color32::from_gray(90));
        }
    }
    let edge = if selected || resp.hovered() { Stroke::new(2.0, crate::widgets::accent()) } else { Stroke::new(1.0, Color32::from_gray(120)) };
    p.rect_stroke(rect, 2.0, edge, egui::StrokeKind::Inside);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    resp
}

fn dash_text(d: Dash) -> &'static str {
    match d {
        Dash::Solid => "fmt.dash.solid",
        Dash::DashedShort => "fmt.dash.short",
        Dash::Dashed => "fmt.dash.dashed",
        Dash::DashedLong => "fmt.dash.long",
        Dash::Dotted => "fmt.dash.dotted",
        Dash::DottedWide => "fmt.dash.dotted_wide",
        Dash::DashDot => "fmt.dash.dashdot",
        Dash::DashDotDot => "fmt.dash.dashdotdot",
        Dash::DashDashDot => "fmt.dash.dashdashdot",
        Dash::LongShort => "fmt.dash.longshort",
    }
}

fn cap_text(c: LineCap) -> &'static str {
    match c {
        LineCap::Round => "fmt.cap.round",
        LineCap::Flat => "fmt.cap.flat",
        LineCap::Square => "fmt.cap.square",
    }
}

/// A short sample of line kind `d` (in the list of line kinds).
fn dash_preview(ui: &mut Ui, d: Dash) {
    let (rect, _) = ui.allocate_exact_size(vec2(64.0, 12.0), Sense::hover());
    let st = Style { dash: d, line_w: 0.5, ..Style::default() };
    let col = ui.visuals().text_color();
    let y = rect.center().y;
    stroke_path(ui.painter(), vec![pos2(rect.left() + 2.0, y), pos2(rect.right() - 2.0, y)], false, Stroke::new(2.0, col), &Look::of(&st, 4.0), [true; 2]);
}

pub(crate) fn end_text(k: EndKind) -> &'static str {
    match k {
        EndKind::None => "fmt.end.none",
        EndKind::Open => "fmt.end.open",
        EndKind::Filled => "fmt.end.filled",
        EndKind::Dot => "fmt.end.dot",
        EndKind::Bar => "fmt.end.bar",
    }
}

pub(crate) fn size_text(k: EndSize) -> &'static str {
    match k {
        EndSize::Small => "fmt.size.small",
        EndSize::Medium => "fmt.size.medium",
        EndSize::Large => "fmt.size.large",
    }
}

fn mm(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches(['.', ',']);
    format!("{} mm", s.replace('.', ","))
}

/// A number field that is empty while the selected shapes differ.
fn num<'a>(v: &'a mut f64, mixed: bool, suffix: &str, speed: f64, range: std::ops::RangeInclusive<f64>) -> egui::DragValue<'a> {
    let d = egui::DragValue::new(v).speed(speed).range(range).max_decimals(2).suffix(suffix.to_string());
    if mixed { d.custom_formatter(|_, _| String::new()) } else { d }
}

type Change = Box<dyn Fn(&mut Style)>;

impl ShapeApp {
    /// Shapes formatted in the Format window: the selected ones.
    fn fmt_shapes(&self) -> Vec<&Shape> {
        self.shapes.iter().filter(|s| self.sel.contains(&s.id)).collect()
    }

    /// Change the format of the selected shapes (one undo step per second of editing).
    pub(crate) fn apply_format(&mut self, now: f64, f: &dyn Fn(&mut Style)) {
        // While a text is edited, the change goes to the selected characters (the Format window
        // keeps the keyboard).
        let keep = self.tui.refocus;
        if self.edit_restyle(f) {
            self.tui.refocus = keep;
            return;
        }
        if self.sel.is_empty() {
            return;
        }
        if now - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = now;
        for s in &mut self.shapes {
            if self.sel.contains(&s.id) {
                s.restyle(f);
            }
        }
    }

    /// Put `c` first in the recent colours.
    pub(crate) fn add_recent(&mut self, c: Rgb) {
        self.fmt.recent.retain(|x| *x != c);
        self.fmt.recent.insert(0, c);
        self.fmt.recent.truncate(RECENT);
    }

    /// Show the Format window at section `i` (0 fill, 1 line, 2 text).
    pub(crate) fn open_format(&mut self, i: usize) {
        self.bars.reveal(crate::sidebar::Content::Format);
        self.fmt.focus = Some(i);
    }

    /// Format Painter: take up the format of the selected shape; `keep` stays on until Esc.
    pub(crate) fn start_painter(&mut self, keep: bool) {
        if let Some((st, _)) = &self.fmt.painter
            && keep
        {
            self.fmt.painter = Some((st.clone(), true));
            self.set_status(self.t("fmt.painter_hint"));
            return;
        }
        if self.fmt.painter.is_some() {
            self.fmt.painter = None;
            return;
        }
        let taken = self.sel.first().and_then(|id| self.shapes.iter().find(|s| s.id == *id)).map(|s| s.style.clone());
        match taken {
            Some(st) => {
                self.fmt.painter = Some((st, keep));
                self.fmt.pipette = None;
                self.set_status(self.t("fmt.painter_hint"));
            }
            None => self.set_status(self.t("fmt.painter_none")),
        }
    }

    /// Eyedropper and Format Painter on the drawing; true if one of them took the click.
    pub(crate) fn format_tools_input(&mut self, ui: &Ui, resp: &egui::Response, hit: Option<u64>) -> bool {
        if self.fmt.pipette.is_none() && self.fmt.painter.is_none() {
            return false;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(if self.fmt.pipette.is_some() { CursorIcon::Crosshair } else { CursorIcon::Copy });
        }
        if !resp.clicked() {
            return resp.dragged() || resp.drag_started();
        }
        let now = ui.input(|i| i.time);
        if let Some(t) = self.fmt.pipette.take() {
            let taken = hit.and_then(|id| self.shapes.iter().find(|s| s.id == id)).map(|s| t.get(&s.style));
            if let Some(c) = taken {
                self.apply_format(now, &|st: &mut Style| t.set(st, c));
                self.fmt.last_change = f64::NEG_INFINITY;
                if let Some(c) = c {
                    self.add_recent(c);
                }
            }
            return true;
        }
        if let Some((st, keep)) = self.fmt.painter.clone() {
            if let Some(id) = hit {
                self.remember();
                if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                    s.restyle(&|x| *x = st.clone());
                }
            }
            if !keep {
                self.fmt.painter = None;
            }
        }
        true
    }

    /// A colour menu for the selected shapes (context menu, ribbon): no colour, palette, recent,
    /// more (Objekteigenschaften at the matching section).
    pub(crate) fn color_menu(&mut self, ui: &mut Ui, target: Target) {
        let lang = self.lang;
        let cur = self.selected_shape().map(|s| target.get(&s.leaves().first().map_or_else(|| s.style.clone(), |l| l.style.clone())));
        let recent = self.fmt.recent.clone();
        let mut pick: Option<Option<Rgb>> = None;
        let mut more = false;
        ui.set_min_width(214.0);
        if target != Target::Text && ui.button(tr(lang, "fmt.none")).clicked() {
            pick = Some(None);
        }
        for (r, row) in style::PALETTE.chunks(10).enumerate() {
            if r == 1 || r == 7 {
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for c in row {
                    if swatch(ui, vec2(18.0, 18.0), Some(Some(*c)), cur == Some(Some(*c))).on_hover_text(style::to_hex(*c)).clicked() {
                        pick = Some(Some(*c));
                    }
                }
            });
        }
        if !recent.is_empty() {
            ui.label(RichText::new(tr(lang, "fmt.recent")).small().weak());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for c in &recent {
                    if swatch(ui, vec2(18.0, 18.0), Some(Some(*c)), false).on_hover_text(style::to_hex(*c)).clicked() {
                        pick = Some(Some(*c));
                    }
                }
            });
        }
        ui.separator();
        if ui.button(tr(lang, "ctx.more")).clicked() {
            more = true;
        }
        if let Some(c) = pick {
            if let Some(c) = c {
                self.add_recent(c);
            }
            self.restyle_selected(&|st: &mut Style| target.set(st, c));
            ui.close();
        }
        if more {
            self.open_format(match target {
                Target::Fill | Target::Gradient | Target::Pattern => 0,
                Target::Line => 1,
                Target::Text | Target::TextBg => 2,
                Target::Shadow => 3,
                Target::Grid | Target::GridMajor | Target::CLines | Target::Layer => 0,
            });
            ui.close();
        }
    }

    /// A colour button with its menu: no colour, palette, recent, custom colour, eyedropper.
    /// Rows of the fill section for a pattern: kind, colour of its lines, spacing, angle.
    fn pattern_rows(&mut self, ui: &mut Ui, st: &[&Style], ch: &mut Vec<Change>) {
        let lang = self.lang;
        let english = lang == Lang::En;
        let now = common(st, |s| s.pattern.clone().map(|p| (p.kind.clone(), p.title(english))));
        ui.label(tr(lang, "fmt.pattern"));
        let shown = match &now {
            Some(Some((_, t))) => t.as_str(),
            Some(None) => tr(lang, "fmt.pat_none"),
            None => "–",
        };
        egui::ComboBox::from_id_salt("fmt_pattern").width(170.0).height(420.0).selected_text(shown).show_ui(ui, |ui| {
            let mut pick: Option<Option<&'static str>> = None;
            if ui.selectable_label(now == Some(None), tr(lang, "fmt.pat_none")).clicked() {
                pick = Some(None);
            }
            for technical in [false, true] {
                ui.add_space(4.0);
                ui.label(RichText::new(tr(lang, if technical { "fmt.pat_tech" } else { "fmt.pat_plain" })).small().weak());
                for d in pattern::DEFS.iter().filter(|d| d.technical() == technical) {
                    ui.horizontal(|ui| {
                        let on = matches!(&now, Some(Some((k, _))) if k == d.id);
                        let a = pattern_swatch(ui, vec2(52.0, 20.0), &pattern::Pattern::new(d.id)).clicked();
                        let b = ui.selectable_label(on, if english { d.en } else { d.de }).clicked();
                        if a || b {
                            pick = Some(Some(d.id));
                        }
                    });
                }
            }
            if let Some(k) = pick {
                ch.push(Box::new(move |s: &mut Style| s.set_pattern(k)));
                ui.close();
            }
        });
        ui.end_row();
        if !matches!(now, Some(Some(_))) && !(now.is_none() && st.iter().all(|s| s.pattern.is_some())) {
            return;
        }
        ui.label(tr(lang, "fmt.pat_color"));
        if let Some(Some(c)) = self.color_button(ui, Target::Pattern, common(st, |s| s.pattern.as_ref().map(|p| p.color)), false) {
            ch.push(Box::new(move |s: &mut Style| Target::Pattern.set(s, Some(c))));
        }
        ui.end_row();
        let first = st.iter().find_map(|s| s.pattern.clone()).unwrap_or_default();
        ui.label(tr(lang, "fmt.pat_spacing"));
        let mut v = first.spacing;
        if ui.add(egui::DragValue::new(&mut v).range(0.1..=1000.0).speed(0.05).max_decimals(2).suffix(" mm")).on_hover_text(tr(lang, "fmt.pat_spacing_hint")).changed() {
            ch.push(Box::new(move |s: &mut Style| {
                if let Some(p) = &mut s.pattern {
                    p.spacing = v;
                }
            }));
        }
        ui.end_row();
        ui.label(tr(lang, "fmt.pat_angle"));
        let mut a = first.angle;
        if ui.add(egui::DragValue::new(&mut a).range(-360.0..=360.0).speed(1.0).max_decimals(1).suffix("°")).on_hover_text(tr(lang, "fmt.pat_angle_hint")).changed() {
            ch.push(Box::new(move |s: &mut Style| {
                if let Some(p) = &mut s.pattern {
                    p.angle = a.rem_euclid(360.0);
                }
            }));
        }
        ui.end_row();
    }

    /// Rows of the fill section for a colour gradient: kind, end colour, direction or origin.
    fn gradient_rows(&mut self, ui: &mut Ui, st: &[&Style], ch: &mut Vec<Change>) {
        let lang = self.lang;
        let kind = common(st, |s| s.gradient.as_ref().map(|g| g.kind));
        ui.label(tr(lang, "fmt.gradient"));
        let kinds = [(None, "fmt.grad_none"), (Some(GradKind::Linear), "fmt.grad_linear"), (Some(GradKind::Radial), "fmt.grad_radial"), (Some(GradKind::Rect), "fmt.grad_rect")];
        let shown = match kind {
            Some(k) => kinds.iter().find(|(x, _)| *x == k).map_or("", |(_, id)| tr(lang, id)),
            None => "–",
        };
        egui::ComboBox::from_id_salt("fmt_grad_kind").selected_text(shown).show_ui(ui, |ui| {
            for (k, id) in kinds {
                if ui.selectable_label(kind == Some(k), tr(lang, id)).clicked() {
                    ch.push(Box::new(move |s: &mut Style| match k {
                        None => s.gradient = None,
                        Some(k) => {
                            let g = s.gradient.get_or_insert_with(|| style::Gradient::two(s.fill.unwrap_or(style::WHITE), style::from_hsv(210.0, 0.75, 0.8)));
                            g.kind = k;
                            s.pattern = None;
                        }
                    }));
                }
            }
        });
        ui.end_row();
        let Some(Some(k)) = kind else { return };
        ui.label(tr(lang, "fmt.grad_color2"));
        if let Some(Some(c)) = self.color_button(ui, Target::Gradient, common(st, |s| s.gradient.as_ref().map(style::Gradient::end_color)), false) {
            ch.push(Box::new(move |s: &mut Style| {
                if let Some(g) = &mut s.gradient {
                    g.set_end_color(c);
                }
            }));
        }
        ui.end_row();
        if k == GradKind::Linear {
            ui.label(tr(lang, "fmt.grad_dir"));
            let angle = common(st, |s| s.gradient.as_ref().map(|g| (g.angle * 1000.0).round() as i64)).flatten().map(|a| a as f64 / 1000.0);
            let dirs = [(0.0, "fmt.grad_lr"), (45.0, "fmt.grad_tl"), (90.0, "fmt.grad_tb"), (135.0, "fmt.grad_tr"), (180.0, "fmt.grad_rl"), (225.0, "fmt.grad_br"), (270.0, "fmt.grad_bt"), (315.0, "fmt.grad_bl")];
            let shown = match angle {
                Some(a) => dirs.iter().find(|(d, _)| (d - a).abs() < 0.01).map_or_else(|| format!("{a:.0}°"), |(_, id)| tr(lang, id).to_string()),
                None => "–".to_string(),
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                arrow_icon(ui, angle);
                egui::ComboBox::from_id_salt("fmt_grad_dir").selected_text(shown).show_ui(ui, |ui| {
                    for (d, id) in dirs {
                        let picked = ui
                            .horizontal(|ui| {
                                arrow_icon(ui, Some(d));
                                ui.selectable_label(angle.is_some_and(|a| (a - d).abs() < 0.01), tr(lang, id)).clicked()
                            })
                            .inner;
                        if picked {
                            ch.push(Box::new(move |s: &mut Style| {
                                if let Some(g) = &mut s.gradient {
                                    g.angle = d;
                                }
                            }));
                        }
                    }
                });
            });
        } else {
            ui.label(tr(lang, "fmt.grad_from"));
            let origin = common(st, |s| s.gradient.as_ref().map(|g| ((g.origin.0 * 100.0).round() as i64, (g.origin.1 * 100.0).round() as i64))).flatten();
            let spots = [((50, 50), "fmt.grad_center"), ((0, 100), "fmt.grad_c_tl"), ((50, 100), "fmt.grad_c_t"), ((100, 100), "fmt.grad_c_tr"), ((0, 0), "fmt.grad_c_bl"), ((50, 0), "fmt.grad_c_b"), ((100, 0), "fmt.grad_c_br")];
            let shown = match origin {
                Some(o) => spots.iter().find(|(x, _)| *x == o).map_or("…", |(_, id)| tr(lang, id)),
                None => "–",
            };
            egui::ComboBox::from_id_salt("fmt_grad_from").selected_text(shown).show_ui(ui, |ui| {
                for (o, id) in spots {
                    if ui.selectable_label(origin == Some(o), tr(lang, id)).clicked() {
                        ch.push(Box::new(move |s: &mut Style| {
                            if let Some(g) = &mut s.gradient {
                                g.origin = (o.0 as f64 / 100.0, o.1 as f64 / 100.0);
                            }
                        }));
                    }
                }
            });
        }
        ui.end_row();
        // Where the colours mix half and half: towards "Farbe 2" the first colour reaches further.
        ui.label(tr(lang, "fmt.grad_mix"));
        let mix = common(st, |s| s.gradient.as_ref().map(|g| (g.balance * 100.0).round() as i32)).flatten();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(lang, "fmt.color")).small());
            let mut b = mix.unwrap_or(50).clamp(5, 95);
            if ui.add(egui::Slider::new(&mut b, 5..=95).suffix(" %")).on_hover_text(tr(lang, "fmt.grad_mix_tip")).changed() {
                ch.push(Box::new(move |s: &mut Style| {
                    if let Some(g) = &mut s.gradient {
                        g.balance = f64::from(b) / 100.0;
                    }
                }));
            }
            ui.label(RichText::new(tr(lang, "fmt.grad_color2")).small());
        });
        ui.end_row();
        // More colour stops (from Visio) are kept; only the first and the last are set here.
        let stops = st.iter().filter_map(|s| s.gradient.as_ref()).map(|g| g.stops.len()).max().unwrap_or(0);
        if stops > 2 {
            ui.label("");
            ui.label(RichText::new(tr(lang, "fmt.grad_stops").replace("{n}", &stops.to_string())).small().weak());
            ui.end_row();
        }
    }

    fn color_button(&mut self, ui: &mut Ui, target: Target, cur: Option<Option<Rgb>>, allow_none: bool) -> Option<Option<Rgb>> {
        let lang = self.lang;
        let resp = swatch(ui, vec2(46.0, 18.0), cur, false).on_hover_text(cur.flatten().map(style::to_hex).unwrap_or_default());
        let recent = self.fmt.recent.clone();
        let mut pick = None;
        let mut custom = false;
        let mut pipette = false;
        egui::Popup::menu(&resp).id(ui.id().with(("fmt_color", target as u8))).show(|ui| {
            ui.set_min_width(214.0);
            if allow_none && ui.button(tr(lang, "fmt.none")).clicked() {
                pick = Some(None);
                ui.close();
            }
            for (r, row) in style::PALETTE.chunks(10).enumerate() {
                if r == 1 || r == 7 {
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for c in row {
                        if swatch(ui, vec2(18.0, 18.0), Some(Some(*c)), cur == Some(Some(*c))).on_hover_text(style::to_hex(*c)).clicked() {
                            pick = Some(Some(*c));
                            ui.close();
                        }
                    }
                });
            }
            if !recent.is_empty() {
                ui.label(RichText::new(tr(lang, "fmt.recent")).small().weak());
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    for c in &recent {
                        if swatch(ui, vec2(18.0, 18.0), Some(Some(*c)), false).on_hover_text(style::to_hex(*c)).clicked() {
                            pick = Some(Some(*c));
                            ui.close();
                        }
                    }
                });
            }
            ui.separator();
            if ui.button(tr(lang, "fmt.custom")).clicked() {
                custom = true;
                ui.close();
            }
            if ui.button(tr(lang, "fmt.pipette")).clicked() {
                pipette = true;
                ui.close();
            }
        });
        if custom {
            self.fmt.color_dlg = Some(ColorDlg::new(target, cur.flatten().unwrap_or(style::WHITE)));
        }
        if pipette {
            self.fmt.painter = None;
            self.fmt.pipette = Some(target);
            self.set_status(self.t("fmt.pipette_hint"));
        }
        if let Some(Some(c)) = pick {
            self.add_recent(c);
        }
        pick
    }

    /// The name a shape goes by: its own, else its master's or kind's with the id ("Kreis.3").
    pub(crate) fn shape_name(&self, s: &Shape) -> String {
        if let Some(n) = s.name.as_ref().filter(|n| !n.trim().is_empty()) {
            return n.clone();
        }
        format!("{}.{}", self.master_name(s).unwrap_or_else(|| self.kind_name(s)), s.id)
    }

    /// Every own name in the drawing (lower case), with the page it is on and the shape's id;
    /// members of groups too. `skip` is left out (the shape being renamed).
    pub(crate) fn names_in_drawing(&self, skip: Option<u64>) -> Vec<(String, String, u64)> {
        fn walk(v: &[Shape], page: &str, skip: Option<u64>, out: &mut Vec<(String, String, u64)>) {
            for s in v {
                if Some(s.id) != skip
                    && let Some(n) = s.name.as_deref().map(str::trim).filter(|n| !n.is_empty())
                {
                    out.push((n.to_lowercase(), page.to_string(), s.id));
                }
                walk(&s.children, page, skip, out);
            }
        }
        let mut out = Vec::new();
        for (i, p) in self.pages.iter().enumerate() {
            let shapes = if i == self.current { &self.shapes } else { &p.shapes };
            walk(shapes, &p.name, skip, &mut out);
        }
        out
    }

    /// Names for copies, so no name is there twice: a copy with a master loses its own name
    /// (it is called after the master), one without gets the next free number ("Firewall (2)").
    pub(crate) fn fresh_copy_names(&self, copies: &mut [Shape]) {
        let mut taken: Vec<String> = self.names_in_drawing(None).into_iter().map(|n| n.0).collect();
        fn walk(v: &mut [Shape], taken: &mut Vec<String>) {
            for s in v.iter_mut() {
                if let Some(n) = s.name.clone().filter(|n| !n.trim().is_empty()) {
                    if s.master.is_some() {
                        s.name = None;
                    } else {
                        let n = n.trim();
                        // "Firewall (2)" counts on from "Firewall".
                        let base = match n.rsplit_once(" (") {
                            Some((b, k)) if k.strip_suffix(')').is_some_and(|k| k.parse::<u32>().is_ok()) => b,
                            _ => n,
                        };
                        if let Some(free) = (2..10_000).map(|k| format!("{base} ({k})")).find(|c| !taken.contains(&c.to_lowercase())) {
                            taken.push(free.to_lowercase());
                            s.name = Some(free);
                        }
                    }
                }
                walk(&mut s.children, taken);
            }
        }
        walk(copies, &mut taken);
    }

    /// Kopf auf alle Seiten: a copy of the selected docked shape on every other page; a docked
    /// shape there in the same corner (or of the same master) goes. Each page can undo it.
    pub(crate) fn head_on_all_pages(&mut self) {
        let Some(head) = self.shapes.iter().find(|s| self.sel.len() == 1 && self.sel[0] == s.id && s.dock.is_some()).cloned() else { return };
        self.sync_page();
        let mut next = self.next_id + 1;
        let mut n = 0;
        for i in 0..self.pages.len() {
            if i == self.current {
                continue;
            }
            let mut copy = vec![head.clone()];
            self.fresh_copy_names(&mut copy);
            let e = &mut self.pages[i];
            e.history.push(e.shapes.clone());
            e.shapes.retain(|s| !(s.dock.is_some() && (s.dock == head.dock || (s.master.is_some() && s.master == head.master))));
            for mut c in copy {
                c.renumber(&mut next);
                e.shapes.push(c);
            }
            crate::frames::fit_layout(&mut e.shapes, e.settings.size_mm());
            n += 1;
        }
        self.next_id = next - 1;
        self.set_status(self.t("ctx.head_all_done").replace("{n}", &n.to_string()));
    }

    /// Part the selected shapes from their masters; each keeps the name it shows now.
    pub(crate) fn unlink_master(&mut self) {
        let names: Vec<(u64, String)> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.master.is_some()).map(|s| (s.id, self.shape_name(s))).collect();
        if names.is_empty() {
            return;
        }
        self.remember();
        for (id, name) in names {
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                s.master = None;
                s.name = Some(name);
            }
        }
    }

    /// Give every shape (members too) the name it shows when it has one of its own or a master
    /// (others keep none, Visio calls them Sheet.n).
    pub(crate) fn name_all(&self, v: &mut [Shape]) {
        for s in v.iter_mut() {
            if s.name.as_ref().is_none_or(|n| n.trim().is_empty())
                && let Some(m) = self.master_name(s)
            {
                s.name = Some(format!("{m}.{}", s.id));
            }
            self.name_all(&mut s.children);
        }
    }

    /// The name of the shape's master, if it has one in the document stencil.
    pub(crate) fn master_name(&self, s: &Shape) -> Option<String> {
        let id = s.master.as_ref()?;
        self.doc_masters.iter().find(|m| &m.id == id).map(|m| m.name.clone())
    }

    fn kind_name(&self, s: &Shape) -> String {
        if s.dim.is_some() {
            return self.t("kind.dim");
        }
        if s.card.is_some() {
            return self.t("card.window");
        }
        if s.iface == Some(crate::iface::Iface::Line) {
            return self.t("tool.interface");
        }
        self.t(match s.kind {
            Kind::Rect => "kind.rect",
            Kind::Ellipse => "kind.ellipse",
            Kind::Line => "kind.line",
            Kind::Text => "kind.text",
            Kind::Poly if s.link.is_some() => "kind.connector",
            Kind::Poly if s.closed => "kind.polygon",
            Kind::Poly => "kind.polyline",
            Kind::Arc => "kind.arc",
            Kind::Group => "kind.group",
        })
    }

    /// Name, master and kind of the selected shape.
    fn shape_info_ui(&mut self, ui: &mut Ui, sel: &[Shape]) {
        let lang = self.lang;
        egui::CollapsingHeader::new(tr(lang, "fmt.shape")).id_salt("fmt_shape").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            let [s] = sel else {
                ui.label(tr(lang, "fmt.n_selected").replace("{}", &sel.len().to_string()));
                return;
            };
            egui::Grid::new("fmt_shape_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "fmt.name"));
                // Taken over with Enter or on leaving the box; a name that is there already is
                // refused (Esc brings back the old one).
                let id = s.id;
                let te = egui::Id::new(("sp_shape_name", id));
                let mut edit = self.fmt.name_edit.take().filter(|e| e.0 == id);
                let mut text = edit.as_ref().map_or_else(|| self.shape_name(s), |e| e.1.clone());
                if let Some(e) = edit.as_mut()
                    && std::mem::take(&mut e.3)
                {
                    let mut st = egui::TextEdit::load_state(ui.ctx(), te).unwrap_or_default();
                    st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(text.chars().count()))));
                    st.store(ui.ctx(), te);
                    ui.memory_mut(|m| m.request_focus(te));
                }
                let r = ui.add(egui::TextEdit::singleline(&mut text).id(te).desired_width(170.0));
                if r.changed() || (r.has_focus() && edit.is_none()) {
                    let err = edit.as_ref().and_then(|e| e.2.clone()).filter(|_| !r.changed());
                    edit = Some((id, text.clone(), err, false));
                }
                if r.lost_focus() {
                    let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                    let new = text.trim().to_string();
                    let auto = format!("{}.{}", self.master_name(s).unwrap_or_else(|| self.kind_name(s)), s.id);
                    let clash = self.names_in_drawing(Some(id)).into_iter().find(|n| !new.is_empty() && n.0 == new.to_lowercase());
                    if esc || new == self.shape_name(s) {
                        edit = None;
                    } else if let Some((_, page, _)) = clash.filter(|_| new != auto) {
                        edit = Some((id, text.clone(), Some(page), true));
                    } else {
                        self.remember();
                        if let Some(x) = self.shapes.iter_mut().find(|x| x.id == id) {
                            x.name = (!new.is_empty() && new != auto).then_some(new);
                        }
                        edit = None;
                    }
                }
                self.fmt.name_edit = edit.clone();
                ui.end_row();
                // A name that is there twice (being typed, or from an older drawing).
                let twice = match &edit {
                    Some((_, _, Some(page), _)) => Some(page.clone()),
                    Some(_) => None,
                    None => s.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).and_then(|n| self.names_in_drawing(Some(id)).into_iter().find(|x| x.0 == n.to_lowercase())).map(|x| x.1),
                };
                if let Some(page) = twice {
                    ui.label("");
                    ui.label(RichText::new(tr(lang, "fmt.name_taken").replace("{}", &page)).small().color(egui::Color32::from_rgb(200, 40, 40)));
                    ui.end_row();
                }
                ui.label(tr(lang, "fmt.master"));
                ui.label(self.master_name(s).unwrap_or_else(|| "—".into()));
                ui.end_row();
                ui.label(tr(lang, "fmt.kind"));
                let kind = if s.kind == Kind::Group { tr(lang, "fmt.group_of").replace("{}", &s.children.len().to_string()) } else { self.kind_name(s) };
                ui.label(kind);
                ui.end_row();
            });
        });
    }

    /// The text block of the selected shape: centre from its bottom left corner, size, angle, fixed.
    fn text_block_ui(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let page = self.page.clone();
        let unit = page.unit;
        let suffix = format!(" {}", unit.symbol());
        let to_len = |v: f64| f64::from(page.to_drawing(v as f32) / unit.mm());
        let from_len = |v: f64| f64::from(page.to_page((v * f64::from(unit.mm())) as f32));
        let b = s.text_block();
        let mut f = s.text_frame();
        let mut fixed = b.fixed;
        let mut changed = false;
        let mut reset = false;
        let mut fix_changed = false;
        egui::CollapsingHeader::new(tr(lang, "fmt.tb")).id_salt("fmt_tb").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            ui.label(RichText::new(tr(lang, "fmt.tb_from")).small().weak());
            egui::Grid::new("fmt_tb_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let l = s.to_local(f.c);
                let mut x = to_len(l.0 + s.w / 2.0);
                let mut y = to_len(l.1 + s.h / 2.0);
                let mut w = to_len(f.w);
                let mut h = to_len(f.h);
                fn dv<'a>(v: &'a mut f64, suffix: &str) -> egui::DragValue<'a> {
                    egui::DragValue::new(v).speed(0.1).max_decimals(3).suffix(suffix.to_string())
                }
                ui.label("X");
                if ui.add(dv(&mut x, &suffix)).changed() && x.is_finite() {
                    f.c = s.to_page((from_len(x) - s.w / 2.0, l.1));
                    changed = true;
                }
                ui.end_row();
                ui.label("Y");
                if ui.add(dv(&mut y, &suffix)).changed() && y.is_finite() {
                    f.c = s.to_page((l.0, from_len(y) - s.h / 2.0));
                    changed = true;
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.tb_w"));
                if ui.add_enabled(s.w > 1e-9, dv(&mut w, &suffix)).changed() && w.is_finite() {
                    f.w = from_len(w).max(0.0);
                    changed = true;
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.tb_h"));
                if ui.add_enabled(s.h > 1e-9, dv(&mut h, &suffix)).changed() && h.is_finite() {
                    f.h = from_len(h).max(0.0);
                    changed = true;
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.tb_angle"));
                let mut a = f.angle;
                if ui.add(egui::DragValue::new(&mut a).speed(0.5).max_decimals(2).suffix(" °")).changed() && a.is_finite() {
                    f.angle = shapes::norm_angle(a);
                    changed = true;
                }
                ui.end_row();
                ui.label("");
                if ui.checkbox(&mut fixed, tr(lang, "fmt.tb_fixed")).on_hover_text(tr(lang, "fmt.tb_fixed_tip")).changed() {
                    fix_changed = true;
                }
                ui.end_row();
            });
            if ui.add_enabled(s.tb.is_some(), egui::Button::new(tr(lang, "fmt.conn_default"))).on_hover_text(tr(lang, "fmt.tb_default_tip")).clicked() {
                reset = true;
            }
        });
        if !(changed || reset || fix_changed) {
            return;
        }
        let now = ui.input(|i| i.time);
        if reset || fix_changed || now - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = now;
        if let Some(x) = self.shapes.iter_mut().find(|x| x.id == s.id) {
            if reset {
                x.tb = None;
            } else if fix_changed {
                x.set_text_fixed(fixed);
            } else {
                x.set_text_frame(&f);
            }
        }
    }

    /// The connection points of the selected shape: X/Y from its bottom left corner.
    fn conn_ui(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let page = self.page.clone();
        let unit = page.unit;
        let suffix = format!(" {}", unit.symbol());
        let to_len = |v: f64| f64::from(page.to_drawing(v as f32) / unit.mm());
        let from_len = |v: f64| f64::from(page.to_page((v * f64::from(unit.mm())) as f32));
        let mut parts = s.conn_local();
        let mut changed = false;
        let mut delete = None;
        let mut reset = false;
        let line = s.kind == Kind::Line;
        let show = std::mem::take(&mut self.fmt.conn_show) && self.conn_sel.is_some_and(|c| c.0 == s.id);
        let open = if show { Some(true) } else { self.fmt.all_now };
        let mut pick = None;
        egui::CollapsingHeader::new(tr(lang, "fmt.conn")).id_salt("fmt_conn").default_open(false).open(open).show(ui, |ui| {
            ui.label(RichText::new(tr(lang, "fmt.conn_from")).small().weak());
            if parts.is_empty() {
                ui.label(RichText::new(tr(lang, "fmt.conn_none")).small().weak());
            }
            egui::Grid::new("fmt_conn_g").num_columns(4).spacing([6.0, 4.0]).show(ui, |ui| {
                for (i, f) in parts.iter_mut().enumerate() {
                    // A click on the number marks the point on the page (red).
                    let picked = self.conn_sel == Some((s.id, i));
                    let text = if picked { RichText::new(format!("{}", i + 1)).strong().color(crate::objects::conn_red()) } else { RichText::new(format!("{}", i + 1)) };
                    let r = ui.selectable_label(picked, text).on_hover_text(tr(lang, "fmt.conn_pick"));
                    if r.clicked() {
                        pick = Some(if picked { None } else { Some((s.id, i)) });
                    }
                    if picked && show {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    let mut x = to_len((f.0 + 0.5) * s.w);
                    let mut y = to_len((f.1 + 0.5) * s.h);
                    let wl = s.w > 1e-9;
                    if ui.add_enabled(wl, egui::DragValue::new(&mut x).speed(0.1).max_decimals(3).prefix("X ").suffix(suffix.clone())).changed() && wl && x.is_finite() {
                        f.0 = from_len(x) / s.w - 0.5;
                        changed = true;
                    }
                    let hl = s.h > 1e-9 && !line;
                    if ui.add_enabled(hl, egui::DragValue::new(&mut y).speed(0.1).max_decimals(3).prefix("Y ").suffix(suffix.clone())).changed() && hl && y.is_finite() {
                        f.1 = from_len(y) / s.h - 0.5;
                        changed = true;
                    }
                    if crate::widgets::icon_button(ui, "x", true).on_hover_text(tr(lang, "fmt.conn_delete")).clicked() {
                        delete = Some(i);
                    }
                    ui.end_row();
                }
            });
            if s.kind == Kind::Group {
                ui.label(RichText::new(tr(lang, "fmt.conn_group")).small().weak());
            }
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "fmt.conn_add")).on_hover_text(tr(lang, "fmt.conn_add_tip")).clicked() {
                    parts.push((0.0, 0.0));
                    changed = true;
                }
                if ui.add_enabled(s.conn.is_some(), egui::Button::new(tr(lang, "fmt.conn_default"))).on_hover_text(tr(lang, "fmt.conn_default_tip")).clicked() {
                    reset = true;
                }
            });
        });
        if let Some(p) = pick {
            self.conn_sel = p;
            if p.is_some() {
                self.sel = vec![s.id];
            }
        }
        if let Some(i) = delete {
            parts.remove(i);
            changed = true;
        }
        if !(changed || reset) {
            return;
        }
        let now = ui.input(|i| i.time);
        if delete.is_some() || reset || now - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = now;
        if let Some(x) = self.shapes.iter_mut().find(|x| x.id == s.id) {
            x.conn = if reset { None } else { Some(parts) };
        }
        if let Some(i) = delete {
            crate::glue::point_removed(&mut self.shapes, s.id, i);
        }
        if delete.is_some() || reset {
            self.conn_sel = None;
        }
    }

    /// The object properties: what the selected shapes are and how they behave.
    pub(crate) fn props_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let sel: Vec<Shape> = self.fmt_shapes().into_iter().cloned().collect();
        self.fmt.all_now = self.fmt.props_all.take();
        if sel.is_empty() {
            ui.label(RichText::new(tr(lang, "fmt.nosel")).small().weak());
            // Shapes protected against selection cannot be picked: from here they are freed.
            let n = self.shapes.iter().filter(|s| s.lock.select).count();
            if n > 0 {
                ui.label(tr(lang, "lock.unpickable").replace("{n}", &n.to_string()));
                if ui.button(tr(lang, "lock.free")).clicked() {
                    self.run("format.protection");
                }
            }
            return;
        }
        // Order: Shape, Ebenen, Verbindungspunkte, Verbinder, Hyperlinks, Verhalten,
        // Doppelklick, Schutz, Spezial.
        self.shape_info_ui(ui, &sel);
        self.layers_section(ui, &sel);
        if let [one] = sel.as_slice() {
            self.conn_ui(ui, one);
        }
        self.link_ui(ui);
        self.props_sections(ui, &sel);
    }

    /// The Format window: style, text, fill, line and shadow of the selected shapes.
    pub(crate) fn format_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let sel: Vec<Shape> = self.fmt_shapes().into_iter().cloned().collect();
        self.fmt.all_now = self.fmt.all.take();
        if sel.is_empty() {
            ui.label(RichText::new(tr(lang, "fmt.nosel")).small().weak());
            return;
        }
        // A group shows what its members have (it has no fill or line of its own).
        let parts: Vec<Shape> = sel.iter().flat_map(|s| if s.kind == Kind::Group { s.leaves() } else { vec![s.clone()] }).collect();
        let mut parts = if parts.is_empty() { sel.clone() } else { parts };
        // While a text is edited, the text values are those of the selected characters.
        if let Some(t) = self.edit_text_style()
            && let Some((id, _, _)) = &self.text_edit
        {
            parts = parts.into_iter().filter(|s| s.id == *id).collect();
            for s in &mut parts {
                s.style.text = t.clone();
            }
            if parts.is_empty() {
                parts = sel.clone();
            }
        }
        let st: Vec<&Style> = parts.iter().map(|s| &s.style).collect();
        let first = st[0].clone();
        let any_box = parts.iter().any(|s| !s.is_open());
        let any_line = parts.iter().any(Shape::is_open);
        // Boxes, polylines and polygons can have rounded corners.
        let any_rect = parts.iter().any(|s| matches!(s.kind, Kind::Rect | Kind::Poly));
        let focus = self.fmt.focus.take();
        let mut ch: Vec<Change> = Vec::new();
        let all = self.fmt.all_now;
        let force = |i: usize| (focus == Some(i)).then_some(true).or(all);

        // Order: Formatvorlage, Textblock, Text, Füllung, Linie, Schatten, Bild.
        self.style_section(ui);
        if let [one] = sel.as_slice() {
            self.text_block_ui(ui, one);
        }
        // "Füllbereich…", "Linie…", "Text…": the section comes into view.
        if focus == Some(2) {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        let builtin = self.builtin_font();
        egui::CollapsingHeader::new(tr(lang, "fmt.text")).id_salt("fmt_text").default_open(false).open(force(2)).show(ui, |ui| {
            egui::Grid::new("fmt_text_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "fmt.font"));
                let cf = common(&st, |s| s.text.font.clone());
                let shown = match &cf {
                    Some(f) if f.is_empty() => builtin.clone(),
                    Some(f) => f.clone(),
                    None => String::new(),
                };
                let names = self.fonts.names();
                let ready = self.fonts.ready();
                egui::ComboBox::from_id_salt("fmt_font").width(170.0).height(320.0).selected_text(shown).show_ui(ui, |ui| {
                    if ui.selectable_label(cf.as_deref() == Some(""), &builtin).clicked() {
                        ch.push(Box::new(|s: &mut Style| s.text.font.clear()));
                    }
                    if !ready {
                        ui.label(RichText::new(tr(lang, "fmt.font_wait")).small().weak());
                    }
                    for n in names {
                        if ui.selectable_label(cf.as_deref() == Some(n.as_str()), &n).clicked() {
                            ch.push(Box::new(move |s: &mut Style| s.text.font = n.clone()));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.size"));
                ui.horizontal(|ui| {
                    let cs = common(&st, |s| s.text.size_pt);
                    let mut v = cs.unwrap_or(first.text.size_pt);
                    if ui.add(num(&mut v, cs.is_none(), " pt", 0.1, 1.0..=400.0)).changed() {
                        ch.push(Box::new(move |s: &mut Style| s.text.size_pt = v));
                    }
                    egui::ComboBox::from_id_salt("fmt_size").width(20.0).selected_text("").show_ui(ui, |ui| {
                        for z in SIZES {
                            if ui.selectable_label(cs == Some(z), format!("{z} pt")).clicked() {
                                ch.push(Box::new(move |s: &mut Style| s.text.size_pt = z));
                            }
                        }
                    });
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.spacing"));
                ui.horizontal(|ui| {
                    let cs = common(&st, |s| s.text.spacing);
                    let mut v = cs.unwrap_or(first.text.spacing);
                    if ui.add(num(&mut v, cs.is_none(), " %", 1.0, -20.0..=100.0)).on_hover_text(tr(lang, "fmt.spacing_tip")).changed() {
                        ch.push(Box::new(move |s: &mut Style| s.text.spacing = v));
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.color"));
                if let Some(Some(c)) = self.color_button(ui, Target::Text, common(&st, |s| Some(s.text.color)), false) {
                    ch.push(Box::new(move |s: &mut Style| s.text.color = c));
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.text_bg"));
                if let Some(c) = self.color_button(ui, Target::TextBg, common(&st, |s| s.text.bg), true) {
                    ch.push(Box::new(move |s: &mut Style| s.text.bg = c));
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.style"));
                ui.horizontal(|ui| {
                    let flags: [(&str, RichText, fn(&mut style::TextStyle) -> &mut bool); 4] = [
                        ("fmt.bold", RichText::new(tr(lang, "fmt.bold_k")).strong(), |t| &mut t.bold),
                        ("fmt.italic", RichText::new(tr(lang, "fmt.italic_k")).italics(), |t| &mut t.italic),
                        ("fmt.underline", RichText::new(tr(lang, "fmt.underline_k")).underline(), |t| &mut t.underline),
                        ("fmt.strike", RichText::new(tr(lang, "fmt.strike_k")).strikethrough(), |t| &mut t.strike),
                    ];
                    for (tip, label, field) in flags {
                        let on = common(&st, |s| {
                            let mut t = s.text.clone();
                            *field(&mut t)
                        });
                        if ui.selectable_label(on == Some(true), label).on_hover_text(tr(lang, tip)).clicked() {
                            let v = on != Some(true);
                            ch.push(Box::new(move |s: &mut Style| *field(&mut s.text) = v));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.halign"));
                ui.horizontal(|ui| {
                    let c = common(&st, |s| s.text.halign);
                    for (a, t) in [(HAlign::Left, "fmt.left"), (HAlign::Center, "fmt.center"), (HAlign::Right, "fmt.right")] {
                        if ui.selectable_label(c == Some(a), tr(lang, t)).clicked() {
                            ch.push(Box::new(move |s: &mut Style| s.text.halign = a));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.valign"));
                ui.horizontal(|ui| {
                    let c = common(&st, |s| s.text.valign);
                    for (a, t) in [(VAlign::Top, "fmt.top"), (VAlign::Middle, "fmt.middle"), (VAlign::Bottom, "fmt.bottom")] {
                        if ui.selectable_label(c == Some(a), tr(lang, t)).clicked() {
                            ch.push(Box::new(move |s: &mut Style| s.text.valign = a));
                        }
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.margin"));
                let cm = common(&st, |s| s.text.margin);
                let mut m = cm.unwrap_or(first.text.margin);
                if ui.add(num(&mut m, cm.is_none(), " mm", 0.1, 0.0..=100.0)).changed() {
                    ch.push(Box::new(move |s: &mut Style| s.text.margin = m));
                }
                ui.end_row();
            });
        });


        if any_box {
            // "Füllbereich…", "Linie…", "Text…": the section comes into view.
            if focus == Some(0) {
                ui.scroll_to_cursor(Some(egui::Align::Min));
            }
            egui::CollapsingHeader::new(tr(lang, "fmt.fill")).id_salt("fmt_fill").default_open(false).open(force(0)).show(ui, |ui| {
                egui::Grid::new("fmt_fill_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                    let ground = st.iter().any(|s| s.pattern.is_some());
                    ui.label(tr(lang, if ground { "fmt.pat_ground" } else { "fmt.color" }));
                    if let Some(c) = self.color_button(ui, Target::Fill, common(&st, |s| s.fill), true) {
                        ch.push(Box::new(move |s: &mut Style| s.fill = c));
                    }
                    ui.end_row();
                    ui.label(tr(lang, "fmt.transp"));
                    let mut t = common(&st, |s| s.transparency).unwrap_or(first.transparency);
                    if ui.add(egui::Slider::new(&mut t, 0..=100).suffix(" %")).changed() {
                        ch.push(Box::new(move |s: &mut Style| s.transparency = t));
                    }
                    ui.end_row();
                    self.pattern_rows(ui, &st, &mut ch);
                    self.gradient_rows(ui, &st, &mut ch);
                });
            });
        }

        // "Füllbereich…", "Linie…", "Text…": the section comes into view.
        if focus == Some(1) {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        egui::CollapsingHeader::new(tr(lang, "fmt.line")).id_salt("fmt_line").default_open(false).open(force(1)).show(ui, |ui| {
            egui::Grid::new("fmt_line_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "fmt.color"));
                if let Some(c) = self.color_button(ui, Target::Line, common(&st, |s| s.line), true) {
                    ch.push(Box::new(move |s: &mut Style| s.line = c));
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.width"));
                ui.horizontal(|ui| {
                    let cw = common(&st, |s| s.line_w);
                    let mut w = cw.unwrap_or(first.line_w);
                    egui::ComboBox::from_id_salt("fmt_lw").width(72.0).selected_text(cw.map(mm).unwrap_or_default()).show_ui(ui, |ui| {
                        for v in style::LINE_WIDTHS {
                            if ui.selectable_label(cw == Some(v), mm(v)).clicked() {
                                ch.push(Box::new(move |s: &mut Style| s.line_w = v));
                            }
                        }
                    });
                    if ui.add(num(&mut w, cw.is_none(), " mm", 0.01, 0.0..=20.0)).changed() {
                        ch.push(Box::new(move |s: &mut Style| s.line_w = w));
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.dash"));
                let cd = common(&st, |s| s.dash);
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("fmt_dash").width(170.0).height(360.0).selected_text(cd.map(|d| tr(lang, dash_text(d))).unwrap_or_default()).show_ui(ui, |ui| {
                        for d in Dash::ALL {
                            ui.horizontal(|ui| {
                                dash_preview(ui, d);
                                if ui.selectable_label(cd == Some(d), tr(lang, dash_text(d))).clicked() {
                                    ch.push(Box::new(move |s: &mut Style| s.dash = d));
                                }
                            });
                        }
                    });
                    if let Some(d) = cd {
                        dash_preview(ui, d);
                    }
                });
                ui.end_row();
                ui.label(tr(lang, "fmt.dash_scale"));
                let ck = common(&st, |s| s.dash_scale);
                let mut k = ck.unwrap_or(100.0);
                if ui.add(num(&mut k, ck.is_none(), " %", 1.0, 25.0..=400.0)).on_hover_text(tr(lang, "fmt.dash_scale_hint")).changed() {
                    ch.push(Box::new(move |s: &mut Style| s.dash_scale = k));
                }
                ui.end_row();
                ui.label(tr(lang, "fmt.cap"));
                let cc = common(&st, |s| s.cap);
                egui::ComboBox::from_id_salt("fmt_cap").width(100.0).selected_text(cc.map(|c| tr(lang, cap_text(c))).unwrap_or_default()).show_ui(ui, |ui| {
                    for c in LineCap::ALL {
                        if ui.selectable_label(cc == Some(c), tr(lang, cap_text(c))).clicked() {
                            ch.push(Box::new(move |s: &mut Style| s.cap = c));
                        }
                    }
                });
                ui.end_row();
                if any_line {
                    for (label, begin) in [("fmt.begin", true), ("fmt.endp", false)] {
                        ui.label(tr(lang, label));
                        let get = move |s: &Style| if begin { s.begin } else { s.end };
                        let ck = common(&st, |s| get(s).kind);
                        let cs = common(&st, |s| get(s).size);
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("fmt_endk", begin)).width(100.0).selected_text(ck.map(|k| tr(lang, end_text(k))).unwrap_or_default()).show_ui(ui, |ui| {
                                for k in EndKind::ALL {
                                    if ui.selectable_label(ck == Some(k), tr(lang, end_text(k))).clicked() {
                                        ch.push(Box::new(move |s: &mut Style| if begin { s.begin.kind = k } else { s.end.kind = k }));
                                    }
                                }
                            });
                            egui::ComboBox::from_id_salt(("fmt_ends", begin)).width(70.0).selected_text(cs.map(|k| tr(lang, size_text(k))).unwrap_or_default()).show_ui(ui, |ui| {
                                for k in EndSize::ALL {
                                    if ui.selectable_label(cs == Some(k), tr(lang, size_text(k))).clicked() {
                                        ch.push(Box::new(move |s: &mut Style| if begin { s.begin.size = k } else { s.end.size = k }));
                                    }
                                }
                            });
                        });
                        ui.end_row();
                    }
                }
                if any_rect {
                    ui.label(tr(lang, "fmt.corners"));
                    let rects: Vec<&Style> = parts.iter().filter(|s| matches!(s.kind, Kind::Rect | Kind::Poly)).map(|s| &s.style).collect();
                    let cr = common(&rects, |s| s.radius);
                    let cb = common(&rects, |s| s.bevel);
                    let name = |b: bool| tr(lang, if b { "fmt.corner_bevel" } else { "fmt.corner_round" });
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("fmt_corner_kind").width(90.0).selected_text(cb.map_or("–", name)).show_ui(ui, |ui| {
                            for b in [false, true] {
                                if ui.selectable_label(cb == Some(b), name(b)).clicked() {
                                    ch.push(Box::new(move |s: &mut Style| s.bevel = b));
                                }
                            }
                        });
                        let mut r = cr.unwrap_or(0.0);
                        if ui.add(num(&mut r, cr.is_none(), " mm", 0.1, 0.0..=1000.0)).on_hover_text(tr(lang, "fmt.corner_size_hint")).changed() {
                            ch.push(Box::new(move |s: &mut Style| s.radius = r));
                        }
                    });
                    ui.end_row();
                }
            });
        });

        // The shadow belongs to the selected shapes themselves (a group's lies under all members).
        if focus == Some(3) {
            ui.scroll_to_cursor(Some(egui::Align::Min));
        }
        let tops: Vec<&Style> = sel.iter().map(|s| &s.style).collect();
        egui::CollapsingHeader::new(tr(lang, "fmt.shadow")).id_salt("fmt_shadow").default_open(false).open(force(3)).show(ui, |ui| {
            egui::Grid::new("fmt_shadow_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                let on = common(&tops, |s| s.shadow.is_some());
                let mut v = on.unwrap_or(false);
                ui.label(tr(lang, "fmt.shadow"));
                if ui.checkbox(&mut v, tr(lang, "fmt.shadow_on")).changed() {
                    ch.push(Box::new(move |s: &mut Style| s.shadow = if v { Some(s.shadow.clone().unwrap_or_default()) } else { None }));
                }
                ui.end_row();
                if on != Some(false) {
                    let sh = |s: &Style| s.shadow.clone().unwrap_or_default();
                    ui.label(tr(lang, "fmt.color"));
                    if let Some(Some(c)) = self.color_button(ui, Target::Shadow, common(&tops, |s| s.shadow.as_ref().map(|x| x.color)), false) {
                        ch.push(Box::new(move |s: &mut Style| {
                            if let Some(x) = &mut s.shadow {
                                x.color = c;
                            }
                        }));
                    }
                    ui.end_row();
                    for (label, is_x) in [("fmt.shadow_x", true), ("fmt.shadow_y", false)] {
                        ui.label(tr(lang, label));
                        let cv = common(&tops, |s| if is_x { sh(s).dx } else { sh(s).dy });
                        let mut d = cv.unwrap_or(0.0);
                        if ui.add(num(&mut d, cv.is_none(), " mm", 0.1, -100.0..=100.0)).changed() {
                            ch.push(Box::new(move |s: &mut Style| {
                                if let Some(x) = &mut s.shadow {
                                    if is_x {
                                        x.dx = d;
                                    } else {
                                        x.dy = d;
                                    }
                                }
                            }));
                        }
                        ui.end_row();
                    }
                    ui.label(tr(lang, "fmt.transp"));
                    let ct = common(&tops, |s| sh(s).transparency);
                    let mut t = f64::from(ct.unwrap_or(0));
                    if ui.add(num(&mut t, ct.is_none(), " %", 1.0, 0.0..=100.0)).changed() {
                        let t = t.round().clamp(0.0, 100.0) as u8;
                        ch.push(Box::new(move |s: &mut Style| {
                            if let Some(x) = &mut s.shadow {
                                x.transparency = t;
                            }
                        }));
                    }
                    ui.end_row();
                }
            });
        });

        ui.add_space(6.0);
        if let [one] = sel.as_slice() {
            self.picture_ui(ui, one);
        }
        if ui.button(tr(lang, "fmt.as_default")).on_hover_text(tr(lang, "fmt.as_default_tip")).clicked() {
            let mut d = first.clone();
            if sel[0].link.is_some() {
                // A connector sets the look of new connectors only.
                self.link_style = Some(d);
                self.set_status(self.t("fmt.default_link_set"));
            } else if sel[0].kind == Kind::Text {
                // A text shape has no fill or line by default; keep those of the default.
                d.fill = self.default_style.fill;
                d.line = self.default_style.line;
                self.default_style = d;
                self.set_status(self.t("fmt.default_set"));
            } else {
                self.default_style = d;
                self.set_status(self.t("fmt.default_set"));
            }
        }
        if !ch.is_empty() {
            let now = ui.input(|i| i.time);
            self.apply_format(now, &|s: &mut Style| {
                for f in &ch {
                    f(s);
                }
            });
        }
    }

    /// The custom colour window: colour wheel with brightness, R/G/B, hex, old and new.
    pub(crate) fn color_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.fmt.color_dlg.clone() else { return };
        let lang = self.lang;
        let mut open = true;
        let mut take = false;
        let mut cancel = false;
        egui::Window::new(tr(lang, "fmt.custom_title")).id(egui::Id::new("sp_color_dlg")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                color_wheel(ui, &mut d);
                value_bar(ui, &mut d);
                ui.vertical(|ui| {
                    let mut rgb = d.rgb();
                    let mut moved = false;
                    for (i, n) in ["R", "G", "B"].iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(*n);
                            moved |= ui.add(egui::Slider::new(&mut rgb[i], 0..=255)).changed();
                        });
                    }
                    if moved {
                        d.set_rgb(rgb);
                    }
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "fmt.hex"));
                        let r = ui.add(egui::TextEdit::singleline(&mut d.hex).desired_width(80.0));
                        if r.changed()
                            && let Some(c) = style::from_hex(&d.hex)
                        {
                            let hex = d.hex.clone();
                            d.set_rgb(c);
                            d.hex = hex;
                        }
                        if r.lost_focus() {
                            d.hex = style::to_hex(d.rgb());
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(tr(lang, "fmt.old")).small());
                            swatch(ui, vec2(48.0, 28.0), Some(Some(d.old)), false);
                        });
                        ui.vertical(|ui| {
                            ui.label(RichText::new(tr(lang, "fmt.new")).small());
                            swatch(ui, vec2(48.0, 28.0), Some(Some(d.rgb())), false);
                        });
                    });
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "dlg.ok")).clicked() {
                    take = true;
                }
                if ui.button(tr(lang, "dlg.cancel")).clicked() {
                    cancel = true;
                }
            });
        });
        if take && d.target == Target::Layer {
            let c = d.rgb();
            self.layer_color_taken(c);
            self.add_recent(c);
        } else if take && d.target.is_setting() {
            // A colour of the settings window: into its page settings, keeping the transparency.
            let c = d.rgb();
            if let Some(crate::dialogs::Dialog::Settings(st)) = &mut self.dialog
                && let Some(px) = d.target.of_page(&mut st.page)
            {
                px[..3].copy_from_slice(&c);
            }
            self.add_recent(c);
        } else if take {
            let c = d.rgb();
            let t = d.target;
            let now = ctx.input(|i| i.time);
            self.apply_format(now, &|s: &mut Style| t.set(s, Some(c)));
            self.fmt.last_change = f64::NEG_INFINITY;
            self.add_recent(c);
        }
        self.fmt.color_dlg = if take || cancel || !open { None } else { Some(d) };
    }
}

/// What a page colour button asked for: a colour picked from the palette, or the custom colour
/// window.
#[derive(Default)]
pub(crate) struct ColorAsk {
    pub picked: Option<Rgb>,
    pub custom: Option<(Target, Rgb)>,
}

/// A page colour (RGBA) as in the Format window: the palette button with "Benutzerdefiniert …",
/// and the transparency 0–100 % beside it.
pub(crate) fn page_color(ui: &mut Ui, lang: crate::Lang, target: Target, c: &mut [u8; 4], recent: &[Rgb], ask: &mut ColorAsk) {
    let cur: Rgb = [c[0], c[1], c[2]];
    let resp = swatch(ui, vec2(46.0, 18.0), Some(Some(cur)), false).on_hover_text(style::to_hex(cur));
    let mut picked = None;
    let mut custom = false;
    egui::Popup::menu(&resp).id(ui.id().with(("page_color", target as u8))).show(|ui| {
        ui.set_min_width(214.0);
        let mut pick = |ui: &mut Ui, x: Rgb, sel: bool| {
            if swatch(ui, vec2(18.0, 18.0), Some(Some(x)), sel).on_hover_text(style::to_hex(x)).clicked() {
                picked = Some(x);
                ui.close();
            }
        };
        for (r, row) in style::PALETTE.chunks(10).enumerate() {
            if r == 1 || r == 7 {
                ui.add_space(4.0);
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for x in row {
                    pick(ui, *x, *x == cur);
                }
            });
        }
        if !recent.is_empty() {
            ui.label(RichText::new(tr(lang, "fmt.recent")).small().weak());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for x in recent {
                    pick(ui, *x, false);
                }
            });
        }
        ui.separator();
        if ui.button(tr(lang, "fmt.custom")).clicked() {
            custom = true;
            ui.close();
        }
    });
    if let Some(x) = picked {
        c[..3].copy_from_slice(&x);
        ask.picked = Some(x);
    }
    if custom {
        ask.custom = Some((target, cur));
    }
    ui.label(tr(lang, "fmt.transp"));
    let mut t = ((255.0 - f32::from(c[3])) / 255.0 * 100.0).round();
    if ui.add(egui::Slider::new(&mut t, 0.0..=100.0).step_by(1.0).suffix(" %")).changed() {
        c[3] = (255.0 * (100.0 - t) / 100.0).round().clamp(0.0, 255.0) as u8;
    }
}

/// Hue around, saturation outwards; click or drag to choose.
fn color_wheel(ui: &mut Ui, d: &mut ColorDlg) {
    let size = 170.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
    let c = rect.center();
    let r = size / 2.0 - 2.0;
    let mut mesh = egui::epaint::Mesh::default();
    let (rings, segs) = (12u32, 72u32);
    let at = |ring: u32, seg: u32| {
        let t = (seg as f32) / (segs as f32) * std::f32::consts::TAU;
        let rr = r * (ring as f32) / (rings as f32);
        pos2(c.x + rr * t.cos(), c.y - rr * t.sin())
    };
    let col = |ring: u32, seg: u32| {
        let rgb = style::from_hsv(f64::from(seg) / f64::from(segs) * 360.0, f64::from(ring) / f64::from(rings), d.v);
        color(rgb, 255)
    };
    for ring in 0..=rings {
        for seg in 0..segs {
            mesh.colored_vertex(at(ring, seg), col(ring, seg));
        }
    }
    let idx = |ring: u32, seg: u32| ring * segs + seg % segs;
    for ring in 0..rings {
        for seg in 0..segs {
            let (a, b, cc, dd) = (idx(ring, seg), idx(ring, seg + 1), idx(ring + 1, seg + 1), idx(ring + 1, seg));
            mesh.add_triangle(a, b, cc);
            mesh.add_triangle(a, cc, dd);
        }
    }
    ui.painter().add(EShape::mesh(mesh));
    ui.painter().circle_stroke(c, r, Stroke::new(1.0, Color32::from_gray(140)));
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked() || resp.drag_started())
    {
        let v = p - c;
        d.h = f64::from((-v.y).atan2(v.x).to_degrees()).rem_euclid(360.0);
        d.s = f64::from((v.length() / r).min(1.0));
        d.hex = style::to_hex(d.rgb());
    }
    let t = (d.h as f32).to_radians();
    let rr = r * d.s as f32;
    let m = pos2(c.x + rr * t.cos(), c.y - rr * t.sin());
    ui.painter().circle_stroke(m, 5.0, Stroke::new(2.0, Color32::WHITE));
    ui.painter().circle_stroke(m, 6.5, Stroke::new(1.0, Color32::BLACK));
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
}

/// Brightness from black (bottom) to full (top).
fn value_bar(ui: &mut Ui, d: &mut ColorDlg) {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 170.0), Sense::click_and_drag());
    let mut mesh = egui::epaint::Mesh::default();
    let top = color(style::from_hsv(d.h, d.s, 1.0), 255);
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), Color32::BLACK);
    mesh.colored_vertex(rect.left_bottom(), Color32::BLACK);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(EShape::mesh(mesh));
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(140)), egui::StrokeKind::Inside);
    if let Some(p) = resp.interact_pointer_pos()
        && (resp.dragged() || resp.clicked() || resp.drag_started())
    {
        d.v = f64::from(((rect.bottom() - p.y) / rect.height()).clamp(0.0, 1.0));
        d.hex = style::to_hex(d.rgb());
    }
    let y = rect.bottom() - rect.height() * d.v as f32;
    ui.painter().line_segment([pos2(rect.left() - 3.0, y), pos2(rect.right() + 3.0, y)], Stroke::new(2.0, crate::widgets::accent()));
}

/// The stored format settings: default format for new shapes and recent colours.
#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
pub struct Stored {
    pub default: Style,
    pub recent: Vec<Rgb>,
    /// The look of new connectors (none: as shapes, without ends).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<Style>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangles_are_cut_along_a_line_without_loss() {
        let area = |t: &[crate::shapes::P; 3]| ((t[1].0 - t[0].0) * (t[2].1 - t[0].1) - (t[2].0 - t[0].0) * (t[1].1 - t[0].1)).abs() / 2.0;
        let start = vec![[(0.0, 0.0), (100.0, 0.0), (100.0, 6.0)], [(0.0, 0.0), (100.0, 6.0), (0.0, 6.0)]];
        let mut v = start;
        for y in [0.0, 1.8, 3.6, 6.0] {
            v = cut_at(v, &|p| p.1 - y);
        }
        assert!((v.iter().map(area).sum::<f64>() - 600.0).abs() < 1e-6);
        for t in &v {
            for y in [1.8, 3.6] {
                assert!(t.iter().all(|p| p.1 <= y + 1e-9) || t.iter().all(|p| p.1 >= y - 1e-9), "{t:?} crosses {y}");
            }
        }
        assert!(v.len() <= 12, "{}", v.len());
    }

    #[test]
    fn gradient_triangles_reach_the_middle_of_a_wide_box() {
        // A wide rounded box (like 184 × 62.5 mm on the screen at 4 px/mm), cut by lyon and then
        // refined: there must be corners near its middle and the cutting stays within the limit.
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (184.0, 62.5));
        s.style.radius = 5.0;
        let outline = s.outline();
        let Some((pts, tris)) = tessellate(&outline) else { panic!("tessellated") };
        let start: Vec<[shapes::P; 3]> = tris.iter().map(|t| [pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]]).collect();
        let len = |a: shapes::P, b: shapes::P| (((a.0 - b.0) * 4.0).hypot((a.1 - b.1) * 4.0)) as f32;
        let fine = refine(start.clone(), &len, 6.0, 40_000);
        assert!(fine.len() <= 40_000);
        assert!(fine.iter().all(|t| len(t[0], t[1]) <= 6.0 + 1e-3 && len(t[1], t[2]) <= 6.0 + 1e-3 && len(t[2], t[0]) <= 6.0 + 1e-3));
        let near_middle = |ts: &[[shapes::P; 3]], r: f64| ts.iter().flatten().any(|p| (p.0 - 92.0).hypot(p.1 - 31.25) < r);
        assert!(near_middle(&fine, 1.5));
        // With a small limit the area is still evenly cut: corners near the middle too.
        let coarse = refine(start, &len, 6.0, 200);
        assert!(coarse.len() <= 201);
        assert!(near_middle(&coarse, 15.0));
    }

    #[test]
    fn patterns_give_dashes_and_round_dots() {
        let dotted = Style { dash: Dash::Dotted, line_w: 0.5, ..Style::default() };
        let look = Look::of(&dotted, 2.0);
        let (dashes, dots) = pattern_runs(100.0, &look.segs);
        assert!(dashes.is_empty() && dots.len() > 10, "dots only: {}", dots.len());
        // Dots 2 line widths apart (0.5 mm × 2 × zoom 2 = 2 px per step).
        assert!((dots[1] - dots[0] - 2.0).abs() < 1e-3);
        let dashed = Look::of(&Style { dash: Dash::Dashed, line_w: 0.25, dash_scale: 50.0, ..Style::default() }, 1.0);
        let (d, _) = pattern_runs(10.0, &dashed.segs);
        assert!((d[0].1 - d[0].0 - 1.5).abs() < 1e-3, "50 %: 1.5 mm dashes");
        let solid = Look::of(&Style::default(), 1.0);
        assert_eq!(pattern_runs(7.0, &solid.segs), (vec![(0.0, 7.0)], vec![]));
        let path = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)];
        let cum = lengths(&path);
        assert_eq!(sub_path(&path, &cum, 5.0, 15.0), vec![pos2(5.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 5.0)]);
        assert_eq!(point_at(&path, &cum, 15.0).0, pos2(10.0, 5.0));
    }

    #[test]
    fn dashes_lie_where_the_page_says() {
        let segs = [Seg::Dash(4.0), Seg::Gap(2.0)];
        // A piece starting 1 into the pattern: the first dash is 3 long.
        let (d, _) = pattern_runs_at(10.0, &segs, 1.0);
        assert_eq!(d, vec![(0.0, 3.0), (5.0, 9.0)]);
        // Two lines on each other, one starting later, have their dashes in the same places.
        let (a1, _, p1) = anchored(pos2(0.0, 0.0), pos2(30.0, 0.0), pos2(0.0, 0.0));
        let (a2, _, p2) = anchored(pos2(30.0, 0.0), pos2(7.0, 0.0), pos2(0.0, 0.0));
        assert_eq!((a1, p1, a2, p2), (pos2(0.0, 0.0), 0.0, pos2(7.0, 0.0), 7.0));
        let (x, _) = pattern_runs_at(23.0, &segs, p2);
        assert_eq!(x.first(), Some(&(0.0, 3.0)), "7 into the pattern: 5 is the next dash begin");
    }

    #[test]
    fn dashes_follow_the_pattern() {
        let d = dashes(&[pos2(0.0, 0.0), pos2(10.0, 0.0)], false, &[2.0, 1.0]);
        assert_eq!(d.len(), 4, "{d:?}");
        assert!((d[0][1].x - 2.0).abs() < 1e-4 && (d[1][0].x - 3.0).abs() < 1e-4);
        let solid = dashes(&[pos2(0.0, 0.0), pos2(10.0, 0.0)], false, &[]);
        assert_eq!(solid.len(), 1);
        let closed = dashes(&[pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0)], true, &[3.0, 3.0]);
        assert!(!closed.is_empty());
        // Dashes go round corners.
        assert!(dashes(&[pos2(0.0, 0.0), pos2(1.0, 0.0), pos2(1.0, 5.0)], false, &[4.0, 1.0])[0].len() == 3);
    }

    #[test]
    fn common_values() {
        let a = Style::default();
        let b = Style { line_w: 0.5, ..Style::default() };
        assert_eq!(common(&[&a, &a], |s| s.line_w), Some(0.25));
        assert_eq!(common(&[&a, &b], |s| s.line_w), None);
        assert_eq!(common(&[&a, &b], |s| s.fill), Some(Some(style::WHITE)));
    }

    #[test]
    fn color_dialog_keeps_hue_of_greys() {
        let mut d = ColorDlg::new(Target::Fill, [255, 0, 0]);
        d.set_rgb([128, 128, 128]);
        assert_eq!(d.h, 0.0);
        assert_eq!(d.rgb(), [128, 128, 128]);
        assert_eq!(Target::Text.get(&Style::default()), Some(style::BLACK));
        let mut s = Style::default();
        Target::Text.set(&mut s, None);
        assert_eq!(s.text.color, style::BLACK, "text always has a colour");
        Target::Fill.set(&mut s, None);
        assert_eq!(s.fill, None);
    }

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", crate::Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Line, (20.0, 0.0), (30.0, 0.0)), false);
        a
    }

    #[test]
    fn new_shapes_get_the_default_format() {
        let mut a = app();
        assert_eq!(a.shapes[0].style, Style::default());
        a.default_style.line_w = 0.7;
        a.default_style.fill = Some([1, 2, 3]);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (0.0, 0.0), (5.0, 5.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Text, (0.0, 0.0), (5.0, 5.0)), false);
        assert_eq!(a.shapes[2].style.line_w, 0.7);
        assert_eq!(a.shapes[2].style.fill, Some([1, 2, 3]));
        assert_eq!((a.shapes[3].style.fill, a.shapes[3].style.line), (None, None), "text has no fill or line");
        assert_eq!(a.shapes[3].style.line_w, 0.7);
    }

    #[test]
    fn format_applies_to_the_selection_and_undoes() {
        let mut a = app();
        a.select_all_shapes();
        a.apply_format(100.0, &|s: &mut Style| s.line_w = 0.5);
        a.apply_format(100.5, &|s: &mut Style| s.dash = Dash::Dashed);
        assert!(a.shapes.iter().all(|s| s.style.line_w == 0.5 && s.style.dash == Dash::Dashed));
        a.apply_format(100.6, &|s: &mut Style| s.line_w = f64::NAN);
        assert!(a.shapes.iter().all(|s| s.style.line_w.is_finite()), "values are kept safe");
        a.undo();
        assert!(a.shapes.iter().all(|s| s.style == Style::default()), "edits within a second are one step");
        a.sel.clear();
        a.apply_format(200.0, &|s: &mut Style| s.line_w = 2.0);
        assert!(a.shapes.iter().all(|s| s.style.line_w == 0.25), "nothing selected, nothing changes");
    }

    #[test]
    fn painter_and_recent_colours() {
        let mut a = app();
        a.sel.clear();
        a.start_painter(false);
        assert!(a.fmt.painter.is_none(), "needs a selected shape");
        a.sel = vec![a.shapes[0].id];
        a.start_painter(false);
        assert!(a.fmt.painter.as_ref().is_some_and(|p| !p.1));
        a.start_painter(true);
        assert!(a.fmt.painter.as_ref().is_some_and(|p| p.1), "double click keeps it on");
        a.start_painter(false);
        assert!(a.fmt.painter.is_none(), "clicking again ends it");
        for i in 0..10u8 {
            a.add_recent([i, 0, 0]);
        }
        a.add_recent([3, 0, 0]);
        assert_eq!(a.fmt.recent.len(), RECENT);
        assert_eq!(a.fmt.recent[0], [3, 0, 0]);
        let json = a.style_json();
        let mut b = ShapeApp::new("x", crate::Lang::De);
        b.apply_style_json(&json);
        assert_eq!(b.fmt.recent, a.fmt.recent);
        b.apply_style_json("not json");
        assert_eq!(b.fmt.recent, a.fmt.recent);
    }

    #[test]
    fn shape_names_and_group_values() {
        let mut a = app();
        let r = a.shapes[0].clone();
        assert_eq!(a.shape_name(&r), format!("Rechteck.{}", r.id));
        let m = crate::stencil::builtin(false)[0].masters[3].clone();
        a.place_master(&m, (50.0, 50.0));
        let k = a.shapes.last().cloned().unwrap_or_default();
        assert_eq!(a.shape_name(&k), format!("Kreis.{}", k.id));
        assert_eq!(a.master_name(&k).as_deref(), Some("Kreis"));
        a.shapes[0].name = Some("Pumpe P-101".into());
        let r = a.shapes[0].clone();
        assert_eq!(a.shape_name(&r), "Pumpe P-101");
        // A renamed master renames the shapes that go by its name, the next time it is dropped.
        let mut m2 = m.clone();
        m2.name = "Ventil".into();
        a.place_master(&m2, (80.0, 50.0));
        assert_eq!(a.shape_name(&k), format!("Ventil.{}", k.id));
        assert_eq!(a.doc_masters.iter().filter(|d| d.id == m.id).count(), 1);
        // A group takes a colour into its members.
        a.sel = vec![a.shapes[0].id, a.shapes[1].id];
        a.group_selection();
        a.apply_format(500.0, &|s: &mut Style| s.line = Some([0, 200, 0]));
        let g = a.shapes.iter().find(|s| s.kind == Kind::Group).cloned().unwrap_or_default();
        assert!(g.leaves().iter().all(|l| l.style.line == Some([0, 200, 0])));
        assert_eq!(g.style.line, None, "the group itself has none");
    }

    #[test]
    fn text_block_drag_and_background() {
        use crate::objects::{TbMode, tb_dragged};
        let f = shapes::TextFrame { c: (10.0, 5.0), w: 20.0, h: 10.0, angle: 0.0 };
        let m = tb_dragged(&f, TbMode::Move, (0.0, 0.0), (3.0, 4.0), None);
        assert_eq!(m.c, (13.0, 9.0));
        let r = tb_dragged(&f, TbMode::Size(1, 0), (20.0, 5.0), (30.0, 5.0), None);
        assert!((r.w - 30.0).abs() < 1e-9 && (r.c.0 - 15.0).abs() < 1e-9, "{r:?}");
        let t = tb_dragged(&f, TbMode::Turn, (10.0, 20.0), (0.0, 5.0), None);
        assert!((t.angle - 90.0).abs() < 1e-9, "{t:?}");
        let t = tb_dragged(&f, TbMode::Turn, (10.0, 20.0), (3.0, 12.0), Some(15.0));
        assert!((t.angle - 45.0).abs() < 1e-9, "{t:?}");
        assert_eq!(Style::default().text.bg, None, "no background by default");
        let mut s = Style::default();
        Target::TextBg.set(&mut s, Some([255, 255, 255]));
        assert_eq!(Target::TextBg.get(&s), Some([255, 255, 255]));
        // The text block tool also selects first.
        let mut a = app();
        a.set_tb_tool(true);
        assert!(a.tb_tool && !a.conn_tool);
        a.set_conn_tool(true);
        assert!(!a.tb_tool && a.conn_tool);
    }

    #[test]
    fn sharp_turns_are_split_for_stroking() {
        // A spike: goes right and comes back almost the same way.
        let p = [pos2(0.0, 0.0), pos2(100.0, 0.0), pos2(0.0, 1.0), pos2(0.0, 1.0), pos2(0.0, 50.0)];
        let (pieces, closed) = stroke_pieces(&p, false);
        assert!(!closed);
        assert_eq!(pieces.len(), 2, "{pieces:?}");
        assert_eq!(pieces[0], vec![pos2(0.0, 0.0), pos2(100.0, 0.0)]);
        // A plain square stays one closed outline; a duplicate end point is dropped.
        let sq = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(0.0, 10.0), pos2(0.0, 0.0)];
        let (pieces, closed) = stroke_pieces(&sq, true);
        assert!(closed && pieces.len() == 1 && pieces[0].len() == 4);
        // A closed outline with a spike becomes open pieces that together go once round.
        let spike = [pos2(0.0, 0.0), pos2(10.0, 0.0), pos2(10.0, 10.0), pos2(30.0, 10.5), pos2(5.0, 10.0), pos2(0.0, 10.0)];
        let (pieces, closed) = stroke_pieces(&spike, true);
        assert!(!closed && !pieces.is_empty(), "{pieces:?}");
        let segs: usize = pieces.iter().map(|p| p.len() - 1).sum();
        assert_eq!(segs, spike.len(), "every edge once");
        assert!(stroke_pieces(&[pos2(1.0, 1.0)], false).0.is_empty());
    }

    #[test]
    fn group_frame_takes_connection_points() {
        use crate::objects::in_frame;
        let a = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        let b = Shape::from_drag(2, Kind::Rect, (30.0, 30.0), (40.0, 40.0));
        let g = Shape::group(3, vec![a, b]);
        assert!(in_frame(&g, (20.0, 20.0)), "between the members");
        assert!(!in_frame(&g, (50.0, 20.0)));
    }

    #[test]
    fn stacked_shapes_are_all_found() {
        let mut a = app();
        let mut twin = a.shapes[0].clone();
        twin.id = a.new_id();
        let at = twin.pin;
        a.shapes.push(twin.clone());
        let stack = a.shapes_at(at);
        assert!(stack.len() >= 2 && stack[0] == twin.id && stack.contains(&a.shapes[0].id), "{stack:?}");
    }

    #[test]
    fn connection_point_tool() {
        let mut a = app();
        let id = a.shapes[0].id;
        let n = a.shapes[0].conn_points().len();
        let at = a.shapes[0].pin;
        a.set_conn_tool(true);
        a.add_conn_point(id, at);
        assert_eq!(a.shapes[0].conn_points().len(), n + 1);
        assert_eq!(a.conn_sel, Some((id, n)));
        a.delete_conn_point();
        assert_eq!(a.shapes[0].conn_points().len(), n);
        a.undo();
        assert_eq!(a.shapes[0].conn_points().len(), n + 1);
        a.set_draw_tool(None);
        assert!(!a.conn_tool);
    }

    #[test]
    fn mm_text() {
        assert_eq!(mm(0.25), "0,25 mm");
        assert_eq!(mm(1.0), "1 mm");
        assert_eq!(mm(0.5), "0,5 mm");
    }

    #[test]
    fn line_end_struct_default() {
        assert_eq!(style::LineEnd::default().kind, EndKind::None);
    }
}
