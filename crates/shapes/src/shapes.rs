//! Shapes on a page: rectangle, ellipse, line and text, each a box (or, for a line, a length)
//! around a pin point, turned by an angle; their geometry for drawing, picking, handles and
//! snapping; and the undo history.
//!
//! Coordinates are page mm (origin bottom left, y up) in `f64`, angles in degrees counter-clockwise.

use serde::{Deserialize, Serialize};

use crate::style::Style;

/// The kinds of shapes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Kind {
    Rect,
    Ellipse,
    /// A line from the start (pin − w/2 along the angle) to the end (pin + w/2); `h` is 0.
    Line,
    /// Text only, in a box.
    Text,
    /// Polyline or polygon through [`Shape::pts`].
    Poly,
    /// Circular arc through the three points [`Shape::pts`] (start, a point on it, end).
    Arc,
    /// Group of [`Shape::children`].
    Group,
}

/// A point in page mm.
pub type P = (f64, f64);

/// One shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub id: u64,
    pub kind: Kind,
    /// Centre of the shape (Visio: PinX/PinY).
    pub pin: P,
    pub w: f64,
    pub h: f64,
    /// Turn around the pin, degrees counter-clockwise.
    pub angle: f64,
    #[serde(default)]
    pub text: String,
    /// Reference point (−1, 0, 1 across and up in the shape's box): shown in Size & Position,
    /// the point that snaps when the shape is moved and the centre it turns around.
    #[serde(default)]
    pub refp: (i8, i8),
    /// Fill, line, corners and text format.
    #[serde(default)]
    pub style: Style,
    /// Points of a polyline/polygon or arc, in the shape's own coordinates at size [`Shape::base`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pts: Vec<P>,
    /// A polygon (closed) rather than a polyline.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub closed: bool,
    /// Holes in a polygon, each a ring of points in the same coordinates as `pts`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holes: Vec<Vec<P>>,
    /// Members of a group, in the group's own coordinates at size [`Shape::base`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Shape>,
    /// Size at which `pts` and `children` were given; a larger box scales them.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub base: P,
    /// The master this shape was made from (id in the document stencil).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    /// Own name; without one the shape is named after its master or kind and id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Connection points as parts of the box from its centre (−0.5…0.5 across and up), so they
    /// move with the size; `None` means the kind's own points (see [`Shape::conn_local`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conn: Option<Vec<P>>,
    /// Where the text sits; `None` is the whole shape, not turned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tb: Option<TextBlock>,
    /// A connector: how it runs and where its ends are glued (see [`crate::glue`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<crate::glue::Link>,
    /// Connection points of this shape snapped onto points of other shapes; it follows them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stuck: Vec<crate::glue::Stick>,
    /// Shape data (from Visio; kept for the export, shown with the shape data window later).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub data: Vec<DataField>,
    /// A picture shown in the box (a box shape: [`Kind::Rect`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<crate::media::Picture>,
    /// Data of another program kept for the export to Visio (EMF, OLE …); the shape is its
    /// placeholder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreign: Option<crate::media::Foreign>,
    /// Formats for parts of the text, paragraph formats, hyperlinks, text along the outline.
    #[serde(default, skip_serializing_if = "crate::rich::Rich::is_empty")]
    pub rich: crate::rich::Rich,
    /// The styles its line, fill and text come from.
    #[serde(default, skip_serializing_if = "crate::sheet::StyleRefs::is_empty")]
    pub styles: crate::sheet::StyleRefs,
    /// The layers of its page it is on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layers: Vec<u32>,
    /// What of it is protected.
    #[serde(default, skip_serializing_if = "is_unlocked")]
    pub lock: crate::sheet::Lock,
    /// How it behaves (handles, groups, double click).
    #[serde(default, skip_serializing_if = "crate::sheet::Behavior::is_default")]
    pub behavior: crate::sheet::Behavior,
    /// Its free fields (Format › Special).
    #[serde(default, skip_serializing_if = "crate::sheet::Special::is_empty")]
    pub special: crate::sheet::Special,
    /// A frame (Rahmen): the shape always covers the page and is drawn from these settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<Box<crate::frames::FrameTemplate>>,
    /// Sits in this corner of the frame (a title block), following the page and the frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dock: Option<crate::frames::Dock>,
    /// A logo placeholder: shows the drawing's logo (fitted, centred) in its box, nothing when
    /// the drawing has none.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub logo: bool,
    /// Its part in a title block (1.22.11).
    #[serde(default, skip_serializing_if = "crate::head::Slot::is_none")]
    pub slot: crate::head::Slot,
    /// A viewport (Ansichtsfenster): shows a named view of another page in its box.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewport: Option<Viewport>,
    /// Formulas that drive properties (Objekteigenschaften › Formeln): width, height, angle,
    /// fill, line, line_w, text, visible and `data:<field>` for calculated shape data.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub formulas: std::collections::BTreeMap<String, String>,
    /// Hidden by its `visible` formula (worked out anew, not stored).
    #[serde(skip)]
    pub hidden: bool,
    /// Control handles (Steuergriffe): named points to drag; formulas read them with HANDLE.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub controls: Vec<ControlHandle>,
    /// Size when made (a master's size for its copies) or as taken over in Größe & Position:
    /// what scaling to the base size refers to; `None`: the current size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_size: Option<P>,
    /// The language its texts are checked in (1.20): empty as the drawing, `off` not at all,
    /// or a code ("de-DE").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub spell: String,
    /// The row of a table outside the drawing it shows (1.21).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row: Option<crate::link::DataLink>,
    /// A dimension (1.22): the group's members are drawn from this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dim: Option<Box<crate::dim::Dim>>,
    /// Corners of a polyline/polygon rounded or cut off on their own (1.22.1); the others have the
    /// radius of the style.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub corners: Vec<crate::cad::Corner>,
    /// Its form is changed with yellow handles (1.22.17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<crate::form::Form>,
    /// A box of an organisation chart, drawn from its shape data (1.22.18).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<crate::card::Card>,
    /// A 19-inch cabinet or a device for one (1.22.18).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<crate::rack::Unit>,
    /// The shape data field that is its text: both change together (1.22.18).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_field: Option<String>,
    /// Part of a floor plan: a wall, an opening in one, stairs or an object in real size (1.22.19).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<crate::plan::Plan>,
    /// A block that looks solid (1.22.19).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solid: Option<crate::solid::Solid>,
    /// A system or an interface of an interface overview (1.22.20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iface: Option<crate::iface::Iface>,
    /// The colour given to a safety related interface (1.22.22).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub marked: Option<crate::iface::Mark>,
    /// Whose owner is IFO and IFC of an interface (1.22.23).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owners: Option<crate::iface::Owners>,
    /// A title block made smaller because the page is too narrow for it (1.22.25).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fit: Option<crate::head::Fit>,
    /// A symbol of a circuit diagram: its first connection point is what goes onto the grid (1.23.0).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub wired: bool,
}

/// How a control handle may be dragged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Motion {
    #[default]
    Free,
    Horizontal,
    Vertical,
}

impl Motion {
    pub const ALL: [Motion; 3] = [Motion::Free, Motion::Horizontal, Motion::Vertical];

    pub fn text_id(self) -> &'static str {
        match self {
            Motion::Free => "ctl.free",
            Motion::Horizontal => "ctl.horizontal",
            Motion::Vertical => "ctl.vertical",
        }
    }
}

/// A control handle (Steuergriff): a named point of a shape, in mm from the shape's bottom left
/// corner (turning with it), dragged on the page; formulas read it with HANDLE("name"; "x").
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlHandle {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub motion: Motion,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_y: Option<f64>,
    /// Shown when the pointer rests on it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tip: String,
}

impl ControlHandle {
    /// Keep x and y within the limits.
    pub fn clamp(&mut self) {
        let lim = |v: f64, lo: Option<f64>, hi: Option<f64>| {
            let v = lo.map_or(v, |l| v.max(l));
            hi.map_or(v, |h| v.min(h))
        };
        self.x = lim(self.x, self.min_x, self.max_x);
        self.y = lim(self.y, self.min_y, self.max_y);
        if !self.x.is_finite() {
            self.x = 0.0;
        }
        if !self.y.is_finite() {
            self.y = 0.0;
        }
    }
}

/// What a viewport shows and how.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Viewport {
    /// The named view ([`crate::page::NamedView::id`]).
    pub view: u64,
    /// A fixed scale (viewport mm per source mm); `None`: the view fits the box.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scale: Option<f64>,
    /// Show the frame and title blocks of the source page too.
    pub show_frame: bool,
}

impl Viewport {
    /// Viewport mm per source mm for a box of `w` × `h` mm showing `area` (x0, y0, x1, y1).
    pub fn factor(&self, w: f64, h: f64, area: (f64, f64, f64, f64)) -> f64 {
        let k = match self.scale {
            Some(k) if k.is_finite() && k > 0.0 => k,
            _ => (w / (area.2 - area.0)).min(h / (area.3 - area.1)),
        };
        if k.is_finite() && k > 0.0 { k.clamp(1e-4, 1e4) } else { 1.0 }
    }
}

fn is_unlocked(l: &crate::sheet::Lock) -> bool {
    !l.any()
}

/// One shape data field (Visio: a row of the Property section).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataField {
    /// Row name (Visio: Row_1 or a name like "Hostname").
    pub name: String,
    pub label: String,
    pub value: String,
    pub prompt: String,
    /// Visio's type: 0 text, 1 list, 2 number, 3 bool, 4 variable list, 5 date, 6 duration, 7 currency.
    pub kind: i32,
    pub format: String,
    pub invisible: bool,
    /// Visio's kind of the value (STR, COLOR, GUID, BOOL, DATE, …), kept from a Visio file; empty
    /// when unknown, then the export works it out from the type and the value.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// The data set it came from while the shape stays linked to it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set: Option<u32>,
}

/// A named list of shape data fields that can be given to shapes at once (Visio: shape data set).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DataSet {
    /// Stays when the set is renamed (fields link to it).
    pub id: u32,
    pub name: String,
    pub fields: Vec<DataField>,
}

/// A row name Visio and formulas accept, made from a label: letters, digits and _.
pub fn data_name(label: &str) -> String {
    let s: String = label.chars().filter_map(|c| if c.is_alphanumeric() || c == '_' { Some(c) } else if c.is_whitespace() || c == '-' { Some('_') } else { None }).take(60).collect();
    let s = s.trim_matches('_').to_string();
    match s.chars().next() {
        None => "Feld".into(),
        Some(c) if c.is_ascii_digit() => format!("F{s}"),
        _ => s,
    }
}

/// The text block of a shape: where its text sits, as parts of the shape so it follows the size.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextBlock {
    /// Centre as part of the shape's box from its centre (like the connection points).
    pub pin: P,
    /// Width and height as parts of the shape's width and height.
    pub w: f64,
    pub h: f64,
    /// Turn in degrees: against the shape, or against the page's X axis when fixed.
    pub angle: f64,
    /// Keeps its angle to the page when the shape is turned.
    pub fixed: bool,
}

impl Default for TextBlock {
    fn default() -> Self {
        TextBlock { pin: (0.0, 0.0), w: 1.0, h: 1.0, angle: 0.0, fixed: false }
    }
}

/// A text block on the page: centre, size (mm) and angle to the X axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextFrame {
    pub c: P,
    pub w: f64,
    pub h: f64,
    pub angle: f64,
}

impl TextFrame {
    /// A point given in the frame (from its centre, along its sides) on the page.
    pub fn to_page(&self, l: P) -> P {
        let v = rot(l, self.angle);
        (self.c.0 + v.0, self.c.1 + v.1)
    }

    /// A page point in the frame.
    pub fn to_local(&self, p: P) -> P {
        rot((p.0 - self.c.0, p.1 - self.c.1), -self.angle)
    }
}

impl Default for Shape {
    /// An empty rectangle at the origin.
    fn default() -> Self {
        Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (0.0, 0.0))
    }
}

