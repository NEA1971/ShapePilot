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

/// The palette: ten columns (grey, red, orange, yellow, brown, green, turquoise, blue, purple, pink)
/// and eight rows: greys from white to black, base colours, three lighter, two darker, strong standard colours.
pub const PALETTE: [Rgb; 80] = [
    // grey
    [255, 255, 255], [227, 227, 227], [198, 198, 198], [170, 170, 170], [142, 142, 142], [113, 113, 113], [85, 85, 85], [57, 57, 57], [28, 28, 28], [0, 0, 0],
    // base
    [128, 128, 128], [224, 34, 34], [242, 140, 30], [255, 210, 31], [139, 90, 43], [46, 158, 62], [26, 166, 166], [47, 111, 208], [126, 63, 176], [214, 51, 138],
    // 80% lighter
    [230, 230, 230], [249, 211, 211], [252, 232, 210], [255, 246, 210], [232, 222, 213], [213, 236, 216], [209, 237, 237], [213, 226, 246], [229, 217, 239], [247, 214, 232],
    // 60% lighter
    [204, 204, 204], [243, 167, 167], [250, 209, 165], [255, 237, 165], [209, 189, 170], [171, 216, 178], [163, 219, 219], [172, 197, 236], [203, 178, 223], [239, 173, 208],
    // 40% lighter
    [179, 179, 179], [236, 122, 122], [247, 186, 120], [255, 228, 121], [185, 156, 128], [130, 197, 139], [118, 202, 202], [130, 169, 227], [178, 140, 208], [230, 133, 185],
    // 25% darker
    [96, 96, 96], [168, 26, 26], [182, 105, 22], [191, 158, 23], [104, 68, 32], [34, 118, 46], [20, 124, 124], [35, 83, 156], [94, 47, 132], [160, 38, 104],
    // 50% darker
    [64, 64, 64], [112, 17, 17], [121, 70, 15], [128, 105, 16], [70, 45, 22], [23, 79, 31], [13, 83, 83], [24, 56, 104], [63, 32, 88], [107, 26, 69],
    // standard
    [255, 255, 255], [0, 0, 0], [255, 0, 0], [255, 128, 0], [255, 255, 0], [128, 64, 0], [0, 192, 0], [0, 192, 192], [0, 0, 255], [128, 0, 255],
];

/// Kinds of lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dash {
    #[default]
    Solid,
    Dashed,
    /// Dots close together ("Punktiert eng").
    Dotted,
    DashDot,
    DashDotDot,
    DashedShort,
    DashedLong,
    /// Dots far apart.
    DottedWide,
    DashDashDot,
    /// Long and short dashes (centre line).
    LongShort,
}

/// One step of a line pattern, lengths in mm on paper.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seg {
    /// A dash of this length (the line end shape comes on top, see [`LineCap`]).
    Dash(f64),
    /// A round dot as wide as the line.
    Dot,
    /// Space to the next dash or dot.
    Gap(f64),
}

impl Dash {
    /// In the order of the format window.
    pub const ALL: [Dash; 10] = [
        Dash::Solid,
        Dash::DashedShort,
        Dash::Dashed,
        Dash::DashedLong,
        Dash::Dotted,
        Dash::DottedWide,
        Dash::DashDot,
        Dash::DashDotDot,
        Dash::DashDashDot,
        Dash::LongShort,
    ];

