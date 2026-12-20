//! Windows metafiles (EMF and WMF) as pictures (1.15.5): lines, areas, text and embedded
//! bitmaps are read into simple drawing parts, which are shown in the picture's box as shapes
//! that are painted but not kept. The metafile itself stays as it is (written back to Visio
//! unchanged). What is not understood is left out, and the picture is marked as partly shown.
//!
//! Coordinates go from logical units through the world transform (EMF) and the window/viewport
//! mapping to device units, and are then taken as parts of the picture's frame: (0, 0) top left,
//! (1, 1) bottom right.

use crate::shapes::{Kind, P, Shape};
use crate::style::{Dash, HAlign, Rgb, Style, VAlign};

/// A drawing part, in parts of the picture's frame (u to the right, v down).
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// An outline: filled and/or drawn; `holes` cut out of a filled one.
    Poly { pts: Vec<P>, closed: bool, holes: Vec<Vec<P>>, fill: Option<Rgb>, line: Option<(Rgb, f64)> },
    /// Text at its reference point: `em` (height of the letters) as part of the frame height,
    /// `align` the Windows text alignment flags, `angle` in degrees (counterclockwise).
    Text { at: P, text: String, em: f64, font: String, bold: bool, italic: bool, underline: bool, color: Rgb, align: u32, angle: f64 },
    /// A bitmap (a picture in the store) filling the rectangle u0, v0, u1, v1.
    Image { rect: [f64; 4], id: String, px: (u32, u32) },
}

/// A read metafile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metafile {
    pub parts: Vec<Part>,
    /// Some records were not understood (left out).
    pub partial: bool,
    /// Width : height of the frame.
    pub aspect: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pen {
    color: Rgb,
    /// Width in logical units (0: one device pixel).
    width: f64,
    none: bool,
    dash: Dash,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Brush {
    color: Rgb,
    none: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Font {
    height: f64,
    escapement: f64,
    weight: i32,
    italic: bool,
    underline: bool,
    face: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Obj {
    Pen(Pen),
    Brush(Brush),
    Font(Font),
    Other,
}

/// The state of the device context.
#[derive(Clone, Debug)]
struct Dc {
    pen: Pen,
    brush: Brush,
    font: Font,
    text_color: Rgb,
    text_align: u32,
    pos: P,
    /// World transform (EMF): x' = a x + c y + e, y' = b x + d y + f.
    world: [f64; 6],
    map_mode: u32,
    win_org: P,
    win_ext: P,
    vp_org: P,
    vp_ext: P,
}

impl Default for Dc {
    fn default() -> Self {
        Dc {
            pen: Pen { color: [0, 0, 0], width: 0.0, none: false, dash: Dash::Solid },
            brush: Brush { color: [255, 255, 255], none: false },
            font: Font { height: 12.0, escapement: 0.0, weight: 400, italic: false, underline: false, face: String::new() },
            text_color: [0, 0, 0],
            text_align: 0,
            pos: (0.0, 0.0),
            world: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            map_mode: 1,
            win_org: (0.0, 0.0),
            win_ext: (1.0, 1.0),
            vp_org: (0.0, 0.0),
            vp_ext: (1.0, 1.0),
        }
    }
}

/// Reads records and collects parts.
struct Reader {
    dc: Dc,
    saved: Vec<Dc>,
    objects: Vec<Option<Obj>>,
    parts: Vec<Part>,
    partial: bool,
    /// Device pixels per mm (EMF header), for the fixed map modes.
    px_per_mm: (f64, f64),
    /// The frame in device units: left, top, width, height.
    frame: (f64, f64, f64, f64),
    /// A path being built (BeginPath … EndPath), and its figures.
    in_path: bool,
    path: Vec<(Vec<P>, bool)>,
    /// Lines being drawn with MoveTo/LineTo, joined while nothing else comes between.
    run: Vec<P>,
    /// WMF: coordinates are logical, taken against the window.
    wmf: bool,
}

fn rgb(c: u32) -> Rgb {
    [(c & 0xFF) as u8, ((c >> 8) & 0xFF) as u8, ((c >> 16) & 0xFF) as u8]
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]))
}
fn i16_at(b: &[u8], i: usize) -> Option<f64> {
    b.get(i..i + 2).map(|s| f64::from(i16::from_le_bytes([s[0], s[1]])))
}
fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}
fn i32_at(b: &[u8], i: usize) -> Option<f64> {
    b.get(i..i + 4).map(|s| f64::from(i32::from_le_bytes([s[0], s[1], s[2], s[3]])))
}
fn f32_at(b: &[u8], i: usize) -> Option<f64> {
    b.get(i..i + 4).map(|s| f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])))
}

fn utf16(b: &[u8], at: usize, n: usize) -> String {
    let units: Vec<u16> = (0..n).filter_map(|k| u16_at(b, at + 2 * k)).collect();
    String::from_utf16_lossy(&units).trim_end_matches('\0').to_string()
}

/// A bezier curve from `a` through control points `b`, `c` to `d`, as points (without `a`).
fn bezier(a: P, b: P, c: P, d: P) -> Vec<P> {
    (1..=16)
        .map(|k| {
            let t = f64::from(k) / 16.0;
            let s = 1.0 - t;
            let w = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            (w[0] * a.0 + w[1] * b.0 + w[2] * c.0 + w[3] * d.0, w[0] * a.1 + w[1] * b.1 + w[2] * c.1 + w[3] * d.1)
        })
        .collect()
}

fn ellipse(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P> {
    let (cx, cy, rx, ry) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0).abs() / 2.0, (y1 - y0).abs() / 2.0);
    (0..72)
        .map(|i| {
            let t = f64::from(i) * std::f64::consts::TAU / 72.0;
            (cx + rx * t.cos(), cy + ry * t.sin())
        })
        .collect()
}

fn area(p: &[P]) -> f64 {
    let n = p.len();
    (0..n).map(|i| p[i].0 * p[(i + 1) % n].1 - p[(i + 1) % n].0 * p[i].1).sum::<f64>().abs() / 2.0
}