fn is_zero(p: &P) -> bool {
    p.0 == 0.0 && p.1 == 0.0
}

/// Deepest groups in groups.
pub const MAX_DEPTH: usize = 16;

/// Circle through three points: centre and radius (`None` if they lie on a line).
pub fn circle3(a: P, b: P, c: P) -> Option<(P, f64)> {
    let d = 2.0 * (a.0 * (b.1 - c.1) + b.0 * (c.1 - a.1) + c.0 * (a.1 - b.1));
    if d.abs() < 1e-12 {
        return None;
    }
    let sq = |p: P| p.0 * p.0 + p.1 * p.1;
    let ux = (sq(a) * (b.1 - c.1) + sq(b) * (c.1 - a.1) + sq(c) * (a.1 - b.1)) / d;
    let uy = (sq(a) * (c.0 - b.0) + sq(b) * (a.0 - c.0) + sq(c) * (b.0 - a.0)) / d;
    let r = dist((ux, uy), a);
    (r.is_finite() && r < 1e7).then_some(((ux, uy), r))
}

/// Points along the arc from `a` through `m` to `b` (a straight line if they lie on one).
pub fn arc_points(a: P, m: P, b: P, n: usize) -> Vec<P> {
    let Some((c, r)) = circle3(a, m, b) else { return vec![a, m, b] };
    let ang = |p: P| (p.1 - c.1).atan2(p.0 - c.0);
    let (t0, tm, t1) = (ang(a), ang(m), ang(b));
    let tau = std::f64::consts::TAU;
    // Counter-clockwise sweep from a to b; if m is not on it, go the other way.
    let ccw = (t1 - t0).rem_euclid(tau);
    let mid = (tm - t0).rem_euclid(tau);
    let sweep = if mid <= ccw { ccw } else { ccw - tau };
    let n = n.max(2);
    (0..=n).map(|i| {
        let t = t0 + sweep * i as f64 / n as f64;
        (c.0 + r * t.cos(), c.1 + r * t.sin())
    }).collect()
}

/// The kind of a snap point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    /// End of a line or corner of a box.
    End,
    /// Middle of a line or an edge.
    Mid,
    /// Centre of a shape.
    Center,
    /// Where two shapes cross.
    Intersection,
    /// A connection point.
    Conn,
    /// Somewhere on an edge or a curve.
    Edge,
    /// A corner of the box around a shape.
    BoxCorner,
    /// Somewhere on a side of the box around a shape.
    BoxSide,
    /// A handle for changing the size.
    Handle,
    /// Somewhere on a helper line going out from a shape.
    Extension,
    /// Where a line touches a curve.
    Tangent,
}

impl PointKind {
    /// Whether the kind is one place, not anywhere along a line.
    pub fn is_point(self) -> bool {
        !matches!(self, PointKind::Edge | PointKind::BoxSide | PointKind::Extension)
    }
}

/// The nearest place on an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeFoot {
    pub at: P,
    /// The straight edge it lies on; `None` on a curve.
    pub edge: Option<(P, P)>,
}

/// The nearest point to `p` on the piece from `a` to `b`.
fn foot_on(a: P, b: P, p: P) -> P {
    let v = (b.0 - a.0, b.1 - a.1);
    let l2 = v.0 * v.0 + v.1 * v.1;
    if l2 < 1e-18 {
        return a;
    }
    let f = (((p.0 - a.0) * v.0 + (p.1 - a.1) * v.1) / l2).clamp(0.0, 1.0);
    (a.0 + v.0 * f, a.1 + v.1 * f)
}

/// The nearest point to `l` on the ellipse with the half axes `a`, `b` around the origin.
fn foot_on_ellipse(a: f64, b: f64, l: P) -> P {
    if a < 1e-9 || b < 1e-9 {
        return foot_on((-a, -b), (a, b), l);
    }
    if (a - b).abs() < 1e-9 {
        let r = l.0.hypot(l.1);
        return if r < 1e-12 { (a, 0.0) } else { (l.0 / r * a, l.1 / r * a) };
    }
    let at = |t: f64| (a * t.cos(), b * t.sin());
    let d = |t: f64| dist(at(t), l);
    let step = std::f64::consts::TAU / 72.0;
    let mut t = (0..72).map(|i| f64::from(i) * step).min_by(|x, y| d(*x).total_cmp(&d(*y))).unwrap_or(0.0);
    // Narrow it down around the nearest of these (golden section).
    let (mut lo, mut hi) = (t - step, t + step);
    for _ in 0..60 {
        let k = (hi - lo) * 0.381_966_011_250_105;
        if d(lo + k) < d(hi - k) { hi -= k } else { lo += k }
        t = (lo + hi) / 2.0;
    }
    at(t)
}

/// A handle of a selected shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handle {
    /// Size handle: (−1, 0 or 1) across, (−1, 0 or 1) up, in the shape's own directions.
    Size(i8, i8),
    /// End of a line: 0 start, 1 end.
    LineEnd(u8),
    /// Turning handle above the top edge.
    Rotate,
    /// Middle of a curved connector: bends it.
    Bend,
    /// Middle of piece `k` of a connector: moves the piece across.
    Piece(u16),
    /// Corner `k` of a connector (not an end): moves it (with Ctrl alone, slanting the pieces).
    Corner(u16),
}

