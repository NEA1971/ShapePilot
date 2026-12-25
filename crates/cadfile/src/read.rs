//! CAD drawings as shapes: [`open`] reads a file, [`Source::picture`] draws it as lines (the
//! preview and the fixed picture), [`Source::shapes`] turns it into editable shapes.

use std::collections::BTreeMap;
use std::sync::Arc;

use cadcraft_color::{Color, Rgb as CRgb};
use cadcraft_doc::{
    self as cdoc, Common, DimKind as CDim, Dimension, Drawing, Entity, EntityKind, HAlign as CH, Insert, Lineweight, MText, Space, Text, VAlign as CV,
};
use cadcraft_doc::library;
use cadcraft_geom::{Bounds2, Ellipse as GEllipse, Mat3, Polyline, Vec2};
use cadcraft_render as render;
use cadcraft_shapes::dim::{self, Anchor, Dim, DimKind, DimStyle, Env};
use cadcraft_shapes::ops::{self, Op};
use cadcraft_shapes::page::Unit;
use cadcraft_shapes::pattern::{self, Family, Pattern};
use cadcraft_shapes::shapes::{DataField, Kind, P, Shape};
use cadcraft_shapes::style::{BLACK, Dash, HAlign, MM_PER_PT, Rgb, Seg, Style, TextStyle, VAlign};
use cadcraft_shapes::vecpic::{Piece, VecPic};

use crate::CAPITAL;

/// Blocks in blocks followed this deep.
const MAX_DEPTH: usize = 16;
/// Most shapes made from one drawing.
const MAX_SHAPES: usize = 200_000;
/// Line width where the drawing says none, mm.
const DEFAULT_LW: f64 = 0.25;
/// How far a curve made of straight pieces may be off, mm on paper.
const TOL: f64 = 0.02;

/// A drawing read from a file.
#[derive(Clone)]
pub struct Source {
    d: Arc<Drawing>,
    /// What the reader left out (in English, as the reader says it).
    pub notes: Vec<String>,
}

/// Model space, or a layout.
#[derive(Clone, Debug, PartialEq)]
pub struct SpaceInfo {
    pub space: Space,
    /// Empty for model space.
    pub name: String,
    /// Objects in it, those in blocks counted each time.
    pub objects: usize,
}

/// A layer of the file.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    /// Shown when the drawing was saved.
    pub visible: bool,
    pub objects: usize,
}

/// How a drawing is taken over.
#[derive(Clone, Debug)]
pub struct Opts {
    pub space: Space,
    /// The layers to take, by name.
    pub layers: Vec<String>,
    /// mm on the page per drawing unit.
    pub k: f64,
    /// Everything black.
    pub black: bool,
    /// Where the middle goes on the page, mm.
    pub at: P,
    /// Dimensions become ShapePilot dimensions, for this page (`None`: lines and text).
    pub dims: Option<Env>,
    /// mm per drawing unit.
    pub unit: f64,
}

/// What [`Source::shapes`] gives.
#[derive(Clone, Debug, Default)]
pub struct Made {
    /// The shapes; `layers` of each holds the place in [`Made::layers`].
    pub shapes: Vec<Shape>,
    /// The layers used: name and whether it is printed.
    pub layers: Vec<(String, bool)>,
    /// Endless lines: a point and the angle in degrees.
    pub clines: Vec<(P, f64)>,
    /// What could not be turned into shapes: kind and number.
    pub skipped: BTreeMap<String, usize>,
    /// Dimensions taken over as such, and those that became lines and text.
    pub dims: usize,
    pub plain_dims: usize,
}

/// Read a DXF or DWG file.
pub fn open(bytes: &[u8], name: &str) -> Result<Source, String> {
    let d = cadcraft_io::read(bytes, name).map_err(|e| e.to_string())?;
    let mut notes = d.read_notes.clone();
    notes.extend(d.skipped_records.iter().map(|(k, n)| format!("{k}: {n}")));
    Ok(Source { d: Arc::new(d), notes })
}

impl Source {
    /// Model space and the layouts that hold more than views of it.
    pub fn spaces(&self) -> Vec<SpaceInfo> {
        let mut v = vec![SpaceInfo { space: Space::Model, name: String::new(), objects: self.count(&Space::Model) }];
        let mut l: Vec<&cdoc::Layout> =
            self.d.layouts.iter().filter(|l| l.entities.iter().any(|e| !Drawing::is_sheet_viewport(&Space::Paper(l.name.clone()), e))).collect();
        l.sort_by_key(|l| l.tab_order);
        for l in l {
            let space = Space::Paper(l.name.clone());
            v.push(SpaceInfo { objects: self.count(&space), name: l.name.clone(), space });
        }
        v
    }

    fn count(&self, space: &Space) -> usize {
        fn of(d: &Drawing, e: &Entity, depth: usize, known: &mut BTreeMap<String, usize>) -> usize {
            let EntityKind::Insert(i) = &e.kind else { return 1 };
            let each = match known.get(&i.block) {
                Some(n) => *n,
                None if depth > MAX_DEPTH => 1,
                None => {
                    let n = d.block(&i.block).map_or(1, |b| b.entities.iter().fold(0usize, |n, e| n.saturating_add(of(d, e, depth + 1, known))));
                    known.insert(i.block.clone(), n);
                    n
                }
            };
            each.saturating_mul(i.cols.max(1) as usize).saturating_mul(i.rows.max(1) as usize)
        }
        let mut known = BTreeMap::new();
        self.d.space(space).map_or(0, |s| s.iter().fold(0usize, |n, e| n.saturating_add(of(&self.d, e, 0, &mut known))))
    }

    /// The layers with objects in `space` (blocks used there included), by name.
    pub fn layers(&self, space: &Space) -> Vec<LayerInfo> {
        fn walk(d: &Drawing, e: &Entity, depth: usize, seen: &mut Vec<String>, n: &mut BTreeMap<String, usize>) {
            *n.entry(e.common.layer.clone()).or_default() += 1;
            if let EntityKind::Insert(i) = &e.kind
                && depth < MAX_DEPTH
                && !seen.contains(&i.block)
            {
                seen.push(i.block.clone());
                if let Some(b) = d.block(&i.block) {
                    b.entities.iter().for_each(|e| walk(d, e, depth + 1, seen, n));
                }
            }
        }
        let (mut n, mut seen) = (BTreeMap::new(), Vec::new());
        let has_views = self.d.space(space).is_some_and(|s| {
            s.iter().for_each(|e| walk(&self.d, e, 0, &mut seen, &mut n));
            space.is_paper() && s.iter().any(|e| matches!(e.kind, EntityKind::Viewport(_)))
        });
        if has_views {
            // A layout shows the model through its viewports.
            self.d.model.iter().for_each(|e| walk(&self.d, e, 0, &mut seen, &mut n));
        }
        n.into_iter()
            .map(|(name, objects)| {
                let visible = self.d.layer(&name).is_none_or(cdoc::Layer::visible) && !name.eq_ignore_ascii_case("Defpoints");
                LayerInfo { name, visible, objects }
            })
            .collect()
    }

    /// mm per drawing unit as the file says; `None` when it says nothing.
    pub fn unit(&self, space: &Space) -> Option<f64> {
        if let Space::Paper(n) = space {
            // Paper space is in paper units.
            return Some(if self.d.layout(n).and_then(|l| l.page.paper_mm) == Some(false) { 25.4 } else { 1.0 });
        }
        Some(match self.d.header.i64("INSUNITS", 0) {
            1 => 25.4,
            2 => 304.8,
            3 => 1_609_344.0,
            4 => 1.0,
            5 => 10.0,
            6 => 1000.0,
            7 => 1_000_000.0,
            8 => 25.4e-6,
            9 => 0.0254,
            10 => 914.4,
            11 => 1e-7,
            12 => 1e-6,
            13 => 1e-3,
            14 => 100.0,
            15 => 10_000.0,
            16 => 100_000.0,
            _ => return None,
        })
    }

