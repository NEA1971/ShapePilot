//! Writing Visio drawings (.vsdx): pages with their shapes, the masters of the document stencil
//! (1.15.6: shapes made from a master refer to it and write only what differs; connectors refer
//! to a "Dynamic connector" master), connectors glued to connection points, pictures and kept foreign data (EMF, OLE), shape data,
//! guides, and background pages for page frames.
//!
//! Shapes are in page mm (paper); Visio measures in drawing units (inches times the drawing scale),
//! so lengths are written as `mm / 25.4 * k` with `k` the page's drawing units per paper unit;
//! line widths and text sizes stay on paper.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{Cursor, Write};

use crate::glue::{Glue, Route};
use crate::media;
use crate::page::PageSettings;
use crate::shapes::{Kind, P, Shape};
use crate::style::{Dash, EndKind, EndSize, GradKind, HAlign, Style, VAlign};

/// Millimetres per inch.
const IN: f64 = 25.4;
const NS: &str = "http://schemas.microsoft.com/office/visio/2012/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const VREL: &str = "http://schemas.microsoft.com/visio/2010/relationships";

/// One page to write.
pub struct OutPage<'a> {
    pub name: &'a str,
    pub settings: &'a PageSettings,
    pub shapes: &'a [Shape],
    /// Index into the background pages.
    pub background: Option<usize>,
}

/// A background page (a page frame): its shapes in page mm. Texts may hold `{page}`,
/// `{pageno}`, `{pages}` and `{sheet}`, which become Visio fields (they show the values of the
/// page in front).
pub struct OutBack {
    pub name: String,
    pub settings: PageSettings,
    pub shapes: Vec<Shape>,
}

/// What an export wrote and what it had to leave out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportReport {
    pub pages: usize,
    pub shapes: usize,
    pub connectors: usize,
    pub pictures: usize,
    /// EMF, OLE … written back as they came.
    pub foreign: usize,
    pub guides: usize,
    /// Construction lines and guide crosses (Visio has no such thing).
    pub lines_dropped: usize,
    /// Shapes that snapped onto others or onto lines: in place, but not stuck in Visio.
    pub loose: usize,
    /// Pictures Visio does not read (WebP, TIFF) written as PNG.
    pub converted: usize,
    /// Pictures or data that were missing (left out).
    pub missing: usize,
}

fn num(v: f64) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{v:.10}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() { "0".into() } else { s.to_string() }
}

/// Text for XML (also attribute values in single quotes).
fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '\'' => o.push_str("&apos;"),
            '"' => o.push_str("&quot;"),
            // Characters XML 1.0 does not allow.
            c if (c as u32) < 0x20 && !matches!(c, '\n' | '\t' | '\r') => {}
            c => o.push(c),
        }
    }
    o
}

/// The value of a shape data field as Visio writes it, with the kind of value (U): Visio reads a
/// value without one as a number and replaces anything else.
pub fn data_value(d: &crate::shapes::DataField) -> (String, Option<String>) {
    let unit: String = d.unit.chars().filter(char::is_ascii_alphanumeric).take(12).collect();
    if !unit.is_empty() {
        return (d.value.clone(), Some(unit));
    }
    let number = d.value.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    match d.kind {
        // Number, duration, currency: plain when it is a number.
        2 | 6 | 7 if number.is_some() => (d.value.trim().to_string(), None),
        3 => {
            let t = d.value.trim().to_ascii_lowercase();
            let yes = matches!(t.as_str(), "1" | "true" | "wahr" | "ja" | "yes") || number.is_some_and(|x| x != 0.0);
            ((if yes { "1" } else { "0" }).to_string(), Some("BOOL".into()))
        }
        5 if looks_like_date(&d.value) => (d.value.trim().to_string(), Some("DATE".into())),
        _ => (d.value.clone(), Some("STR".into())),
    }
}

/// "2026-12-07" or "2026-12-07T08:00:00", as Visio keeps dates.
fn looks_like_date(v: &str) -> bool {
    let b = v.trim().as_bytes();
    b.len() >= 10 && b[..4].iter().all(u8::is_ascii_digit) && b[4] == b'-' && b[5..7].iter().all(u8::is_ascii_digit) && b[7] == b'-' && b[8..10].iter().all(u8::is_ascii_digit)
}

fn hex(c: [u8; 3]) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

fn cell(o: &mut String, n: &str, v: &str) {
    let _ = write!(o, "<Cell N='{n}' V='{}'/>", esc(v));
}

fn cell_f(o: &mut String, n: &str, v: &str, f: &str) {
    let _ = write!(o, "<Cell N='{n}' V='{}' F='{}'/>", esc(v), esc(f));
}

/// A picture or data in the package.
struct Item {
    path: String,
    /// Relationship type for a part pointing at it.
    rel_type: &'static str,
    /// Its own relationship to a preview picture (embedded objects).
    preview: Option<String>,
}

/// The package being written: parts and the pictures/data already in it.
struct Pkg<'a> {
    parts: Vec<(String, Vec<u8>)>,
    items: HashMap<String, Item>,
    exts: Vec<String>,
    to_png: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
}

impl Pkg<'_> {
    /// The package path of a stored picture or data (written on first use); `None` if missing.
    fn item(&mut self, id: &str, preview: Option<&str>, rep: &mut ExportReport) -> Option<(String, &'static str)> {
        if let Some(it) = self.items.get(id) {
            return Some((it.path.clone(), it.rel_type));
        }
        let Some(bytes) = media::get(id) else {
            rep.missing += 1;
            return None;
        };
        let fmt = media::format_of(id);
        let (bytes, ext): (Vec<u8>, String) = match fmt {
            "webp" | "tif" | "spv" => match (self.to_png)(&bytes) {
                Some(png) => {
                    rep.converted += 1;
                    (png, "png".into())
                }
                None => {
                    rep.missing += 1;
                    return None;
                }
            },
            "jpg" => (bytes.to_vec(), "jpeg".into()),
            e => (bytes.to_vec(), e.to_string()),
        };
        let embedded = matches!(ext.as_str(), "bin" | "xlsx" | "xlsm" | "docx" | "pptx" | "vsdx" | "dat");
        let n = self.items.len() + 1;
        let (path, rel_type) = if embedded {
            let t = if ext == "bin" || ext == "dat" { "oleObject" } else { "package" };
            (format!("visio/embeddings/{}{n}.{ext}", if t == "oleObject" { "oleObject" } else { "package" }), if t == "oleObject" { "oleObject" } else { "package" })
        } else {
            (format!("visio/media/image{n}.{ext}"), "image")
        };
        if !self.exts.contains(&ext) {
            self.exts.push(ext.clone());
        }
        self.parts.push((path.clone(), bytes));
        // An embedded object's preview picture, through its own relationships.
        let mut pv = None;
        if embedded
            && let Some(p) = preview
            && let Some((pp, _)) = self.item(p, None, rep)
        {
            pv = Some(pp);
        }
        if let Some(pp) = &pv {
            let (dir, file) = path.rsplit_once('/').unwrap_or(("", &path));
            let target = relative(&path, pp);
            let rels = format!(
                "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{REL}/image' Target='{}'/></Relationships>",
                esc(&target)
            );
            self.parts.push((format!("{dir}/_rels/{file}.rels"), rels.into_bytes()));
        }
        self.items.insert(id.to_string(), Item { path: path.clone(), rel_type, preview: pv });
        Some((path, rel_type))
    }
}

/// `to` relative to the folder of part `from` (both package paths).
fn relative(from: &str, to: &str) -> String {
    let from_dir: Vec<&str> = from.split('/').collect::<Vec<_>>().split_last().map(|(_, d)| d.to_vec()).unwrap_or_default();
    let to_parts: Vec<&str> = to.split('/').collect();
    let common = from_dir.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();
    let mut out: Vec<&str> = vec![".."; from_dir.len() - common];
    out.extend(&to_parts[common..]);
    out.join("/")
}

/// Writing one page.
struct PageW<'p, 'a> {
    pkg: &'p mut Pkg<'a>,
    rep: &'p mut ExportReport,
    /// Drawing units (inches) per paper mm.
    u: f64,
    ids: HashMap<u64, u32>,
    next: u32,
    rels: Vec<(String, &'static str)>,
    connects: String,
    /// Fields of background pages.
    fields: bool,
    /// Glued points: (shape, point number as glue counts it) → the shape or member that has it
    /// and its own number there.
    owners: HashMap<(u64, usize), (u64, usize)>,
    /// Shape names already written on the page (Visio wants each once).
    names: std::collections::HashSet<String>,
}

impl PageW<'_, '_> {
    fn assign(&mut self, s: &Shape) {
        self.next += 1;
        self.ids.insert(s.id, self.next);
        if s.kind == Kind::Group {
            for c in &s.children {
                self.assign(c);
            }
        }
    }

    fn rel(&mut self, path: &str, kind: &'static str, page_path: &str) -> String {
        let target = relative(page_path, path);
        if let Some(i) = self.rels.iter().position(|(t, _)| *t == target) {
            return format!("rId{}", i + 1);
        }
        self.rels.push((target, kind));
        format!("rId{}", self.rels.len())
    }

    fn len(&self, mm: f64) -> String {
        num(mm * self.u)
    }
}

/// The connection point `idx` of shape `s` (counted as [`Shape::conn_points`] does): the shape
/// (or member) that has it and its own number there.
fn point_owner(s: &Shape, idx: usize) -> Option<(u64, usize)> {
    fn count(s: &Shape, depth: usize) -> usize {
        let own = s.conn_local().len();
        if s.kind == Kind::Group && depth <= crate::shapes::MAX_DEPTH { own + s.children.iter().map(|c| count(c, depth + 1)).sum::<usize>() } else { own }
    }
    fn find(s: &Shape, mut idx: usize, depth: usize) -> Option<(u64, usize)> {
        let own = s.conn_local().len();
        if idx < own {
            return Some((s.id, idx));
        }
        idx -= own;
        if s.kind != Kind::Group || depth > crate::shapes::MAX_DEPTH {
            return None;
        }
        for c in &s.children {
            let n = count(c, depth + 1);
            if idx < n {
                return find(c, idx, depth + 1);
            }
            idx -= n;
        }
        None
    }
    find(s, idx, 0)
}

fn rot(p: P, deg: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    (p.0 * c - p.1 * s, p.0 * s + p.1 * c)
}

/// A frame of reference for writing: page, or a group's own coordinates.
#[derive(Clone, Copy)]
struct Frame {
    /// Origin (page mm) and turn (degrees) of the parent's lower-left corner frame.
    pin: P,
    angle: f64,
    half: P,
}

impl Frame {
    const PAGE: Frame = Frame { pin: (0.0, 0.0), angle: 0.0, half: (0.0, 0.0) };

    fn of(g: &Shape) -> Frame {
        Frame { pin: g.pin, angle: g.angle, half: (g.w / 2.0, g.h / 2.0) }
    }

    /// A page point in this frame.
    fn local(&self, p: P) -> P {
        let v = rot((p.0 - self.pin.0, p.1 - self.pin.1), -self.angle);
        (v.0 + self.half.0, v.1 + self.half.1)
    }
}

fn line_pattern(d: Dash) -> String {
    d.visio().to_string()
}

/// The shadow cells: Visio 2000 style pattern and colour, and the shape's own offset (inches).
fn shadow_cells(o: &mut String, st: &Style) {
    match &st.shadow {
        Some(sh) => {
            cell(o, "ShdwPattern", "1");
            cell(o, "ShdwForegnd", &hex(sh.color));
            cell(o, "ShdwForegndTrans", &num(f64::from(sh.transparency) / 100.0));
            cell(o, "ShapeShdwType", "1");
            cell(o, "ShapeShdwOffsetX", &num(sh.dx / IN));
            cell(o, "ShapeShdwOffsetY", &num(sh.dy / IN));
        }
        None => cell(o, "ShdwPattern", "0"),
    }
}

fn arrow(k: EndKind) -> &'static str {
    match k {
        EndKind::None => "0",
        EndKind::Open => "1",
        EndKind::Filled => "4",
        EndKind::Dot => "10",
        EndKind::Bar => "24",
    }
}

fn arrow_size(s: EndSize) -> &'static str {
    match s {
        EndSize::Small => "1",
        EndSize::Medium => "2",
        EndSize::Large => "3",
    }
}

/// The user cell with ShapePilot's own pattern, spacing and angle: Visio has only its own patterns
/// and no spacing.
pub const PATTERN_ROW: &str = "ShapePilotPattern";

