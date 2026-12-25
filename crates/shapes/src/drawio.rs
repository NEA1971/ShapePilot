//! draw.io (diagrams.net) drawings: reading .drawio/.xml files (uncompressed or compressed
//! diagrams) into pages and shapes, and writing pages as an uncompressed .drawio file.
//!
//! draw.io measures in pixels with the y axis down; 100 px are taken as one inch (1 px =
//! 0.254 mm), so draw.io's A4 page (827 × 1169 px) is an A4 page here.

use std::collections::HashMap;
use std::io::{Read, Write};

use crate::glue::{Glue, Link, Route};
use crate::shapes::{DataField, Kind, P, Shape};
use crate::style::{Dash, EndKind, HAlign, Rgb, Shadow, VAlign};
use crate::visio::{Node, parse_xml};

/// mm per draw.io pixel.
pub const K: f64 = 0.254;
/// Largest decompressed diagram.
const MAX_INFLATE: u64 = 64 << 20;
/// Most cells read per page, most pages.
const MAX_CELLS: usize = 200_000;
const MAX_PAGES: usize = 500;
/// Deepest nesting of groups.
const MAX_DEPTH: usize = 50;
/// draw.io's default page (A4 portrait) in px.
const A4_PX: (f64, f64) = (827.0, 1169.0);

/// One page read from or written to a draw.io file.
#[derive(Clone, Debug)]
pub struct DrawioPage {
    pub name: String,
    pub settings: crate::page::PageSettings,
    pub shapes: Vec<Shape>,
}

/// What reading found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReadReport {
    pub pages: usize,
    pub shapes: usize,
    pub connectors: usize,
    /// Connector ends glued to shapes.
    pub glued: usize,
    /// Pictures that are not in the file (links to the internet) and became placeholders.
    pub pictures: usize,
    /// Symbols of libraries (Cisco, AWS …) shown as rectangles with their label.
    pub unknown: usize,
}

/// What writing put out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WriteReport {
    pub pages: usize,
    pub shapes: usize,
    pub connectors: usize,
    pub pictures: usize,
}

/// Texts and helpers reading needs from the interface.
pub struct ReadOpts<'a> {
    /// Label of a picture placeholder.
    pub picture: &'a str,
    /// Name of a layer without a name ("Ebene" → "Ebene 2").
    pub layer: &'a str,
    /// Name of a page without a name ("Seite" → "Seite-2").
    pub page: &'a str,
    /// An SVG picture as PNG (`None`: shown as a placeholder).
    pub svg: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
}

/// Whether a file name looks like a draw.io drawing (.drawio, or .xml holding one).
pub fn is_drawio_name(name: &str) -> bool {
    let l = name.to_ascii_lowercase();
    l.ends_with(".drawio") || l.ends_with(".dio")
}

/// Whether `bytes` hold a draw.io drawing (for .xml files).
pub fn looks_like_drawio(bytes: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(4096)]).to_string();
    head.contains("<mxfile") || head.contains("<mxGraphModel")
}

// ---------------------------------------------------------------------------------------------
// Encodings: base64, raw deflate, URL encoding (draw.io compresses a diagram as
// base64(deflateRaw(encodeURIComponent(xml)))).

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64_encode(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16) | (u32::from(*c.get(1).unwrap_or(&0)) << 8) | u32::from(*c.get(2).unwrap_or(&0));
        let ch = |i: u32| char::from(B64[((n >> i) & 63) as usize]);
        out.push(ch(18));
        out.push(ch(12));
        out.push(if c.len() > 1 { ch(6) } else { '=' });
        out.push(if c.len() > 2 { ch(0) } else { '=' });
    }
    out
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b' ' | b'\n' | b'\r' | b'\t' => continue,
            _ => return None,
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(out)
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(h) = s.get(i + 1..i + 3)
            && let Ok(v) = u8::from_str_radix(h, 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A compressed diagram (or stencil) as its XML text.
pub fn decompress(s: &str) -> Option<String> {
    let raw = base64_decode(s.trim())?;
    let mut buf = Vec::new();
    flate2::read::DeflateDecoder::new(raw.as_slice()).take(MAX_INFLATE).read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf).to_string();
    Some(if text.trim_start().starts_with('<') { text } else { url_decode(&text) })
}

/// XML text compressed the way draw.io does.
pub fn compress(xml: &str) -> String {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    if e.write_all(url_encode(xml).as_bytes()).is_err() {
        return String::new();
    }
    e.finish().map(|b| base64_encode(&b)).unwrap_or_default()
}

/// Text from an HTML label: line breaks for <br> and block ends, tags dropped, entities decoded.
pub fn html_to_text(h: &str) -> String {
    let mut out = String::with_capacity(h.len());
    let mut rest = h;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(end) = rest[i..].find('>') else {
            out.push_str(&rest[i..]);
            rest = "";
            break;
        };
        let tag = rest[i + 1..i + end].trim().to_ascii_lowercase();
        let name: String = tag.trim_start_matches('/').chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        let closing = tag.starts_with('/');
        if name == "br" || (closing && matches!(name.as_str(), "div" | "p" | "li" | "tr" | "h1" | "h2" | "h3" | "h4")) {
            out.push('\n');
        } else if !closing && matches!(name.as_str(), "div" | "p" | "li") && !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        rest = &rest[i + end + 1..];
    }
    out.push_str(rest);
    let out = decode_entities(&out);
    out.trim_end_matches('\n').to_string()
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest.find(';').filter(|e| *e <= 10) else {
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
            "nbsp" => Some(' '),
            _ => {
                let code = if let Some(h) = ent.strip_prefix("#x").or_else(|| ent.strip_prefix("#X")) {
                    u32::from_str_radix(h, 16).ok()
                } else if let Some(d) = ent.strip_prefix('#') {
                    d.parse::<u32>().ok()
                } else {
                    None
                };
                code.and_then(char::from_u32).map(|c| if c == '\u{a0}' { ' ' } else { c })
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

/// Text for an XML attribute value.
fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\n' => o.push_str("&#xa;"),
            '\r' => {}
            '\t' => o.push_str("&#x9;"),
            c if (c as u32) < 0x20 => {}
            c => o.push(c),
        }
    }
    o
}

// ---------------------------------------------------------------------------------------------
// Styles: "name;key=value;key=value".

#[derive(Clone, Debug, Default)]
struct Sty {
    /// The bare names (named styles like "ellipse", "text", "edgeLabel").
    names: Vec<String>,
    map: HashMap<String, String>,
}

impl Sty {
    fn parse(s: &str) -> Sty {
        let mut st = Sty::default();
        for part in s.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            match part.split_once('=') {
                Some((k, v)) => {
                    st.map.insert(k.trim().to_string(), v.trim().to_string());
                }
                None => st.names.push(part.to_string()),
            }
        }
        st
    }

    fn get(&self, k: &str) -> Option<&str> {
        self.map.get(k).map(String::as_str)
    }

    fn num(&self, k: &str) -> Option<f64> {
        self.get(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite())
    }

    fn on(&self, k: &str) -> bool {
        self.get(k).is_some_and(|v| v == "1" || v == "true")
    }

    fn has(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    /// The shape: `shape=…`, else the first bare name that is one.
    fn shape(&self) -> String {
        if let Some(s) = self.get("shape") {
            return s.to_string();
        }
        for n in &self.names {
            if KNOWN_NAMES.contains(&n.as_str()) || n.starts_with("mxgraph.") {
                return n.clone();
            }
        }
        String::new()
    }

    /// A colour: `Some(Some(c))` set, `Some(None)` "none", `None` not set (or "default").
    fn color(&self, k: &str) -> Option<Option<Rgb>> {
        let v = self.get(k)?;
        let v = v.strip_prefix("light-dark(").map_or(v, |r| r.split(',').next().unwrap_or(r));
        if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
            return Some(None);
        }
        parse_color(v).map(Some)
    }
}

/// Shape names draw.io writes as a bare style name.
const KNOWN_NAMES: [&str; 18] = [
    "rect",
    "rounded",
    "ellipse",
    "doubleEllipse",
    "rhombus",
    "triangle",
    "text",
    "label",
    "image",
    "swimlane",
    "group",
    "hexagon",
    "parallelogram",
    "trapezoid",
    "line",
    "cloud",
    "cylinder",
    "actor",
];

fn parse_color(v: &str) -> Option<Rgb> {
    let h = v.trim().strip_prefix('#')?;
    let full: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.chars().take(6).collect() };
    if full.len() != 6 {
        return None;
    }
    let x = u32::from_str_radix(&full, 16).ok()?;
    Some([(x >> 16) as u8, (x >> 8) as u8, x as u8])
}

fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

// ---------------------------------------------------------------------------------------------
// Reading.

#[derive(Clone, Debug, Default)]
struct Geo {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    relative: bool,
    points: Vec<(f64, f64)>,
    source: Option<(f64, f64)>,
    target: Option<(f64, f64)>,
}

