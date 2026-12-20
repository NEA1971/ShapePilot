//! The page of a drawing and how it is shown: paper format, drawing scale and units, grid,
//! rulers and guides ([`PageSettings`], stored per drawing), and the view onto it ([`View`]: zoom
//! and position). Pure data and arithmetic, no drawing.
//!
//! Coordinates: "page mm" are millimetres on the paper, origin at the bottom left of the page,
//! y up (as in Visio). "Drawing mm" are real-world millimetres: page mm divided by the scale
//! ratio (1:100 → 1 page mm = 100 drawing mm). Units (mm, cm, m, inch) only affect display.

use serde::{Deserialize, Serialize};

/// Paper formats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaperFormat {
    A0,
    A1,
    A2,
    A3,
    #[default]
    A4,
    A5,
    Letter,
    Legal,
    /// Width and height from [`PageSettings::custom_mm`].
    Custom,
}

impl PaperFormat {
    /// All formats, in menu order.
    pub const ALL: [PaperFormat; 9] =
        [PaperFormat::A0, PaperFormat::A1, PaperFormat::A2, PaperFormat::A3, PaperFormat::A4, PaperFormat::A5, PaperFormat::Letter, PaperFormat::Legal, PaperFormat::Custom];

    /// Portrait size (width, height) in mm; `None` for [`PaperFormat::Custom`].
    pub fn portrait_mm(self) -> Option<(f32, f32)> {
        Some(match self {
            PaperFormat::A0 => (841.0, 1189.0),
            PaperFormat::A1 => (594.0, 841.0),
            PaperFormat::A2 => (420.0, 594.0),
            PaperFormat::A3 => (297.0, 420.0),
            PaperFormat::A4 => (210.0, 297.0),
            PaperFormat::A5 => (148.0, 210.0),
            PaperFormat::Letter => (215.9, 279.4),
            PaperFormat::Legal => (215.9, 355.6),
            PaperFormat::Custom => return None,
        })
    }

    /// Short name (A4, Letter …); Custom has a translated text.
    pub fn name(self) -> &'static str {
        match self {
            PaperFormat::A0 => "A0",
            PaperFormat::A1 => "A1",
            PaperFormat::A2 => "A2",
            PaperFormat::A3 => "A3",
            PaperFormat::A4 => "A4",
            PaperFormat::A5 => "A5",
            PaperFormat::Letter => "Letter",
            PaperFormat::Legal => "Legal",
            PaperFormat::Custom => "page.custom",
        }
    }
}

/// Display units.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Unit {
    #[default]
    Mm,
    Cm,
    M,
    Inch,
}

impl Unit {
    pub const ALL: [Unit; 4] = [Unit::Mm, Unit::Cm, Unit::M, Unit::Inch];

    /// Millimetres per unit.
    pub fn mm(self) -> f32 {
        match self {
            Unit::Mm => 1.0,
            Unit::Cm => 10.0,
            Unit::M => 1000.0,
            Unit::Inch => 25.4,
        }
    }

    /// The unit symbol.
    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Mm => "mm",
            Unit::Cm => "cm",
            Unit::M => "m",
            Unit::Inch => "in",
        }
    }

    /// Decimals shown for a coordinate.
    pub fn decimals(self) -> usize {
        match self {
            Unit::Mm => 1,
            Unit::Cm => 2,
            Unit::M | Unit::Inch => 3,
        }
    }
}

/// Fine, normal or coarse (grid and ruler density).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Density {
    Fine,
    #[default]
    Normal,
    Coarse,
}

impl Density {
    pub const ALL: [Density; 3] = [Density::Fine, Density::Normal, Density::Coarse];

    /// Minimum distance in screen points between grid lines.
    pub fn grid_px(self) -> f32 {
        match self {
            Density::Fine => 8.0,
            Density::Normal => 16.0,
            Density::Coarse => 32.0,
        }
    }

    /// Minimum distance in screen points between ruler labels.
    pub fn label_px(self) -> f32 {
        match self {
            Density::Fine => 40.0,
            Density::Normal => 64.0,
            Density::Coarse => 100.0,
        }
    }
}

/// Grid lines or dots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridStyle {
    #[default]
    Lines,
    Dots,
}

/// Grid settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GridSettings {
    /// Variable (adapts to the zoom) or fixed spacing.
    pub variable: bool,
    /// Density of the variable grid.
    pub density: Density,
    /// Fixed spacing (horizontal, vertical) in drawing mm.
    pub fixed_mm: (f32, f32),
    pub style: GridStyle,
    /// Line width (or dot diameter) in screen points.
    pub width: f32,
    /// Colour with transparency, RGBA (not premultiplied).
    pub color: [u8; 4],
    /// Every n-th line is a major line; 0 = none.
    pub major_every: u32,
    pub major_color: [u8; 4],
    /// Origin of the grid in drawing mm (from the page origin).
    pub origin_mm: (f32, f32),
    /// Snap to a fixed step ([`GridSettings::snap_mm`]) instead of the grid shown.
    pub snap_fixed: bool,
    /// Fixed snap step in drawing mm; 0 = no snapping to the grid.
    pub snap_mm: f32,
}

impl Default for GridSettings {
    fn default() -> Self {
        Self {
            variable: true,
            density: Density::Normal,
            fixed_mm: (5.0, 5.0),
            style: GridStyle::Lines,
            width: 1.0,
            color: [120, 140, 170, 60],
            major_every: 5,
            major_color: [90, 110, 150, 110],
            origin_mm: (0.0, 0.0),
            snap_fixed: false,
            snap_mm: 5.0,
        }
    }
}

/// Ruler settings.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RulerSettings {
    pub density: Density,
    /// Ruler zero point in drawing mm (from the page origin).
    pub zero_mm: (f32, f32),
}

