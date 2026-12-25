//! Import of Visio stencils (.vssx): the masters become ShapePilot masters with their geometry,
//! format, text, text block and connection points. Formulas are taken as their current values;
//! pictures (PNG, JPEG, GIF, BMP) are kept as pictures, others (EMF, OLE …) become placeholders;
//! holes in areas are not kept.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use crate::shapes::{Kind, P, Shape, TextFrame};
use crate::stencil::{Master, Stencil};
use crate::style::{Dash, EndKind, GradKind, GradStop, Gradient, HAlign, Rgb, Style, VAlign};

/// mm per inch (Visio keeps lengths in inches).
const IN: f64 = 25.4;
/// Largest part of the file read.
const MAX_PART: u64 = 64 << 20;
/// Most XML elements in one part.
const MAX_NODES: usize = 4_000_000;
/// Deepest nesting of XML elements and of groups.
const MAX_DEPTH: usize = 200;
/// Most points of one outline.
const MAX_PTS: usize = 50_000;

// ---------------------------------------------------------------------------------------------
// A small XML reader: elements, attributes, text; enough for the parts of a Visio file.

/// An XML element: name without prefix, attributes, and its content in order.
#[derive(Clone, Debug, Default)]
pub struct Node {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug)]
pub enum Item {
    Elem(Node),
    Text(String),
}

impl Node {
    /// An attribute by name (a prefixed one also by its name without prefix).
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.iter().find(|(k, _)| k == name || k.rsplit(':').next() == Some(name)).map(|(_, v)| v.as_str())
    }

    /// The child elements.
    pub fn kids(&self) -> impl Iterator<Item = &Node> {
        self.items.iter().filter_map(|i| if let Item::Elem(n) = i { Some(n) } else { None })
    }

    /// The child elements called `name`.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Node> {
        self.kids().filter(move |n| n.name == name)
    }

    /// The first child element called `name`.
    pub fn first(&self, name: &str) -> Option<&Node> {
        self.kids().find(|n| n.name == name)
    }

    /// Every element called `name` in the tree, in order.
    pub fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a Node>) {
        let mut stack = vec![self];
        while let Some(n) = stack.pop() {
            if n.name == name {
                out.push(n);
            }
            for k in n.kids().collect::<Vec<_>>().into_iter().rev() {
                stack.push(k);
            }
        }
    }

    /// All text inside, in order.
    pub fn text(&self) -> String {
        let mut s = String::new();
        let mut stack: Vec<&Item> = self.items.iter().rev().collect();
        while let Some(i) = stack.pop() {
            match i {
                Item::Text(t) => s.push_str(t),
                Item::Elem(n) => stack.extend(n.items.iter().rev()),
            }
        }
        s
    }
}

/// Replace the XML entities in `s`.
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 12) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let ent = &rest[1..end];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => {
                let code = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = ent.strip_prefix('#') {
                    d.parse::<u32>().ok()
                } else {
                    None
                };
                code.and_then(char::from_u32)
            }
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Read an XML document into its root element.
pub fn parse_xml(text: &str) -> Result<Node, String> {
    let mut stack: Vec<Node> = vec![Node { name: String::new(), ..Default::default() }];
    let mut rest = text;
    let mut count = 0usize;
    while !rest.is_empty() {
        let Some(lt) = rest.find('<') else {
            push_text(&mut stack, rest);
            break;
        };
        if lt > 0 {
            push_text(&mut stack, &rest[..lt]);
        }
        rest = &rest[lt..];
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map_or("", |e| &r[e + 3..]);
            continue;
        }
        if let Some(r) = rest.strip_prefix("<![CDATA[") {
            let end = r.find("]]>").unwrap_or(r.len());
            if let Some(top) = stack.last_mut() {
                top.items.push(Item::Text(r[..end].to_string()));
            }
            rest = r.get(end + 3..).unwrap_or("");
            continue;
        }
        if rest.starts_with("<?") || rest.starts_with("<!") {
            rest = rest.find('>').map_or("", |e| &rest[e + 1..]);
            continue;
        }
        if let Some(r) = rest.strip_prefix("</") {
            let end = r.find('>').ok_or("XML: unvollständiges Ende-Tag")?;
            rest = &r[end + 1..];
            if stack.len() > 1 {
                let done = stack.pop().unwrap_or_default();
                if let Some(top) = stack.last_mut() {
                    top.items.push(Item::Elem(done));
                }
            }
            continue;
        }
        // A start tag: find its end outside quotes.
        let body = &rest[1..];
        let mut quote: Option<char> = None;
        let mut end = None;
        for (i, c) in body.char_indices() {
            match (quote, c) {
                (Some(q), c) if c == q => quote = None,
                (Some(_), _) => {}
                (None, '"' | '\'') => quote = Some(c),
                (None, '>') => {
                    end = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let end = end.ok_or("XML: unvollständiges Tag")?;
        let mut tag = &body[..end];
        rest = &body[end + 1..];
        let closed = tag.ends_with('/');
        if closed {
            tag = &tag[..tag.len() - 1];
        }
        count += 1;
        if count > MAX_NODES {
            return Err("XML: zu viele Elemente".into());
        }
        let node = start_tag(tag);
        if closed {
            if let Some(top) = stack.last_mut() {
                top.items.push(Item::Elem(node));
            }
        } else {
            if stack.len() > MAX_DEPTH {
                return Err("XML: zu tief verschachtelt".into());
            }
            stack.push(node);
        }
    }
    while stack.len() > 1 {
        let done = stack.pop().unwrap_or_default();
        if let Some(top) = stack.last_mut() {
            top.items.push(Item::Elem(done));
        }
    }
    let root = stack.pop().unwrap_or_default();
    root.kids().next().cloned().ok_or_else(|| "XML: kein Inhalt".to_string())
}

fn push_text(stack: &mut [Node], t: &str) {
    if let Some(top) = stack.last_mut()
        && !t.is_empty()
    {
        top.items.push(Item::Text(unescape(t)));
    }
}

/// Name and attributes of a start tag (without `<` and `>`).
fn start_tag(tag: &str) -> Node {
    let tag = tag.trim();
    let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
    let full = &tag[..name_end];
    let name = full.rsplit(':').next().unwrap_or(full).to_string();
    let mut attrs = Vec::new();
    let mut rest = tag[name_end..].trim_start();
    while !rest.is_empty() {
        let Some(eq) = rest.find('=') else { break };
        let key = rest[..eq].trim().to_string();
        let after = rest[eq + 1..].trim_start();
        let Some(q) = after.chars().next().filter(|c| *c == '"' || *c == '\'') else { break };
        let val_start = &after[1..];
        let Some(close) = val_start.find(q) else { break };
        attrs.push((key, unescape(&val_start[..close])));
        rest = val_start[close + 1..].trim_start();
    }
    Node { name, attrs, items: Vec::new() }
}

// ---------------------------------------------------------------------------------------------
// The Visio document: style sheets, colours, fonts.

struct Doc {
    sheets: HashMap<String, Node>,
    colors: HashMap<String, String>,
    faces: HashMap<String, String>,
    /// The font of the document's theme ("Themed" in a font cell), empty if unknown.
    theme_font: String,
}

impl Doc {
    fn new(doc: Option<&Node>) -> Doc {
        let mut d = Doc { sheets: HashMap::new(), colors: HashMap::new(), faces: HashMap::new(), theme_font: String::new() };
        let Some(doc) = doc else { return d };
        let mut v = Vec::new();
        doc.find_all("StyleSheet", &mut v);
        for s in v {
            if let Some(id) = s.attr("ID") {
                d.sheets.insert(id.to_string(), s.clone());
            }
        }
        let mut v = Vec::new();
        doc.find_all("ColorEntry", &mut v);
        for c in v {
            if let (Some(ix), Some(rgb)) = (c.attr("IX"), c.attr("RGB")) {
                d.colors.insert(ix.to_string(), rgb.to_string());
            }
        }
        let mut v = Vec::new();
        doc.find_all("FaceName", &mut v);
        for f in v {
            if let (Some(id), Some(n)) = (f.attr("ID"), f.attr("NameU").or_else(|| f.attr("Name"))) {
                d.faces.insert(id.to_string(), n.to_string());
            }
        }
        d
    }

    /// A cell of `el`, else of its style sheet `kind` (LineStyle, FillStyle, TextStyle) and theirs.
    fn cell<'a>(&'a self, el: &'a Node, name: &str, kind: &str) -> Option<&'a str> {
        let mut at = el;
        for _ in 0..20 {
            if let Some(v) = own_cell(at, name) {
                return Some(v);
            }
            at = self.sheets.get(at.attr(kind)?)?;
        }
        None
    }

    /// Cell `name` of row `ix` of section `sec` of `el`, else of the same row of its style
    /// sheets (a shape's row often sets only some cells and takes the rest from its style).
    fn row_cell<'a>(&'a self, el: &'a Node, sec: &str, row: i64, name: &str, kind: &str) -> Option<&'a str> {
        let mut at = el;
        for _ in 0..20 {
            if let Some(v) = section(at, sec).and_then(|s| s.all("Row").find(|r| ix(r) == row)).and_then(|r| own_cell(r, name)) {
                return Some(v);
            }
            at = self.sheets.get(at.attr(kind)?)?;
        }
        None
    }

    /// The row numbers of section `sec` of `el`, else of its nearest style sheet that has it.
    fn row_ixs(&self, el: &Node, sec: &str, kind: &str) -> Vec<i64> {
        let mut at = el;
        for _ in 0..20 {
            if let Some(s) = section(at, sec) {
                let mut v: Vec<i64> = s.all("Row").filter(|r| r.attr("Del") != Some("1")).map(ix).collect();
                v.sort_unstable();
                v.dedup();
                if !v.is_empty() {
                    return v;
                }
            }
            let Some(next) = at.attr(kind).and_then(|k| self.sheets.get(k)) else { break };
            at = next;
        }
        Vec::new()
    }

    /// A font cell's value as a font name: a number is looked up in the font list, "Themed" is
    /// the theme's font.
    fn font_name(&self, v: &str) -> String {
        let v = v.trim();
        let name = if v.parse::<f64>().is_ok() { self.faces.get(v).cloned().unwrap_or_default() } else { v.to_string() };
        let name = if name.eq_ignore_ascii_case("themed") { self.theme_font.clone() } else { name };
        name.chars().take(100).collect()
    }

    /// The first row of section `sec` of `el`, else of its style sheets.
    fn row0<'a>(&'a self, el: &'a Node, sec: &str, kind: &str) -> Option<&'a Node> {
        let mut at = el;
        for _ in 0..20 {
            if let Some(r) = section(at, sec).and_then(|s| s.first("Row")) {
                return Some(r);
            }
            at = self.sheets.get(at.attr(kind)?)?;
        }
        None
    }

    fn color(&self, v: Option<&str>) -> Option<Rgb> {
        let v = v?.trim();
        if let Some(h) = v.strip_prefix('#') {
            if h.len() != 6 {
                return None;
            }
            let b = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
            return Some([b(0)?, b(2)?, b(4)?]);
        }
        let i = v.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0)? as usize;
        if let Some(c) = self.colors.get(&i.to_string()) {
            return self.color(Some(c));
        }
        PALETTE.get(i).and_then(|c| self.color(Some(c)))
    }
}

/// Visio's standard colour indexes.
const PALETTE: [&str; 24] = [
    "#000000", "#FFFFFF", "#FF0000", "#00FF00", "#0000FF", "#FFFF00", "#FF00FF", "#00FFFF", "#800000", "#008000", "#000080", "#808000", "#800080",
    "#008080", "#C0C0C0", "#E6E6E6", "#CDCDCD", "#B3B3B3", "#9A9A9A", "#808080", "#666666", "#4D4D4D", "#333333", "#1A1A1A",
];

fn own_cell<'a>(el: &'a Node, name: &str) -> Option<&'a str> {
    el.all("Cell").find(|c| c.attr("N") == Some(name)).and_then(|c| c.attr("V"))
}

/// Protection, behaviour, layers and special fields of a shape element (its own cells).
fn sheet_of(el: &Node, s: &mut Shape) {
    let on = |n: &str| own_cell(el, n).is_some_and(|v| num(Some(v), 0.0) > 0.5);
    let l = &mut s.lock;
    l.width = on("LockWidth");
    l.height = on("LockHeight");
    l.aspect = on("LockAspect");
    l.x = on("LockMoveX");
    l.y = on("LockMoveY");
    l.rotate = on("LockRotate");
    l.begin = on("LockBegin");
    l.end = on("LockEnd");
    l.text = on("LockTextEdit");
    l.format = on("LockFormat");
    l.delete = on("LockDelete");
    l.select = on("LockSelect");
    if let Some(m) = own_cell(el, "LayerMember") {
        s.layers = m.split(';').filter_map(|x| x.trim().parse().ok()).take(100).collect();
    }
    let b = &mut s.behavior;
    if let Some(v) = own_cell(el, "SelectMode") {
        b.group_select = match num(Some(v), 1.0) as i64 {
            0 => crate::sheet::GroupSelect::GroupOnly,
            2 => crate::sheet::GroupSelect::MembersFirst,
            _ => crate::sheet::GroupSelect::GroupFirst,
        };
    }
    b.group_text = own_cell(el, "IsTextEditTarget").is_none_or(|v| num(Some(v), 1.0) > 0.5);
    b.handles = !on("NoObjHandles");
    if let Some(f) = own_formula(el, "EventDblClick") {
        let u = f.to_uppercase();
        b.double_click = if u.contains("OPENGROUPWIN") {
            crate::sheet::DoubleClick::OpenGroup
        } else if let Some(i) = u.find("GOTOPAGE(") {
            let rest = &f[i + 9..];
            crate::sheet::DoubleClick::Page(rest.trim_end_matches(')').trim_matches('"').chars().take(200).collect())
        } else if f.trim() == "0" || u.contains("NOEVENT") {
            crate::sheet::DoubleClick::Nothing
        } else {
            crate::sheet::DoubleClick::EditText
        };
    }
    let t = |n: &str| el.first(n).map(|d| d.text().chars().take(2000).collect::<String>()).unwrap_or_default();
    s.special = crate::sheet::Special { data1: t("Data1"), data2: t("Data2"), data3: t("Data3"), help: String::new() };
    let st = |n: &str| el.attr(n).and_then(|v| v.parse().ok());
    s.styles = crate::sheet::StyleRefs { line: st("LineStyle"), fill: st("FillStyle"), text: st("TextStyle") };
}

/// The styles of a document (Visio: StyleSheets).
fn styles_of(doc: &Doc) -> Vec<crate::sheet::StyleDef> {
    let has = |n: &Node, names: &[&str]| n.all("Cell").any(|c| c.attr("N").is_some_and(|x| names.contains(&x)));
    let mut v: Vec<crate::sheet::StyleDef> = doc
        .sheets
        .iter()
        .filter_map(|(id, n)| {
            let id: u32 = id.parse().ok()?;
            let own: u32 = id;
            let parent = ["LineStyle", "FillStyle", "TextStyle"].iter().filter_map(|a| n.attr(a).and_then(|v| v.parse::<u32>().ok())).find(|p| *p != own);
            Some(crate::sheet::StyleDef {
                id,
                name: n.attr("NameU").or_else(|| n.attr("Name")).unwrap_or("Style").chars().take(200).collect(),
                based_on: parent,
                line: has(n, &["LineWeight", "LineColor", "LinePattern"]),
                fill: has(n, &["FillForegnd", "FillPattern", "FillBkgnd"]),
                text: section(n, "Character").is_some(),
                style: style_of(doc, n),
            })
        })
        .collect();
    v.sort_by_key(|s| s.id);
    v
}