/// Line, fill and gradient cells (and the gradient section, returned separately).
fn style_cells(o: &mut String, st: &Style, line_ends: bool, fill: bool) -> String {
    let mut sec = String::new();
    match st.line {
        Some(c) => {
            cell(o, "LineColor", &hex(c));
            cell(o, "LinePattern", &line_pattern(st.dash));
            cell(o, "LineCap", &st.cap.visio().to_string());
        }
        None => cell(o, "LinePattern", "0"),
    }
    cell(o, "LineWeight", &num(st.line_w / IN));
    if line_ends {
        cell(o, "BeginArrow", arrow(st.begin.kind));
        cell(o, "BeginArrowSize", arrow_size(st.begin.size));
        cell(o, "EndArrow", arrow(st.end.kind));
        cell(o, "EndArrowSize", arrow_size(st.end.size));
    }
    if let Some(p) = st.pattern.as_ref().filter(|_| fill) {
        let t = num(f64::from(st.transparency.min(100)) / 100.0);
        cell(o, "FillForegnd", &hex(p.color));
        cell(o, "FillBkgnd", &hex(st.fill.unwrap_or(crate::style::WHITE)));
        cell(o, "FillPattern", &p.visio().to_string());
        cell(o, "FillForegndTrans", &t);
        cell(o, "FillBkgndTrans", if st.fill.is_some() { &t } else { "1" });
        cell(o, "FillGradientEnabled", "0");
        if p.kind != crate::pattern::CUSTOM && crate::pattern::Pattern::from_visio(i64::from(p.visio()), p.color).as_ref() != Some(p) {
            let _ = write!(sec, "<Section N='User'><Row N='{PATTERN_ROW}'><Cell N='Value' V='{}' U='STR'/><Cell N='Prompt' V=''/></Row></Section>", esc(&p.code()));
        }
        return sec;
    }
    match st.fill.filter(|_| fill) {
        Some(c) => {
            cell(o, "FillForegnd", &hex(c));
            cell(o, "FillBkgnd", &hex(c));
            cell(o, "FillPattern", "1");
            cell(o, "FillForegndTrans", &num(f64::from(st.transparency.min(100)) / 100.0));
            if let Some(g) = &st.gradient {
                // Visio's directions: 0 linear, 1–7 radial and 8–12 rectangular from a corner,
                // an edge or the centre.
                let o2 = ((g.origin.0 * 2.0).round() as i64, (g.origin.1 * 2.0).round() as i64);
                let dir = match (g.kind, o2) {
                    (GradKind::Linear, _) => 0,
                    (GradKind::Radial, (2, 0)) => 1,
                    (GradKind::Radial, (0, 0)) => 2,
                    (GradKind::Radial, (1, 0)) => 4,
                    (GradKind::Radial, (1, 2)) => 5,
                    (GradKind::Radial, (2, 2)) => 6,
                    (GradKind::Radial, (0, 2)) => 7,
                    (GradKind::Radial, _) => 3,
                    (GradKind::Rect, (2, 0)) => 8,
                    (GradKind::Rect, (0, 0)) => 9,
                    (GradKind::Rect, (2, 2)) => 11,
                    (GradKind::Rect, (0, 2)) => 12,
                    (GradKind::Rect, (1, 0)) => 4,
                    (GradKind::Rect, (1, 2)) => 5,
                    (GradKind::Rect, _) => 10,
                };
                cell(o, "FillGradientEnabled", "1");
                cell(o, "FillGradientDir", &dir.to_string());
                cell(o, "FillGradientAngle", &num(g.angle.to_radians()));
                cell(o, "RotateGradientWithShape", "1");
                sec.push_str("<Section N='FillGradient'>");
                for (i, (pos, color, trans)) in gradient_stops(g, c).into_iter().enumerate() {
                    let _ = write!(sec, "<Row IX='{i}'>");
                    cell(&mut sec, "GradientStopColor", &hex(color));
                    cell(&mut sec, "GradientStopColorTrans", &num(trans));
                    cell(&mut sec, "GradientStopPosition", &num(pos));
                    sec.push_str("</Row>");
                }
                sec.push_str("</Section>");
            } else {
                cell(o, "FillGradientEnabled", "0");
            }
        }
        None => {
            cell(o, "FillPattern", "0");
            cell(o, "FillGradientEnabled", "0");
        }
    }
    sec
}

/// The stops of a gradient as Visio has them (position, colour, transparency 0–1): the first in
/// the fill colour, and the mix point (balance) as positions, with a half-and-half stop for a
/// two-colour gradient.
pub fn gradient_stops(g: &crate::style::Gradient, first: crate::style::Rgb) -> Vec<(f64, crate::style::Rgb, f64)> {
    let b = if g.balance.is_finite() { g.balance.clamp(0.05, 0.95) } else { 0.5 };
    // Gradient position t' (after the balance) → position on the shape t.
    let back = |t: f64| if t <= 0.5 { t * 2.0 * b } else { b + (t - 0.5) * 2.0 * (1.0 - b) };
    let mut v: Vec<(f64, crate::style::Rgb, f64)> =
        g.stops.iter().enumerate().map(|(i, s)| (back(s.pos), if i == 0 { first } else { s.color }, f64::from(s.transparency.min(100)) / 100.0)).collect();
    if (b - 0.5).abs() > 1e-6 && g.stops.len() == 2 {
        let (c, o) = g.color_at(0.5, first);
        v.insert(1, (b, c, 1.0 - o));
    }
    v
}

/// Text: the text with fields and the Character/Paragraph marks (`marks`: character position and
/// the mark, sorted), and the Field section.
fn text_xml(text: &str, fields: bool, marks: &[(usize, String)], flds: &[(usize, usize, String, String)]) -> (String, String) {
    let mut out = String::from("<Text>");
    let mut sec = String::new();
    let mut n = 0;
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    let mut k = 0;
    loop {
        while let Some((i, m)) = marks.get(k)
            && *i <= at
        {
            out.push_str(m);
            k += 1;
        }
        if at >= chars.len() {
            break;
        }
        // A text field: its value inside <fld>, its formula in the Field section.
        if let Some((_, b, f, fmt)) = flds.iter().find(|(a, b, _, _)| *a == at && *b > at) {
            let b = (*b).min(chars.len());
            let value: String = chars.get(at..b).unwrap_or(&[]).iter().collect();
            let _ = write!(out, "<fld IX='{n}'>{}</fld>", esc(&value));
            if sec.is_empty() {
                sec.push_str("<Section N='Field'>");
            }
            let date = f.to_ascii_uppercase().starts_with("NOW()");
            // The value as shown (Visio shows it until it works the formula out itself); a
            // number as a number.
            let number = value.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite() && !f.contains('"'));
            let _ = write!(sec, "<Row IX='{n}'>");
            match (date, number) {
                (true, _) => {
                    let _ = write!(sec, "<Cell N='Value' V='' U='DATE' F='{}'/>", esc(f));
                }
                (false, Some(x)) => {
                    let _ = write!(sec, "<Cell N='Value' V='{}' F='{}'/>", num(x), esc(f));
                }
                (false, None) => {
                    let _ = write!(sec, "<Cell N='Value' V='{}' U='STR' F='{}'/>", esc(&value), esc(f));
                }
            }
            cell(&mut sec, "Format", fmt);
            cell(&mut sec, "Type", if date { "5" } else if number.is_some() { "2" } else { "0" });
            cell(&mut sec, "UICat", "0");
            cell(&mut sec, "UICod", "0");
            cell(&mut sec, "UIFmt", "0");
            sec.push_str("</Row>");
            n += 1;
            at = b;
            continue;
        }
        let next_fld = flds.iter().filter(|(a, _, _, _)| *a > at).map(|(a, _, _, _)| *a).min().unwrap_or(chars.len());
        let next = marks.get(k).map_or(chars.len(), |(i, _)| (*i).min(chars.len())).min(next_fld).max(at + 1);
        let seg: String = chars.get(at..next).unwrap_or(&[]).iter().collect();
        text_fields(&seg, fields, &mut out, &mut sec, &mut n);
        at = next;
    }
    out.push_str("</Text>");
    if !sec.is_empty() {
        sec.push_str("</Section>");
    }
    (out, sec)
}

/// A piece of text with its fields ({page} …) as Visio fields.
fn text_fields(text: &str, fields: bool, out: &mut String, sec: &mut String, n: &mut usize) {
    let mut rest = text;
    while fields && let Some(a) = rest.find('{') {
        let Some(len) = rest[a..].find('}') else { break };
        let key = &rest[a + 1..a + len];
        let formula = match key {
            "page" => "PAGENAME()",
            "pageno" => "PAGENUMBER()",
            "pages" => "PAGECOUNT()",
            "sheet" => "PAGENUMBER()&\"/\"&PAGECOUNT()",
            _ => {
                out.push_str(&esc(&rest[..a + len + 1]));
                rest = &rest[a + len + 1..];
                continue;
            }
        };
        out.push_str(&esc(&rest[..a]));
        let _ = write!(out, "<fld IX='{n}'/>");
        if sec.is_empty() {
            sec.push_str("<Section N='Field'>");
        }
        let _ = write!(sec, "<Row IX='{n}'>");
        let _ = write!(sec, "<Cell N='Value' V='' U='STR' F='{}'/>", esc(formula));
        cell(sec, "Format", "");
        cell(sec, "Type", "0");
        cell(sec, "UICat", "0");
        cell(sec, "UICod", "0");
        cell(sec, "UIFmt", "0");
        sec.push_str("</Row>");
        *n += 1;
        rest = &rest[a + len + 1..];
    }
    out.push_str(&esc(rest));
}

/// One Character row.
fn char_row(o: &mut String, ix: usize, t: &crate::style::TextStyle, script: crate::rich::Script) {
    let _ = write!(o, "<Row IX='{ix}'>");
    if !t.font.trim().is_empty() {
        cell(o, "Font", t.font.trim());
    }
    cell(o, "Color", &hex(t.color));
    cell(o, "Size", &num(t.size_pt / 72.0));
    let style = i32::from(t.bold) | i32::from(t.italic) << 1 | i32::from(t.underline) << 2;
    cell(o, "Style", &style.to_string());
    cell(o, "Strikethru", if t.strike { "1" } else { "0" });
    let _ = write!(o, "<Cell N='Letterspace' V='{}' U='PT'/>", num(t.size_pt * t.spacing / 100.0 / 72.0));
    cell(o, "Pos", match script {
        crate::rich::Script::Normal => "0",
        crate::rich::Script::Super => "1",
        crate::rich::Script::Sub => "2",
    });
    o.push_str("</Row>");
}

/// One Paragraph row.
fn para_row(o: &mut String, ix: usize, h: HAlign, bullet: bool) {
    let _ = write!(o, "<Row IX='{ix}'>");
    cell(o, "HorzAlign", match h {
        HAlign::Left => "0",
        HAlign::Center => "1",
        HAlign::Right => "2",
    });
    if bullet {
        cell(o, "Bullet", "1");
        cell(o, "BulletStr", "");
        cell(o, "IndFirst", &num(-0.1667));
        cell(o, "IndLeft", &num(0.1667));
    } else {
        cell(o, "Bullet", "0");
    }
    o.push_str("</Row>");
}

/// The Character and Paragraph sections of a text and the marks for [`text_xml`].
fn text_rows(text: &str, t: &crate::style::TextStyle, rich: &crate::rich::Rich) -> (String, Vec<(usize, String)>) {
    use crate::rich::{CharFmt, ParaFmt};
    let len = text.chars().count();
    let mut sec = String::from("<Section N='Character'>");
    char_row(&mut sec, 0, t, crate::rich::Script::Normal);
    let mut rows: Vec<CharFmt> = vec![CharFmt::default()];
    let mut marks: Vec<(usize, String)> = vec![(0, "<cp IX='0'/>".into())];
    let mut last = 0;
    for (a, _, f) in rich.sections(len) {
        let ix = match rows.iter().position(|r| *r == f) {
            Some(i) => i,
            None => {
                rows.push(f.clone());
                char_row(&mut sec, rows.len() - 1, &f.apply(t), f.script());
                rows.len() - 1
            }
        };
        if ix != last {
            // A change at the same place as the last one replaces it (Visio refuses a mark that
            // formats no text).
            if marks.last().is_some_and(|m| m.0 == a) {
                marks.pop();
            }
            if marks.last().is_none_or(|m| m.1 != format!("<cp IX='{ix}'/>")) {
                marks.push((a, format!("<cp IX='{ix}'/>")));
            }
            last = ix;
        }
    }
    sec.push_str("</Section><Section N='Paragraph'>");
    para_row(&mut sec, 0, t.halign, false);
    let mut prows: Vec<ParaFmt> = vec![ParaFmt::default()];
    let mut plast = 0;
    marks.push((0, "<pp IX='0'/>".into()));
    for (k, (a, _)) in crate::rich::para_ranges(text).into_iter().enumerate() {
        let f = rich.para(k);
        let ix = match prows.iter().position(|r| *r == f) {
            Some(i) => i,
            None => {
                prows.push(f.clone());
                para_row(&mut sec, prows.len() - 1, f.halign.unwrap_or(t.halign), f.bullet);
                prows.len() - 1
            }
        };
        if ix != plast {
            if let Some(i) = marks.iter().rposition(|m| m.0 == a && m.1.starts_with("<pp ")) {
                marks.remove(i);
            }
            marks.push((a, format!("<pp IX='{ix}'/>")));
            plast = ix;
        }
    }
    sec.push_str("</Section>");
    marks.sort_by_key(|m| m.0);
    (sec, marks)
}

/// The Hyperlink section: the shape's links and those on parts of its text.
fn links_xml(links: &[crate::rich::Hyperlink]) -> String {
    if links.is_empty() {
        return String::new();
    }
    let mut o = String::from("<Section N='Hyperlink'>");
    for (i, l) in links.iter().enumerate().take(100) {
        let _ = write!(o, "<Row N='Row_{}'>", i + 1);
        for (n, v) in [("Description", &l.text), ("Address", &l.address), ("SubAddress", &l.page), ("ExtraInfo", &String::new()), ("Frame", &String::new())] {
            let _ = write!(o, "<Cell N='{n}' V='{}' U='STR'/>", esc(v));
        }
        cell(&mut o, "SortKey", &(i + 1).to_string());
        let _ = write!(o, "<Cell N='NewWindow' V='0' U='BOOL'/><Cell N='Default' V='{}' U='BOOL'/><Cell N='Invisible' V='0' U='BOOL'/>", i32::from(i == 0));
        o.push_str("</Row>");
    }
    o.push_str("</Section>");
    o
}