    /// The pattern of a line `w` mm wide with dashes and gaps at `scale` % (25–400): empty for a
    /// solid line. The lengths grow with the width (ISO 128 style), thin lines count as 0.25 mm;
    /// dots stay as wide as the line, and gaps never get so short that dots or line ends touch.
    pub fn segments(self, w: f64, scale: f64) -> Vec<Seg> {
        let u = if w.is_finite() { w.max(0.25) } else { 0.25 };
        let k = if scale.is_finite() { (scale / 100.0).clamp(0.25, 4.0) } else { 1.0 };
        let wide = if w.is_finite() { w.max(0.0) } else { 0.25 };
        let d = |n: f64| Seg::Dash(n * u * k);
        let g = |n: f64| Seg::Gap((n * u * k).max(wide * 1.5));
        use Seg::Dot;
        match self {
            Dash::Solid => Vec::new(),
            Dash::DashedShort => vec![d(4.0), g(3.0)],
            Dash::Dashed => vec![d(12.0), g(3.0)],
            Dash::DashedLong => vec![d(24.0), g(4.0)],
            Dash::Dotted => vec![Dot, g(2.0)],
            Dash::DottedWide => vec![Dot, g(5.0)],
            Dash::DashDot => vec![d(18.0), g(3.0), Dot, g(3.0)],
            Dash::DashDotDot => vec![d(18.0), g(3.0), Dot, g(3.0), Dot, g(3.0)],
            Dash::DashDashDot => vec![d(12.0), g(3.0), d(12.0), g(3.0), Dot, g(3.0)],
            Dash::LongShort => vec![d(24.0), g(3.0), d(6.0), g(3.0)],
        }
    }

    /// The Visio line pattern (LinePattern) closest to this one.
    pub fn visio(self) -> u8 {
        match self {
            Dash::Solid => 1,
            Dash::Dashed => 2,
            Dash::Dotted => 3,
            Dash::DashDot => 4,
            Dash::DashDotDot => 5,
            Dash::DashDashDot => 6,
            Dash::LongShort => 7,
            Dash::DashedShort => 9,
            Dash::DashedLong => 16,
            Dash::DottedWide => 17,
        }
    }

    /// The line kind for a Visio line pattern (0 = no line is handled by the caller).
    pub fn from_visio(n: i64) -> Dash {
        match n {
            2 => Dash::Dashed,
            3 | 10 => Dash::Dotted,
            4 | 11 => Dash::DashDot,
            5 | 12 => Dash::DashDotDot,
            6 | 13 => Dash::DashDashDot,
            7 | 8 | 14 | 15 => Dash::LongShort,
            9 => Dash::DashedShort,
            16 => Dash::DashedLong,
            17 => Dash::DottedWide,
            n if n > 17 => Dash::Dashed,
            _ => Dash::Solid,
        }
    }
}

/// How dashes and open line ends finish.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineCap {
    /// Half a line width round over the end (Visio's default).
    #[default]
    Round,
    /// Exactly at the end.
    Flat,
    /// Half a line width square over the end.
    Square,
}

impl LineCap {
    pub const ALL: [LineCap; 3] = [LineCap::Round, LineCap::Flat, LineCap::Square];

    /// Visio's LineCap cell: 0 round, 1 square (flat at the end), 2 extended.
    pub fn visio(self) -> u8 {
        match self {
            LineCap::Round => 0,
            LineCap::Flat => 1,
            LineCap::Square => 2,
        }
    }

    pub fn from_visio(n: i64) -> LineCap {
        match n {
            1 => LineCap::Flat,
            2 => LineCap::Square,
            _ => LineCap::Round,
        }
    }
}

/// A hard shadow under a shape (as in Visio 2000).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shadow {
    pub color: Rgb,
    /// Offset on paper, mm (x to the right, y up: the default lies right and below).
    pub dx: f64,
    pub dy: f64,
    /// 0–100 %.
    pub transparency: u8,
}

impl Default for Shadow {
    fn default() -> Self {
        Shadow { color: [128, 128, 128], dx: 0.2, dy: -0.2, transparency: 0 }
    }
}

impl Shadow {
    pub fn sanitize(&mut self) {
        let fin = |v: f64, d: f64| if v.is_finite() { v.clamp(-1000.0, 1000.0) } else { d };
        self.dx = fin(self.dx, 0.2);
        self.dy = fin(self.dy, -0.2);
        self.transparency = self.transparency.min(100);
    }

