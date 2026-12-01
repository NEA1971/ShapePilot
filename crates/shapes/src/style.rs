//! How a shape looks: fill, line (width, kind, colour, line ends), rounded corners and text.
//!
//! Lengths are mm on paper (not scaled with the drawing scale), text sizes in points.

use serde::{Deserialize, Serialize};

use crate::shapes::P;

/// A colour as red, green, blue.
pub type Rgb = [u8; 3];

pub const WHITE: Rgb = [255, 255, 255];
pub const BLACK: Rgb = [0, 0, 0];

/// Line widths offered in the list (ISO 128), mm.
pub const LINE_WIDTHS: [f64; 9] = [0.13, 0.18, 0.25, 0.35, 0.5, 0.7, 1.0, 1.4, 2.0];

/// The 24 colours of the palette, four rows of six.
pub const PALETTE: [Rgb; 24] = [
    [0, 0, 0],
    [255, 255, 255],
    [128, 128, 128],
    [192, 192, 192],
    [64, 64, 64],
    [224, 224, 224],
    [255, 0, 0],
    [255, 255, 0],
    [0, 255, 0],
    [0, 255, 255],
    [0, 0, 255],
    [255, 0, 255],
    [128, 0, 0],
    [128, 128, 0],
    [0, 128, 0],
    [0, 128, 128],
    [0, 0, 128],
    [128, 0, 128],
    [255, 128, 0],
    [255, 204, 153],
    [204, 255, 204],
    [204, 236, 255],
    [153, 204, 255],
    [255, 204, 255],
];

/// Kinds of lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    Dotted,
    DashDot,
    DashDotDot,
}

impl Dash {
    pub const ALL: [Dash; 5] = [Dash::Solid, Dash::Dashed, Dash::Dotted, Dash::DashDot, Dash::DashDotDot];

    /// Dash and gap lengths in mm, alternating (dash first), for a line `w` mm wide; empty for a
    /// solid line. The lengths grow with the width (ISO 128 style), thin lines use 0.25 mm.
    pub fn pattern(self, w: f64) -> Vec<f64> {
        let u = w.max(0.25);
        let dot = u * 0.5;
        match self {
            Dash::Solid => Vec::new(),
            Dash::Dashed => vec![12.0 * u, 3.0 * u],
            Dash::Dotted => vec![dot, 2.5 * u],
            Dash::DashDot => vec![18.0 * u, 3.0 * u, dot, 3.0 * u],
            Dash::DashDotDot => vec![18.0 * u, 3.0 * u, dot, 3.0 * u, dot, 3.0 * u],
        }
    }
}

/// Shapes at the end of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndKind {
    #[default]
    None,
    /// Two strokes meeting at the tip.
    Open,
    /// A filled triangle.
    Filled,
    /// A filled dot.
    Dot,
    /// A short stroke across.
    Bar,
}

impl EndKind {
    pub const ALL: [EndKind; 5] = [EndKind::None, EndKind::Open, EndKind::Filled, EndKind::Dot, EndKind::Bar];
}

/// Size of a line end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl EndSize {
    pub const ALL: [EndSize; 3] = [EndSize::Small, EndSize::Medium, EndSize::Large];
}

/// One end of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LineEnd {
    pub kind: EndKind,
    pub size: EndSize,
}

/// A line end to draw, in page mm.
#[derive(Clone, Debug, PartialEq)]
pub enum Mark {
    /// Polyline wing – tip – wing.
    Open([P; 3]),
    /// Filled triangle tip, wing, wing.
    Filled([P; 3]),
    /// Filled circle centre, radius.
    Dot(P, f64),
    /// Stroke from – to.
    Bar(P, P),
}

impl LineEnd {
    /// Length of the mark along the line, mm.
    pub fn length(&self, w: f64) -> f64 {
        let base = match self.size {
            EndSize::Small => 2.0,
            EndSize::Medium => 3.0,
            EndSize::Large => 4.5,
        };
        base + 2.0 * w.max(0.0)
    }

