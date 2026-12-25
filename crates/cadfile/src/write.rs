//! Pages as CAD drawings: [`write`] makes a DXF or DWG file of the shapes of a page, in real size
//! (mm by the page's scale).

use std::sync::Arc;

use cadcraft_color::{Color, Rgb as CRgb};
use cadcraft_doc::{
    self as cdoc, Attrib, Block, Common, DimKind as CDim, Dimension, Drawing, Entity, EntityKind, Hatch, HatchLoop, Insert, Lineweight, MText, RawTag, Space,
    Text, Transparency,
};
use cadcraft_doc::library::PatternLine;
use cadcraft_geom::{PolyVertex, Vec2, Vec3};
use cadcraft_shapes::cad;
use cadcraft_shapes::dim::{self, Arrow, DimKind, DimStyle, Env};
use cadcraft_shapes::pattern::{self, Pattern};
use cadcraft_shapes::shapes::{Kind, P, Shape, arc_points, circle3};
use cadcraft_shapes::sheet::Layers;
use cadcraft_shapes::style::{Dash, HAlign, LineEnd, Mark, Rgb, Seg, Style, VAlign};

use crate::{CAPITAL, v2};

/// A page to write.
pub struct Page<'a> {
    /// The shapes as they go out (frames taken apart, hidden ones left out).
    pub shapes: &'a [Shape],
    pub layers: &'a Layers,
    /// The page's scale and look of dimensions.
    pub env: Env,
}

/// What came out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Shapes written.
    pub shapes: usize,
    pub dims: usize,
    /// Pictures (of pixels) left out.
    pub pictures: usize,
    /// What the DWG writer left out.
    pub left_out: usize,
}

/// The page as a DXF or DWG file, by the ending of `name`.
pub fn write(page: &Page<'_>, name: &str) -> Result<(Vec<u8>, Report), String> {
    let (d, mut rep) = drawing(page);
    let (bytes, left) = cadcraft_io::write_noted(&d, name, &cadcraft_io::SaveOptions::default()).map_err(|e| e.to_string())?;
    rep.left_out = left.values().sum();
    Ok((bytes, rep))
}

/// The page as a CAD drawing.
pub fn drawing(page: &Page<'_>) -> (Drawing, Report) {
    let mut d = Drawing::new_metric();
    d.header.set_i64("INSUNITS", 4);
    d.header.set_i64("MEASUREMENT", 1);
    let mut names: Vec<(u32, String)> = Vec::new();
    for l in &page.layers.list {
        let mut name = clean(&l.name, 200);
        if name.is_empty() {
            name = format!("L{}", l.id);
        }
        if names.iter().any(|n| n.1.eq_ignore_ascii_case(&name)) {
            name = format!("{name} ({})", l.id);
        }
        let layer = cdoc::Layer {
            name: name.clone(),
            on: l.visible,
            plot: l.print,
            locked: l.locked,
            color: l.color.map_or(Color::Index(7), color),
            ..cdoc::Layer::default()
        };
        match d.layer_mut(&name) {
            Some(x) => *x = layer,
            None => d.layers.push(layer),
        }
        names.push((l.id, name));
    }
    let k = if page.env.ratio.is_finite() && page.env.ratio > 0.0 { 1.0 / page.env.ratio } else { 1.0 };
    let mut o = Out { d, page, names, k, rep: Report::default(), base: (0.0, 0.0), looks: Vec::new() };
    for s in page.shapes {
        let mut v = Vec::new();
        o.shape(s, true, &mut v);
        for (c, kind) in v {
            // Model space is always there.
            let _ = o.d.add(&Space::Model, c, kind);
        }
    }
    (o.d, o.rep)
}

/// A name CAD programs take.
fn clean(n: &str, max: usize) -> String {
    let n: String = n.chars().map(|c| if c.is_control() || "<>/\\\":;?*|,=`'".contains(c) { '_' } else { c }).take(max).collect();
    n.trim().to_string()
}

/// Black is the colour that is white on a dark screen and black on paper.
fn color(c: Rgb) -> Color {
    if c == [0, 0, 0] { Color::Index(7) } else { Color::True(CRgb(c[0], c[1], c[2])) }
}

type Item = (Common, EntityKind);