/// The formula of a cell of `el` (attribute F), if it has one.
fn own_formula<'a>(el: &'a Node, name: &str) -> Option<&'a str> {
    el.all("Cell").find(|c| c.attr("N") == Some(name)).and_then(|c| c.attr("F"))
}

fn section<'a>(el: &'a Node, name: &str) -> Option<&'a Node> {
    el.all("Section").find(|s| s.attr("N") == Some(name) && s.attr("Del") != Some("1"))
}

fn num(v: Option<&str>, d: f64) -> f64 {
    v.and_then(|s| s.trim().parse::<f64>().ok()).filter(|x| x.is_finite()).unwrap_or(d)
}

fn cell_num(el: &Node, name: &str, d: f64) -> f64 {
    num(own_cell(el, name), d)
}

fn ix(n: &Node) -> i64 {
    n.attr("IX").and_then(|v| v.parse().ok()).unwrap_or(0)
}

// ---------------------------------------------------------------------------------------------
// Geometry.

/// An affine transform: page = (a c e / b d f) · local.
#[derive(Clone, Copy, Debug)]
struct Xf([f64; 6]);

impl Xf {
    const ID: Xf = Xf([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    fn ap(&self, p: P) -> P {
        let [a, b, c, d, e, f] = self.0;
        (a * p.0 + c * p.1 + e, b * p.0 + d * p.1 + f)
    }

    /// `self` after `o`.
    fn then(&self, o: &Xf) -> Xf {
        let [a, b, c, d, e, f] = self.0;
        let [aa, bb, cc, dd, ee, ff] = o.0;
        Xf([a * aa + c * bb, b * aa + d * bb, a * cc + c * dd, b * cc + d * dd, a * ee + c * ff + e, b * ee + d * ff + f])
    }

    fn angle(&self) -> f64 {
        self.0[1].atan2(self.0[0]).to_degrees()
    }

    /// How far a shape is turned, leaving mirroring to its outline (of the two ways to see a
    /// mirrored one the smaller turn); 0 for a hair's breadth.
    fn turn(&self) -> f64 {
        let [a, b, c, d, _, _] = self.0;
        let t = crate::shapes::norm_angle(self.angle());
        let other = crate::shapes::norm_angle(t + 180.0);
        let t = if a * d - b * c < 0.0 && other.abs() < t.abs() { other } else { t };
        if t.abs() < 1e-7 { 0.0 } else { t }
    }
}

/// From the shape's own coordinates to its parent's.
fn shape_xf(el: &Node) -> Xf {
    let (px, py) = (cell_num(el, "PinX", 0.0), cell_num(el, "PinY", 0.0));
    let (lx, ly) = (cell_num(el, "LocPinX", 0.0), cell_num(el, "LocPinY", 0.0));
    let an = cell_num(el, "Angle", 0.0);
    let sx = if cell_num(el, "FlipX", 0.0) > 0.5 { -1.0 } else { 1.0 };
    let sy = if cell_num(el, "FlipY", 0.0) > 0.5 { -1.0 } else { 1.0 };
    let (si, co) = an.sin_cos();
    let t1 = Xf([1.0, 0.0, 0.0, 1.0, -lx, -ly]);
    let f = Xf([sx, 0.0, 0.0, sy, 0.0, 0.0]);
    let r = Xf([co, si, -si, co, 0.0, 0.0]);
    let t2 = Xf([1.0, 0.0, 0.0, 1.0, px, py]);
    t2.then(&r.then(&f.then(&t1)))
}

fn circle3(a: P, b: P, c: P) -> Option<P> {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-12 {
        return None;
    }
    let (a2, b2, c2) = (a.0 * a.0 + a.1 * a.1, b.0 * b.0 + b.1 * b.1, c.0 * c.0 + c.1 * c.1);
    Some(((a2 * (b.1 - c.1) + b2 * (c.1 - a.1) + c2 * (a.1 - b.1)) / d, (a2 * (c.0 - b.0) + b2 * (a.0 - c.0) + c2 * (b.0 - a.0)) / d))
}

/// Points of the arc from `p0` through `pm` to `p1` (without `p0`).
fn arc3(p0: P, pm: P, p1: P, n: usize) -> Vec<P> {
    let Some(c) = circle3(p0, pm, p1) else { return vec![p1] };
    let r = (p0.0 - c.0).hypot(p0.1 - c.1);
    let ang = |p: P| (p.1 - c.1).atan2(p.0 - c.0);
    let tau = std::f64::consts::TAU;
    let norm = |x: f64| x.rem_euclid(tau);
    let a0 = ang(p0);
    let d1 = norm(ang(p1) - a0);
    let dm = norm(ang(pm) - a0);
    let sweep = if dm <= d1 { d1 } else { d1 - tau };
    let mut v: Vec<P> = (1..=n).map(|i| {
        let a = a0 + sweep * i as f64 / n as f64;
        (c.0 + r * a.cos(), c.1 + r * a.sin())
    }).collect();
    if let Some(l) = v.last_mut() {
        *l = p1;
    }
    v
}

/// An elliptical arc from `p0` through `pc` to `p1`; the major axis at `ang` (radians) and
/// `ratio` = major / minor.
fn ell_arc(p0: P, p1: P, pc: P, ang: f64, ratio: f64) -> Vec<P> {
    if ratio.abs() < 1e-12 {
        return vec![p1];
    }
    let (si, co) = (-ang).sin_cos();
    let f = |p: P| ((p.0 * co - p.1 * si) / ratio, p.0 * si + p.1 * co);
    let (si2, co2) = ang.sin_cos();
    let g = |p: P| (p.0 * ratio * co2 - p.1 * si2, p.0 * ratio * si2 + p.1 * co2);
    let mut v: Vec<P> = arc3(f(p0), f(pc), f(p1), 24).into_iter().map(g).collect();
    if let Some(l) = v.last_mut() {
        *l = p1;
    }
    v
}

/// The numbers in `NAME(…)` of a formula.
fn formula_args(f: Option<&str>, name: &str) -> Option<Vec<f64>> {
    let f = f?;
    let start = f.find(&format!("{name}("))? + name.len() + 1;
    let end = f.rfind(')')?;
    if end < start {
        return None;
    }
    f[start..end].split(',').map(|x| x.trim().parse::<f64>().ok().filter(|v| v.is_finite())).collect()
}

fn bezier(p0: P, c1: P, c2: P, p1: P, n: usize) -> Vec<P> {
    (1..=n)
        .map(|i| {
            let t = i as f64 / n as f64;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (a * p0.0 + b * c1.0 + c * c2.0 + d * p1.0, a * p0.1 + b * c1.1 + c * c2.1 + d * p1.1)
        })
        .collect()
}

/// A rational B-spline (Visio's NURBSTo) from `p0`.
fn nurbs(p0: P, end: P, a: f64, b: f64, c: f64, d: f64, formula: Option<&str>, w: f64, h: f64) -> Vec<P> {
    let Some(args) = formula_args(formula, "NURBS") else { return vec![end] };
    if args.len() < 4 {
        return vec![end];
    }
    let (last, deg, xt, yt) = (args[0], args[1] as usize, args[2], args[3]);
    if !(1..=10).contains(&deg) {
        return vec![end];
    }
    let mut cps = vec![p0];
    let mut knots = vec![c];
    let mut weights = vec![d];
    for q in args[4..].chunks_exact(4) {
        let x = if xt == 0.0 { q[0] * w } else { q[0] };
        let y = if yt == 0.0 { q[1] * h } else { q[1] };
        cps.push((x, y));
        knots.push(q[2]);
        weights.push(q[3]);
    }
    cps.push(end);
    knots.push(a);
    weights.push(b);
    knots.push(last);
    let n = cps.len();
    if n > MAX_PTS || n < deg + 1 {
        return vec![end];
    }
    let mut kv: Vec<f64> = std::iter::repeat_n(knots[0], deg).chain(knots).collect();
    kv.truncate(n + deg + 1);
    while kv.len() < n + deg + 1 {
        let l = kv.last().copied().unwrap_or(0.0);
        kv.push(l);
    }
    let (t0, t1) = (kv[deg], kv[n]);
    if t1 <= t0 {
        return vec![end];
    }
    let steps = (n * 8).clamp(8, MAX_PTS);
    let mut out: Vec<P> = (1..=steps).map(|i| de_boor(t0 + (t1 - t0) * i as f64 / steps as f64, deg, &cps, &weights, &kv)).collect();
    if let Some(l) = out.last_mut() {
        *l = end;
    }
    out
}

fn de_boor(t: f64, p: usize, cps: &[P], w: &[f64], kv: &[f64]) -> P {
    let n = cps.len();
    let mut k = n - 1;
    for j in p..n {
        if kv[j] <= t && t < kv[j + 1] {
            k = j;
            break;
        }
    }
    let mut d: Vec<[f64; 3]> = (k - p..=k).map(|j| [cps[j].0 * w[j], cps[j].1 * w[j], w[j]]).collect();
    for r in 1..=p {
        for j in (r..=p).rev() {
            let i = j + k - p;
            let den = kv[i + p - r + 1] - kv[i];
            let al = if den == 0.0 { 0.0 } else { (t - kv[i]) / den };
            for m in 0..3 {
                d[j][m] = (1.0 - al) * d[j - 1][m] + al * d[j][m];
            }
        }
    }
    let [x, y, ww] = d[p];
    if ww.abs() > 1e-12 { (x / ww, y / ww) } else { (x, y) }
}

/// An outline of a geometry section, in the shape's own coordinates.
struct Path {
    pts: Vec<P>,
    /// A whole ellipse: centre and the two axis ends.
    ellipse: Option<(P, P, P)>,
}

/// A geometry section: its outlines and whether it is filled and stroked.
struct Geo {
    paths: Vec<Path>,
    fill: bool,
    line: bool,
}

fn geometry(el: &Node) -> Vec<Geo> {
    let (w, h) = (cell_num(el, "Width", 0.0), cell_num(el, "Height", 0.0));
    let mut secs: Vec<&Node> = el.all("Section").filter(|s| s.attr("N") == Some("Geometry") && s.attr("Del") != Some("1")).collect();
    secs.sort_by_key(|s| ix(s));
    let mut out = Vec::new();
    for s in secs {
        if cell_num(s, "NoShow", 0.0) > 0.5 {
            continue;
        }
        let mut rows: Vec<&Node> = s.all("Row").filter(|r| r.attr("Del") != Some("1")).collect();
        rows.sort_by_key(|r| ix(r));
        let mut paths: Vec<Path> = Vec::new();
        let mut open = false;
        let mut pt: P = (0.0, 0.0);
        for r in rows {
            let t = r.attr("T").unwrap_or("");
            let rel = t.starts_with("Rel");
            let (sx, sy) = if rel { (w, h) } else { (1.0, 1.0) };
            let g = |k: &str| cell_num(r, k, 0.0);
            let at = |kx: &str, ky: &str| (g(kx) * sx, g(ky) * sy);
            let formula = |k: &str| r.all("Cell").find(|c| c.attr("N") == Some(k)).and_then(|c| c.attr("F"));
            match t {
                "MoveTo" | "RelMoveTo" => {
                    pt = at("X", "Y");
                    paths.push(Path { pts: vec![pt], ellipse: None });
                    open = true;
                }
                "Ellipse" => {
                    let c = (g("X"), g("Y"));
                    let a = (g("A"), g("B"));
                    let b = (g("C"), g("D"));
                    let (u, v) = ((a.0 - c.0, a.1 - c.1), (b.0 - c.0, b.1 - c.1));
                    let pts = (0..64)
                        .map(|i| {
                            let t = std::f64::consts::TAU * i as f64 / 64.0;
                            (c.0 + u.0 * t.cos() + v.0 * t.sin(), c.1 + u.1 * t.cos() + v.1 * t.sin())
                        })
                        .collect();
                    paths.push(Path { pts, ellipse: Some((c, a, b)) });
                    open = false;
                }
                "InfiniteLine" | "SplineStart" | "SplineKnot" => {}
                _ => {
                    if !open {
                        paths.push(Path { pts: vec![pt], ellipse: None });
                        open = true;
                    }
                    let Some(cur) = paths.last_mut() else { continue };
                    let p1 = at("X", "Y");
                    let more: Vec<P> = match t {
                        "ArcTo" => {
                            let a = g("A");
                            let (dx, dy) = (p1.0 - pt.0, p1.1 - pt.1);
                            let l = dx.hypot(dy);
                            if l > 1e-12 && a.abs() > 1e-12 {
                                let m = ((pt.0 + p1.0) / 2.0 + dy / l * a, (pt.1 + p1.1) / 2.0 - dx / l * a);
                                arc3(pt, m, p1, 24)
                            } else {
                                vec![p1]
                            }
                        }
                        "EllipticalArcTo" | "RelEllipticalArcTo" => ell_arc(pt, p1, at("A", "B"), g("C"), g("D")),
                        "RelCubBezTo" => bezier(pt, at("A", "B"), at("C", "D"), p1, 16),
                        "RelQuadBezTo" => {
                            let c = at("A", "B");
                            let c1 = (pt.0 + 2.0 / 3.0 * (c.0 - pt.0), pt.1 + 2.0 / 3.0 * (c.1 - pt.1));
                            let c2 = (p1.0 + 2.0 / 3.0 * (c.0 - p1.0), p1.1 + 2.0 / 3.0 * (c.1 - p1.1));
                            bezier(pt, c1, c2, p1, 16)
                        }
                        "NURBSTo" => nurbs(pt, p1, g("A"), g("B"), g("C"), g("D"), formula("E"), w, h),
                        "PolylineTo" => {
                            let mut v = Vec::new();
                            if let Some(args) = formula_args(formula("A"), "POLYLINE")
                                && args.len() >= 2
                            {
                                let (xt, yt) = (args[0], args[1]);
                                for q in args[2..].chunks_exact(2) {
                                    v.push((if xt == 0.0 { q[0] * w } else { q[0] }, if yt == 0.0 { q[1] * h } else { q[1] }));
                                }
                            }
                            v.push(p1);
                            v
                        }
                        _ => vec![p1],
                    };
                    if cur.pts.len() + more.len() <= MAX_PTS {
                        cur.pts.extend(more);
                    }
                    pt = p1;
                }
            }
        }
        out.push(Geo { paths, fill: cell_num(s, "NoFill", 0.0) < 0.5, line: cell_num(s, "NoLine", 0.0) < 0.5 });
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Visio shapes to ShapePilot shapes.

struct Ctx<'a> {
    doc: &'a Doc,
    next: u64,
    picture: &'a str,
    /// Shapes with a fill pattern, which became a light fill.
    patterns: usize,
}

impl Ctx<'_> {
    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }
}

/// The format of a Visio shape.
/// The fill gradient of `el` (Gradient Properties and Fill Gradient sections), with its own
/// cells or else its fill style's.
fn gradient_of(doc: &Doc, el: &Node) -> Option<Gradient> {
    let cell = |row: i64, name: &str| doc.row_cell(el, "FillGradient", row, name, "FillStyle");
    let stops: Vec<GradStop> = doc
        .row_ixs(el, "FillGradient", "FillStyle")
        .into_iter()
        .take(crate::style::MAX_STOPS)
        .filter_map(|row| {
            Some(GradStop {
                pos: num(cell(row, "GradientStopPosition"), 0.0),
                color: doc.color(cell(row, "GradientStopColor"))?,
                transparency: (num(cell(row, "GradientStopColorTrans"), 0.0).clamp(0.0, 1.0) * 100.0).round() as u8,
            })
        })
        .collect();
    if stops.is_empty() {
        return None;
    }
    // Visio's directions: 0 linear, 1–7 radial and 8–12 rectangular from a corner, an edge or
    // the centre (x across, y up, as parts of the box).
    let (kind, origin) = match num(doc.cell(el, "FillGradientDir", "FillStyle"), 0.0) as i64 {
        1 => (GradKind::Radial, (1.0, 0.0)),
        2 => (GradKind::Radial, (0.0, 0.0)),
        3 => (GradKind::Radial, (0.5, 0.5)),
        4 => (GradKind::Radial, (0.5, 0.0)),
        5 => (GradKind::Radial, (0.5, 1.0)),
        6 => (GradKind::Radial, (1.0, 1.0)),
        7 => (GradKind::Radial, (0.0, 1.0)),
        8 => (GradKind::Rect, (1.0, 0.0)),
        9 => (GradKind::Rect, (0.0, 0.0)),
        10 => (GradKind::Rect, (0.5, 0.5)),
        11 => (GradKind::Rect, (1.0, 1.0)),
        12 => (GradKind::Rect, (0.0, 1.0)),
        _ => (GradKind::Linear, (0.5, 0.5)),
    };
    // The angle is kept in radians.
    let angle = num(doc.cell(el, "FillGradientAngle", "FillStyle"), std::f64::consts::FRAC_PI_2).to_degrees();
    let mut g = Gradient { kind, angle, origin, stops, balance: 0.5 };
    g.sanitize();
    Some(g)
}

/// The font of a theme part: the latin font for body text (else for headings).
fn theme_font(theme: &Node) -> Option<String> {
    for which in ["minorFont", "majorFont"] {
        let mut v = Vec::new();
        theme.find_all(which, &mut v);
        if let Some(f) = v.first().and_then(|n| n.first("latin")).and_then(|l| l.attr("typeface")).filter(|t| !t.trim().is_empty()) {
            return Some(f.trim().to_string());
        }
    }
    None
}

/// The document's theme font: the theme the document refers to, else the first theme part.
fn doc_theme_font(z: &mut zip::ZipArchive<Cursor<&[u8]>>) -> String {
    let mut target = "visio/theme/theme1.xml".to_string();
    if let Some(rels) = zip_part(z, "visio/_rels/document.xml.rels").and_then(|t| parse_xml(&t).ok()) {
        let mut v = Vec::new();
        rels.find_all("Relationship", &mut v);
        if let Some(t) = v.iter().find(|r| r.attr("Type").is_some_and(|t| t.ends_with("/theme"))).and_then(|r| r.attr("Target")) {
            target = format!("visio/{}", t.trim_start_matches("./").trim_start_matches('/'));
        }
    }
    zip_part(z, &target).and_then(|t| parse_xml(&t).ok()).and_then(|n| theme_font(&n)).unwrap_or_default()
}

/// Visio's line end number `kind` and size as one of ours, the nearest there is.
fn line_end(kind: f64, size: f64) -> crate::style::LineEnd {
    use crate::style::{EndSize, LineEnd};
    let kind = match kind.round() as i64 {
        ..=0 => EndKind::None,
        // Open arrows and crow's feet.
        1 | 3 | 7 | 12 | 27 | 28 | 43..=45 => EndKind::Open,
        // Strokes across the line.
        9 | 23..=26 => EndKind::Bar,
        // Circles, squares and diamonds.
        10 | 11 | 20..=22 | 29..=38 | 41 | 42 => EndKind::Dot,
        _ => EndKind::Filled,
    };
    let size = match size.round() as i64 {
        ..=1 => EndSize::Small,
        2 => EndSize::Medium,
        _ => EndSize::Large,
    };
    if kind == EndKind::None { LineEnd::default() } else { LineEnd { kind, size } }
}

fn style_of(doc: &Doc, el: &Node) -> Style {
    let mut s = Style::default();
    let lp = num(doc.cell(el, "LinePattern", "LineStyle"), 1.0);
    s.line = if lp > 0.0 { Some(doc.color(doc.cell(el, "LineColor", "LineStyle")).unwrap_or([0, 0, 0])) } else { None };
    s.line_w = (num(doc.cell(el, "LineWeight", "LineStyle"), 0.01) * IN).clamp(0.0, 50.0);
    // Visio's rounding of all corners (line format) is the corner radius.
    s.radius = (num(doc.cell(el, "Rounding", "LineStyle"), 0.0) * IN).clamp(0.0, 1000.0);
    s.dash = Dash::from_visio(lp as i64);
    s.cap = crate::style::LineCap::from_visio(num(doc.cell(el, "LineCap", "LineStyle"), 0.0) as i64);
    // A shadow: Visio 2000 style (pattern, colour) with the shape's own offset, else the usual
    // 1/8 inch to the right and down.
    if num(doc.cell(el, "ShdwPattern", "FillStyle"), 0.0) > 0.0 {
        let own = num(doc.cell(el, "ShapeShdwType", "FillStyle"), 0.0) > 0.0;
        let off = |name: &str, d: f64| if own { num(doc.cell(el, name, "FillStyle"), d) } else { d };
        s.shadow = Some(crate::style::Shadow {
            color: doc.color(doc.cell(el, "ShdwForegnd", "FillStyle")).unwrap_or([128, 128, 128]),
            dx: off("ShapeShdwOffsetX", 0.125) * IN,
            dy: off("ShapeShdwOffsetY", -0.125) * IN,
            transparency: (num(doc.cell(el, "ShdwForegndTrans", "FillStyle"), 0.0).clamp(0.0, 1.0) * 100.0).round() as u8,
        });
    }
    let fp = num(doc.cell(el, "FillPattern", "FillStyle"), 1.0);
    let mut fill = doc.color(doc.cell(el, "FillForegnd", "FillStyle")).unwrap_or([255, 255, 255]);
    let mut no_back = false;
    if num(doc.cell(el, "FillGradientEnabled", "FillStyle"), 0.0) > 0.5
        && let Some(g) = gradient_of(doc, el)
    {
        fill = g.stops.first().map_or(fill, |st| st.color);
        s.gradient = Some(g);
    }
    // Patterns 2–24: lines and dots in the foreground colour over the background colour.
    if s.gradient.is_none()
        && let Some(p) = crate::pattern::Pattern::from_visio(fp as i64, fill)
    {
        // Our own pattern, its spacing and angle come along in a user cell (while the number is
        // the one written with it).
        let own = section(el, "User").and_then(|u| u.all("Row").find(|r| r.attr("N") == Some(crate::visio_out::PATTERN_ROW))).and_then(|r| own_cell(r, "Value"));
        let own = own.and_then(|c| crate::pattern::Pattern::from_code(c, fill)).filter(|o| o.visio() == p.visio());
        s.pattern = Some(own.unwrap_or(p));
        fill = doc.color(doc.cell(el, "FillBkgnd", "FillStyle")).unwrap_or([255, 255, 255]);
        no_back = num(doc.cell(el, "FillBkgndTrans", "FillStyle"), 0.0) > 0.99;
    } else if fp > 1.5 && s.gradient.is_none() {
        // Visio's old gradients: both colours mixed.
        let back = doc.color(doc.cell(el, "FillBkgnd", "FillStyle")).unwrap_or([255, 255, 255]);
        for (c, b) in fill.iter_mut().zip(back) {
            *c = ((f64::from(*c) + f64::from(b)) / 2.0).round() as u8;
        }
    }
    s.fill = (fp > 0.0 && !no_back).then_some(fill);
    s.transparency = (num(doc.cell(el, "FillForegndTrans", "FillStyle"), 0.0).clamp(0.0, 1.0) * 100.0).round() as u8;
    s.begin = line_end(num(doc.cell(el, "BeginArrow", "LineStyle"), 0.0), num(doc.cell(el, "BeginArrowSize", "LineStyle"), 2.0));
    s.end = line_end(num(doc.cell(el, "EndArrow", "LineStyle"), 0.0), num(doc.cell(el, "EndArrowSize", "LineStyle"), 2.0));
    // Text: the first character row, each value from the shape or else from its text styles
    // (a shape often sets only the size and takes font and colour from its style).
    let ch = |name: &str| doc.row_cell(el, "Character", 0, name, "TextStyle");
    if let Some(c) = doc.color(ch("Color")) {
        s.text.color = c;
    }
    s.text.size_pt = (num(ch("Size"), 12.0 / 72.0) * 72.0).clamp(1.0, 500.0);
    let st = num(ch("Style"), 0.0) as i64;
    s.text.bold = st & 1 != 0;
    s.text.italic = st & 2 != 0;
    s.text.underline = st & 4 != 0;
    s.text.strike = num(ch("Strikethru"), 0.0) > 0.5;
    s.text.font = doc.font_name(ch("Font").unwrap_or("Themed"));
    if let Some(v) = ch("Letterspace").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()) {
        s.text.spacing = (v * 72.0 / s.text.size_pt.max(1.0) * 100.0).clamp(-20.0, 100.0);
    }
    s.text.halign = match num(doc.row_cell(el, "Paragraph", 0, "HorzAlign", "TextStyle"), 1.0) as i64 {
        0 => HAlign::Left,
        2 => HAlign::Right,
        _ => HAlign::Center,
    };
    s.text.valign = match num(doc.cell(el, "VerticalAlign", "TextStyle"), 1.0) as i64 {
        0 => VAlign::Top,
        2 => VAlign::Bottom,
        _ => VAlign::Middle,
    };
    s.text.margin = (num(doc.cell(el, "LeftMargin", "TextStyle"), 0.0556) * IN).clamp(0.0, 100.0);
    s
}