    /// The mark at `tip` for a line `w` mm wide coming from direction `from` (any point on the
    /// line before the tip), and how far the line has to stop short of the tip.
    pub fn mark(&self, w: f64, tip: P, from: P) -> Option<(Mark, f64)> {
        let (dx, dy) = (tip.0 - from.0, tip.1 - from.1);
        let l = dx.hypot(dy);
        if self.kind == EndKind::None || l < 1e-9 {
            return None;
        }
        let (ux, uy) = (dx / l, dy / l);
        let len = self.length(w);
        let half = len * 0.35;
        let back = (tip.0 - ux * len, tip.1 - uy * len);
        let wing = |s: f64| (back.0 - uy * half * s, back.1 + ux * half * s);
        Some(match self.kind {
            EndKind::None => return None,
            EndKind::Open => (Mark::Open([wing(1.0), tip, wing(-1.0)]), w.max(0.0) * 0.5),
            EndKind::Filled => (Mark::Filled([tip, wing(1.0), wing(-1.0)]), len * 0.9),
            EndKind::Dot => {
                let r = len * 0.3;
                (Mark::Dot(tip, r), r)
            }
            EndKind::Bar => (Mark::Bar((tip.0 - uy * half, tip.1 + ux * half), (tip.0 + uy * half, tip.1 - ux * half)), 0.0),
        })
    }
}

/// Horizontal text alignment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum HAlign {
    Left,
    #[default]
    Center,
    Right,
}

/// Vertical text alignment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAlign {
    Top,
    #[default]
    Middle,
    Bottom,
}

/// How the text of a shape looks (for the whole text).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextStyle {
    /// Font family name; empty is the built-in font.
    pub font: String,
    pub size_pt: f64,
    pub color: Rgb,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub halign: HAlign,
    pub valign: VAlign,
    /// Space between the box and the text, mm.
    pub margin: f64,
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { font: String::new(), size_pt: 10.0, color: BLACK, bold: false, italic: false, underline: false, strike: false, halign: HAlign::Center, valign: VAlign::Middle, margin: 1.0 }
    }
}

/// mm per point.
pub const MM_PER_PT: f64 = 25.4 / 72.0;

impl TextStyle {
    /// Text size on paper, mm.
    pub fn size_mm(&self) -> f64 {
        self.size_pt * MM_PER_PT
    }
}

/// How a shape looks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    /// Fill colour, `None` for no fill.
    pub fill: Option<Rgb>,
    /// Transparency of the fill, 0–100 %.
    pub transparency: u8,
    /// Line colour, `None` for no line.
    pub line: Option<Rgb>,
    /// Line width, mm on paper.
    pub line_w: f64,
    pub dash: Dash,
    /// Line ends (lines only).
    pub begin: LineEnd,
    pub end: LineEnd,
    /// Corner radius of rectangles, mm.
    pub radius: f64,
    pub text: TextStyle,
}

impl Default for Style {
    fn default() -> Self {
        Style { fill: Some(WHITE), transparency: 0, line: Some(BLACK), line_w: 0.25, dash: Dash::Solid, begin: LineEnd::default(), end: LineEnd::default(), radius: 0.0, text: TextStyle::default() }
    }
}

impl Style {
    /// The default look of a new text shape: no fill, no line.
    pub fn for_text(&self) -> Style {
        Style { fill: None, line: None, ..self.clone() }
    }

    /// Fill opacity 0–255.
    pub fn fill_alpha(&self) -> u8 {
        let t = f64::from(self.transparency.min(100));
        (255.0 * (1.0 - t / 100.0)).round() as u8
    }

    /// Bring values into safe ranges (they may come from a file).
    pub fn sanitize(&mut self) {
        let fin = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.transparency = self.transparency.min(100);
        self.line_w = fin(self.line_w, 0.0, 20.0, 0.25);
        self.radius = fin(self.radius, 0.0, 1e6, 0.0);
        self.text.size_pt = fin(self.text.size_pt, 1.0, 400.0, 10.0);
        self.text.margin = fin(self.text.margin, 0.0, 100.0, 1.0);
        self.text.font.truncate(200);
    }
}