#[derive(Clone, Debug, Default)]
struct Cell {
    id: String,
    parent: Option<String>,
    value: String,
    style: Sty,
    vertex: bool,
    edge: bool,
    source: Option<String>,
    target: Option<String>,
    geo: Option<Geo>,
    visible: bool,
    collapsed: bool,
    data: Vec<(String, String)>,
}

fn num_attr(n: &Node, k: &str) -> f64 {
    n.attr(k).and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite()).unwrap_or(0.0)
}

fn point(n: &Node) -> (f64, f64) {
    (num_attr(n, "x"), num_attr(n, "y"))
}

fn geometry(n: &Node) -> Geo {
    let mut g = Geo { x: num_attr(n, "x"), y: num_attr(n, "y"), w: num_attr(n, "width"), h: num_attr(n, "height"), ..Geo::default() };
    g.relative = n.attr("relative") == Some("1");
    for k in n.kids() {
        match (k.name.as_str(), k.attr("as")) {
            ("mxPoint", Some("sourcePoint")) => g.source = Some(point(k)),
            ("mxPoint", Some("targetPoint")) => g.target = Some(point(k)),
            ("Array", Some("points")) => g.points = k.all("mxPoint").take(10_000).map(point).collect(),
            _ => {}
        }
    }
    g
}

fn cell_of(c: &Node, wrapper: Option<&Node>) -> Cell {
    let mut cell = Cell {
        id: wrapper.and_then(|w| w.attr("id")).or_else(|| c.attr("id")).unwrap_or("").to_string(),
        parent: c.attr("parent").map(str::to_string),
        value: wrapper.map_or_else(|| c.attr("value").unwrap_or(""), |w| w.attr("label").unwrap_or("")).to_string(),
        style: Sty::parse(c.attr("style").unwrap_or("")),
        vertex: c.attr("vertex") == Some("1"),
        edge: c.attr("edge") == Some("1"),
        source: c.attr("source").map(str::to_string),
        target: c.attr("target").map(str::to_string),
        geo: c.first("mxGeometry").map(geometry),
        visible: c.attr("visible") != Some("0"),
        collapsed: c.attr("collapsed") == Some("1"),
        data: Vec::new(),
    };
    if let Some(w) = wrapper {
        cell.data = w
            .attrs
            .iter()
            .filter(|(k, _)| !matches!(k.as_str(), "id" | "label" | "placeholders" | "tooltip" | "link" | "tags"))
            .take(500)
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
    }
    cell
}

fn cells_of(root: &Node) -> Vec<Cell> {
    let mut v = Vec::new();
    for n in root.kids().take(MAX_CELLS) {
        match n.name.as_str() {
            "mxCell" => v.push(cell_of(n, None)),
            "UserObject" | "object" => {
                if let Some(c) = n.first("mxCell") {
                    v.push(cell_of(c, Some(n)));
                }
            }
            _ => {}
        }
    }
    v
}

/// The text of a cell's label.
fn label(c: &Cell) -> String {
    if c.style.on("html") || c.value.contains("<br") || c.value.contains("<div") {
        html_to_text(&c.value)
    } else {
        c.value.clone()
    }
}

struct Pager<'a> {
    cells: &'a [Cell],
    kids: HashMap<&'a str, Vec<usize>>,
    by_id: HashMap<&'a str, usize>,
    /// The page height in mm (y is flipped).
    height: f64,
    /// Added to every draw.io point (to bring shapes left or above the page onto it).
    shift: (f64, f64),
    next: u64,
    /// Shape id of each converted vertex, and the id of the top-level shape it is in.
    ids: HashMap<String, (u64, u64)>,
    opts: &'a ReadOpts<'a>,
    rep: &'a mut ReadReport,
}