/// A vector turned by `deg` degrees counter-clockwise.
pub fn rot(v: P, deg: f64) -> P {
    let (s, c) = deg.to_radians().sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// Distance from `p` to the segment `a`–`b`.
pub fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 <= 1e-12 {
        return dist(p, a);
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    dist(p, (a.0 + t * dx, a.1 + t * dy))
}

/// Where two segments cross, if they do.
pub fn seg_cross(a: P, b: P, c: P, d: P) -> Option<P> {
    let r = (b.0 - a.0, b.1 - a.1);
    let s = (d.0 - c.0, d.1 - c.1);
    let den = r.0 * s.1 - r.1 * s.0;
    if den.abs() < 1e-12 {
        return None;
    }
    let q = (c.0 - a.0, c.1 - a.1);
    let t = (q.0 * s.1 - q.1 * s.0) / den;
    let u = (q.0 * r.1 - q.1 * r.0) / den;
    ((-1e-9..=1.0 + 1e-9).contains(&t) && (-1e-9..=1.0 + 1e-9).contains(&u)).then_some((a.0 + t * r.0, a.1 + t * r.1))
}

impl Shape {
    /// A shape spanning from `a` to `b` (two corners; for a line its two ends).
    pub fn from_drag(id: u64, kind: Kind, a: P, b: P) -> Shape {
        match kind {
            Kind::Line => Shape::line(id, a, b),
            _ => Shape {
                id,
                kind,
                pin: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
                w: (b.0 - a.0).abs(),
                h: (b.1 - a.1).abs(),
                angle: 0.0,
                text: String::new(),
                refp: (0, 0),
                style: Style::default(),
                pts: Vec::new(),
                holes: Vec::new(),
                closed: false,
                children: Vec::new(),
                base: (0.0, 0.0),
                master: None,
                name: None,
                conn: None,
                tb: None,
                link: None,
                stuck: Vec::new(),
                data: Vec::new(),
                image: None,
                foreign: None,
                rich: Default::default(),
                styles: Default::default(),
                layers: Vec::new(),
                lock: Default::default(),
                behavior: Default::default(),
                special: Default::default(),
                frame: None,
                dock: None,
                logo: false,
                slot: Default::default(),
                viewport: None,
                formulas: Default::default(),
                hidden: false,
                controls: Vec::new(),
                base_size: None,
                spell: String::new(),
                row: None,
                dim: None,
                corners: Vec::new(),
                form: None,
                card: None,
                unit: None,
                text_field: None,
                plan: None,
                solid: None,
                iface: None,
                marked: None,
                owners: None,
                fit: None,
                wired: false,
            },
        }
    }

    /// A line from `a` to `b`.
    pub fn line(id: u64, a: P, b: P) -> Shape {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        Shape {
            id,
            kind: Kind::Line,
            pin: ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0),
            w: dx.hypot(dy),
            h: 0.0,
            angle: if dx == 0.0 && dy == 0.0 { 0.0 } else { dy.atan2(dx).to_degrees() },
            text: String::new(),
            refp: (0, 0),
            style: Style::default(),
            pts: Vec::new(),
            holes: Vec::new(),
            closed: false,
            children: Vec::new(),
            base: (0.0, 0.0),
            master: None,
            name: None,
            conn: None,
            tb: None,
            link: None,
            stuck: Vec::new(),
            data: Vec::new(),
            image: None,
            foreign: None,
            rich: Default::default(),
                styles: Default::default(),
                layers: Vec::new(),
                lock: Default::default(),
                behavior: Default::default(),
                special: Default::default(),
                frame: None,
                dock: None,
                logo: false,
                slot: Default::default(),
                viewport: None,
                formulas: Default::default(),
                hidden: false,
                controls: Vec::new(),
                base_size: None,
                spell: String::new(),
                row: None,
                dim: None,
                corners: Vec::new(),
                form: None,
                card: None,
                unit: None,
                text_field: None,
                plan: None,
                solid: None,
                iface: None,
                marked: None,
                owners: None,
                fit: None,
                wired: false,
        }
    }

    /// A polyline (or polygon) through page points; its box is upright around them.
    pub fn poly(id: u64, points: &[P], closed: bool) -> Shape {
        Shape::boxed(id, Kind::Poly, points, closed)
    }

    /// A polygon through page points with holes (rings of page points).
    pub fn poly_with_holes(id: u64, outer: &[P], holes: &[Vec<P>]) -> Shape {
        let mut s = Shape::boxed(id, Kind::Poly, outer, true);
        s.holes = holes.iter().filter(|h| h.len() >= 3).map(|h| h.iter().map(|p| (p.0 - s.pin.0, p.1 - s.pin.1)).collect()).collect();
        s
    }

    /// The holes of a polygon on the page.
    pub fn hole_paths(&self) -> Vec<Vec<P>> {
        if self.kind != Kind::Poly || !self.closed {
            return Vec::new();
        }
        self.holes.iter().map(|h| h.iter().map(|p| self.inner_to_page(*p)).collect()).collect()
    }

    /// An arc from `a` through `m` to `b`.
    pub fn arc(id: u64, a: P, m: P, b: P) -> Shape {
        let mut s = Shape::boxed(id, Kind::Arc, &[a, m, b], false);
        // The box spans the drawn arc, not just its three points.
        let along = arc_points(a, m, b, 48);
        let (x0, y0, x1, y1) = bounds_of(&along);
        let pin = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        s.pts = [a, m, b].iter().map(|p| (p.0 - pin.0, p.1 - pin.1)).collect();
        s.pin = pin;
        s.w = x1 - x0;
        s.h = y1 - y0;
        s.base = (s.w, s.h);
        s
    }

    fn boxed(id: u64, kind: Kind, points: &[P], closed: bool) -> Shape {
        let (x0, y0, x1, y1) = bounds_of(points);
        let pin = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mut s = Shape::from_drag(id, Kind::Rect, (x0, y0), (x1, y1));
        s.kind = kind;
        s.pin = pin;
        s.pts = points.iter().map(|p| (p.0 - pin.0, p.1 - pin.1)).collect();
        s.closed = closed;
        s.base = (s.w, s.h);
        s
    }

    /// A group of `members` (page shapes); its box is upright around them.
    pub fn group(id: u64, members: Vec<Shape>) -> Shape {
        let mut b = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for m in &members {
            let q = m.bounds();
            b = (b.0.min(q.0), b.1.min(q.1), b.2.max(q.2), b.3.max(q.3));
        }
        if !b.0.is_finite() {
            b = (0.0, 0.0, 0.0, 0.0);
        }
        let mut g = Shape::from_drag(id, Kind::Group, (b.0, b.1), (b.2, b.3));
        g.style.fill = None;
        g.style.line = None;
        g.base = (g.w, g.h);
        let pin = g.pin;
        g.children = members
            .into_iter()
            .map(|mut m| {
                m.shift((-pin.0, -pin.1));
                m
            })
            .collect();
        g
    }

    /// How much `pts` and `children` are scaled to the current size.
    fn scale(&self) -> P {
        let f = |now: f64, base: f64| if base > 1e-9 { now / base } else { 1.0 };
        (f(self.w, self.base.0), f(self.h, self.base.1))
    }

    /// A page point in the own coordinates of `pts`/`children` (at base size).
    pub fn page_to_inner(&self, p: P) -> P {
        let (sx, sy) = self.scale();
        let l = self.to_local(p);
        let f = |v: f64, s: f64| if s.abs() > 1e-12 { v / s } else { v };
        (f(l.0, sx), f(l.1, sy))
    }

    /// A point of `pts`/`children` (own coordinates at base size) on the page.
    pub(crate) fn inner_to_page(&self, p: P) -> P {
        let (sx, sy) = self.scale();
        self.to_page((p.0 * sx, p.1 * sy))
    }

    /// A point of a member of a group or dimension (its own coordinates) on the page.
    pub fn inner_at(&self, p: P) -> P {
        self.inner_to_page(p)
    }

    /// The points of a polyline/polygon or arc on the page (an arc as its drawn curve).
    pub fn path(&self) -> Vec<P> {
        let pts: Vec<P> = self.pts.iter().map(|p| self.inner_to_page(*p)).collect();
        match (self.kind, pts.as_slice()) {
            (Kind::Arc, [a, m, b]) => arc_points(*a, *m, *b, 48),
            _ => pts,
        }
    }

    /// Whether the outline is open (line, polyline, arc).
    pub fn is_open(&self) -> bool {
        matches!(self.kind, Kind::Line | Kind::Arc) || (self.kind == Kind::Poly && !self.closed)
    }

    /// The members of a group on the page (turned and scaled with the group); empty for others.
    pub fn members(&self) -> Vec<Shape> {
        self.members_depth(0)
    }

    fn members_depth(&self, depth: usize) -> Vec<Shape> {
        if self.kind != Kind::Group || depth > MAX_DEPTH {
            return Vec::new();
        }
        let (sx, sy) = self.scale();
        self.children
            .iter()
            .map(|c| {
                let mut m = c.clone();
                match c.kind {
                    Kind::Line => {
                        let (a, b) = c.ends();
                        let (text, refp, style, id, conn, tb) = (c.text.clone(), c.refp, c.style.clone(), c.id, c.conn.clone(), c.tb.clone());
                        m = Shape { text, refp, style, conn, tb, ..Shape::line(id, self.inner_to_page(a), self.inner_to_page(b)) };
                    }
                    Kind::Poly | Kind::Arc => {
                        let pts: Vec<P> = c.pts.iter().map(|p| self.inner_to_page(c.inner_to_page(*p))).collect();
                        let mut n = if c.kind == Kind::Arc && pts.len() == 3 { Shape::arc(c.id, pts[0], pts[1], pts[2]) } else { Shape::poly(c.id, &pts, c.closed) };
                        n.text = c.text.clone();
                        n.style = c.style.clone();
                        n.refp = c.refp;
                        n.corners = c.corners.clone();
                        n.tb = c.tb.clone();
                        if c.conn.is_some() {
                            let at: Vec<P> = c.own_conn_points().into_iter().map(|p| self.inner_to_page(p)).collect();
                            n.set_conn_page(&at);
                        }
                        m = n;
                    }
                    Kind::Rect | Kind::Ellipse | Kind::Text | Kind::Group => {
                        // Sizes scale along the member's own directions.
                        let along = |deg: f64| {
                            let u = rot((1.0, 0.0), deg);
                            (u.0 * sx).hypot(u.1 * sy)
                        };
                        m.pin = self.inner_to_page(c.pin);
                        m.angle = norm_angle(c.angle + self.angle);
                        m.w = c.w * along(c.angle);
                        m.h = c.h * along(c.angle + 90.0);
                    }
                }
                m
            })
            .collect()
    }

    /// The members of a group on the page with everything they carry (names, data, masters,
    /// behaviour …), only their geometry changed: for taking a group apart in place and putting
    /// it together again without losing anything.
    pub fn members_full(&self) -> Vec<Shape> {
        let shown = self.members();
        self.children
            .iter()
            .zip(shown)
            .map(|(c, m)| {
                let mut f = c.clone();
                if !c.holes.is_empty() && matches!(c.kind, Kind::Poly) {
                    f.holes = c.holes.iter().map(|ring| ring.iter().map(|p| m.page_to_inner(self.inner_to_page(c.inner_to_page(*p)))).collect()).collect();
                }
                f.pin = m.pin;
                f.w = m.w;
                f.h = m.h;
                f.angle = m.angle;
                f.pts = m.pts;
                f.base = m.base;
                f.conn = m.conn;
                f
            })
            .collect()
    }

    /// The members of a group, groups in it resolved too: what is drawn.
    pub fn leaves(&self) -> Vec<Shape> {
        let mut out = Vec::new();
        self.collect_leaves(0, &mut out);
        out
    }

    fn collect_leaves(&self, depth: usize, out: &mut Vec<Shape>) {
        for m in self.members_depth(depth) {
            if m.kind == Kind::Group {
                m.collect_leaves(depth + 1, out);
            } else {
                out.push(m);
            }
        }
    }

    /// Change the format of this shape and, for a group, of all its members.
    pub fn restyle(&mut self, f: &dyn Fn(&mut Style)) {
        let before = self.style.text.clone();
        f(&mut self.style);
        self.style.sanitize();
        // A change for the whole text also wins over the parts that had their own value.
        if before != self.style.text {
            self.rich.base_changed(&before, &self.style.text);
        }
        if self.kind == Kind::Group {
            // The group itself shows only its text.
            self.style.fill = None;
            self.style.line = None;
            let was = self.children.first().and_then(|c| c.style.line);
            // Of a cabinet or device only the front panel, not its ports and lines.
            // What is drawn from the look of its first member takes only that.
            let n = if self.unit.is_some() || self.solid.is_some() || self.reaches_out() { 1 } else { usize::MAX };
            for c in self.children.iter_mut().take(n) {
                // A shadow belongs to the shape it was set on: the group's lies under all members.
                let own = c.style.shadow.clone();
                c.restyle(f);
                c.style.shadow = own;
            }
            // A pipe has its light and shade from its colour.
            self.tidy_pipe();
            self.card_restyled(was);
            self.tidy_solid();
            self.tidy_opening();
        }
    }

    /// Mirror across the vertical (`horizontal`) or horizontal line through `about`.
    pub fn flip(&mut self, horizontal: bool, about: P) {
        let m = |p: P| if horizontal { (2.0 * about.0 - p.0, p.1) } else { (p.0, 2.0 * about.1 - p.1) };
        if self.kind == Kind::Line {
            let (a, b) = self.ends();
            let (text, refp, style, master, name, conn) = (std::mem::take(&mut self.text), self.refp, std::mem::take(&mut self.style), self.master.take(), self.name.take(), self.conn.take());
            let tb = self.tb.take().map(|b| TextBlock { angle: norm_angle(-b.angle), ..b });
            let stuck = std::mem::take(&mut self.stuck);
            *self = Shape { text, refp, style, master, name, conn, tb, stuck, ..Shape::line(self.id, m(a), m(b)) };
            return;
        }
        self.pin = m(self.pin);
        self.angle = norm_angle(-self.angle);
        self.flip_inside(horizontal);
    }

    /// Mirror the own geometry (points, members, reference point) in the shape's own frame.
    fn flip_inside(&mut self, horizontal: bool) {
        let m = |p: P| if horizontal { (-p.0, p.1) } else { (p.0, -p.1) };
        for p in &mut self.pts {
            *p = m(*p);
        }
        for h in &mut self.holes {
            for p in h {
                *p = m(*p);
            }
        }
        self.refp = if horizontal { (-self.refp.0, self.refp.1) } else { (self.refp.0, -self.refp.1) };
        if let Some(cp) = &mut self.conn {
            for p in cp {
                *p = m(*p);
            }
        }
        if let Some(b) = &mut self.tb {
            b.pin = m(b.pin);
            b.angle = norm_angle(-b.angle);
        }
        if let Some(d) = &mut self.dim {
            d.flip(horizontal);
        }
        if let Some(p) = &mut self.plan {
            if horizontal {
                p.right = !p.right;
            } else {
                p.out = !p.out;
            }
        }
        for c in &mut self.children {
            c.flip(horizontal, (0.0, 0.0));
        }
    }

    /// Turn by `deg` around `about`.
    pub fn turn_about(&mut self, deg: f64, about: P) {
        let r = |p: P| {
            let v = rot((p.0 - about.0, p.1 - about.1), deg);
            (about.0 + v.0, about.1 + v.1)
        };
        self.pin = r(self.pin);
        self.angle = norm_angle(self.angle + deg);
    }

    /// Give this shape and its members new ids from `next`.
    pub fn renumber(&mut self, next: &mut u64) {
        self.id = *next;
        *next += 1;
        for c in &mut self.children {
            c.renumber(next);
        }
    }

    /// The largest id in this shape and its members.
    pub fn max_id(&self) -> u64 {
        self.children.iter().map(Shape::max_id).fold(self.id, u64::max)
    }

    /// A point given in the shape's own coordinates (from the pin, before turning) on the page.
    pub fn to_page(&self, local: P) -> P {
        let v = rot(local, self.angle);
        (self.pin.0 + v.0, self.pin.1 + v.1)
    }

    /// A page point in the shape's own coordinates.
    pub fn to_local(&self, p: P) -> P {
        rot((p.0 - self.pin.0, p.1 - self.pin.1), -self.angle)
    }

    /// Start and end of a line.
    pub fn ends(&self) -> (P, P) {
        (self.to_page((-self.w / 2.0, 0.0)), self.to_page((self.w / 2.0, 0.0)))
    }

    /// The four corners of the box (bottom left, bottom right, top right, top left).
    pub fn corners(&self) -> [P; 4] {
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        [self.to_page((-a, -b)), self.to_page((a, -b)), self.to_page((a, b)), self.to_page((-a, b))]
    }

    /// The outline as a closed polygon (ellipses as 72 points); a line gives its two ends.
    pub fn outline(&self) -> Vec<P> {
        match self.kind {
            Kind::Line => {
                let (a, b) = self.ends();
                vec![a, b]
            }
            Kind::Ellipse => (0..72)
                .map(|i| {
                    let t = (i as f64) * std::f64::consts::TAU / 72.0;
                    self.to_page((self.w / 2.0 * t.cos(), self.h / 2.0 * t.sin()))
                })
                .collect(),
            Kind::Rect if self.chamfered() => {
                let (r, a, b) = (self.corner_radius(), self.w / 2.0, self.h / 2.0);
                [(a - r, -b), (a, r - b), (a, b - r), (a - r, b), (r - a, b), (-a, b - r), (-a, r - b), (r - a, -b)].map(|p| self.to_page(p)).to_vec()
            }
            Kind::Rect if self.corner_radius() > 1e-9 => self.rounded(self.corner_radius()),
            Kind::Rect | Kind::Text | Kind::Group => self.corners().to_vec(),
            Kind::Poly if !self.corners.is_empty() && self.pts.len() >= 3 => crate::cad::outline(&self.path(), self.closed, &self.corners, crate::cad::Rest::of(&self.style)),
            Kind::Poly if self.style.bevel && self.style.radius > 1e-9 && self.pts.len() >= 3 => crate::cad::outline(&self.path(), self.closed, &[], crate::cad::Rest::of(&self.style)),
            Kind::Poly if self.style.radius > 1e-9 && self.pts.len() >= 3 => round_corners(&self.path(), self.style.radius, self.closed),
            Kind::Poly | Kind::Arc => {
                let p = self.path();
                if p.is_empty() { vec![self.pin] } else { p }
            }
        }
    }

    /// Whether the points of the shape can be edited one by one (Form bearbeiten): polylines,
    /// polygons, lines, arcs and boxes (which become polygons).
    pub fn point_editable(&self) -> bool {
        matches!(self.kind, Kind::Poly | Kind::Line | Kind::Arc | Kind::Rect)
    }

    /// The points that can be edited, on the page: the corners of a polyline/polygon, the ends
    /// of a line, start, middle and end of an arc, the corners of a box.
    pub fn edit_points(&self) -> Vec<P> {
        match self.kind {
            Kind::Poly => self.pts.iter().chain(self.holes.iter().flatten()).map(|p| self.inner_to_page(*p)).collect(),
            Kind::Arc => self.pts.iter().map(|p| self.inner_to_page(*p)).collect(),
            Kind::Line => {
                let (a, b) = self.ends();
                vec![a, b]
            }
            Kind::Rect => self.corners().to_vec(),
            _ => Vec::new(),
        }
    }

    /// The edges between edit points, as (index of the first point, its end points); a new point
    /// can be put on them.
    pub fn edit_edges(&self) -> Vec<(usize, P, P)> {
        if !matches!(self.kind, Kind::Poly | Kind::Rect) {
            return Vec::new();
        }
        let p = self.edit_points();
        let closed = self.kind == Kind::Rect || self.closed;
        let mut out = Vec::new();
        let mut start = 0;
        for n in self.ring_lens() {
            if n >= 2 && start + n <= p.len() {
                let last = if closed { n } else { n - 1 };
                out.extend((0..last).map(|i| (start + i, p[start + i], p[start + (i + 1) % n])));
            }
            start += n;
        }
        out
    }

    /// How many edit points each ring has: the outline, then the holes.
    pub fn ring_lens(&self) -> Vec<usize> {
        match self.kind {
            Kind::Poly => std::iter::once(self.pts.len()).chain(self.holes.iter().map(Vec::len)).collect(),
            _ => vec![self.edit_points().len()],
        }
    }

    /// Set the edit points (page): the shape keeps its format, text, name and turn; a box becomes
    /// a polygon.
    pub fn set_edit_points(&mut self, pts: &[P]) {
        let take = |s: &mut Shape, n: Shape| {
            s.kind = n.kind;
            s.pin = n.pin;
            s.w = n.w;
            s.h = n.h;
            s.angle = n.angle;
            s.pts = n.pts;
            s.base = n.base;
        };
        match (self.kind, pts) {
            (Kind::Line, [a, b]) => take(self, Shape::line(self.id, *a, *b)),
            (Kind::Arc, [a, m, b]) => take(self, Shape::arc(self.id, *a, *m, *b)),
            (Kind::Poly | Kind::Rect, _) if pts.len() >= 2 => {
                let closed = self.kind == Kind::Rect || self.closed;
                // The holes' points come after the outline's.
                let lens = self.ring_lens();
                let with_holes = self.kind == Kind::Poly && lens.len() > 1 && lens.iter().sum::<usize>() == pts.len();
                let outer_n = if with_holes { lens.first().copied().unwrap_or(pts.len()) } else { pts.len() };
                let (pts, hole_pts) = pts.split_at(outer_n.min(pts.len()));
                // Only the outline given: the holes stay where they are on the page.
                let mut holes: Vec<Vec<P>> = if with_holes { Vec::new() } else { self.hole_paths() };
                let mut rest = hole_pts;
                for n in lens.iter().skip(1).filter(|_| with_holes) {
                    if rest.len() < *n {
                        break;
                    }
                    let (h, r) = rest.split_at(*n);
                    holes.push(h.to_vec());
                    rest = r;
                }
                // In the shape's own turn, so a turned shape stays turned.
                let local: Vec<P> = pts.iter().map(|p| self.to_local(*p)).collect();
                let before = self.pts.len();
                let (x0, y0, x1, y1) = bounds_of(&local);
                let c = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
                let pin = self.to_page(c);
                self.pin = pin;
                self.w = x1 - x0;
                self.h = y1 - y0;
                self.pts = local.iter().map(|p| (p.0 - c.0, p.1 - c.1)).collect();
                self.base = (self.w, self.h);
                // Other points than before: the corners are no longer theirs.
                if self.kind == Kind::Poly && self.pts.len() != before {
                    self.corners.clear();
                }
                self.kind = Kind::Poly;
                self.closed = closed;
                self.holes = holes
                    .iter()
                    .map(|h| {
                        h.iter()
                            .map(|p| {
                                let l = self.to_local(*p);
                                (l.0, l.1)
                            })
                            .collect()
                    })
                    .collect();
            }
            _ => {}
        }
    }

    /// Put a new point `p` after edit point `after` (on the edge that starts there).
    pub fn insert_edit_point(&mut self, after: usize, p: P) -> bool {
        if !matches!(self.kind, Kind::Poly | Kind::Rect) {
            return false;
        }
        let mut v = self.edit_points();
        if after >= v.len() {
            return false;
        }
        // The new point goes into the ring the edge belongs to.
        let ring = self.ring_of(after);
        if ring > 0 {
            let start: usize = self.pts.len() + self.holes.iter().take(ring - 1).map(Vec::len).sum::<usize>();
            let q = self.page_to_inner(p);
            let Some(h) = self.holes.get_mut(ring - 1) else { return false };
            let at = (after + 1).saturating_sub(start).min(h.len());
            h.insert(at, q);
            return true;
        }
        v.insert(after + 1, p);
        // The outline grew by one point: the holes come after it.
        let outer = self.pts.len() + 1;
        let holes = self.hole_paths();
        let mut outline = v[..outer.min(v.len())].to_vec();
        outline.truncate(outer);
        self.holes.clear();
        let corners = self.corners.clone();
        self.set_edit_points(&outline);
        // The corners behind the new point move up by one.
        self.corners = corners.into_iter().map(|c| crate::cad::Corner { at: if c.at > after { c.at + 1 } else { c.at }, ..c }).collect();
        self.holes = holes.iter().map(|h| h.iter().map(|q| self.page_to_inner(*q)).collect()).collect();
        true
    }

    /// The ring (0 the outline, then the holes) edit point `i` belongs to.
    pub fn ring_of(&self, i: usize) -> usize {
        let mut start = 0;
        for (k, n) in self.ring_lens().into_iter().enumerate() {
            if i < start + n {
                return k;
            }
            start += n;
        }
        0
    }

    /// Remove edit point `i`; a polygon keeps three points, a polyline two, lines and arcs all.
    pub fn remove_edit_point(&mut self, i: usize) -> bool {
        if !matches!(self.kind, Kind::Poly | Kind::Rect) {
            return false;
        }
        let closed = self.kind == Kind::Rect || self.closed;
        let ring = self.ring_of(i);
        if ring > 0 {
            let start: usize = self.pts.len() + self.holes.iter().take(ring - 1).map(Vec::len).sum::<usize>();
            let Some(h) = self.holes.get_mut(ring - 1) else { return false };
            if h.len() <= 3 {
                // A hole of three points goes as a whole.
                self.holes.remove(ring - 1);
                return true;
            }
            let k = i.saturating_sub(start);
            if k < h.len() {
                h.remove(k);
            }
            return true;
        }
        let v = self.edit_points();
        let n = self.pts.len();
        if i >= n || n <= if closed { 3 } else { 2 } {
            return false;
        }
        let holes = self.hole_paths();
        let mut outline = v[..n.min(v.len())].to_vec();
        outline.remove(i);
        self.holes.clear();
        let corners = self.corners.clone();
        self.set_edit_points(&outline);
        self.corners = corners.into_iter().filter(|c| c.at != i).map(|c| crate::cad::Corner { at: if c.at > i { c.at - 1 } else { c.at }, ..c }).collect();
        self.holes = holes.iter().map(|h| h.iter().map(|q| self.page_to_inner(*q)).collect()).collect();
        true
    }

    /// The corner radius in effect: at most half the shorter side.
    pub fn corner_radius(&self) -> f64 {
        if self.kind == Kind::Rect { self.style.radius.min(self.w / 2.0).min(self.h / 2.0).max(0.0) } else { 0.0 }
    }

    /// A box whose corners are cut off.
    pub fn chamfered(&self) -> bool {
        self.style.bevel && self.corner_radius() > 1e-9
    }

    /// Data 1–3 from Visio and older drawings (without fields of their own since 1.22.10) as shape
    /// data, also of the members.
    pub fn free_fields_to_data(&mut self) {
        for (k, v) in [&mut self.special.data1, &mut self.special.data2, &mut self.special.data3].into_iter().enumerate() {
            let value = std::mem::take(v);
            if value.trim().is_empty() {
                continue;
            }
            let base = format!("Data{}", k + 1);
            let taken = |n: &str, d: &[DataField]| d.iter().any(|f| f.name.eq_ignore_ascii_case(n));
            let mut name = base.clone();
            while taken(&name, &self.data) {
                name.push('_');
            }
            self.data.push(DataField { name, label: format!("Daten {}", k + 1), value, ..DataField::default() });
        }
        for m in &mut self.children {
            m.free_fields_to_data();
        }
    }

    /// Outline of the box with rounded corners of radius `r` (9 points per corner).
    fn rounded(&self, r: f64) -> Vec<P> {
        let (a, b) = (self.w / 2.0 - r, self.h / 2.0 - r);
        let mut v = Vec::with_capacity(36);
        for (k, (cx, cy)) in [(a, -b), (a, b), (-a, b), (-a, -b)].into_iter().enumerate() {
            let start = -90.0 + 90.0 * k as f64;
            for i in 0..9 {
                let t = (start + 90.0 * f64::from(i) / 8.0).to_radians();
                v.push(self.to_page((cx + r * t.cos(), cy + r * t.sin())));
            }
        }
        v
    }

    /// The edges of the outline as segments.
    pub fn segments(&self) -> Vec<(P, P)> {
        let o = self.outline();
        if self.kind == Kind::Group {
            return self.leaves().iter().flat_map(Shape::segments).collect();
        }
        if o.len() < 2 {
            return Vec::new();
        }
        if self.is_open() {
            return o.windows(2).map(|w| (w[0], w[1])).collect();
        }
        let mut v: Vec<(P, P)> = (0..o.len()).map(|i| (o[i], o[(i + 1) % o.len()])).collect();
        for h in self.hole_paths() {
            v.extend((0..h.len()).map(|i| (h[i], h[(i + 1) % h.len()])));
        }
        v
    }

    /// Axis-aligned bounds (x0, y0, x1, y1).
    pub fn bounds(&self) -> (f64, f64, f64, f64) {
        let mut o = self.outline();
        if self.reaches_out() {
            o.extend(self.members().iter().flat_map(Shape::outline));
        }
        o.extend(crate::iface::tags(self).iter().flat_map(Shape::outline));
        o.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)))
    }

    /// Whether `p` hits the shape: inside a filled box or ellipse, near a line, within `tol` mm.
    pub fn hit(&self, p: P, tol: f64) -> bool {
        // Hidden by its formula: not there.
        if self.hidden {
            return false;
        }
        // A frame only on its band and lines, not in the drawing area.
        if let Some(t) = &self.frame {
            let size = (self.w as f32, self.h as f32);
            let q = ((p.0 - self.pin.0 + self.w / 2.0) as f32, (p.1 - self.pin.1 + self.h / 2.0) as f32);
            let tol = tol as f32;
            let inside = |r: (f32, f32, f32, f32), d: f32| q.0 >= r.0 - d && q.0 <= r.2 + d && q.1 >= r.1 - d && q.1 <= r.3 + d;
            let Some(inner) = t.frame_rect(size) else { return false };
            let outer = t.outer_rect(size).unwrap_or(inner);
            return inside(outer, tol) && !inside(inner, -tol);
        }
        // The number at the ends of an interface.
        if crate::iface::tags(self).iter().any(|b| b.hit(p, tol)) {
            return true;
        }
        // A Sprungverbinder is hit only where it is drawn.
        if let Some(pieces) = crate::glue::hop_pieces(self) {
            return pieces.iter().any(|(a, b, _)| seg_dist(p, *a, *b) <= tol);
        }
        match self.kind {
            Kind::Group => {
                let l = self.to_local(p);
                let in_box = l.0.abs() <= self.w / 2.0 + tol && l.1.abs() <= self.h / 2.0 + tol;
                (in_box || self.reaches_out()) && (!self.text.trim().is_empty() && in_box || self.members().iter().any(|m| m.hit(p, tol)))
            }
            Kind::Poly | Kind::Arc if self.is_open() || (!self.style.filled() && self.text.trim().is_empty()) => {
                self.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= tol)
            }
            Kind::Poly | Kind::Arc => (inside(p, &self.outline()) && !self.hole_paths().iter().any(|h| inside(p, h))) || self.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= tol),
            Kind::Line => {
                let (a, b) = self.ends();
                seg_dist(p, a, b) <= tol
            }
            // Without fill only the outline (and the text) can be picked, like Visio.
            Kind::Rect | Kind::Ellipse if !self.style.filled() && self.image.is_none() && self.text.trim().is_empty() => self.segments().iter().any(|(a, b)| seg_dist(p, *a, *b) <= tol),
            Kind::Rect | Kind::Text => {
                let l = self.to_local(p);
                l.0.abs() <= self.w / 2.0 + tol && l.1.abs() <= self.h / 2.0 + tol
            }
            Kind::Ellipse => {
                let l = self.to_local(p);
                let (a, b) = (self.w / 2.0 + tol, self.h / 2.0 + tol);
                a > 0.0 && b > 0.0 && (l.0 / a).powi(2) + (l.1 / b).powi(2) <= 1.0
            }
        }
    }

    /// The kind's own connection points (parts of the box from its centre): the middles of the
    /// sides of a box, the four extremes of an ellipse, the ends of a line, polyline or arc;
    /// none for a polygon or group (a group offers its members' points).
    pub fn default_conn(&self) -> Vec<P> {
        let part = |p: &P| {
            let f = |v: f64, b: f64| if b > 1e-9 { v / b } else { 0.0 };
            (f(p.0, self.base.0), f(p.1, self.base.1))
        };
        match self.kind {
            Kind::Rect | Kind::Text | Kind::Ellipse => vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)],
            Kind::Line => vec![(-0.5, 0.0), (0.5, 0.0)],
            Kind::Poly if !self.closed => self.pts.first().into_iter().chain(self.pts.last()).map(part).collect(),
            Kind::Arc => self.pts.first().into_iter().chain(self.pts.get(2)).map(part).collect(),
            Kind::Poly | Kind::Group => Vec::new(),
        }
    }

    /// The shape's own connection points as parts of its box.
    pub fn conn_local(&self) -> Vec<P> {
        self.conn.clone().unwrap_or_else(|| self.default_conn())
    }

    /// A part of the box (from the centre) on the page.
    pub fn part_to_page(&self, f: P) -> P {
        self.to_page((f.0 * self.w, f.1 * self.h))
    }

    /// A page point as part of the box (from the centre); 0 along a side without length.
    pub fn page_to_part(&self, p: P) -> P {
        let l = self.to_local(p);
        let f = |v: f64, b: f64| if b > 1e-9 { v / b } else { 0.0 };
        (f(l.0, self.w), f(l.1, self.h))
    }

    /// The shape's own connection points on the page (without a group's members).
    pub fn own_conn_points(&self) -> Vec<P> {
        self.conn_local().into_iter().map(|f| self.part_to_page(f)).collect()
    }

    /// Give the shape exactly these connection points (page points).
    pub fn set_conn_page(&mut self, pts: &[P]) {
        let parts = pts.iter().map(|p| self.page_to_part(*p)).collect();
        self.conn = Some(parts);
    }

    /// Control handle `i` on the page.
    pub fn control_page(&self, i: usize) -> Option<P> {
        let c = self.controls.get(i)?;
        Some(self.to_page((c.x - self.w / 2.0, c.y - self.h / 2.0)))
    }

    /// Drag control handle `i` to page point `p` (as far as its motion and limits allow).
    pub fn drag_control(&mut self, i: usize, p: P) {
        let l = self.to_local(p);
        let (w, h) = (self.w, self.h);
        let Some(c) = self.controls.get_mut(i) else { return };
        let (x, y) = (l.0 + w / 2.0, l.1 + h / 2.0);
        match c.motion {
            Motion::Free => (c.x, c.y) = (x, y),
            Motion::Horizontal => c.x = x,
            Motion::Vertical => c.y = y,
        }
        c.clamp();
    }

    /// The text block (the whole shape when none is set).
    pub fn text_block(&self) -> TextBlock {
        self.tb.clone().unwrap_or_default()
    }

    /// The text block on the page.
    pub fn text_frame(&self) -> TextFrame {
        let b = self.text_block();
        let angle = if b.fixed { b.angle } else { norm_angle(self.angle + b.angle) };
        TextFrame { c: self.part_to_page(b.pin), w: b.w * self.w, h: b.h * self.h, angle }
    }

    /// Put the text block where `f` is on the page.
    pub fn set_text_frame(&mut self, f: &TextFrame) {
        let mut b = self.text_block();
        b.pin = self.page_to_part(f.c);
        if self.w > 1e-9 {
            b.w = (f.w / self.w).max(0.0);
        }
        if self.h > 1e-9 {
            b.h = (f.h / self.h).max(0.0);
        }
        b.angle = norm_angle(if b.fixed { f.angle } else { f.angle - self.angle });
        self.tb = Some(b);
    }

    /// Fix the text block to the page's X axis or let it turn with the shape; it stays where it is.
    pub fn set_text_fixed(&mut self, fixed: bool) {
        let f = self.text_frame();
        let mut b = self.text_block();
        b.fixed = fixed;
        self.tb = Some(b);
        self.set_text_frame(&f);
    }

    /// All connection points on the page, a group's members' included.
    pub fn conn_points(&self) -> Vec<P> {
        self.conn_points_depth(0)
    }

    fn conn_points_depth(&self, depth: usize) -> Vec<P> {
        let mut v = self.own_conn_points();
        if self.kind == Kind::Group && depth <= MAX_DEPTH {
            for c in &self.children {
                v.extend(c.conn_points_depth(depth + 1).into_iter().map(|p| self.inner_to_page(p)));
            }
        }
        v
    }

    /// The nearest place on the outline (of a group: on those of its members).
    pub fn edge_foot(&self, p: P) -> Option<EdgeFoot> {
        if self.kind == Kind::Group {
            return self.leaves().iter().filter_map(|s| s.edge_foot(p)).min_by(|a, b| dist(a.at, p).total_cmp(&dist(b.at, p)));
        }
        if self.kind == Kind::Ellipse {
            let at = self.to_page(foot_on_ellipse(self.w / 2.0, self.h / 2.0, self.to_local(p)));
            return Some(EdgeFoot { at, edge: None });
        }
        let (edge, at) = self.segments().into_iter().map(|(a, b)| ((a, b), foot_on(a, b, p))).min_by(|a, b| dist(a.1, p).total_cmp(&dist(b.1, p)))?;
        if self.kind == Kind::Arc
            && let Some((c, r)) = self.circle()
        {
            // On the circle itself, not on the pieces it is drawn with (its ends stay ends).
            let d = dist(p, c);
            let q = if d > 1e-9 { (c.0 + (p.0 - c.0) / d * r, c.1 + (p.1 - c.1) / d * r) } else { at };
            let at = if dist(q, at) <= r * 0.01 { q } else { at };
            return Some(EdgeFoot { at, edge: None });
        }
        Some(EdgeFoot { at, edge: Some(edge) })
    }

    /// The circle an arc lies on: its centre and radius.
    pub fn circle(&self) -> Option<(P, f64)> {
        let pts: Vec<P> = self.pts.iter().map(|p| self.inner_to_page(*p)).collect();
        match (self.kind, pts.as_slice()) {
            (Kind::Arc, [a, m, b]) => circle3(*a, *m, *b),
            _ => None,
        }
    }

    /// The eight handles for the size on the page (a line: its two ends; a connector: none).
    pub fn box_handles(&self) -> Vec<P> {
        self.handles(0.0).into_iter().filter(|(h, _)| self.link.is_none() && matches!(h, Handle::Size(..) | Handle::LineEnd(_))).map(|x| x.1).collect()
    }

    /// Points to snap to, with their kind.
    pub fn snap_points(&self) -> Vec<(P, PointKind)> {
        match self.kind {
            Kind::Line => {
                let (a, b) = self.ends();
                vec![(a, PointKind::End), (b, PointKind::End), (self.pin, PointKind::Mid)]
            }
            Kind::Rect | Kind::Text => {
                let (a, b) = (self.w / 2.0, self.h / 2.0);
                let mut v: Vec<(P, PointKind)> = self.corners().iter().map(|c| (*c, PointKind::End)).collect();
                for m in [(0.0, -b), (a, 0.0), (0.0, b), (-a, 0.0)] {
                    v.push((self.to_page(m), PointKind::Mid));
                }
                v.push((self.pin, PointKind::Center));
                v
            }
            Kind::Ellipse => {
                let (a, b) = (self.w / 2.0, self.h / 2.0);
                let mut v: Vec<(P, PointKind)> = [(a, 0.0), (0.0, b), (-a, 0.0), (0.0, -b)].iter().map(|m| (self.to_page(*m), PointKind::Mid)).collect();
                v.push((self.pin, PointKind::Center));
                v
            }
            Kind::Poly => {
                let pts: Vec<P> = self.pts.iter().map(|p| self.inner_to_page(*p)).collect();
                let mut v: Vec<(P, PointKind)> = pts.iter().map(|p| (*p, PointKind::End)).collect();
                // With corners of their own: the middles of the edges, not of the pieces of an arc.
                let edges: Vec<(P, P)> = if self.corners.is_empty() { self.segments() } else { self.edit_edges().into_iter().map(|e| (e.1, e.2)).collect() };
                for (a, b) in edges {
                    v.push((((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0), PointKind::Mid));
                }
                v
            }
            Kind::Arc => {
                let pts: Vec<P> = self.pts.iter().map(|p| self.inner_to_page(*p)).collect();
                let mut v = Vec::new();
                if let [a, m, b] = pts.as_slice() {
                    v.push((*a, PointKind::End));
                    v.push((*b, PointKind::End));
                    let path = arc_points(*a, *m, *b, 2);
                    if let Some(mid) = path.get(1) {
                        v.push((*mid, PointKind::Mid));
                    }
                    if let Some((c, _)) = circle3(*a, *m, *b) {
                        v.push((c, PointKind::Center));
                    }
                }
                v
            }
            Kind::Group => {
                let mut v: Vec<(P, PointKind)> = self.leaves().iter().flat_map(Shape::snap_points).collect();
                v.push((self.pin, PointKind::Center));
                v
            }
        }
    }

    /// Handles of the shape as selected alone: positions on the page. `rot_mm` is how far above
    /// the top edge the turning handle sits.
    pub fn handles(&self, rot_mm: f64) -> Vec<(Handle, P)> {
        // Behaviour › interaction style: as a line two ends, as a box eight handles; by default
        // as its kind says.
        let as_line = self.link.is_none() && self.behavior.as_line.unwrap_or(self.kind == Kind::Line);
        if as_line {
            let (a, b) = self.ends();
            return vec![(Handle::LineEnd(0), a), (Handle::LineEnd(1), b)];
        }
        // A connector is changed at its ends.
        if self.link.is_some() {
            let mut v: Vec<(Handle, P)> = crate::glue::link_ends(self).map(|(a, b)| vec![(Handle::LineEnd(0), a), (Handle::LineEnd(1), b)]).unwrap_or_default();
            if self.link.as_ref().is_some_and(|l| l.route == crate::glue::Route::Curve) {
                v.extend(crate::glue::bend_handle(self).map(|p| (Handle::Bend, p)));
            }
            let (pieces, corners) = crate::glue::way_handles(self);
            v.extend(corners.into_iter().map(|(i, p)| (Handle::Corner(u16::try_from(i).unwrap_or(u16::MAX)), p)));
            v.extend(pieces.into_iter().map(|(i, p)| (Handle::Piece(u16::try_from(i).unwrap_or(u16::MAX)), p)));
            return v;
        }
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        let mut v = Vec::new();
        for (x, y) in [(-1i8, -1i8), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)] {
            v.push((Handle::Size(x, y), self.to_page((a * f64::from(x), b * f64::from(y)))));
        }
        v.push((Handle::Rotate, self.to_page((0.0, b + rot_mm))));
        v
    }

    /// Drag size handle (`hx`, `hy`) to page point `p`: the opposite side stays put. With `keep`
    /// the proportions stay (corner handles).
    pub fn resize(&mut self, hx: i8, hy: i8, p: P, keep: bool) {
        let l = self.to_local(p);
        let (a, b) = (self.w / 2.0, self.h / 2.0);
        // The fixed point in local coordinates.
        let fx = -a * f64::from(hx);
        let fy = -b * f64::from(hy);
        let mut nw = if hx != 0 { (l.0 - fx) * f64::from(hx) } else { self.w };
        let mut nh = if hy != 0 { (l.1 - fy) * f64::from(hy) } else { self.h };
        nw = nw.max(0.0);
        nh = nh.max(0.0);
        if keep && hx != 0 && hy != 0 && self.w > 1e-9 && self.h > 1e-9 {
            let s = (nw / self.w).max(nh / self.h);
            nw = self.w * s;
            nh = self.h * s;
        }
        // New centre: from the fixed point half the new size towards the handle.
        let cx = if hx != 0 { fx + nw / 2.0 * f64::from(hx) } else { 0.0 };
        let cy = if hy != 0 { fy + nh / 2.0 * f64::from(hy) } else { 0.0 };
        self.pin = self.to_page((cx, cy));
        self.w = nw;
        self.h = nh;
    }

    /// The whole picture of a cropped picture shape in its own coordinates: left, bottom, right,
    /// top (the box is the visible part).
    pub fn picture_box(&self) -> Option<(f64, f64, f64, f64)> {
        let c = self.image.as_ref()?.crop;
        let (vw, vh) = ((1.0 - c[0] - c[2]).max(0.01), (1.0 - c[1] - c[3]).max(0.01));
        let (fw, fh) = (self.w / vw, self.h / vh);
        Some((-self.w / 2.0 - c[0] * fw, -self.h / 2.0 - c[1] * fh, self.w / 2.0 + c[2] * fw, self.h / 2.0 + c[3] * fh))
    }

    /// Crop a picture: the edges of handle (`hx`, `hy`) go to `p`, within the whole picture; the
    /// picture keeps its size and place on the page.
    pub fn crop_to(&mut self, hx: i8, hy: i8, p: P) {
        let Some((fl, fb, fr, ft)) = self.picture_box() else { return };
        let (fw, fh) = (fr - fl, ft - fb);
        if fw < 1e-9 || fh < 1e-9 {
            return;
        }
        let l = self.to_local(p);
        let (mut x0, mut x1, mut y0, mut y1) = (-self.w / 2.0, self.w / 2.0, -self.h / 2.0, self.h / 2.0);
        let (mx, my) = (0.02 * fw, 0.02 * fh);
        if hx < 0 {
            x0 = l.0.clamp(fl, (x1 - mx).max(fl));
        } else if hx > 0 {
            x1 = l.0.clamp((x0 + mx).min(fr), fr);
        }
        if hy < 0 {
            y0 = l.1.clamp(fb, (y1 - my).max(fb));
        } else if hy > 0 {
            y1 = l.1.clamp((y0 + my).min(ft), ft);
        }
        if let Some(pic) = &mut self.image {
            pic.crop = [(x0 - fl) / fw, (y0 - fb) / fh, (fr - x1) / fw, (ft - y1) / fh];
            pic.sanitize();
        }
        self.pin = self.to_page(((x0 + x1) / 2.0, (y0 + y1) / 2.0));
        self.w = x1 - x0;
        self.h = y1 - y0;
    }

    /// Show the whole picture again (Zuschnitt zurücksetzen), at the same scale and place.
    pub fn uncrop(&mut self) {
        let Some((fl, fb, fr, ft)) = self.picture_box() else { return };
        self.pin = self.to_page(((fl + fr) / 2.0, (fb + ft) / 2.0));
        self.w = fr - fl;
        self.h = ft - fb;
        if let Some(pic) = &mut self.image {
            pic.crop = [0.0; 4];
        }
    }

    /// Move end `which` (0 start, 1 end) of a line to `p`.
    pub fn move_end(&mut self, which: u8, p: P) {
        let (a, b) = self.ends();
        let (a, b) = if which == 0 { (p, b) } else { (a, p) };
        // Any other shape handled as a line: the other end stays, the height too.
        if self.kind != Kind::Line {
            let d = (b.0 - a.0, b.1 - a.1);
            let len = d.0.hypot(d.1);
            if len > 1e-9 {
                self.w = len;
                self.angle = norm_angle(d.1.atan2(d.0).to_degrees());
                self.pin = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            }
            return;
        }
        let text = std::mem::take(&mut self.text);
        let refp = self.refp;
        let style = std::mem::take(&mut self.style);
        let master = self.master.take();
        let name = self.name.take();
        let conn = self.conn.take();
        let tb = self.tb.take();
        let stuck = std::mem::take(&mut self.stuck);
        *self = Shape { text, refp, style, master, name, conn, tb, stuck, ..Shape::line(self.id, a, b) };
    }

    /// Turn so that the turning handle points at `p`; with `step` (degrees) in steps.
    pub fn rotate_to(&mut self, p: P, step: Option<f64>) {
        let (dx, dy) = (p.0 - self.pin.0, p.1 - self.pin.1);
        if dx.hypot(dy) < 1e-9 {
            return;
        }
        let mut a = dy.atan2(dx).to_degrees() - 90.0;
        if let Some(s) = step.filter(|s| *s > 0.0) {
            a = (a / s).round() * s;
        }
        self.angle = norm_angle(a);
    }

    /// The shape's own reference point on the page.
    pub fn ref_point(&self) -> P {
        self.reference(self.refp)
    }

    /// Turn to `angle` degrees around the reference point.
    pub fn turn_about_ref(&mut self, angle: f64) {
        let r = self.ref_point();
        self.angle = norm_angle(angle);
        self.set_reference(self.refp, r);
    }

    /// Scale the shape from the page origin by `f` (place and size; line widths and text sizes
    /// stay, as they are on paper).
    pub fn scale_from_origin(&mut self, f: f64) {
        if !(f.is_finite() && f > 0.0) {
            return;
        }
        self.pin = (self.pin.0 * f, self.pin.1 * f);
        self.w *= f;
        self.h *= f;
    }

    /// Move by (dx, dy).
    pub fn shift(&mut self, d: P) {
        self.pin = (self.pin.0 + d.0, self.pin.1 + d.1);
    }

    /// The point of reference `r` (−1, 0, 1 across and up) of the box on the page.
    pub fn reference(&self, r: (i8, i8)) -> P {
        self.to_page((self.w / 2.0 * f64::from(r.0), self.h / 2.0 * f64::from(r.1)))
    }

    /// Put reference point `r` at `p`.
    pub fn set_reference(&mut self, r: (i8, i8), p: P) {
        let now = self.reference(r);
        self.shift((p.0 - now.0, p.1 - now.1));
    }

    /// Bring values into safe ranges (they may come from a file).
    pub fn sanitize(&mut self) {
        self.sanitize_own();
        self.sanitize_inner(0);
    }

    fn sanitize_own(&mut self) {
        if let Some(t) = &mut self.frame {
            t.sanitize();
        }
        if let Some(d) = &mut self.dim {
            d.sanitize();
        }
        if let Some(u) = &mut self.unit {
            u.sanitize();
        }
        if let Some(p) = &mut self.plan {
            p.sanitize();
        }
        if let Some(b) = &mut self.solid {
            b.sanitize();
        }
        let fin = |v: f64| if v.is_finite() { v.clamp(-1e9, 1e9) } else { 0.0 };
        self.pin = (fin(self.pin.0), fin(self.pin.1));
        self.w = fin(self.w).abs();
        self.h = if self.kind == Kind::Line { 0.0 } else { fin(self.h).abs() };
        self.angle = norm_angle(fin(self.angle));
        if self.text.len() > 10_000 {
            let mut cut = 10_000;
            while !self.text.is_char_boundary(cut) {
                cut -= 1;
            }
            self.text.truncate(cut);
        }
        self.rich.clamp(self.text.chars().count());
        self.layers.truncate(100);
        for t in [&mut self.special.data1, &mut self.special.data2, &mut self.special.data3, &mut self.special.help] {
            if t.len() > 4000 {
                *t = t.chars().take(2000).collect();
            }
        }
        self.rich.runs.truncate(10_000);
        self.rich.paras.truncate(10_000);
        self.rich.links.truncate(100);
        if let Some(p) = &mut self.rich.path {
            p.offset = if p.offset.is_finite() { p.offset.clamp(-1000.0, 1000.0) } else { 0.0 };
        }
        if let Some(m) = &mut self.master {
            m.truncate(200);
        }
        if let Some(n) = &mut self.name {
            *n = n.chars().take(200).collect();
        }
        self.refp = (self.refp.0.clamp(-1, 1), self.refp.1.clamp(-1, 1));
        if let Some(p) = &mut self.image {
            p.sanitize();
        }
        if let Some(f) = &mut self.foreign {
            f.sanitize();
        }
        if let Some(b) = &mut self.tb {
            let f = |v: f64, lo: f64, hi: f64, d: f64| if v.is_finite() { v.clamp(lo, hi) } else { d };
            b.pin = (f(b.pin.0, -100.0, 100.0, 0.0), f(b.pin.1, -100.0, 100.0, 0.0));
            b.w = f(b.w, 0.0, 100.0, 1.0);
            b.h = f(b.h, 0.0, 100.0, 1.0);
            b.angle = norm_angle(f(b.angle, -1e6, 1e6, 0.0));
        }
        if let Some(cp) = &mut self.conn {
            cp.truncate(1000);
            let f = |v: f64| if v.is_finite() { v.clamp(-100.0, 100.0) } else { 0.0 };
            for p in cp {
                *p = (f(p.0), f(p.1));
            }
        }
        self.style.sanitize();
    }

    fn sanitize_inner(&mut self, depth: usize) {
        let fin = |v: f64| if v.is_finite() { v.clamp(-1e9, 1e9) } else { 0.0 };
        self.base = (fin(self.base.0).abs(), fin(self.base.1).abs());
        self.pts.truncate(10_000);
        self.holes.truncate(1000);
        for h in &mut self.holes {
            h.truncate(10_000);
            for p in h.iter_mut() {
                *p = (fin(p.0), fin(p.1));
            }
        }
        if self.kind != Kind::Poly {
            self.corners.clear();
        }
        let n = self.pts.len();
        self.corners.retain(|c| c.at < n);
        self.corners.sort_by_key(|c| c.at);
        self.corners.dedup_by_key(|c| c.at);
        for c in &mut self.corners {
            c.cut.sanitize();
        }
        self.holes.retain(|h| h.len() >= 3);
        if self.kind != Kind::Poly || !self.closed {
            self.holes.clear();
        }
        for p in &mut self.pts {
            *p = (fin(p.0), fin(p.1));
        }
        match self.kind {
            Kind::Poly if self.pts.len() < 2 => self.kind = Kind::Rect,
            Kind::Arc if self.pts.len() != 3 => {
                self.kind = if self.pts.len() >= 2 { Kind::Poly } else { Kind::Rect };
            }
            _ => {}
        }
        if self.kind != Kind::Group || depth >= MAX_DEPTH {
            self.children.clear();
        }
        self.children.truncate(10_000);
        for c in &mut self.children {
            c.sanitize_own();
            c.sanitize_inner(depth + 1);
        }
    }
}