    /// The opacity of the shadow colour (0–255).
    pub fn alpha(&self) -> u8 {
        u8::try_from(255 * u32::from(100 - self.transparency.min(100)) / 100).unwrap_or(255)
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
    /// Background of the text block, `None` for none (the default, unlike Visio).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bg: Option<Rgb>,
    /// Wrap the text at the width of the text block (on by default); off keeps each line as typed.
    pub wrap: bool,
    /// Extra space between the characters, % of the text size (negative: closer).
    #[serde(skip_serializing_if = "is_zero_f")]
    pub spacing: f64,
}

fn is_zero_f(v: &f64) -> bool {
    *v == 0.0
}

impl Default for TextStyle {
    fn default() -> Self {
        TextStyle { font: String::new(), size_pt: 10.0, color: BLACK, bold: false, italic: false, underline: false, strike: false, halign: HAlign::Center, valign: VAlign::Middle, margin: 1.0, bg: None, wrap: true, spacing: 0.0 }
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
    /// Length of dashes and gaps, % (25–400).
    pub dash_scale: f64,
    /// How dashes and open line ends finish.
    pub cap: LineCap,
    /// Line ends (lines only).
    pub begin: LineEnd,
    pub end: LineEnd,
    /// Size of the corners of rectangles and polylines, mm: their radius, or the length cut off.
    pub radius: f64,
    /// The corners are cut off (chamfers) instead of rounded.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bevel: bool,
    pub text: TextStyle,
    /// A colour gradient instead of the plain fill colour (only with a fill; its first stop is
    /// the fill colour).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gradient: Option<Gradient>,
    /// A pattern or hatch over the fill colour, which then is the background (`None`: nothing
    /// between the lines). Never together with a gradient.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<crate::pattern::Pattern>,
    /// A shadow under the shape (a group's shadow lies under all its members).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<Shadow>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            fill: Some(WHITE),
            transparency: 0,
            line: Some(BLACK),
            line_w: 0.25,
            dash: Dash::Solid,
            dash_scale: 100.0,
            cap: LineCap::Round,
            begin: LineEnd::default(),
            end: LineEnd::default(),
            radius: 0.0,
            bevel: false,
            text: TextStyle::default(),
            gradient: None,
            pattern: None,
            shadow: None,
        }
    }
}

impl Style {
    /// The default look of a new text shape: no fill, no line.
    pub fn for_text(&self) -> Style {
        Style { fill: None, line: None, gradient: None, pattern: None, ..self.clone() }
    }

    /// Whether the area shows something: a colour or a pattern.
    pub fn filled(&self) -> bool {
        self.fill.is_some() || self.pattern.is_some()
    }

    /// Without colour, gradient and pattern.
    pub fn clear_fill(&mut self) {
        self.fill = None;
        self.gradient = None;
        self.pattern = None;
    }

    /// Put pattern `kind` over the fill (`None`: take it away). The colour of a pattern already
    /// there stays; a gradient goes.
    pub fn set_pattern(&mut self, kind: Option<&str>) {
        let Some(kind) = kind else {
            self.pattern = None;
            return;
        };
        let color = self.pattern.as_ref().map_or_else(|| self.line.unwrap_or(BLACK), |p| p.color);
        self.pattern = Some(crate::pattern::Pattern { color, ..crate::pattern::Pattern::new(kind) });
        self.gradient = None;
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
        self.text.spacing = fin(self.text.spacing, -20.0, 100.0, 0.0);
        self.text.font.truncate(200);
        if let Some(g) = &mut self.gradient {
            g.sanitize();
        }
        if self.pattern.as_mut().is_some_and(|p| !p.sanitize()) {
            self.pattern = None;
        }
        if self.pattern.is_some() {
            self.gradient = None;
        }
        self.dash_scale = fin(self.dash_scale, 25.0, 400.0, 100.0);
        if let Some(sh) = &mut self.shadow {
            sh.sanitize();
        }
    }

    /// Colour and opacity (0–1) of the fill at a point given in the shape's box from its centre
    /// (`w` × `h`): the gradient's colour there, else the fill colour.
    pub fn fill_at(&self, l: P, w: f64, h: f64) -> Option<(Rgb, f64)> {
        let base = self.fill?;
        let a = f64::from(self.fill_alpha()) / 255.0;
        match &self.gradient {
            Some(g) => {
                let (c, o) = g.color_at(g.t_at(l, w, h), base);
                Some((c, a * o))
            }
            None => Some((base, a)),
        }
    }
}