struct Out<'a> {
    d: Drawing,
    page: &'a Page<'a>,
    names: Vec<(u32, String)>,
    /// Real mm per mm on the page.
    k: f64,
    rep: Report,
    /// The point of the page that is the origin (a block's own point).
    base: P,
    /// Dimension styles made so far.
    looks: Vec<(DimStyle, String)>,
}

impl Out<'_> {
    fn at(&self, p: P) -> Vec2 {
        Vec2::new((p.0 - self.base.0) * self.k, (p.1 - self.base.1) * self.k)
    }

    fn at3(&self, p: P) -> Vec3 {
        self.at(p).to3(0.0)
    }

    fn common(&mut self, s: &Shape, c: Rgb, st: &Style) -> Common {
        let layer = s.layers.iter().find_map(|i| self.names.iter().find(|n| n.0 == *i)).map_or_else(|| "0".to_string(), |n| n.1.clone());
        // A layer's colour covers those of its shapes.
        let by_layer = self.page.layers.color(&s.layers).is_some();
        Common {
            layer,
            color: if by_layer { Color::ByLayer } else { color(c) },
            lineweight: weight(st.line_w),
            linetype: self.linetype(st),
            ..Common::default()
        }
    }

    /// The linetype for a kind of line, made when it is first needed.
    fn linetype(&mut self, st: &Style) -> String {
        let seg = st.dash.segments(st.line_w, st.dash_scale);
        if st.dash == Dash::Solid || seg.is_empty() {
            return "Continuous".into();
        }
        let pattern: Vec<f64> = seg
            .iter()
            .map(|s| match s {
                Seg::Dash(l) => l * self.k,
                Seg::Gap(l) => -l * self.k,
                Seg::Dot => 0.0,
            })
            .collect();
        let start = format!("SP_{}", format!("{:?}", st.dash).to_uppercase());
        for n in 1.. {
            let name = if n == 1 { start.clone() } else { format!("{start}_{n}") };
            match self.d.linetype(&name) {
                None => {
                    self.d.linetypes.push(cdoc::Linetype::simple(&name, "ShapePilot", &pattern));
                    return name;
                }
                Some(l) if l.pattern.len() == pattern.len() && l.pattern.iter().zip(&pattern).all(|(a, b)| (a.length - b).abs() < 1e-6) => {
                    return name;
                }
                Some(_) => {}
            }
        }
        "Continuous".into()
    }

    /// The objects of a shape.
    fn shape(&mut self, s: &Shape, top: bool, out: &mut Vec<Item>) {
        if s.hidden {
            return;
        }
        if top {
            self.rep.shapes += 1;
            if s.dim.is_some() && self.dimension(s, out) {
                self.rep.dims += 1;
                return;
            }
        }
        if s.kind == Kind::Group {
            if top && s.dim.is_none() {
                self.block(s, out);
                return;
            }
            for m in s.members() {
                self.shape(&m, false, out);
            }
            if s.behavior.group_text {
                self.text(s, out);
            }
            return;
        }
        if let Some(p) = &s.image {
            self.picture(s, p, out);
        } else if s.kind != Kind::Text {
            self.outline(s, out);
        }
        self.text(s, out);
    }

    /// A group becomes a block with one reference; its shape data are attributes.
    fn block(&mut self, s: &Shape, out: &mut Vec<Item>) {
        let outer = std::mem::replace(&mut self.base, s.pin);
        let mut v = Vec::new();
        for m in s.members() {
            self.shape(&m, false, &mut v);
        }
        if s.behavior.group_text {
            self.text(s, &mut v);
        }
        self.base = outer;
        if v.is_empty() {
            return;
        }
        let mut start = clean(s.name.as_deref().unwrap_or(""), 180);
        if start.is_empty() {
            start = format!("Gruppe {}", s.id);
        }
        let mut name = start.clone();
        let mut n = 2;
        while self.d.block(&name).is_some() {
            name = format!("{start} ({n})");
            n += 1;
        }
        let mut b = Block::new(&name);
        for (c, kind) in v {
            self.d.ensure_layer(&c.layer);
            let handle = self.d.new_handle();
            b.entities.push(Entity { handle, common: c, kind });
        }
        let at = self.at(s.pin);
        let mut attribs = Vec::new();
        let mut tags: Vec<String> = Vec::new();
        for f in s.data.iter().filter(|f| !f.name.trim().is_empty()) {
            let mut tag = clean(&f.name, 100).to_uppercase().replace(' ', "_");
            while tags.contains(&tag) {
                tag.push('_');
            }
            tags.push(tag.clone());
            let height = 2.5 * self.k;
            let text = |value: &str, p: Vec2| Text {
                insert: p.to3(0.0),
                align_pt: None,
                height,
                value: value.replace(['\n', '\r'], " "),
                rotation: 0.0,
                width_factor: 1.0,
                oblique: 0.0,
                style: "Standard".into(),
                halign: Default::default(),
                valign: Default::default(),
                backwards: false,
                upside_down: false,
            };
            let attrib = |t: Text| Attrib {
                tag: tag.clone(),
                text: t,
                invisible: true,
                constant: false,
                prompt: f.label.replace(['\n', '\r'], " "),
                props: Default::default(),
                multiline: None,
                modes: Default::default(),
            };
            let handle = self.d.new_handle();
            b.entities.push(Entity::new(handle, EntityKind::AttDef(attrib(text("", Vec2::ZERO)))));
            attribs.push(attrib(text(&f.value, at)));
        }
        self.d.blocks.insert(name.clone(), Arc::new(b));
        let common = Common { layer: self.common(s, [0, 0, 0], &s.style).layer, ..Common::default() };
        out.push((common, EntityKind::Insert(Insert { block: name, insert: at.to3(0.0), attribs, ..Insert::default() })));
    }

    /// Fill and line of a shape.
    fn outline(&mut self, s: &Shape, out: &mut Vec<Item>) {
        let st = s.style.clone();
        let ring = |o: &Self, s: &Shape| -> Vec<PolyVertex> {
            match cad::bulged(s) {
                Some((v, _)) => v.into_iter().map(|(p, b)| PolyVertex::with_bulge(o.at(p), b)).collect(),
                None => s.outline().into_iter().map(|p| PolyVertex::new(o.at(p))).collect(),
            }
        };
        if let Some(p) = st.pattern.as_ref().filter(|_| !s.is_open() && s.link.is_none()) {
            self.pattern(s, p, ring(self, s), out);
        } else
        // White areas are paper here; on the dark screen of a CAD program they would glare.
        if !s.is_open()
            && s.link.is_none()
            && let Some(f) = st.fill.filter(|f| *f != [255, 255, 255])
        {
            let mut loops = vec![HatchLoop { vertices: ring(self, s), outer: true, boundary_flags: None, sources: Vec::new() }];
            for h in s.hole_paths() {
                loops.push(HatchLoop {
                    vertices: h.into_iter().map(|p| PolyVertex::new(self.at(p))).collect(),
                    outer: false,
                    boundary_flags: None,
                    sources: Vec::new(),
                });
            }
            let mut c = self.common(s, f, &st);
            c.linetype = "Continuous".into();
            if st.transparency > 0 {
                c.transparency = Transparency::Percent(st.transparency.min(90));
            }
            out.push((c, solid(loops)));
        }
        let Some(col) = st.line else { return };
        let c = self.common(s, col, &st);
        if s.link.is_some() || s.is_open() {
            self.open(s, &c, out);
            return;
        }
        let kind = if s.kind == Kind::Ellipse {
            let center = self.at3(s.pin);
            let (a, b) = (s.w / 2.0 * self.k, s.h / 2.0 * self.k);
            if (a - b).abs() < 1e-6 * a.max(b) {
                EntityKind::Circle(cdoc::Circle { center, radius: a })
            } else {
                let t = s.angle.to_radians();
                let (long, short, t) = if a >= b { (a, b, t) } else { (b, a, t + std::f64::consts::FRAC_PI_2) };
                EntityKind::Ellipse(cdoc::Ellipse {
                    center,
                    major: (Vec2::from_angle(t) * long).to3(0.0),
                    ratio: (short / long.max(1e-12)).max(1e-6),
                    start: 0.0,
                    end: cadcraft_geom::TAU,
                })
            }
        } else {
            polyline(ring(self, s), true)
        };
        out.push((c.clone(), kind));
        for h in s.hole_paths() {
            out.push((c.clone(), polyline(h.into_iter().map(|p| PolyVertex::new(self.at(p))).collect(), true)));
        }
    }

    /// Lines, arcs and connectors with their ends.
    fn open(&mut self, s: &Shape, c: &Common, out: &mut Vec<Item>) {
        let st = &s.style;
        if let Some(pieces) = cadcraft_shapes::glue::hop_pieces(s) {
            // Only the short pieces of a jump connector are drawn.
            for (a, b, p) in pieces {
                self.straight(&[a, b], c, out);
                self.end(&p.begin, st, a, b, c, out);
                self.end(&p.end, st, b, a, c, out);
            }
            return;
        }
        let v = if s.link.is_some() || s.corners.is_empty() { s.path() } else { s.outline() };
        let v = if v.is_empty() { s.outline() } else { v };
        let arc = match (s.kind, s.edit_points().as_slice()) {
            (Kind::Arc, [a, m, b]) => circle3(*a, *m, *b).map(|(q, r)| {
                let ang = |p: P| (p.1 - q.1).atan2(p.0 - q.0);
                // CAD arcs always run counter-clockwise.
                let mid = arc_points(*a, *m, *b, 2).get(1).copied().unwrap_or(*m);
                let ccw = (ang(mid) - ang(*a)).rem_euclid(cadcraft_geom::TAU) <= (ang(*b) - ang(*a)).rem_euclid(cadcraft_geom::TAU);
                let (from, to) = if ccw { (*a, *b) } else { (*b, *a) };
                EntityKind::Arc(cdoc::Arc { center: self.at3(q), radius: r * self.k, start: ang(from), end: ang(to) })
            }),
            _ => None,
        };
        match (arc, cad::bulged(s)) {
            (Some(a), _) => out.push((c.clone(), a)),
            (None, Some((b, closed))) if s.link.is_none() && !s.corners.is_empty() => {
                out.push((c.clone(), polyline(b.into_iter().map(|(p, b)| PolyVertex::with_bulge(self.at(p), b)).collect(), closed)));
            }
            _ => self.straight(&v, c, out),
        }
        if let ([a, b, ..], [.., y, z]) = (v.as_slice(), v.as_slice()) {
            self.end(&st.begin, st, *a, *b, c, out);
            self.end(&st.end, st, *z, *y, c, out);
        }
    }

    fn straight(&self, v: &[P], c: &Common, out: &mut Vec<Item>) {
        match v {
            [] | [_] => {}
            [a, b] => out.push((c.clone(), EntityKind::Line(cdoc::Line { a: self.at3(*a), b: self.at3(*b) }))),
            v => out.push((c.clone(), polyline(v.iter().map(|p| PolyVertex::new(self.at(*p))).collect(), false))),
        }
    }

    /// A pattern as a hatch with its own lines, the fill colour as its background.
    fn pattern(&mut self, s: &Shape, p: &Pattern, ring: Vec<PolyVertex>, out: &mut Vec<Item>) {
        let mut c = self.common(s, p.color, &s.style);
        c.linetype = "Continuous".into();
        c.lineweight = weight(p.weight());
        if s.style.transparency > 0 {
            c.transparency = Transparency::Percent(s.style.transparency.min(90));
        }
        let name = if p.kind == pattern::CUSTOM { p.name.clone() } else { format!("SP_{}", p.kind) };
        let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-')).take(31).collect();
        let lines = p.families().into_iter().map(|f| PatternLine { angle: f.angle, origin: f.origin, delta: f.delta, dashes: f.dashes }).collect();
        let mut loops = vec![HatchLoop { vertices: ring, outer: true, boundary_flags: None, sources: Vec::new() }];
        loops.extend(s.hole_paths().into_iter().map(|h| HatchLoop {
            vertices: h.into_iter().map(|p| PolyVertex::new(self.at(p))).collect(),
            outer: false,
            boundary_flags: None,
            sources: Vec::new(),
        }));
        let EntityKind::Hatch(h) = solid(loops) else { return };
        let back = s.style.fill.filter(|f| *f != [255, 255, 255]);
        if let Some(b) = back {
            // Where AutoCAD keeps the colour behind a pattern.
            let v = 0xC200_0000_u32 | u32::from(b[0]) << 16 | u32::from(b[1]) << 8 | u32::from(b[2]);
            c.xdata = vec![RawTag { code: 1001, value: crate::HATCH_BACK.into() }, RawTag { code: 1071, value: v.cast_signed().to_string() }];
        }
        out.push((
            c,
            EntityKind::Hatch(Hatch {
                pattern: if name.is_empty() { "SP_CUSTOM".into() } else { name.to_ascii_uppercase() },
                solid: false,
                scale: p.spacing * self.k,
                angle: (p.angle + s.angle).rem_euclid(360.0).to_radians(),
                origin: self.at(s.pin),
                background: back.map(color),
                pattern_lines: lines,
                ..h
            }),
        ));
    }

    /// The sign at the end of a line.
    fn end(&self, e: &LineEnd, st: &Style, tip: P, from: P, c: &Common, out: &mut Vec<Item>) {
        let c = Common { linetype: "Continuous".into(), ..c.clone() };
        match e.mark(st.line_w, tip, from) {
            Some((Mark::Open(v), _)) => self.straight(&v, &c, out),
            Some((Mark::Bar(a, b), _)) => self.straight(&[a, b], &c, out),
            Some((Mark::Filled([p, q, r]), _)) => {
                let (p, q, r) = (self.at3(p), self.at3(q), self.at3(r));
                out.push((c, EntityKind::Solid(cdoc::Solid { corners: [p, q, r, r] })));
            }
            Some((Mark::Dot(p, r), _)) => {
                let ring = [-1.0, 1.0].map(|s| PolyVertex::with_bulge(self.at((p.0 + r * s, p.1)), 1.0)).to_vec();
                out.push((c, solid(vec![HatchLoop { vertices: ring, outer: true, boundary_flags: None, sources: Vec::new() }])));
            }
            None => {}
        }
    }

    /// A picture of lines goes out as lines; one of pixels cannot be put into the file.
    fn picture(&mut self, s: &Shape, p: &cadcraft_shapes::media::Picture, out: &mut Vec<Item>) {
        let vec = (cadcraft_shapes::media::format_of(&p.id) == "spv").then(|| cadcraft_shapes::media::get(&p.id)).flatten();
        let Some(v) = vec.and_then(|b| cadcraft_shapes::vecpic::VecPic::read(&b)) else {
            self.rep.pictures += 1;
            return;
        };
        let (vis, zoom) = (p.visible(), s.w / (v.w * (p.visible()[2] - p.visible()[0])).max(1e-9));
        for q in v.visible(vis) {
            let at = |x: &[f32; 2]| s.part_to_page((f64::from(x[0]) - 0.5, f64::from(x[1]) - 0.5));
            let st = Style { line_w: q.width.map_or(0.0, f64::from) * zoom, ..Style::default() };
            let c = self.common(s, q.color, &st);
            let pts: Vec<P> = q.pts.iter().map(at).collect();
            if q.width.is_some() {
                self.straight(&pts, &c, out);
                continue;
            }
            for t in pts.chunks_exact(3) {
                if let [a, b, d] = t {
                    out.push((c.clone(), EntityKind::Solid(cdoc::Solid { corners: [self.at3(*a), self.at3(*b), self.at3(*d), self.at3(*d)] })));
                }
            }
        }
    }

    /// The name of the text style for a font.
    fn font(&mut self, family: &str) -> String {
        let font = if family.trim().is_empty() { "Arial" } else { family.trim() };
        let name = clean(font, 100);
        if self.d.text_style(&name).is_none() {
            self.d.text_styles.push(cdoc::TextStyle { name: name.clone(), font: font.to_string(), ..cdoc::TextStyle::default() });
        }
        name
    }

    fn text(&mut self, s: &Shape, out: &mut Vec<Item>) {
        if s.text.trim().is_empty() {
            return;
        }
        let t = s.style.text.clone();
        let f = s.text_frame();
        let em = t.size_mm();
        // The box, less the margin; a line of its own has no height.
        let (w, h) = ((f.w - 2.0 * t.margin).max(0.0), (f.h - 2.0 * t.margin).max(0.0));
        let (col, x) = match t.halign {
            HAlign::Left => (0u8, -w / 2.0),
            HAlign::Center => (1, 0.0),
            HAlign::Right => (2, w / 2.0),
        };
        let (row, y) = match t.valign {
            // Capitals start below the top of their line.
            VAlign::Top => (0u8, h / 2.0 - em * 0.22),
            VAlign::Middle => (1, 0.0),
            VAlign::Bottom => (2, -h / 2.0 + em * 0.25),
        };
        let mut contents = cdoc::mtext_literal(&s.text);
        if t.underline {
            contents = format!("\\L{contents}\\l");
        }
        let style = self.font(&t.font);
        if t.bold || t.italic {
            let font = self.d.text_style(&style).map_or_else(|| "Arial".to_string(), |s| s.font.clone());
            contents = format!("{{\\f{font}|b{}|i{}|c0|p0;{contents}}}", u8::from(t.bold), u8::from(t.italic));
        }
        let c = Common { linetype: "Continuous".into(), lineweight: Lineweight::ByLayer, ..self.common(s, t.color, &s.style) };
        out.push((
            c,
            EntityKind::MText(MText {
                insert: self.at3(f.to_page((x, y))),
                height: (em * CAPITAL * self.k).max(1e-6),
                width: if t.wrap && w > 0.0 { w * self.k } else { 0.0 },
                attach: row * 3 + col + 1,
                rotation: f.angle.to_radians(),
                style,
                contents,
                line_spacing: 1.0,
                line_spacing_exact: false,
                columns: None,
                background: None,
            }),
        ));
    }

    /// The dimension style for a look.
    fn look(&mut self, l: &DimStyle) -> String {
        if let Some((_, n)) = self.looks.iter().find(|x| x.0 == *l) {
            return n.clone();
        }
        let name = if self.looks.is_empty() { "ShapePilot".to_string() } else { format!("ShapePilot {}", self.looks.len() + 1) };
        let text_style = self.font(&l.font);
        let size = l.size_pt * cadcraft_shapes::style::MM_PER_PT * CAPITAL * self.k;
        let (arrow_block, tick_size) = match l.arrow {
            Arrow::Filled => (String::new(), 0.0),
            Arrow::Open => ("_OPEN".to_string(), 0.0),
            Arrow::Slash => (String::new(), l.arrow_len * std::f64::consts::FRAC_1_SQRT_2 / 2.0 * self.k),
        };
        let st = cdoc::DimStyle {
            name: name.clone(),
            scale: 1.0,
            arrow_size: l.arrow_len * self.k,
            ext_offset: l.gap * self.k,
            ext_extend: l.over * self.k,
            text_height: size,
            text_gap: size * 0.25,
            decimals: l.decimals,
            angular_decimals: l.decimals,
            linear_factor: 1.0 / f64::from(l.unit.mm()),
            text_above: 1,
            text_inside_horizontal: false,
            text_outside_horizontal: false,
            arrow_block,
            tick_size,
            dim_line_color: color(l.color),
            ext_line_color: color(l.color),
            text_color: color(l.color),
            text_style,
            post: if l.show_unit { format!("<> {}", l.unit.symbol()) } else { String::new() },
            zero_suppression: 0,
            baseline_spacing: l.step * self.k,
            center_mark: 0.0,
            decimal_separator: if self.page.env.comma { ",".into() } else { ".".into() },
            dim_lineweight: (l.line_w * 100.0).round() as i16,
            ext_lineweight: (l.line_w * 100.0).round() as i16,
            ..cdoc::DimStyle::iso25()
        };
        self.d.dim_styles.push(st);
        self.looks.push((l.clone(), name.clone()));
        name
    }

    /// A dimension as a CAD dimension; false: it goes out as lines and text.
    fn dimension(&mut self, s: &Shape, out: &mut Vec<Item>) -> bool {
        let (Some(d), Some((p, pos)), Some(v)) = (s.dim.as_deref(), dim::on_page(s), dim::value(s, self.page.env.ratio)) else { return false };
        let l = d.look.clone().unwrap_or_else(|| self.page.env.style.clone());
        let zero = Vec3::ZERO;
        let off = |c: P, q: P, r: f64| {
            let (dx, dy) = (q.0 - c.0, q.1 - c.1);
            let n = dx.hypot(dy).max(1e-12);
            (c.0 + dx / n * r, c.1 + dy / n * r)
        };
        // The text where ShapePilot has it.
        let mid = s.members().last().map_or(s.pin, |t| t.pin);
        // 12.5 measured as 12.4999999 is 13 in ShapePilot, but 12 in a CAD program: such a value
        // goes out a hair larger.
        let up = {
            let digit = 10f64.powi(-i32::from(l.decimals)) * if d.kind == DimKind::Angle { 1.0 } else { f64::from(l.unit.mm()) };
            let part = (v / digit).fract();
            if (0.5 - 1e-5..0.5 + 1e-7).contains(&part) { 1.0 + (0.5 + 1e-6 - part) * digit / v } else { 1.0 }
        };
        let mut p = p;
        if up > 1.0 && p.len() >= 2 {
            let (a, b) = (p[0], p[1]);
            p[1] = if let (DimKind::Angle, Some(q)) = (d.kind, p.get(2)) {
                // The first leg turns away from the second one.
                let cross = (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0);
                let (sin, cos) = (v.to_radians() * (up - 1.0) * if (cross > 0.0) == (v < 180.0) { -1.0 } else { 1.0 }).sin_cos();
                (a.0 + (b.0 - a.0) * cos - (b.1 - a.1) * sin, a.1 + (b.0 - a.0) * sin + (b.1 - a.1) * cos)
            } else {
                (a.0 + (b.0 - a.0) * up, a.1 + (b.1 - a.1) * up)
            };
        }
        let (kind, defpt, p13, p14, p15) = match (d.kind, p.as_slice()) {
            (DimKind::Linear, [a, b, ..]) => (
                CDim::Linear { rotation: if d.vertical { std::f64::consts::FRAC_PI_2 } else { 0.0 } },
                self.at3(pos),
                self.at3(*a),
                self.at3(*b),
                zero,
            ),
            (DimKind::Aligned, [a, b, ..]) => (CDim::Aligned, self.at3(pos), self.at3(*a), self.at3(*b), zero),
            (DimKind::Angle, [c, a, b]) => (CDim::Angular3P, self.at3(pos), self.at3(*a), self.at3(*b), self.at3(*c)),
            (DimKind::Radius | DimKind::Diameter, [c, q, ..]) => {
                let r = v2(*c).dist(v2(*q));
                let toward = if v2(*c).dist(v2(pos)) > 1e-9 { pos } else { *q };
                let on = off(*c, toward, r);
                if d.kind == DimKind::Radius {
                    (CDim::Radius, self.at3(*c), zero, zero, self.at3(on))
                } else {
                    (CDim::Diameter, self.at3(off(*c, toward, -r)), zero, zero, self.at3(on))
                }
            }
            _ => return false,
        };
        let angle = d.kind == DimKind::Angle;
        let text = match &d.text {
            Some(t) => cdoc::mtext_literal(&format!("{}{t}{}", d.before, d.after)),
            None if d.before.is_empty() && d.after.is_empty() => String::new(),
            None => format!("{}<>{}", cdoc::mtext_literal(&d.before), cdoc::mtext_literal(&d.after)),
        };
        // An empty text of one's own shows nothing in ShapePilot.
        let text = if d.text.is_some() && text.trim().is_empty() { " ".to_string() } else { text };
        let round = matches!(d.kind, DimKind::Radius | DimKind::Diameter);
        let style = self.look(&l);
        let mut c = self.common(s, l.color, &Style { line_w: l.line_w, ..Style::default() });
        c.linetype = "ByLayer".into();
        out.push((
            c,
            EntityKind::Dimension(Dimension {
                kind,
                defpt,
                text_mid: self.at3(mid),
                p13,
                p14,
                p15,
                p16: zero,
                text,
                style,
                measurement: if angle { v.to_radians() } else { v },
                text_rotation: 0.0,
                user_text_pos: round,
                block: None,
                insertion_point: zero,
                overrides: Default::default(),
                assoc: Vec::new(),
                marks: Default::default(),
            }),
        ));
        true
    }
}

/// The CAD line width nearest to a width in mm.
fn weight(w: f64) -> Lineweight {
    let v = w * 100.0;
    let near = Lineweight::STANDARD.into_iter().min_by(|a, b| (f64::from(*a) - v).abs().total_cmp(&(f64::from(*b) - v).abs()));
    Lineweight::Mm100(near.unwrap_or(25))
}

fn polyline(vertices: Vec<PolyVertex>, closed: bool) -> EntityKind {
    EntityKind::LwPolyline(cdoc::LwPolyline { vertices, closed, const_width: 0.0, elevation: 0.0, plinegen: true })
}

fn solid(loops: Vec<HatchLoop>) -> EntityKind {
    EntityKind::Hatch(Hatch {
        pattern: "SOLID".into(),
        solid: true,
        loops,
        scale: 1.0,
        angle: 0.0,
        associative: false,
        style: 0,
        elevation: 0.0,
        gradient: None,
        origin: Vec2::ZERO,
        background: None,
        pattern_lines: Vec::new(),
        pixel_size: None,
    })
}