/// A guide: a vertical line at x or a horizontal line at y, in page mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    pub vertical: bool,
    pub pos: f32,
}

/// A guide cross: a vertical and a horizontal guide that cross at (x, y) page mm and move together.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GuideCross {
    pub x: f32,
    pub y: f32,
}

/// A construction line: endless, through `point` (page mm) at `angle` degrees (0° = to the right,
/// counter-clockwise positive, kept in 0°..180°).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CLine {
    pub point: (f32, f32),
    pub angle: f32,
}

/// An angle in degrees brought into 0°..180° (a line has no direction).
pub fn norm_angle(a: f32) -> f32 {
    if !a.is_finite() {
        return 0.0;
    }
    let r = a.rem_euclid(180.0);
    if r >= 180.0 - 1e-4 { 0.0 } else { r }
}

impl CLine {
    pub fn new(point: (f32, f32), angle: f32) -> CLine {
        CLine { point, angle: norm_angle(angle) }
    }

    /// The line through two points; `None` when they (almost) coincide.
    pub fn through(a: (f32, f32), b: (f32, f32)) -> Option<CLine> {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        if !(dx.is_finite() && dy.is_finite()) || dx.hypot(dy) < 1e-6 {
            return None;
        }
        Some(CLine::new(a, dy.atan2(dx).to_degrees()))
    }

    /// The line a guide stands for.
    pub fn of_guide(g: &Guide) -> CLine {
        if g.vertical { CLine::new((g.pos, 0.0), 90.0) } else { CLine::new((0.0, g.pos), 0.0) }
    }

    /// Unit direction (cos, sin).
    pub fn dir(&self) -> (f32, f32) {
        let r = self.angle.to_radians();
        (r.cos(), r.sin())
    }

    /// Signed distance of `p` from the line (positive to the left of its direction).
    pub fn distance(&self, p: (f32, f32)) -> f32 {
        let (c, s) = self.dir();
        (p.1 - self.point.1) * c - (p.0 - self.point.0) * s
    }

    /// The point of the line nearest to `p`.
    pub fn project(&self, p: (f32, f32)) -> (f32, f32) {
        let (c, s) = self.dir();
        let t = (p.0 - self.point.0) * c + (p.1 - self.point.1) * s;
        (self.point.0 + t * c, self.point.1 + t * s)
    }

    /// Where two lines cross; `None` when they are parallel.
    pub fn intersect(&self, o: &CLine) -> Option<(f32, f32)> {
        let (c1, s1) = self.dir();
        let (c2, s2) = o.dir();
        let den = c1 * s2 - s1 * c2;
        if den.abs() < 1e-6 {
            return None;
        }
        let (dx, dy) = (o.point.0 - self.point.0, o.point.1 - self.point.1);
        let t = (dx * s2 - dy * c2) / den;
        let p = (self.point.0 + t * c1, self.point.1 + t * s1);
        (p.0.is_finite() && p.1.is_finite()).then_some(p)
    }

    /// The parallel line at signed distance `d` (positive to the left).
    pub fn offset(&self, d: f32) -> CLine {
        let (c, s) = self.dir();
        CLine { point: (self.point.0 - s * d, self.point.1 + c * d), angle: self.angle }
    }
}

/// The bisector of two lines that lies nearer to `near`; for parallel lines the middle line.
pub fn bisector(a: &CLine, b: &CLine, near: (f32, f32)) -> CLine {
    match a.intersect(b) {
        Some(p) => {
            let m = (a.angle + b.angle) / 2.0;
            let one = CLine::new(p, m);
            let two = CLine::new(p, m + 90.0);
            if one.distance(near).abs() <= two.distance(near).abs() { one } else { two }
        }
        None => a.offset(a.distance(b.point) / 2.0),
    }
}

/// Numbers typed by the user: separated by `;` or spaces (in English also `,`), decimal comma
/// in German, a trailing `°` is ignored. `None` when something is not a number.
pub fn parse_numbers(text: &str, german: bool) -> Option<Vec<f32>> {
    let text = text.replace('°', " ");
    let seps: &[char] = if german { &[';', ' ', '\t'] } else { &[';', ' ', '\t', ','] };
    let mut out = Vec::new();
    for tok in text.split(seps).filter(|t| !t.is_empty()) {
        let tok = if german { tok.replace(',', ".") } else { tok.to_string() };
        let v: f32 = tok.parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        out.push(v);
    }
    Some(out)
}

/// Everything about a page that is stored with a drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageSettings {
    pub format: PaperFormat,
    pub landscape: bool,
    /// Size of a custom format (width, height) in mm, before `landscape` is applied.
    pub custom_mm: (f32, f32),
    /// Drawing scale page : drawing, e.g. (1, 100) for 1:100.
    pub scale: (f32, f32),
    pub unit: Unit,
    pub grid: GridSettings,
    pub ruler: RulerSettings,
    pub guides: Vec<Guide>,
    /// Guide crosses.
    pub crosses: Vec<GuideCross>,
    /// Construction lines.
    pub clines: Vec<CLine>,
    /// Colour of the construction lines, RGBA (not premultiplied).
    pub cline_color: [u8; 4],
    /// Layout und Linienführung: connectors around shapes, crossings.
    pub routing: crate::route::Routing,
    /// The page's layers.
    #[serde(skip_serializing_if = "crate::sheet::Layers::is_empty")]
    pub layers: crate::sheet::Layers,
    /// Named views of this page (shown elsewhere by viewports).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<NamedView>,
    /// What lies behind the page: a picture (also a PDF page) or a background sheet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
    /// Not 0: this page is a background sheet (Hintergrundblatt) with this id, unique in the
    /// drawing; it is not printed on its own and lies behind pages that choose it.
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub bg_sheet: u64,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// The background of a page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Background {
    /// A picture (a PDF page is read in as one).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<crate::media::Picture>,
    /// A background sheet ([`PageSettings::bg_sheet`]), 0 for none.
    #[serde(skip_serializing_if = "is_zero_u64")]
    pub sheet: u64,
    /// Lower left corner of the picture on the page (mm), before turning.
    pub at: (f64, f64),
    /// Size of the picture on the page (mm), before turning.
    pub size: (f64, f64),
    /// Quarter turns to the left (0 … 3).
    pub turn: u8,
    /// 0 … 1.
    pub opacity: f32,
    /// Printed and in PDF.
    pub print: bool,
    /// The file it came from (for display), and the PDF page (1 = first).
    pub file: String,
    pub pdf_page: u32,
    /// Size of the source in mm (a PDF page, or a picture at its resolution): Originalgröße.
    pub natural: (f64, f64),
}