/// How a colour gradient spreads over a shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GradKind {
    /// Along a straight direction ([`Gradient::angle`]).
    #[default]
    Linear,
    /// In circles around [`Gradient::origin`].
    Radial,
    /// In rectangles around [`Gradient::origin`].
    Rect,
}

/// One colour of a gradient.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GradStop {
    /// Where along the gradient, 0–1.
    pub pos: f64,
    pub color: Rgb,
    /// 0–100 %.
    pub transparency: u8,
}

impl Default for GradStop {
    fn default() -> Self {
        GradStop { pos: 0.0, color: WHITE, transparency: 0 }
    }
}

/// Most colour stops of a gradient.
pub const MAX_STOPS: usize = 10;

/// A colour gradient (Visio: Gradient Properties and Fill Gradient sections).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gradient {
    pub kind: GradKind,
    /// Linear: direction in degrees, clockwise from left to right (90 runs from top to bottom),
    /// as Visio counts it.
    pub angle: f64,
    /// Radial and rectangular: where the gradient starts, as parts of the box from its bottom
    /// left corner (0–1 across and up).
    pub origin: P,
    /// The colours along the gradient by position; the first one is drawn in the fill colour.
    pub stops: Vec<GradStop>,
    /// Where along the gradient the colours are mixed half and half, 0.05–0.95 (0.5: evenly);
    /// with more than two stops all of them move along.
    pub balance: f64,
}

impl Default for Gradient {
    fn default() -> Self {
        Gradient::two(WHITE, [47, 111, 208])
    }
}

impl Gradient {
    /// A linear gradient from top to bottom between two colours.
    pub fn two(a: Rgb, b: Rgb) -> Gradient {
        Gradient {
            kind: GradKind::Linear,
            angle: 90.0,
            origin: (0.5, 0.5),
            stops: vec![GradStop { pos: 0.0, color: a, transparency: 0 }, GradStop { pos: 1.0, color: b, transparency: 0 }],
            balance: 0.5,
        }
    }

    /// The colour at the end of the gradient.
    pub fn end_color(&self) -> Rgb {
        self.stops.last().map_or(WHITE, |s| s.color)
    }

    /// Set the colour at the end of the gradient.
    pub fn set_end_color(&mut self, c: Rgb) {
        if let Some(s) = self.stops.last_mut() {
            s.color = c;
        }
    }

    /// Bring values into safe ranges (they may come from a file): two to [`MAX_STOPS`] stops by
    /// position, positions and the origin 0–1.
    pub fn sanitize(&mut self) {
        self.angle = if self.angle.is_finite() { self.angle.rem_euclid(360.0) } else { 90.0 };
        let unit = |v: f64, d: f64| if v.is_finite() { v.clamp(0.0, 1.0) } else { d };
        self.origin = (unit(self.origin.0, 0.5), unit(self.origin.1, 0.5));
        self.balance = if self.balance.is_finite() { self.balance.clamp(0.05, 0.95) } else { 0.5 };
        self.stops.truncate(MAX_STOPS);
        for st in &mut self.stops {
            st.pos = unit(st.pos, 0.0);
            st.transparency = st.transparency.min(100);
        }
        self.stops.sort_by(|a, b| a.pos.total_cmp(&b.pos));
        match self.stops.len() {
            0 => self.stops = Gradient::default().stops,
            1 => {
                let mut end = self.stops[0];
                end.pos = 1.0;
                self.stops[0].pos = 0.0;
                self.stops.push(end);
            }
            _ => {}
        }
    }