/// The corners of a polyline/polygon rounded with radius `r` (8 steps per corner); a corner gets
/// a smaller radius when its edges are too short, the ends of a polyline stay sharp.
pub fn round_corners(pts: &[P], r: f64, closed: bool) -> Vec<P> {
    let n = pts.len();
    if n < 3 || r <= 1e-9 {
        return pts.to_vec();
    }
    let unit = |v: P| {
        let l = v.0.hypot(v.1);
        if l > 1e-12 { ((v.0 / l, v.1 / l), l) } else { ((0.0, 0.0), 0.0) }
    };
    let mut out = Vec::with_capacity(n * 9);
    for i in 0..n {
        let p = pts[i];
        if !closed && (i == 0 || i == n - 1) {
            out.push(p);
            continue;
        }
        let a = pts[(i + n - 1) % n];
        let b = pts[(i + 1) % n];
        let (u, lu) = unit((a.0 - p.0, a.1 - p.1));
        let (v, lv) = unit((b.0 - p.0, b.1 - p.1));
        let ang = (u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos();
        if lu < 1e-9 || lv < 1e-9 || ang < 1e-3 || std::f64::consts::PI - ang < 1e-3 {
            out.push(p);
            continue;
        }
        let half = ang / 2.0;
        // Distance from the corner to where the arc touches the edges, at most half an edge.
        let t = (r / half.tan()).min(lu / 2.0).min(lv / 2.0);
        let rr = t * half.tan();
        let (bis, _) = unit((u.0 + v.0, u.1 + v.1));
        let d = rr / half.sin();
        let c = (p.0 + bis.0 * d, p.1 + bis.1 * d);
        let p1 = (p.0 + u.0 * t, p.1 + u.1 * t);
        let p2 = (p.0 + v.0 * t, p.1 + v.1 * t);
        let a1 = (p1.1 - c.1).atan2(p1.0 - c.0);
        let a2 = (p2.1 - c.1).atan2(p2.0 - c.0);
        let mut da = a2 - a1;
        while da > std::f64::consts::PI {
            da -= std::f64::consts::TAU;
        }
        while da < -std::f64::consts::PI {
            da += std::f64::consts::TAU;
        }
        for k in 0..=8 {
            let t = a1 + da * f64::from(k) / 8.0;
            out.push((c.0 + rr * t.cos(), c.1 + rr * t.sin()));
        }
    }
    out
}

/// Bounds (x0, y0, x1, y1) of points.
pub fn bounds_of(points: &[P]) -> (f64, f64, f64, f64) {
    let b = points.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, p| (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1)));
    if b.0.is_finite() { b } else { (0.0, 0.0, 0.0, 0.0) }
}