impl Default for Background {
    fn default() -> Self {
        Background { picture: None, sheet: 0, at: (0.0, 0.0), size: (100.0, 100.0), turn: 0, opacity: 1.0, print: true, file: String::new(), pdf_page: 0, natural: (100.0, 100.0) }
    }
}

impl Background {
    /// The picture's box on the page as (centre, width, height, angle in degrees): turned a
    /// quarter, its width and height swap on the page.
    pub fn placement(&self) -> ((f64, f64), f64, f64, f64) {
        let (w, h) = self.size;
        let turned = self.turn % 2 == 1;
        let (pw, ph) = if turned { (h, w) } else { (w, h) };
        ((self.at.0 + pw / 2.0, self.at.1 + ph / 2.0), w, h, f64::from(self.turn % 4) * 90.0)
    }

    /// The box it takes on the page (x0, y0, x1, y1).
    pub fn page_box(&self) -> (f64, f64, f64, f64) {
        let ((cx, cy), w, h, _) = self.placement();
        let (pw, ph) = if self.turn % 2 == 1 { (h, w) } else { (w, h) };
        (cx - pw / 2.0, cy - ph / 2.0, cx + pw / 2.0, cy + ph / 2.0)
    }

    /// Fitted into a page of `size` mm, centred, without distorting.
    pub fn fit(&mut self, size: (f32, f32)) {
        let (nw, nh) = if self.turn % 2 == 1 { (self.natural.1, self.natural.0) } else { self.natural };
        let (pw, ph) = (f64::from(size.0), f64::from(size.1));
        let k = (pw / nw.max(1e-6)).min(ph / nh.max(1e-6));
        self.size = (self.natural.0 * k, self.natural.1 * k);
        self.at = ((pw - nw * k) / 2.0, (ph - nh * k) / 2.0);
    }

    /// Originalgröße, centred on a page of `size` mm.
    pub fn original(&mut self, size: (f32, f32)) {
        self.size = self.natural;
        let (bw, bh) = if self.turn % 2 == 1 { (self.natural.1, self.natural.0) } else { self.natural };
        self.at = ((f64::from(size.0) - bw) / 2.0, (f64::from(size.1) - bh) / 2.0);
    }

    /// Scale by `k` around page point `p`.
    pub fn scale_about(&mut self, p: (f64, f64), k: f64) {
        if !(k.is_finite() && k > 0.0) {
            return;
        }
        self.at = (p.0 + (self.at.0 - p.0) * k, p.1 + (self.at.1 - p.1) * k);
        self.size = (self.size.0 * k, self.size.1 * k);
    }

    /// Bring values into safe ranges (they may come from a file).
    pub fn sanitize(&mut self) {
        let ok = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
        self.at = (ok(self.at.0, -1e5, 1e5, 0.0), ok(self.at.1, -1e5, 1e5, 0.0));
        self.size = (ok(self.size.0, 0.1, 1e5, 100.0), ok(self.size.1, 0.1, 1e5, 100.0));
        self.natural = (ok(self.natural.0, 0.1, 1e5, 100.0), ok(self.natural.1, 0.1, 1e5, 100.0));
        self.turn %= 4;
        self.opacity = if self.opacity.is_finite() { self.opacity.clamp(0.0, 1.0) } else { 1.0 };
        self.file = self.file.chars().take(300).collect();
        if let Some(p) = &mut self.picture {
            p.sanitize();
        }
    }
}

/// A named view of a page: the whole page or a part of it, shown by viewports on other pages.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NamedView {
    /// Unique in the drawing; viewports refer to it.
    pub id: u64,
    pub name: String,
    /// The part shown (x0, y0, x1, y1 in page mm); `None`: the whole page, whatever its size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<[f64; 4]>,
}

impl NamedView {
    /// The part shown on a page of `size` mm (x0, y0, x1, y1), never empty.
    pub fn rect(&self, size: (f32, f32)) -> (f64, f64, f64, f64) {
        let r = match self.area {
            Some([x0, y0, x1, y1]) if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) => (x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)),
            _ => (0.0, 0.0, f64::from(size.0), f64::from(size.1)),
        };
        (r.0, r.1, r.2.max(r.0 + 0.1), r.3.max(r.1 + 0.1))
    }
}

impl Default for PageSettings {
    fn default() -> Self {
        Self {
            format: PaperFormat::A4,
            landscape: true,
            custom_mm: (300.0, 200.0),
            scale: (1.0, 1.0),
            unit: Unit::Mm,
            grid: GridSettings::default(),
            ruler: RulerSettings::default(),
            guides: Vec::new(),
            crosses: Vec::new(),
            clines: Vec::new(),
            cline_color: [180, 40, 160, 210],
            routing: crate::route::Routing::default(),
            layers: crate::sheet::Layers::default(),
            views: Vec::new(),
            background: None,
            bg_sheet: 0,
        }
    }
}