    /// Where on the gradient (0–1) a point lies, given in the shape's box from its centre
    /// (`w` × `h`, y up).
    pub fn t_at(&self, l: P, w: f64, h: f64) -> f64 {
        let (w, h) = (w.abs().max(1e-9), h.abs().max(1e-9));
        // From the bottom left corner, as parts of the box.
        let (u, v) = (l.0 / w + 0.5, l.1 / h + 0.5);
        let t = match self.kind {
            GradKind::Linear => {
                // Clockwise on the screen is clockwise with y down: (cos a, −sin a) with y up.
                let a = self.angle.to_radians();
                let d = (a.cos(), -a.sin());
                let proj = |x: f64, y: f64| x * w * d.0 + y * h * d.1;
                let ends = [proj(0.0, 0.0), proj(1.0, 0.0), proj(0.0, 1.0), proj(1.0, 1.0)];
                let lo = ends.iter().copied().fold(f64::INFINITY, f64::min);
                let hi = ends.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                if hi - lo < 1e-12 { 0.0 } else { (proj(u, v) - lo) / (hi - lo) }
            }
            GradKind::Radial => {
                let (ox, oy) = self.origin;
                let far = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().map(|c| ((c.0 - ox) * w).hypot((c.1 - oy) * h)).fold(0.0, f64::max);
                if far < 1e-12 { 0.0 } else { ((u - ox) * w).hypot((v - oy) * h) / far }
            }
            GradKind::Rect => {
                let (ox, oy) = self.origin;
                let rx = ox.max(1.0 - ox).max(1e-9);
                let ry = oy.max(1.0 - oy).max(1e-9);
                ((u - ox).abs() / rx).max((v - oy).abs() / ry)
            }
        };
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        // The balance moves the half-and-half point: t = balance becomes 0.5.
        let b = if self.balance.is_finite() { self.balance.clamp(0.05, 0.95) } else { 0.5 };
        if t <= b { 0.5 * t / b } else { 0.5 + 0.5 * (t - b) / (1.0 - b) }
    }

    /// Colour and opacity (0–1) at `t`; the first stop is drawn in `first`.
    pub fn color_at(&self, t: f64, first: Rgb) -> (Rgb, f64) {
        let stop = |i: usize| -> (f64, Rgb, f64) {
            let s = self.stops[i];
            (s.pos, if i == 0 { first } else { s.color }, 1.0 - f64::from(s.transparency.min(100)) / 100.0)
        };
        let n = self.stops.len();
        if n == 0 {
            return (first, 1.0);
        }
        let (p0, c0, o0) = stop(0);
        if t <= p0 || n == 1 {
            return (c0, o0);
        }
        for i in 1..n {
            let (p1, c1, o1) = stop(i);
            if t <= p1 {
                let (pa, ca, oa) = stop(i - 1);
                let f = if p1 - pa < 1e-12 { 1.0 } else { (t - pa) / (p1 - pa) };
                let mix = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * f).round().clamp(0.0, 255.0) as u8;
                return ([mix(ca[0], c1[0]), mix(ca[1], c1[1]), mix(ca[2], c1[2])], oa + (o1 - oa) * f);
            }
        }
        let (_, c, o) = stop(n - 1);
        (c, o)
    }
}