/// The text format of Character row `row` (values the row lacks come from `base`).
fn char_style(doc: &Doc, el: &Node, row: i64, base: &crate::style::TextStyle) -> crate::style::TextStyle {
    let mut t = base.clone();
    let ch = |name: &str| doc.row_cell(el, "Character", row, name, "TextStyle");
    if let Some(c) = doc.color(ch("Color")) {
        t.color = c;
    }
    if let Some(v) = ch("Size").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 0.0) {
        t.size_pt = (v * 72.0).clamp(1.0, 500.0);
    }
    if let Some(st) = ch("Style").and_then(|v| v.trim().parse::<f64>().ok()) {
        let st = st as i64;
        t.bold = st & 1 != 0;
        t.italic = st & 2 != 0;
        t.underline = st & 4 != 0;
    }
    if let Some(v) = ch("Strikethru") {
        t.strike = num(Some(v), 0.0) > 0.5;
    }
    if let Some(f) = ch("Font") {
        t.font = doc.font_name(f);
    }
    // Letter spacing (stored in inches, shown in pt) as % of the text size.
    if let Some(v) = ch("Letterspace").and_then(|v| v.trim().parse::<f64>().ok()).filter(|v| v.is_finite()) {
        t.spacing = (v * 72.0 / t.size_pt.max(1.0) * 100.0).clamp(-20.0, 100.0);
    }
    t
}

/// What the Character rows, Paragraph rows and the Hyperlink section of a shape add to its text
/// `text` (as [`text_of`] gives it) and base format `base` (row 0).
fn rich_of(doc: &Doc, el: &Node, text: &str, base: &crate::style::TextStyle) -> crate::rich::Rich {
    use crate::rich::{CharFmt, ParaFmt, Rich, Script};
    let mut r = Rich::default();
    // The raw text with the row of each character and where paragraphs start with their row.
    let mut raw: Vec<(char, i64)> = Vec::new();
    // The field (row of the Field section) each character belongs to.
    let mut fld_of: Vec<Option<i64>> = Vec::new();
    let mut para_rows: Vec<(usize, i64)> = Vec::new();
    let (mut cp, mut pp) = (0, 0);
    if let Some(t) = el.first("Text") {
        let mut stack: Vec<&Item> = t.items.iter().rev().collect();
        while let Some(i) = stack.pop() {
            let fld = |x: &str, f: Option<i64>, (cp, pp): (i64, i64), raw: &mut Vec<(char, i64)>, fld_of: &mut Vec<Option<i64>>, para_rows: &mut Vec<(usize, i64)>| {
                for c in x.replace("\r\n", "\n").replace('\r', "\n").replace('\u{2028}', "\n").chars() {
                    if c == '\n' || raw.is_empty() {
                        para_rows.push((raw.len() + usize::from(c == '\n'), pp));
                    }
                    raw.push((c, cp));
                    fld_of.push(f);
                }
            };
            match i {
                Item::Text(x) => fld(x, None, (cp, pp), &mut raw, &mut fld_of, &mut para_rows),
                Item::Elem(n) if n.name == "fld" => {
                    let ix = n.attr("IX").and_then(|v| v.parse::<i64>().ok());
                    fld(&n.text(), ix, (cp, pp), &mut raw, &mut fld_of, &mut para_rows);
                }
                Item::Elem(n) if n.name == "cp" => cp = n.attr("IX").and_then(|v| v.parse().ok()).unwrap_or(0),
                Item::Elem(n) if n.name == "pp" => {
                    pp = n.attr("IX").and_then(|v| v.parse().ok()).unwrap_or(0);
                    // A paragraph row set at the start of a paragraph belongs to it.
                    if let Some(last) = para_rows.last_mut()
                        && last.0 == raw.len()
                    {
                        last.1 = pp;
                    }
                }
                Item::Elem(n) => stack.extend(n.items.iter().rev()),
            }
        }
    }
    // The same cut as text_of: line breaks at both ends go.
    let lead = raw.iter().take_while(|(c, _)| *c == '\n').count();
    let len = text.chars().count();
    let rows: Vec<i64> = raw.iter().skip(lead).take(len).map(|(_, r)| *r).collect();
    let flds: Vec<Option<i64>> = fld_of.iter().skip(lead).take(len).copied().collect();
    // Fields whose formula ShapePilot reads stay fields; the others are plain text.
    let field_rows: Vec<(i64, crate::rich::TextField)> = section(el, "Field")
        .map(|sec| {
            sec.all("Row")
                .filter_map(|r| {
                    let ix = r.attr("IX").and_then(|v| v.parse::<i64>().ok())?;
                    let value = r.all("Cell").find(|c| c.attr("N") == Some("Value"))?;
                    let f = value.attr("F")?.trim();
                    if f.is_empty() || f == "Inh" || crate::formula::check(f).is_err() {
                        return None;
                    }
                    let format = own_cell(r, "Format").unwrap_or("").chars().take(200).collect();
                    Some((ix, crate::rich::TextField { id: u32::try_from(ix + 1).unwrap_or(1), formula: f.chars().take(2000).collect(), format }))
                })
                .take(200)
                .collect()
        })
        .unwrap_or_default();
    let mut cache: Vec<(i64, CharFmt)> = Vec::new();
    let mut per: Vec<CharFmt> = Vec::with_capacity(rows.len());
    for row in &rows {
        if *row == 0 {
            per.push(CharFmt::default());
            continue;
        }
        if let Some((_, f)) = cache.iter().find(|(r, _)| r == row) {
            per.push(f.clone());
            continue;
        }
        let t = char_style(doc, el, *row, base);
        let mut f = CharFmt::default();
        if t.font != base.font {
            f.font = Some(t.font.clone());
        }
        if (t.size_pt - base.size_pt).abs() > 1e-6 {
            f.size_pt = Some(t.size_pt);
        }
        if t.color != base.color {
            f.color = Some(t.color);
        }
        if (t.spacing - base.spacing).abs() > 1e-6 {
            f.spacing = Some(t.spacing);
        }
        for (v, a, b) in [(&mut f.bold, t.bold, base.bold), (&mut f.italic, t.italic, base.italic), (&mut f.underline, t.underline, base.underline), (&mut f.strike, t.strike, base.strike)] {
            if a != b {
                *v = Some(a);
            }
        }
        match num(doc.row_cell(el, "Character", *row, "Pos", "TextStyle"), 0.0) as i64 {
            1 => f.script = Some(Script::Super),
            2 => f.script = Some(Script::Sub),
            _ => {}
        }
        cache.push((*row, f.clone()));
        per.push(f);
    }
    for (c, f) in per.iter_mut().zip(&flds) {
        if let Some(ix) = f {
            c.field = field_rows.iter().find(|(i, _)| i == ix).map(|(_, t)| t.clone());
        }
    }
    let mut i = 0;
    while i < per.len() {
        let mut j = i + 1;
        while j < per.len() && per.get(j) == per.get(i) {
            j += 1;
        }
        if let Some(f) = per.get(i).filter(|f| !f.is_empty()) {
            r.runs.push(crate::rich::Span { a: i, b: j, f: f.clone() });
        }
        i = j;
    }
    // Paragraphs: alignment and bullet of their row.
    let base_align = base.halign;
    let mut k = 0;
    for (start, row) in &para_rows {
        if *start < lead {
            continue;
        }
        if k > text.matches('\n').count() {
            break;
        }
        let pa = |name: &str| doc.row_cell(el, "Paragraph", *row, name, "TextStyle");
        let halign = match pa("HorzAlign").map(|v| num(Some(v), 1.0) as i64) {
            Some(0) => Some(HAlign::Left),
            Some(2) => Some(HAlign::Right),
            Some(_) => Some(HAlign::Center),
            None => None,
        }
        .filter(|h| *h != base_align);
        let bullet = num(pa("Bullet"), 0.0) > 0.5;
        r.paras.push(ParaFmt { halign, bullet });
        k += 1;
    }
    while r.paras.last().is_some_and(ParaFmt::is_empty) {
        r.paras.pop();
    }
    r.links = links_of(el);
    r
}