/// Scale presets (page, drawing) offered in the page setup.
pub const SCALES: &[(f32, f32)] = &[
    (1.0, 1.0),
    (1.0, 2.0),
    (1.0, 5.0),
    (1.0, 10.0),
    (1.0, 20.0),
    (1.0, 50.0),
    (1.0, 100.0),
    (1.0, 200.0),
    (1.0, 500.0),
    (1.0, 1000.0),
    (2.0, 1.0),
    (5.0, 1.0),
    (10.0, 1.0),
];

fn finite_pos(v: f32, fallback: f32) -> f32 {
    if v.is_finite() && v > 0.0 { v } else { fallback }
}

impl PageSettings {
    /// Page size (width, height) in page mm, orientation applied.
    pub fn size_mm(&self) -> (f32, f32) {
        let (w, h) = self.format.portrait_mm().unwrap_or((finite_pos(self.custom_mm.0, 210.0), finite_pos(self.custom_mm.1, 297.0)));
        let (w, h) = (w.clamp(10.0, 100_000.0), h.clamp(10.0, 100_000.0));
        let (short, long) = (w.min(h), w.max(h));
        if self.format == PaperFormat::Custom {
            if self.landscape { (w.max(h), w.min(h)) } else { (w, h) }
        } else if self.landscape {
            (long, short)
        } else {
            (short, long)
        }
    }

    /// Page mm per drawing mm (1:100 → 0.01).
    pub fn ratio(&self) -> f32 {
        let (p, d) = (finite_pos(self.scale.0, 1.0), finite_pos(self.scale.1, 1.0));
        (p / d).clamp(1e-6, 1e6)
    }

    /// Drawing mm of a page-mm length.
    pub fn to_drawing(&self, page_mm: f32) -> f32 {
        page_mm / self.ratio()
    }

    /// Page mm of a drawing-mm length.
    pub fn to_page(&self, drawing_mm: f32) -> f32 {
        drawing_mm * self.ratio()
    }

    /// "1:100" or "2:1".
    pub fn scale_text(&self) -> String {
        format!("{}:{}", trim_num(self.scale.0), trim_num(self.scale.1))
    }

    /// Bring stored values into safe ranges (they may come from an edited or old file).
    pub fn sanitize(&mut self) {
        if let Some(b) = &mut self.background {
            b.sanitize();
        }
        let g = &mut self.grid;
        g.fixed_mm = (finite_pos(g.fixed_mm.0, 5.0).clamp(0.01, 1e7), finite_pos(g.fixed_mm.1, 5.0).clamp(0.01, 1e7));
        g.width = finite_pos(g.width, 1.0).clamp(0.5, 4.0);
        g.major_every = g.major_every.min(100);
        g.snap_mm = if g.snap_mm.is_finite() { g.snap_mm.clamp(0.0, 1e7) } else { 5.0 };
        let fin = |v: f32| if v.is_finite() { v.clamp(-1e9, 1e9) } else { 0.0 };
        g.origin_mm = (fin(g.origin_mm.0), fin(g.origin_mm.1));
        self.ruler.zero_mm = (fin(self.ruler.zero_mm.0), fin(self.ruler.zero_mm.1));
        self.scale = (finite_pos(self.scale.0, 1.0).clamp(1e-3, 1e6), finite_pos(self.scale.1, 1.0).clamp(1e-3, 1e6));
        self.custom_mm = (finite_pos(self.custom_mm.0, 300.0).clamp(10.0, 100_000.0), finite_pos(self.custom_mm.1, 200.0).clamp(10.0, 100_000.0));
        self.guides.retain(|g| g.pos.is_finite());
        self.guides.truncate(500);
        self.crosses.retain(|c| c.x.is_finite() && c.y.is_finite());
        self.crosses.truncate(500);
        self.clines.retain(|l| l.point.0.is_finite() && l.point.1.is_finite() && l.angle.is_finite());
        for l in &mut self.clines {
            l.angle = norm_angle(l.angle);
        }
        self.clines.truncate(500);
    }

    /// As JSON for storage.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// From stored JSON; `None` when it cannot be read.
    pub fn from_json(text: &str) -> Option<PageSettings> {
        let mut p: PageSettings = serde_json::from_str(text).ok()?;
        p.sanitize();
        Some(p)
    }

    /// Grid spacing (x, y) in page mm at `zoom` screen points per page mm.
    pub fn grid_step_page(&self, zoom: f32) -> (f32, f32) {
        if self.grid.variable {
            let s = nice_step(self.grid.density.grid_px(), zoom, self.ratio(), self.unit);
            (s, s)
        } else {
            (self.to_page(self.grid.fixed_mm.0), self.to_page(self.grid.fixed_mm.1))
        }
    }

    /// The step snapping to the grid uses (page mm), `None` when it is switched off: the grid shown,
    /// or a fixed step while the grid shown keeps adapting to the zoom.
    pub fn snap_step_page(&self, zoom: f32) -> Option<(f32, f32)> {
        if !self.grid.snap_fixed {
            return Some(self.grid_step_page(zoom));
        }
        (self.grid.snap_mm > 0.0).then(|| {
            let s = self.to_page(self.grid.snap_mm);
            (s, s)
        })
    }

    /// Grid origin in page mm.
    pub fn grid_origin_page(&self) -> (f32, f32) {
        (self.to_page(self.grid.origin_mm.0), self.to_page(self.grid.origin_mm.1))
    }

    /// Ruler zero in page mm.
    pub fn ruler_zero_page(&self) -> (f32, f32) {
        (self.to_page(self.ruler.zero_mm.0), self.to_page(self.ruler.zero_mm.1))
    }

    /// Page mm of a coordinate the user typed (display units, from the ruler zero).
    pub fn from_shown(&self, v: f32, axis_y: bool) -> f32 {
        let zero = if axis_y { self.ruler.zero_mm.1 } else { self.ruler.zero_mm.0 };
        self.to_page(v * self.unit.mm() + zero)
    }