/// A device-independent bitmap (header and pixels) as a BMP file.
fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    let header = u32_at(dib, 0)? as usize;
    if header < 12 || dib.len() < header {
        return None;
    }
    let (bits, colors, compression) =
        if header == 12 { (u16_at(dib, 10)?, 0u32, 0u32) } else { (u16_at(dib, 14)?, u32_at(dib, 32)?, u32_at(dib, 16)?) };
    let table = match bits {
        1 | 4 | 8 => {
            let n = if colors == 0 { 1u32 << bits } else { colors };
            n as usize * if header == 12 { 3 } else { 4 }
        }
        _ => 0,
    } + if compression == 3 && header == 40 { 12 } else { 0 };
    let off = 14 + header + table;
    let mut out = Vec::with_capacity(dib.len() + 14);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&u32::try_from(dib.len() + 14).ok()?.to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&u32::try_from(off).ok()?.to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

impl Reader {
    fn new(wmf: bool) -> Reader {
        Reader {
            dc: Dc::default(),
            saved: Vec::new(),
            objects: Vec::new(),
            parts: Vec::new(),
            partial: false,
            px_per_mm: (96.0 / 25.4, 96.0 / 25.4),
            frame: (0.0, 0.0, 1.0, 1.0),
            in_path: false,
            path: Vec::new(),
            run: Vec::new(),
            wmf,
        }
    }

    /// Logical to device units.
    fn dev(&self, p: P) -> P {
        let w = &self.dc.world;
        let q = (w[0] * p.0 + w[2] * p.1 + w[4], w[1] * p.0 + w[3] * p.1 + w[5]);
        if self.wmf {
            return q;
        }
        let d = &self.dc;
        let (kx, ky) = match d.map_mode {
            // MM_LOMETRIC, HIMETRIC, LOENGLISH, HIENGLISH, TWIPS: y up.
            2 => (0.1 * self.px_per_mm.0, -0.1 * self.px_per_mm.1),
            3 => (0.01 * self.px_per_mm.0, -0.01 * self.px_per_mm.1),
            4 => (0.254 * self.px_per_mm.0, -0.254 * self.px_per_mm.1),
            5 => (0.0254 * self.px_per_mm.0, -0.0254 * self.px_per_mm.1),
            6 => (25.4 / 1440.0 * self.px_per_mm.0, -25.4 / 1440.0 * self.px_per_mm.1),
            7 | 8 => {
                let kx = if d.win_ext.0.abs() > 1e-12 { d.vp_ext.0 / d.win_ext.0 } else { 1.0 };
                let ky = if d.win_ext.1.abs() > 1e-12 { d.vp_ext.1 / d.win_ext.1 } else { 1.0 };
                if d.map_mode == 7 {
                    let k = kx.abs().min(ky.abs());
                    (k * kx.signum(), k * ky.signum())
                } else {
                    (kx, ky)
                }
            }
            _ => (1.0, 1.0),
        };
        (d.vp_org.0 + (q.0 - d.win_org.0) * kx, d.vp_org.1 + (q.1 - d.win_org.1) * ky)
    }

    /// Device units to parts of the frame.
    fn unit(&self, d: P) -> P {
        let (l, t, w, h) = self.frame;
        ((d.0 - l) / w, (d.1 - t) / h)
    }

    fn pt(&self, p: P) -> P {
        self.unit(self.dev(p))
    }

    /// How long a logical length is in parts of the frame height.
    fn len_v(&self, l: f64) -> f64 {
        let a = self.dev((0.0, 0.0));
        let b = self.dev((0.0, l));
        let c = self.dev((l, 0.0));
        let d = ((b.0 - a.0).hypot(b.1 - a.1) + (c.0 - a.0).hypot(c.1 - a.1)) / 2.0;
        d / self.frame.3
    }

    fn line(&self) -> Option<(Rgb, f64)> {
        let p = self.dc.pen;
        if p.none {
            return None;
        }
        // Width 0: one device pixel.
        let w = if p.width <= 0.0 { 1.0 / self.frame.3 } else { self.len_v(p.width) };
        Some((p.color, w))
    }

    fn fill(&self) -> Option<Rgb> {
        (!self.dc.brush.none).then_some(self.dc.brush.color)
    }

    fn flush_run(&mut self) {
        if self.run.len() >= 2 {
            let pts = std::mem::take(&mut self.run);
            if let Some(line) = self.line() {
                self.parts.push(Part::Poly { pts, closed: false, holes: Vec::new(), fill: None, line: Some(line) });
            }
        }
        self.run.clear();
    }

    /// An outline in logical units: into the path, or drawn now.
    fn shape(&mut self, pts: &[P], closed: bool, filled: bool) {
        if pts.len() < 2 {
            return;
        }
        if self.in_path {
            self.path.push((pts.to_vec(), closed));
            return;
        }
        let u: Vec<P> = pts.iter().map(|p| self.pt(*p)).collect();
        let fill = if filled && closed { self.fill() } else { None };
        let line = self.line();
        if fill.is_some() || line.is_some() {
            self.parts.push(Part::Poly { pts: u, closed, holes: Vec::new(), fill, line });
        }
    }

    fn several(&mut self, polys: Vec<Vec<P>>, closed: bool, filled: bool) {
        if closed && filled && !self.in_path && polys.len() > 1 {
            self.figures(polys.into_iter().map(|p| (p, true)).collect(), true, true);
        } else {
            for p in polys {
                self.shape(&p, closed, filled);
            }
        }
    }