impl Pager<'_> {
    fn mm(&self, p: (f64, f64)) -> P {
        ((p.0 + self.shift.0) * K, self.height - (p.1 + self.shift.1) * K)
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// The absolute top-left (px) of cell `i`'s coordinate origin for its children.
    fn origin_of(&self, i: usize, depth: usize) -> (f64, f64) {
        let c = &self.cells[i];
        let own = c.geo.as_ref().filter(|_| c.vertex).map_or((0.0, 0.0), |g| (g.x, g.y));
        match c.parent.as_deref().and_then(|p| self.by_id.get(p)) {
            Some(&p) if depth < MAX_DEPTH && self.cells[p].vertex => {
                let o = self.origin_of(p, depth + 1);
                (o.0 + own.0, o.1 + own.1)
            }
            _ => own,
        }
    }

    /// Convert vertex `i` whose parent's origin is `origin` (px); `None` for cells that are no
    /// shapes (labels of connectors, hidden ones).
    fn vertex(&mut self, i: usize, origin: (f64, f64), top: Option<u64>, depth: usize) -> Option<Shape> {
        let cells = self.cells;
        let c = &cells[i];
        if !c.visible || c.style.has("edgeLabel") {
            return None;
        }
        let g = c.geo.clone().unwrap_or_default();
        if g.relative {
            return None;
        }
        let x0 = origin.0 + g.x;
        let y0 = origin.1 + g.y;
        let id = self.id();
        let top_id = top.unwrap_or(id);
        self.ids.insert(c.id.clone(), (id, top_id));
        let shape_name = c.style.shape();
        let kids: Vec<usize> = if depth < MAX_DEPTH && !c.collapsed { self.kids.get(c.id.as_str()).cloned().unwrap_or_default() } else { Vec::new() };
        let kid_vertices: Vec<usize> = kids.into_iter().filter(|k| self.cells[*k].vertex).collect();
        let own = if shape_name == "group" { None } else { Some(self.plain(i, (x0, y0), id)) };
        if kid_vertices.is_empty() {
            return own;
        }
        let mut members: Vec<Shape> = own.into_iter().collect();
        for k in kid_vertices {
            if let Some(s) = self.vertex(k, (x0, y0), Some(top_id), depth + 1) {
                members.push(s);
            }
        }
        if members.len() == 1 && shape_name != "group" {
            return members.pop();
        }
        // The group takes the id the cell was given; its own shape gets a fresh one.
        let gid = id;
        if let Some(first) = members.first_mut()
            && first.id == id
        {
            first.id = self.id();
            let fid = first.id;
            self.ids.insert(c.id.clone(), (fid, top_id));
        }
        if members.is_empty() {
            return None;
        }
        let mut grp = Shape::group(gid, members);
        if shape_name == "group" {
            grp.text = label(c);
        }
        Some(grp)
    }

    /// The shape of one vertex without its children; `tl` is its top-left in px.
    fn plain(&mut self, i: usize, tl: (f64, f64), id: u64) -> Shape {
        let cells = self.cells;
        let c = &cells[i];
        let st = &c.style;
        let g = c.geo.clone().unwrap_or_default();
        let (w, h) = (g.w.max(0.0), g.h.max(0.0));
        let a = self.mm(tl);
        let b = self.mm((tl.0 + w, tl.1 + h));
        let name = st.shape();
        let mut unknown = false;
        let mut s = match name.as_str() {
            "ellipse" | "doubleEllipse" => Shape::from_drag(id, Kind::Ellipse, a, b),
            "text" => Shape::from_drag(id, Kind::Text, a, b),
            "rhombus" | "triangle" | "hexagon" | "parallelogram" | "trapezoid" => {
                let pts = outline(&name, st, w, h).into_iter().map(|p| self.mm((tl.0 + p.0, tl.1 + p.1))).collect::<Vec<_>>();
                Shape::poly(id, &pts, true)
            }
            n if n.starts_with("stencil(") => match stencil_outline(n, w, h) {
                Some(rings) if rings.first().is_some_and(|r| r.len() >= 3) => {
                    let mut rings = rings.into_iter().map(|r| r.into_iter().map(|p| self.mm((tl.0 + p.0, tl.1 + p.1))).collect::<Vec<_>>());
                    let outer = rings.next().unwrap_or_default();
                    // Rings inside the outline are holes in it.
                    let holes: Vec<Vec<P>> = rings.filter(|r| r.len() >= 3 && r.iter().all(|p| crate::shapes::inside(*p, &outer))).collect();
                    if holes.is_empty() { Shape::poly(id, &outer, true) } else { Shape::poly_with_holes(id, &outer, &holes) }
                }
                _ => {
                    unknown = true;
                    Shape::from_drag(id, Kind::Rect, a, b)
                }
            },
            "" | "rect" | "rounded" | "label" | "swimlane" | "image" => Shape::from_drag(id, Kind::Rect, a, b),
            _ => {
                unknown = true;
                Shape::from_drag(id, Kind::Rect, a, b)
            }
        };
        if unknown {
            self.rep.unknown += 1;
        }
        s.text = label(c);
        let is_text = name == "text";
        let is_image = name == "image";
        // Text shapes have neither fill nor line unless the style gives them.
        if is_text || is_image {
            s.style.fill = None;
            s.style.line = None;
        }
        apply_style(&mut s, st, w.min(h), false);
        if name == "swimlane" {
            s.style.text.valign = VAlign::Top;
        }
        if is_image {
            self.picture(&mut s, st);
        }
        if let Some(r) = st.num("rotation")
            && r.abs() > 1e-9
        {
            s.angle = crate::shapes::norm_angle(-r);
        }
        s.data = c
            .data
            .iter()
            .map(|(k, v)| DataField { name: k.clone(), label: k.clone(), value: v.clone(), ..DataField::default() })
            .collect();
        s
    }

    fn picture(&mut self, s: &mut Shape, st: &Sty) {
        let src = st.get("image").unwrap_or("");
        let pic = src.strip_prefix("data:").and_then(|rest| {
            let (head, data) = rest.split_once(',')?;
            let bytes = base64_decode(data)?;
            let bytes = if head.contains("svg") { (self.opts.svg)(&bytes)? } else { bytes };
            let px = crate::media::dims(&bytes)?;
            let id = crate::media::put(bytes)?;
            Some(crate::media::Picture::new(&id, px))
        });
        match pic {
            Some(p) => s.image = Some(p),
            None => {
                self.rep.pictures += 1;
                s.style.line = Some(crate::style::BLACK);
                s.style.dash = Dash::Dashed;
                if s.text.is_empty() {
                    s.text = self.opts.picture.to_string();
                }
            }
        }
    }

    /// The top-level shape holding vertex `cell` and the place of `cell` (shape id, cell box).
    fn end_at(&self, shapes: &[Shape], cell: Option<&str>) -> Option<(usize, u64, bool)> {
        let (id, top) = *self.ids.get(cell?)?;
        let at = shapes.iter().position(|s| s.id == top)?;
        Some((at, id, id == top))
    }

    /// The box (mm) of cell `cell` on the page: its top-left in px and size.
    fn cell_box(&self, cell: &str) -> Option<(P, P)> {
        let &i = self.by_id.get(cell)?;
        let g = self.cells[i].geo.as_ref()?;
        let o = self.origin_of(i, 0);
        Some((self.mm(o), self.mm((o.0 + g.w, o.1 + g.h))))
    }

    /// Convert edge `i` into a connector glued to the shapes it joins.
    fn edge(&mut self, i: usize, shapes: &[Shape]) -> Option<Shape> {
        let cells = self.cells;
        let c = &cells[i];
        if !c.visible {
            return None;
        }
        let st = c.style.clone();
        let g = c.geo.clone().unwrap_or_default();
        let origin = match c.parent.as_deref().and_then(|p| self.by_id.get(p)) {
            Some(&p) if self.cells[p].vertex => self.origin_of(p, 0),
            _ => (0.0, 0.0),
        };
        let at = |p: (f64, f64)| (p.0 + origin.0, p.1 + origin.1);
        let way: Vec<P> = g.points.iter().map(|p| self.mm(at(*p))).collect();
        let src = self.end_at(shapes, c.source.as_deref());
        let tgt = self.end_at(shapes, c.target.as_deref());
        let loose_a = g.source.map(|p| self.mm(at(p)));
        let loose_b = g.target.map(|p| self.mm(at(p)));
        // A rough place for each end first (to find the side toward the other end).
        let rough = |e: Option<(usize, u64, bool)>, loose: Option<P>| e.map(|(k, _, _)| shapes[k].pin).or(loose);
        let ra = rough(src, loose_a);
        let rb = rough(tgt, loose_b);
        let toward_a = way.first().copied().or(rb).or(ra)?;
        let toward_b = way.last().copied().or(ra).or(rb)?;
        let fixed = |kx: &str, ky: &str, cell: Option<&String>| -> Option<P> {
            let (fx, fy) = (st.num(kx)?, st.num(ky)?);
            let (p, q) = self.cell_box(cell?)?;
            Some((p.0 + fx * (q.0 - p.0), p.1 + fy * (q.1 - p.1)))
        };
        let fa = fixed("exitX", "exitY", c.source.as_ref()).map(|p| (p, st.get("exitPerimeter") != Some("0")));
        let fb = fixed("entryX", "entryY", c.target.as_ref()).map(|p| (p, st.get("entryPerimeter") != Some("0")));
        let mut glued = 0usize;
        let mut end = |e: Option<(usize, u64, bool)>, loose: Option<P>, toward: P, fix: Option<(P, bool)>| -> (Option<P>, Option<Glue>) {
            let Some((k, _, top)) = e else { return (loose, None) };
            let t = &shapes[k];
            let (p, n) = match fix {
                Some((f, perimeter)) => {
                    // Given in the box before it is turned.
                    let f = t.to_page((f.0 - t.pin.0, f.1 - t.pin.1));
                    let foot = t.edge_foot(f).map(|e| e.at);
                    let f = if perimeter { foot.unwrap_or(f) } else { f };
                    // Files give these parts with few digits.
                    let near = (0.006 * t.w.max(t.h)).max(0.3);
                    let pts = t.conn_points();
                    match pts.iter().enumerate().min_by(|a, b| dist(*a.1, f).total_cmp(&dist(*b.1, f))) {
                        Some((n, q)) if dist(*q, f) <= near => (*q, n),
                        // Not at a connection point: glued right there.
                        _ => {
                            let edge = foot.is_some_and(|q| dist(q, f) <= near);
                            let g = Glue::place(t, f, edge);
                            let p = crate::glue::glue_pos(std::slice::from_ref(t), &g).map_or(f, |x| x.1);
                            glued += 1;
                            return (Some(p), Some(g));
                        }
                    }
                }
                None => crate::glue::nearest_point(t, toward),
            };
            glued += 1;
            let g = if top && fix.is_none() { Glue::dynamic(t.id, n) } else { Glue::point(t.id, n) };
            (Some(p), Some(g))
        };
        let (a, ga) = end(src, loose_a, toward_a, fa);
        let (b, gb) = end(tgt, loose_b, toward_b, fb);
        let (a, b) = (a.or(way.first().copied())?, b.or(way.last().copied())?);
        self.rep.glued += glued;
        let style_name = st.get("edgeStyle").unwrap_or("");
        let route = if st.on("curved") {
            Route::Curve
        } else if matches!(style_name, "orthogonalEdgeStyle" | "elbowEdgeStyle" | "entityRelationEdgeStyle" | "isometricEdgeStyle") {
            Route::Ortho
        } else {
            Route::Straight
        };
        let mut link = Link { route, begin: ga, end: gb, ..Link::default() };
        let pts: Vec<P> = if way.is_empty() {
            let da = src.and_then(|(k, _, _)| crate::glue::exit_dir(&shapes[k], a));
            let db = tgt.and_then(|(k, _, _)| crate::glue::exit_dir(&shapes[k], b));
            crate::glue::link_points(a, b, &link, da, db)
        } else {
            link.points = way.clone();
            link.ends = Some((a, b));
            let mut v = vec![a];
            v.extend(way.iter().copied());
            v.push(b);
            v
        };
        let id = self.id();
        let mut s = Shape::poly(id, &pts, false);
        s.style.fill = None;
        apply_style(&mut s, &st, 0.0, true);
        s.link = Some(link);
        let mut text = label(&self.cells[i]);
        // Labels on the connector (children of the edge).
        for &k in self.kids.get(self.cells[i].id.as_str()).map(Vec::as_slice).unwrap_or(&[]) {
            let t = label(&self.cells[k]);
            if !t.trim().is_empty() {
                if !text.is_empty() {
                    text.push('\n');
                }
                text.push_str(&t);
            }
        }
        s.text = text;
        s.data = self.cells[i]
            .data
            .iter()
            .map(|(k, v)| DataField { name: k.clone(), label: k.clone(), value: v.clone(), ..DataField::default() })
            .collect();
        self.rep.connectors += 1;
        Some(s)
    }
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The outline (px, from the top-left, y down) of draw.io's simple polygon shapes.
fn outline(name: &str, st: &Sty, w: f64, h: f64) -> Vec<(f64, f64)> {
    let size = |d: f64, of: f64| {
        let v = st.num("size").unwrap_or(d);
        if st.on("fixedSize") { v.clamp(0.0, of / 2.0) } else { (v.clamp(0.0, 0.5)) * of }
    };
    match name {
        "rhombus" => vec![(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)],
        "triangle" => match st.get("direction").unwrap_or("east") {
            "west" => vec![(w, 0.0), (0.0, h / 2.0), (w, h)],
            "north" => vec![(0.0, h), (w / 2.0, 0.0), (w, h)],
            "south" => vec![(0.0, 0.0), (w, 0.0), (w / 2.0, h)],
            _ => vec![(0.0, 0.0), (w, h / 2.0), (0.0, h)],
        },
        "hexagon" => {
            let s = size(0.25, w);
            vec![(s, 0.0), (w - s, 0.0), (w, h / 2.0), (w - s, h), (s, h), (0.0, h / 2.0)]
        }
        "parallelogram" => {
            let s = size(0.2, w);
            vec![(0.0, h), (s, 0.0), (w, 0.0), (w - s, h)]
        }
        _ => {
            let s = size(0.2, w);
            vec![(0.0, h), (s, 0.0), (w - s, 0.0), (w, h)]
        }
    }
}

/// The rings of a `stencil(…)` shape scaled to `w` × `h` px: the parts of its first path
/// (curves by their end points).
fn stencil_outline(style: &str, w: f64, h: f64) -> Option<Vec<Vec<(f64, f64)>>> {
    let inner = style.strip_prefix("stencil(")?.strip_suffix(')')?;
    let xml = decompress(inner)?;
    let shape = &parse_xml(&xml).ok().filter(|n| n.name == "shape")?;
    let (sw, sh) = (num_attr(shape, "w").max(1e-9), num_attr(shape, "h").max(1e-9));
    let mut paths = Vec::new();
    for part in ["background", "foreground"] {
        if let Some(p) = shape.first(part) {
            p.find_all("path", &mut paths);
        }
    }
    let path = paths.first()?;
    let mut rings: Vec<Vec<(f64, f64)>> = Vec::new();
    for k in path.kids().take(10_000) {
        if matches!(k.name.as_str(), "move" | "line" | "quad" | "curve" | "arc") {
            let (x, y) = match k.name.as_str() {
                "quad" => (num_attr(k, "x2"), num_attr(k, "y2")),
                "curve" => (num_attr(k, "x3"), num_attr(k, "y3")),
                _ => (num_attr(k, "x"), num_attr(k, "y")),
            };
            let q = (x / sw * w, y / sh * h);
            match rings.last_mut() {
                Some(r) if k.name != "move" => r.push(q),
                _ => rings.push(vec![q]),
            }
        }
    }
    Some(rings)
}

fn end_kind(v: Option<&str>, fill: bool, default: EndKind) -> EndKind {
    match v {
        None => default,
        Some("none") | Some("") => EndKind::None,
        Some("open" | "openThin" | "openAsync") => EndKind::Open,
        Some("oval" | "circle" | "circlePlus") => EndKind::Dot,
        Some("dash" | "cross" | "ERone" | "ERmandOne") => EndKind::Bar,
        Some(_) if !fill => EndKind::Open,
        Some(_) => EndKind::Filled,
    }
}

/// Colours, line, text and the like from a draw.io style.
fn apply_style(s: &mut Shape, st: &Sty, short: f64, edge: bool) {
    if !edge {
        match st.color("fillColor") {
            Some(c) => s.style.fill = c,
            None if s.style.filled() => s.style.fill = Some(crate::style::WHITE),
            None => {}
        }
    }
    if !edge && let Some(color) = s.style.fill {
        // Hatches: the fill colour is that of the lines, there is no background. Our own files say
        // more in a key draw.io leaves alone.
        let kind = match st.get("fillStyle") {
            Some("hatch" | "hachure" | "dashed" | "zigzag" | "zigzag-line") => Some("horizontal"),
            Some("cross-hatch") => Some("cross"),
            Some("dots") => Some("dots_grid"),
            _ => None,
        };
        if let Some(kind) = kind {
            let own = st.get("shapepilotPattern").and_then(|v| v.rsplit_once('/')).and_then(|(code, back)| Some((crate::pattern::Pattern::from_code(code, color)?, crate::style::from_hex(back))));
            (s.style.pattern, s.style.fill) = match own {
                Some((p, back)) => (Some(p), back),
                None => {
                    let gap = st.num("hachureGap").filter(|g| *g > 0.0).unwrap_or(if st.on("sketch") { 4.0 } else { 10.0 }).max(1.0);
                    let turn = if kind == "dots_grid" { 0.0 } else { -st.num("hachureAngle").unwrap_or(-45.0) };
                    let (kind, turn) = match (kind, turn.rem_euclid(180.0)) {
                        ("horizontal", t) if (t - 45.0).abs() < 4.5 => ("diag_up", 0.0),
                        ("horizontal", t) if (t - 135.0).abs() < 4.5 => ("diag_down", 0.0),
                        ("horizontal", t) if (t - 90.0).abs() < 0.5 => ("vertical", 0.0),
                        ("cross", t) if (t.rem_euclid(90.0) - 45.0).abs() < 4.5 => ("diag_cross", 0.0),
                        ("cross", t) if t.rem_euclid(90.0) < 0.5 => ("cross", 0.0),
                        k => k,
                    };
                    let mut p = crate::pattern::Pattern { color, spacing: gap * K, angle: turn, ..crate::pattern::Pattern::new(kind) };
                    (p.sanitize().then_some(p), None)
                }
            };
        }
    }
    match st.color("strokeColor") {
        Some(c) => s.style.line = c,
        None if s.style.line.is_some() || edge => s.style.line = Some(crate::style::BLACK),
        None => {}
    }
    s.style.line_w = st.num("strokeWidth").unwrap_or(1.0).clamp(0.0, 100.0) * K;
    if st.on("dashed") {
        let pat = st.get("dashPattern").unwrap_or("");
        s.style.dash = if pat.starts_with("1 ") { Dash::Dotted } else { Dash::Dashed };
    }
    let opacity = st.num("opacity").or_else(|| st.num("fillOpacity"));
    if let Some(o) = opacity {
        s.style.transparency = (100.0 - o).clamp(0.0, 100.0) as u8;
    }
    if st.on("shadow") {
        s.style.shadow = Some(Shadow::default());
    }
    if st.on("rounded") && !edge && s.kind == Kind::Rect {
        let r = if st.on("absoluteArcSize") { st.num("arcSize").unwrap_or(10.0) / 2.0 } else { short * st.num("arcSize").unwrap_or(15.0) / 100.0 };
        s.style.radius = (r * K).max(0.0);
    }
    if edge {
        s.style.end.kind = end_kind(st.get("endArrow"), st.get("endFill") != Some("0"), EndKind::Filled);
        s.style.begin.kind = end_kind(st.get("startArrow"), st.get("startFill") != Some("0"), EndKind::None);
    }
    let t = &mut s.style.text;
    if let Some(Some(c)) = st.color("fontColor") {
        t.color = c;
    }
    t.size_pt = st.num("fontSize").unwrap_or(12.0).clamp(1.0, 1000.0) * 0.72;
    if let Some(f) = st.get("fontFamily").filter(|f| !f.is_empty()) {
        t.font = f.to_string();
    }
    let fs = st.num("fontStyle").unwrap_or(0.0) as i64;
    t.bold = fs & 1 != 0;
    t.italic = fs & 2 != 0;
    t.underline = fs & 4 != 0;
    t.strike = fs & 8 != 0;
    t.halign = match st.get("align") {
        Some("left") => HAlign::Left,
        Some("right") => HAlign::Right,
        _ => HAlign::Center,
    };
    t.valign = match st.get("verticalAlign") {
        Some("top") => VAlign::Top,
        Some("bottom") => VAlign::Bottom,
        _ => VAlign::Middle,
    };
    t.wrap = st.get("whiteSpace") == Some("wrap");
    if let Some(Some(c)) = st.color("labelBackgroundColor") {
        t.bg = Some(c);
    }
}

/// The page settings of a draw.io page `w` × `h` mm.
fn settings_for(base: &crate::page::PageSettings, w: f64, h: f64) -> crate::page::PageSettings {
    use crate::page::PaperFormat;
    let mut p = base.clone();
    p.layers = crate::sheet::Layers::default();
    p.guides.clear();
    p.crosses.clear();
    p.clines.clear();
    p.views.clear();
    p.background = None;
    p.bg_sheet = 0;
    let (w, h) = (w as f32, h as f32);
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
    p
}

/// The bounds (px) of all vertices and edge points, absolute.
fn bounds(pg: &Pager<'_>) -> Option<(f64, f64, f64, f64)> {
    let mut b: Option<(f64, f64, f64, f64)> = None;
    let mut add = |x: f64, y: f64| {
        b = Some(match b {
            None => (x, y, x, y),
            Some((a, c, d, e)) => (a.min(x), c.min(y), d.max(x), e.max(y)),
        });
    };
    for (i, c) in pg.cells.iter().enumerate() {
        let Some(g) = c.geo.as_ref() else { continue };
        if c.vertex && !g.relative {
            let o = pg.origin_of(i, 0);
            add(o.0, o.1);
            add(o.0 + g.w, o.1 + g.h);
        } else if c.edge {
            let o = match c.parent.as_deref().and_then(|p| pg.by_id.get(p)) {
                Some(&p) if pg.cells[p].vertex => pg.origin_of(p, 0),
                _ => (0.0, 0.0),
            };
            for p in g.points.iter().chain(g.source.iter()).chain(g.target.iter()) {
                add(o.0 + p.0, o.1 + p.1);
            }
        }
    }
    b
}

fn read_model(model: &Node, name: String, base: &crate::page::PageSettings, opts: &ReadOpts<'_>, rep: &mut ReadReport) -> Option<DrawioPage> {
    let root = model.first("root")?;
    let cells = cells_of(root);
    let mut by_id: HashMap<&str, usize> = HashMap::new();
    let mut kids: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, c) in cells.iter().enumerate() {
        by_id.entry(c.id.as_str()).or_insert(i);
        if let Some(p) = c.parent.as_deref() {
            kids.entry(p).or_default().push(i);
        }
    }
    let pw = model.attr("pageWidth").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 10.0).unwrap_or(A4_PX.0);
    let ph = model.attr("pageHeight").and_then(|v| v.parse::<f64>().ok()).filter(|v| v.is_finite() && *v > 10.0).unwrap_or(A4_PX.1);
    // The layers: children of the root cell (the cell without parent).
    let root_ids: Vec<&str> = cells.iter().filter(|c| c.parent.is_none()).map(|c| c.id.as_str()).collect();
    let layers: Vec<usize> = cells.iter().enumerate().filter(|(_, c)| c.parent.as_deref().is_some_and(|p| root_ids.contains(&p)) && !c.vertex && !c.edge).map(|(i, _)| i).collect();
    let mut pg = Pager { cells: &cells, kids, by_id, height: 0.0, shift: (0.0, 0.0), next: 0, ids: HashMap::new(), opts, rep };
    // Shapes left of or above the page come onto it; a drawing larger than the page makes it
    // larger by whole pages (as draw.io shows it).
    let (mut w_px, mut h_px) = (pw, ph);
    if let Some((x0, y0, x1, y1)) = bounds(&pg) {
        let sx = if x0 < 0.0 { (-x0 / pw).ceil() * pw } else { 0.0 };
        let sy = if y0 < 0.0 { (-y0 / ph).ceil() * ph } else { 0.0 };
        pg.shift = (sx, sy);
        w_px = ((x1 + sx) / pw).ceil().clamp(1.0, 50.0) * pw;
        h_px = ((y1 + sy) / ph).ceil().clamp(1.0, 50.0) * ph;
    }
    let mut settings = settings_for(base, w_px * K, h_px * K);
    // y is flipped against the page as set (a standard size may differ from px × 0.254 a little).
    pg.height = f64::from(settings.size_mm().1);
    let layered = layers.len() > 1;
    let mut shapes: Vec<Shape> = Vec::new();
    for (n, &l) in layers.iter().enumerate() {
        let lc = &cells[l];
        if layered {
            let name = if lc.value.trim().is_empty() { format!("{} {}", opts.layer, n + 1) } else { html_to_text(&lc.value) };
            settings.layers.list.push(crate::sheet::Layer {
                id: n as u32,
                name: name.chars().take(200).collect(),
                visible: lc.visible,
                locked: lc.style.on("locked"),
                ..crate::sheet::Layer::default()
            });
        }
        let members: Vec<usize> = pg.kids.get(lc.id.as_str()).cloned().unwrap_or_default();
        for i in members.iter().copied().filter(|i| cells[*i].vertex) {
            if let Some(mut s) = pg.vertex(i, (0.0, 0.0), None, 0) {
                if layered {
                    s.layers = vec![n as u32];
                }
                shapes.push(s);
            }
        }
    }
    // Connectors after the shapes they join (each on its layer, on top of the shapes there).
    let edges: Vec<(usize, Option<u32>)> = cells
        .iter()
        .enumerate()
        .filter(|(_, c)| c.edge)
        .map(|(i, _)| {
            // The layer: the first ancestor that is a layer.
            let mut at = i;
            let mut layer = None;
            for _ in 0..MAX_DEPTH {
                let Some(&p) = cells[at].parent.as_deref().and_then(|p| pg.by_id.get(p)) else { break };
                if let Some(n) = layers.iter().position(|l| *l == p) {
                    layer = Some(n as u32);
                    break;
                }
                at = p;
            }
            (i, layer)
        })
        .collect();
    for (i, layer) in edges {
        if let Some(mut s) = pg.edge(i, &shapes) {
            if layered && let Some(n) = layer {
                s.layers = vec![n];
            }
            shapes.push(s);
        }
    }
    pg.rep.shapes += shapes.len();
    Some(DrawioPage { name, settings, shapes })
}