/// Whether `p` lies inside the polygon (even-odd).
pub fn inside(p: P, poly: &[P]) -> bool {
    let mut c = false;
    let n = poly.len();
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + n - 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            c = !c;
        }
    }
    c
}

/// An angle in −180° < a ≤ 180°.
pub fn norm_angle(a: f64) -> f64 {
    if !a.is_finite() {
        return 0.0;
    }
    let r = (a + 180.0).rem_euclid(360.0) - 180.0;
    if r <= -180.0 + 1e-12 { 180.0 } else { r }
}

/// Intersections of the outlines of two shapes.
pub fn crossings(a: &Shape, b: &Shape) -> Vec<P> {
    let mut out = Vec::new();
    for (p, q) in a.segments() {
        for (r, s) in b.segments() {
            if let Some(x) = seg_cross(p, q, r, s) {
                out.push(x);
            }
        }
    }
    out
}

/// Undo and redo for the shapes of a page: whole states, at most `MAX` back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct History {
    undo: Vec<Vec<Shape>>,
    redo: Vec<Vec<Shape>>,
}

impl History {
    pub const MAX: usize = 200;

    /// Remember `before` as the state before a change.
    pub fn push(&mut self, before: Vec<Shape>) {
        self.undo.push(before);
        if self.undo.len() > Self::MAX {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Go back: returns the state to show, given the current one.
    pub fn undo(&mut self, now: Vec<Shape>) -> Option<Vec<Shape>> {
        let prev = self.undo.pop()?;
        self.redo.push(now);
        Some(prev)
    }

    pub fn redo(&mut self, now: Vec<Shape>) -> Option<Vec<Shape>> {
        let next = self.redo.pop()?;
        self.undo.push(now);
        Some(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_1_to_3_become_shape_data() {
        let mut m = Shape::from_drag(2, Kind::Rect, (0.0, 0.0), (5.0, 5.0));
        m.special.data3 = "innen".into();
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (5.0, 5.0));
        s.special.data1 = "A".into();
        s.special.help = "Hilfe".into();
        s.data.push(DataField { name: "data1".into(), value: "belegt".into(), ..Default::default() });
        s.children.push(m);
        s.free_fields_to_data();
        s.free_fields_to_data();
        assert_eq!(s.data.iter().map(|d| (d.name.as_str(), d.label.as_str(), d.value.as_str())).collect::<Vec<_>>(), [("data1", "", "belegt"), ("Data1_", "Daten 1", "A")]);
        assert_eq!(s.children[0].data[0].name, "Data3");
        assert_eq!(s.special, crate::sheet::Special { help: "Hilfe".into(), ..Default::default() });
    }

    #[test]
    fn cropping_keeps_the_picture_in_place() {
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (100.0, 50.0));
        s.image = Some(crate::media::Picture::new("0123456789abcdef.png", (200, 100)));
        // Cut a quarter away at the left: the box shrinks, the rest of the picture stays put.
        s.crop_to(-1, 0, (25.0, 25.0));
        assert!((s.w - 75.0).abs() < 1e-9 && (s.pin.0 - 62.5).abs() < 1e-9);
        assert!(s.image.as_ref().is_some_and(|p| (p.crop[0] - 0.25).abs() < 1e-9));
        // Not beyond the picture.
        s.crop_to(1, 1, (500.0, 500.0));
        assert!((s.w - 75.0).abs() < 1e-9 && (s.h - 50.0).abs() < 1e-9);
        s.uncrop();
        assert!((s.w - 100.0).abs() < 1e-9 && (s.pin.0 - 50.0).abs() < 1e-9);
        assert!(s.image.as_ref().is_some_and(|p| !p.cropped()));
    }

    fn near(a: P, b: P) -> bool {
        dist(a, b) < 1e-6
    }

    #[test]
    fn edit_points_of_boxes_lines_and_polygons() {
        // A box becomes a polygon on the first edit and keeps its format.
        let mut r = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (40.0, 20.0));
        r.style.fill = Some([1, 2, 3]);
        r.text = "A".into();
        let mut p = r.edit_points();
        assert_eq!(p.len(), 4);
        p[2] = (50.0, 30.0);
        r.set_edit_points(&p);
        assert_eq!((r.kind, r.closed), (Kind::Poly, true));
        assert!(near(r.edit_points()[2], (50.0, 30.0)) && near(r.edit_points()[0], (0.0, 0.0)));
        assert_eq!((r.style.fill, r.text.as_str()), (Some([1, 2, 3]), "A"));
        // A turned polygon stays turned.
        let mut t = Shape::poly(2, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], true);
        t.turn_about(30.0, (0.0, 0.0));
        let before = t.edit_points();
        let mut q = before.clone();
        q[1] = (q[1].0 + 2.0, q[1].1 + 1.0);
        t.set_edit_points(&q);
        assert!((t.angle - 30.0).abs() < 1e-9);
        for (a, b) in t.edit_points().iter().zip(&q) {
            assert!(near(*a, *b), "{a:?} {b:?}");
        }
        // Insert on an edge, remove again; a triangle keeps three points.
        assert!(t.insert_edit_point(0, (5.0, -1.0)));
        assert_eq!(t.edit_points().len(), 4);
        assert!(t.remove_edit_point(1));
        assert!(!t.remove_edit_point(0), "a polygon keeps three points");
        assert_eq!(t.edit_edges().len(), 3);
        // Line ends and arc points move; nothing to add or remove there.
        let mut l = Shape::line(3, (0.0, 0.0), (10.0, 0.0));
        l.set_edit_points(&[(0.0, 0.0), (0.0, 10.0)]);
        assert!(near(l.ends().1, (0.0, 10.0)));
        assert!(!l.insert_edit_point(0, (0.0, 5.0)) && l.edit_edges().is_empty());
        let mut a = Shape::arc(4, (0.0, 0.0), (5.0, 5.0), (10.0, 0.0));
        a.set_edit_points(&[(0.0, 0.0), (5.0, 3.0), (10.0, 0.0)]);
        assert!(near(a.edit_points()[1], (5.0, 3.0)));
        assert!(!Shape::from_drag(5, Kind::Ellipse, (0.0, 0.0), (5.0, 5.0)).point_editable());
    }