    /// A coordinate as shown to the user: page mm → drawing units relative to the ruler zero.
    pub fn show_coord(&self, page_mm: f32, axis_y: bool) -> f32 {
        let zero = if axis_y { self.ruler.zero_mm.1 } else { self.ruler.zero_mm.0 };
        (self.to_drawing(page_mm) - zero) / self.unit.mm()
    }
}

/// `1`, `2.5`, `100` (no trailing zeros).
pub fn trim_num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-0" { "0".to_string() } else { s.to_string() }
}

/// The smallest step of 1, 2 or 5 × 10ⁿ display units whose length on screen is at least
/// `min_px`, as page mm.
pub fn nice_step(min_px: f32, zoom: f32, ratio: f32, unit: Unit) -> f32 {
    // Page mm per display unit.
    let unit_page = unit.mm() * ratio;
    let px_per_unit = zoom * unit_page;
    if !(px_per_unit.is_finite() && px_per_unit > 0.0 && min_px > 0.0) {
        return unit_page.max(1e-6);
    }
    let need = min_px / px_per_unit; // in display units
    let mut p = 10f32.powf(need.log10().floor());
    for _ in 0..4 {
        for m in [1.0, 2.0, 5.0] {
            let s = m * p;
            if s >= need * 0.999 {
                return s * unit_page;
            }
        }
        p *= 10.0;
    }
    need * unit_page
}

/// Indices `i` with `origin + i·step` inside `[lo, hi]`, at most `cap` of them; `None` if there
/// would be more (too dense to draw) or the step is unusable.
pub fn line_range(origin: f32, step: f32, lo: f32, hi: f32, cap: i64) -> Option<(i64, i64)> {
    if !(step.is_finite() && step > 0.0 && lo.is_finite() && hi.is_finite() && origin.is_finite()) {
        return None;
    }
    let a = ((lo - origin) / step).ceil();
    let b = ((hi - origin) / step).floor();
    if !(a.is_finite() && b.is_finite()) || b - a > cap as f32 {
        return None;
    }
    Some((a as i64, b as i64))
}

/// Snap `v` to the nearest `origin + i·step`.
pub fn snap_to_step(v: f32, origin: f32, step: f32) -> f32 {
    if !(step.is_finite() && step > 0.0) {
        return v;
    }
    origin + ((v - origin) / step).round() * step
}

/// Seite drehen (1.15.4): where page point `p` of a page `size` (width, height) lies after the
/// page is turned a quarter to the left (`left`) or to the right.
pub fn turned_point(size: (f32, f32), left: bool, p: (f32, f32)) -> (f32, f32) {
    if left { (size.1 - p.1, p.0) } else { (p.1, size.0 - p.0) }
}

impl PageSettings {
    /// Turn the page a quarter to the left or right: width and height swap (orientation, or the
    /// custom size), guides, guide crosses, construction lines, named views and a background
    /// picture turn along. Shapes are turned by the caller ([`turned_point`]).
    pub fn turn_quarter(&mut self, left: bool) {
        let size = self.size_mm();
        let pt = |p: (f32, f32)| turned_point(size, left, p);
        let want = (size.1, size.0);
        if self.format == PaperFormat::Custom {
            self.custom_mm = want;
            self.landscape = false;
        } else {
            self.landscape = !self.landscape;
        }
        if (self.size_mm().0 - want.0).abs() > 0.01 || (self.size_mm().1 - want.1).abs() > 0.01 {
            self.format = PaperFormat::Custom;
            self.custom_mm = want;
            self.landscape = false;
        }
        for g in &mut self.guides {
            // A vertical guide x = pos becomes horizontal, and the other way round.
            g.pos = match (g.vertical, left) {
                (true, true) => g.pos,
                (false, true) => size.1 - g.pos,
                (true, false) => size.0 - g.pos,
                (false, false) => g.pos,
            };
            g.vertical = !g.vertical;
        }
        for c in &mut self.crosses {
            let q = pt((c.x, c.y));
            c.x = q.0;
            c.y = q.1;
        }
        for l in &mut self.clines {
            *l = CLine::new(pt(l.point), l.angle + if left { 90.0 } else { -90.0 });
        }
        for v in &mut self.views {
            if let Some([x0, y0, x1, y1]) = v.area {
                let a = pt((x0 as f32, y0 as f32));
                let b = pt((x1 as f32, y1 as f32));
                v.area = Some([f64::from(a.0.min(b.0)), f64::from(a.1.min(b.1)), f64::from(a.0.max(b.0)), f64::from(a.1.max(b.1))]);
            }
        }
        if let Some(b) = &mut self.background
            && b.picture.is_some()
        {
            let (c, _, _, _) = b.placement();
            let c = pt((c.0 as f32, c.1 as f32));
            b.turn = (b.turn + if left { 1 } else { 3 }) % 4;
            let (w, h) = b.size;
            let (pw, ph) = if b.turn % 2 == 1 { (h, w) } else { (w, h) };
            b.at = (f64::from(c.0) - pw / 2.0, f64::from(c.1) - ph / 2.0);
        }
    }
}

/// Screen points per page mm at 100 % (96 dpi: 1 mm = 3.78 points).
pub const ZOOM_100: f32 = 96.0 / 25.4;

/// Zoom limits in screen points per page mm.
pub const ZOOM_MIN: f32 = 0.02;
pub const ZOOM_MAX: f32 = 400.0;

/// The view onto the page: which page point is at the centre of the canvas, and the zoom.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Page mm at the centre of the canvas.
    pub center: (f32, f32),
    /// Screen points per page mm.
    pub zoom: f32,
    /// Ansicht drehen: quarter turns clockwise on screen (0–3); print and export ignore it.
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub turn: u8,
}

fn is_zero_u8(v: &u8) -> bool {
    *v == 0
}

impl Default for View {
    fn default() -> Self {
        Self { center: (148.5, 105.0), zoom: ZOOM_100, turn: 0 }
    }
}