    /// Figures (logical units) filled together: the largest is the outline, others inside it holes.
    fn figures(&mut self, figs: Vec<(Vec<P>, bool)>, fill: bool, stroke: bool) {
        let fill = if fill { self.fill() } else { None };
        let line = if stroke { self.line() } else { None };
        if fill.is_none() && line.is_none() {
            return;
        }
        let figs: Vec<(Vec<P>, bool)> =
            figs.into_iter().filter(|f| f.0.len() >= 2).map(|(p, c)| (p.iter().map(|q| self.pt(*q)).collect(), c)).collect();
        if let Some(fill) = fill {
            let closed: Vec<&Vec<P>> = figs.iter().filter(|f| f.0.len() >= 3).map(|f| &f.0).collect();
            if let Some(outer) = closed.iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
                let holes: Vec<Vec<P>> = closed.iter().filter(|p| !std::ptr::eq(**p, *outer)).map(|p| (*p).clone()).collect();
                self.parts.push(Part::Poly { pts: (*outer).clone(), closed: true, holes, fill: Some(fill), line: None });
            }
        }
        if let Some(line) = line {
            for (p, c) in figs {
                self.parts.push(Part::Poly { pts: p, closed: c, holes: Vec::new(), fill: None, line: Some(line) });
            }
        }
    }

    fn text(&mut self, at: P, s: String) {
        if s.trim().is_empty() {
            return;
        }
        let f = &self.dc.font;
        // A negative height is the letter height, a positive one the cell (about 1.2 ×).
        let em = if f.height < 0.0 { -f.height } else { f.height / 1.2 };
        let em = if em <= 0.0 { 12.0 } else { em };
        let a = self.dev((0.0, 0.0));
        let b = self.dev((1.0, 0.0));
        let flip = b.0 < a.0;
        let angle = f.escapement / 10.0 + if flip { 180.0 } else { 0.0 };
        self.parts.push(Part::Text {
            at: self.pt(at),
            text: s,
            em: self.len_v(em),
            font: f.face.clone(),
            bold: f.weight >= 600,
            italic: f.italic,
            underline: f.underline,
            color: self.dc.text_color,
            align: self.dc.text_align,
            angle,
        });
    }

    fn image(&mut self, corners: (P, P), dib: &[u8], src: Option<[f64; 4]>) {
        let Some(bmp) = dib_to_bmp(dib) else {
            self.partial = true;
            return;
        };
        let Some(px) = crate::media::dims(&bmp) else {
            self.partial = true;
            return;
        };
        let Some(id) = crate::media::put(bmp) else {
            self.partial = true;
            return;
        };
        if let Some(s) = src
            && (s[0] > 0.5 || s[1] > 0.5 || (s[2] - f64::from(px.0)).abs() > 0.5 || (s[3] - f64::from(px.1)).abs() > 0.5)
        {
            // Only a part of the bitmap is drawn: not supported, the whole one is shown.
            self.partial = true;
        }
        let (a, b) = (self.pt(corners.0), self.pt(corners.1));
        self.parts.push(Part::Image { rect: [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)], id, px });
    }

    fn add_object(&mut self, at: Option<usize>, o: Obj) {
        match at {
            Some(i) => {
                if i < 100_000 {
                    if self.objects.len() <= i {
                        self.objects.resize(i + 1, None);
                    }
                    self.objects[i] = Some(o);
                }
            }
            // WMF: the lowest free slot.
            None => match self.objects.iter().position(Option::is_none) {
                Some(i) => self.objects[i] = Some(o),
                None => self.objects.push(Some(o)),
            },
        }
    }

    fn select(&mut self, i: u32) {
        if i & 0x8000_0000 != 0 {
            // Stock objects.
            match i & 0x7FFF_FFFF {
                0 => self.dc.brush = Brush { color: [255, 255, 255], none: false },
                1 => self.dc.brush = Brush { color: [192, 192, 192], none: false },
                2 => self.dc.brush = Brush { color: [128, 128, 128], none: false },
                3 => self.dc.brush = Brush { color: [64, 64, 64], none: false },
                4 => self.dc.brush = Brush { color: [0, 0, 0], none: false },
                5 => self.dc.brush.none = true,
                6 => self.dc.pen = Pen { color: [255, 255, 255], width: 0.0, none: false, dash: Dash::Solid },
                7 => self.dc.pen = Pen { color: [0, 0, 0], width: 0.0, none: false, dash: Dash::Solid },
                8 => self.dc.pen.none = true,
                _ => {}
            }
            return;
        }
        match self.objects.get(i as usize).cloned().flatten() {
            Some(Obj::Pen(p)) => self.dc.pen = p,
            Some(Obj::Brush(b)) => self.dc.brush = b,
            Some(Obj::Font(f)) => self.dc.font = f,
            _ => {}
        }
    }

    fn pen_of(style: u32, width: f64, color: u32) -> Pen {
        let dash = match style & 0xF {
            1 => Dash::Dashed,
            2 | 4 => Dash::Dotted,
            3 => Dash::DashDot,
            _ => Dash::Solid,
        };
        Pen { color: rgb(color), width, none: style & 0xF == 5, dash }
    }

    fn brush_of(style: u32, color: u32) -> Brush {
        // BS_NULL is 1; solid, hatched and patterns are shown in the colour.
        Brush { color: rgb(color), none: style == 1 }
    }

    // -----------------------------------------------------------------------------------------
    // EMF

    fn emf(&mut self, b: &[u8]) -> Option<()> {
        if u32_at(b, 0)? != 1 || b.get(40..44)? != b" EMF" {
            return None;
        }
        let bounds = (i32_at(b, 8)?, i32_at(b, 12)?, i32_at(b, 16)?, i32_at(b, 20)?);
        let frame = (i32_at(b, 24)?, i32_at(b, 28)?, i32_at(b, 32)?, i32_at(b, 36)?);
        let dev = (i32_at(b, 72)?, i32_at(b, 76)?);
        let mm = (i32_at(b, 80)?, i32_at(b, 84)?);
        if dev.0 > 0.0 && dev.1 > 0.0 && mm.0 > 0.0 && mm.1 > 0.0 {
            self.px_per_mm = (dev.0 / mm.0, dev.1 / mm.1);
        }
        // The frame (0.01 mm) in device units; else the bounds.
        let f = (
            frame.0 / 100.0 * self.px_per_mm.0,
            frame.1 / 100.0 * self.px_per_mm.1,
            frame.2 / 100.0 * self.px_per_mm.0,
            frame.3 / 100.0 * self.px_per_mm.1,
        );
        self.frame = if f.2 - f.0 > 1e-6 && f.3 - f.1 > 1e-6 {
            (f.0, f.1, f.2 - f.0, f.3 - f.1)
        } else {
            (bounds.0, bounds.1, (bounds.2 - bounds.0).max(1.0), (bounds.3 - bounds.1).max(1.0))
        };
        let mut i = 0usize;
        let mut count = 0usize;
        while i + 8 <= b.len() && count < 500_000 {
            count += 1;
            let t = u32_at(b, i)?;
            let n = u32_at(b, i + 4)? as usize;
            if n < 8 || i + n > b.len() {
                break;
            }
            let r = &b[i..i + n];
            if t == 14 {
                break;
            }
            if t != 54 {
                self.flush_run();
            }
            if self.emf_record(t, r).is_none() {
                self.partial = true;
            }
            i += n;
        }
        self.flush_run();
        Some(())
    }

    fn points32(r: &[u8], at: usize, n: usize) -> Vec<P> {
        (0..n.min(1_000_000)).filter_map(|k| Some((i32_at(r, at + 8 * k)?, i32_at(r, at + 8 * k + 4)?))).collect()
    }

    fn points16(r: &[u8], at: usize, n: usize) -> Vec<P> {
        (0..n.min(1_000_000)).filter_map(|k| Some((i16_at(r, at + 4 * k)?, i16_at(r, at + 4 * k + 2)?))).collect()
    }

    fn beziers(start: P, pts: &[P]) -> Vec<P> {
        let mut out = vec![start];
        let mut a = start;
        for c in pts.chunks_exact(3) {
            out.extend(bezier(a, c[0], c[1], c[2]));
            a = c[2];
        }
        out
    }

    fn emf_record(&mut self, t: u32, r: &[u8]) -> Option<()> {
        match t {
            1 | 70 | 75 | 30 | 26 | 29 | 67 | 21 | 16 | 115 | 98 | 13 | 58 | 48 | 49 | 51 | 52 | 20 | 23 | 28 | 120 | 121 | 122 => {}
            // Poly… (32 and 16 bit points).
            2 | 85 => {
                let n = u32_at(r, 24)? as usize;
                let pts = if t == 2 { Self::points32(r, 28, n) } else { Self::points16(r, 28, n) };
                if let Some((&first, rest)) = pts.split_first() {
                    let c = Self::beziers(first, rest);
                    self.shape(&c, false, false);
                }
            }
            3 | 4 | 86 | 87 => {
                let n = u32_at(r, 24)? as usize;
                let pts = if t <= 4 { Self::points32(r, 28, n) } else { Self::points16(r, 28, n) };
                self.shape(&pts, t == 3 || t == 86, true);
            }
            5 | 88 | 6 | 89 => {
                let n = u32_at(r, 24)? as usize;
                let pts = if t <= 6 { Self::points32(r, 28, n) } else { Self::points16(r, 28, n) };
                let start = self.dc.pos;
                let c = if t == 5 || t == 88 { Self::beziers(start, &pts) } else { std::iter::once(start).chain(pts.iter().copied()).collect() };
                if let Some(&last) = c.last() {
                    self.dc.pos = last;
                }
                if self.in_path {
                    match self.path.last_mut() {
                        Some((f, false)) => f.extend(c.into_iter().skip(1)),
                        _ => self.path.push((c, false)),
                    }
                } else {
                    self.shape(&c, false, false);
                }
            }
            7 | 8 | 90 | 91 => {
                let polys = u32_at(r, 24)? as usize;
                let total = u32_at(r, 28)? as usize;
                let counts: Vec<usize> = (0..polys.min(100_000)).filter_map(|k| u32_at(r, 32 + 4 * k).map(|c| c as usize)).collect();
                let at = 32 + 4 * polys;
                let all = if t <= 8 { Self::points32(r, at, total) } else { Self::points16(r, at, total) };
                let mut k = 0;
                let mut list = Vec::new();
                for c in counts {
                    if k + c > all.len() {
                        break;
                    }
                    list.push(all[k..k + c].to_vec());
                    k += c;
                }
                self.several(list, t == 8 || t == 91, true);
            }
            27 => {
                let p = (i32_at(r, 8)?, i32_at(r, 12)?);
                self.dc.pos = p;
                if self.in_path {
                    self.path.push((vec![p], false));
                }
            }
            54 => {
                let p = (i32_at(r, 8)?, i32_at(r, 12)?);
                if self.in_path {
                    match self.path.last_mut() {
                        Some((f, false)) => f.push(p),
                        _ => self.path.push((vec![self.dc.pos, p], false)),
                    }
                } else {
                    if self.run.is_empty() {
                        self.run.push(self.pt(self.dc.pos));
                    }
                    self.run.push(self.pt(p));
                }
                self.dc.pos = p;
            }
            42 | 43 | 44 => {
                let (x0, y0, x1, y1) = (i32_at(r, 8)?, i32_at(r, 12)?, i32_at(r, 16)?, i32_at(r, 20)?);
                let pts = if t == 42 { ellipse(x0, y0, x1, y1) } else { vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)] };
                self.shape(&pts, true, true);
            }
            59 => {
                self.in_path = true;
                self.path.clear();
            }
            60 => self.in_path = false,
            61 => {
                if let Some(f) = self.path.last_mut() {
                    f.1 = true;
                }
            }
            62 | 63 | 64 => {
                self.in_path = false;
                let figs = std::mem::take(&mut self.path);
                self.figures(figs, t != 64, t != 62);
            }
            68 => {
                self.in_path = false;
                self.path.clear();
            }
            33 => self.saved.push(self.dc.clone()),
            34 => {
                let k = i32_at(r, 8)?;
                let back = if k < 0.0 { ((-k) as usize).min(self.saved.len()) } else { 1 };
                for _ in 0..back {
                    if let Some(d) = self.saved.pop() {
                        self.dc = d;
                    }
                }
            }
            9 => self.dc.win_ext = (i32_at(r, 8)?, i32_at(r, 12)?),
            10 => self.dc.win_org = (i32_at(r, 8)?, i32_at(r, 12)?),
            11 => self.dc.vp_ext = (i32_at(r, 8)?, i32_at(r, 12)?),
            12 => self.dc.vp_org = (i32_at(r, 8)?, i32_at(r, 12)?),
            17 => self.dc.map_mode = u32_at(r, 8)?,
            35 => self.dc.world = [f32_at(r, 8)?, f32_at(r, 12)?, f32_at(r, 16)?, f32_at(r, 20)?, f32_at(r, 24)?, f32_at(r, 28)?],
            36 => {
                let m = [f32_at(r, 8)?, f32_at(r, 12)?, f32_at(r, 16)?, f32_at(r, 20)?, f32_at(r, 24)?, f32_at(r, 28)?];
                let w = self.dc.world;
                // Multiply: 1 identity, 2 m × world, 3 world × m, 4 set.
                let mul = |a: [f64; 6], b: [f64; 6]| {
                    [
                        a[0] * b[0] + a[1] * b[2],
                        a[0] * b[1] + a[1] * b[3],
                        a[2] * b[0] + a[3] * b[2],
                        a[2] * b[1] + a[3] * b[3],
                        a[4] * b[0] + a[5] * b[2] + b[4],
                        a[4] * b[1] + a[5] * b[3] + b[5],
                    ]
                };
                self.dc.world = match u32_at(r, 32)? {
                    1 => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    2 => mul(m, w),
                    3 => mul(w, m),
                    4 => m,
                    _ => w,
                };
            }
            37 => self.select(u32_at(r, 8)?),
            38 => {
                let p = Self::pen_of(u32_at(r, 12)?, i32_at(r, 16)?, u32_at(r, 24)?);
                self.add_object(Some(u32_at(r, 8)? as usize), Obj::Pen(p));
            }
            95 => {
                // ExtCreatePen: object, offsets, then style, width, brush style, colour.
                let p = Self::pen_of(u32_at(r, 28)?, f64::from(u32_at(r, 32)?), u32_at(r, 40)?);
                self.add_object(Some(u32_at(r, 8)? as usize), Obj::Pen(p));
            }
            39 => {
                let br = Self::brush_of(u32_at(r, 12)?, u32_at(r, 16)?);
                self.add_object(Some(u32_at(r, 8)? as usize), Obj::Brush(br));
            }
            94 | 93 => {
                // Pattern brushes: grey.
                self.add_object(Some(u32_at(r, 8)? as usize), Obj::Brush(Brush { color: [160, 160, 160], none: false }));
                self.partial = true;
            }
            82 => {
                let f = Font {
                    height: i32_at(r, 12)?,
                    escapement: i32_at(r, 20)?,
                    weight: i32_at(r, 28)? as i32,
                    italic: *r.get(32)? != 0,
                    underline: *r.get(33)? != 0,
                    face: utf16(r, 40, 32),
                };
                self.add_object(Some(u32_at(r, 8)? as usize), Obj::Font(f));
            }
            40 => {
                let i = u32_at(r, 8)? as usize;
                if let Some(o) = self.objects.get_mut(i) {
                    *o = Some(Obj::Other);
                }
            }
            24 => self.dc.text_color = rgb(u32_at(r, 8)?),
            25 | 18 | 19 => {}
            22 => self.dc.text_align = u32_at(r, 8)?,
            83 | 84 => {
                let at = (i32_at(r, 36)?, i32_at(r, 40)?);
                let n = u32_at(r, 44)? as usize;
                let off = u32_at(r, 48)? as usize;
                let s = if t == 84 {
                    utf16(r, off, n.min(10_000))
                } else {
                    r.get(off..off + n.min(10_000)).map(|x| x.iter().map(|c| char::from(*c)).collect()).unwrap_or_default()
                };
                let at = if self.dc.text_align & 1 != 0 { self.dc.pos } else { at };
                self.text(at, s);
            }
            76 | 77 => {
                // BitBlt / StretchBlt: destination, then the source bitmap (if any).
                let (x, y, cx, cy) = (i32_at(r, 24)?, i32_at(r, 28)?, i32_at(r, 32)?, i32_at(r, 36)?);
                let (off_bmi, cb_bmi, off_bits, cb_bits) =
                    (u32_at(r, 84)? as usize, u32_at(r, 88)? as usize, u32_at(r, 92)? as usize, u32_at(r, 96)? as usize);
                if cb_bmi == 0 {
                    // No bitmap: the rectangle in the brush (PATCOPY and the like).
                    let rop = u32_at(r, 40)?;
                    let color = match rop {
                        0x0000_0042 => Some([0, 0, 0]),
                        0x00FF_0062 => Some([255, 255, 255]),
                        _ => self.fill(),
                    };
                    if let Some(c) = color {
                        let pts = [(x, y), (x + cx, y), (x + cx, y + cy), (x, y + cy)].map(|p| self.pt(p));
                        self.parts.push(Part::Poly { pts: pts.to_vec(), closed: true, holes: Vec::new(), fill: Some(c), line: None });
                    }
                } else {
                    let mut dib = r.get(off_bmi..off_bmi + cb_bmi)?.to_vec();
                    dib.extend_from_slice(r.get(off_bits..off_bits + cb_bits)?);
                    let (sx, sy) = (i32_at(r, 44)?, i32_at(r, 48)?);
                    let (sw, sh) = if t == 77 { (i32_at(r, 100)?, i32_at(r, 104)?) } else { (cx, cy) };
                    self.image(((x, y), (x + cx, y + cy)), &dib, Some([sx, sy, sw, sh]));
                }
            }
            81 => {
                // StretchDIBits.
                let (x, y) = (i32_at(r, 24)?, i32_at(r, 28)?);
                let (sx, sy, sw, sh) = (i32_at(r, 32)?, i32_at(r, 36)?, i32_at(r, 40)?, i32_at(r, 44)?);
                let (off_bmi, cb_bmi, off_bits, cb_bits) =
                    (u32_at(r, 48)? as usize, u32_at(r, 52)? as usize, u32_at(r, 56)? as usize, u32_at(r, 60)? as usize);
                let (cx, cy) = (i32_at(r, 72)?, i32_at(r, 76)?);
                let mut dib = r.get(off_bmi..off_bmi + cb_bmi)?.to_vec();
                dib.extend_from_slice(r.get(off_bits..off_bits + cb_bits)?);
                self.image(((x, y), (x + cx, y + cy)), &dib, Some([sx, sy, sw, sh]));
            }
            80 => {
                // SetDIBitsToDevice.
                let (x, y) = (i32_at(r, 24)?, i32_at(r, 28)?);
                let (cx, cy) = (i32_at(r, 40)?, i32_at(r, 44)?);
                let (off_bmi, cb_bmi, off_bits, cb_bits) =
                    (u32_at(r, 48)? as usize, u32_at(r, 52)? as usize, u32_at(r, 56)? as usize, u32_at(r, 60)? as usize);
                let mut dib = r.get(off_bmi..off_bmi + cb_bmi)?.to_vec();
                dib.extend_from_slice(r.get(off_bits..off_bits + cb_bits)?);
                self.image(((x, y), (x + cx, y + cy)), &dib, None);
            }
            _ => return None,
        }
        Some(())
    }

    // -----------------------------------------------------------------------------------------
    // WMF

    fn wmf(&mut self, b: &[u8]) -> Option<()> {
        let mut i = 0usize;
        let mut placeable = None;
        if u32_at(b, 0)? == 0x9AC6_CDD7 {
            placeable = Some((i16_at(b, 6)?, i16_at(b, 8)?, i16_at(b, 10)?, i16_at(b, 12)?));
            i = 22;
        }
        let header_words = usize::from(u16_at(b, i + 2)?);
        if header_words < 9 {
            return None;
        }
        let objects = usize::from(u16_at(b, i + 10)?);
        self.objects = vec![None; objects.min(10_000)];
        i += header_words * 2;
        let mut window: Option<(P, P)> = None;
        let start = i;
        // First pass: the window, for the frame (unless the placeable header gives the box).
        let mut j = start;
        let mut org = (0.0, 0.0);
        while j + 6 <= b.len() {
            let n = u32_at(b, j)? as usize * 2;
            let f = u16_at(b, j + 4)?;
            if n < 6 || j + n > b.len() || f == 0 {
                break;
            }
            let r = &b[j..j + n];
            match f {
                0x020B => org = (i16_at(r, 8)?, i16_at(r, 6)?),
                0x020C => window = Some((org, (i16_at(r, 8)?, i16_at(r, 6)?))),
                _ => {}
            }
            j += n;
        }
        self.frame = match (placeable, window) {
            (Some((l, t, rr, bb)), _) if (rr - l).abs() > 1e-9 && (bb - t).abs() > 1e-9 => (l.min(rr), t.min(bb), (rr - l).abs(), (bb - t).abs()),
            (_, Some((o, e))) if e.0.abs() > 1e-9 && e.1.abs() > 1e-9 => (o.0.min(o.0 + e.0), o.1.min(o.1 + e.1), e.0.abs(), e.1.abs()),
            _ => return None,
        };
        let mut count = 0usize;
        while i + 6 <= b.len() && count < 500_000 {
            count += 1;
            let n = u32_at(b, i)? as usize * 2;
            let f = u16_at(b, i + 4)?;
            if n < 6 || i + n > b.len() || f == 0 {
                break;
            }
            let r = &b[i..i + n];
            if f != 0x0213 {
                self.flush_run();
            }
            if self.wmf_record(f, r).is_none() {
                self.partial = true;
            }
            i += n;
        }
        self.flush_run();
        Some(())
    }

    fn wmf_polys(r: &[u8], at: usize, n: usize) -> Vec<P> {
        (0..n.min(100_000)).filter_map(|k| Some((i16_at(r, at + 4 * k)?, i16_at(r, at + 4 * k + 2)?))).collect()
    }

    fn wmf_record(&mut self, f: u16, r: &[u8]) -> Option<()> {
        match f {
            0x020B | 0x020C | 0x020D | 0x020E | 0x0103 | 0x0102 | 0x0106 | 0x0626 | 0x0201 | 0x0104 | 0x0107 | 0x0231 | 0x0416 | 0x0415 | 0x0220
            | 0x0105 | 0x012C | 0x0234 | 0x0035 | 0x00F7 | 0x0139 => {}
            0x0324 | 0x0325 => {
                let n = usize::from(u16_at(r, 6)?);
                let pts = Self::wmf_polys(r, 8, n);
                self.shape(&pts, f == 0x0324, true);
            }
            0x0538 => {
                let polys = usize::from(u16_at(r, 6)?);
                let counts: Vec<usize> = (0..polys.min(10_000)).filter_map(|k| u16_at(r, 8 + 2 * k).map(usize::from)).collect();
                let mut at = 8 + 2 * polys;
                let mut list = Vec::new();
                for c in counts {
                    list.push(Self::wmf_polys(r, at, c));
                    at += 4 * c;
                }
                self.several(list, true, true);
            }
            0x0214 => {
                let p = (i16_at(r, 8)?, i16_at(r, 6)?);
                self.dc.pos = p;
            }
            0x0213 => {
                let p = (i16_at(r, 8)?, i16_at(r, 6)?);
                if self.run.is_empty() {
                    self.run.push(self.pt(self.dc.pos));
                }
                self.run.push(self.pt(p));
                self.dc.pos = p;
            }
            0x041B | 0x0418 | 0x061C => {
                let off = if f == 0x061C { 10 } else { 6 };
                let (bottom, right, top, left) = (i16_at(r, off)?, i16_at(r, off + 2)?, i16_at(r, off + 4)?, i16_at(r, off + 6)?);
                let pts =
                    if f == 0x0418 { ellipse(left, top, right, bottom) } else { vec![(left, top), (right, top), (right, bottom), (left, bottom)] };
                self.shape(&pts, true, true);
            }
            0x02FA => {
                let p = Self::pen_of(u32::from(u16_at(r, 6)?), i16_at(r, 8)?, u32_at(r, 12)?);
                self.add_object(None, Obj::Pen(p));
            }
            0x02FC => {
                let br = Self::brush_of(u32::from(u16_at(r, 6)?), u32_at(r, 8)?);
                self.add_object(None, Obj::Brush(br));
            }
            0x02FB => {
                let face: String = r.get(24..56).map(|x| x.iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect()).unwrap_or_default();
                let fo = Font {
                    height: i16_at(r, 6)?,
                    escapement: i16_at(r, 10)?,
                    weight: i32::from(i16::from_le_bytes([*r.get(14)?, *r.get(15)?])),
                    italic: *r.get(16)? != 0,
                    underline: *r.get(17)? != 0,
                    face,
                };
                self.add_object(None, Obj::Font(fo));
            }
            0x01F9 | 0x0142 | 0x00F8 | 0x06FF => {
                // Palettes, pattern brushes, regions: a slot is taken.
                self.add_object(None, Obj::Other);
                if f == 0x0142 {
                    self.partial = true;
                }
            }
            0x012D => self.select(u32::from(u16_at(r, 6)?)),
            0x01F0 => {
                let i = usize::from(u16_at(r, 6)?);
                if let Some(o) = self.objects.get_mut(i) {
                    *o = None;
                }
            }
            0x0209 => self.dc.text_color = rgb(u32_at(r, 6)?),
            0x012E => self.dc.text_align = u32::from(u16_at(r, 6)?),
            0x001E => self.saved.push(self.dc.clone()),
            0x0127 => {
                if let Some(d) = self.saved.pop() {
                    self.dc = d;
                }
            }
            0x0521 => {
                let n = usize::from(u16_at(r, 6)?);
                let s: String = r.get(8..8 + n).map(|x| x.iter().map(|c| char::from(*c)).collect()).unwrap_or_default();
                let at = 8 + n + (n & 1);
                let p = (i16_at(r, at + 2)?, i16_at(r, at)?);
                self.text(p, s);
            }
            0x0A32 => {
                let p = (i16_at(r, 8)?, i16_at(r, 6)?);
                let n = usize::from(u16_at(r, 10)?);
                let opts = u16_at(r, 12)?;
                let at = if opts & 0x0006 != 0 { 22 } else { 14 };
                let s: String = r.get(at..at + n).map(|x| x.iter().map(|c| char::from(*c)).collect()).unwrap_or_default();
                self.text(p, s);
            }
            0x0F43 | 0x0B41 | 0x0940 => {
                // StretchDIB, DIBStretchBlt, DIBBitBlt: the bitmap follows the parameters.
                let (dst, first) = match f {
                    0x0F43 => {
                        let (h, w, y, x) = (i16_at(r, 14)?, i16_at(r, 16)?, i16_at(r, 18)?, i16_at(r, 20)?);
                        ((x, y, w, h), 22)
                    }
                    0x0B41 => {
                        let (h, w, y, x) = (i16_at(r, 18)?, i16_at(r, 20)?, i16_at(r, 22)?, i16_at(r, 24)?);
                        ((x, y, w, h), 26)
                    }
                    _ => {
                        let (h, w, y, x) = (i16_at(r, 14)?, i16_at(r, 16)?, i16_at(r, 18)?, i16_at(r, 20)?);
                        ((x, y, w, h), 22)
                    }
                };
                let dib = r.get(first..)?;
                if dib.len() < 12 {
                    // Without a bitmap: a rectangle in the brush.
                    let (x, y, w, h) = dst;
                    if let Some(c) = self.fill() {
                        let pts = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)].map(|p| self.pt(p));
                        self.parts.push(Part::Poly { pts: pts.to_vec(), closed: true, holes: Vec::new(), fill: Some(c), line: None });
                    }
                } else {
                    let (x, y, w, h) = dst;
                    self.image(((x, y), (x + w, y + h)), dib, None);
                }
            }
            _ => return None,
        }
        Some(())
    }
}