    #[test]
    fn polygon_corners_round() {
        let mut p = Shape::poly(1, &[(0.0, 0.0), (20.0, 0.0), (20.0, 20.0), (0.0, 20.0)], true);
        assert_eq!(p.outline().len(), 4);
        p.style.radius = 5.0;
        let o = p.outline();
        assert_eq!(o.len(), 36);
        // The corner (20, 0) is cut: no outline point closer than the radius allows.
        let corner = (20.0, 0.0);
        let min = o.iter().map(|q| dist(*q, corner)).fold(f64::INFINITY, f64::min);
        assert!((min - (5.0 * 2f64.sqrt() - 5.0)).abs() < 1e-6, "{min}");
        // Too large a radius is cut to half an edge; the ends of a polyline stay.
        let open = round_corners(&[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], 100.0, false);
        assert!(near(open[0], (0.0, 0.0)) && near(*open.last().unwrap_or(&(0.0, 0.0)), (10.0, 10.0)));
        assert!(open.iter().all(|q| q.0 >= -1e-9 && q.0 <= 10.0 + 1e-9));
    }

    #[test]
    fn rect_from_drag_and_corners() {
        let s = Shape::from_drag(1, Kind::Rect, (10.0, 40.0), (50.0, 20.0));
        assert!(near(s.pin, (30.0, 30.0)));
        assert_eq!((s.w, s.h), (40.0, 20.0));
        assert!(near(s.corners()[0], (10.0, 20.0)) && near(s.corners()[2], (50.0, 40.0)));
        assert!(s.hit((11.0, 21.0), 0.0) && !s.hit((9.0, 21.0), 0.5));
    }