    /// The drawing with only the wanted layers shown.
    fn with_layers(&self, layers: &[String]) -> Drawing {
        let mut d = (*self.d).clone();
        // Objects can name a layer the table does not have.
        let missing: Vec<&String> = layers.iter().filter(|n| d.layer(n).is_none()).collect();
        for n in missing {
            d.layers.push(cdoc::Layer::new(n));
        }
        for l in d.layers.iter_mut() {
            let on = layers.iter().any(|n| n.eq_ignore_ascii_case(&l.name));
            l.on = on;
            l.frozen = !on;
        }
        d
    }

    /// The drawing as lines and areas; `None` when nothing is to be seen. Also the middle of what
    /// it shows, in drawing units.
    pub fn picture(&self, o: &Opts) -> Option<(VecPic, P)> {
        let d = self.with_layers(&o.layers);
        let opts = render::Options { tolerance: TOL / o.k.max(1e-12), transparency: true, ..render::Options::default() };
        let list = render::build(&d, &o.space, &opts);
        // What is there, without endless lines.
        let mut b = Bounds2::EMPTY;
        for p in list.prims.iter().filter(|p| !matches!(p.kind, render::Kind::Infinite { .. })) {
            list.points(p).iter().filter(|q| q.is_finite()).for_each(|q| b.add(*q));
        }
        if b.is_empty() {
            return None;
        }
        // A line has no height, but a picture must.
        let least = 0.5 / o.k.max(1e-12);
        let grow = |a: f64, z: f64| if z - a < least { ((a + z - least) / 2.0, (a + z + least) / 2.0) } else { (a, z) };
        let ((x0, x1), (y0, y1)) = (grow(b.min.x, b.max.x), grow(b.min.y, b.max.y));
        let at = |q: &Vec2| [((q.x - x0) * o.k) as f32, ((q.y - y0) * o.k) as f32];
        let mut pieces: Vec<Piece> = Vec::with_capacity(list.prims.len());
        for p in &list.prims {
            let color = if matches!(p.kind, render::Kind::Mask) { [255, 255, 255] } else { paper_color(p.color, p.aci7, o.black) };
            let pts: Vec<[f32; 2]> = list.points(p).iter().filter(|q| q.is_finite()).map(at).collect();
            let width = match p.kind {
                render::Kind::Polyline if pts.len() > 1 => Some(if p.lw > 0.0 { p.lw } else { 0.13 }),
                render::Kind::Tris | render::Kind::Mask if pts.len() > 2 => None,
                _ => continue,
            };
            match pieces.last_mut() {
                // Triangles of one colour in one go.
                Some(l) if width.is_none() && l.width.is_none() && l.color == color && l.alpha == p.alpha() => l.pts.extend(pts),
                _ => pieces.push(Piece { color, alpha: p.alpha(), width, pts }),
            }
        }
        (!pieces.is_empty()).then(|| (VecPic { w: (x1 - x0) * o.k, h: (y1 - y0) * o.k, pieces }, ((x0 + x1) / 2.0, (y0 + y1) / 2.0)))
    }

    /// The drawing as shapes with its middle at `o.at`.
    pub fn shapes(&self, o: &Opts, middle: P) -> Made {
        let d = self.with_layers(&o.layers);
        let mut c = Conv { d: &d, o, middle, made: Made::default(), left: MAX_SHAPES };
        let mut out = Vec::new();
        if let Some(space) = d.space(&o.space) {
            let top = Ctx { m: Mat3::IDENTITY, layer: None, color: Color::Index(7), lw: Lineweight::Default, ltype: String::new(), depth: 0 };
            let mut views = false;
            for e in space.iter() {
                if let EntityKind::Viewport(v) = &e.kind {
                    views |= !v.is_sheet();
                    continue;
                }
                c.entity(e, &top, &mut out);
            }
            if views {
                out.splice(0..0, c.views());
            }
        }
        c.hang_dims(&mut out);
        c.made.shapes = out;
        c.made
    }
}

/// A colour for white paper: what is white on the screen of a CAD program is black here.
fn paper_color(c: CRgb, aci7: bool, black: bool) -> Rgb {
    if black || aci7 || (c.0 == 255 && c.1 == 255 && c.2 == 255) { BLACK } else { [c.0, c.1, c.2] }
}

/// What the contents of a block take from the block.
#[derive(Clone)]
struct Ctx {
    m: Mat3,
    layer: Option<String>,
    color: Color,
    lw: Lineweight,
    ltype: String,
    depth: usize,
}

/// The colour behind a pattern as AutoCAD keeps it: true colour or an index.
fn ground(e: &Common) -> Option<Color> {
    let at = e.xdata.iter().position(|t| t.code == 1001 && t.value.trim().eq_ignore_ascii_case(crate::HATCH_BACK))?;
    let v = e.xdata.get(at + 1).filter(|t| t.code == 1071)?.value.trim().parse::<i32>().ok()?.cast_unsigned();
    let [kind, r, g, b] = v.to_be_bytes();
    match kind {
        0xC2 => Some(Color::True(CRgb(r, g, b))),
        0xC3 if b > 0 => Some(Color::Index(b)),
        _ => None,
    }
}

/// The lines of a hatch's pattern on the page (mm).
struct Lines {
    /// One of ShapePilot's own patterns.
    own: Option<Pattern>,
    families: Vec<Family>,
    name: String,
    color: Rgb,
    back: Option<Rgb>,
}

impl Lines {
    /// The pattern for a shape with its middle at `pin`.
    fn at(&self, pin: P) -> Option<Pattern> {
        if let Some(p) = &self.own {
            return Some(p.clone());
        }
        let f = self.families.iter().map(|f| Family { origin: (f.origin.0 - pin.0, f.origin.1 - pin.1), ..f.clone() }).collect();
        Pattern::from_lines(&self.name, f, self.color)
    }
}

struct Conv<'a> {
    d: &'a Drawing,
    o: &'a Opts,
    middle: P,
    made: Made,
    /// How many shapes may still be made.
    left: usize,
}

/// Points, straight or bent, worked on in drawing units.
fn bare(common: &Common, kind: EntityKind) -> Entity {
    Entity { handle: cdoc::Handle(0), common: common.clone(), kind }
}