/// `part` of the way from colour `a` to colour `b`.
pub fn mix(a: Rgb, b: Rgb, part: f64) -> Rgb {
    let f = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * part).round().clamp(0.0, 255.0) as u8;
    [f(a[0], b[0]), f(a[1], b[1]), f(a[2], b[2])]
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
        let mut s = Style { transparency: 250, line_w: f64::NAN, radius: -3.0, gradient: Some(Gradient { angle: f64::NAN, stops: vec![GradStop { pos: 7.0, ..GradStop::default() }], ..Gradient::default() }), ..Style::default() };
        s.text.size_pt = 0.0;
        s.sanitize();
        assert_eq!((s.transparency, s.line_w, s.radius, s.text.size_pt), (100, 0.25, 0.0, 1.0));
        assert_eq!(s.fill_alpha(), 0);
        let g = s.gradient.unwrap_or_default();
        assert_eq!((g.angle, g.stops.len(), g.stops[0].pos, g.stops[1].pos), (90.0, 2, 0.0, 1.0));
    }

    #[test]
    fn gradients_run_the_right_way() {
        // Linear, 90°: from the top (first stop) to the bottom (last stop).
        let g = Gradient::two(WHITE, BLACK);
        assert!(g.t_at((0.0, 5.0), 10.0, 10.0) < 1e-9);
        assert!((g.t_at((0.0, -5.0), 10.0, 10.0) - 1.0).abs() < 1e-9);
        assert!((g.t_at((3.0, 0.0), 10.0, 10.0) - 0.5).abs() < 1e-9);
        // 0°: from left to right.
        let g0 = Gradient { angle: 0.0, ..g.clone() };
        assert!(g0.t_at((-5.0, 2.0), 10.0, 10.0) < 1e-9);
        // The balance moves the half-and-half point.
        let gb = Gradient { balance: 0.75, ..g.clone() };
        assert!((gb.t_at((0.0, -2.5), 10.0, 10.0) - 0.5).abs() < 1e-9);
        assert!((gb.t_at((0.0, -5.0), 10.0, 10.0) - 1.0).abs() < 1e-9);
        // The first stop takes the fill colour; colours and opacity are mixed in between.
        let (c, o) = g.color_at(0.5, [200, 0, 0]);
        assert_eq!((c, o), ([100, 0, 0], 1.0));
        // Radial from the centre: 0 there, 1 in the corners.
        let r = Gradient { kind: GradKind::Radial, ..g.clone() };
        assert!(r.t_at((0.0, 0.0), 4.0, 2.0) < 1e-9);
        assert!((r.t_at((2.0, 1.0), 4.0, 2.0) - 1.0).abs() < 1e-9);
        // Rectangular from the top right corner: 1 along the left and bottom edges.
        let q = Gradient { kind: GradKind::Rect, origin: (1.0, 1.0), ..g };
        assert!(q.t_at((2.0, 1.0), 4.0, 2.0) < 1e-9);
        assert!((q.t_at((-2.0, 0.5), 4.0, 2.0) - 1.0).abs() < 1e-9);
        let s = Style { gradient: Some(q), transparency: 50, ..Style::default() };
        assert_eq!(s.fill_at((2.0, 1.0), 4.0, 2.0).map(|f| f.0), Some(WHITE));
        assert!(s.fill_at((2.0, 1.0), 4.0, 2.0).is_some_and(|f| (f.1 - 128.0 / 255.0).abs() < 1e-9));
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
    fn dash_grows_with_width_and_scale() {
        let first = |d: Dash, w: f64, k: f64| match d.segments(w, k).first() {
            Some(Seg::Dash(l)) => *l,
            _ => 0.0,
        };
        assert!(Dash::Solid.segments(1.0, 100.0).is_empty());
        assert!(first(Dash::Dashed, 1.0, 100.0) > first(Dash::Dashed, 0.25, 100.0));
        assert!((first(Dash::Dashed, 0.25, 100.0) - 3.0).abs() < 1e-9);
        assert!((first(Dash::Dashed, 1.0, 50.0) - 6.0).abs() < 1e-9, "50 % halves the dashes");
        assert_eq!(Dash::DashDotDot.segments(0.5, 100.0).len(), 6);
        assert_eq!(Dash::Dotted.segments(0.5, 100.0)[0], Seg::Dot);
        // Gaps never shrink below 1.5 line widths, so dots do not touch.
        assert!(Dash::Dotted.segments(2.0, 25.0).iter().all(|s| !matches!(s, Seg::Gap(g) if *g < 3.0)));
        for d in Dash::ALL {
            assert_eq!(Dash::from_visio(i64::from(d.visio())), d, "{d:?}");
        }
        for c in LineCap::ALL {
            assert_eq!(LineCap::from_visio(i64::from(c.visio())), c);
        }
        let mut st = Style { dash_scale: 9000.0, shadow: Some(Shadow { transparency: 200, dx: f64::NAN, ..Shadow::default() }), ..Style::default() };
        st.sanitize();
        assert_eq!(st.dash_scale, 400.0);
        assert_eq!(st.shadow.as_ref().map(|s| (s.transparency, s.dx)), Some((100, 0.2)));
        assert_eq!(Shadow { transparency: 50, ..Shadow::default() }.alpha(), 127);
    }
}