/// Write shape `s` (page-placed) in frame `fr` (the page or its group).
fn shape_xml(w: &mut PageW<'_, '_>, o: &mut String, s: &Shape, fr: Frame, page_path: &str, depth: usize) {
    if depth > crate::shapes::MAX_DEPTH {
        return;
    }
    let Some(&vid) = w.ids.get(&s.id) else { return };
    w.rep.shapes += 1;
    let st = &s.style;
    let one_d = s.kind == Kind::Line || s.link.is_some();
    let group = s.kind == Kind::Group;
    let picture = s.image.as_ref().filter(|p| media::get(&p.id).is_some());
    let foreign = s.foreign.as_ref().filter(|f| media::get(&f.data).is_some());
    let ty = if group {
        "Group"
    } else if picture.is_some() || foreign.is_some() {
        "Foreign"
    } else {
        "Shape"
    };
    let sid = |v: Option<u32>| v.filter(|x| STYLE_IDS.with(|ids| ids.borrow().contains(x))).map_or(0, style_vid);
    // Its name (made unique on the page with the ID, as Visio does).
    let name = s.name.as_deref().map(str::trim).filter(|n| !n.is_empty()).map(|n| {
        let n: String = n.chars().take(200).collect();
        if w.names.contains(&n.to_lowercase()) { format!("{n}.{vid}") } else { n }
    });
    let name_attr = match name {
        Some(n) => {
            w.names.insert(n.to_lowercase());
            format!(" NameU='{0}' Name='{0}'", esc(&n))
        }
        None => String::new(),
    };
    let _ = write!(o, "<Shape ID='{vid}'{name_attr} Type='{ty}' LineStyle='{}' FillStyle='{}' TextStyle='{}'>", sid(s.styles.line), sid(s.styles.fill), sid(s.styles.text));
    sheet_cells(o, s);
    let mut secs = String::new();
    // Placement. A 1-D shape (line, connector) runs from its begin to its end.
    let (w_mm, h_mm, angle, outline_local): (f64, f64, f64, Vec<P>);
    if one_d {
        let pts = s.outline();
        let (a, b) = (pts.first().copied().unwrap_or(s.pin), pts.last().copied().unwrap_or(s.pin));
        let (la, lb) = (fr.local(a), fr.local(b));
        let len = (lb.0 - la.0).hypot(lb.1 - la.1);
        let ang = (lb.1 - la.1).atan2(lb.0 - la.0).to_degrees();
        let mid = ((la.0 + lb.0) / 2.0, (la.1 + lb.1) / 2.0);
        cell(o, "PinX", &w.len(mid.0));
        cell(o, "PinY", &w.len(mid.1));
        cell(o, "Width", &w.len(len));
        cell(o, "Height", "0");
        cell_f(o, "LocPinX", &w.len(len / 2.0), "Width*0.5");
        cell_f(o, "LocPinY", "0", "Height*0.5");
        cell(o, "Angle", &num(ang.to_radians()));
        // The points in the shape's own coordinates (from its begin, along it).
        let own = |p: P| {
            let l = fr.local(p);
            let v = rot((l.0 - la.0, l.1 - la.1), -ang);
            (v.0, v.1)
        };
        outline_local = pts.iter().map(|p| own(*p)).collect();
        (w_mm, h_mm, angle) = (len, 0.0, ang);
        // Begin and end, glued where the connector is.
        let begin = s.link.as_ref().and_then(|l| l.begin.as_ref()).filter(|g| g.line.is_none() && g.on.is_none() && w.ids.contains_key(&g.shape));
        let end = s.link.as_ref().and_then(|l| l.end.as_ref()).filter(|g| g.line.is_none() && g.on.is_none() && w.ids.contains_key(&g.shape));
        for (which, p, g) in [("Begin", la, begin), ("End", lb, end)] {
            match g.and_then(|g| glue_formula(w, s, g)) {
                Some((fx, fy)) => {
                    cell_f(o, &format!("{which}X"), &w.len(p.0), &fx);
                    cell_f(o, &format!("{which}Y"), &w.len(p.1), &fy);
                }
                None => {
                    cell(o, &format!("{which}X"), &w.len(p.0));
                    cell(o, &format!("{which}Y"), &w.len(p.1));
                }
            }
        }
        if let Some(l) = &s.link {
            w.rep.connectors += 1;
            cell(o, "ObjType", "2");
            let (style, ext) = match l.route {
                Route::Ortho => ("1", "1"),
                Route::Straight => ("2", "1"),
                Route::Curve => ("2", "2"),
            };
            cell(o, "ShapeRouteStyle", style);
            cell(o, "ConLineRouteExt", ext);
            cell(o, "ConFixedCode", "0");
            // Jumps: 0 as the page says, 1 never, 2 always.
            cell(o, "ConLineJumpCode", match l.jumps {
                crate::route::Tri::Page => "0",
                crate::route::Tri::Never => "1",
                crate::route::Tri::Always => "2",
            });
            for (from, glue_ref) in [("Begin", &l.begin), ("End", &l.end)] {
                let Some(g) = glue_ref else { continue };
                // Visio glues neither to lines nor onto other connectors.
                if g.line.is_some() || g.on.is_some() {
                    w.rep.loose += 1;
                    continue;
                }
                let Some(target) = w.ids.get(&g.shape).copied() else { continue };
                let (cellname, part) = if from == "Begin" { ("BeginX", 9) } else { ("EndX", 12) };
                let to = connect_target(w, s, g);
                let (to_cell, to_part, to_sheet) = match to {
                    Some((sheet, i)) => (format!("Connections.X{}", i + 1), 100 + i, sheet),
                    None => ("PinX".to_string(), 3, target),
                };
                let _ = write!(
                    w.connects,
                    "<Connect FromSheet='{vid}' FromCell='{cellname}' FromPart='{part}' ToSheet='{to_sheet}' ToCell='{to_cell}' ToPart='{to_part}'/>"
                );
            }
        }
    } else {
        let l = fr.local(s.pin);
        cell(o, "PinX", &w.len(l.0));
        cell(o, "PinY", &w.len(l.1));
        cell(o, "Width", &w.len(s.w));
        cell(o, "Height", &w.len(s.h));
        cell_f(o, "LocPinX", &w.len(s.w / 2.0), "Width*0.5");
        cell_f(o, "LocPinY", &w.len(s.h / 2.0), "Height*0.5");
        let ang = s.angle - fr.angle;
        cell(o, "Angle", &num(ang.to_radians()));
        (w_mm, h_mm, angle) = (s.w, s.h, ang);
        outline_local = s.outline().iter().map(|p| {
            let v = s.to_local(*p);
            (v.0 + s.w / 2.0, v.1 + s.h / 2.0)
        }).collect();
    }
    let _ = angle;
    cell(o, "FlipX", "0");
    cell(o, "FlipY", "0");
    if !s.stuck.is_empty() {
        w.rep.loose += 1;
    }
    // Pictures and kept data: the whole picture and its place in the box.
    let crop = picture.map(|p| p.crop).or_else(|| foreign.map(|f| f.crop));
    if let Some(c) = crop {
        let (vw, vh) = ((1.0 - c[0] - c[2]).max(0.01), (1.0 - c[1] - c[3]).max(0.01));
        let (iw, ih) = (w_mm / vw, h_mm / vh);
        cell(o, "ImgOffsetX", &w.len(-c[0] * iw));
        cell(o, "ImgOffsetY", &w.len(-c[1] * ih));
        cell(o, "ImgWidth", &w.len(iw));
        cell(o, "ImgHeight", &w.len(ih));
    }
    // Format.
    let closed = match s.kind {
        Kind::Poly => s.closed,
        Kind::Arc | Kind::Line => false,
        _ => true,
    };
    if !group && picture.is_none() && foreign.is_none() {
        secs.push_str(&style_cells(o, st, one_d || !closed, closed));
        if s.kind == Kind::Rect {
            cell(o, "Rounding", &w.len(if s.chamfered() { 0.0 } else { s.corner_radius() }));
        }
    } else if picture.is_some() || foreign.is_some() {
        match st.line {
            Some(c) if picture.is_some() => {
                cell(o, "LineColor", &hex(c));
                cell(o, "LinePattern", &line_pattern(st.dash));
                cell(o, "LineWeight", &num(st.line_w / IN));
            }
            _ => cell(o, "LinePattern", "0"),
        }
        cell(o, "FillPattern", "0");
    } else {
        cell(o, "LinePattern", "0");
        cell(o, "FillPattern", "0");
    }
    shadow_cells(o, st);
    // Text.
    let label = foreign.map(|f| f.label.as_str()).unwrap_or("");
    let text = if s.text == label { "" } else { s.text.as_str() };
    let mut text_xml_out = None;
    if !text.trim().is_empty() {
        let t = &st.text;
        let f = s.text_frame();
        let own = |p: P| {
            if one_d {
                let pts = s.outline();
                let a = fr.local(pts.first().copied().unwrap_or(s.pin));
                let l = fr.local(p);
                rot((l.0 - a.0, l.1 - a.1), -angle_of(s, fr))
            } else {
                let v = s.to_local(p);
                (v.0 + s.w / 2.0, v.1 + s.h / 2.0)
            }
        };
        let c = own(f.c);
        let tw = if t.wrap { f.w } else { f.w.max(text.lines().map(|l| l.chars().count()).max().unwrap_or(0) as f64 * t.size_pt * crate::style::MM_PER_PT * 0.6) };
        // A text that does not wrap gets a wider block so Visio does not wrap it; the block grows
        // away from the side the text is aligned to, so the text starts where ShapePilot draws it.
        let base = if one_d { angle_of(s, fr) } else { s.angle };
        let grow = match t.halign {
            HAlign::Left => (tw - f.w) / 2.0,
            HAlign::Right => -(tw - f.w) / 2.0,
            HAlign::Center => 0.0,
        };
        let d = rot((grow, 0.0), f.angle - base);
        cell(o, "TxtPinX", &w.len(c.0 + d.0));
        cell(o, "TxtPinY", &w.len(c.1 + d.1));
        cell(o, "TxtWidth", &w.len(tw));
        cell(o, "TxtHeight", &w.len(f.h));
        cell_f(o, "TxtLocPinX", &w.len(tw / 2.0), "TxtWidth*0.5");
        cell_f(o, "TxtLocPinY", &w.len(f.h / 2.0), "TxtHeight*0.5");
        cell(o, "TxtAngle", &num((f.angle - base).to_radians()));
        cell(o, "VerticalAlign", match t.valign {
            VAlign::Top => "0",
            VAlign::Middle => "1",
            VAlign::Bottom => "2",
        });
        for m in ["LeftMargin", "RightMargin", "TopMargin", "BottomMargin"] {
            cell(o, m, &num(t.margin / IN));
        }
        match t.bg {
            Some(c) => cell(o, "TextBkgnd", &hex(c)),
            None => cell(o, "TextBkgnd", "0"),
        }
        let (rows, marks) = text_rows(text, t, &s.rich);
        secs.push_str(&rows);
        // Fields Visio can work out go as fields; the others as their text.
        let flds: Vec<(usize, usize, String, String)> =
            s.rich.fields(text.chars().count()).into_iter().filter_map(|(a, b, f)| crate::formula::to_visio(&f.formula).map(|v| (a, b, v, f.format))).collect();
        let (tx, fsec) = text_xml(text, w.fields, &marks, &flds);
        secs.push_str(&fsec);
        text_xml_out = Some(tx);
    }
    secs.push_str(&links_xml(&s.rich.all_links()));
    // Geometry.
    if !group && picture.is_none() && foreign.is_none() {
        secs.push_str(&geometry(w, s, &outline_local, w_mm, h_mm, closed, one_d));
        // Holes: more sections of the same shape (Visio fills them together, so they stay open).
        if !one_d {
            for (k, h) in s.hole_paths().iter().enumerate() {
                let local: Vec<P> = h
                    .iter()
                    .map(|p| {
                        let v = s.to_local(*p);
                        (v.0 + s.w / 2.0, v.1 + s.h / 2.0)
                    })
                    .collect();
                let sec = geometry(w, s, &local, w_mm, h_mm, true, false);
                secs.push_str(&sec.replacen("<Section N='Geometry' IX='0'>", &format!("<Section N='Geometry' IX='{}'>", k + 1), 1));
            }
        }
    }
    // Connection points (2-D shapes).
    if !one_d {
        let pts = s.conn_local();
        if !pts.is_empty() {
            secs.push_str("<Section N='Connection'>");
            for (i, f) in pts.iter().enumerate().take(1000) {
                let (fx, fy) = (f.0 + 0.5, f.1 + 0.5);
                let _ = write!(secs, "<Row T='Connection' IX='{i}'>");
                cell_f(&mut secs, "X", &w.len(fx * w_mm), &format!("Width*{}", num(fx)));
                cell_f(&mut secs, "Y", &w.len(fy * h_mm), &format!("Height*{}", num(fy)));
                cell(&mut secs, "DirX", "0");
                cell(&mut secs, "DirY", "0");
                cell(&mut secs, "Type", "0");
                cell(&mut secs, "AutoGen", "0");
                secs.push_str("</Row>");
            }
            secs.push_str("</Section>");
        }
    }
    // Shape data.
    if !s.data.is_empty() {
        secs.push_str("<Section N='Property'>");
        for d in s.data.iter().take(500) {
            let name: String = d.name.chars().filter(|c| c.is_alphanumeric() || *c == '_').collect();
            let name = if name.is_empty() { "Row".to_string() } else { name };
            let _ = write!(secs, "<Row N='{}'>", esc(&name));
            let (v, u) = data_value(d);
            match u {
                Some(u) => {
                    let _ = write!(secs, "<Cell N='Value' V='{}' U='{u}'/>", esc(&v));
                }
                None => cell(&mut secs, "Value", &v),
            }
            cell(&mut secs, "Prompt", &d.prompt);
            cell(&mut secs, "Label", &d.label);
            cell(&mut secs, "Format", &d.format);
            cell(&mut secs, "Type", &d.kind.clamp(0, 7).to_string());
            cell(&mut secs, "Invisible", if d.invisible { "1" } else { "0" });
            secs.push_str("</Row>");
        }
        secs.push_str("</Section>");
    }
    o.push_str(&secs);
    for (n, v) in [("Data1", &s.special.data1), ("Data2", &s.special.data2), ("Data3", &s.special.data3)] {
        if !v.is_empty() {
            let _ = write!(o, "<{n}>{}</{n}>", esc(v));
        }
    }
    // The picture or kept data itself.
    if let Some(p) = picture
        && let Some((path, kind)) = w.pkg.item(&p.id, None, w.rep)
    {
        w.rep.pictures += 1;
        let rid = w.rel(&path, kind, page_path);
        let comp = match path.rsplit('.').next().unwrap_or("") {
            "png" => " CompressionType='PNG'",
            "jpeg" => " CompressionType='JPEG'",
            "gif" => " CompressionType='GIF'",
            _ => "",
        };
        let _ = write!(o, "<ForeignData ForeignType='Bitmap'{comp}><Rel r:id='{rid}'/></ForeignData>");
    } else if let Some(f) = foreign
        && let Some((path, kind)) = w.pkg.item(&f.data, f.preview.as_deref(), w.rep)
    {
        w.rep.foreign += 1;
        let rid = w.rel(&path, kind, page_path);
        o.push_str("<ForeignData");
        for (k, v) in &f.attrs {
            let _ = write!(o, " {}='{}'", esc(k), esc(v));
        }
        let _ = write!(o, "><Rel r:id='{rid}'/></ForeignData>");
    }
    if let Some(t) = text_xml_out {
        o.push_str(&t);
    }
    if group {
        o.push_str("<Shapes>");
        let inner = Frame::of(s);
        for c in s.members() {
            shape_xml(w, o, &c, inner, page_path, depth + 1);
        }
        o.push_str("</Shapes>");
    }
    o.push_str("</Shape>");
}

/// Visio ids of the styles written (ours plus this), and which of ours exist.
const STYLE_BASE: u32 = 1000;

/// The Visio id of one of our styles (above the ids Visio itself uses; kept when already there).
fn style_vid(id: u32) -> u32 {
    if id >= STYLE_BASE { id } else { id + STYLE_BASE }
}