impl View {
    /// A screen offset turned by the view's quarter turns (clockwise).
    fn turned(&self, d: (f32, f32)) -> (f32, f32) {
        match self.turn % 4 {
            1 => (-d.1, d.0),
            2 => (-d.0, -d.1),
            3 => (d.1, -d.0),
            _ => d,
        }
    }

    /// A screen offset turned back.
    fn unturned(&self, d: (f32, f32)) -> (f32, f32) {
        match self.turn % 4 {
            1 => (d.1, -d.0),
            2 => (-d.0, -d.1),
            3 => (-d.1, d.0),
            _ => d,
        }
    }

    /// Screen position of page point `p` in a canvas centred at `canvas_center`.
    pub fn to_screen(&self, canvas_center: (f32, f32), p: (f32, f32)) -> (f32, f32) {
        let d = self.turned(((p.0 - self.center.0) * self.zoom, -(p.1 - self.center.1) * self.zoom));
        (canvas_center.0 + d.0, canvas_center.1 + d.1)
    }

    /// Page point under screen position `s`.
    pub fn to_page(&self, canvas_center: (f32, f32), s: (f32, f32)) -> (f32, f32) {
        let z = self.zoom.max(ZOOM_MIN);
        let d = self.unturned((s.0 - canvas_center.0, s.1 - canvas_center.1));
        (self.center.0 + d.0 / z, self.center.1 - d.1 / z)
    }

    /// Whether the view is turned by a quarter (page x runs up or down on screen).
    pub fn sideways(&self) -> bool {
        self.turn % 2 == 1
    }

    /// The angle of the page's x axis on screen in radians (0, or a quarter turn clockwise …).
    pub fn screen_angle(&self) -> f32 {
        f32::from(self.turn % 4) * std::f32::consts::FRAC_PI_2
    }

    /// A page line (vertical: x = `pos`, else y = `pos`) on screen: whether it runs vertically
    /// there, and its screen x (vertical) or y.
    pub fn line_on_screen(&self, canvas_center: (f32, f32), vertical: bool, pos: f32) -> (bool, f32) {
        let s = if vertical { self.to_screen(canvas_center, (pos, self.center.1)) } else { self.to_screen(canvas_center, (self.center.0, pos)) };
        let up = vertical != self.sideways();
        (up, if up { s.0 } else { s.1 })
    }