/// The Hyperlink section of a shape.
fn links_of(el: &Node) -> Vec<crate::rich::Hyperlink> {
    let Some(sec) = section(el, "Hyperlink") else { return Vec::new() };
    sec.all("Row")
        .filter(|r| r.attr("Del") != Some("1"))
        .map(|r| {
            let v = |n: &str| own_cell(r, n).unwrap_or("").trim().to_string();
            crate::rich::Hyperlink { text: v("Description"), address: v("Address"), page: v("SubAddress") }
        })
        .filter(|l| !l.is_empty())
        .take(100)
        .collect()
}

/// The text of a shape, line breaks kept.
fn text_of(el: &Node) -> String {
    let t = el.first("Text").map(Node::text).unwrap_or_default();
    let t = t.replace("\r\n", "\n").replace('\r', "\n").replace('\u{2028}', "\n");
    t.trim_matches('\n').chars().take(10_000).collect()
}

/// A ShapePilot shape for one outline (page mm).
fn piece(cx: &mut Ctx, pts: &[P], closed: bool, ellipse: Option<(P, P, P)>, style: &Style, fill: bool, line: bool) -> Option<Shape> {
    let mut st = style.clone();
    if !fill || !closed {
        st.clear_fill();
    }
    if !line {
        st.line = None;
    }
    if !st.filled() && st.line.is_none() {
        return None;
    }
    if !closed {
        st.begin = style.begin.clone();
        st.end = style.end.clone();
    } else {
        st.begin = Default::default();
        st.end = Default::default();
    }
    let id = cx.id();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-6;
    let mut s = if let Some((c, a, b)) = ellipse {
        let (u, v) = ((a.0 - c.0, a.1 - c.1), (b.0 - c.0, b.1 - c.1));
        if (near(u.1, 0.0) && near(v.0, 0.0)) || (near(u.0, 0.0) && near(v.1, 0.0)) {
            let (rx, ry) = (u.0.abs().max(v.0.abs()), u.1.abs().max(v.1.abs()));
            Shape::from_drag(id, Kind::Ellipse, (c.0 - rx, c.1 - ry), (c.0 + rx, c.1 + ry))
        } else {
            Shape::poly(id, pts, true)
        }
    } else {
        let mut p: Vec<P> = pts.to_vec();
        if closed && p.len() > 1 && p.first().zip(p.last()).is_some_and(|(a, b)| near(a.0, b.0) && near(a.1, b.1)) {
            p.pop();
        }
        p.dedup_by(|a, b| near(a.0, b.0) && near(a.1, b.1));
        if p.len() < 2 {
            return None;
        }
        let axis = |a: &P, b: &P| near(a.0, b.0) || near(a.1, b.1);
        if !closed && p.len() == 2 {
            Shape::line(id, p[0], p[1])
        } else if closed && p.len() == 4 && (0..4).all(|i| axis(&p[i], &p[(i + 1) % 4])) {
            let (x0, x1) = (p.iter().map(|q| q.0).fold(f64::INFINITY, f64::min), p.iter().map(|q| q.0).fold(f64::NEG_INFINITY, f64::max));
            let (y0, y1) = (p.iter().map(|q| q.1).fold(f64::INFINITY, f64::min), p.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max));
            Shape::from_drag(id, Kind::Rect, (x0, y0), (x1, y1))
        } else {
            Shape::poly(id, &p, closed && p.len() >= 3)
        }
    };
    s.style = st;
    s.conn = Some(Vec::new());
    Some(s)
}

/// One Visio shape (with its members) as a ShapePilot shape, in page mm.
/// `p` turned about `c` by `deg` degrees.
fn turned(p: P, c: P, deg: f64) -> P {
    if deg == 0.0 {
        return p;
    }
    let (s, k) = deg.to_radians().sin_cos();
    let d = (p.0 - c.0, p.1 - c.1);
    (c.0 + d.0 * k - d.1 * s, c.1 + d.0 * s + d.1 * k)
}

fn convert(cx: &mut Ctx, el: &Node, parent: &Xf, depth: usize) -> Option<Shape> {
    if depth > MAX_DEPTH {
        return None;
    }
    let xf = parent.then(&shape_xf(el));
    let page = |p: P| {
        let q = xf.ap(p);
        (q.0 * IN, q.1 * IN)
    };
    let (w, h) = (cell_num(el, "Width", 0.0), cell_num(el, "Height", 0.0));
    // A turned shape is made straight, in a frame turned back about its middle, and turned at the
    // end: so it keeps its size and its angle. Lines and connectors run from end to end anyway.
    let mid = page((w / 2.0, h / 2.0));
    let turn = if el.all("Cell").any(|c| c.attr("N") == Some("BeginX")) { 0.0 } else { xf.turn() };
    let straight = |p: P| turned(p, mid, -turn);
    let level = |p: P| straight(page(p));
    let style = style_of(cx.doc, el);
    let text = text_of(el);
    let mut own: Vec<Shape> = Vec::new();
    let mut text_only = false;
    if el.attr("Type") == Some("Foreign")
        && let Some(mid) = foreign_picture(el)
    {
        // The picture in a box over the shape, turned like it; Visio's picture cropping (the
        // picture's own size and offset in the shape) becomes the crop.
        let corners: Vec<P> = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].into_iter().map(level).collect();
        let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        let (bw, bh) = (dist(corners[0], corners[1]), dist(corners[0], corners[3]));
        let c = ((corners[0].0 + corners[2].0) / 2.0, (corners[0].1 + corners[2].1) / 2.0);
        let mut s = Shape::from_drag(cx.id(), Kind::Rect, (c.0 - bw / 2.0, c.1 - bh / 2.0), (c.0 + bw / 2.0, c.1 + bh / 2.0));
        s.angle = crate::shapes::norm_angle(xf.angle() - turn);
        let (iw, ih) = (cell_num(el, "ImgWidth", w), cell_num(el, "ImgHeight", h));
        let (ox, oy) = (cell_num(el, "ImgOffsetX", 0.0), cell_num(el, "ImgOffsetY", 0.0));
        let crop = if iw > 1e-9 && ih > 1e-9 { [(-ox / iw).max(0.0), (-oy / ih).max(0.0), ((ox + iw - w) / iw).max(0.0), ((oy + ih - h) / ih).max(0.0)] } else { [0.0; 4] };
        let px = crate::media::get(&mid).and_then(|b| crate::media::dims(&b)).unwrap_or((0, 0));
        s.image = Some(crate::media::Picture { id: mid, px, crop });
        s.style = Style { line: None, ..style.for_text() };
        own.push(s);
    } else if el.attr("Type") == Some("Foreign") {
        let fmt = foreign_format(el);
        let corners: Vec<P> = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].into_iter().map(level).collect();
        let ph = Style { fill: Some([230, 230, 230]), line: Some([128, 128, 128]), dash: Dash::Dashed, line_w: 0.25, ..Style::default() };
        // A box over the shape, turned like it (so it keeps its size and turn for the export).
        let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        let (bw, bh) = (dist(corners[0], corners[1]), dist(corners[0], corners[3]));
        let c = ((corners[0].0 + corners[2].0) / 2.0, (corners[0].1 + corners[2].1) / 2.0);
        let mut boxed = Shape::from_drag(cx.id(), Kind::Rect, (c.0 - bw / 2.0, c.1 - bh / 2.0), (c.0 + bw / 2.0, c.1 + bh / 2.0));
        boxed.angle = crate::shapes::norm_angle(xf.angle() - turn);
        boxed.style = ph.clone();
        if bw > 1e-9 && bh > 1e-9 {
            let mut s = boxed;
            s.text = if fmt.is_empty() { cx.picture.to_string() } else { format!("{} ({fmt})", cx.picture) };
            // The data is kept for the export, with Visio's cropping as for pictures.
            if let Some(mut f) = foreign_data(el) {
                let (iw, ih) = (cell_num(el, "ImgWidth", w), cell_num(el, "ImgHeight", h));
                let (ox, oy) = (cell_num(el, "ImgOffsetX", 0.0), cell_num(el, "ImgOffsetY", 0.0));
                if iw > 1e-9 && ih > 1e-9 {
                    f.crop = [(-ox / iw).max(0.0), (-oy / ih).max(0.0), ((ox + iw - w) / iw).max(0.0), ((oy + ih - h) / ih).max(0.0)];
                }
                f.label = s.text.clone();
                s.foreign = Some(f);
            }
            own.push(s);
        }
    }
    // The outlines of all geometry sections; filled ones lying inside another filled one of the
    // same shape are holes in it (Visio fills the sections together).
    struct Part {
        pts: Vec<P>,
        closed: bool,
        ell: Option<(P, P, P)>,
        fill: bool,
        line: bool,
    }
    let mut parts: Vec<Part> = Vec::new();
    for g in geometry(el) {
        for p in g.paths {
            let pts: Vec<P> = p.pts.iter().map(|q| level(*q)).collect();
            let ell = p.ellipse.map(|(c, a, b)| (level(c), level(a), level(b)));
            let closed = ell.is_some() || (pts.len() > 2 && pts.first().zip(pts.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6));
            parts.push(Part { pts, closed, ell, fill: g.fill, line: g.line });
        }
    }
    let areas: Vec<usize> = (0..parts.len()).filter(|i| parts[*i].closed && parts[*i].fill && parts[*i].pts.len() >= 3).collect();
    let within = |i: usize, j: usize| i != j && parts[i].pts.iter().all(|p| crate::shapes::inside(*p, &parts[j].pts));
    let nesting = |i: usize| areas.iter().filter(|j| within(i, **j)).count();
    let mut hole_of: Vec<Option<usize>> = vec![None; parts.len()];
    for &i in &areas {
        if nesting(i) % 2 == 1 {
            // The smallest even-depth outline around it.
            let size = |j: usize| crate::ops::signed_area(&parts[j].pts).abs();
            hole_of[i] = areas.iter().copied().filter(|j| within(i, *j) && nesting(*j) % 2 == 0).min_by(|x, y| size(*x).total_cmp(&size(*y)));
        }
    }
    for (i, p) in parts.iter().enumerate() {
        if hole_of[i].is_some() {
            continue;
        }
        let holes: Vec<Vec<P>> = (0..parts.len()).filter(|k| hole_of[*k] == Some(i)).map(|k| parts[k].pts.clone()).collect();
        if let Some(s) = piece(cx, &p.pts, p.closed, if holes.is_empty() { p.ell } else { None }, &style, p.fill, p.line) {
            if holes.is_empty() {
                own.push(s);
            } else {
                let mut outer = p.pts.clone();
                if outer.len() > 1 && outer.first().zip(outer.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6) {
                    outer.pop();
                }
                let holes: Vec<Vec<P>> = holes
                    .into_iter()
                    .map(|mut h| {
                        if h.len() > 1 && h.first().zip(h.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) < 1e-6) {
                            h.pop();
                        }
                        h
                    })
                    .collect();
                let mut n = Shape::poly_with_holes(s.id, &outer, &holes);
                n.style = s.style.clone();
                own.push(n);
            }
        }
    }
    let filled = own.iter().any(|s| s.style.filled());
    let mut kids: Vec<Shape> = Vec::new();
    if let Some(list) = el.first("Shapes") {
        for k in list.all("Shape") {
            if let Some(mut s) = convert(cx, k, &xf, depth + 1) {
                s.pin = straight(s.pin);
                s.angle = crate::shapes::norm_angle(s.angle - turn);
                kids.push(s);
            }
        }
    }
    let behind = cell_num(el, "DisplayMode", 2.0) as i64 == 1;
    let mut members: Vec<Shape> = if behind { own.into_iter().chain(kids).collect() } else { kids.into_iter().chain(own).collect() };
    let mut s = match members.len() {
        0 if !text.trim().is_empty() => {
            text_only = true;
            let c: Vec<P> = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)].into_iter().map(level).collect();
            let (x0, x1) = (c.iter().map(|q| q.0).fold(f64::INFINITY, f64::min), c.iter().map(|q| q.0).fold(f64::NEG_INFINITY, f64::max));
            let (y0, y1) = (c.iter().map(|q| q.1).fold(f64::INFINITY, f64::min), c.iter().map(|q| q.1).fold(f64::NEG_INFINITY, f64::max));
            let id = cx.id();
            let mut t = Shape::from_drag(id, Kind::Text, (x0, y0), (x1.max(x0 + 0.1), y1.max(y0 + 0.1)));
            t.style = Style { line: None, ..style.for_text() };
            t
        }
        0 => return None,
        1 if el.attr("Type") != Some("Group") => members.pop().unwrap_or_default(),
        _ => {
            let id = cx.id();
            let mut g = Shape::group(id, members);
            g.style.text = style.text.clone();
            g
        }
    };
    if turn != 0.0 {
        s.pin = turned(s.pin, mid, turn);
        // Without the last digits' noise, which would make -180° of 180°.
        s.angle = crate::shapes::norm_angle(((s.angle + turn) * 1e7).round() / 1e7);
    }
    if num(cx.doc.cell(el, "FillPattern", "FillStyle"), 1.0) > 1.5 && style.pattern.is_none() && style.fill.is_some() && style.gradient.is_none() && filled {
        cx.patterns += 1;
    }
    if !text.trim().is_empty() {
        // A text block sized by its text (TEXTWIDTH, TEXTHEIGHT): Visio works the size out
        // anew whenever the text changes, the stored value may be that of an empty master. The
        // text is kept on its lines (not wrapped) and the size estimated from it.
        let by_text = |name: &str, f: &str| own_formula(el, name).is_some_and(|v| v.to_ascii_uppercase().contains(f));
        let (auto_w, auto_h) = (by_text("TxtWidth", "TEXTWIDTH("), by_text("TxtHeight", "TEXTHEIGHT("));
        let size_in = style.text.size_pt / 72.0;
        let lines: Vec<&str> = text.trim_end_matches(['\n', '\r']).lines().collect();
        let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f64;
        let mut tw = cell_num(el, "TxtWidth", w);
        let mut th = cell_num(el, "TxtHeight", h);
        if auto_w {
            tw = longest * size_in * 0.55 + 0.1;
        }
        if auto_h {
            th = lines.len().max(1) as f64 * size_in * 1.2 + 0.05;
        }
        s.text = text;
        let (tpx, tpy) = (cell_num(el, "TxtPinX", w / 2.0), cell_num(el, "TxtPinY", h / 2.0));
        // The local pin follows the size when it is given as a part of it (as usual).
        let loc = |name: &str, size: f64, auto: bool| if auto && own_formula(el, name).is_some_and(|f| f.contains('*')) { size / 2.0 } else { cell_num(el, name, size / 2.0) };
        let (tlx, tly) = (loc("TxtLocPinX", tw, auto_w), loc("TxtLocPinY", th, auto_h));
        let ta = cell_num(el, "TxtAngle", 0.0);
        let (si, co) = ta.sin_cos();
        let (cx0, cy0) = (tw / 2.0 - tlx, th / 2.0 - tly);
        let centre = page((tpx + cx0 * co - cy0 * si, tpy + cx0 * si + cy0 * co));
        s.style.text = style.text.clone();
        s.rich = rich_of(cx.doc, el, &s.text, &style.text);
        if auto_w {
            s.style.text.wrap = false;
        }
        if !text_only || auto_w || auto_h || ta.abs() > 1e-9 || (xf.angle()).abs() > 1e-9 {
            s.set_text_frame(&TextFrame { c: centre, w: tw.abs() * IN, h: th.abs() * IN, angle: crate::shapes::norm_angle(xf.angle() + ta.to_degrees()) });
        }
    }
    // Connection points as in Visio (none when it has none).
    let pts: Vec<P> = section(el, "Connection")
        .map(|sec| {
            let mut rows: Vec<&Node> = sec.all("Row").filter(|r| r.attr("Del") != Some("1")).collect();
            rows.sort_by_key(|r| ix(r));
            rows.into_iter().map(|r| page((cell_num(r, "X", 0.0), cell_num(r, "Y", 0.0)))).collect()
        })
        .unwrap_or_default();
    s.set_conn_page(&pts);
    if s.rich.links.is_empty() {
        s.rich.links = links_of(el);
    }
    sheet_of(el, &mut s);
    s.sanitize();
    Some(s)
}