thread_local! {
    static STYLE_IDS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Protection, layers and behaviour of a shape as its own cells.
fn sheet_cells(o: &mut String, s: &Shape) {
    let l = s.lock;
    for (n, on) in [("LockWidth", l.width), ("LockHeight", l.height), ("LockAspect", l.aspect), ("LockMoveX", l.x), ("LockMoveY", l.y), ("LockRotate", l.rotate), ("LockBegin", l.begin), ("LockEnd", l.end), ("LockTextEdit", l.text), ("LockFormat", l.format), ("LockDelete", l.delete), ("LockSelect", l.select)] {
        if on {
            cell(o, n, "1");
        }
    }
    if !s.layers.is_empty() {
        let m: Vec<String> = s.layers.iter().map(u32::to_string).collect();
        let _ = write!(o, "<Cell N='LayerMember' V='{}'/>", m.join(";"));
    }
    let b = &s.behavior;
    if !b.handles {
        cell(o, "NoObjHandles", "1");
    }
    if s.kind == crate::shapes::Kind::Group {
        cell(o, "SelectMode", match b.group_select {
            crate::sheet::GroupSelect::GroupOnly => "0",
            crate::sheet::GroupSelect::GroupFirst => "1",
            crate::sheet::GroupSelect::MembersFirst => "2",
        });
        if !b.group_text {
            cell(o, "IsTextEditTarget", "0");
        }
    }
    let f = match &b.double_click {
        crate::sheet::DoubleClick::Nothing => Some("0".to_string()),
        crate::sheet::DoubleClick::OpenGroup => Some("OPENGROUPWIN()".to_string()),
        crate::sheet::DoubleClick::Page(p) => Some(format!("GOTOPAGE(\"{}\")", p.replace('"', ""))),
        _ => None,
    };
    if let Some(f) = f {
        let _ = write!(o, "<Cell N='EventDblClick' V='0' F='{}'/>", esc(&f));
    }
}

/// The angle of a 1-D shape in frame `fr` (degrees).
fn angle_of(s: &Shape, fr: Frame) -> f64 {
    let pts = s.outline();
    let (a, b) = (fr.local(pts.first().copied().unwrap_or(s.pin)), fr.local(pts.last().copied().unwrap_or(s.pin)));
    (b.1 - a.1).atan2(b.0 - a.0).to_degrees()
}

/// The sheet and connection point a glued end goes to; `None` for a dynamic end (the shape).
fn connect_target(w: &PageW<'_, '_>, _s: &Shape, g: &Glue) -> Option<(u32, usize)> {
    if g.dynamic {
        return None;
    }
    let (owner, i) = *w.owners.get(&(g.shape, g.point))?;
    Some((*w.ids.get(&owner)?, i))
}

/// Formulas that keep a glued end on its point in Visio.
fn glue_formula(w: &PageW<'_, '_>, s: &Shape, g: &Glue) -> Option<(String, String)> {
    match connect_target(w, s, g) {
        Some((sheet, i)) => {
            let f = format!("PAR(PNT(Sheet.{sheet}!Connections.X{n},Sheet.{sheet}!Connections.Y{n}))", n = i + 1);
            Some((f.clone(), f))
        }
        None => None,
    }
}

/// The Geometry section: boxes as rectangles (rounded by the Rounding cell), ellipses as
/// ellipses, everything else as the points of its outline.
fn geometry(w: &PageW<'_, '_>, s: &Shape, pts: &[P], w_mm: f64, h_mm: f64, closed: bool, one_d: bool) -> String {
    let mut g = String::from("<Section N='Geometry' IX='0'>");
    cell(&mut g, "NoFill", if closed && s.style.filled() && !one_d { "0" } else { "1" });
    cell(&mut g, "NoLine", if s.style.line.is_some() { "0" } else { "1" });
    cell(&mut g, "NoShow", "0");
    cell(&mut g, "NoSnap", "0");
    let row = |g: &mut String, ix: usize, t: &str, x: (String, Option<String>), y: (String, Option<String>)| {
        let _ = write!(g, "<Row T='{t}' IX='{ix}'>");
        match x.1 {
            Some(f) => cell_f(g, "X", &x.0, &f),
            None => cell(g, "X", &x.0),
        }
        match y.1 {
            Some(f) => cell_f(g, "Y", &y.0, &f),
            None => cell(g, "Y", &y.0),
        }
        g.push_str("</Row>");
    };
    match s.kind {
        Kind::Rect | Kind::Text if !one_d && !s.chamfered() => {
            let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)];
            for (i, (fx, fy)) in corners.iter().enumerate() {
                let fxs = |v: f64| if v == 0.0 { "Width*0".to_string() } else { "Width*1".to_string() };
                let fys = |v: f64| if v == 0.0 { "Height*0".to_string() } else { "Height*1".to_string() };
                row(&mut g, i + 1, if i == 0 { "MoveTo" } else { "LineTo" }, (w.len(fx * w_mm), Some(fxs(*fx))), (w.len(fy * h_mm), Some(fys(*fy))));
            }
        }
        Kind::Ellipse => {
            g.push_str("<Row T='Ellipse' IX='1'>");
            cell_f(&mut g, "X", &w.len(w_mm / 2.0), "Width*0.5");
            cell_f(&mut g, "Y", &w.len(h_mm / 2.0), "Height*0.5");
            cell_f(&mut g, "A", &w.len(w_mm), "Width*1");
            cell_f(&mut g, "B", &w.len(h_mm / 2.0), "Height*0.5");
            cell_f(&mut g, "C", &w.len(w_mm / 2.0), "Width*0.5");
            cell_f(&mut g, "D", &w.len(h_mm), "Height*1");
            g.push_str("</Row>");
        }
        _ => {
            let mut list: Vec<P> = pts.to_vec();
            if closed && !one_d && list.len() > 2 && list.first() != list.last() {
                list.push(list[0]);
            }
            // Points as parts of the size, so they follow when the shape is resized in Visio
            // (lines and connectors: plain values, Visio places them).
            for (i, p) in list.iter().enumerate().take(100_000) {
                let t = if i == 0 { "MoveTo" } else { "LineTo" };
                if one_d || w_mm.abs() < 1e-9 || h_mm.abs() < 1e-9 {
                    row(&mut g, i + 1, t, (w.len(p.0), None), (w.len(p.1), None));
                } else {
                    let (fx, fy) = (p.0 / w_mm, p.1 / h_mm);
                    row(&mut g, i + 1, t, (w.len(p.0), Some(format!("Width*{}", num(fx)))), (w.len(p.1), Some(format!("Height*{}", num(fy)))));
                }
            }
        }
    }
    g.push_str("</Section>");
    g
}

/// The glued points of a page's connectors and who has them.
fn glue_owners(shapes: &[Shape]) -> HashMap<(u64, usize), (u64, usize)> {
    let mut out = HashMap::new();
    for s in shapes {
        let Some(l) = &s.link else { continue };
        for g in [&l.begin, &l.end].into_iter().flatten() {
            if g.dynamic || g.line.is_some() || g.on.is_some() {
                continue;
            }
            if let Some(t) = shapes.iter().find(|t| t.id == g.shape)
                && let Some(o) = point_owner(t, g.point)
            {
                out.insert((g.shape, g.point), o);
            }
        }
    }
    out
}

/// A guide as a Visio guide shape (horizontal or vertical).
fn guide_xml(o: &mut String, id: u32, at: f64, vertical: bool, u: f64) {
    let _ = write!(o, "<Shape ID='{id}' Type='Guide' LineStyle='0' FillStyle='0' TextStyle='0'>");
    let v = num(at * u);
    if vertical {
        cell(o, "PinX", &v);
        cell(o, "PinY", "0");
        cell(o, "Angle", &num(std::f64::consts::FRAC_PI_2));
    } else {
        cell(o, "PinX", "0");
        cell(o, "PinY", &v);
        cell(o, "Angle", "0");
    }
    for n in ["Width", "Height", "LocPinX", "LocPinY"] {
        cell(o, n, "0");
    }
    o.push_str("<Section N='Geometry' IX='0'>");
    cell(o, "NoFill", "1");
    cell(o, "NoLine", "0");
    o.push_str("<Row T='InfiniteLine' IX='1'>");
    cell(o, "X", "0");
    cell(o, "Y", "0");
    cell(o, "A", "1");
    cell(o, "B", "0");
    o.push_str("</Row></Section></Shape>");
}

/// The page sheet: size, scale, orientation.
fn page_sheet(set: &PageSettings) -> (String, f64) {
    let (w, h) = set.size_mm();
    let (paper, drawing) = (f64::from(set.scale.0.max(1e-6)), f64::from(set.scale.1.max(1e-6)));
    // Drawing units per paper unit.
    let k = drawing / paper;
    let k = if k.is_finite() && k > 1e-6 && k < 1e6 { k } else { 1.0 };
    let mut o = String::from("<PageSheet LineStyle='0' FillStyle='0' TextStyle='0'>");
    cell(&mut o, "PageWidth", &num(f64::from(w) / IN * k));
    cell(&mut o, "PageHeight", &num(f64::from(h) / IN * k));
    cell(&mut o, "ShdwOffsetX", "0.1181102362204724");
    cell(&mut o, "ShdwOffsetY", "-0.1181102362204724");
    let _ = write!(o, "<Cell N='PageScale' V='{}' U='MM'/>", num(1.0 / IN));
    let _ = write!(o, "<Cell N='DrawingScale' V='{}' U='MM'/>", num(k / IN));
    // A fixed size as set (ISO, US or own), never "as the printer" or growing with the drawing.
    cell(&mut o, "DrawingSizeType", match set.format {
        crate::page::PaperFormat::Custom => "3",
        crate::page::PaperFormat::Letter | crate::page::PaperFormat::Legal => "2",
        _ => "5",
    });
    cell(&mut o, "DrawingResizeType", "2");
    cell(&mut o, "DrawingScaleType", if (k - 1.0).abs() < 1e-9 { "0" } else { "3" });
    cell(&mut o, "InhibitSnap", "0");
    cell(&mut o, "PrintPageOrientation", if w > h { "2" } else { "1" });
    // Crossings: which lines jump (0 none, 1 horizontal, 2 vertical) and how (0 arc, 1 gap).
    let r = &set.routing;
    let code = match (r.jump, r.jump_horizontal) {
        (crate::route::JumpStyle::None, _) => "0",
        (_, true) => "1",
        (_, false) => "2",
    };
    cell(&mut o, "LineJumpCode", code);
    cell(&mut o, "LineJumpStyle", if r.jump == crate::route::JumpStyle::Gap { "1" } else { "0" });
    if !set.layers.list.is_empty() {
        o.push_str("<Section N='Layer'>");
        for l in &set.layers.list {
            let _ = write!(o, "<Row IX='{}'>", l.id);
            cell(&mut o, "Name", &l.name);
            cell(&mut o, "NameUniv", &l.name);
            match l.color {
                Some(c) => cell(&mut o, "Color", &hex(c)),
                None => cell(&mut o, "Color", "255"),
            }
            cell(&mut o, "ColorTrans", &num(f64::from(l.transparency) / 100.0));
            for (n, on) in [("Status", false), ("Visible", l.visible), ("Print", l.print), ("Active", set.layers.active == Some(l.id)), ("Lock", l.locked), ("Snap", l.snap), ("Glue", l.glue)] {
                cell(&mut o, n, if on { "1" } else { "0" });
            }
            o.push_str("</Row>");
        }
        o.push_str("</Section>");
    }
    o.push_str("</PageSheet>");
    (o, k / IN)
}

/// One page's contents and its relationships.
/// Sprungverbinder become two separate lines (Visio has nothing like them): the drawing stays,
/// the connection is lost.
fn split_hops(shapes: &[Shape]) -> Vec<Shape> {
    let mut next = max_id(shapes);
    let mut out = Vec::with_capacity(shapes.len());
    for s in shapes {
        let Some(pieces) = crate::glue::hop_pieces(s) else {
            out.push(s.clone());
            continue;
        };
        for (a, b, h) in pieces {
            next += 1;
            let mut l = Shape::line(next, a, b);
            l.style = s.style.clone();
            l.style.begin = h.begin;
            l.style.end = h.end;
            l.style.shadow = s.style.shadow.clone();
            l.text = h.text.clone();
            l.layers = s.layers.clone();
            out.push(l);
        }
    }
    out
}

/// The highest id on the page, members of groups included.
fn max_id(shapes: &[Shape]) -> u64 {
    shapes.iter().map(|s| s.id.max(max_id(&s.children))).max().unwrap_or(0)
}

/// Every shape (members of groups included) with an id of its own: a second shape with an id
/// already seen gets a new one, so no two shapes end up with the same Visio ID (Visio would
/// drop the second). What is glued keeps going to the first.
fn unique_ids(shapes: &mut [Shape]) {
    fn walk(shapes: &mut [Shape], seen: &mut std::collections::HashSet<u64>, next: &mut u64) {
        for s in shapes {
            if !seen.insert(s.id) {
                *next += 1;
                s.id = *next;
                seen.insert(s.id);
            }
            walk(&mut s.children, seen, next);
        }
    }
    let mut next = max_id(shapes);
    walk(shapes, &mut std::collections::HashSet::new(), &mut next);
}

fn page_xml(pkg: &mut Pkg<'_>, rep: &mut ExportReport, set: &PageSettings, shapes: &[Shape], page_path: &str, fields: bool) -> (String, String) {
    let mut split = split_hops(shapes);
    unique_ids(&mut split);
    let shapes = split.as_slice();
    let (_, u) = page_sheet(set);
    let mut w = PageW { pkg, rep, u, ids: HashMap::new(), next: 0, rels: Vec::new(), connects: String::new(), fields, owners: glue_owners(shapes), names: std::collections::HashSet::new() };
    for s in shapes {
        w.assign(s);
    }
    let mut o = format!("<?xml version='1.0' encoding='utf-8' ?>\n<PageContents xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'><Shapes>");
    for s in shapes {
        let mut x = String::new();
        shape_xml(&mut w, &mut x, s, Frame::PAGE, page_path, 0);
        o.push_str(&link_master(&mut w, s, x, page_path));
    }
    // Guides.
    let guides = if fields { Vec::new() } else { set.guides.clone() };
    for g in guides.iter().take(1000) {
        w.next += 1;
        guide_xml(&mut o, w.next, f64::from(g.pos), g.vertical, u);
        w.rep.guides += 1;
    }
    if !fields {
        w.rep.lines_dropped += set.clines.len() + set.crosses.len();
    }
    o.push_str("</Shapes>");
    if !w.connects.is_empty() {
        let _ = write!(o, "<Connects>{}</Connects>", w.connects);
    }
    o.push_str("</PageContents>");
    let mut rels = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>");
    for (i, (t, kind)) in w.rels.iter().enumerate() {
        let base = if *kind == "master" { VREL } else { REL };
        let _ = write!(rels, "<Relationship Id='rId{}' Type='{base}/{kind}' Target='{}'/>", i + 1, esc(t));
    }
    rels.push_str("</Relationships>");
    let has_rels = !w.rels.is_empty();
    (o, if has_rels { rels } else { String::new() })
}