    /// The page area seen in a screen rectangle (left, top, right, bottom): lowest and highest
    /// page x and y.
    pub fn page_bounds(&self, canvas_center: (f32, f32), r: (f32, f32, f32, f32)) -> ((f32, f32), (f32, f32)) {
        let c = [self.to_page(canvas_center, (r.0, r.1)), self.to_page(canvas_center, (r.2, r.1)), self.to_page(canvas_center, (r.0, r.3)), self.to_page(canvas_center, (r.2, r.3))];
        let lo = (c.iter().map(|p| p.0).fold(f32::INFINITY, f32::min), c.iter().map(|p| p.1).fold(f32::INFINITY, f32::min));
        let hi = (c.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max), c.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max));
        (lo, hi)
    }

    /// Zoom by `factor`, keeping the page point under screen position `anchor` in place.
    pub fn zoom_at(&mut self, canvas_center: (f32, f32), anchor: (f32, f32), factor: f32) {
        if !(factor.is_finite() && factor > 0.0) {
            return;
        }
        let before = self.to_page(canvas_center, anchor);
        self.zoom = (self.zoom * factor).clamp(ZOOM_MIN, ZOOM_MAX);
        let after = self.to_page(canvas_center, anchor);
        self.center = (self.center.0 + before.0 - after.0, self.center.1 + before.1 - after.1);
    }

    /// Move the view by a screen distance (dragging the page along).
    pub fn pan(&mut self, dx: f32, dy: f32) {
        let z = self.zoom.max(ZOOM_MIN);
        let (dx, dy) = self.unturned((dx, dy));
        if dx.is_finite() && dy.is_finite() {
            self.center = (self.center.0 - dx / z, self.center.1 + dy / z);
        }
    }

    /// Fit a page of `size` page mm into a canvas of `canvas` points with `margin`, centred.
    pub fn fit(canvas: (f32, f32), size: (f32, f32), margin: f32, width_only: bool) -> View {
        let (w, h) = ((canvas.0 - 2.0 * margin).max(10.0), (canvas.1 - 2.0 * margin).max(10.0));
        let zx = w / size.0.max(1.0);
        let zoom = if width_only { zx } else { zx.min(h / size.1.max(1.0)) };
        View { center: (size.0 / 2.0, size.1 / 2.0), zoom: zoom.clamp(ZOOM_MIN, ZOOM_MAX), turn: 0 }
    }

    /// [`View::fit`] keeping the quarter turns `turn` (a sideways view fits the page across).
    pub fn fit_turned(canvas: (f32, f32), size: (f32, f32), margin: f32, width_only: bool, turn: u8) -> View {
        let seen = if turn % 2 == 1 { (size.1, size.0) } else { size };
        let mut v = View::fit(canvas, seen, margin, width_only);
        v.center = (size.0 / 2.0, size.1 / 2.0);
        v.turn = turn % 4;
        v
    }

    /// Zoom in percent (100 % = real size).
    pub fn percent(&self) -> f32 {
        self.zoom / ZOOM_100 * 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turning_the_page() {
        let mut p = PageSettings::default();
        let (w, h) = p.size_mm();
        p.guides.push(Guide { vertical: true, pos: 20.0 });
        p.guides.push(Guide { vertical: false, pos: 30.0 });
        p.crosses.push(GuideCross { x: 10.0, y: 5.0 });
        p.clines.push(CLine::new((0.0, 0.0), 0.0));
        p.views.push(NamedView { id: 1, name: "A".into(), area: Some([0.0, 0.0, 40.0, 10.0]) });
        p.turn_quarter(true);
        assert_eq!(p.size_mm(), (h, w));
        assert_eq!((p.guides[0].vertical, p.guides[0].pos), (false, 20.0));
        assert_eq!((p.guides[1].vertical, p.guides[1].pos), (true, h - 30.0));
        assert_eq!((p.crosses[0].x, p.crosses[0].y), (h - 5.0, 10.0));
        assert!((p.clines[0].angle - 90.0).abs() < 1e-4);
        assert_eq!(p.views[0].area, Some([f64::from(h - 10.0), 0.0, f64::from(h), 40.0]));
        // Right again: back where it was.
        p.turn_quarter(false);
        assert_eq!(p.size_mm(), (w, h));
        assert_eq!((p.guides[0].vertical, p.guides[0].pos), (true, 20.0));
        assert_eq!((p.guides[1].vertical, p.guides[1].pos), (false, 30.0));
        assert!((p.crosses[0].x - 10.0).abs() < 1e-4 && (p.crosses[0].y - 5.0).abs() < 1e-4);
        // A custom size swaps.
        let mut c = PageSettings { format: PaperFormat::Custom, custom_mm: (300.0, 100.0), ..PageSettings::default() };
        c.turn_quarter(false);
        assert_eq!(c.size_mm(), (100.0, 300.0));
        assert_eq!(turned_point((300.0, 100.0), false, (300.0, 0.0)), (0.0, 0.0));
    }

    #[test]
    fn turned_views_go_both_ways() {
        for turn in 0..4 {
            let v = View { center: (50.0, 40.0), zoom: 2.0, turn };
            let s = v.to_screen((300.0, 200.0), (70.0, 45.0));
            let p = v.to_page((300.0, 200.0), s);
            assert!((p.0 - 70.0).abs() < 1e-3 && (p.1 - 45.0).abs() < 1e-3, "turn {turn}: {p:?}");
        }
        // A quarter turn clockwise: page right goes down on screen, page up goes right.
        let v = View { center: (0.0, 0.0), zoom: 1.0, turn: 1 };
        assert_eq!(v.to_screen((0.0, 0.0), (10.0, 0.0)), (0.0, 10.0));
        assert_eq!(v.to_screen((0.0, 0.0), (0.0, 10.0)), (10.0, 0.0));
        assert_eq!(v.line_on_screen((0.0, 0.0), true, 5.0), (false, 5.0));
        let mut m = v;
        m.pan(0.0, 10.0);
        assert!((m.center.0 + 10.0).abs() < 1e-4, "{m:?}");
        let f = View::fit_turned((400.0, 200.0), (100.0, 400.0), 0.0, false, 1);
        assert!((f.zoom - 1.0).abs() < 1e-4 && f.turn == 1);
    }

    #[test]
    fn sizes_and_orientation() {
        let mut p = PageSettings::default();
        assert_eq!(p.size_mm(), (297.0, 210.0));
        p.landscape = false;
        assert_eq!(p.size_mm(), (210.0, 297.0));
        p.format = PaperFormat::Custom;
        p.custom_mm = (500.0, 100.0);
        assert_eq!(p.size_mm(), (500.0, 100.0));
        p.landscape = true;
        assert_eq!(p.size_mm(), (500.0, 100.0));
        p.custom_mm = (100.0, 500.0);
        assert_eq!(p.size_mm(), (500.0, 100.0));
    }

    #[test]
    fn scale_converts() {
        let mut p = PageSettings::default();
        p.scale = (1.0, 100.0);
        assert!((p.to_drawing(10.0) - 1000.0).abs() < 1e-3);
        assert!((p.to_page(1000.0) - 10.0).abs() < 1e-4);
        assert_eq!(p.scale_text(), "1:100");
        p.unit = Unit::M;
        assert!((p.show_coord(10.0, false) - 1.0).abs() < 1e-4);
        p.ruler.zero_mm = (500.0, 0.0);
        assert!((p.show_coord(10.0, false) - 0.5).abs() < 1e-4);
    }

    #[test]
    fn nice_steps_are_1_2_5() {
        // 1 page mm = 4 points; 16 points needed → 4 mm → step 5 mm.
        assert!((nice_step(16.0, 4.0, 1.0, Unit::Mm) - 5.0).abs() < 1e-4);
        assert!((nice_step(16.0, 16.0, 1.0, Unit::Mm) - 1.0).abs() < 1e-4);
        assert!((nice_step(16.0, 1.0, 1.0, Unit::Mm) - 20.0).abs() < 1e-3);
        // 1:100, metres: 1 m = 10 page mm = 40 points at zoom 4; 16 points need 0.4 m → 0.5 m = 5 page mm.
        assert!((nice_step(16.0, 4.0, 0.01, Unit::M) - 5.0).abs() < 1e-3);
        assert!(nice_step(16.0, f32::NAN, 1.0, Unit::Mm) > 0.0);
    }

    #[test]
    fn fixed_snap_step_or_off() {
        let mut p = PageSettings::default();
        assert_eq!(p.snap_step_page(4.0), Some(p.grid_step_page(4.0)));
        p.grid.snap_fixed = true;
        p.grid.snap_mm = 2.5;
        let s = p.snap_step_page(4.0).unwrap_or((0.0, 0.0));
        assert!((s.0 - p.to_page(2.5)).abs() < 1e-6 && s.0 == s.1);
        assert_eq!(p.snap_step_page(0.5).map(|s| s.0), Some(s.0), "independent of the zoom");
        p.grid.snap_mm = 0.0;
        assert_eq!(p.snap_step_page(4.0), None);
        p.grid.snap_mm = f32::NAN;
        p.sanitize();
        assert_eq!(p.grid.snap_mm, 5.0);
    }

    #[test]
    fn grid_reaches_beyond_the_page_evenly() {
        // 10 mm steps from the origin cover -15..312 with whole steps, no partial cell at the page edge.
        let (a, b) = line_range(0.0, 10.0, -15.0, 312.0, 1000).unwrap();
        assert_eq!((a, b), (-1, 31));
        assert!(line_range(0.0, 0.001, 0.0, 1000.0, 1000).is_none());
        assert!(line_range(0.0, 0.0, 0.0, 1.0, 10).is_none());
    }

    #[test]
    fn snapping() {
        assert_eq!(snap_to_step(12.4, 0.0, 5.0), 10.0);
        assert_eq!(snap_to_step(12.6, 0.0, 5.0), 15.0);
        assert_eq!(snap_to_step(12.6, 1.0, 5.0), 11.0);
        assert_eq!(snap_to_step(3.0, 0.0, 0.0), 3.0);
    }

    #[test]
    fn view_round_trip_and_zoom_anchor() {
        let mut v = View { center: (100.0, 50.0), zoom: 2.0, turn: 0 };
        let c = (400.0, 300.0);
        let p = (130.0, 70.0);
        let s = v.to_screen(c, p);
        let q = v.to_page(c, s);
        assert!((q.0 - p.0).abs() < 1e-3 && (q.1 - p.1).abs() < 1e-3);
        v.zoom_at(c, s, 3.0);
        let s2 = v.to_screen(c, p);
        assert!((s2.0 - s.0).abs() < 1e-2 && (s2.1 - s.1).abs() < 1e-2, "anchor stays put");
        v.zoom_at(c, s, 1e9);
        assert_eq!(v.zoom, ZOOM_MAX);
        let f = View::fit((1000.0, 800.0), (297.0, 210.0), 20.0, false);
        assert!((f.zoom - 960.0 / 297.0).abs() < 1e-3);
    }

    #[test]
    fn construction_line_geometry() {
        let l = CLine::through((0.0, 0.0), (10.0, 10.0)).unwrap();
        assert!((l.angle - 45.0).abs() < 1e-3);
        assert!(CLine::through((1.0, 1.0), (1.0, 1.0)).is_none());
        assert!((CLine::new((0.0, 0.0), -90.0).angle - 90.0).abs() < 1e-4);
        assert!((CLine::new((0.0, 0.0), 359.99999).angle).abs() < 1e-3);
        let h = CLine::new((0.0, 5.0), 0.0);
        let v = CLine::new((3.0, 0.0), 90.0);
        let p = h.intersect(&v).unwrap();
        assert!((p.0 - 3.0).abs() < 1e-4 && (p.1 - 5.0).abs() < 1e-4);
        assert!(h.intersect(&CLine::new((0.0, 9.0), 180.0)).is_none());
        assert!((h.distance((2.0, 8.0)) - 3.0).abs() < 1e-4);
        let o = h.offset(h.distance((2.0, 8.0)));
        assert!(o.distance((7.0, 8.0)).abs() < 1e-4);
        let q = l.project((10.0, 0.0));
        assert!((q.0 - 5.0).abs() < 1e-4 && (q.1 - 5.0).abs() < 1e-4);
        // Bisector of x and y axes near (5, 4): the 45° one.
        let b = bisector(&CLine::new((0.0, 0.0), 0.0), &CLine::new((0.0, 0.0), 90.0), (5.0, 4.0));
        assert!((b.angle - 45.0).abs() < 1e-3);
        let b = bisector(&CLine::new((0.0, 0.0), 0.0), &CLine::new((0.0, 0.0), 90.0), (-5.0, 4.0));
        assert!((b.angle - 135.0).abs() < 1e-3);
        // Parallel lines: the middle.
        let m = bisector(&h, &CLine::new((0.0, 9.0), 0.0), (0.0, 0.0));
        assert!((m.distance((0.0, 7.0))).abs() < 1e-4);
        let g = CLine::of_guide(&Guide { vertical: true, pos: 4.0 });
        assert!((g.angle - 90.0).abs() < 1e-4 && g.distance((4.0, 100.0)).abs() < 1e-3);
    }

    #[test]
    fn typed_numbers() {
        assert_eq!(parse_numbers("12,5; 30", true), Some(vec![12.5, 30.0]));
        assert_eq!(parse_numbers("12.5 30", false), Some(vec![12.5, 30.0]));
        assert_eq!(parse_numbers("12.5,30", false), Some(vec![12.5, 30.0]));
        assert_eq!(parse_numbers("45°", true), Some(vec![45.0]));
        assert_eq!(parse_numbers("x", true), None);
        assert_eq!(parse_numbers("  ", true), Some(vec![]));
        let mut p = PageSettings::default();
        p.scale = (1.0, 100.0);
        p.unit = Unit::M;
        p.ruler.zero_mm = (1000.0, 0.0);
        assert!((p.from_shown(2.0, false) - 30.0).abs() < 1e-3);
        assert!((p.show_coord(p.from_shown(2.0, false), false) - 2.0).abs() < 1e-4);
    }

    #[test]
    fn json_round_trip_and_sanitize() {
        let mut p = PageSettings::default();
        p.scale = (1.0, 50.0);
        p.guides.push(Guide { vertical: true, pos: 42.0 });
        p.clines.push(CLine::new((1.0, 2.0), 30.0));
        p.crosses.push(GuideCross { x: 3.0, y: 4.0 });
        p.grid.style = GridStyle::Dots;
        let q = PageSettings::from_json(&p.to_json()).unwrap();
        assert_eq!(p, q);
        let r = PageSettings::from_json(r#"{"scale":[0,-3],"grid":{"width":99}}"#).unwrap();
        assert_eq!(r.scale, (1.0, 1.0));
        assert_eq!(r.grid.width, 4.0);
        assert!(PageSettings::from_json("nonsense").is_none());
    }
}