/// The picture format of a foreign shape (PNG, JPEG, EMF …).
fn foreign_format(el: &Node) -> String {
    let Some(f) = el.first("ForeignData") else { return String::new() };
    let c = f.attr("CompressionType").unwrap_or("");
    let t = f.attr("ForeignType").unwrap_or("");
    let v = if !c.is_empty() && !c.eq_ignore_ascii_case("none") {
        c
    } else {
        match t {
            "EnhMetaFile" => "EMF",
            "MetaFile" => "WMF",
            "Bitmap" => "BMP",
            "Object" => "OLE",
            other => other,
        }
    };
    v.to_uppercase().chars().take(10).collect()
}

// ---------------------------------------------------------------------------------------------
// The file.

/// What an import found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    /// Masters taken over.
    pub masters: usize,
    /// Pictures that became placeholders.
    pub pictures: usize,
    /// Masters left out (empty or unreadable).
    pub skipped: usize,
    /// Shapes whose fill pattern became a light fill.
    pub patterns: usize,
}

fn zip_bytes(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<Vec<u8>> {
    let f = z.by_name(name).ok()?;
    let mut b = Vec::new();
    f.take(crate::media::MAX_BYTES as u64).read_to_end(&mut b).ok()?;
    Some(b)
}

/// `target` (from a relationship of part `part`) as a path in the package.
fn resolve_target(part: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut dir: Vec<&str> = part.split('/').collect();
    dir.pop();
    for seg in target.split('/') {
        match seg {
            ".." => {
                dir.pop();
            }
            "." | "" => {}
            x => dir.push(x),
        }
    }
    dir.join("/")
}

/// The pictures part `part` refers to (relationship id → picture id), kept in the picture store.
fn part_pictures(z: &mut zip::ZipArchive<Cursor<&[u8]>>, part: &str) -> HashMap<String, String> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let rels = format!("{dir}/_rels/{file}.rels");
    let Some(r) = zip_part(z, &rels).and_then(|t| parse_xml(&t).ok()) else { return HashMap::new() };
    let mut out = HashMap::new();
    for x in r.all("Relationship").take(10_000) {
        let (Some(id), Some(t)) = (x.attr("Id"), x.attr("Target")) else { continue };
        if x.attr("TargetMode") == Some("External") {
            continue;
        }
        let path = resolve_target(part, t);
        if !path.contains("/media/") && !path.contains("/embeddings/") {
            continue;
        }
        let Some(mut mid) = keep_part(z, &path) else { continue };
        // An embedded object: the picture it shows, from its own relationships.
        if path.contains("/embeddings/")
            && let Some(prev) = part_targets(z, &path).into_iter().find_map(|t| keep_part(z, &t))
        {
            mid = format!("{mid}|{prev}");
        }
        out.insert(id.to_string(), mid);
    }
    out
}

/// Keep a package part in the store: a picture as a picture, anything else as raw data.
fn keep_part(z: &mut zip::ZipArchive<Cursor<&[u8]>>, path: &str) -> Option<String> {
    let bytes = zip_bytes(z, path)?;
    if crate::media::sniff(&bytes).is_some() {
        crate::media::put(bytes)
    } else {
        let ext = path.rsplit_once('.').map_or("", |(_, e)| e);
        crate::media::put_raw(bytes, ext)
    }
}

/// The internal targets of the relationships of part `part`, as package paths.
fn part_targets(z: &mut zip::ZipArchive<Cursor<&[u8]>>, part: &str) -> Vec<String> {
    let (dir, file) = part.rsplit_once('/').unwrap_or(("", part));
    let Some(r) = zip_part(z, &format!("{dir}/_rels/{file}.rels")).and_then(|t| parse_xml(&t).ok()) else { return Vec::new() };
    r.all("Relationship").filter(|x| x.attr("TargetMode") != Some("External")).filter_map(|x| x.attr("Target")).take(20).map(|t| resolve_target(part, t)).collect()
}

/// Point the pictures of a part's shapes at the picture store: the relationship id in each
/// ForeignData becomes "media:<picture id>", so it stays valid when a page shape takes it from
/// its master.
fn link_pictures(n: &mut Node, map: &HashMap<String, String>, depth: usize) {
    if map.is_empty() || depth > MAX_DEPTH {
        return;
    }
    let foreign = n.name == "ForeignData";
    for it in &mut n.items {
        let Item::Elem(c) = it else { continue };
        if foreign && c.name == "Rel" {
            for (k, v) in &mut c.attrs {
                if (k == "id" || k.ends_with(":id"))
                    && let Some(mid) = map.get(v.as_str())
                {
                    *v = format!("media:{mid}");
                }
            }
        } else {
            link_pictures(c, map, depth + 1);
        }
    }
}

/// The picture id a foreign shape shows, if it was found and kept.
fn foreign_picture(el: &Node) -> Option<String> {
    let id = el.first("ForeignData")?.first("Rel")?.attr("id")?.strip_prefix("media:")?;
    (crate::media::is_picture(id) && !id.contains('|') && crate::media::get(id).is_some()).then(|| id.to_string())
}

/// The data a foreign shape that cannot be shown keeps (EMF, an embedded object …).
fn foreign_data(el: &Node) -> Option<crate::media::Foreign> {
    let fd = el.first("ForeignData")?;
    let link = fd.first("Rel")?.attr("id")?.strip_prefix("media:")?;
    let (data, preview) = match link.split_once('|') {
        Some((d, p)) => (d, Some(p.to_string())),
        None => (link, None),
    };
    crate::media::get(data)?;
    let attrs = fd.attrs.iter().filter(|(k, _)| !k.contains(':') && k != "xmlns").map(|(k, v)| (k.clone(), v.clone())).collect();
    Some(crate::media::Foreign { attrs, data: data.to_string(), preview, crop: [0.0; 4], label: String::new() })
}

fn zip_part(z: &mut zip::ZipArchive<Cursor<&[u8]>>, name: &str) -> Option<String> {
    let f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.take(MAX_PART).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Read a Visio stencil (.vssx) named `name`; `picture` is the label of picture placeholders
/// ("Bild"). Master ids are `vssx:<name>:<id>`.
pub fn import_vssx(bytes: &[u8], name: &str, picture: &str) -> Result<(Stencil, Report), String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("keine Visio-Schablone ({e})"))?;
    let masters_xml = zip_part(&mut z, "visio/masters/masters.xml").ok_or("keine Visio-Schablone (visio/masters/masters.xml fehlt)")?;
    let masters = parse_xml(&masters_xml)?;
    let rels = zip_part(&mut z, "visio/masters/_rels/masters.xml.rels").map(|t| parse_xml(&t)).transpose()?.unwrap_or_default();
    let targets: HashMap<String, String> = rels.all("Relationship").filter_map(|r| Some((r.attr("Id")?.to_string(), r.attr("Target")?.to_string()))).collect();
    let doc_node = zip_part(&mut z, "visio/document.xml").map(|t| parse_xml(&t)).transpose().ok().flatten();
    let mut doc = Doc::new(doc_node.as_ref());
    doc.theme_font = doc_theme_font(&mut z);
    let mut st = Stencil { name: name.to_string(), masters: Vec::new() };
    let mut rep = Report::default();
    for m in masters.all("Master") {
        if m.attr("Hidden") == Some("1") {
            continue;
        }
        let Some(target) = m.first("Rel").and_then(|r| r.attr("id")).and_then(|id| targets.get(id)) else {
            rep.skipped += 1;
            continue;
        };
        let path = format!("visio/masters/{}", target.trim_start_matches("./").trim_start_matches('/'));
        let Some(mut x) = zip_part(&mut z, &path).and_then(|t| parse_xml(&t).ok()) else {
            rep.skipped += 1;
            continue;
        };
        let pics = part_pictures(&mut z, &path);
        link_pictures(&mut x, &pics, 0);
        let mut cx = Ctx { doc: &doc, next: 0, picture, patterns: 0 };
        let mut found = Vec::new();
        x.find_all("ForeignData", &mut found);
        let pictures = found.iter().filter(|f| f.first("Rel").and_then(|r| r.attr("id")).is_none_or(|v| v.strip_prefix("media:").is_none_or(|id| id.contains('|') || !crate::media::is_picture(id)))).count();
        let mut shapes: Vec<Shape> = Vec::new();
        if let Some(list) = x.first("Shapes") {
            for s in list.all("Shape") {
                if let Some(s) = convert(&mut cx, s, &Xf::ID, 0) {
                    shapes.push(s);
                }
            }
        }
        let mut shape = match shapes.len() {
            0 => {
                rep.skipped += 1;
                continue;
            }
            1 => shapes.pop().unwrap_or_default(),
            _ => {
                let id = cx.id();
                let mut g = Shape::group(id, shapes);
                g.conn = Some(Vec::new());
                g
            }
        };
        let pin = shape.pin;
        shape.shift((-pin.0, -pin.1));
        let label = m.attr("Name").or_else(|| m.attr("NameU")).unwrap_or("Master");
        let id = m.attr("ID").unwrap_or("0");
        st.masters.push(Master { id: format!("vssx:{name}:{id}"), name: label.chars().take(200).collect(), shape });
        rep.masters += 1;
        rep.pictures += pictures;
        rep.patterns += cx.patterns;
        if st.masters.len() >= 5000 {
            break;
        }
    }
    if st.masters.is_empty() {
        return Err("die Schablone enthält keine Master".into());
    }
    Ok((st, rep))
}

// ---------------------------------------------------------------------------------------------
// Visio drawings (.vsdx).

/// What opening a Visio drawing found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawingReport {
    pub pages: usize,
    pub shapes: usize,
    /// Connectors and how many of their ends are glued.
    pub connectors: usize,
    pub glued: usize,
    /// Pictures and embedded objects shown as placeholders.
    pub pictures: usize,
    /// Background pages whose shapes went onto the pages using them.
    pub backgrounds: usize,
    /// Shapes whose fill pattern became a light fill.
    pub patterns: usize,
}

/// The parts a shape and a master shape are merged by.
fn item_key(n: &Node) -> Option<(String, String, String)> {
    match n.name.as_str() {
        "Cell" => Some(("Cell".into(), n.attr("N").unwrap_or("").into(), String::new())),
        "Section" => Some(("Section".into(), n.attr("N").unwrap_or("").into(), n.attr("IX").unwrap_or("").into())),
        "Row" => Some(("Row".into(), n.attr("N").unwrap_or("").into(), n.attr("IX").unwrap_or("").into())),
        "Text" | "ForeignData" | "Data1" | "Data2" | "Data3" => Some((n.name.clone(), String::new(), String::new())),
        _ => None,
    }
}

/// `own` (a section or row of an instance) over `base` (the same of its master): own cells and
/// rows win, the rest comes from the master; rows deleted in the instance go.
fn merge_items(own: &Node, base: &Node, depth: usize) -> Node {
    let mut out = Node { name: own.name.clone(), attrs: own.attrs.clone(), items: Vec::new() };
    for (k, v) in &base.attrs {
        if !out.attrs.iter().any(|(a, _)| a == k) {
            out.attrs.push((k.clone(), v.clone()));
        }
    }
    for b in base.kids() {
        let Some(key) = item_key(b) else { continue };
        if b.name == "Shapes" {
            continue;
        }
        match own.kids().find(|o| item_key(o).as_ref() == Some(&key)) {
            Some(o) if o.attr("Del") == Some("1") => {}
            Some(o) if depth < 4 && matches!(o.name.as_str(), "Section" | "Row") => out.items.push(Item::Elem(merge_items(o, b, depth + 1))),
            Some(o) => out.items.push(Item::Elem(o.clone())),
            None => out.items.push(Item::Elem(b.clone())),
        }
    }
    for o in own.kids() {
        let key = item_key(o);
        // Own parts the master does not have (and anything that is not a cell, section or row).
        if o.name != "Shapes" && (key.is_none() || !base.kids().any(|b| item_key(b) == key)) {
            out.items.push(Item::Elem(o.clone()));
        }
    }
    out
}