/// Read a draw.io file (.drawio or .xml): its pages with their shapes.
pub fn read(bytes: &[u8], base: &crate::page::PageSettings, opts: &ReadOpts<'_>) -> Result<(Vec<DrawioPage>, ReadReport), String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let doc = parse_xml(text)?;
    let mut rep = ReadReport::default();
    let mut pages = Vec::new();
    let mut models: Vec<(String, Node)> = Vec::new();
    if doc.name == "mxfile" {
        let file = &doc;
        for (n, d) in file.all("diagram").take(MAX_PAGES).enumerate() {
            let name = d.attr("name").filter(|s| !s.trim().is_empty()).map_or_else(|| format!("{}-{}", opts.page, n + 1), str::to_string);
            let model = match d.first("mxGraphModel") {
                Some(m) => Some(m.clone()),
                None => {
                    let t = d.text();
                    decompress(&t).and_then(|x| parse_xml(&x).ok()).filter(|r| r.name == "mxGraphModel")
                }
            };
            match model {
                Some(m) => models.push((name.chars().take(200).collect(), m)),
                None => return Err(format!("Seite „{name}“ ist nicht lesbar")),
            }
        }
    } else if doc.name == "mxGraphModel" {
        models.push((format!("{}-1", opts.page), doc.clone()));
    } else {
        return Err("keine draw.io-Zeichnung".into());
    }
    for (name, m) in &models {
        if let Some(p) = read_model(m, name.clone(), base, opts, &mut rep) {
            pages.push(p);
        }
    }
    if pages.is_empty() {
        return Err("die draw.io-Zeichnung enthält keine Seiten".into());
    }
    rep.pages = pages.len();
    Ok((pages, rep))
}