impl Conv<'_> {
    fn pt(&self, v: Vec2) -> P {
        ((v.x - self.middle.0) * self.o.k + self.o.at.0, (v.y - self.middle.1) * self.o.k + self.o.at.1)
    }

    fn skip(&mut self, what: &str) {
        *self.made.skipped.entry(what.to_string()).or_default() += 1;
    }

    fn layer_name(&self, e: &Common, c: &Ctx) -> String {
        match &c.layer {
            // Layer 0 in a block is the layer of the block reference.
            Some(l) if e.layer == "0" => l.clone(),
            _ => e.layer.clone(),
        }
    }

    fn layer_place(&mut self, name: &str) -> u32 {
        if let Some(i) = self.made.layers.iter().position(|l| l.0.eq_ignore_ascii_case(name)) {
            return i as u32;
        }
        let print = self.d.layer(name).is_none_or(|l| l.plot);
        self.made.layers.push((name.to_string(), print));
        (self.made.layers.len() - 1) as u32
    }

    fn rgb(&self, c: Color, layer: &str, ctx: &Ctx) -> Rgb {
        let of_layer = self.d.layer(layer).map_or(Color::Index(7), |l| l.color);
        let seven = match c {
            Color::ByLayer => of_layer == Color::Index(7),
            Color::ByBlock => ctx.color == Color::Index(7),
            c => c == Color::Index(7),
        };
        paper_color(c.resolve(of_layer, ctx.color), seven, self.o.black)
    }

    /// The colour, line width and kind of line an object is drawn with.
    fn style(&self, e: &Common, ctx: &Ctx) -> Style {
        let layer = self.layer_name(e, ctx);
        let l = self.d.layer(&layer);
        let lw = match e.lineweight {
            Lineweight::ByLayer => l.map_or(Lineweight::Default, |l| l.lineweight),
            Lineweight::ByBlock => ctx.lw,
            w => w,
        };
        let line_w = match lw {
            Lineweight::Mm100(v) => (f64::from(v) / 100.0).max(0.05),
            _ => DEFAULT_LW,
        };
        let named = |n: &str| n.eq_ignore_ascii_case("ByLayer") || n.is_empty();
        let lt = if named(&e.linetype) {
            l.map_or(String::new(), |l| l.linetype.clone())
        } else if e.linetype.eq_ignore_ascii_case("ByBlock") {
            ctx.ltype.clone()
        } else {
            e.linetype.clone()
        };
        let scale = self.d.header.f64("LTSCALE", 1.0) * e.ltscale * self.o.k * ctx.m.scale_factor();
        let (dash, dash_scale) = self.d.linetype(&lt).map_or((Dash::Solid, 100.0), |t| dash_of(t, scale, line_w));
        let transparency = match e.transparency {
            cdoc::Transparency::Percent(p) => p,
            _ => l.map_or(0, |l| l.transparency),
        };
        Style {
            fill: None,
            line: Some(self.rgb(e.color, &layer, ctx)),
            line_w,
            dash,
            dash_scale,
            transparency: transparency.min(100),
            ..Style::default()
        }
    }

    /// Add a shape with the object's look and layer.
    fn put(&mut self, mut s: Shape, style: Style, e: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        if self.left == 0 {
            self.skip("…");
            return;
        }
        self.left -= 1;
        let layer = self.layer_name(e, ctx);
        s.style = style;
        s.layers = vec![self.layer_place(&layer)];
        s.conn = Some(Vec::new());
        out.push(s);
    }

    /// A line or outline through points (drawing units of the block).
    fn way(&mut self, pts: &[Vec2], closed: bool, style: Style, e: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let mut v: Vec<P> = Vec::with_capacity(pts.len());
        for q in pts.iter().filter(|q| q.is_finite()) {
            let q = self.pt(ctx.m.apply(*q));
            if v.last().is_none_or(|l| (l.0 - q.0).hypot(l.1 - q.1) > 1e-6) {
                v.push(q);
            }
        }
        if closed && v.len() > 2 && v.first().zip(v.last()).is_some_and(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1) <= 1e-6) {
            v.pop();
        }
        let s = match v.as_slice() {
            [] | [_] => return,
            [a, b] => Shape::line(0, *a, *b),
            _ if closed => rectangle(&v).unwrap_or_else(|| Shape::poly(0, &v, true)),
            _ => Shape::poly(0, &v, false),
        };
        self.put(s, style, e, ctx, out);
    }

    fn ellipse(&mut self, g: &GEllipse, e: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let style = self.style(e, ctx);
        let t = g.transformed(&ctx.m);
        if g.is_full() && t.major.len() > 0.0 && t.ratio > 1e-9 {
            let c = self.pt(t.center);
            let (a, b) = (t.major.len() * self.o.k, t.major.len() * t.ratio * self.o.k);
            let mut s = Shape::from_drag(0, Kind::Ellipse, (c.0 - a, c.1 - b), (c.0 + a, c.1 + b));
            if (a - b).abs() > 1e-9 * a {
                s.angle = cadcraft_shapes::shapes::norm_angle(t.major.angle().to_degrees());
            }
            self.put(s, style, e, ctx, out);
            return;
        }
        let mut pts = Vec::new();
        g.tessellate(self.tol(ctx), &mut pts);
        self.way(&pts, false, style, e, ctx, out);
    }

    /// The tolerance for curves in the units of the block.
    fn tol(&self, ctx: &Ctx) -> f64 {
        TOL / (self.o.k * ctx.m.scale_factor()).max(1e-12)
    }

    fn arc(&mut self, center: Vec2, r: f64, start: f64, end: f64, e: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let sweep = cadcraft_geom::ccw_sweep(start, end);
        if ctx.m.similarity_scale().is_none() {
            let g = GEllipse { center, major: Vec2::X * r, ratio: 1.0, start, end };
            self.ellipse(&g, e, ctx, out);
            return;
        }
        let at = |a: f64| self.pt(ctx.m.apply(Vec2::polar(center, r, a)));
        let s = Shape::arc(0, at(start), at(start + sweep / 2.0), at(start + sweep));
        let style = self.style(e, ctx);
        self.put(s, style, e, ctx, out);
    }

    fn entity(&mut self, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        if !self.d.is_visible(e) {
            return;
        }
        let com = &e.common;
        match &e.kind {
            EntityKind::Line(l) => {
                let st = self.style(com, ctx);
                self.way(&[l.a.xy(), l.b.xy()], false, st, com, ctx, out);
            }
            EntityKind::Point(p) => {
                // A dot of half a millimetre.
                let c = self.pt(ctx.m.apply(p.p.xy()));
                let st = self.style(com, ctx);
                let s = Shape::from_drag(0, Kind::Ellipse, (c.0 - 0.25, c.1 - 0.25), (c.0 + 0.25, c.1 + 0.25));
                self.put(s, Style { fill: st.line, line: None, ..st }, com, ctx, out);
            }
            EntityKind::Circle(c) => self.ellipse(&GEllipse::full(c.center.xy(), Vec2::X * c.radius, 1.0), com, ctx, out),
            EntityKind::Arc(a) => self.arc(a.center.xy(), a.radius, a.start, a.end, com, ctx, out),
            EntityKind::Ellipse(g) => {
                let g = GEllipse { center: g.center.xy(), major: g.major.xy(), ratio: g.ratio, start: g.start, end: g.end };
                self.ellipse(&g, com, ctx, out);
            }
            EntityKind::LwPolyline(p) => self.polyline(p, e, ctx, out),
            EntityKind::Polyline3d(p) => {
                let st = self.style(com, ctx);
                let v: Vec<Vec2> = p.points.iter().map(|q| q.xy()).collect();
                self.way(&v, p.closed, st, com, ctx, out);
            }
            EntityKind::Spline(s) => {
                let st = self.style(com, ctx);
                let v = s.tessellate(self.tol(ctx));
                let closed = v.len() > 3 && v.first().zip(v.last()).is_some_and(|(a, b)| a.near(*b, self.tol(ctx) * 0.1));
                self.way(&v, closed, st, com, ctx, out);
            }
            EntityKind::Helix(h) => {
                let st = self.style(com, ctx);
                let v = h.spline().tessellate(self.tol(ctx));
                self.way(&v, false, st, com, ctx, out);
            }
            EntityKind::XLine(r) | EntityKind::Ray(r) if ctx.depth == 0 => {
                if self.made.clines.len() < 500 {
                    self.made.clines.push((self.pt(r.base.xy()), r.dir.xy().angle().to_degrees()));
                } else {
                    self.skip(e.kind.type_name());
                }
            }
            EntityKind::Text(t) => self.text(t, com, ctx, out),
            EntityKind::MText(t) => self.mtext(t, com, ctx, out),
            EntityKind::AttDef(a) => {
                // In a block it stands for the references' attributes; on its own its tag shows.
                if ctx.depth == 0 {
                    self.text(&Text { value: a.tag.clone(), ..a.text.clone() }, com, ctx, out);
                } else if a.constant && !a.invisible {
                    self.text(&a.text, com, ctx, out);
                }
            }
            EntityKind::Insert(i) => self.insert(i, e, ctx, out),
            EntityKind::Dimension(dm) => self.dimension(dm, e, ctx, out),
            EntityKind::Hatch(h) if h.solid || h.gradient.is_some() => self.hatch(h, None, e, ctx, out),
            EntityKind::Hatch(h) => match self.pattern(h, e, ctx) {
                Some(p) => self.hatch(h, Some(&p), e, ctx, out),
                None => {
                    let e = e.clone();
                    self.group(None, &e, ctx, out, |c, v| c.drawn(&e, ctx, v));
                }
            },
            EntityKind::Solid(s) | EntityKind::Trace(s) => {
                let c = &s.corners;
                let st = self.style(com, ctx);
                self.way(&[c[0].xy(), c[1].xy(), c[3].xy(), c[2].xy()], true, Style { fill: st.line, line: None, ..st }, com, ctx, out);
            }
            EntityKind::Region(r) => {
                let st = self.style(com, ctx);
                for l in &r.loops {
                    let v = Polyline { vertices: l.vertices.clone(), closed: true }.tessellate(self.tol(ctx));
                    self.way(&v, true, st.clone(), com, ctx, out);
                }
            }
            EntityKind::Wipeout(w) => {
                let st = Style { fill: Some([255, 255, 255]), line: None, ..Style::default() };
                self.way(w.vertices(), true, st, com, ctx, out);
            }
            EntityKind::Unknown(u) if !u.graphics.is_empty() => {
                self.group(None, e, ctx, out, |c, v| u.graphics.iter().for_each(|g| c.entity(g, ctx, v)))
            }
            EntityKind::MLeader(m) => self.group(None, e, ctx, out, |c, v| {
                let lines = cdoc::MLeader { text: None, block: None, ..m.clone() };
                c.drawn(&bare(com, EntityKind::MLeader(lines)), ctx, v);
                if let Some(t) = &m.text {
                    c.mtext(t, com, ctx, v);
                }
                if let Some(b) = &m.block {
                    c.insert(b, e, ctx, v);
                }
            }),
            EntityKind::Table(t) => self.group(None, e, ctx, out, |c, v| c.table(t, com, ctx, v)),
            EntityKind::Tolerance(t) => self.group(None, e, ctx, out, |c, v| c.tolerance(t, com, ctx, v)),
            EntityKind::Leader(_) | EntityKind::MLine(_) | EntityKind::Face3d(_) | EntityKind::PolyfaceMesh(_) => {
                self.group(None, e, ctx, out, |c, v| c.drawn(e, ctx, v));
            }
            EntityKind::Viewport(_) => {}
            k => self.skip(k.dxf_name()),
        }
    }

    /// The shapes `f` makes as one group (a single one stays by itself unless it has a name).
    fn group(&mut self, name: Option<String>, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>, f: impl FnOnce(&mut Self, &mut Vec<Shape>)) {
        let mut v = Vec::new();
        f(self, &mut v);
        if v.len() < 2 && name.is_none() {
            out.append(&mut v);
            return;
        }
        if v.is_empty() {
            return;
        }
        let mut g = Shape::group(0, v);
        g.name = name;
        g.conn = Some(Vec::new());
        g.layers = vec![self.layer_place(&self.layer_name(&e.common, ctx))];
        out.push(g);
    }

    fn polyline(&mut self, p: &cdoc::LwPolyline, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        let com = &e.common;
        let mut st = self.style(com, ctx);
        // One width all along is a line width; a changing one is drawn as an area.
        let widths = || p.vertices.iter().flat_map(|v| [v.start_width, v.end_width]);
        let first = widths().next().unwrap_or(0.0);
        let even = widths().all(|w| (w - first).abs() < 1e-9);
        let w = if even && first > 0.0 { first } else { p.const_width };
        if !even {
            let e = e.clone();
            self.group(None, &e, ctx, out, |c, v| c.drawn(&e, ctx, v));
            return;
        }
        if w > 0.0 {
            st.line_w = (w * self.o.k * ctx.m.scale_factor()).clamp(0.05, 50.0);
        }
        let pl = Polyline { vertices: p.vertices.clone(), closed: p.closed };
        if let ([a, b], false) = (p.vertices.as_slice(), p.closed)
            && let Some((g, _)) = cadcraft_geom::bulge_to_arc(a.p, b.p, a.bulge)
        {
            let n = out.len();
            self.arc(g.center, g.radius, g.start, g.end, com, ctx, out);
            if let Some(s) = out.get_mut(n) {
                s.style = st;
            }
            return;
        }
        let v = if p.vertices.iter().all(|v| v.bulge == 0.0) { p.vertices.iter().map(|v| v.p).collect() } else { pl.tessellate(self.tol(ctx)) };
        self.way(&v, p.closed, st, com, ctx, out);
    }

    /// An object as CADCraft draws it: lines and areas.
    fn drawn(&mut self, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        let opts = render::Options { tolerance: self.tol(ctx), ..render::Options::default() };
        let list = render::build_entities(self.d, [e], &opts);
        let base = self.style(&e.common, ctx);
        for p in &list.prims {
            let color = paper_color(p.color, p.aci7, self.o.black);
            // Dashes are pieces already here.
            let st = Style { line: Some(color), dash: Dash::Solid, dash_scale: 100.0, ..base.clone() };
            match p.kind {
                render::Kind::Polyline => {
                    let v = list.points(p);
                    let closed = v.len() > 3 && v.first().zip(v.last()).is_some_and(|(a, b)| a.near(*b, 1e-9));
                    self.way(v, closed, st, &e.common, ctx, out);
                }
                render::Kind::Tris => {
                    for r in list.fill_outlines(p) {
                        self.way(&r, true, Style { fill: Some(color), line: None, ..st.clone() }, &e.common, ctx, out);
                    }
                }
                _ => {}
            }
        }
    }

    /// The pattern of a hatch: its lines on the page, its colour and that of the ground between.
    fn pattern(&self, h: &cdoc::Hatch, e: &Entity, ctx: &Ctx) -> Option<Lines> {
        ctx.m.similarity_scale()?;
        let layer = self.layer_name(&e.common, ctx);
        let mut k = EntityKind::Hatch(h.clone());
        k.transform(&ctx.m);
        let EntityKind::Hatch(h) = k else { return None };
        let lines = if h.pattern_lines.is_empty() { library::pattern_for(self.d, &h.pattern)?.lines } else { h.pattern_lines.clone() };
        // More than a pattern keeps: as lines are drawn.
        if lines.is_empty() || lines.len() > 64 || lines.iter().any(|l| l.dashes.len() > 32) {
            return None;
        }
        let k = library::effective_hatch_pattern_scale(h.scale) * self.o.k;
        let turn = h.angle.to_degrees();
        // One of ours, not mirrored.
        let own = h.pattern.strip_prefix("SP_").map(str::to_ascii_lowercase).filter(|n| pattern::def_of(n).is_some()).map(|n| Pattern { spacing: k, angle: turn, ..Pattern::new(&n) });
        let own = own.filter(|p| {
            let f = p.families();
            f.len() == lines.len() && f.iter().zip(&lines).all(|(a, b)| ((a.angle - b.angle + 180.0).rem_euclid(360.0) - 180.0).abs() < 0.01 && (a.delta.1 - b.delta.1).abs() < 0.01)
        });
        let families = lines
            .iter()
            .map(|l| Family {
                angle: l.angle + turn,
                origin: self.pt(h.origin + Vec2::new(l.origin.0, l.origin.1).rotate(h.angle) * library::effective_hatch_pattern_scale(h.scale)),
                delta: (l.delta.0 * k, l.delta.1 * k),
                dashes: l.dashes.iter().map(|d| d * k).collect(),
            })
            .collect();
        let color = self.style(&e.common, ctx).line?;
        let p = Lines { own: own.map(|p| Pattern { color, ..p }), families, name: h.pattern.clone(), color, back: h.background.or_else(|| ground(&e.common)).map(|b| self.rgb(b, &layer, ctx)) };
        p.at((0.0, 0.0)).is_some().then_some(p)
    }

    /// The area of a hatch, filled or with `lines`.
    fn hatch(&mut self, h: &cdoc::Hatch, lines: Option<&Lines>, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        let layer = self.layer_name(&e.common, ctx);
        let st = self.style(&e.common, ctx);
        let fill = h.gradient.as_ref().map_or(st.line, |g| Some(self.rgb(g.color1, &layer, ctx)));
        let fill = lines.map_or(fill, |l| l.back);
        let look = |s: &Shape, st: &Style| Style { pattern: lines.and_then(|l| l.at(s.pin)), ..st.clone() };
        let st = Style { fill, line: None, ..st };
        let rings: Vec<Vec<P>> = h
            .loops
            .iter()
            .map(|l| {
                let v = Polyline { vertices: l.vertices.clone(), closed: true }.tessellate(self.tol(ctx));
                v.into_iter().filter(|q| q.is_finite()).map(|q| self.pt(ctx.m.apply(q))).collect::<Vec<P>>()
            })
            .filter(|r| r.len() > 2)
            .collect();
        let points: usize = rings.iter().map(Vec::len).sum();
        if rings.len() > 1 && points > 6000 {
            // Too much for working out holes: as triangles are drawn.
            let e = e.clone();
            self.group(None, &e, ctx, out, |c, v| c.drawn(&e, ctx, v));
            return;
        }
        if let [r] = rings.as_slice() {
            let s = Shape::poly(0, r, true);
            let st = look(&s, &st);
            self.put(s, st, &e.common, ctx, out);
            return;
        }
        // Covered an odd number of times: islands stay open.
        let areas = ops::boolean(Op::Combine, &rings.into_iter().map(|r| vec![r]).collect::<Vec<_>>());
        self.group(None, e, ctx, out, |c, v| {
            for a in areas {
                let s = Shape::poly_with_holes(0, &a.outer, &a.holes);
                let st = look(&s, &st);
                c.put(s, st, &e.common, ctx, v);
            }
        });
    }

    // ---- Texts ----

    /// The font of a text style.
    fn font(&self, style: &str) -> String {
        let Some(s) = self.d.text_style(style) else { return String::new() };
        let f = s.font.trim();
        let (stem, ext) = f.rsplit_once('.').unwrap_or((f, ""));
        if ext.eq_ignore_ascii_case("shx") || f.to_ascii_lowercase().contains("stroke") {
            return String::new();
        }
        if !matches!(ext.to_ascii_lowercase().as_str(), "ttf" | "ttc" | "otf") {
            return f.chars().take(100).collect();
        }
        match stem.to_ascii_lowercase().as_str() {
            "arial" | "arialbd" | "ariali" | "arialbi" => "Arial".into(),
            "arialn" | "arialnb" => "Arial Narrow".into(),
            "times" | "timesbd" | "timesi" => "Times New Roman".into(),
            "cour" | "courbd" => "Courier New".into(),
            "calibri" | "calibrib" => "Calibri".into(),
            "verdana" | "verdanab" => "Verdana".into(),
            "tahoma" | "tahomabd" => "Tahoma".into(),
            "segoeui" | "segoeuib" => "Segoe UI".into(),
            // Fonts made to look like the old CAD fonts, seldom installed.
            "txt" | "simplex" | "isocpeur" | "isocteur" | "romans" => String::new(),
            _ => stem.chars().take(100).collect(),
        }
    }

    fn text(&mut self, t: &Text, com: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let mut k = EntityKind::Text(t.clone());
        k.transform(&ctx.m);
        let EntityKind::Text(t) = k else { return };
        let value: String = cadcraft_fonts::decode_controls(&t.value).into_iter().map(|c| if c.0 == '⌀' { 'Ø' } else { c.0 }).collect();
        let h = match (t.halign, t.align_pt) {
            // Between two points: from the first, in the middle of both.
            (CH::Aligned | CH::Fit, Some(b)) => {
                let mid = t.insert.xy().mid(b.xy());
                let s = Label {
                    at: mid,
                    across: 0,
                    up: Up::Line,
                    height: self.d.text_height(&t),
                    turn: t.rotation,
                    text: value,
                    width: 0.0,
                    font: self.font(&t.style),
                };
                self.label(s, com, ctx, out);
                return;
            }
            (CH::Left, _) | (CH::Aligned | CH::Fit, None) => -1,
            (CH::Center | CH::Middle, _) => 0,
            (CH::Right, _) => 1,
        };
        let up = match (t.halign, t.valign) {
            (CH::Middle, _) | (_, CV::Middle) => Up::Middle,
            (_, CV::Top) => Up::Top,
            (_, CV::Bottom) => Up::Bottom,
            (_, CV::Baseline) => Up::Line,
        };
        let s = Label {
            at: t.justify_point(),
            across: h,
            up,
            height: self.d.text_height(&t),
            turn: t.rotation,
            text: value,
            width: 0.0,
            font: self.font(&t.style),
        };
        self.label(s, com, ctx, out);
    }

    fn mtext(&mut self, t: &MText, com: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let mut k = EntityKind::MText(t.clone());
        k.transform(&ctx.m);
        let EntityKind::MText(t) = k else { return };
        let text = cadcraft_fonts::plain_mtext(&t.contents);
        let text: String = cadcraft_fonts::decode_controls(&text).into_iter().map(|c| if c.0 == '⌀' { 'Ø' } else { c.0 }).collect();
        let a = t.attach.clamp(1, 9) - 1;
        let s = Label {
            at: t.insert.xy(),
            across: i8::try_from(a % 3).unwrap_or(0) - 1,
            up: [Up::Top, Up::Middle, Up::Bottom][usize::from(a / 3)],
            height: self.d.mtext_height(&t),
            turn: t.rotation,
            text,
            width: t.width,
            font: self.font(&t.style),
        };
        self.label(s, com, ctx, out);
    }

    /// Put a text whose point is `at` (already in drawing units of the page).
    fn label(&mut self, l: Label, com: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let text = l.text.trim_end();
        if text.trim().is_empty() || !l.at.is_finite() || !(l.height.is_finite() && l.height > 0.0) {
            return;
        }
        let em = (l.height * self.o.k / CAPITAL).clamp(0.05, 5000.0);
        let lines = text.lines().count().max(1) as f64;
        let longest = text.lines().map(|l| l.chars().count()).max().unwrap_or(1) as f64;
        let wrap = l.width > 0.0;
        // A little wider than in the file: other fonts run wider.
        let w = if wrap { l.width * self.o.k * 1.04 } else { longest * em * 0.62 + em * 0.5 };
        let lines = if wrap { lines.max((longest * em * 0.52 / w.max(0.01)).ceil()) } else { lines };
        let h = lines * em * 1.2;
        // From the point to the middle of the box, before turning.
        let x = -f64::from(l.across) * w / 2.0;
        let y = match l.up {
            // Capitals start a little below the top of the line.
            Up::Top => em * 0.22 - h / 2.0,
            Up::Middle => 0.0,
            Up::Bottom | Up::Line => h / 2.0 - em * 0.25,
        };
        let p = self.pt(l.at);
        let v = cadcraft_shapes::shapes::rot((x, y), l.turn.to_degrees());
        let c = (p.0 + v.0, p.1 + v.1);
        let mut s = Shape::from_drag(0, Kind::Text, (c.0 - w / 2.0, c.1 - h / 2.0), (c.0 + w / 2.0, c.1 + h / 2.0));
        s.angle = cadcraft_shapes::shapes::norm_angle(l.turn.to_degrees());
        s.text = text.to_string();
        let st = self.style(com, ctx);
        let look = TextStyle {
            font: l.font,
            size_pt: ((em / MM_PER_PT) * 100.0).round() / 100.0,
            color: st.line.unwrap_or(BLACK),
            halign: [HAlign::Left, HAlign::Center, HAlign::Right][usize::try_from(l.across + 1).unwrap_or(1).min(2)],
            valign: match l.up {
                Up::Top => VAlign::Top,
                Up::Middle => VAlign::Middle,
                Up::Bottom | Up::Line => VAlign::Bottom,
            },
            margin: 0.0,
            wrap,
            ..TextStyle::default()
        };
        self.put(s, Style { fill: None, line: None, text: look, ..Style::default() }, com, ctx, out);
    }

    // ---- Blocks ----

    fn insert(&mut self, i: &Insert, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        if ctx.depth >= MAX_DEPTH {
            self.skip("INSERT");
            return;
        }
        let Some(b) = self.d.block(&i.block).cloned() else {
            self.skip("INSERT");
            return;
        };
        if b.xref_path.is_some() && b.entities.is_empty() {
            self.skip("XREF");
            return;
        }
        let name = (!i.block.starts_with('*')).then(|| i.block.chars().take(200).collect::<String>());
        if i.clip.is_some() {
            let e = bare(&e.common, EntityKind::Insert(i.clone()));
            self.group(name, &e, ctx, out, |c, v| c.drawn(&e, ctx, v));
            return;
        }
        let layer = self.layer_name(&e.common, ctx);
        let color = match e.common.color {
            Color::ByLayer => self.d.layer(&layer).map_or(Color::Index(7), |l| l.color),
            Color::ByBlock => ctx.color,
            c => c,
        };
        let lw = match e.common.lineweight {
            Lineweight::ByLayer => self.d.layer(&layer).map_or(Lineweight::Default, |l| l.lineweight),
            Lineweight::ByBlock => ctx.lw,
            w => w,
        };
        let (cols, rows) = (i.cols.clamp(1, 1000), i.rows.clamp(1, 1000));
        for r in 0..rows {
            for q in 0..cols {
                if self.left == 0 {
                    return;
                }
                let step = Vec2::new(f64::from(q) * i.col_spacing, f64::from(r) * i.row_spacing).rotate(i.rotation);
                let mut one = i.clone();
                one.insert.x += step.x;
                one.insert.y += step.y;
                let inner = Ctx {
                    m: ctx.m.then_before(one.transform(b.base.xy())),
                    layer: Some(layer.clone()),
                    color,
                    lw,
                    ltype: e.common.linetype.clone(),
                    depth: ctx.depth + 1,
                };
                let n = out.len();
                self.group(name.clone(), e, ctx, out, |c, v| {
                    b.entities.iter().for_each(|e| c.entity(e, &inner, v));
                    for a in i.attribs.iter().filter(|a| a.shown()) {
                        let com = a.props.over(&e.common);
                        match a.multiline_text() {
                            Some(t) => c.mtext(&t, &com, ctx, v),
                            None => c.text(&a.text, &com, ctx, v),
                        }
                    }
                });
                if out.len() == n + 1
                    && let Some(g) = out.get_mut(n)
                {
                    // The question a block asks for a value names it best.
                    let asks = b.attdefs_by_tag();
                    let ask = |a: &cdoc::Attrib| match asks.get(&cdoc::TagKey(a.tag.as_str())).map(|e| &e.kind) {
                        Some(EntityKind::AttDef(d)) if a.prompt.trim().is_empty() => d.prompt.clone(),
                        _ => a.prompt.clone(),
                    };
                    g.data = i.attribs.iter().take(500).map(|a| field(a, &ask(a))).collect();
                }
            }
        }
    }

    // ---- Dimensions, tables, frames ----

    fn dimension(&mut self, dm: &Dimension, e: &Entity, ctx: &Ctx, out: &mut Vec<Shape>) {
        if ctx.depth == 0
            && let Some(mut s) = self.real_dim(dm, &e.common, ctx)
        {
            self.made.dims += 1;
            s.layers = vec![self.layer_place(&self.layer_name(&e.common, ctx))];
            out.push(s);
            return;
        }
        if ctx.depth == 0 {
            self.made.plain_dims += 1;
        }
        // As the file draws it, if it does.
        if let Some(b) = dm.block.as_ref().and_then(|b| self.d.block(b)).filter(|b| !b.entities.is_empty()).cloned() {
            let layer = self.layer_name(&e.common, ctx);
            let color = match e.common.color {
                Color::ByLayer => self.d.layer(&layer).map_or(Color::Index(7), |l| l.color),
                Color::ByBlock => ctx.color,
                c => c,
            };
            let inner = Ctx {
                m: ctx.m.then_before(Mat3::translate(dm.insertion_point.xy())),
                layer: Some(layer),
                color,
                depth: ctx.depth + 1,
                ..ctx.clone()
            };
            self.group(None, e, ctx, out, |c, v| {
                // Its points mark what is measured; they are not to be seen.
                b.entities.iter().filter(|e| !matches!(e.kind, EntityKind::Point(_))).for_each(|e| c.entity(e, &inner, v));
            });
            return;
        }
        let g = render::dimension_in(self.d, dm);
        let st = self.d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides);
        self.group(None, e, ctx, out, |c, v| {
            let look = c.style(&e.common, ctx);
            for l in &g.lines {
                c.way(l, false, look.clone(), &e.common, ctx, v);
            }
            for f in &g.fills {
                c.way(f, true, Style { fill: look.line, line: None, ..look.clone() }, &e.common, ctx, v);
            }
            if !g.value.is_empty() {
                let l = Label {
                    at: ctx.m.apply(g.text_pos),
                    across: 0,
                    up: Up::Middle,
                    height: g.text_height * ctx.m.scale_factor(),
                    turn: g.text_angle + ctx.m.rotation(),
                    text: g.value.replace('⌀', "Ø"),
                    width: 0.0,
                    font: c.font(&st.text_style),
                };
                c.label(l, &e.common, ctx, v);
            }
        });
    }

    /// The dimension as a ShapePilot dimension, if it can be one and then says the same.
    fn real_dim(&self, dm: &Dimension, com: &Common, ctx: &Ctx) -> Option<Shape> {
        let env = self.o.dims.as_ref()?;
        let st = self.d.dim_style(&dm.style).cloned().unwrap_or_default().with_overrides(&dm.overrides);
        let angular = matches!(dm.kind, CDim::Angular | CDim::Angular3P);
        // A drawing in mm may show its lengths in cm or m, by the style's factor.
        let factor = if angular { 1.0 } else { st.linear_factor };
        let shown_in = self.o.unit / factor;
        let unit = Unit::ALL.into_iter().find(|u| (f64::from(u.mm()) - shown_in).abs() < 1e-3 * shown_in)?;
        if !dm.marks.is_empty()
            || (!angular && !matches!(st.linear_unit, 2 | 6))
            || (angular && st.angular_unit != 0)
            || st.tolerance
            || st.limits
            || st.alt
            || st.suppress_dim1
            || st.suppress_dim2
            || st.suppress_ext1
            || st.suppress_ext2
            || dm.text.trim_matches(' ').is_empty() && !dm.text.is_empty()
        {
            return None;
        }
        let at = |v: cadcraft_geom::Vec3| self.pt(ctx.m.apply(v.xy()));
        let free = |v: &[P]| v.iter().map(|p| Anchor::free(*p)).collect::<Vec<_>>();
        // The kinds it could be, with their points and where the line runs.
        let mut tries: Vec<(DimKind, bool, Vec<Anchor>, P)> = Vec::new();
        match dm.kind {
            CDim::Linear { rotation } => {
                let q = rotation.rem_euclid(std::f64::consts::PI);
                let flat = q < 1e-6 || std::f64::consts::PI - q < 1e-6;
                let up = (q - std::f64::consts::FRAC_PI_2).abs() < 1e-6;
                // Turned along its two points it is an aligned one.
                let along = (dm.p14.xy() - dm.p13.xy()).angle().rem_euclid(std::f64::consts::PI);
                if !flat && !up && (q - along).abs() < 1e-6 {
                    tries.push((DimKind::Aligned, false, free(&[at(dm.p13), at(dm.p14)]), at(dm.defpt)));
                }
                if flat || up {
                    tries.push((DimKind::Linear, up, free(&[at(dm.p13), at(dm.p14)]), at(dm.defpt)));
                }
            }
            CDim::Aligned => tries.push((DimKind::Aligned, false, free(&[at(dm.p13), at(dm.p14)]), at(dm.defpt))),
            CDim::Angular3P => tries.push((DimKind::Angle, false, free(&[at(dm.p15), at(dm.p13), at(dm.p14)]), at(dm.defpt))),
            CDim::Angular => {
                let (a, b, c, d) = (dm.p13.xy(), dm.p14.xy(), dm.p15.xy(), dm.defpt.xy());
                let v = cadcraft_geom::line_line_infinite(a, b, c, d)?.0;
                for p in [a, b] {
                    for q in [c, d] {
                        if p.dist(v) > 1e-9 && q.dist(v) > 1e-9 {
                            tries.push((DimKind::Angle, false, free(&[self.pt(v), self.pt(p), self.pt(q)]), at(dm.p16)));
                        }
                    }
                }
            }
            CDim::Radius => tries.push((DimKind::Radius, false, free(&[at(dm.defpt), at(dm.p15)]), at(dm.text_mid))),
            CDim::Diameter => {
                let c = self.pt(ctx.m.apply(dm.defpt.xy().mid(dm.p15.xy())));
                tries.push((DimKind::Diameter, false, free(&[c, at(dm.p15)]), at(dm.text_mid)));
            }
            CDim::Ordinate { .. } | CDim::ArcLength => {}
        }
        let shown = render::dimension_in(self.d, dm);
        let want = if angular { shown.measurement.to_degrees() } else { shown.measurement * self.o.unit };
        let scale = st.effective_scale(self.d.header.f64("DIMSCALE", 1.0)) * self.o.k;
        let layer = self.layer_name(com, ctx);
        let color = |c: Color| match c {
            Color::ByBlock => self.rgb(com.color, &layer, ctx),
            c => self.rgb(c, &layer, ctx),
        };
        let arrow = if st.tick_size > 0.0
            || st.arrow_block.to_ascii_uppercase().contains("TICK")
            || st.arrow_block.to_ascii_uppercase().contains("OBLIQUE")
        {
            dim::Arrow::Slash
        } else if st.arrow_block.to_ascii_uppercase().contains("OPEN") {
            dim::Arrow::Open
        } else {
            dim::Arrow::Filled
        };
        // Zeros at the end left out by the style: as many decimals as this value needs.
        let mut decimals = if angular { st.angular_decimals } else { st.decimals }.min(6);
        if (if angular { st.angular_zero_suppression & 2 } else { st.zero_suppression & 8 }) != 0 {
            let v = if angular { shown.measurement.to_degrees() } else { shown.measurement * factor };
            let fits = |n: u8| {
                let f = 10f64.powi(i32::from(n));
                let g = 10f64.powi(i32::from(decimals));
                ((v * g).round() / g - (v * f).round() / f).abs() < 1e-9 * v.abs().max(1.0)
            };
            decimals = (0..=decimals).find(|n| fits(*n)).unwrap_or(decimals);
        }
        let mut look = DimStyle {
            font: self.font(&st.text_style),
            size_pt: ((st.text_height * scale / CAPITAL / MM_PER_PT) * 100.0).round() / 100.0,
            color: color(st.dim_line_color),
            line_w: match st.dim_lineweight {
                w @ 1.. => f64::from(w) / 100.0,
                _ => env.style.line_w,
            },
            arrow,
            arrow_len: if st.tick_size > 0.0 { st.tick_size * std::f64::consts::SQRT_2 * 2.0 } else { st.arrow_size } * scale,
            decimals,
            unit,
            show_unit: false,
            gap: st.ext_offset * scale,
            over: st.ext_extend * scale,
            step: st.baseline_spacing * scale,
        };
        look.sanitize();
        let mut d = Dim { look: Some(look), ..Dim::default() };
        // "ca. <>" is text around the value, anything else a value of its own.
        let around = |t: &str| t.split_once("<>").map(|(a, b)| (a.to_string(), b.to_string()));
        let plain = |t: &str| cadcraft_fonts::plain_mtext(t).replace("%%c", "Ø").replace("%%d", "°").replace("%%p", "±").replace('⌀', "Ø");
        if !st.post.is_empty() && !angular {
            (d.before, d.after) = around(&st.post).unwrap_or((String::new(), st.post.clone()));
        }
        if !dm.text.is_empty() {
            let t = plain(&dm.text);
            match around(&t) {
                Some((a, b)) => (d.before, d.after) = (a, b),
                None => {
                    (d.before, d.after) = (String::new(), String::new());
                    d.text = Some(t);
                }
            }
        }
        if d.before.contains("\\") || d.after.contains("\\") {
            return None;
        }
        tries.into_iter().find_map(|(kind, vertical, pts, pos)| {
            let d = Dim { kind, vertical, pts, ..d.clone() };
            let s = dim::make_from(0, &d, pos, env)?;
            let v = dim::value(&s, env.ratio)?;
            // It must say what the CAD program said.
            ((v - want).abs() <= 1e-4 * want.abs().max(1e-3)).then_some(s)
        })
    }

    /// Let dimensions hang on the shapes at their points.
    fn hang_dims(&mut self, out: &mut [Shape]) {
        if self.made.dims == 0 || out.len().saturating_mul(self.made.dims) > 20_000_000 {
            return;
        }
        // An id each for the time being: dimensions refer to shapes by it.
        let mut next = 1;
        for s in out.iter_mut() {
            s.renumber(&mut next);
        }
        let others: Vec<&Shape> = out.iter().filter(|s| s.dim.is_none()).collect();
        let hung: Vec<(usize, Vec<Option<dim::On>>)> = out
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let (pts, _) = dim::on_page(s)?;
                Some((i, pts.iter().map(|p| dim::anchor_at(others.iter().copied(), *p).to).collect()))
            })
            .collect();
        for (i, to) in hung {
            if let Some(d) = out.get_mut(i).and_then(|s| s.dim.as_deref_mut()) {
                for (a, t) in d.pts.iter_mut().zip(to) {
                    a.to = t;
                }
            }
        }
    }

    fn table(&mut self, t: &cdoc::Table, com: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let g = render::table_geometry(self.d, t);
        let with = |c: Color| Common { color: if c == Color::ByBlock { com.color } else { c }, ..com.clone() };
        for f in &g.fills {
            let com = with(f.color);
            let st = self.style(&com, ctx);
            self.way(&f.corners, true, Style { fill: st.line, line: None, ..st }, &com, ctx, out);
        }
        for l in &g.lines {
            let com = Common { lineweight: l.lineweight, ..with(l.color) };
            let st = self.style(&com, ctx);
            self.way(&[l.a, l.b], false, st, &com, ctx, out);
        }
        for x in &g.texts {
            let m = MText {
                insert: x.at.to3(0.0),
                height: x.height,
                width: x.wrap_width,
                attach: x.attach,
                rotation: 0.0,
                style: x.style.clone(),
                contents: x.text.clone(),
                line_spacing: 1.0,
                line_spacing_exact: false,
                columns: None,
                background: None,
            };
            self.mtext(&m, &with(x.color), ctx, out);
        }
    }

    fn tolerance(&mut self, t: &cdoc::Tolerance, com: &Common, ctx: &Ctx, out: &mut Vec<Shape>) {
        let g = render::tolerance_in(self.d, t);
        let st = self.style(com, ctx);
        for p in g.frame.iter().chain(&g.symbols) {
            match p {
                cdoc::GdtPrim::Line(v) => self.way(v, false, st.clone(), com, ctx, out),
                cdoc::GdtPrim::Circle { center, radius } => self.ellipse(&GEllipse::full(*center, Vec2::X * *radius, 1.0), com, ctx, out),
                cdoc::GdtPrim::Arc { center, radius, start, end } => self.arc(*center, *radius, *start, *end, com, ctx, out),
                cdoc::GdtPrim::Fill(v) => self.way(v, true, Style { fill: st.line, line: None, ..st.clone() }, com, ctx, out),
            }
        }
        for x in &g.texts {
            let l = Label {
                at: ctx.m.apply(x.pos),
                across: -1,
                up: Up::Line,
                height: x.height * ctx.m.scale_factor(),
                turn: x.rotation + ctx.m.rotation(),
                text: x.value.clone(),
                width: 0.0,
                font: String::new(),
            };
            self.label(l, com, ctx, out);
        }
    }

    /// What a layout shows of the model through its viewports: lines, cut at their edges.
    fn views(&mut self) -> Vec<Shape> {
        let opts = render::Options { tolerance: TOL / self.o.k.max(1e-12), text: true, ..render::Options::default() };
        let list = render::build(self.d, &self.o.space, &opts);
        let ctx = Ctx { m: Mat3::IDENTITY, layer: None, color: Color::Index(7), lw: Lineweight::Default, ltype: String::new(), depth: 1 };
        let com = Common::default();
        let mut v = Vec::new();
        for p in list.prims.iter().filter(|p| p.handle == render::VIEWPORT_CONTENT) {
            let color = paper_color(p.color, p.aci7, self.o.black);
            let st = Style { fill: None, line: Some(color), line_w: if p.lw > 0.0 { f64::from(p.lw) } else { 0.13 }, ..Style::default() };
            match p.kind {
                render::Kind::Polyline => self.way(list.points(p), false, st, &com, &ctx, &mut v),
                render::Kind::Tris => {
                    for r in list.fill_outlines(p) {
                        self.way(&r, true, Style { fill: Some(color), line: None, ..st.clone() }, &com, &ctx, &mut v);
                    }
                }
                _ => {}
            }
        }
        if v.len() < 2 {
            return v;
        }
        let mut g = Shape::group(0, v);
        g.conn = Some(Vec::new());
        g.layers = vec![self.layer_place("0")];
        vec![g]
    }
}