/// The master shapes by master id, and their sub-shapes by id.
struct Masters {
    tops: HashMap<String, Node>,
}

/// The sub-shape `id` among the members of `n` (at any depth).
fn sub_shape<'a>(n: &'a Node, id: &str, depth: usize) -> Option<&'a Node> {
    if depth > MAX_DEPTH {
        return None;
    }
    let list = n.first("Shapes")?;
    for k in list.all("Shape") {
        if k.attr("ID") == Some(id) {
            return Some(k);
        }
        if let Some(x) = sub_shape(k, id, depth + 1) {
            return Some(x);
        }
    }
    None
}

/// A shape of a page with everything it takes from its master filled in (members too).
fn resolve_shape(el: &Node, masters: &Masters, base: Option<&Node>, depth: usize) -> Node {
    if depth > MAX_DEPTH {
        return el.clone();
    }
    let master_top = el.attr("Master").and_then(|m| masters.tops.get(m));
    let base = master_top.or(base.filter(|_| el.attr("MasterShape").is_some()));
    // The node this shape's members are looked up in.
    let lookup = master_top.or(base);
    let mut out = match base {
        Some(b) => merge_items(el, b, 0),
        None => {
            let mut n = el.clone();
            n.items.retain(|i| !matches!(i, Item::Elem(k) if k.name == "Shapes"));
            n
        }
    };
    // Members: the instance's own (matched to the master's by MasterShape), then the master's
    // members the instance does not list.
    let mut members: Vec<Node> = Vec::new();
    let mut used: Vec<String> = Vec::new();
    if let Some(list) = el.first("Shapes") {
        for k in list.all("Shape") {
            let b = k.attr("MasterShape").and_then(|id| lookup.and_then(|l| sub_shape(l, id, 0)));
            if let Some(id) = k.attr("MasterShape") {
                used.push(id.to_string());
            }
            members.push(resolve_shape(k, masters, b, depth + 1));
        }
    }
    if let Some(b) = base.and_then(|b| b.first("Shapes")) {
        for k in b.all("Shape") {
            if k.attr("ID").is_some_and(|id| !used.iter().any(|u| u == id)) {
                members.push(resolve_shape(k, masters, None, depth + 1));
            }
        }
    }
    if !members.is_empty() {
        out.items.push(Item::Elem(Node { name: "Shapes".into(), attrs: Vec::new(), items: members.into_iter().map(Item::Elem).collect() }));
    }
    out
}

/// All shape ids in `el` and its members.
fn ids_in(el: &Node, out: &mut Vec<String>, depth: usize) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(id) = el.attr("ID") {
        out.push(id.to_string());
    }
    if let Some(list) = el.first("Shapes") {
        for k in list.all("Shape") {
            ids_in(k, out, depth + 1);
        }
    }
}

/// The shape data of a Visio shape.
fn data_of(el: &Node) -> Vec<crate::shapes::DataField> {
    let Some(sec) = section(el, "Property") else { return Vec::new() };
    sec.all("Row")
        .filter(|r| r.attr("Del") != Some("1"))
        .take(500)
        .map(|r| {
            let txt = |k: &str| own_cell(r, k).unwrap_or("").chars().take(2000).collect::<String>();
            crate::shapes::DataField {
                name: r.attr("N").unwrap_or("").chars().take(200).collect(),
                label: txt("Label"),
                value: txt("Value"),
                prompt: txt("Prompt"),
                kind: cell_num(r, "Type", 0.0) as i32,
                format: txt("Format"),
                invisible: cell_num(r, "Invisible", 0.0) > 0.5,
                unit: r
                    .all("Cell")
                    .find(|c| c.attr("N") == Some("Value"))
                    .and_then(|c| c.attr("U"))
                    .unwrap_or("")
                    .chars()
                    .filter(char::is_ascii_alphanumeric)
                    .take(12)
                    .collect(),
                set: None,
            }
        })
        .collect()
}

/// Drawing units per paper unit of a page (DrawingScale / PageScale), 1 when unknown.
fn drawing_scale(sheet: Option<&Node>) -> f64 {
    let Some(sh) = sheet else { return 1.0 };
    let (ps, ds) = (cell_num(sh, "PageScale", 1.0), cell_num(sh, "DrawingScale", 1.0));
    let k = ds / ps;
    if k.is_finite() && k > 1e-6 && k < 1e6 { k } else { 1.0 }
}

/// A page's settings from its page sheet: size, orientation and scale.
fn page_settings(sheet: Option<&Node>, base: &crate::page::PageSettings) -> crate::page::PageSettings {
    use crate::page::PaperFormat;
    let mut p = base.clone();
    let Some(sh) = sheet else { return p };
    // Layers: rows of the Layer section, numbered by their index.
    p.layers = crate::sheet::Layers::default();
    if let Some(sec) = section(sh, "Layer") {
        for r in sec.all("Row") {
            let v = |n: &str| own_cell(r, n);
            let on = |n: &str, d: f64| num(v(n), d) > 0.5;
            let color = v("Color").filter(|c| c.starts_with('#') && c.len() == 7).and_then(|c| {
                let x = u32::from_str_radix(&c[1..], 16).ok()?;
                Some([(x >> 16) as u8, (x >> 8) as u8, x as u8])
            });
            let id = ix(r).max(0) as u32;
            p.layers.list.push(crate::sheet::Layer {
                id,
                name: v("Name").or_else(|| v("NameUniv")).unwrap_or("Ebene").chars().take(200).collect(),
                visible: on("Visible", 1.0),
                print: on("Print", 1.0),
                locked: on("Lock", 0.0),
                snap: on("Snap", 1.0),
                glue: on("Glue", 1.0),
                color,
                transparency: (num(v("ColorTrans"), 0.0) * 100.0).clamp(0.0, 100.0) as u8,
            });
            if on("Active", 0.0) {
                p.layers.active = Some(id);
            }
        }
    }
    // Visio measures a scaled page in drawing units; the paper is that divided by the scale.
    let k = drawing_scale(Some(sh));
    let (w, h) = ((cell_num(sh, "PageWidth", 0.0) * IN / k) as f32, (cell_num(sh, "PageHeight", 0.0) * IN / k) as f32);
    if w > 1.0 && h > 1.0 {
        let found = PaperFormat::ALL.iter().copied().find(|f| f.portrait_mm().is_some_and(|(a, b)| ((a - w.min(h)).abs() < 1.5) && ((b - w.max(h)).abs() < 1.5)));
        match found {
            Some(f) => {
                p.format = f;
                p.landscape = w > h;
            }
            None => {
                p.format = PaperFormat::Custom;
                p.custom_mm = (w, h);
                p.landscape = false;
            }
        }
    }
    let (ps, ds) = (cell_num(sh, "PageScale", 1.0), cell_num(sh, "DrawingScale", 1.0));
    if ps > 0.0 && ds > 0.0 {
        let r = ds / ps;
        p.scale = if r >= 1.0 { (1.0, r as f32) } else { ((1.0 / r) as f32, 1.0) };
    }
    // Crossings (when the page says): 0 none, 2 vertical lines jump, else horizontal ones; style
    // 1 is a gap, else an arc.
    if own_cell(sh, "LineJumpCode").is_some() {
        use crate::route::JumpStyle;
        let code = cell_num(sh, "LineJumpCode", 1.0) as i64;
        p.routing.jump = if code == 0 {
            JumpStyle::None
        } else if cell_num(sh, "LineJumpStyle", 0.0) as i64 == 1 {
            JumpStyle::Gap
        } else {
            JumpStyle::Arc
        };
        p.routing.jump_horizontal = code != 2;
    }
    p
}

/// The shapes of one page (with what they take from their masters), in page mm; the Visio ids
/// of each shape and its members, by its index.
fn page_shapes(cx: &mut Ctx, content: &Node, masters: &Masters, rep: &mut DrawingReport) -> (Vec<Shape>, Vec<Vec<String>>) {
    let mut shapes = Vec::new();
    let mut ids = Vec::new();
    let Some(list) = content.first("Shapes") else { return (shapes, ids) };
    for el in list.all("Shape") {
        let eff = resolve_shape(el, masters, None, 0);
        let mut found = Vec::new();
        eff.find_all("ForeignData", &mut found);
        let Some(mut s) = convert(cx, &eff, &Xf::ID, 0) else { continue };
        rep.pictures += found.iter().filter(|f| f.first("Rel").and_then(|r| r.attr("id")).is_none_or(|v| v.strip_prefix("media:").is_none_or(|id| id.contains('|') || !crate::media::is_picture(id)))).count();
        if let Some(m) = el.attr("Master") {
            s.master = Some(format!("vsdx:{m}"));
        }
        s.name = eff.attr("Name").or_else(|| eff.attr("NameU")).filter(|n| !n.trim().is_empty()).map(|n| n.chars().take(200).collect());
        s.data = data_of(&eff);
        s.free_fields_to_data();
        let mut v = Vec::new();
        ids_in(el, &mut v, 0);
        // A 1-D shape (a connector): keep its begin and end for the gluing below.
        if own_cell(&eff, "BeginX").is_some() && own_cell(&eff, "EndX").is_some() {
            v.insert(0, format!("1d:{}:{}", cell_num(&eff, "ConLineRouteExt", 0.0) as i64, cell_num(&eff, "ConLineJumpCode", 0.0) as i64));
        }
        shapes.push(s);
        ids.push(v);
    }
    (shapes, ids)
}

/// Make the Visio connectors of a page ShapePilot connectors glued where Visio glued them: an end
/// lying on a connection point (within half a millimetre) is glued to it.
fn link_connectors(shapes: &mut [Shape], ids: &[Vec<String>], connects: Option<&Node>, rep: &mut DrawingReport) {
    use crate::glue::{Glue, Link, Route};
    let top_of = |vid: &str| ids.iter().position(|v| v.iter().any(|x| x == vid));
    let mut ends: HashMap<usize, [bool; 2]> = HashMap::new();
    if let Some(c) = connects {
        for k in c.all("Connect") {
            let (Some(from), Some(cell)) = (k.attr("FromSheet"), k.attr("FromCell")) else { continue };
            let which = match cell {
                "BeginX" => 0,
                "EndX" => 1,
                _ => continue,
            };
            if let Some(i) = top_of(from) {
                ends.entry(i).or_default()[which] = true;
            }
        }
    }
    for i in 0..shapes.len() {
        let Some(marker) = ids[i].first().and_then(|t| t.strip_prefix("1d:")) else { continue };
        let mut parts = marker.split(':');
        let kind = parts.next().unwrap_or("0");
        let jumps = match parts.next() {
            Some("1") => crate::route::Tri::Never,
            Some("2") => crate::route::Tri::Always,
            _ => crate::route::Tri::Page,
        };
        // A connector is an open line through its points.
        let pts = match shapes[i].kind {
            Kind::Line => {
                let (a, b) = shapes[i].ends();
                vec![a, b]
            }
            Kind::Poly if !shapes[i].closed => shapes[i].path(),
            _ => continue,
        };
        if pts.len() < 2 {
            continue;
        }
        let axis = pts.windows(2).all(|w| (w[0].0 - w[1].0).abs() < 1e-6 || (w[0].1 - w[1].1).abs() < 1e-6);
        let route = if kind == "2" {
            Route::Curve
        } else if axis && pts.len() > 2 {
            Route::Ortho
        } else {
            Route::Straight
        };
        let mut pts = pts;
        let mut link = Link { route, jumps, ..Link::default() };
        let glued = ends.get(&i).copied().unwrap_or([false, false]);
        for (k, on) in glued.iter().enumerate() {
            if !on {
                continue;
            }
            let at = if k == 0 { 0 } else { pts.len() - 1 };
            let end = pts[at];
            let mut best: Option<(usize, usize, P, f64)> = None;
            for (j, t) in shapes.iter().enumerate() {
                if j == i || t.link.is_some() {
                    continue;
                }
                for (n, q) in t.conn_points().into_iter().enumerate() {
                    let d = (q.0 - end.0).hypot(q.1 - end.1);
                    if d <= 0.5 && best.is_none_or(|b| d < b.3) {
                        best = Some((j, n, q, d));
                    }
                }
            }
            if let Some((j, n, q, _)) = best {
                pts[at] = q;
                let g = Glue::point(shapes[j].id, n);
                if k == 0 {
                    link.begin = Some(g);
                } else {
                    link.end = Some(g);
                }
                rep.glued += 1;
            }
        }
        let s = &mut shapes[i];
        let n = Shape::poly(s.id, &pts, false);
        s.kind = Kind::Poly;
        s.pin = n.pin;
        s.w = n.w;
        s.h = n.h;
        s.angle = 0.0;
        s.pts = n.pts;
        s.base = n.base;
        s.closed = false;
        s.children.clear();
        s.conn = Some(Vec::new());
        s.link = Some(link);
        rep.connectors += 1;
    }
}