// ---------------------------------------------------------------------------------------------
// Writing.

struct Out<'a> {
    xml: String,
    next: u64,
    /// Cell id of each top-level shape id on the page.
    cell_of: HashMap<u64, String>,
    height: f64,
    to_png: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
    rep: WriteReport,
}

impl Out<'_> {
    fn px(&self, p: P) -> (f64, f64) {
        (p.0 / K, (self.height - p.1) / K)
    }

    fn cell_id(&mut self) -> String {
        self.next += 1;
        format!("cell-{}", self.next)
    }
}

fn f(v: f64) -> String {
    let v = if v.is_finite() { (v * 100.0).round() / 100.0 } else { 0.0 };
    let s = format!("{v}");
    if s == "-0" { "0".into() } else { s }
}

/// A part of a size (0 to 1), fine enough for large shapes.
fn part(v: f64) -> String {
    if v.is_finite() { format!("{}", (v.clamp(0.0, 1.0) * 1e6).round() / 1e6) } else { "0".into() }
}

fn style_text(s: &Shape, st: &mut String) {
    let t = &s.style.text;
    st.push_str(&format!("fontColor={};fontSize={};", hex(t.color), f(t.size_pt / 0.72)));
    if !t.font.is_empty() {
        st.push_str(&format!("fontFamily={};", t.font.replace(';', " ")));
    }
    let fs = i32::from(t.bold) | (i32::from(t.italic) << 1) | (i32::from(t.underline) << 2) | (i32::from(t.strike) << 3);
    if fs != 0 {
        st.push_str(&format!("fontStyle={fs};"));
    }
    st.push_str(match t.halign {
        HAlign::Left => "align=left;",
        HAlign::Right => "align=right;",
        HAlign::Center => "align=center;",
    });
    st.push_str(match t.valign {
        VAlign::Top => "verticalAlign=top;",
        VAlign::Bottom => "verticalAlign=bottom;",
        VAlign::Middle => "verticalAlign=middle;",
    });
    if t.wrap {
        st.push_str("whiteSpace=wrap;");
    }
    if let Some(bg) = t.bg {
        st.push_str(&format!("labelBackgroundColor={};", hex(bg)));
    }
}

fn style_line(s: &Shape, st: &mut String) {
    match s.style.line {
        Some(c) => st.push_str(&format!("strokeColor={};strokeWidth={};", hex(c), f(s.style.line_w / K))),
        None => st.push_str("strokeColor=none;"),
    }
    match s.style.dash {
        Dash::Solid => {}
        Dash::Dotted | Dash::DottedWide => st.push_str("dashed=1;dashPattern=1 2;"),
        _ => st.push_str("dashed=1;"),
    }
    if s.style.shadow.is_some() {
        st.push_str("shadow=1;");
    }
}

fn style_fill(s: &Shape, st: &mut String) {
    if let Some(p) = &s.style.pattern {
        // The nearest of draw.io's hatches, spacing and angle as they are; ours to find it again.
        let (kind, angle) = match p.visio() {
            8..=12 | 17 | 18 => ("dots", p.angle),
            3 | 23 => ("cross-hatch", 0.0),
            4 | 24 => ("cross-hatch", 45.0),
            6 | 13 | 19 => ("hatch", 0.0),
            7 | 14 | 20 => ("hatch", 90.0),
            5 | 15 | 21 => ("hatch", 135.0),
            _ => ("hatch", 45.0),
        };
        // Plain lines at an angle of their own keep it.
        let angle = p.families().first().filter(|f| f.dashes.is_empty()).map_or(angle, |f| f.angle + p.angle);
        let back = s.style.fill.map_or_else(|| "none".to_string(), |c| hex(c).to_string());
        st.push_str(&format!("fillColor={};fillStyle={kind};hachureGap={};hachureAngle={};fillWeight={};", hex(p.color), f((p.spacing / K).max(1.0)), f(-angle), f(p.weight() / K)));
        if p.kind != crate::pattern::CUSTOM {
            st.push_str(&format!("shapepilotPattern={}/{back};", p.code()));
        }
        if s.style.transparency > 0 {
            st.push_str(&format!("fillOpacity={};", 100 - u32::from(s.style.transparency.min(100))));
        }
        return;
    }
    match s.style.fill {
        Some(c) => st.push_str(&format!("fillColor={};", hex(c))),
        None => st.push_str("fillColor=none;"),
    }
    if s.style.transparency > 0 {
        st.push_str(&format!("fillOpacity={};", 100 - u32::from(s.style.transparency.min(100))));
    }
}