/// Read an EMF (or, with `wmf`, a WMF) file; `None` if it is not one.
pub fn read(bytes: &[u8], wmf: bool) -> Option<Metafile> {
    let mut r = Reader::new(wmf);
    if wmf {
        r.wmf(bytes)?;
    } else {
        r.emf(bytes)?;
    }
    let aspect = if r.frame.3 > 0.0 { r.frame.2 / r.frame.3 } else { 1.0 };
    Some(Metafile { parts: r.parts, partial: r.partial, aspect })
}

/// The shapes that show `m` in the box of `s` (a picture shape with the foreign data), cut as
/// `crop` (left, bottom, right, top as parts of the whole picture), turned like `s`.
pub fn shapes_for(m: &Metafile, s: &Shape, crop: [f64; 4]) -> Vec<Shape> {
    let (vw, vh) = ((1.0 - crop[0] - crop[2]).max(1e-6), (1.0 - crop[1] - crop[3]).max(1e-6));
    // The whole picture's size on the page.
    let (pw, ph) = (s.w / vw, s.h / vh);
    // A point of the picture (u right, v down) on the page, before turning.
    let x0 = s.pin.0 - s.w / 2.0 - crop[0] * pw;
    let y1 = s.pin.1 + s.h / 2.0 + crop[3] * ph;
    let at = |p: P| (x0 + p.0 * pw, y1 - p.1 * ph);
    let mut out = Vec::new();
    for part in &m.parts {
        match part {
            Part::Poly { pts, closed, holes, fill, line } => {
                let page: Vec<P> = pts.iter().map(|p| at(*p)).collect();
                let mut sh = if holes.is_empty() {
                    Shape::poly(0, &page, *closed)
                } else {
                    let hs: Vec<Vec<P>> = holes.iter().map(|h| h.iter().map(|p| at(*p)).collect()).collect();
                    Shape::poly_with_holes(0, &page, &hs)
                };
                sh.style = Style { fill: *fill, line: line.map(|l| l.0), line_w: line.map_or(0.1, |l| (l.1 * ph).max(0.05)), ..Style::default() };
                if !*closed {
                    sh.style.fill = None;
                }
                out.push(sh);
            }
            Part::Text { at: p, text, em, font, bold, italic, underline, color, align, angle } => {
                let em_mm = em * ph;
                if !(em_mm.is_finite() && em_mm > 0.0) {
                    continue;
                }
                let r = at(*p);
                // A box around the text: wide enough, as high as a line.
                let chars = text.chars().count().max(1) as f64;
                let (bw, bh) = (chars * em_mm * 0.75 + em_mm, em_mm * 1.35);
                let ha = match align & 6 {
                    6 => HAlign::Center,
                    2 => HAlign::Right,
                    _ => HAlign::Left,
                };
                let va = match align & 24 {
                    24 => VAlign::Top,
                    8 => VAlign::Bottom,
                    _ => VAlign::Top,
                };
                // The box in its own turned frame: x along the text, y up.
                let left = match ha {
                    HAlign::Left => 0.0,
                    HAlign::Center => -bw / 2.0,
                    HAlign::Right => -bw,
                };
                let top = match align & 24 {
                    // Baseline: the letters rise about 0.8 em above it.
                    24 => 0.8 * em_mm + 0.175 * em_mm,
                    8 => bh,
                    _ => 0.0,
                };
                let c_local = (left + bw / 2.0, top - bh / 2.0);
                let rad = angle.to_radians();
                let c = (r.0 + c_local.0 * rad.cos() - c_local.1 * rad.sin(), r.1 + c_local.0 * rad.sin() + c_local.1 * rad.cos());
                let mut t = Shape::from_drag(0, Kind::Rect, (c.0 - bw / 2.0, c.1 - bh / 2.0), (c.0 + bw / 2.0, c.1 + bh / 2.0));
                t.angle = crate::shapes::norm_angle(*angle);
                t.text = text.clone();
                t.style = Style { fill: None, line: None, ..Style::default() };
                t.style.text.size_pt = em_mm / crate::style::MM_PER_PT;
                t.style.text.font = font.clone();
                t.style.text.bold = *bold;
                t.style.text.italic = *italic;
                t.style.text.underline = *underline;
                t.style.text.color = *color;
                t.style.text.halign = ha;
                t.style.text.valign = va;
                t.style.text.margin = 0.0;
                t.style.text.wrap = false;
                t.style.text.bg = None;
                out.push(t);
            }
            Part::Image { rect, id, px } => {
                let a = at((rect[0], rect[3]));
                let b = at((rect[2], rect[1]));
                let mut im = Shape::from_drag(0, Kind::Rect, a, b);
                im.style = Style { fill: None, line: None, ..Style::default() };
                im.image = Some(crate::media::Picture::new(id, *px));
                out.push(im);
            }
        }
    }
    if s.angle.abs() > 1e-9 {
        for sh in &mut out {
            sh.turn_about(s.angle, s.pin);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(t: u32, data: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&t.to_le_bytes());
        v.extend_from_slice(&u32::try_from(data.len() + 8).unwrap_or(8).to_le_bytes());
        v.extend_from_slice(data);
        v
    }

    fn le(vals: &[i32]) -> Vec<u8> {
        vals.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// A small EMF: 100 × 50 device pixels, frame 0..1000 × 0..500 (0.01 mm) at 10 px per mm; a red rectangle, a line and a text.
    fn sample(extra: &[u8]) -> Vec<u8> {
        let mut h = le(&[0, 0, 99, 49, 0, 0, 1000, 500]);
        h.extend_from_slice(b" EMF");
        h.extend_from_slice(&le(&[0x10000, 0, 0, 0, 0, 0, 0, 1000, 1000, 100, 100]));
        let mut f = rec(1, &h);
        // CreateBrushIndirect #1 red, select it; Rectangle 10,10 – 50,40.
        f.extend(rec(39, &le(&[1, 0, 0x0000FF, 0])));
        f.extend(rec(37, &le(&[1])));
        f.extend(rec(43, &le(&[10, 10, 50, 40])));
        // MoveTo 0,0; LineTo 100,50; LineTo 100,0.
        f.extend(rec(27, &le(&[0, 0])));
        f.extend(rec(54, &le(&[100, 50])));
        f.extend(rec(54, &le(&[100, 0])));
        // Font height -10 "Arial"; text "Hi" at 20,30.
        let mut font = le(&[2, -10, 0, 0, 0, 700]);
        font.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0]);
        let face: Vec<u8> = "Arial".encode_utf16().chain(std::iter::repeat(0).take(27)).flat_map(|c| c.to_le_bytes()).collect();
        font.extend_from_slice(&face);
        f.extend(rec(82, &font));
        f.extend(rec(37, &le(&[2])));
        let mut t = le(&[0, 0, 0, 0, 1, 0, 0, 20, 30, 2, 76, 0, 0, 0, 0, 0, 0]);
        t.extend_from_slice(&[b'H', 0, b'i', 0]);
        f.extend(rec(84, &t));
        f.extend_from_slice(extra);
        f.extend(rec(14, &le(&[0, 0, 0])));
        f
    }

    #[test]
    fn emf_parts() {
        let m = read(&sample(&[]), false).unwrap_or_default();
        assert!(!m.partial, "{m:?}");
        assert!((m.aspect - 2.0).abs() < 1e-9);
        assert_eq!(m.parts.len(), 3, "{:?}", m.parts);
        match &m.parts[0] {
            Part::Poly { pts, closed, fill, .. } => {
                assert!(*closed && *fill == Some([255, 0, 0]));
                assert!((pts[0].0 - 0.1).abs() < 1e-9 && (pts[0].1 - 0.2).abs() < 1e-9, "{pts:?}");
            }
            p => panic!("{p:?}"),
        }
        match &m.parts[1] {
            Part::Poly { pts, closed, .. } => assert!(!*closed && pts.len() == 3),
            p => panic!("{p:?}"),
        }
        match &m.parts[2] {
            Part::Text { text, em, bold, font, .. } => {
                assert_eq!(text, "Hi");
                assert!((em - 0.2).abs() < 1e-9 && *bold && font == "Arial");
            }
            p => panic!("{p:?}"),
        }
    }

    #[test]
    fn unknown_records_mark_it_partial() {
        let m = read(&sample(&rec(45, &le(&[0, 0, 10, 10, 0, 0, 10, 10]))), false).unwrap_or_default();
        assert!(m.partial);
        assert!(read(b"not a metafile at all, really not", false).is_none());
    }

    #[test]
    fn shapes_fill_the_box() {
        let m = read(&sample(&[]), false).unwrap_or_default();
        let s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (200.0, 100.0));
        let out = shapes_for(&m, &s, [0.0; 4]);
        assert_eq!(out.len(), 3);
        // Rectangle 0.1..0.5 × 0.2..0.8 (v down) → x 20..100, y 20..80.
        let (x0, y0, x1, y1) = out[0].bounds();
        assert!(
            (x0 - 20.0).abs() < 1e-6 && (x1 - 100.0).abs() < 1e-6 && (y0 - 20.0).abs() < 1e-6 && (y1 - 80.0).abs() < 1e-6,
            "{:?}",
            out[0].bounds()
        );
        // Text 0.2 of 100 mm = 20 mm high.
        assert!((out[2].style.text.size_pt * crate::style::MM_PER_PT - 20.0).abs() < 1e-6);
    }

    #[test]
    fn wmf_parts() {
        // Placeable header with box 0,0 – 1000,500; standard header; a polygon and a text.
        let mut f = Vec::new();
        f.extend_from_slice(&0x9AC6_CDD7u32.to_le_bytes());
        f.extend_from_slice(&[0, 0]);
        for v in [0i16, 0, 1000, 500, 1440] {
            f.extend_from_slice(&v.to_le_bytes());
        }
        f.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
        f.extend_from_slice(&[1, 0, 9, 0, 0, 3, 0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0]);
        let w = |words: &[i16]| -> Vec<u8> {
            let mut v = Vec::new();
            v.extend_from_slice(&u32::try_from(words.len() + 2).unwrap_or(0).to_le_bytes());
            for x in words {
                v.extend_from_slice(&x.to_le_bytes());
            }
            v
        };
        // CreateBrushIndirect solid green; SelectObject 0; Polygon 3 points.
        f.extend(w(&[0x02FC, 0, 0xFF00u16 as i16, 0, 0]));
        f.extend(w(&[0x012D, 0]));
        f.extend(w(&[0x0324, 3, 0, 0, 1000, 0, 500, 500]));
        // TextOut "Ab" at x 100, y 200.
        f.extend(w(&[0x0521, 2, i16::from_le_bytes([b'A', b'b']), 200, 100]));
        f.extend(w(&[0]));
        let m = read(&f, true).unwrap_or_default();
        assert!(!m.partial, "{m:?}");
        assert_eq!(m.parts.len(), 2, "{:?}", m.parts);
        match &m.parts[0] {
            Part::Poly { pts, fill, .. } => {
                assert_eq!(*fill, Some([0, 255, 0]));
                assert!((pts[2].0 - 0.5).abs() < 1e-9 && (pts[2].1 - 1.0).abs() < 1e-9);
            }
            p => panic!("{p:?}"),
        }
        match &m.parts[1] {
            Part::Text { text, at, .. } => assert!(text == "Ab" && (at.0 - 0.1).abs() < 1e-9 && (at.1 - 0.4).abs() < 1e-9),
            p => panic!("{p:?}"),
        }
    }
}