// ---------------------------------------------------------------------------------------------
// Masters (1.15.6)

/// A master's shape as written in its master part: its id there, the elements of its sheet and
/// its members.
#[derive(Clone, Debug, Default)]
struct RefShape {
    id: u32,
    body: Vec<String>,
    children: Vec<RefShape>,
}

/// The masters written: our master id → Visio master id, part path and its shape; the connector
/// master.
#[derive(Clone, Debug, Default)]
struct MasterSet {
    by_id: HashMap<String, (u32, String, RefShape)>,
    connector: Option<(u32, String, RefShape)>,
}

thread_local! {
    static MASTERS: std::cell::RefCell<MasterSet> = std::cell::RefCell::new(MasterSet::default());
}

/// The top-level elements of an XML fragment (as written here: no comments, no `<` in values).
fn elements(x: &str) -> Vec<String> {
    let b = x.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let start = i;
        let mut depth = 0i32;
        loop {
            let Some(rel) = x[i..].find('>') else { return out };
            let tag = &x[i..i + rel + 1];
            if tag.starts_with("</") {
                depth -= 1;
            } else if !tag.ends_with("/>") {
                depth += 1;
            }
            i += rel + 1;
            if depth <= 0 {
                break;
            }
            match x[i..].find('<') {
                Some(n) => i += n,
                None => return out,
            }
        }
        out.push(x[start..i].to_string());
    }
    out
}

/// A `<Shape …>…</Shape>` split into its opening tag and its body elements.
fn split_shape(x: &str) -> Option<(String, Vec<String>)> {
    let open_end = x.find('>')?;
    let inner = x.get(open_end + 1..x.len().checked_sub("</Shape>".len())?)?;
    Some((x[..=open_end].to_string(), elements(inner)))
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}='");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('\'')?;
    Some(&tag[at..at + end])
}

/// The opening tag of an element.
fn head(el: &str) -> &str {
    el.find('>').map_or(el, |e| &el[..=e])
}

fn tag_name(el: &str) -> &str {
    el.trim_start_matches('<').split([' ', '>', '/']).next().unwrap_or("")
}

/// What identifies a body element: cells by name, sections by name and index.
fn key(el: &str) -> String {
    let h = head(el);
    let t = tag_name(el);
    match t {
        "Cell" => format!("Cell:{}", attr(h, "N").unwrap_or("")),
        "Section" => format!("Section:{}:{}", attr(h, "N").unwrap_or(""), attr(h, "IX").unwrap_or("")),
        _ => t.to_string(),
    }
}

fn ref_shape(x: &str) -> Option<RefShape> {
    let (open, body) = split_shape(x)?;
    let id = attr(&open, "ID").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut children = Vec::new();
    let mut own = Vec::new();
    for el in body {
        if tag_name(&el) == "Shapes" {
            let inner = el.get("<Shapes>".len()..el.len().saturating_sub("</Shapes>".len())).unwrap_or("");
            for c in elements(inner) {
                children.push(ref_shape(&c)?);
            }
        } else {
            own.push(el);
        }
    }
    Some(RefShape { id, body: own, children })
}

/// The rows of a section by index or name.
fn row_keys(sec: &str) -> Vec<(String, String)> {
    let inner = sec.find('>').map_or("", |e| &sec[e + 1..]);
    let inner = inner.strip_suffix("</Section>").unwrap_or(inner);
    elements(inner)
        .into_iter()
        .filter(|r| tag_name(r) == "Row")
        .filter_map(|r| {
            let h = head(&r);
            let t = attr(h, "T").unwrap_or("").to_string();
            attr(h, "IX").map(|ix| (format!("IX='{ix}'"), t.clone())).or_else(|| attr(h, "N").map(|n| (format!("N='{n}'"), t)))
        })
        .collect()
}

/// A shape written on a page, made an instance of the master `r`: only what differs from the
/// master stays. `None` when it does not fit the master well enough (then it stays standalone).
fn as_instance(x: &str, r: &RefShape, attr_text: &str) -> Option<String> {
    let (open, body) = split_shape(x)?;
    let (mut own, mut kids) = (Vec::new(), Vec::new());
    for el in body {
        if tag_name(&el) == "Shapes" {
            let inner = el.get("<Shapes>".len()..el.len().saturating_sub("</Shapes>".len())).unwrap_or("").to_string();
            kids = elements(&inner);
        } else {
            own.push(el);
        }
    }
    if kids.len() != r.children.len() {
        return None;
    }
    let keys: Vec<String> = own.iter().map(|e| key(e)).collect();
    // Every cell of the master must be written again (a missing one would come from the master).
    for m in &r.body {
        let k = key(m);
        if (k.starts_with("Cell:") || k == "ForeignData") && !keys.contains(&k) {
            return None;
        }
    }
    let mut out = open.replacen('>', &format!(" {attr_text}>"), 1);
    if open.ends_with("/>") {
        return None;
    }
    for el in &own {
        let k = key(el);
        let same = r.body.iter().find(|m| key(m) == k);
        match same {
            Some(m) if *m == *el && tag_name(el) != "ForeignData" => {}
            Some(m) if tag_name(el) == "Section" => {
                // Rows of the master's section that this one does not have go.
                let mine = row_keys(el);
                let mut extra = String::new();
                for (rk, t) in row_keys(m) {
                    if !mine.iter().any(|x| x.0 == rk) {
                        let t = if t.is_empty() { String::new() } else { format!(" T='{t}'") };
                        let _ = write!(extra, "<Row{t} {rk} Del='1'/>");
                    }
                }
                match el.strip_suffix("</Section>") {
                    Some(body) => {
                        out.push_str(body);
                        out.push_str(&extra);
                        out.push_str("</Section>");
                    }
                    None => out.push_str(el),
                }
            }
            _ => out.push_str(el),
        }
    }
    // Sections of the master this one does not have; a text it does not have.
    for m in &r.body {
        let k = key(m);
        if keys.contains(&k) {
            continue;
        }
        let h = head(m);
        match tag_name(m) {
            "Section" if ["Geometry", "Connection", "Property", "Hyperlink"].contains(&attr(h, "N").unwrap_or("")) => {
                let ix = attr(h, "IX").map(|v| format!(" IX='{v}'")).unwrap_or_default();
                let _ = write!(out, "<Section N='{}'{ix} Del='1'/>", attr(h, "N").unwrap_or(""));
            }
            "Text" => out.push_str("<Text/>"),
            _ => {}
        }
    }
    if !kids.is_empty() {
        out.push_str("<Shapes>");
        for (c, rc) in kids.iter().zip(&r.children) {
            out.push_str(&as_instance(c, rc, &format!("MasterShape='{}'", rc.id))?);
        }
        out.push_str("</Shapes>");
    }
    out.push_str("</Shape>");
    Some(out)
}

/// A page shape written as `x`: as an instance of its master (or of the connector master), if
/// it fits one.
fn link_master(w: &mut PageW<'_, '_>, s: &Shape, x: String, page_path: &str) -> String {
    let found = MASTERS.with(|m| {
        let m = m.borrow();
        match &s.master {
            Some(id) => m.by_id.get(id).cloned(),
            None if s.link.is_some() => m.connector.clone(),
            None => None,
        }
    });
    let Some((vid, path, r)) = found else { return x };
    match as_instance(&x, &r, &format!("Master='{vid}'")) {
        Some(inst) => {
            w.rel(&path, "master", page_path);
            inst
        }
        None => x,
    }
}

/// The connector master's shape: a straight dynamic connector one inch long.
fn connector_master() -> Shape {
    let mut s = Shape::line(1, (0.0, 0.0), (IN, 0.0));
    s.link = Some(crate::glue::Link::default());
    s
}

/// Write the master parts (masters.xml and one part each); true if there are any. Remembers them
/// for the pages.
fn write_masters(pkg: &mut Pkg<'_>, masters: &[crate::stencil::Master], connectors: bool, overrides: &mut Vec<(String, &'static str)>) -> bool {
    let mut set = MasterSet::default();
    let mut list: Vec<(String, String, Shape, bool)> = masters.iter().filter(|m| m.shape.frame.is_none()).map(|m| (m.id.clone(), m.name.clone(), m.shape.clone(), false)).collect();
    if connectors {
        list.push((String::new(), "Dynamic connector".into(), connector_master(), true));
    }
    if list.is_empty() {
        MASTERS.with(|m| *m.borrow_mut() = set);
        return false;
    }
    let mut xml = format!("<?xml version='1.0' encoding='utf-8' ?>\n<Masters xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'>");
    let mut rels = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>");
    let mut scratch = ExportReport::default();
    for (n, (id, name, shape, is_conn)) in list.into_iter().enumerate() {
        let vid = u32::try_from(n + 1).unwrap_or(u32::MAX);
        let path = format!("visio/masters/master{vid}.xml");
        // The master's own page: as large as the shape, the shape in its middle.
        let (bw, bh) = if shape.kind == Kind::Line || shape.link.is_some() {
            let (a, b) = shape.ends();
            (((b.0 - a.0).abs()).max(1.0), ((b.1 - a.1).abs()).max(1.0))
        } else {
            (shape.w.max(1.0), shape.h.max(1.0))
        };
        let mut sh = shape;
        sh.shift((bw / 2.0 - sh.pin.0, bh / 2.0 - sh.pin.1));
        sh.link = sh.link.map(|l| crate::glue::Link { begin: None, end: None, ..l });
        let set_page = PageSettings { format: crate::page::PaperFormat::Custom, landscape: false, custom_mm: (bw as f32, bh as f32), scale: (1.0, 1.0), ..PageSettings::default() };
        let (sheet, u) = page_sheet(&set_page);
        let mut one = [sh];
        unique_ids(&mut one);
        let mut w = PageW { pkg: &mut *pkg, rep: &mut scratch, u, ids: HashMap::new(), next: 0, rels: Vec::new(), connects: String::new(), fields: false, owners: HashMap::new(), names: std::collections::HashSet::new() };
        w.assign(&one[0]);
        let mut sx = String::new();
        shape_xml(&mut w, &mut sx, &one[0], Frame::PAGE, &path, 0);
        let part_rels = w.rels.clone();
        let content = format!("<?xml version='1.0' encoding='utf-8' ?>\n<MasterContents xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'><Shapes>{sx}</Shapes></MasterContents>");
        pkg.parts.push((path.clone(), content.into_bytes()));
        if !part_rels.is_empty() {
            let mut pr = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>");
            for (i, (t, kind)) in part_rels.iter().enumerate() {
                let _ = write!(pr, "<Relationship Id='rId{}' Type='{REL}/{kind}' Target='{}'/>", i + 1, esc(t));
            }
            pr.push_str("</Relationships>");
            pkg.parts.push((format!("visio/masters/_rels/master{vid}.xml.rels"), pr.into_bytes()));
        }
        overrides.push((format!("/{path}"), "application/vnd.ms-visio.master+xml"));
        let name: String = name.chars().take(200).collect();
        let match_name = if is_conn { "1" } else { "0" };
        let _ = write!(
            xml,
            "<Master ID='{vid}' NameU='{nm}' Name='{nm}' Prompt='' IconSize='1' AlignName='2' MatchByName='{match_name}' IconUpdate='1' PatternFlags='0' Hidden='0' MasterType='2'>{sheet}<Rel r:id='rId{vid}'/></Master>",
            nm = esc(&name)
        );
        let _ = write!(rels, "<Relationship Id='rId{vid}' Type='{VREL}/master' Target='master{vid}.xml'/>");
        if let Some(r) = ref_shape(&sx) {
            if is_conn {
                set.connector = Some((vid, path, r));
            } else {
                set.by_id.insert(id, (vid, path, r));
            }
        }
    }
    xml.push_str("</Masters>");
    rels.push_str("</Relationships>");
    pkg.parts.push(("visio/masters/masters.xml".into(), xml.into_bytes()));
    pkg.parts.push(("visio/masters/_rels/masters.xml.rels".into(), rels.into_bytes()));
    overrides.push(("/visio/masters/masters.xml".into(), "application/vnd.ms-visio.masters+xml"));
    MASTERS.with(|m| *m.borrow_mut() = set);
    true
}