/// A text to put.
struct Label {
    /// Its point, in drawing units (after all blocks).
    at: Vec2,
    /// −1: the point is at its left, 0 in the middle, 1 at its right.
    across: i8,
    up: Up,
    /// Of a capital letter.
    height: f64,
    turn: f64,
    text: String,
    /// Wraps at this width (0: not).
    width: f64,
    font: String,
}

/// Where the point is, up and down.
#[derive(Clone, Copy)]
enum Up {
    Top,
    Middle,
    Bottom,
    /// On the line the letters stand on.
    Line,
}

/// An attribute as shape data.
fn field(a: &cdoc::Attrib, ask: &str) -> DataField {
    DataField {
        name: cadcraft_shapes::shapes::data_name(&a.tag),
        label: if ask.trim().is_empty() { a.tag.clone() } else { ask.trim().to_string() },
        value: a.text.value.chars().take(4000).collect(),
        invisible: false,
        ..DataField::default()
    }
}

/// A closed outline of four corners at right angles as a box.
fn rectangle(v: &[P]) -> Option<Shape> {
    let [a, b, c, d] = v else { return None };
    let sub = |p: &P, q: &P| (q.0 - p.0, q.1 - p.1);
    let (u, w) = (sub(a, b), sub(b, c));
    let (lu, lw) = (u.0.hypot(u.1), w.0.hypot(w.1));
    let near = |p: P, q: P| (p.0 - q.0).hypot(p.1 - q.1) < 1e-4 * (lu + lw);
    if lu < 1e-6 || lw < 1e-6 || (u.0 * w.0 + u.1 * w.1).abs() > 1e-6 * lu * lw || !near(sub(a, b), sub(d, c)) {
        return None;
    }
    let m = ((a.0 + c.0) / 2.0, (a.1 + c.1) / 2.0);
    let mut s = Shape::from_drag(0, Kind::Rect, (m.0 - lu / 2.0, m.1 - lw / 2.0), (m.0 + lu / 2.0, m.1 + lw / 2.0));
    // Turned as little as possible.
    let deg = u.1.atan2(u.0).to_degrees().rem_euclid(180.0);
    let deg = if deg > 90.0 + 1e-6 { deg - 180.0 } else { deg };
    if (deg.abs() - 90.0).abs() < 1e-6 {
        s = Shape::from_drag(0, Kind::Rect, (m.0 - lw / 2.0, m.1 - lu / 2.0), (m.0 + lw / 2.0, m.1 + lu / 2.0));
    } else if deg.abs() > 1e-6 {
        s.angle = deg;
    }
    Some(s)
}