/// Read a Visio drawing (.vsdx): its foreground pages, then its background pages as background
/// sheets behind the pages that use them, the masters as the document stencil. `page` gives the settings Visio does not
/// have (grid, rulers …); `picture` labels picture placeholders.
pub fn import_vsdx(bytes: &[u8], page: &crate::page::PageSettings, picture: &str) -> Result<(crate::doc::Drawing, DrawingReport), String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("keine Visio-Zeichnung ({e})"))?;
    let pages_xml = zip_part(&mut z, "visio/pages/pages.xml").ok_or("keine Visio-Zeichnung (visio/pages/pages.xml fehlt)")?;
    let pages = parse_xml(&pages_xml)?;
    let rel_map = |z: &mut zip::ZipArchive<Cursor<&[u8]>>, part: &str| -> HashMap<String, String> {
        zip_part(z, part)
            .and_then(|t| parse_xml(&t).ok())
            .map(|r| r.all("Relationship").filter_map(|x| Some((x.attr("Id")?.to_string(), x.attr("Target")?.trim_start_matches("./").trim_start_matches('/').to_string()))).collect())
            .unwrap_or_default()
    };
    let page_targets = rel_map(&mut z, "visio/pages/_rels/pages.xml.rels");
    let doc_node = zip_part(&mut z, "visio/document.xml").map(|t| parse_xml(&t)).transpose().ok().flatten();
    let mut doc = Doc::new(doc_node.as_ref());
    doc.theme_font = doc_theme_font(&mut z);
    // Masters: all of them for the shapes that use them, the visible ones for the document stencil.
    let mut masters = Masters { tops: HashMap::new() };
    let mut stencil: Vec<crate::stencil::Master> = Vec::new();
    let mut cx = Ctx { doc: &doc, next: 0, picture, patterns: 0 };
    if let Some(mx) = zip_part(&mut z, "visio/masters/masters.xml").and_then(|t| parse_xml(&t).ok()) {
        let targets = rel_map(&mut z, "visio/masters/_rels/masters.xml.rels");
        for m in mx.all("Master") {
            let (Some(id), Some(target)) = (m.attr("ID"), m.first("Rel").and_then(|r| r.attr("id")).and_then(|r| targets.get(r))) else { continue };
            let part = format!("visio/masters/{target}");
            let Some(mut x) = zip_part(&mut z, &part).and_then(|t| parse_xml(&t).ok()) else { continue };
            let pics = part_pictures(&mut z, &part);
            link_pictures(&mut x, &pics, 0);
            let Some(top) = x.first("Shapes").and_then(|l| l.first("Shape")).cloned() else { continue };
            if m.attr("Hidden") != Some("1")
                && stencil.len() < 5000
                && let Some(mut shape) = convert(&mut cx, &top, &Xf::ID, 0)
            {
                let pin = shape.pin;
                shape.shift((-pin.0, -pin.1));
                let label = m.attr("Name").or_else(|| m.attr("NameU")).unwrap_or("Master");
                stencil.push(crate::stencil::Master { id: format!("vsdx:{id}"), name: label.chars().take(200).collect(), shape });
            }
            masters.tops.insert(id.to_string(), top);
        }
    }
    // The pages: their shapes (and connections) by page id.
    struct Pg {
        id: String,
        name: String,
        background: bool,
        back: Option<String>,
        settings: crate::page::PageSettings,
        shapes: Vec<Shape>,
    }
    let mut rep = DrawingReport::default();
    let mut list: Vec<Pg> = Vec::new();
    for p in pages.all("Page").take(500) {
        let Some(target) = p.first("Rel").and_then(|r| r.attr("id")).and_then(|r| page_targets.get(r)) else { continue };
        let part = format!("visio/pages/{target}");
        let Some(mut content) = zip_part(&mut z, &part).and_then(|t| parse_xml(&t).ok()) else { continue };
        let pics = part_pictures(&mut z, &part);
        link_pictures(&mut content, &pics, 0);
        let (mut shapes, ids) = page_shapes(&mut cx, &content, &masters, &mut rep);
        link_connectors(&mut shapes, &ids, content.first("Connects"), &mut rep);
        // Shapes of a scaled page from drawing units to paper.
        let k = drawing_scale(p.first("PageSheet"));
        if (k - 1.0).abs() > 1e-9 {
            for s in &mut shapes {
                s.scale_from_origin(1.0 / k);
            }
        }
        list.push(Pg {
            id: p.attr("ID").unwrap_or("").to_string(),
            name: p.attr("Name").or_else(|| p.attr("NameU")).unwrap_or("Seite").chars().take(200).collect(),
            background: p.attr("Background") == Some("1"),
            back: p.attr("BackPage").map(str::to_string),
            settings: page_settings(p.first("PageSheet"), page),
            shapes,
        });
    }
    // Background pages become background sheets behind the pages that use them; a background
    // of a background sheet (ShapePilot has no chains) has its shapes copied in at the bottom.
    let sheet_id = |id: &str| list.iter().filter(|p| p.background).position(|p| p.id == id).map(|i| i as u64 + 1);
    let mut out = Vec::new();
    let mut sheets = Vec::new();
    for p in &list {
        let mut shapes: Vec<Shape> = Vec::new();
        let mut settings = p.settings.clone();
        if p.background {
            let mut chain: Vec<&Pg> = Vec::new();
            let mut back = p.back.clone();
            while let Some(b) = back.take() {
                let Some(bp) = list.iter().find(|x| x.id == b) else { break };
                if bp.id == p.id || chain.iter().any(|c| c.id == bp.id) || chain.len() > 20 {
                    break;
                }
                chain.push(bp);
                back = bp.back.clone();
            }
            for bp in chain.iter().rev() {
                for s in &bp.shapes {
                    // Each copy gets its own ids (the background may be under several pages).
                    let mut c = s.clone();
                    let mut next = cx.next + 1;
                    c.renumber(&mut next);
                    cx.next = next - 1;
                    c.link = None;
                    shapes.push(c);
                }
            }
            settings.bg_sheet = sheet_id(&p.id).unwrap_or(0);
        } else if let Some(id) = p.back.as_deref().and_then(sheet_id) {
            settings.background = Some(crate::page::Background { sheet: id, ..crate::page::Background::default() });
        }
        shapes.extend(p.shapes.iter().cloned());
        rep.shapes += shapes.len();
        let page = crate::doc::PageFile { name: p.name.clone(), settings, frame: None, view: None, shapes };
        if p.background { sheets.push(page) } else { out.push(page) }
    }
    rep.backgrounds = list.iter().filter(|p| p.background).count();
    rep.pages = out.len();
    if out.is_empty() {
        return Err("die Visio-Zeichnung enthält keine Seiten".into());
    }
    out.extend(sheets);
    // ShapePilot 1.7 to 1.9.2 wrote every shape without handles and groups without their own
    // text by mistake: a drawing written by ShapePilot gets them back.
    if zip_part(&mut z, "docProps/app.xml").is_some_and(|t| t.contains("<Application>ShapePilot</Application>")) {
        fn fix(s: &mut Shape) {
            s.behavior.handles = true;
            s.behavior.group_text = true;
            s.children.iter_mut().for_each(fix);
        }
        out.iter_mut().flat_map(|p| p.shapes.iter_mut()).for_each(fix);
        stencil.iter_mut().for_each(|m| fix(&mut m.shape));
    }
    let meta = crate::doc::Meta { pages: Vec::new(), styles: styles_of(cx.doc), ..crate::doc::Meta::default() };
    rep.patterns = cx.patterns;
    Ok((crate::doc::Drawing { meta, pages: out, frames: Vec::new(), masters: stencil, history: Default::default() }, rep))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: P, b: P) -> bool {
        (a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6
    }

    #[test]
    fn line_ends_by_visios_numbers() {
        use crate::style::{EndKind, EndSize};
        let k = |n: f64| line_end(n, 2.0).kind;
        assert_eq!([0.0, 1.0, 4.0, 13.0, 10.0, 20.0, 24.0, 9.0].map(k), [EndKind::None, EndKind::Open, EndKind::Filled, EndKind::Filled, EndKind::Dot, EndKind::Dot, EndKind::Bar, EndKind::Bar]);
        assert_eq!([0.0, 2.0, 5.0].map(|n| line_end(4.0, n).size), [EndSize::Small, EndSize::Medium, EndSize::Large]);
    }

    #[test]
    fn a_hatch_stays_one_and_a_mirrored_shape_is_no_half_turn() {
        let d = std::f64::consts::PI;
        let m = |deg: f64, fx: f64| { let (s, c) = (deg * d / 180.0).sin_cos(); Xf([c * fx, s * fx, -s, c, 0.0, 0.0]) };
        assert!((m(30.0, 1.0).turn() - 30.0).abs() < 1e-9 && (m(30.0, -1.0).turn() - 30.0).abs() < 1e-9 && m(0.0, -1.0).turn() == 0.0);
        let el = parse_xml("<Shape ID='1'><Cell N='FillPattern' V='3'/><Cell N='FillForegnd' V='#000000'/><Cell N='FillBkgnd' V='#FFFFFF'/></Shape>").unwrap_or_default();
        let st = style_of(&Doc::new(None), &el);
        assert_eq!((st.fill, st.pattern.as_ref().map(|p| (p.kind.as_str(), p.color))), (Some([255, 255, 255]), Some(("cross", [0, 0, 0]))));
        let el = parse_xml("<Shape ID='1'><Cell N='FillPattern' V='7'/><Cell N='FillForegnd' V='#FF0000'/><Cell N='FillBkgndTrans' V='1'/></Shape>").unwrap_or_default();
        let st = style_of(&Doc::new(None), &el);
        assert_eq!((st.fill, st.pattern.map(|p| (p.kind, p.color))), (None, Some(("vertical".to_string(), [255, 0, 0]))));
        // One of Visio's old gradients: mixed.
        let el = parse_xml("<Shape ID='1'><Cell N='FillPattern' V='30'/><Cell N='FillForegnd' V='#000000'/><Cell N='FillBkgnd' V='#FFFFFF'/></Shape>").unwrap_or_default();
        assert_eq!(style_of(&Doc::new(None), &el).fill, Some([128, 128, 128]));
    }

    #[test]
    fn xml_reader() {
        let x = parse_xml("<?xml version='1.0'?><!-- c --><a x='1' p:y=\"a&amp;b\"><b/>Hi &lt;3<c>x<![CDATA[<y>]]></c></a>").unwrap_or_default();
        assert_eq!(x.name, "a");
        assert_eq!(x.attr("x"), Some("1"));
        assert_eq!(x.attr("y"), Some("a&b"));
        assert_eq!(x.text(), "Hi <3x<y>");
        assert_eq!(x.kids().count(), 2);
        assert!(parse_xml("<a").is_err());
        assert!(parse_xml("").is_err());
        assert_eq!(unescape("&#x41;&#66;&bad;&"), "AB&bad;&");
    }

    #[test]
    fn arcs_and_splines() {
        let v = arc3((1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), 8);
        assert!(v.iter().all(|p| (p.0.hypot(p.1) - 1.0).abs() < 1e-9) && v.iter().all(|p| p.1 >= -1e-9), "{v:?}");
        let v = arc3((1.0, 0.0), (0.0, -1.0), (-1.0, 0.0), 8);
        assert!(v.iter().all(|p| p.1 <= 1e-9), "the other way round");
        // A cubic B-spline through its end points.
        let s = nurbs((0.0, 0.0), (3.0, 0.0), 1.0, 1.0, 0.0, 1.0, Some("NURBS(1, 3, 1, 1, 1, 1, 0, 1, 2, 1, 0, 1)"), 1.0, 1.0);
        assert!(near(*s.last().unwrap_or(&(9.0, 9.0)), (3.0, 0.0)));
        assert!(s.iter().all(|p| p.1 >= -1e-9 && p.1 <= 1.0 + 1e-9), "{s:?}");
        assert_eq!(formula_args(Some("POLYLINE(0, 0, 0.5, 1, 1, 0)"), "POLYLINE"), Some(vec![0.0, 0.0, 0.5, 1.0, 1.0, 0.0]));
        assert_eq!(formula_args(Some("NURBS(1, x)"), "NURBS"), None);
    }

    fn vssx(master: &str) -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        let mut put = |n: &str, t: &str| {
            let _ = z.start_file(n, opt);
            let _ = z.write_all(t.as_bytes());
        };
        put("visio/masters/masters.xml", "<Masters xmlns:r='rel'><Master ID='4' NameU='Box' Name='Kasten'><Rel r:id='rId1'/></Master><Master ID='5' Name='Hidden' Hidden='1'><Rel r:id='rId1'/></Master></Masters>");
        put("visio/masters/_rels/masters.xml.rels", "<Relationships><Relationship Id='rId1' Target='master1.xml'/></Relationships>");
        put("visio/document.xml", "<VisioDocument><StyleSheets><StyleSheet ID='3'><Cell N='LineWeight' V='0.02'/><Cell N='FillForegnd' V='#00ff00'/></StyleSheet></StyleSheets></VisioDocument>");
        put("visio/masters/master1.xml", master);
        z.finish().map(|c| c.into_inner()).unwrap_or_default()
    }

    #[test]
    fn a_master_with_box_text_points_and_picture() {
        let m = "<MasterContents><Shapes>\
            <Shape ID='1' Type='Group' LineStyle='3' FillStyle='3' TextStyle='3'>\
              <Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>\
              <Section N='Connection'><Row T='Connection' IX='0'><Cell N='X' V='0'/><Cell N='Y' V='0.5'/></Row></Section>\
              <Section N='Character'><Row IX='0'><Cell N='Size' V='0.125'/><Cell N='Style' V='1'/><Cell N='Color' V='2'/></Row></Section>\
              <Text>Pumpe</Text>\
              <Shapes>\
                <Shape ID='2' Type='Shape' LineStyle='3' FillStyle='3'>\
                  <Cell N='Rounding' V='0.1'/><Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>\
                  <Section N='Geometry' IX='0'><Row T='RelMoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row>\
                  <Row T='RelLineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row><Row T='RelLineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row>\
                  <Row T='RelLineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='1'/></Row><Row T='RelLineTo' IX='5'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section>\
                </Shape>\
                <Shape ID='3' Type='Foreign'><Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='0.5'/><Cell N='Height' V='0.5'/><Cell N='LocPinX' V='0.25'/><Cell N='LocPinY' V='0.25'/>\
                  <ForeignData ForeignType='Bitmap' CompressionType='PNG'/></Shape>\
                <Shape ID='4' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='0.5'/><Cell N='Width' V='0.4'/><Cell N='Height' V='0.4'/><Cell N='LocPinX' V='0.2'/><Cell N='LocPinY' V='0.2'/>\
                  <Section N='Geometry' IX='0'><Row T='Ellipse' IX='1'><Cell N='X' V='0.2'/><Cell N='Y' V='0.2'/><Cell N='A' V='0.4'/><Cell N='B' V='0.2'/><Cell N='C' V='0.2'/><Cell N='D' V='0.4'/></Row></Section></Shape>\
              </Shapes></Shape></Shapes></MasterContents>";
        let (st, rep) = import_vssx(&vssx(m), "Test", "Bild").unwrap_or_default();
        assert_eq!(rep, Report { masters: 1, pictures: 1, skipped: 0, patterns: 0 });
        assert_eq!(st.masters.len(), 1, "hidden master left out");
        let ms = &st.masters[0];
        assert_eq!((ms.id.as_str(), ms.name.as_str()), ("vssx:Test:4", "Kasten"));
        let g = &ms.shape;
        assert_eq!(g.kind, Kind::Group);
        assert!(near(g.pin, (0.0, 0.0)));
        assert!((g.w - 50.8).abs() < 1e-6 && (g.h - 25.4).abs() < 1e-6, "{} {}", g.w, g.h);
        assert_eq!(g.text, "Pumpe");
        assert_eq!(g.style.text.color, [255, 0, 0]);
        assert!(g.style.text.bold && (g.style.text.size_pt - 9.0).abs() < 1e-9);
        let cp = g.conn_points();
        assert!(cp.iter().any(|p| near(*p, (-25.4, 0.0))), "{cp:?}");
        let leaves = g.leaves();
        let rect = leaves.iter().find(|s| s.kind == Kind::Rect).cloned().unwrap_or_default();
        assert_eq!(rect.style.fill, Some([0, 255, 0]), "fill from the style sheet");
        assert!((rect.style.line_w - 0.508).abs() < 1e-9);
        assert!((rect.style.radius - 2.54).abs() < 1e-9, "Visio rounding becomes the corner radius");
        assert!(leaves.iter().any(|s| s.kind == Kind::Ellipse && (s.w - 10.16).abs() < 1e-6), "{:?}", leaves.iter().map(|s| (s.kind, s.w)).collect::<Vec<_>>());
        assert!(leaves.iter().any(|s| s.text == "Bild (PNG)" && s.style.dash == Dash::Dashed));
        // It round-trips through the ShapePilot stencil file.
        let back = crate::stencil::read(&crate::stencil::write(&st).unwrap_or_default()).unwrap_or_default();
        assert_eq!(back.masters.len(), 1);
    }

    #[test]
    fn bad_files_are_refused() {
        assert!(import_vssx(b"no zip", "x", "Bild").is_err());
        assert!(import_vssx(&vssx("<MasterContents><Shapes></Shapes></MasterContents>"), "x", "Bild").is_err());
        assert!(import_vssx(&vssx("<MasterContents><Shapes><Shape"), "x", "Bild").is_err());
    }

    #[test]
    fn a_drawing_with_background_masters_and_glued_connector() {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        let mut put = |n: &str, t: &str| {
            let _ = z.start_file(n, opt);
            let _ = z.write_all(t.as_bytes());
        };
        let cell = |n: &str, v: f64| format!("<Cell N='{n}' V='{v}'/>");
        let rect = |w: f64, h: f64| {
            format!(
                "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'>{}{}</Row><Row T='LineTo' IX='2'>{}{}</Row><Row T='LineTo' IX='3'>{}{}</Row><Row T='LineTo' IX='4'>{}{}</Row><Row T='LineTo' IX='5'>{}{}</Row></Section>",
                cell("X", 0.0),
                cell("Y", 0.0),
                cell("X", w),
                cell("Y", 0.0),
                cell("X", w),
                cell("Y", h),
                cell("X", 0.0),
                cell("Y", h),
                cell("X", 0.0),
                cell("Y", 0.0)
            )
        };
        let frame = |px: f64, py: f64, w: f64, h: f64| format!("{}{}{}{}{}{}", cell("PinX", px), cell("PinY", py), cell("Width", w), cell("Height", h), cell("LocPinX", w / 2.0), cell("LocPinY", h / 2.0));
        put("visio/pages/pages.xml", "<Pages xmlns:r='rel'><Page ID='0' Name='Übersicht' BackPage='1'><PageSheet><Cell N='PageWidth' V='11.69291338582677'/><Cell N='PageHeight' V='8.267716535433071'/></PageSheet><Rel r:id='rId1'/></Page><Page ID='1' Name='BG' Background='1'><Rel r:id='rId2'/></Page></Pages>");
        put("visio/pages/_rels/pages.xml.rels", "<Relationships><Relationship Id='rId1' Target='page1.xml'/><Relationship Id='rId2' Target='page2.xml'/></Relationships>");
        put("visio/masters/masters.xml", "<Masters xmlns:r='rel'><Master ID='2' Name='Kasten'><Rel r:id='rId1'/></Master></Masters>");
        put("visio/masters/_rels/masters.xml.rels", "<Relationships><Relationship Id='rId1' Target='master1.xml'/></Relationships>");
        let master = format!(
            "<MasterContents><Shapes><Shape ID='5' Type='Shape'>{}{}<Section N='Connection'><Row IX='0'>{}{}</Row><Row IX='1'>{}{}</Row></Section><Text>Box</Text></Shape></Shapes></MasterContents>",
            frame(0.5, 0.25, 1.0, 0.5),
            rect(1.0, 0.5),
            cell("X", 0.0),
            cell("Y", 0.25),
            cell("X", 1.0),
            cell("Y", 0.25)
        );
        put("visio/masters/master1.xml", &master);
        let conn = format!(
            "<Shape ID='3' Type='Shape'>{}{}{}<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'>{}{}</Row><Row T='LineTo' IX='2'>{}{}</Row></Section></Shape>",
            frame(3.5, 2.0, 2.0, 0.0),
            cell("BeginX", 2.5),
            cell("EndX", 4.5),
            cell("X", 0.0),
            cell("Y", 0.0),
            cell("X", 2.0),
            cell("Y", 0.0)
        );
        let page1 = format!(
            "<PageContents><Shapes><Shape ID='1' Type='Shape' Master='2'>{}</Shape><Shape ID='2' Type='Shape' Master='2'>{}<Section N='Property'><Row N='Host'><Cell N='Label' V='Hostname'/><Cell N='Value' V='srv01'/></Row></Section></Shape>{conn}</Shapes><Connects><Connect FromSheet='3' FromCell='BeginX' ToSheet='1' ToCell='Connections.X2'/><Connect FromSheet='3' FromCell='EndX' ToSheet='2' ToCell='Connections.X1'/></Connects></PageContents>",
            frame(2.0, 2.0, 1.0, 0.5),
            frame(5.0, 2.0, 1.0, 0.5)
        );
        put("visio/pages/page1.xml", &page1);
        put("visio/pages/page2.xml", &format!("<PageContents><Shapes><Shape ID='1' Type='Shape'>{}{}<Text>Rahmen</Text></Shape></Shapes></PageContents>", frame(5.0, 4.0, 10.0, 7.0), rect(10.0, 7.0)));
        let bytes = z.finish().map(|c| c.into_inner()).unwrap_or_default();
        let (d, rep) = import_vsdx(&bytes, &crate::page::PageSettings::default(), "Bild").unwrap_or_default();
        assert_eq!((rep.pages, rep.backgrounds, rep.connectors, rep.glued), (1, 1, 1, 2));
        assert_eq!(d.pages.len(), 2, "the page and its background sheet");
        let p = &d.pages[0];
        let bg = &d.pages[1];
        assert!(bg.settings.bg_sheet > 0 && p.settings.background.as_ref().map(|b| b.sheet) == Some(bg.settings.bg_sheet));
        assert_eq!(bg.shapes.first().map(|s| s.text.as_str()), Some("Rahmen"), "the background on its sheet");
        assert_eq!(p.name, "Übersicht");
        assert_eq!((p.settings.format, p.settings.landscape), (crate::page::PaperFormat::A4, true));
        assert_eq!(p.shapes.len(), 3, "two boxes, connector");
        let b1 = &p.shapes[0];
        assert_eq!((b1.kind, b1.text.as_str(), b1.master.as_deref()), (Kind::Rect, "Box", Some("vsdx:2")), "geometry and text from the master");
        assert_eq!(b1.conn_points().len(), 2);
        assert_eq!(p.shapes[1].data.first().map(|f| (f.label.as_str(), f.value.as_str())), Some(("Hostname", "srv01")));
        let c = &p.shapes[2];
        let l = c.link.clone().unwrap_or_default();
        assert_eq!(l.begin, Some(crate::glue::Glue::point(b1.id, 1)));
        assert_eq!(l.end, Some(crate::glue::Glue::point(p.shapes[1].id, 0)));
        let (a, b) = crate::glue::link_ends(c).unwrap_or_default();
        assert!(near(a, (63.5, 50.8)) && near(b, (114.3, 50.8)), "{a:?} {b:?}");
        assert_eq!(d.masters.len(), 1);
        assert!(import_vsdx(b"nope", &crate::page::PageSettings::default(), "Bild").is_err());
    }

    #[test]
    fn pictures_of_a_drawing_are_kept() {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        let mut put = |n: &str, t: &[u8]| {
            let _ = z.start_file(n, opt);
            let _ = z.write_all(t);
        };
        let mut png = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
        png.extend_from_slice(&[0, 0, 0, 40, 0, 0, 0, 20, 99]);
        put("visio/pages/pages.xml", b"<Pages xmlns:r='rel'><Page ID='0' Name='S'><PageSheet><Cell N='PageWidth' V='11.69'/><Cell N='PageHeight' V='8.27'/></PageSheet><Rel r:id='rId1'/></Page></Pages>");
        put("visio/pages/_rels/pages.xml.rels", b"<Relationships><Relationship Id='rId1' Target='page1.xml'/></Relationships>");
        put("visio/pages/_rels/page1.xml.rels", b"<Relationships><Relationship Id='rId7' Target='../media/image1.png'/><Relationship Id='rId8' Target='../media/image2.emf'/></Relationships>");
        put("visio/media/image1.png", &png);
        put("visio/media/image2.emf", b"\x01\x00\x00\x00 emf");
        let frame = "<Cell N='PinX' V='2'/><Cell N='PinY' V='2'/><Cell N='Width' V='2'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='1'/><Cell N='LocPinY' V='0.5'/>";
        let page = format!(
            "<PageContents xmlns:r='rel'><Shapes>\
               <Shape ID='1' Type='Foreign'>{frame}<Cell N='ImgWidth' V='4'/><Cell N='ImgHeight' V='1'/><Cell N='ImgOffsetX' V='-1'/><Cell N='ImgOffsetY' V='0'/><ForeignData ForeignType='Bitmap' CompressionType='PNG'><Rel r:id='rId7'/></ForeignData></Shape>\
               <Shape ID='2' Type='Foreign'>{frame}<ForeignData ForeignType='EnhMetaFile'><Rel r:id='rId8'/></ForeignData></Shape>\
             </Shapes></PageContents>"
        );
        put("visio/pages/page1.xml", page.as_bytes());
        let bytes = z.finish().map(|c| c.into_inner()).unwrap_or_default();
        let (d, rep) = import_vsdx(&bytes, &crate::page::PageSettings::default(), "Bild").unwrap_or_default();
        assert_eq!(rep.pictures, 1, "only the EMF stays a placeholder");
        let shapes = d.pages.first().map(|p| p.shapes.clone()).unwrap_or_default();
        let pic = shapes.first().and_then(|s| s.image.clone()).unwrap_or_default();
        assert_eq!(pic.px, (40, 20));
        assert!(crate::media::get(&pic.id).is_some());
        // 4 inches of picture in a 2-inch box, starting 1 inch to the left: a quarter cut away
        // at each side.
        assert!((pic.crop[0] - 0.25).abs() < 1e-9 && (pic.crop[2] - 0.25).abs() < 1e-9, "{:?}", pic.crop);
        assert!((shapes[0].w - 50.8).abs() < 1e-6);
        assert!(shapes.get(1).is_some_and(|s| s.image.is_none()));
        // The EMF is kept for the export.
        let f = shapes.get(1).and_then(|s| s.foreign.clone()).unwrap_or_default();
        assert_eq!(f.kind(), "EnhMetaFile");
        assert_eq!(crate::media::get(&f.data).map(|b| b.len()), Some(8));
        // The drawing file keeps the picture.
        let file = crate::doc::write(&d).unwrap_or_default();
        let back = crate::doc::read(&file).map(|r| r.0).unwrap_or_default();
        assert_eq!(back.pages[0].shapes[0].image.as_ref().map(|p| p.id.clone()), Some(pic.id.clone()));
        let names: Vec<String> = zip::ZipArchive::new(Cursor::new(file.as_slice())).map(|a| a.file_names().filter_map(|n| n.ok().map(|c| c.to_string())).collect()).unwrap_or_default();
        assert!(names.contains(&format!("media/{}", pic.id)));
    }

    #[test]
    fn fonts_from_styles_and_theme_gradients_and_text_sized_blocks() {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let opt = zip::write::SimpleFileOptions::default();
        let mut put = |n: &str, t: &str| {
            let _ = z.start_file(n, opt);
            let _ = z.write_all(t.as_bytes());
        };
        let geo = "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1'/><Cell N='Y' V='0'/></Row>\
                   <Row T='LineTo' IX='3'><Cell N='X' V='1'/><Cell N='Y' V='1'/></Row><Row T='LineTo' IX='4'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row></Section>";
        let frame = "<Cell N='PinX' V='2'/><Cell N='PinY' V='2'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/>";
        put("visio/pages/pages.xml", "<Pages xmlns:r='rel'><Page ID='0' Name='S'><PageSheet><Cell N='PageWidth' V='11.69'/><Cell N='PageHeight' V='8.27'/></PageSheet><Rel r:id='rId1'/></Page></Pages>");
        put("visio/pages/_rels/pages.xml.rels", "<Relationships><Relationship Id='rId1' Target='page1.xml'/></Relationships>");
        put("visio/_rels/document.xml.rels", "<Relationships><Relationship Id='rId9' Type='http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme' Target='theme/theme2.xml'/></Relationships>");
        put("visio/theme/theme1.xml", "<a:theme><a:fontScheme><a:minorFont><a:latin typeface='Wrong'/></a:minorFont></a:fontScheme></a:theme>");
        put("visio/theme/theme2.xml", "<a:theme><a:fontScheme><a:majorFont><a:latin typeface='Cambria'/></a:majorFont><a:minorFont><a:latin typeface='Calibri'/></a:minorFont></a:fontScheme></a:theme>");
        put(
            "visio/document.xml",
            "<VisioDocument><StyleSheets>\
               <StyleSheet ID='6' NameU='Theme'><Section N='Character'><Row IX='0'><Cell N='Font' V='Themed'/><Cell N='Color' V='#112233'/><Cell N='Style' V='1'/><Cell N='Size' V='0.1'/></Row></Section>\
                 <Section N='FillGradient'><Row IX='0'><Cell N='GradientStopPosition' V='0'/></Row><Row IX='1'><Cell N='GradientStopPosition' V='1'/><Cell N='GradientStopColorTrans' V='0.5'/></Row></Section></StyleSheet>\
               <StyleSheet ID='3' NameU='Normal' TextStyle='6' FillStyle='6'/>\
             </StyleSheets></VisioDocument>",
        );
        let page = format!(
            "<PageContents><Shapes>\
               <Shape ID='1' Type='Shape' TextStyle='3'>{frame}{geo}<Section N='Character'><Row IX='0'><Cell N='Size' V='0.125'/></Row></Section><Text>initial</Text></Shape>\
               <Shape ID='2' Type='Shape' FillStyle='3'>{frame}{geo}<Cell N='FillGradientEnabled' V='1'/><Cell N='FillGradientDir' V='11'/>\
                 <Section N='FillGradient'><Row IX='0'><Cell N='GradientStopColor' V='#e7e4cd'/></Row><Row IX='1'><Cell N='GradientStopColor' V='#ff6600'/></Row></Section></Shape>\
               <Shape ID='3' Type='Shape'>{frame}{geo}<Cell N='TxtWidth' V='0.1' F='TEXTWIDTH(TheText)'/><Cell N='TxtHeight' V='0.3' F='TEXTHEIGHT(TheText,TxtWidth)'/>\
                 <Cell N='TxtLocPinX' V='0.05' F='TxtWidth*0.5'/><Cell N='TxtPinY' V='-0.2'/><Text>AD Connector</Text></Shape>\
             </Shapes></PageContents>"
        );
        put("visio/pages/page1.xml", &page);
        let bytes = z.finish().map(|c| c.into_inner()).unwrap_or_default();
        let (d, _) = import_vsdx(&bytes, &crate::page::PageSettings::default(), "Bild").unwrap_or_default();
        let shapes = d.pages.first().map(|p| p.shapes.clone()).unwrap_or_default();
        assert_eq!(shapes.len(), 3);
        // Size from the shape; font (the theme's via "Themed"), colour and bold from the style.
        let t = &shapes[0].style.text;
        assert_eq!((t.font.as_str(), t.color, t.bold), ("Calibri", [0x11, 0x22, 0x33], true));
        assert!((t.size_pt - 9.0).abs() < 1e-9);
        // The gradient: rectangular from the top right corner, colours from the shape, positions
        // and transparency from the style.
        let g = shapes[1].style.gradient.clone().unwrap_or_default();
        assert_eq!((g.kind, g.origin), (GradKind::Rect, (1.0, 1.0)));
        assert_eq!(g.stops.iter().map(|s| (s.pos, s.color, s.transparency)).collect::<Vec<_>>(), vec![(0.0, [0xe7, 0xe4, 0xcd], 0), (1.0, [0xff, 0x66, 0x00], 50)]);
        assert_eq!(shapes[1].style.fill, Some([0xe7, 0xe4, 0xcd]));
        // A text block sized by its text: kept on one line, about as wide as the text.
        let a = &shapes[2];
        assert!(!a.style.text.wrap);
        let f = a.text_frame();
        assert!(f.w > 20.0 && f.w < 60.0, "{}", f.w);
        assert!(f.c.1 < a.pin.1 - 10.0, "below the shape: {:?}", f.c);
    }
}