/// Write a Visio drawing. `to_png` turns pictures Visio cannot read (WebP, TIFF) into PNG.
pub fn export_vsdx(pages: &[OutPage<'_>], backs: &[OutBack], to_png: &dyn Fn(&[u8]) -> Option<Vec<u8>>) -> Result<(Vec<u8>, ExportReport), String> {
    export_vsdx_doc(pages, backs, &[], false, to_png)
}

/// As [`export_vsdx`], with the drawing's styles and whether they are protected.
pub fn export_vsdx_doc(pages: &[OutPage<'_>], backs: &[OutBack], styles: &[crate::sheet::StyleDef], protect: bool, to_png: &dyn Fn(&[u8]) -> Option<Vec<u8>>) -> Result<(Vec<u8>, ExportReport), String> {
    export_vsdx_masters(pages, backs, styles, protect, &[], to_png)
}

/// As [`export_vsdx_doc`], with the masters of the document stencil (frames left out: they stay
/// background pages).
pub fn export_vsdx_masters(
    pages: &[OutPage<'_>],
    backs: &[OutBack],
    styles: &[crate::sheet::StyleDef],
    protect: bool,
    masters: &[crate::stencil::Master],
    to_png: &dyn Fn(&[u8]) -> Option<Vec<u8>>,
) -> Result<(Vec<u8>, ExportReport), String> {
    STYLE_IDS.with(|ids| *ids.borrow_mut() = styles.iter().map(|s| s.id).collect());
    // Visio glues to connection points only: other glued places become some.
    let pointed: Vec<Option<Vec<Shape>>> = pages.iter().map(|p| crate::glue::places_as_points(p.shapes)).collect();
    let pages: Vec<OutPage<'_>> = pages.iter().zip(&pointed).map(|(p, v)| OutPage { name: p.name, settings: p.settings, shapes: v.as_deref().unwrap_or(p.shapes), background: p.background }).collect();
    let pages = pages.as_slice();
    if pages.is_empty() {
        return Err("keine Seiten".into());
    }
    let mut rep = ExportReport::default();
    let mut pkg = Pkg { parts: Vec::new(), items: HashMap::new(), exts: Vec::new(), to_png };
    let mut overrides = Vec::new();
    let connectors = pages.iter().any(|p| p.shapes.iter().any(|s| s.link.is_some())) || backs.iter().any(|b| b.shapes.iter().any(|s| s.link.is_some()));
    let has_masters = write_masters(&mut pkg, masters, connectors, &mut overrides);
    let mut pages_xml = format!("<?xml version='1.0' encoding='utf-8' ?>\n<Pages xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'>");
    let mut pages_rels = String::from("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'>");
    // Foreground pages first (ids 0…), then the background pages.
    let fore = pages.len();
    let mut n = 0;
    for (i, p) in pages.iter().enumerate() {
        n += 1;
        let path = format!("visio/pages/page{n}.xml");
        let (content, rels) = page_xml(&mut pkg, &mut rep, p.settings, p.shapes, &path, false);
        let (sheet, _) = page_sheet(p.settings);
        let back = p.background.filter(|b| *b < backs.len()).map(|b| format!(" BackPage='{}'", fore + b)).unwrap_or_default();
        let _ = write!(pages_xml, "<Page ID='{i}' NameU='{nm}' Name='{nm}'{back}>{sheet}<Rel r:id='rId{n}'/></Page>", nm = esc(p.name));
        let _ = write!(pages_rels, "<Relationship Id='rId{n}' Type='{VREL}/page' Target='page{n}.xml'/>");
        pkg.parts.push((path.clone(), content.into_bytes()));
        if !rels.is_empty() {
            pkg.parts.push((format!("visio/pages/_rels/page{n}.xml.rels"), rels.into_bytes()));
        }
        overrides.push((format!("/{path}"), "application/vnd.ms-visio.page+xml"));
        rep.pages += 1;
    }
    for (b, bp) in backs.iter().enumerate() {
        n += 1;
        let path = format!("visio/pages/page{n}.xml");
        let (content, rels) = page_xml(&mut pkg, &mut rep, &bp.settings, &bp.shapes, &path, true);
        let (sheet, _) = page_sheet(&bp.settings);
        let _ = write!(pages_xml, "<Page ID='{}' NameU='{nm}' Name='{nm}' Background='1'>{sheet}<Rel r:id='rId{n}'/></Page>", fore + b, nm = esc(&bp.name));
        let _ = write!(pages_rels, "<Relationship Id='rId{n}' Type='{VREL}/page' Target='page{n}.xml'/>");
        pkg.parts.push((path.clone(), content.into_bytes()));
        if !rels.is_empty() {
            pkg.parts.push((format!("visio/pages/_rels/page{n}.xml.rels"), rels.into_bytes()));
        }
        overrides.push((format!("/{path}"), "application/vnd.ms-visio.page+xml"));
    }
    pages_xml.push_str("</Pages>");
    pages_rels.push_str("</Relationships>");
    pkg.parts.push(("visio/pages/pages.xml".into(), pages_xml.into_bytes()));
    pkg.parts.push(("visio/pages/_rels/pages.xml.rels".into(), pages_rels.into_bytes()));
    overrides.push(("/visio/pages/pages.xml".into(), "application/vnd.ms-visio.pages+xml"));
    pkg.parts.push(("visio/document.xml".into(), document_xml(styles, protect).into_bytes()));
    overrides.push(("/visio/document.xml".into(), "application/vnd.ms-visio.drawing.main+xml"));
    pkg.parts.push((
        "visio/_rels/document.xml.rels".into(),
        format!("<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{VREL}/pages' Target='pages/pages.xml'/><Relationship Id='rId2' Type='{VREL}/windows' Target='windows.xml'/>{}</Relationships>", if has_masters { format!("<Relationship Id='rId3' Type='{VREL}/masters' Target='masters/masters.xml'/>") } else { String::new() }).into_bytes(),
    ));
    // Visio refuses a package without the window part (error 271), although the format calls it optional.
    pkg.parts.push(("visio/windows.xml".into(), windows_xml().into_bytes()));
    overrides.push(("/visio/windows.xml".into(), "application/vnd.ms-visio.windows+xml"));
    pkg.parts.push((
        "_rels/.rels".into(),
        format!(
            "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Relationships xmlns='http://schemas.openxmlformats.org/package/2006/relationships'><Relationship Id='rId1' Type='{VREL}/document' Target='visio/document.xml'/><Relationship Id='rId2' Type='http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties' Target='docProps/core.xml'/><Relationship Id='rId3' Type='{REL}/extended-properties' Target='docProps/app.xml'/></Relationships>"
        )
        .into_bytes(),
    ));
    pkg.parts.push((
        "docProps/core.xml".into(),
        b"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<cp:coreProperties xmlns:cp='http://schemas.openxmlformats.org/package/2006/metadata/core-properties' xmlns:dc='http://purl.org/dc/elements/1.1/'><dc:creator>ShapePilot</dc:creator></cp:coreProperties>".to_vec(),
    ));
    overrides.push(("/docProps/core.xml".into(), "application/vnd.openxmlformats-package.core-properties+xml"));
    pkg.parts.push((
        "docProps/app.xml".into(),
        b"<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Properties xmlns='http://schemas.openxmlformats.org/officeDocument/2006/extended-properties'><Application>ShapePilot</Application></Properties>".to_vec(),
    ));
    overrides.push(("/docProps/app.xml".into(), "application/vnd.openxmlformats-officedocument.extended-properties+xml"));
    // Content types.
    let mut ct = String::from(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes'?>\n<Types xmlns='http://schemas.openxmlformats.org/package/2006/content-types'><Default Extension='rels' ContentType='application/vnd.openxmlformats-package.relationships+xml'/><Default Extension='xml' ContentType='application/xml'/>",
    );
    for e in &pkg.exts {
        let t = match e.as_str() {
            "png" => "image/png",
            "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "bmp" => "image/bmp",
            "emf" => "image/x-emf",
            "wmf" => "image/x-wmf",
            "bin" | "dat" => "application/vnd.openxmlformats-officedocument.oleObject",
            "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "xlsm" => "application/vnd.ms-excel.sheet.macroEnabled.12",
            "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "vsdx" => "application/vnd.ms-visio.drawing",
            _ => "application/octet-stream",
        };
        let _ = write!(ct, "<Default Extension='{e}' ContentType='{t}'/>");
    }
    for (part, t) in &overrides {
        let _ = write!(ct, "<Override PartName='{part}' ContentType='{t}'/>");
    }
    ct.push_str("</Types>");
    // The package.
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    z.start_file("[Content_Types].xml", opt).map_err(|e| e.to_string())?;
    z.write_all(ct.as_bytes()).map_err(|e| e.to_string())?;
    for (name, bytes) in &pkg.parts {
        z.start_file(name.as_str(), opt).map_err(|e| e.to_string())?;
        z.write_all(bytes).map_err(|e| e.to_string())?;
    }
    let cur = z.finish().map_err(|e| e.to_string())?;
    Ok((cur.into_inner(), rep))
}

/// The document part: settings and the one style every shape uses (all values on the shapes).
fn document_xml(styles: &[crate::sheet::StyleDef], protect: bool) -> String {
    let protect = u8::from(protect);
    let mut o = format!(
        "<?xml version='1.0' encoding='utf-8' ?>\n<VisioDocument xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'><DocumentSettings TopPage='0' DefaultTextStyle='0' DefaultLineStyle='0' DefaultFillStyle='0' DefaultGuideStyle='0'><GlueSettings>9</GlueSettings><SnapSettings>65847</SnapSettings><SnapExtensions>34</SnapExtensions><SnapAngles/><DynamicGridEnabled>1</DynamicGridEnabled><ProtectStyles>{protect}</ProtectStyles><ProtectShapes>0</ProtectShapes><ProtectMasters>0</ProtectMasters><ProtectBkgnds>0</ProtectBkgnds></DocumentSettings><FaceNames><FaceName NameU='Calibri'/><FaceName NameU='Arial'/></FaceNames><StyleSheets><StyleSheet ID='0' NameU='No Style' IsCustomNameU='1' Name='No Style' IsCustomName='1'>"
    );
    for pair in NO_STYLE.split(';') {
        let Some((n, v)) = pair.split_once('=') else { continue };
        if NO_FORMULA.contains(&n) {
            cell_f(&mut o, n, v, "No Formula");
        } else {
            cell(&mut o, n, v);
        }
    }
    o.push_str("<Section N='Character'><Row IX='0'>");
    for (n, v) in [("Font", "Calibri"), ("Color", "#000000"), ("Style", "0"), ("Case", "0"), ("Pos", "0"), ("FontScale", "1"), ("Size", "0.1666666666666667"), ("DblUnderline", "0"), ("Overline", "0"), ("Strikethru", "0"), ("DoubleStrikethrough", "0"), ("Letterspace", "0"), ("ColorTrans", "0"), ("AsianFont", "0"), ("ComplexScriptFont", "0"), ("ComplexScriptSize", "-1"), ("LangID", "de-DE")] {
        cell(&mut o, n, v);
    }
    o.push_str("</Row></Section><Section N='Paragraph'><Row IX='0'>");
    for (n, v) in [("IndFirst", "0"), ("IndLeft", "0"), ("IndRight", "0"), ("SpLine", "-1.2"), ("SpBefore", "0"), ("SpAfter", "0"), ("HorzAlign", "1"), ("Bullet", "0"), ("BulletStr", ""), ("BulletFont", "0"), ("BulletFontSize", "-1"), ("TextPosAfterBullet", "0"), ("Flags", "0")] {
        cell(&mut o, n, v);
    }
    o.push_str("</Row></Section><Section N='Tabs'><Row IX='0'/></Section></StyleSheet>");
    // The drawing's styles; what a style does not set comes from the one it builds on.
    for d in styles.iter().take(1000) {
        let parent = d.based_on.filter(|b| styles.iter().any(|x| x.id == *b)).map_or(0, style_vid);
        let own = style_vid(d.id);
        let _ = write!(o, "<StyleSheet ID='{own}' NameU='{n}' IsCustomNameU='1' Name='{n}' IsCustomName='1' LineStyle='{parent}' FillStyle='{parent}' TextStyle='{parent}'>", n = esc(&d.name));
        if d.line || d.fill {
            let mut x = String::new();
            let _ = style_cells(&mut x, &d.style, d.line, d.fill);
            o.push_str(&x);
        }
        if d.text {
            o.push_str("<Section N='Character'>");
            char_row(&mut o, 0, &d.style.text, crate::rich::Script::Normal);
            o.push_str("</Section><Section N='Paragraph'>");
            para_row(&mut o, 0, d.style.text.halign, false);
            o.push_str("</Section>");
        }
        o.push_str("</StyleSheet>");
    }
    o.push_str("</StyleSheets>");
    // The document sheet, as every file saved by Visio has one.
    o.push_str("<DocumentSheet NameU='TheDoc' IsCustomNameU='1' Name='TheDoc' IsCustomName='1' LineStyle='0' FillStyle='0' TextStyle='0'>");
    for (n, v) in [("OutputFormat", "0"), ("LockPreview", "0"), ("AddMarkup", "0"), ("ViewMarkup", "0"), ("PreviewQuality", "0"), ("PreviewScope", "0"), ("DocLangID", "de-DE")] {
        cell(&mut o, n, v);
    }
    for n in ["DocLockReplace", "NoCoauth", "DocLockDuplicatePage"] {
        let _ = write!(o, "<Cell N='{n}' V='0' U='BOOL'/>");
    }
    o.push_str("</DocumentSheet></VisioDocument>");
    o
}

/// The window part: one drawing window on the first page, zoomed to fit the page.
fn windows_xml() -> String {
    format!(
        "<?xml version='1.0' encoding='utf-8' ?>\n<Windows ClientWidth='1600' ClientHeight='900' xmlns='{NS}' xmlns:r='{NS_R}' xml:space='preserve'><Window ID='0' WindowType='Drawing' WindowState='1073741824' WindowLeft='-8' WindowTop='-31' WindowWidth='1616' WindowHeight='939' ContainerType='Page' Page='0' ViewScale='-1' ViewCenterX='5.8' ViewCenterY='4.1'><ShowRulers>1</ShowRulers><ShowGrid>1</ShowGrid><ShowPageBreaks>1</ShowPageBreaks><ShowGuides>1</ShowGuides><ShowConnectionPoints>1</ShowConnectionPoints><GlueSettings>9</GlueSettings><SnapSettings>65847</SnapSettings><SnapExtensions>34</SnapExtensions><SnapAngles/><DynamicGridEnabled>1</DynamicGridEnabled><TabSplitterPos>0.5</TabSplitterPos></Window></Windows>"
    )
}

/// Cells of the default style that hold "No Formula".
const NO_FORMULA: [&str; 20] = [
    "BegTrigger", "EndTrigger", "TheData", "TheText", "EventDblClick", "EventXFMod", "EventDrop", "EventMultiDrop", "PageWidth", "PageHeight", "ShdwOffsetX", "ShdwOffsetY",
    "DrawingSizeType", "DrawingScaleType", "InhibitSnap", "UIVisibility", "ShdwType", "ShdwObliqueAngle", "ShdwScaleFactor", "DrawingResizeType",
];

/// Visio's own defaults for the base style (name=value;…).
const NO_STYLE: &str = concat!(
    "EnableLineProps=1;EnableFillProps=1;EnableTextProps=1;HideForApply=0;LineWeight=0.01041666666666667;LineColor=#000000;LinePattern=1;",
    "Rounding=0;EndArrowSize=2;BeginArrow=0;EndArrow=0;LineCap=0;BeginArrowSize=2;LineColorTrans=0;CompoundType=0;FillForegnd=#FFFFFF;",
    "FillBkgnd=#000000;FillPattern=1;ShdwForegnd=#000000;ShdwPattern=0;FillForegndTrans=0;FillBkgndTrans=0;ShdwForegndTrans=0;ShapeShdwType=0;",
    "ShapeShdwOffsetX=0;ShapeShdwOffsetY=0;ShapeShdwObliqueAngle=0;ShapeShdwScaleFactor=1;ShapeShdwBlur=0;ShapeShdwShow=0;LeftMargin=0;",
    "RightMargin=0;TopMargin=0;BottomMargin=0;VerticalAlign=1;TextBkgnd=0;DefaultTabStop=0.5905511811023622;TextDirection=0;TextBkgndTrans=0;",
    "LockWidth=0;LockHeight=0;LockMoveX=0;LockMoveY=0;LockAspect=0;LockDelete=0;LockBegin=0;LockEnd=0;LockRotate=0;LockCrop=0;LockVtxEdit=0;",
    "LockTextEdit=0;LockFormat=0;LockGroup=0;LockCalcWH=0;LockSelect=0;LockCustProp=0;LockFromGroupFormat=0;LockThemeColors=0;LockThemeEffects=0;",
    "LockThemeConnectors=0;LockThemeFonts=0;LockThemeIndex=0;LockReplace=0;LockVariation=0;NoObjHandles=0;NonPrinting=0;NoCtlHandles=0;",
    "NoAlignBox=0;UpdateAlignBox=0;HideText=0;DynFeedback=0;GlueType=0;WalkPreference=0;BegTrigger=0;EndTrigger=0;ObjType=0;Comment=;",
    "IsDropSource=0;NoLiveDynamics=0;LocalizeMerge=0;NoProofing=0;Calendar=0;LangID=de-DE;ShapeKeywords=;DropOnPageScale=1;TheData=0;TheText=0;",
    "EventDblClick=0;EventXFMod=0;EventDrop=0;EventMultiDrop=0;HelpTopic=;Copyright=;LayerMember=;XRulerDensity=32;YRulerDensity=32;",
    "XRulerOrigin=0;YRulerOrigin=0;XGridDensity=8;YGridDensity=8;XGridSpacing=0;YGridSpacing=0;XGridOrigin=0;YGridOrigin=0;Gamma=1;Contrast=0.5;",
    "Brightness=0.5;Sharpen=0;Blur=0;Denoise=0;Transparency=0;SelectMode=1;DisplayMode=2;IsDropTarget=0;IsSnapTarget=1;IsTextEditTarget=1;",
    "DontMoveChildren=0;ShapePermeableX=0;ShapePermeableY=0;ShapePermeablePlace=0;Relationships=0;ShapeFixedCode=0;ShapePlowCode=0;",
    "ShapeRouteStyle=0;ShapePlaceStyle=0;ConFixedCode=0;ConLineJumpCode=0;ConLineJumpStyle=0;ConLineJumpDirX=0;ConLineJumpDirY=0;",
    "ShapePlaceFlip=0;ConLineRouteExt=0;ShapeSplit=0;ShapeSplittable=0;DisplayLevel=0;ResizePage=0;EnableGrid=0;DynamicsOff=0;CtrlAsInput=0;",
    "AvoidPageBreaks=0;PlaceStyle=0;RouteStyle=0;PlaceDepth=0;PlowCode=0;LineJumpCode=1;LineJumpStyle=0;PageLineJumpDirX=0;PageLineJumpDirY=0;",
    "LineToNodeX=0.09842519685039369;LineToNodeY=0.09842519685039369;BlockSizeX=0.1968503937007874;BlockSizeY=0.1968503937007874;",
    "AvenueSizeX=0.2952755905511811;AvenueSizeY=0.2952755905511811;LineToLineX=0.09842519685039369;LineToLineY=0.09842519685039369;",
    "LineJumpFactorX=0.66666666666667;LineJumpFactorY=0.66666666666667;LineAdjustFrom=0;LineAdjustTo=0;PlaceFlip=0;LineRouteExt=0;",
    "PageShapeSplit=0;PageLeftMargin=0.25;PageRightMargin=0.25;PageTopMargin=0.25;PageBottomMargin=0.25;ScaleX=1;ScaleY=1;PagesX=1;PagesY=1;",
    "CenterX=0;CenterY=0;OnPage=0;PrintGrid=0;PrintPageOrientation=1;PaperKind=9;PaperSource=7;QuickStyleLineColor=100;QuickStyleFillColor=100;",
    "QuickStyleShadowColor=100;QuickStyleFontColor=100;QuickStyleLineMatrix=100;QuickStyleFillMatrix=100;QuickStyleEffectsMatrix=100;",
    "QuickStyleFontMatrix=100;QuickStyleType=0;QuickStyleVariation=0;LineGradientDir=0;LineGradientAngle=1.5707963267949;FillGradientDir=0;",
    "FillGradientAngle=1.5707963267949;LineGradientEnabled=0;FillGradientEnabled=0;RotateGradientWithShape=1;UseGroupGradient=0;BevelTopType=0;",
    "BevelTopWidth=0;BevelTopHeight=0;BevelBottomType=0;BevelBottomWidth=0;BevelBottomHeight=0;BevelDepthColor=1;BevelDepthSize=0;",
    "BevelContourColor=0;BevelContourSize=0;BevelMaterialType=0;BevelLightingType=0;BevelLightingAngle=0;RotationXAngle=0;RotationYAngle=0;",
    "RotationZAngle=0;RotationType=0;Perspective=0;DistanceFromGround=0;KeepTextFlat=0;ReflectionTrans=0;ReflectionSize=0;ReflectionDist=0;",
    "ReflectionBlur=0;GlowColor=1;GlowColorTrans=0;GlowSize=0;SoftEdgesSize=0;SketchSeed=0;SketchEnabled=0;SketchAmount=5;",
    "SketchLineWeight=0.04166666666666666;SketchLineChange=0.14;SketchFillChange=0.1;ColorSchemeIndex=0;EffectSchemeIndex=0;",
    "ConnectorSchemeIndex=0;FontSchemeIndex=0;ThemeIndex=0;VariationColorIndex=0;VariationStyleIndex=0;EmbellishmentIndex=0;",
    "ReplaceLockShapeData=0;ReplaceLockText=0;ReplaceLockFormat=0;PageWidth=0;PageHeight=0;ShdwOffsetX=0;ShdwOffsetY=0;DrawingSizeType=0;",
    "DrawingScaleType=0;InhibitSnap=0;UIVisibility=0;ShdwType=0;ShdwObliqueAngle=0;ShdwScaleFactor=0;DrawingResizeType=0",
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glue::Link;
    use crate::style::{Gradient, WHITE};

    fn page_with_everything() -> Vec<Shape> {
        let mut rect = Shape::from_drag(1, Kind::Rect, (20.0, 40.0), (60.0, 60.0));
        rect.style.fill = Some([200, 220, 240]);
        rect.style.gradient = Some(Gradient { balance: 0.7, ..Gradient::two(WHITE, [0, 0, 200]) });
        rect.text = "Server & <Rack>".into();
        rect.style.dash = crate::style::Dash::DashDashDot;
        rect.style.cap = crate::style::LineCap::Flat;
        rect.style.shadow = Some(crate::style::Shadow { color: [10, 20, 30], dx: 3.0, dy: -1.5, transparency: 40 });
        rect.data = vec![crate::shapes::DataField { name: "Hostname".into(), label: "Host".into(), value: "srv01".into(), ..Default::default() }];
        let ell = Shape::from_drag(2, Kind::Ellipse, (120.0, 40.0), (150.0, 60.0));
        // A connector from the right of the box to the left of the ellipse.
        let mut con = Shape::line(3, (60.0, 50.0), (120.0, 50.0));
        con.style.end.kind = EndKind::Filled;
        con.link = Some(Link { route: Route::Straight, begin: Some(Glue::point(1, 1)), end: Some(Glue::point(2, 3)), mid: None, bulge: None, ..Link::default() });
        let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&[0, 0, 0, 40, 0, 0, 0, 20, 7, 7]);
        let id = media::put(png).unwrap_or_default();
        let mut pic = Shape::from_drag(4, Kind::Rect, (20.0, 100.0), (60.0, 120.0));
        pic.image = Some(media::Picture { crop: [0.25, 0.0, 0.0, 0.0], ..media::Picture::new(&id, (40, 20)) });
        pic.style.fill = None;
        pic.style.line = None;
        let a = Shape::from_drag(5, Kind::Rect, (100.0, 100.0), (110.0, 110.0));
        let b = Shape::from_drag(6, Kind::Ellipse, (120.0, 100.0), (130.0, 110.0));
        let g = Shape::group(7, vec![a, b]);
        let mut ring = Shape::poly_with_holes(8, &[(150.0, 10.0), (190.0, 10.0), (190.0, 40.0), (150.0, 40.0)], &[vec![(160.0, 20.0), (180.0, 20.0), (170.0, 30.0)]]);
        ring.style.fill = Some([200, 0, 0]);
        vec![rect, ell, con, pic, g, ring]
    }

    #[test]
    fn a_chamfered_box_goes_out_as_a_polygon() {
        let set = PageSettings::default();
        let mut s = Shape::from_drag(1, Kind::Rect, (10.0, 10.0), (60.0, 30.0));
        s.style.radius = 5.0;
        s.style.bevel = true;
        let want = s.outline();
        let shapes = vec![s];
        let pages = [OutPage { name: "Seite-1", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx_doc(&pages, &[], &[], true, &|_| None) else { panic!("exported") };
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &set, "Bild") else { panic!("imported") };
        let got = d.pages[0].shapes[0].outline();
        assert_eq!(got.len(), 8, "{got:?}");
        assert!(want.iter().all(|w| got.iter().any(|g| (g.0 - w.0).hypot(g.1 - w.1) < 1e-3)), "{got:?}");
        assert!(d.pages[0].shapes[0].style.radius < 1e-9);
    }

    #[test]
    fn every_shape_gets_its_own_visio_id() {
        let r = |id, x: f64| Shape::from_drag(id, Kind::Rect, (x, 0.0), (x + 1.0, 1.0));
        let g = Shape::group(5, vec![r(7, 0.0), r(9, 2.0)]);
        let mut c = Shape::line(3, (20.0, 0.0), (40.0, 0.0));
        c.link = Some(crate::glue::Link { hop: Some(crate::glue::Hop::default()), ..Default::default() });
        let mut v = split_hops(&[c, g, r(7, 50.0)]);
        unique_ids(&mut v);
        fn all(v: &[Shape], out: &mut Vec<u64>) {
            for s in v {
                out.push(s.id);
                all(&s.children, out);
            }
        }
        let mut ids = Vec::new();
        all(&v, &mut ids);
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!((n, ids.len()), (6, 6), "two hop lines, a group of two and one more: all different");
    }

    #[test]
    fn page_sheet_carries_crossings() {
        let mut set = PageSettings::default();
        assert!(page_sheet(&set).0.contains("<Cell N='LineJumpCode' V='1'/>"), "horizontal arcs by default");
        set.routing.jump_horizontal = false;
        set.routing.jump = crate::route::JumpStyle::Gap;
        let o = page_sheet(&set).0;
        assert!(o.contains("<Cell N='LineJumpCode' V='2'/>") && o.contains("<Cell N='LineJumpStyle' V='1'/>"), "{o}");
        set.routing.jump = crate::route::JumpStyle::None;
        assert!(page_sheet(&set).0.contains("<Cell N='LineJumpCode' V='0'/>"));
    }

    fn part(bytes: &[u8], name: &str) -> String {
        let mut z = zip::ZipArchive::new(Cursor::new(bytes)).unwrap_or_else(|_| panic!("zip"));
        let mut out = String::new();
        if let Ok(mut f) = z.by_name(name) {
            let _ = std::io::Read::read_to_string(&mut f, &mut out);
        }
        out
    }

    fn shape_of(page: &str, id: u32) -> String {
        let start = page.find(&format!("<Shape ID='{id}'")).unwrap_or(0);
        let end = page[start..].find("</Shape>").map_or(page.len(), |e| start + e);
        page[start..end].to_string()
    }

    #[test]
    fn shapes_from_masters_refer_to_them() {
        let mut pump = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        pump.text = "Pumpe".into();
        let mut locked = pump.clone();
        locked.lock.aspect = true;
        let masters = [
            crate::stencil::Master { id: "pump".into(), name: "Pumpe".into(), shape: pump.clone() },
            crate::stencil::Master { id: "valve".into(), name: "Ventil".into(), shape: Shape::from_drag(0, Kind::Ellipse, (0.0, 0.0), (8.0, 8.0)) },
            crate::stencil::Master { id: "locked".into(), name: "Fest".into(), shape: locked },
        ];
        let mut a = pump.clone();
        a.id = 1;
        a.master = Some("pump".into());
        a.shift((50.0, 50.0));
        let mut b = pump.clone();
        b.id = 2;
        b.master = Some("pump".into());
        b.w = 40.0;
        b.shift((100.0, 80.0));
        // Made from a master with a locked aspect, but unlocked: stays standalone.
        let mut c = pump.clone();
        c.id = 3;
        c.master = Some("locked".into());
        c.shift((150.0, 50.0));
        let set = PageSettings::default();
        let shapes = vec![a, b, c];
        let pages = [OutPage { name: "P", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx_masters(&pages, &[], &[], false, &masters, &|_| None) else { panic!("exported") };
        let mx = part(&bytes, "visio/masters/masters.xml");
        assert!(mx.contains("NameU='Pumpe'") && mx.contains("NameU='Ventil'") && mx.contains("NameU='Fest'"), "{mx}");
        assert!(part(&bytes, "[Content_Types].xml").contains("application/vnd.ms-visio.master+xml"));
        assert!(part(&bytes, "visio/_rels/document.xml.rels").contains("masters/masters.xml"));
        let page = part(&bytes, "visio/pages/page1.xml");
        let (sa, sb, sc) = (shape_of(&page, 1), shape_of(&page, 2), shape_of(&page, 3));
        assert!(sa.contains("Master='1'") && !sa.contains("N='Width'") && !sa.contains("<Text>") && sa.contains("N='PinX'"), "{sa}");
        assert!(!sa.contains("N='Geometry'"), "the geometry comes from the master: {sa}");
        // Values differ with the size (other programs read the values, not the formulas).
        assert!(sb.contains("Master='1'") && sb.contains("N='Width'") && sb.contains("N='Geometry'"), "{sb}");
        assert!(!sc.contains("Master="), "{sc}");
        assert!(part(&bytes, "visio/pages/_rels/page1.xml.rels").contains("masters/master1.xml"));
        // Read back: what came from the master is there again.
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &PageSettings::default(), "Bild") else { panic!("imported") };
        let got = &d.pages[0].shapes;
        let mut widths: Vec<f64> = got.iter().filter(|s| s.text.contains("Pumpe")).map(|s| (s.w * 10.0).round() / 10.0).collect();
        widths.sort_by(f64::total_cmp);
        assert_eq!(widths, vec![20.0, 20.0, 40.0]);
    }

    #[test]
    fn instances_keep_only_what_differs() {
        let m = RefShape { id: 1, body: vec!["<Cell N='PinX' V='1'/>".into(), "<Cell N='LocPinX' V='0.5' F='Width*0.5'/>".into(), "<Text>A</Text>".into(), "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'/><Row T='LineTo' IX='2'/><Row T='LineTo' IX='3'/></Section>".into()], children: Vec::new() };
        let x = "<Shape ID='7' Type='Shape'><Cell N='PinX' V='3'/><Cell N='LocPinX' V='0.5' F='Width*0.5'/><Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'/><Row T='LineTo' IX='2'/></Section></Shape>";
        let out = as_instance(x, &m, "Master='4'").unwrap_or_default();
        assert!(out.starts_with("<Shape ID='7' Type='Shape' Master='4'>"), "{out}");
        assert!(out.contains("<Cell N='PinX' V='3'/>") && !out.contains("LocPinX"), "{out}");
        assert!(out.contains("<Row T='LineTo' IX='3' Del='1'/>") && out.contains("<Text/>"), "{out}");
        // A cell of the master the shape does not write: no instance.
        let y = "<Shape ID='7' Type='Shape'><Cell N='LocPinX' V='2' F='Width*0.5'/></Shape>";
        assert!(as_instance(y, &m, "Master='4'").is_none());
    }

    #[test]
    fn a_drawing_goes_to_visio_and_comes_back() {
        let shapes = page_with_everything();
        let mut set = PageSettings::default();
        set.guides.push(crate::page::Guide { vertical: true, pos: 80.0 });
        let back = OutBack { name: "Rahmen".into(), settings: set.clone(), shapes: vec![{
            let mut t = Shape::from_drag(9, Kind::Text, (150.0, 10.0), (190.0, 20.0));
            t.text = "Blatt {sheet}".into();
            t
        }] };
        let pages = [OutPage { name: "Übersicht", settings: &set, shapes: &shapes, background: Some(0) }];
        let Ok((bytes, rep)) = export_vsdx(&pages, &[back], &|_| None) else { panic!("exported") };
        assert_eq!((rep.pages, rep.connectors, rep.pictures, rep.guides, rep.missing), (1, 1, 1, 1, 0));
        // The parts Visio needs, and the glue.
        let mut z = zip::ZipArchive::new(Cursor::new(bytes.as_slice())).unwrap_or_else(|_| panic!("zip"));
        let names: Vec<String> = z.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).collect();
        for n in ["[Content_Types].xml", "_rels/.rels", "visio/document.xml", "visio/pages/pages.xml", "visio/pages/page1.xml", "visio/pages/page2.xml", "visio/media/image1.png", "visio/windows.xml"] {
            assert!(names.iter().any(|x| x == n), "{n} missing");
        }
        let mut page1 = String::new();
        if let Ok(mut f) = z.by_name("visio/pages/page1.xml") {
            let _ = std::io::Read::read_to_string(&mut f, &mut page1);
        }
        assert!(page1.contains("<Connect FromSheet='3' FromCell='BeginX' FromPart='9' ToSheet='1' ToCell='Connections.X2' ToPart='101'/>"), "{page1}");
        assert!(page1.contains("Server &amp; &lt;Rack&gt;") && page1.contains("Type='Guide'"));
        assert!(page1.contains("<Cell N='Value' V='srv01' U='STR'/>"), "text data is marked as text");
        let mut page2 = String::new();
        if let Ok(mut f) = z.by_name("visio/pages/page2.xml") {
            let _ = std::io::Read::read_to_string(&mut f, &mut page2);
        }
        assert!(page2.contains("<fld IX='0'/>") && page2.contains("PAGENUMBER()"));
        // Read back: same shapes in the same places, glue, gradient, picture with its crop.
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &PageSettings::default(), "Bild") else { panic!("imported") };
        let got = &d.pages[0].shapes;
        let near = |a: P, b: P| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        let rect = got.iter().find(|s| s.text.contains("Server")).unwrap_or_else(|| panic!("box"));
        assert!(near(rect.pin, (40.0, 50.0)) && (rect.w - 40.0).abs() < 0.01);
        assert_eq!(rect.data.first().map(|f| f.value.as_str()), Some("srv01"));
        let g = rect.style.gradient.clone().unwrap_or_default();
        assert_eq!(g.stops.len(), 3);
        assert!((g.stops[1].pos - 0.7).abs() < 1e-6);
        assert_eq!((rect.style.dash, rect.style.cap), (crate::style::Dash::DashDashDot, crate::style::LineCap::Flat));
        let sh = rect.style.shadow.clone().unwrap_or_default();
        assert!(sh.color == [10, 20, 30] && (sh.dx - 3.0).abs() < 0.01 && (sh.dy + 1.5).abs() < 0.01 && sh.transparency == 40, "{sh:?}");
        let con = got.iter().find(|s| s.link.is_some()).unwrap_or_else(|| panic!("connector"));
        let l = con.link.clone().unwrap_or_default();
        assert!(l.begin.is_some() && l.end.is_some(), "{l:?}");
        assert_eq!(con.style.end.kind, EndKind::Filled);
        let pic = got.iter().find_map(|s| s.image.clone()).unwrap_or_default();
        assert!((pic.crop[0] - 0.25).abs() < 1e-6);
        assert!(got.iter().any(|s| s.kind == Kind::Group && s.children.len() == 2));
        // The background page comes back as a background sheet behind the page.
        let sheet = d.pages.iter().find(|p| p.settings.bg_sheet != 0).unwrap_or_else(|| panic!("background sheet"));
        assert_eq!(d.pages[0].settings.background.as_ref().map(|b| b.sheet), Some(sheet.settings.bg_sheet));
        assert!(sheet.shapes.iter().any(|s| s.text.contains("Blatt")), "background shapes come along");
        let holed = got.iter().find(|s| s.style.fill == Some([200, 0, 0])).unwrap_or_else(|| panic!("polygon with a hole"));
        assert_eq!(holed.hole_paths().len(), 1, "the hole comes back");
        assert!(!holed.hit((170.0, 23.0), 0.1) && holed.hit((155.0, 15.0), 0.1), "a click into the hole misses");
    }

    #[test]
    fn data_values_carry_their_kind() {
        use crate::shapes::DataField;
        let f = |kind: i32, value: &str, unit: &str| data_value(&DataField { kind, value: value.into(), unit: unit.into(), ..Default::default() });
        assert_eq!(f(0, "Pernia", ""), ("Pernia".into(), Some("STR".into())));
        assert_eq!(f(0, "42", ""), ("42".into(), Some("STR".into())));
        assert_eq!(f(2, "42", ""), ("42".into(), None));
        assert_eq!(f(2, "viele", ""), ("viele".into(), Some("STR".into())));
        assert_eq!(f(3, "TRUE", ""), ("1".into(), Some("BOOL".into())));
        assert_eq!(f(3, "", ""), ("0".into(), Some("BOOL".into())));
        assert_eq!(f(5, "2026-12-07T00:00:00", ""), ("2026-12-07T00:00:00".into(), Some("DATE".into())));
        assert_eq!(f(5, "morgen", ""), ("morgen".into(), Some("STR".into())));
        // Kept from Visio as it was.
        assert_eq!(f(0, "#FF0000", "COLOR"), ("#FF0000".into(), Some("COLOR".into())));
    }

    #[test]
    fn balance_becomes_a_stop() {
        let g = Gradient { balance: 0.25, ..Gradient::two(WHITE, [0, 0, 0]) };
        let v = gradient_stops(&g, [255, 0, 0]);
        assert_eq!(v.len(), 3);
        assert_eq!((v[0].1, v[2].1), ([255, 0, 0], [0, 0, 0]));
        assert!((v[1].0 - 0.25).abs() < 1e-9);
    }

    #[test]
    fn formatted_text_and_links_survive_visio() {
        use crate::rich::{CharFmt, Hyperlink, Script, Span};
        let mut s = Shape::from_drag(1, crate::shapes::Kind::Rect, (10.0, 10.0), (60.0, 30.0));
        s.text = "Fläche 12 m2\nzweite {page}".into();
        s.rich.runs = vec![
            Span { a: 7, b: 9, f: CharFmt { bold: Some(true), color: Some([200, 0, 0]), spacing: Some(25.0), ..Default::default() } },
            Span { a: 11, b: 12, f: CharFmt { script: Some(Script::Super), ..Default::default() } },
        ];
        s.rich.paras = vec![Default::default(), crate::rich::ParaFmt { halign: Some(HAlign::Left), bullet: true }];
        s.rich.links = vec![Hyperlink { text: "Datenblatt".into(), address: "https://example.org/a.pdf".into(), page: String::new() }];
        let shapes = vec![s];
        let set = PageSettings::default();
        let pages = [OutPage { name: "Seite-1", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx(&pages, &[], &|_| None) else { panic!("exported") };
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &PageSettings::default(), "Bild") else { panic!("imported") };
        let got = d.pages[0].shapes.iter().find(|x| x.text.starts_with("Fläche")).cloned().unwrap_or_default();
        assert_eq!(got.text, "Fläche 12 m2\nzweite {page}".replace("{page}", &got.text.chars().skip(20).collect::<String>()));
        assert_eq!(got.rich.runs.len(), 2, "{:?}", got.rich.runs);
        assert_eq!((got.rich.runs[0].a, got.rich.runs[0].b), (7, 9));
        assert_eq!(got.rich.runs[0].f.bold, Some(true));
        assert_eq!(got.rich.runs[0].f.color, Some([200, 0, 0]));
        assert!(got.rich.runs[0].f.spacing.is_some_and(|v| (v - 25.0).abs() < 0.01), "{:?}", got.rich.runs[0].f.spacing);
        assert_eq!(got.rich.runs[1].f.script, Some(Script::Super));
        assert!(got.rich.para(1).bullet && got.rich.para(1).halign == Some(HAlign::Left) && !got.rich.para(0).bullet);
        assert_eq!(got.rich.links.first().map(|l| l.text.as_str()), Some("Datenblatt"));
    }

    #[test]
    fn text_fields_and_shape_data_survive_visio() {
        use crate::rich::{CharFmt, TextField};
        use crate::shapes::DataField;
        let mut s = Shape::from_drag(1, crate::shapes::Kind::Rect, (10.0, 10.0), (60.0, 30.0));
        s.data = vec![DataField { name: "Host".into(), label: "Hostname".into(), value: "srv01".into(), ..Default::default() }];
        let mut text = "Host: ".to_string();
        let f = TextField { id: 1, formula: "Prop.Host".into(), format: String::new() };
        s.rich.insert_field(&mut text, 6, "srv01", f);
        // A field Visio cannot work out goes as its text.
        let g = TextField { id: 2, formula: "FIELD(\"scale\")".into(), format: String::new() };
        let end = text.chars().count();
        s.rich.insert_field(&mut text, end, "1:1", g);
        s.text = text;
        let _ = CharFmt::default();
        let shapes = vec![s];
        let set = PageSettings::default();
        let pages = [OutPage { name: "Seite-1", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx(&pages, &[], &|_| None) else { panic!("exported") };
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &PageSettings::default(), "Bild") else { panic!("imported") };
        let got = d.pages[0].shapes.iter().find(|x| x.text.starts_with("Host")).cloned().unwrap_or_default();
        assert_eq!(got.text, "Host: srv011:1");
        let fl = got.rich.fields(got.text.chars().count());
        assert_eq!(fl.len(), 1, "{:?}", got.rich.runs);
        assert_eq!((fl[0].0, fl[0].1, fl[0].2.formula.as_str()), (6, 11, "Prop.Host"));
        assert_eq!(got.data.first().map(|x| x.label.as_str()), Some("Hostname"));
    }

    #[test]
    fn styles_layers_and_protection_survive_visio() {
        use crate::sheet::{DoubleClick, Layer, Lock};
        let mut set = PageSettings::default();
        set.layers.list = vec![
            Layer { id: 0, name: "Kabel".into(), color: Some([255, 0, 0]), transparency: 50, ..Default::default() },
            Layer { id: 1, name: "Geräte".into(), visible: false, locked: true, ..Default::default() },
        ];
        set.layers.active = Some(1);
        let mut s = Shape::from_drag(1, crate::shapes::Kind::Rect, (10.0, 10.0), (60.0, 30.0));
        s.layers = vec![0, 1];
        s.lock = Lock { x: true, delete: true, ..Default::default() };
        s.styles.line = Some(2);
        s.styles.text = Some(3);
        s.special.data1 = "A&B".into();
        s.behavior.double_click = DoubleClick::Page("Seite-2".into());
        let shapes = vec![s];
        let styles = crate::sheet::default_styles(false);
        let pages = [OutPage { name: "Seite-1", settings: &set, shapes: &shapes, background: None }];
        let Ok((bytes, _)) = export_vsdx_doc(&pages, &[], &styles, true, &|_| None) else { panic!("exported") };
        let Ok((d, _)) = crate::visio::import_vsdx(&bytes, &PageSettings::default(), "Bild") else { panic!("imported") };
        let p = &d.pages[0];
        assert_eq!(p.settings.layers.list.len(), 2);
        assert_eq!(p.settings.layers.active, Some(1));
        assert_eq!(p.settings.layers.list[0].color, Some([255, 0, 0]));
        assert_eq!(p.settings.layers.list[0].transparency, 50);
        assert!(!p.settings.layers.list[1].visible && p.settings.layers.list[1].locked);
        let got = &p.shapes[0];
        assert_eq!(got.layers, vec![0, 1]);
        assert!(got.lock.x && got.lock.delete && !got.lock.y);
        assert_eq!(got.data.iter().map(|d| (d.name.as_str(), d.value.as_str())).collect::<Vec<_>>(), [("Data1", "A&B")], "Data 1 becomes shape data");
        assert_eq!(got.behavior.double_click, DoubleClick::Page("Seite-2".into()));
        let normal = d.meta.styles.iter().find(|x| x.name == "Normal").map(|x| x.id);
        assert!(normal.is_some() && got.styles.line == normal, "{:?} {:?}", got.styles, d.meta.styles.iter().map(|x| (x.id, &x.name)).collect::<Vec<_>>());
        let text_only = d.meta.styles.iter().find(|x| x.name == "Text ohne Rahmen");
        assert_eq!(text_only.and_then(|x| x.based_on), normal);
    }

    #[test]
    fn paths_between_parts() {
        assert_eq!(relative("visio/pages/page1.xml", "visio/media/image1.png"), "../media/image1.png");
        assert_eq!(relative("visio/embeddings/oleObject1.bin", "visio/media/image2.emf"), "../media/image2.emf");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.0), "0");
        assert_eq!(esc("a'b<"), "a&apos;b&lt;");
    }
}