/// Colour as `#RRGGBB`.
pub fn to_hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}

/// `#RRGGBB` or `RRGGBB` (also `#RGB`) to a colour.
pub fn from_hex(s: &str) -> Option<Rgb> {
    let t = s.trim().trim_start_matches('#');
    let digit = |i: usize, n: usize| t.get(i..i + n).and_then(|h| u8::from_str_radix(h, 16).ok());
    match t.len() {
        6 => Some([digit(0, 2)?, digit(2, 2)?, digit(4, 2)?]),
        3 => Some([digit(0, 1)? * 17, digit(1, 1)? * 17, digit(2, 1)? * 17]),
        _ => None,
    }
}

/// Hue (0–360), saturation and value (0–1) to a colour.
pub fn from_hsv(h: f64, s: f64, v: f64) -> Rgb {
    let h = h.rem_euclid(360.0) / 60.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let q = |f: f64| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    [q(r), q(g), q(b)]
}

/// A colour to hue (0–360), saturation and value (0–1).
pub fn to_hsv(c: Rgb) -> (f64, f64, f64) {
    let [r, g, b] = c.map(|x| f64::from(x) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d < 1e-12 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max < 1e-12 { 0.0 } else { d / max };
    (h, s, max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_round_trip() {
        assert_eq!(to_hex([255, 128, 0]), "#FF8000");
        assert_eq!(from_hex("#ff8000"), Some([255, 128, 0]));
        assert_eq!(from_hex("0F0"), Some([0, 255, 0]));
        assert_eq!(from_hex("#12345"), None);
        assert_eq!(from_hex("zzzzzz"), None);
        assert_eq!(from_hex("ää"), None);
    }

    #[test]
    fn hsv_round_trip() {
        for c in PALETTE {
            let (h, s, v) = to_hsv(c);
            assert_eq!(from_hsv(h, s, v), c, "{c:?}");
        }
    }

    #[test]
    fn style_reads_old_files() {
        let s: Style = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(s, Style::default());
        let s: Style = serde_json::from_str(r#"{"line_w": 0.5, "text": {"bold": true}}"#).unwrap_or_default();
        assert_eq!(s.line_w, 0.5);
        assert!(s.text.bold);
        assert_eq!(s.text.size_pt, 10.0);
    }

    #[test]
    fn sanitize_clamps() {
        let mut s = Style { transparency: 250, line_w: f64::NAN, radius: -3.0, ..Style::default() };
        s.text.size_pt = 0.0;
        s.sanitize();
        assert_eq!((s.transparency, s.line_w, s.radius, s.text.size_pt), (100, 0.25, 0.0, 1.0));
        assert_eq!(s.fill_alpha(), 0);
    }

    #[test]
    fn arrow_points_back_along_the_line() {
        let e = LineEnd { kind: EndKind::Filled, size: EndSize::Medium };
        let (m, cut) = e.mark(0.25, (10.0, 0.0), (0.0, 0.0)).unwrap_or((Mark::Dot((0.0, 0.0), 0.0), 0.0));
        let Mark::Filled([tip, a, b]) = m else { panic!("filled") };
        assert_eq!(tip, (10.0, 0.0));
        assert!(a.0 < 10.0 && b.0 < 10.0 && (a.1 + b.1).abs() < 1e-9);
        assert!(cut > 0.0);
        assert!(LineEnd::default().mark(0.25, (1.0, 0.0), (0.0, 0.0)).is_none());
    }

    #[test]
    fn dash_grows_with_width() {
        assert!(Dash::Solid.pattern(1.0).is_empty());
        assert!(Dash::Dashed.pattern(1.0)[0] > Dash::Dashed.pattern(0.25)[0]);
        assert_eq!(Dash::DashDotDot.pattern(0.5).len(), 6);
    }
}