fn arrow(k: EndKind) -> &'static str {
    match k {
        EndKind::None => "none",
        EndKind::Open => "open",
        EndKind::Filled => "classic",
        EndKind::Dot => "oval",
        EndKind::Bar => "dash",
    }
}

/// A field name usable as an XML attribute name.
fn attr_name(n: &str) -> String {
    let mut s: String = n.chars().map(|c| if c.is_alphanumeric() || c == '_' || c == '-' || c == '.' { c } else { '_' }).collect();
    if s.is_empty() || s.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') {
        s.insert(0, '_');
    }
    if matches!(s.as_str(), "id" | "label" | "placeholders" | "tooltip" | "link" | "tags") {
        s.insert(0, '_');
    }
    s
}

/// Open a cell: with shape data the cell is wrapped in a `UserObject` carrying it.
fn open_cell(o: &mut Out<'_>, id: &str, value: &str, s: &Shape, attrs: &str) {
    if s.data.is_empty() {
        o.xml.push_str(&format!("<mxCell id=\"{id}\" value=\"{}\" {attrs}>", esc(value)));
    } else {
        let mut seen: Vec<String> = Vec::new();
        let mut extra = String::new();
        for d in &s.data {
            let n = attr_name(&d.name);
            if seen.contains(&n) {
                continue;
            }
            extra.push_str(&format!(" {n}=\"{}\"", esc(&d.value)));
            seen.push(n);
        }
        o.xml.push_str(&format!("<UserObject label=\"{}\" id=\"{id}\"{extra}><mxCell {attrs}>", esc(value)));
    }
}

fn close_cell(o: &mut Out<'_>, s: &Shape) {
    o.xml.push_str(if s.data.is_empty() { "</mxCell>" } else { "</mxCell></UserObject>" });
}

/// The box of `s` without its turn: top-left and size in px.
fn box_px(o: &Out<'_>, s: &Shape) -> ((f64, f64), (f64, f64)) {
    let tl = o.px((s.pin.0 - s.w / 2.0, s.pin.1 + s.h / 2.0));
    (tl, (s.w / K, s.h / K))
}

fn write_points(o: &mut Out<'_>, pts: &[P], origin: (f64, f64)) {
    if pts.is_empty() {
        return;
    }
    o.xml.push_str("<Array as=\"points\">");
    for p in pts {
        let q = o.px(*p);
        o.xml.push_str(&format!("<mxPoint x=\"{}\" y=\"{}\"/>", f(q.0 - origin.0), f(q.1 - origin.1)));
    }
    o.xml.push_str("</Array>");
}

/// Write an open line or a connector as an edge.
fn write_edge(o: &mut Out<'_>, s: &Shape, parent: &str, origin: (f64, f64), shapes: &[Shape]) {
    // Corners rounded or cut on their own as they are drawn.
    // A straight line has no points of its own: its two ends.
    let path = match s.kind {
        Kind::Line => s.outline(),
        _ if s.corners.is_empty() => s.path(),
        _ => s.outline(),
    };
    let (Some(&a), Some(&b)) = (path.first(), path.last()) else { return };
    let id = o.cell_id();
    let mut st = String::from("html=0;");
    if let Some(l) = &s.link {
        match l.route {
            Route::Ortho => st.push_str("edgeStyle=orthogonalEdgeStyle;"),
            Route::Curve => st.push_str("curved=1;"),
            _ => st.push_str("edgeStyle=none;"),
        }
    } else {
        st.push_str("edgeStyle=none;");
    }
    st.push_str(&format!("startArrow={};endArrow={};", arrow(s.style.begin.kind), arrow(s.style.end.kind)));
    if matches!(s.style.begin.kind, EndKind::Filled | EndKind::Dot) {
        st.push_str("startFill=1;");
    }
    style_line(s, &mut st);
    style_text(s, &mut st);
    let mut term = String::new();
    let mut fixed = |g: &Option<Glue>, key: &str, x: &str, y: &str, at: P, st: &mut String| {
        let Some(g) = g.as_ref() else { return };
        let Some(t) = shapes.iter().find(|t| t.id == g.shape) else { return };
        let Some(cell) = o.cell_of.get(&t.id) else { return };
        term.push_str(&format!(" {key}=\"{cell}\""));
        if !g.dynamic && t.w > 1e-9 && t.h > 1e-9 {
            // In the box of the shape as it is before it is turned.
            let l = t.to_local(at);
            let fx = l.0 / t.w + 0.5;
            let fy = 0.5 - l.1 / t.h;
            st.push_str(&format!("{x}={};{y}={};{x0}Perimeter=0;", part(fx), part(fy), x0 = &x[..x.len() - 1]));
        }
    };
    if let Some(l) = &s.link {
        fixed(&l.begin, "source", "exitX", "exitY", a, &mut st);
        fixed(&l.end, "target", "entryX", "entryY", b, &mut st);
    }
    open_cell(o, &id, &s.text, s, &format!("style=\"{}\" parent=\"{parent}\" edge=\"1\"{term}", esc(&st)));
    let (pa, pb) = (o.px(a), o.px(b));
    o.xml.push_str("<mxGeometry relative=\"1\" as=\"geometry\">");
    o.xml.push_str(&format!("<mxPoint x=\"{}\" y=\"{}\" as=\"sourcePoint\"/>", f(pa.0 - origin.0), f(pa.1 - origin.1)));
    o.xml.push_str(&format!("<mxPoint x=\"{}\" y=\"{}\" as=\"targetPoint\"/>", f(pb.0 - origin.0), f(pb.1 - origin.1)));
    let inner: Vec<P> = match s.link.as_ref().map(|l| l.route) {
        // draw.io finds right-angled ways itself; corners set by hand go along.
        Some(Route::Ortho) => s.link.as_ref().map(|l| l.points.clone()).unwrap_or_default(),
        Some(Route::Curve) => path.get(path.len() / 2).copied().into_iter().filter(|_| path.len() > 2).collect(),
        _ => path.get(1..path.len().saturating_sub(1)).map(<[P]>::to_vec).unwrap_or_default(),
    };
    write_points(o, &inner, origin);
    o.xml.push_str("</mxGeometry>");
    close_cell(o, s);
    if s.link.is_some() {
        o.rep.connectors += 1;
    }
    o.rep.shapes += 1;
}

/// A closed outline (the first ring) with its holes as a draw.io stencil (in a box `w` × `h` px
/// from `tl`). The holes run the other way round, so they stay open when the path is filled.
fn stencil_of(rings: &[Vec<(f64, f64)>], tl: (f64, f64), w: f64, h: f64) -> String {
    let mut x = format!("<shape name=\"sp\" w=\"{}\" h=\"{}\" aspect=\"variable\" strokewidth=\"inherit\"><connections/><background><path>", f(w), f(h));
    let way = rings.first().map_or(0.0, |r| crate::ops::signed_area(r));
    for (k, ring) in rings.iter().enumerate() {
        let mut ring = ring.clone();
        if k > 0 && crate::ops::signed_area(&ring) * way > 0.0 {
            ring.reverse();
        }
        for (i, p) in ring.iter().enumerate() {
            let tag = if i == 0 { "move" } else { "line" };
            x.push_str(&format!("<{tag} x=\"{}\" y=\"{}\"/>", f(p.0 - tl.0), f(p.1 - tl.1)));
        }
        x.push_str("<close/>");
    }
    x.push_str("</path></background><foreground><fillstroke/></foreground></shape>");
    compress(&x)
}