    #[test]
    fn line_ends_and_hit() {
        let l = Shape::line(2, (0.0, 0.0), (30.0, 40.0));
        assert!((l.w - 50.0).abs() < 1e-9);
        let (a, b) = l.ends();
        assert!(near(a, (0.0, 0.0)) && near(b, (30.0, 40.0)));
        assert!(l.hit((15.0, 20.5), 1.0));
        assert!(!l.hit((15.0, 25.0), 1.0));
        let mut m = l.clone();
        m.move_end(1, (0.0, 10.0));
        assert!(near(m.ends().1, (0.0, 10.0)) && near(m.ends().0, (0.0, 0.0)));
    }

    #[test]
    fn turned_box() {
        let mut s = Shape::from_drag(3, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.angle = 90.0;
        // Now 10 wide and 20 high around (10, 5).
        let (x0, y0, x1, y1) = s.bounds();
        assert!((x1 - x0 - 10.0).abs() < 1e-9 && (y1 - y0 - 20.0).abs() < 1e-9);
        assert!(s.hit((10.0, 14.0), 0.0) && !s.hit((19.0, 5.0), 0.0));
    }

    #[test]
    fn resize_keeps_the_opposite_side() {
        let mut s = Shape::from_drag(4, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.resize(1, 1, (30.0, 20.0), false);
        assert!(near(s.corners()[0], (0.0, 0.0)) && near(s.corners()[2], (30.0, 20.0)));
        s.resize(-1, 0, (-10.0, 99.0), false);
        assert!((s.w - 40.0).abs() < 1e-9 && (s.h - 20.0).abs() < 1e-9);
        assert!(near(s.corners()[1], (30.0, 0.0)));
        // Turned shape: resizing works along its own axes.
        let mut t = Shape::from_drag(5, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        t.angle = 90.0;
        let fixed = t.corners()[0];
        let p = t.to_page((20.0, 10.0));
        t.resize(1, 1, p, false);
        assert!(near(t.corners()[0], fixed));
        assert!((t.w - 30.0).abs() < 1e-9 && (t.h - 15.0).abs() < 1e-9);
        // Proportional.
        let mut k = Shape::from_drag(6, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        k.resize(1, 1, (40.0, 12.0), true);
        assert!((k.w - 40.0).abs() < 1e-9 && (k.h - 20.0).abs() < 1e-9);
    }

    #[test]
    fn rotate_and_reference() {
        let mut s = Shape::from_drag(7, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.rotate_to((0.0, 5.0), None);
        assert!((s.angle - 90.0).abs() < 1e-9);
        s.rotate_to((10.0 + 10.0, 5.0 + 9.0), Some(15.0));
        assert!((s.angle - -45.0).abs() < 1e-9);
        let mut r = Shape::from_drag(8, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        assert!(near(r.reference((-1, -1)), (0.0, 0.0)));
        r.set_reference((-1, -1), (5.0, 5.0));
        assert!(near(r.pin, (15.0, 10.0)));
        assert_eq!(norm_angle(270.0), -90.0);
        assert_eq!(norm_angle(-180.0), 180.0);
    }

    #[test]
    fn turning_about_the_reference_point() {
        let mut s = Shape::from_drag(13, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.refp = (-1, -1);
        s.turn_about_ref(90.0);
        // The bottom left corner stayed where it was.
        assert!(near(s.ref_point(), (0.0, 0.0)));
        assert!(near(s.pin, (-5.0, 10.0)));
        let mut l = Shape::line(14, (0.0, 0.0), (10.0, 0.0));
        l.refp = (1, 0);
        l.move_end(0, (2.0, 0.0));
        assert_eq!(l.refp, (1, 0), "moving an end keeps the reference point");
    }

    #[test]
    fn snap_points_and_crossings() {
        let s = Shape::from_drag(9, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        let pts = s.snap_points();
        assert_eq!(pts.iter().filter(|p| p.1 == PointKind::End).count(), 4);
        assert!(pts.iter().any(|p| p.1 == PointKind::Center && near(p.0, (10.0, 5.0))));
        let l = Shape::line(10, (-5.0, 5.0), (25.0, 5.0));
        let x = crossings(&s, &l);
        assert_eq!(x.len(), 2);
        assert!(x.iter().any(|p| near(*p, (0.0, 5.0))) && x.iter().any(|p| near(*p, (20.0, 5.0))));
        assert!(seg_cross((0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)).is_none());
        let e = Shape::from_drag(11, Kind::Ellipse, (0.0, 0.0), (20.0, 10.0));
        assert!(e.hit((10.0, 5.0), 0.0) && !e.hit((0.5, 0.5), 0.0));
    }

    #[test]
    fn rounded_corners_and_unfilled_pick() {
        let mut s = Shape::from_drag(15, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        s.style.radius = 50.0;
        assert_eq!(s.corner_radius(), 5.0, "at most half the shorter side");
        let o = s.outline();
        assert_eq!(o.len(), 36);
        assert!(o.iter().all(|p| p.0 >= -1e-9 && p.0 <= 20.0 + 1e-9 && p.1 >= -1e-9 && p.1 <= 10.0 + 1e-9));
        assert!(!o.iter().any(|p| near(*p, (0.0, 0.0))), "the corner is cut");
        s.style.fill = None;
        assert!(!s.hit((10.0, 5.0), 0.5), "no fill: the inside does not pick");
        assert!(s.hit((10.0, 0.2), 0.5));
        s.text = "A".into();
        assert!(s.hit((10.0, 5.0), 0.5), "with text it does");
        let mut l = Shape::line(16, (0.0, 0.0), (10.0, 0.0));
        l.style.end.kind = crate::style::EndKind::Filled;
        l.move_end(1, (20.0, 0.0));
        assert_eq!(l.style.end.kind, crate::style::EndKind::Filled, "moving an end keeps the format");
    }

    #[test]
    fn polylines_arcs_and_scaling() {
        let mut p = Shape::poly(1, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], true);
        assert_eq!((p.pin, p.w, p.h), ((5.0, 5.0), 10.0, 10.0));
        assert!(near(p.outline()[2], (10.0, 10.0)));
        p.style.fill = Some([1, 2, 3]);
        assert!(p.hit((8.0, 3.0), 0.1) && !p.hit((2.0, 8.0), 0.1), "inside the triangle only");
        p.resize(1, 1, (20.0, 20.0), false);
        assert!(near(p.outline()[2], (20.0, 20.0)), "{:?}", p.outline());
        let open = Shape::poly(2, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], false);
        assert_eq!(open.segments().len(), 2);
        assert!(!open.hit((8.0, 3.0), 0.1) && open.hit((10.0, 5.0), 0.1));
        let a = Shape::arc(3, (10.0, 0.0), (0.0, 10.0), (-10.0, 0.0));
        let path = a.path();
        assert!(path.iter().all(|q| (q.0.hypot(q.1) - 10.0).abs() < 1e-6), "on the circle");
        assert!(path.iter().all(|q| q.1 >= -1e-9), "the upper half, through the middle point");
        assert!((a.h - 10.0).abs() < 1e-6 && (a.w - 20.0).abs() < 1e-6);
        assert!(a.snap_points().iter().any(|(q, k)| *k == PointKind::Center && near(*q, (0.0, 0.0))));
        let json = serde_json::to_string(&a).unwrap_or_default();
        let back: Shape = serde_json::from_str(&json).unwrap_or_else(|_| Shape::line(0, (0.0, 0.0), (1.0, 1.0)));
        assert_eq!(back, a);
        let old: Shape = serde_json::from_str(r#"{"id":1,"kind":"Rect","pin":[0,0],"w":1,"h":1,"angle":0}"#).unwrap_or_else(|_| Shape::line(0, (0.0, 0.0), (1.0, 1.0)));
        assert!(old.pts.is_empty() && old.children.is_empty(), "old files read");
    }

    #[test]
    fn groups_move_scale_flip_and_ungroup() {
        let r = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        let l = Shape::line(2, (10.0, 0.0), (20.0, 10.0));
        let mut g = Shape::group(3, vec![r, l]);
        assert_eq!((g.pin, g.w, g.h), ((10.0, 5.0), 20.0, 10.0));
        let m = g.members();
        assert!(near(m[0].pin, (5.0, 5.0)) && near(m[1].ends().1, (20.0, 10.0)));
        g.shift((5.0, 0.0));
        assert!(near(g.members()[0].pin, (10.0, 5.0)));
        g.resize(1, 0, (45.0, 5.0), false);
        let m = g.members();
        assert!((m[0].w - 20.0).abs() < 1e-9 && near(m[1].ends().1, (45.0, 10.0)), "{:?}", m[1].ends());
        g.flip(true, g.pin);
        let m = g.members();
        assert!(near(m[1].ends().1, (5.0, 10.0)), "{:?}", m[1].ends());
        g.turn_about(90.0, g.pin);
        assert!((g.members()[0].angle - 90.0).abs() < 1e-9);
        g.restyle(&|st| st.line_w = 0.7);
        assert!(g.children.iter().all(|c| c.style.line_w == 0.7) && g.style.line.is_none());
        let mut next = 10;
        g.renumber(&mut next);
        assert_eq!((g.id, g.max_id(), next), (10, 12, 13));
        let nested = Shape::group(20, vec![g.clone(), Shape::from_drag(21, Kind::Ellipse, (50.0, 50.0), (60.0, 60.0))]);
        assert_eq!(nested.leaves().len(), 3);
        assert!(nested.hit(nested.leaves()[2].pin, 0.1));
        let mut deep = nested.clone();
        for _ in 0..40 {
            deep = Shape::group(1, vec![deep]);
        }
        deep.sanitize();
        let _ = deep.leaves();
    }

    #[test]
    fn history_undo_redo() {
        let mut h = History::default();
        let a = vec![];
        let b = vec![Shape::line(1, (0.0, 0.0), (1.0, 0.0))];
        h.push(a.clone());
        assert_eq!(h.undo(b.clone()), Some(a.clone()));
        assert_eq!(h.redo(a.clone()), Some(b.clone()));
        assert!(h.can_undo() && !h.can_redo());
        h.push(b);
        assert!(!h.can_redo());
    }

    #[test]
    fn text_block_follows_size_and_can_be_fixed() {
        let mut r = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        let f = r.text_frame();
        assert!(near(f.c, (10.0, 5.0)) && (f.w - 20.0).abs() < 1e-9 && (f.h - 10.0).abs() < 1e-9);
        r.set_text_frame(&TextFrame { c: (10.0, 12.0), w: 10.0, h: 4.0, angle: 30.0 });
        r.resize(1, 0, (40.0, 5.0), false);
        let f = r.text_frame();
        assert!(near(f.c, (20.0, 12.0)) && (f.w - 20.0).abs() < 1e-9 && (f.angle - 30.0).abs() < 1e-9, "{f:?}");
        // Turning the shape turns the block along, unless it is fixed.
        r.turn_about(90.0, r.pin);
        assert!((r.text_frame().angle - 120.0).abs() < 1e-9);
        r.set_text_fixed(true);
        let before = r.text_frame();
        r.turn_about(45.0, r.pin);
        let after = r.text_frame();
        assert!((after.angle - 120.0).abs() < 1e-9, "{after:?}");
        assert!(!near(after.c, before.c), "the block moves with the shape");
        r.set_text_fixed(false);
        assert!((r.text_frame().angle - 120.0).abs() < 1e-9);
        let mut bad = r.clone();
        bad.tb = Some(TextBlock { pin: (f64::NAN, 1e9), w: -1.0, h: f64::INFINITY, angle: f64::NAN, fixed: true });
        bad.sanitize();
        assert_eq!(bad.tb, Some(TextBlock { pin: (0.0, 100.0), w: 0.0, h: 1.0, angle: 0.0, fixed: true }));
    }

    #[test]
    fn connection_points_follow_size_turn_and_flip() {
        let mut r = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 10.0));
        let cp = r.conn_points();
        assert_eq!(cp.len(), 4);
        assert!(near(cp[1], (20.0, 5.0)));
        r.set_conn_page(&[(5.0, 10.0)]);
        r.resize(1, 0, (40.0, 5.0), false);
        assert!(near(r.conn_points()[0], (10.0, 10.0)), "{:?}", r.conn_points());
        r.flip(true, (20.0, 5.0));
        assert!(near(r.conn_points()[0], (30.0, 10.0)), "{:?}", r.conn_points());
        let l = Shape::line(2, (0.0, 0.0), (10.0, 0.0));
        assert_eq!(l.conn_points().len(), 2);
        let g = Shape::group(3, vec![r.clone(), l.clone()]);
        assert_eq!(g.conn_points().len(), 3);
        let poly = Shape::poly(4, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], false);
        let pc = poly.conn_points();
        assert!(near(pc[0], (0.0, 0.0)) && near(pc[1], (10.0, 10.0)), "{pc:?}");
        assert!(Shape::poly(5, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], true).conn_points().is_empty());
        let mut bad = r.clone();
        bad.conn = Some(vec![(f64::NAN, 1e9)]);
        bad.sanitize();
        assert_eq!(bad.conn, Some(vec![(0.0, 100.0)]));
    }

    #[test]
    fn json_round_trip_and_sanitize() {
        let s = Shape { text: "Pumpe".into(), ..Shape::from_drag(12, Kind::Ellipse, (0.0, 0.0), (5.0, 3.0)) };
        let back: Shape = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        let mut bad = Shape { w: f64::NAN, angle: 720.0, ..s };
        bad.sanitize();
        assert_eq!((bad.w, bad.angle), (0.0, 0.0));
    }
}