/// The kind of line nearest to a CAD linetype drawn at `scale` (mm per pattern unit), and its size
/// in per cent.
fn dash_of(t: &cdoc::Linetype, scale: f64, line_w: f64) -> (Dash, f64) {
    let dots = t.pattern.iter().filter(|e| e.length == 0.0).count();
    let dashes: Vec<f64> = t.pattern.iter().map(|e| e.length).filter(|l| *l > 0.0).collect();
    let uneven = dashes.iter().copied().fold(0.0, f64::max) > 1.8 * dashes.iter().copied().fold(f64::INFINITY, f64::min);
    let total = t.pattern_length() * scale;
    if t.pattern.is_empty() || !(total.is_finite() && total > 1e-6) {
        return (Dash::Solid, 100.0);
    }
    let kind = match (dashes.len(), dots) {
        (0, 0) => return (Dash::Solid, 100.0),
        (0, _) => Dash::Dotted,
        (1, 0) => Dash::Dashed,
        (_, 0) if uneven => Dash::LongShort,
        (_, 0) => Dash::Dashed,
        (1, 1) => Dash::DashDot,
        (_, 1) => Dash::DashDashDot,
        _ => Dash::DashDotDot,
    };
    let own = |k: Dash| k.segments(line_w, 100.0).iter().map(|s| if let Seg::Dash(l) | Seg::Gap(l) = s { *l } else { 0.0 }).sum::<f64>().max(1e-6);
    // Dashes come in three lengths: the one that needs the least change.
    let kind = if kind == Dash::Dashed {
        let repeats = dashes.len().max(1) as f64;
        [Dash::DashedShort, Dash::Dashed, Dash::DashedLong]
            .into_iter()
            .min_by(|a, b| {
                let f = |k: Dash| (total / repeats / own(k)).ln().abs();
                f(*a).total_cmp(&f(*b))
            })
            .unwrap_or(kind)
    } else {
        kind
    };
    let repeats = if matches!(kind, Dash::DashedShort | Dash::Dashed | Dash::DashedLong) { dashes.len().max(1) as f64 } else { 1.0 };
    (kind, (total / repeats / own(kind) * 100.0).clamp(25.0, 400.0).round())
}