fn write_shape(o: &mut Out<'_>, s: &Shape, parent: &str, origin: (f64, f64), shapes: &[Shape], depth: usize) {
    if s.hidden {
        return;
    }
    if s.link.is_some() || s.is_open() {
        write_edge(o, s, parent, origin, shapes);
        return;
    }
    let id = match o.cell_of.get(&s.id) {
        Some(c) if depth == 0 => c.clone(),
        _ => o.cell_id(),
    };
    let mut st = String::new();
    let (mut tl, mut size) = box_px(o, s);
    let mut angle = s.angle;
    match s.kind {
        Kind::Group => {
            st.push_str("group;");
            style_text(s, &mut st);
            open_cell(o, &id, if s.behavior.group_text { &s.text } else { "" }, s, &format!("style=\"{}\" parent=\"{parent}\" vertex=\"1\" connectable=\"0\"", esc(&st)));
            o.xml.push_str(&format!(
                "<mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>",
                f(tl.0 - origin.0),
                f(tl.1 - origin.1),
                f(size.0),
                f(size.1)
            ));
            close_cell(o, s);
            o.rep.shapes += 1;
            if depth < MAX_DEPTH {
                for m in s.members() {
                    write_shape(o, &m, &id, tl, shapes, depth + 1);
                }
            }
            return;
        }
        Kind::Ellipse => st.push_str("ellipse;"),
        Kind::Text => st.push_str("text;"),
        Kind::Rect if s.image.is_some() => {}
        Kind::Rect if !s.chamfered() => {
            if s.style.radius > 1e-6 {
                st.push_str(&format!("rounded=1;absoluteArcSize=1;arcSize={};", f(2.0 * s.style.radius / K)));
            } else {
                st.push_str("rounded=0;");
            }
        }
        _ => {
            // Any other closed outline: a stencil in the box around its points (already turned).
            let pts: Vec<(f64, f64)> = s.outline().into_iter().map(|p| o.px(p)).collect();
            let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
            for p in &pts {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
            if pts.len() < 3 || x0 > x1 {
                return;
            }
            tl = (x0, y0);
            size = ((x1 - x0).max(0.01), (y1 - y0).max(0.01));
            angle = 0.0;
            let mut rings = vec![pts];
            rings.extend(s.hole_paths().into_iter().map(|h| h.into_iter().map(|p| o.px(p)).collect()));
            st.push_str(&format!("shape=stencil({});", stencil_of(&rings, tl, size.0, size.1)));
        }
    }
    if let Some(pic) = &s.image {
        let data = crate::media::get(&pic.id).and_then(|b| {
            let ext = crate::media::sniff(&b);
            match ext {
                Some("png") | Some("jpg") | Some("gif") => Some((b.to_vec(), ext.unwrap_or("png"))),
                _ => (o.to_png)(&b).map(|p| (p, "png")),
            }
        });
        if let Some((bytes, ext)) = data {
            let mime = if ext == "jpg" { "jpeg" } else { ext };
            st.push_str(&format!("shape=image;imageAspect=0;image=data:image/{mime},{};", base64_encode(&bytes)));
            o.rep.pictures += 1;
        }
    }
    style_fill(s, &mut st);
    style_line(s, &mut st);
    style_text(s, &mut st);
    let rot = -angle;
    if rot.abs() > 1e-6 {
        st.push_str(&format!("rotation={};", f(rot.rem_euclid(360.0))));
    }
    open_cell(o, &id, &s.text, s, &format!("style=\"{}\" parent=\"{parent}\" vertex=\"1\"", esc(&st)));
    o.xml.push_str(&format!(
        "<mxGeometry x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" as=\"geometry\"/>",
        f(tl.0 - origin.0),
        f(tl.1 - origin.1),
        f(size.0),
        f(size.1)
    ));
    close_cell(o, s);
    o.rep.shapes += 1;
}

/// Write pages as an uncompressed draw.io file. Pictures in formats draw.io does not show go
/// through `to_png`.
pub fn write(pages: &[DrawioPage], to_png: &dyn Fn(&[u8]) -> Option<Vec<u8>>) -> (String, WriteReport) {
    let mut o = Out { xml: String::new(), next: 0, cell_of: HashMap::new(), height: 0.0, to_png, rep: WriteReport::default() };
    o.xml.push_str("<mxfile host=\"ShapePilot\" agent=\"ShapePilot\" compressed=\"false\">\n");
    for (n, p) in pages.iter().enumerate() {
        let (w, h) = p.settings.size_mm();
        let (w, h) = (f64::from(w), f64::from(h));
        o.height = h;
        o.cell_of.clear();
        o.xml.push_str(&format!("  <diagram id=\"page-{}\" name=\"{}\">\n", n + 1, esc(&p.name)));
        o.xml.push_str(&format!(
            "    <mxGraphModel dx=\"0\" dy=\"0\" grid=\"1\" gridSize=\"10\" guides=\"1\" tooltips=\"1\" connect=\"1\" arrows=\"1\" fold=\"1\" page=\"1\" pageScale=\"1\" pageWidth=\"{}\" pageHeight=\"{}\" math=\"0\" shadow=\"0\">\n      <root>\n        <mxCell id=\"0\"/>\n",
            f((w / K).round()),
            f((h / K).round())
        ));
        // Layers (one default layer when the page has none).
        let layers = &p.settings.layers.list;
        let layer_cell = |id: u32| format!("layer-{id}");
        if layers.is_empty() {
            o.xml.push_str("        <mxCell id=\"1\" parent=\"0\"/>\n");
        } else {
            for l in layers {
                let mut a = format!("        <mxCell id=\"{}\" value=\"{}\" parent=\"0\"", layer_cell(l.id), esc(&l.name));
                if !l.visible {
                    a.push_str(" visible=\"0\"");
                }
                if l.locked {
                    a.push_str(" style=\"locked=1;\"");
                }
                a.push_str("/>\n");
                o.xml.push_str(&a);
            }
        }
        let parent_of = |s: &Shape| -> String {
            if layers.is_empty() {
                return "1".into();
            }
            s.layers.iter().find(|id| layers.iter().any(|l| l.id == **id)).map_or_else(|| layer_cell(layers[0].id), |id| layer_cell(*id))
        };
        // Shapes first in their order, so connectors find the cells they join; a connector is
        // written where it is in the order too, once the shapes it joins have their ids.
        for s in &p.shapes {
            if s.link.is_none() {
                o.cell_of.insert(s.id, format!("shape-{}-{}", n + 1, s.id));
            }
        }
        for s in &p.shapes {
            o.xml.push_str("        ");
            write_shape(&mut o, s, &parent_of(s), (0.0, 0.0), &p.shapes, 0);
            o.xml.push('\n');
        }
        o.xml.push_str("      </root>\n    </mxGraphModel>\n  </diagram>\n");
        o.rep.pages += 1;
    }
    o.xml.push_str("</mxfile>\n");
    (o.xml, o.rep)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> ReadOpts<'static> {
        static NO_SVG: fn(&[u8]) -> Option<Vec<u8>> = |_| None;
        ReadOpts { picture: "Bild", layer: "Ebene", page: "Seite", svg: &NO_SVG }
    }

    const SAMPLE: &str = r##"<mxfile host="app.diagrams.net">
  <diagram id="a" name="Übersicht">
    <mxGraphModel pageWidth="827" pageHeight="1169">
      <root>
        <mxCell id="0"/>
        <mxCell id="1" parent="0"/>
        <mxCell id="2" value="&lt;b&gt;Start&lt;/b&gt;&lt;br&gt;hier" style="rounded=1;whiteSpace=wrap;html=1;fillColor=#dae8fc;strokeColor=#6c8ebf;fontStyle=1;" vertex="1" parent="1">
          <mxGeometry x="100" y="100" width="120" height="60" as="geometry"/>
        </mxCell>
        <mxCell id="3" value="Ende" style="ellipse;whiteSpace=wrap;html=1;dashed=1;fontColor=#FF0000;" vertex="1" parent="1">
          <mxGeometry x="400" y="100" width="80" height="80" as="geometry"/>
        </mxCell>
        <mxCell id="4" value="ja" style="edgeStyle=orthogonalEdgeStyle;rounded=0;html=1;" edge="1" parent="1" source="2" target="3">
          <mxGeometry relative="1" as="geometry">
            <Array as="points"><mxPoint x="300" y="130"/><mxPoint x="300" y="140"/></Array>
          </mxGeometry>
        </mxCell>
        <mxCell id="5" value="" style="rhombus;whiteSpace=wrap;html=1;" vertex="1" parent="1">
          <mxGeometry x="100" y="300" width="80" height="80" as="geometry"/>
        </mxCell>
        <mxCell id="6" value="Router" style="shape=mxgraph.cisco.routers.router;html=1;" vertex="1" parent="1">
          <mxGeometry x="300" y="300" width="50" height="35" as="geometry"/>
        </mxCell>
        <mxCell id="7" value="" style="group" vertex="1" connectable="0" parent="1">
          <mxGeometry x="500" y="400" width="200" height="100" as="geometry"/>
        </mxCell>
        <mxCell id="8" value="A" style="whiteSpace=wrap;html=1;" vertex="1" parent="7">
          <mxGeometry width="80" height="40" as="geometry"/>
        </mxCell>
        <mxCell id="9" value="B" style="triangle;whiteSpace=wrap;html=1;" vertex="1" parent="7">
          <mxGeometry x="120" y="60" width="80" height="40" as="geometry"/>
        </mxCell>
        <mxCell id="10" value="lose" style="endArrow=none;html=1;" edge="1" parent="1">
          <mxGeometry relative="1" as="geometry">
            <mxPoint x="100" y="600" as="sourcePoint"/>
            <mxPoint x="300" y="600" as="targetPoint"/>
          </mxGeometry>
        </mxCell>
      </root>
    </mxGraphModel>
  </diagram>
</mxfile>"##;

    #[test]
    fn reads_an_uncompressed_drawing() {
        let base = crate::page::PageSettings::default();
        let (pages, rep) = read(SAMPLE.as_bytes(), &base, &opts()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pages.len(), 1);
        let p = &pages[0];
        assert_eq!(p.name, "Übersicht");
        assert_eq!(p.settings.format, crate::page::PaperFormat::A4, "827 × 1169 px is A4");
        assert!(!p.settings.landscape);
        let (_, h) = p.settings.size_mm();
        let start = p.shapes.iter().find(|s| s.text == "Start\nhier").unwrap_or_else(|| panic!("label from HTML"));
        assert_eq!(start.kind, Kind::Rect);
        assert!((start.w - 120.0 * K).abs() < 1e-6 && (start.h - 60.0 * K).abs() < 1e-6);
        assert!((start.pin.0 - 160.0 * K).abs() < 1e-6, "x in mm");
        assert!((start.pin.1 - (f64::from(h) - 130.0 * K)).abs() < 0.01, "y flipped: {}", start.pin.1);
        assert_eq!(start.style.fill, Some([0xda, 0xe8, 0xfc]));
        assert_eq!(start.style.line, Some([0x6c, 0x8e, 0xbf]));
        assert!(start.style.text.bold && start.style.text.wrap);
        assert!(start.style.radius > 0.0, "rounded");
        let end = p.shapes.iter().find(|s| s.text == "Ende").unwrap_or_else(|| panic!("ellipse"));
        assert_eq!(end.kind, Kind::Ellipse);
        assert_eq!(end.style.dash, Dash::Dashed);
        assert_eq!(end.style.text.color, [255, 0, 0]);
        // The connector is glued at both ends and keeps its corners.
        let c = p.shapes.iter().find(|s| s.text == "ja").unwrap_or_else(|| panic!("connector"));
        let l = c.link.as_ref().unwrap_or_else(|| panic!("link"));
        assert_eq!(l.route, Route::Ortho);
        assert_eq!(l.begin.as_ref().map(|g| g.shape), Some(start.id));
        assert_eq!(l.end.as_ref().map(|g| g.shape), Some(end.id));
        assert_eq!(l.points.len(), 2);
        assert_eq!(c.style.end.kind, EndKind::Filled, "draw.io's default end arrow");
        assert!(p.shapes.iter().any(|s| s.kind == Kind::Poly && s.closed && s.pts.len() == 4), "rhombus");
        // The Cisco symbol becomes a rectangle with its label.
        assert!(p.shapes.iter().any(|s| s.text == "Router" && s.kind == Kind::Rect));
        assert_eq!(rep.unknown, 1);
        let g = p.shapes.iter().find(|s| s.kind == Kind::Group).unwrap_or_else(|| panic!("group"));
        let m = g.members();
        assert_eq!(m.len(), 2);
        let b = m.iter().find(|s| s.text == "B").unwrap_or_else(|| panic!("member"));
        assert!((b.pin.0 - (500.0 + 120.0 + 40.0) * K).abs() < 1e-6, "member placed from the group's corner");
        let loose = p.shapes.iter().find(|s| s.text == "lose").unwrap_or_else(|| panic!("loose line"));
        assert!(loose.link.as_ref().is_some_and(|l| l.begin.is_none() && l.end.is_none()));
        assert_eq!(loose.style.end.kind, EndKind::None);
        assert_eq!(rep.connectors, 2);
        assert_eq!(rep.glued, 2);
    }

    #[test]
    fn reads_a_compressed_drawing() {
        let model = SAMPLE.split("<diagram id=\"a\" name=\"Übersicht\">").nth(1).and_then(|r| r.split("</diagram>").next()).unwrap_or("").trim();
        let packed = format!("<mxfile><diagram id=\"x\" name=\"Gepackt\">{}</diagram></mxfile>", compress(model));
        let (pages, rep) = read(packed.as_bytes(), &crate::page::PageSettings::default(), &opts()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(pages[0].name, "Gepackt");
        assert_eq!(rep.connectors, 2);
        assert!(pages[0].shapes.iter().any(|s| s.text == "Ende"));
    }

    #[test]
    fn encodings_round_trip() {
        for s in ["", "a", "ab", "abc", "abcd", "Grüße & <Tags>"] {
            assert_eq!(base64_decode(&base64_encode(s.as_bytes())).as_deref(), Some(s.as_bytes()));
            assert_eq!(url_decode(&url_encode(s)), s);
        }
        assert_eq!(decompress(&compress("<x a=\"ä\"/>")).as_deref(), Some("<x a=\"ä\"/>"));
        assert_eq!(html_to_text("<div>eins</div><div>zwei&nbsp;&amp; drei</div>"), "eins\nzwei & drei");
    }

    #[test]
    fn layers_and_a_larger_drawing() {
        let xml = r##"<mxGraphModel pageWidth="1169" pageHeight="827"><root>
            <mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="L2" value="Kabel" parent="0" visible="0"/>
            <mxCell id="a" value="x" vertex="1" parent="1"><mxGeometry x="-50" y="10" width="40" height="20" as="geometry"/></mxCell>
            <mxCell id="b" value="y" vertex="1" parent="L2"><mxGeometry x="2000" y="10" width="40" height="20" as="geometry"/></mxCell>
            </root></mxGraphModel>"##;
        let (pages, _) = read(xml.as_bytes(), &crate::page::PageSettings::default(), &opts()).unwrap_or_else(|e| panic!("{e}"));
        let p = &pages[0];
        assert_eq!(p.settings.layers.list.len(), 2);
        assert_eq!(p.settings.layers.list[0].name, "Ebene 1");
        assert_eq!(p.settings.layers.list[1].name, "Kabel");
        assert!(!p.settings.layers.list[1].visible);
        assert_eq!(p.shapes[1].layers, vec![1]);
        // Shifted by a page to the right (x was negative), grown to cover x = 2040 + 1169.
        let (w, _) = p.settings.size_mm();
        assert!((f64::from(w) - 3.0 * 1169.0 * K).abs() < 0.5, "w = {w}");
        assert!(p.shapes[0].pin.0 > 0.0);
    }

    #[test]
    fn writes_what_it_reads() {
        let base = crate::page::PageSettings::default();
        let (pages, _) = read(SAMPLE.as_bytes(), &base, &opts()).unwrap_or_else(|e| panic!("{e}"));
        let (xml, rep) = write(&pages, &|_| None);
        assert_eq!(rep.pages, 1);
        assert_eq!(rep.connectors, 2);
        assert!(xml.contains("pageWidth=\"827\"") && xml.contains("pageHeight=\"1169\""), "{}", &xml[..400.min(xml.len())]);
        let (again, rep2) = read(xml.as_bytes(), &base, &opts()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(again[0].shapes.len(), pages[0].shapes.len());
        assert_eq!(rep2.glued, 2, "the connector stays glued");
        assert_eq!(rep2.unknown, 0, "polygons go out as stencils and come back");
        let a = pages[0].shapes.iter().find(|s| s.text == "Ende").map(|s| s.pin);
        let b = again[0].shapes.iter().find(|s| s.text == "Ende").map(|s| s.pin);
        let (Some(a), Some(b)) = (a, b) else { panic!("ellipse both times") };
        assert!(dist(a, b) < 0.05, "same place: {a:?} {b:?}");
        let tri = again[0].shapes.iter().find(|s| s.kind == Kind::Group).map(Shape::members).unwrap_or_default();
        assert!(tri.iter().any(|s| s.kind == Kind::Poly && s.closed && s.pts.len() == 3), "triangle as stencil");
    }

    #[test]
    fn data_fields_and_pictures() {
        let png = base64_encode(&[
            0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0, 0, 2, 0, 0, 0, 3, 8, 6, 0, 0, 0,
        ]);
        let xml = format!(
            r##"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>
            <UserObject label="Server" id="u" Hostname="srv01" IP="10.0.0.1"><mxCell style="rounded=0;" vertex="1" parent="1"><mxGeometry x="10" y="10" width="40" height="20" as="geometry"/></mxCell></UserObject>
            <mxCell id="p" value="" style="shape=image;image=data:image/png,{png};" vertex="1" parent="1"><mxGeometry x="100" y="10" width="40" height="60" as="geometry"/></mxCell>
            <mxCell id="q" value="" style="shape=image;image=https://example.com/a.png;" vertex="1" parent="1"><mxGeometry x="200" y="10" width="40" height="60" as="geometry"/></mxCell>
            </root></mxGraphModel>"##
        );
        let (pages, rep) = read(xml.as_bytes(), &crate::page::PageSettings::default(), &opts()).unwrap_or_else(|e| panic!("{e}"));
        let s = &pages[0].shapes[0];
        assert_eq!(s.text, "Server");
        assert!(s.data.iter().any(|d| d.name == "Hostname" && d.value == "srv01"));
        assert_eq!(pages[0].shapes[1].image.as_ref().map(|p| p.px), Some((2, 3)));
        assert_eq!(rep.pictures, 1, "the linked picture is a placeholder");
        let (out, wrep) = write(&pages, &|_| None);
        assert!(out.contains("Hostname=\"srv01\""));
        assert_eq!(wrep.pictures, 1);
        assert!(out.contains("image=data:image/png,"));
    }
}
