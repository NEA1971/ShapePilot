//! Shapes whose form is changed with yellow handles (1.22.17): the arrows (length, width of the
//! shaft, head), a label that can be put anywhere, and the network pipe.
//!
//! What a handle stands for is read from the shape as it is now and never stored beside it, so
//! the handles and every other change (size, points by hand, mirroring) cannot contradict each
//! other. The pipe is a group of two members, drawn anew from its size and its fill colour by
//! [`tidy`]; a line pulled out of it is a connector whose end slides along it
//! ([`crate::glue::Glue::slide`]).

use serde::{Deserialize, Serialize};

use crate::shapes::{Kind, P, Shape};
use crate::style::{BLACK, GradKind, GradStop, Gradient, Rgb, Style, WHITE, mix};

/// What kind of changeable form a shape has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Form {
    /// Only its label can be moved.
    Label,
    /// An arrow with one head: a polygon of seven points, from the lower end of the tail round.
    Arrow,
    /// An arrow with two heads: a polygon of ten points, from the left tip round.
    DoubleArrow,
    /// A pipe seen from the side, open at one end; lines can be pulled out of it.
    Pipe,
}

/// A yellow handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Length,
    Shaft,
    Head,
    Label,
    /// Pulls a line out of a pipe (does not change the pipe).
    Tap,
    /// The beginning of a wall ([`Grip::Length`] is its end).
    Start,
    /// To which side a door opens, which way stairs go.
    Swing,
    /// How far a block goes back; a second direction of it; the wall of a tube.
    Depth,
    Rise,
    Wall,
}

impl Grip {
    /// What it does, as text id.
    pub fn text_id(self) -> &'static str {
        match self {
            Grip::Length => "form.length",
            Grip::Shaft => "form.shaft",
            Grip::Head => "form.head",
            Grip::Label => "form.label",
            Grip::Tap => "form.tap",
            Grip::Start => "form.length",
            Grip::Swing => "form.swing",
            Grip::Depth | Grip::Rise => "form.depth",
            Grip::Wall => "form.wall",
        }
    }
}

/// The smallest length of a head and width of a shaft, mm.
const LEAST: f64 = 0.5;

/// The measures of an arrow in its own axes (x along the arrow).
#[derive(Clone, Copy, Debug)]
struct Arrow {
    double: bool,
    tail: f64,
    tip: f64,
    /// Middle line.
    y: f64,
    /// Length of a head, half its width, half the width of the shaft.
    head: f64,
    half: f64,
    shaft: f64,
    /// Which side the first points lie on (−1 or 1).
    side: f64,
}

impl Arrow {
    fn read(s: &Shape) -> Option<Arrow> {
        let double = match s.form? {
            Form::Arrow => false,
            Form::DoubleArrow => true,
            _ => return None,
        };
        if s.kind != Kind::Poly || !s.closed || s.pts.len() != if double { 10 } else { 7 } {
            return None;
        }
        let p: Vec<P> = s.pts.iter().map(|q| s.to_local(s.inner_to_page(*q))).collect();
        let sign = |v: f64| if v < 0.0 { -1.0 } else { 1.0 };
        let a = if double {
            Arrow { double, tail: p[0].0, tip: p[5].0, y: p[5].1, head: (p[5].0 - p[4].0).abs(), half: (p[4].1 - p[5].1).abs(), shaft: (p[3].1 - p[5].1).abs(), side: sign(p[4].1 - p[5].1) }
        } else {
            Arrow { double, tail: (p[0].0 + p[6].0) / 2.0, tip: p[3].0, y: p[3].1, head: (p[3].0 - p[2].0).abs(), half: (p[2].1 - p[3].1).abs(), shaft: (p[0].1 - p[3].1).abs(), side: sign(p[2].1 - p[3].1) }
        };
        ((a.tip - a.tail).abs() > 1e-9).then_some(a)
    }

    /// Which way it points along x.
    fn dir(&self) -> f64 {
        if self.tip < self.tail { -1.0 } else { 1.0 }
    }

    fn len(&self) -> f64 {
        (self.tip - self.tail).abs()
    }

    /// The most a head may take of the length.
    fn room(&self) -> f64 {
        if self.double { self.len() / 2.0 } else { self.len() }
    }

    fn points(&self) -> Vec<P> {
        let (d, u) = (self.dir(), self.side);
        let neck = self.tip - d * self.head;
        let at = |x: f64, v: f64| (x, self.y + u * v);
        if self.double {
            let back = self.tail + d * self.head;
            vec![
                at(self.tail, 0.0),
                at(back, self.half),
                at(back, self.shaft),
                at(neck, self.shaft),
                at(neck, self.half),
                at(self.tip, 0.0),
                at(neck, -self.half),
                at(neck, -self.shaft),
                at(back, -self.shaft),
                at(back, -self.half),
            ]
        } else {
            vec![
                at(self.tail, self.shaft),
                at(neck, self.shaft),
                at(neck, self.half),
                at(self.tip, 0.0),
                at(neck, -self.half),
                at(neck, -self.shaft),
                at(self.tail, -self.shaft),
            ]
        }
    }

    fn grips(&self) -> [(Grip, P); 3] {
        let neck = self.tip - self.dir() * self.head;
        let from = if self.double { self.tail + self.dir() * self.head } else { self.tail };
        [(Grip::Length, (self.tip, self.y)), (Grip::Shaft, ((from + neck) / 2.0, self.y + self.shaft)), (Grip::Head, (neck, self.y + self.half))]
    }

    fn drag(&mut self, g: Grip, p: P) {
        let d = self.dir();
        match g {
            Grip::Length => {
                // The heads keep their size; the tail stays.
                let least = if self.double { 2.0 * self.head } else { self.head } + LEAST;
                self.tip = self.tail + d * ((p.0 - self.tail) * d).max(least);
            }
            Grip::Shaft => self.shaft = (p.1 - self.y).abs().clamp(LEAST / 2.0, self.half.max(LEAST / 2.0)),
            Grip::Head => {
                self.head = ((self.tip - p.0) * d).clamp(LEAST.min(self.room()), self.room());
                self.half = (p.1 - self.y).abs().max(LEAST / 2.0);
                self.shaft = self.shaft.min(self.half);
            }
            _ => {}
        }
    }
}

/// The single arrow of the stencil, 30 × 18 mm.
pub fn arrow() -> Shape {
    let a = Arrow { double: false, tail: -15.0, tip: 15.0, y: 0.0, head: 10.0, half: 9.0, shaft: 4.0, side: -1.0 };
    made(&a, Form::Arrow)
}

/// The double arrow of the stencil, 30 × 16 mm.
pub fn double_arrow() -> Shape {
    let a = Arrow { double: true, tail: -15.0, tip: 15.0, y: 0.0, head: 9.0, half: 8.0, shaft: 4.0, side: -1.0 };
    made(&a, Form::DoubleArrow)
}

fn made(a: &Arrow, form: Form) -> Shape {
    let mut s = Shape::poly(0, &a.points(), true);
    // Tip and tail: these stay right whatever the handles do.
    s.conn = Some(vec![(-0.5, 0.0), (0.5, 0.0)]);
    s.form = Some(form);
    s
}

/// A point to 0.0001 mm: the same on every processor.
pub(crate) fn even(p: P) -> P {
    let f = |v: f64| (v * 1e4).round() / 1e4;
    (f(p.0), f(p.1))
}

/// Half the width of the opening of a pipe `w` × `h` (an ellipse seen from the side).
fn opening(w: f64, h: f64) -> f64 {
    (h * 0.22).min(w / 4.0)
}

/// A pipe `w` × `h` in colour `fill` with `text` on it.
pub fn pipe(w: f64, h: f64, fill: Rgb, line: Rgb, text: &str) -> Shape {
    let mut g = Shape::from_drag(0, Kind::Group, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0));
    g.style = Style { fill: None, line: None, ..Style::default() };
    let look = Style { fill: Some(fill), line: Some(line), line_w: 0.25, ..Style::default() };
    g.children = pipe_members(w, h, true, &look);
    g.base = (w, h);
    g.conn = Some(vec![(-0.5, 0.0), (0.5, 0.0)]);
    g.text = text.into();
    g.form = Some(Form::Pipe);
    dress(&mut g);
    g
}

/// The body (closed and round at one end) and the opening at the other.
fn pipe_members(w: f64, h: f64, right: bool, look: &Style) -> Vec<Shape> {
    let r = opening(w, h);
    let d = if right { 1.0 } else { -1.0 };
    let n = 24;
    let half = |x: f64, from: f64| -> Vec<P> {
        (0..=n)
            .map(|i| {
                let t = (from + 180.0 * f64::from(i) / f64::from(n)).to_radians();
                (x + r * t.cos(), h / 2.0 * t.sin())
            })
            .collect()
    };
    let mut body = half(w / 2.0 - r, -90.0);
    body.extend(half(-w / 2.0 + r, 90.0));
    for p in &mut body {
        *p = even(*p);
        p.0 *= d;
    }
    let mut body = Shape::poly(0, &body, true);
    body.style = look.clone();
    let c = d * (w / 2.0 - r);
    let mut hole = Shape::from_drag(0, Kind::Ellipse, (c - r, -h / 2.0), (c + r, h / 2.0));
    hole.style = look.clone();
    for m in [&mut body, &mut hole] {
        m.conn = Some(Vec::new());
    }
    vec![body, hole]
}

/// Light and shade of a pipe from the fill colour of its body; whether anything changed.
fn dress(s: &mut Shape) -> bool {
    let [body, hole] = s.children.as_mut_slice() else { return false };
    let t = body.style.transparency;
    let shade = |stops: &[(f64, Rgb)]| Gradient {
        kind: GradKind::Linear,
        angle: 90.0,
        stops: stops.iter().map(|(pos, color)| GradStop { pos: *pos, color: *color, transparency: 0 }).collect(),
        ..Gradient::default()
    };
    let (mut b, mut o) = (body.style.clone(), body.style.clone());
    o.shadow = hole.style.shadow.clone();
    match (body.style.fill, &body.style.pattern) {
        (Some(c), None) => {
            b.gradient = Some(shade(&[(0.0, c), (0.3, mix(c, WHITE, 0.6)), (0.6, c), (1.0, mix(c, BLACK, 0.4))]));
            let dark = mix(c, BLACK, 0.6);
            o.fill = Some(dark);
            o.gradient = Some(shade(&[(0.0, dark), (1.0, mix(c, BLACK, 0.2))]));
        }
        _ => {
            b.gradient = None;
            o.gradient = None;
        }
    }
    b.transparency = t;
    let changed = b != body.style || o != hole.style;
    if changed {
        body.style = b;
        hole.style = o;
    }
    changed
}

/// Bring the pipes among `shapes` (also inside groups) up to date after a change of size or
/// colour; whether anything changed.
pub fn tidy(shapes: &mut [Shape]) -> bool {
    let mut any = false;
    for s in shapes {
        if s.form == Some(Form::Pipe) {
            any |= s.tidy_pipe();
        } else if !s.children.is_empty() {
            any |= tidy(&mut s.children);
        }
    }
    any
}

impl Shape {
    /// Whether it is a pipe lines can be pulled out of.
    pub fn is_pipe(&self) -> bool {
        self.form == Some(Form::Pipe) && self.kind == Kind::Group && self.children.len() == 2
    }

    pub(crate) fn tidy_pipe(&mut self) -> bool {
        if !self.is_pipe() {
            return false;
        }
        let far = |a: f64, b: f64| (a - b).abs() > 1e-6;
        let mut any = false;
        if (far(self.w, self.base.0) || far(self.h, self.base.1)) && self.w > 1e-3 && self.h > 1e-3 {
            // Stretching would pull the round ends out of shape: drawn anew instead.
            let right = self.children[1].pin.0 >= 0.0;
            let look = self.children[0].style.clone();
            let ids = [self.children[0].id, self.children[1].id];
            self.children = pipe_members(self.w, self.h, right, &look);
            for (c, id) in self.children.iter_mut().zip(ids) {
                c.id = id;
            }
            self.base = (self.w, self.h);
            any = true;
        }
        dress(self) || any
    }

    /// The part of a pipe lines can sit on: from its middle to both sides, mm.
    pub(crate) fn pipe_reach(&self) -> f64 {
        (self.w / 2.0 - opening(self.w, self.h)).max(0.0)
    }

    /// The yellow handles of its form, on the page.
    pub fn grips(&self) -> Vec<(Grip, P)> {
        let mut v = self.plan_grips();
        v.extend(self.solid_grips());
        if let Some(a) = Arrow::read(self) {
            v.extend(a.grips().map(|(g, p)| (g, self.to_page(p))));
        }
        if self.is_pipe() {
            v.push((Grip::Tap, self.to_page((self.pipe_reach() * 0.6, 0.0))));
        }
        if matches!(self.form, Some(Form::Label | Form::Pipe)) && !self.text.trim().is_empty() {
            v.push((Grip::Label, self.text_frame().c));
        }
        let (size, text) = (self.lock.width || self.lock.height, self.lock.text);
        v.retain(|(g, _)| match g {
            Grip::Label => !text,
            Grip::Tap => true,
            _ => !size,
        });
        v
    }

    /// Drag yellow handle `g` to page point `p`.
    pub fn drag_grip(&mut self, g: Grip, p: P) {
        match g {
            Grip::Label => {
                let mut f = self.text_frame();
                f.c = p;
                self.set_text_frame(&f);
            }
            Grip::Tap => {}
            _ if self.plan.is_some() => self.drag_plan(g, p),
            _ if self.solid.is_some() => self.drag_solid(g, p),
            _ => {
                let Some(mut a) = Arrow::read(self) else { return };
                a.drag(g, self.to_local(p));
                let pts: Vec<P> = a.points().into_iter().map(|q| self.to_page(q)).collect();
                self.set_edit_points(&pts);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grip(s: &Shape, g: Grip) -> P {
        s.grips().into_iter().find(|x| x.0 == g).map_or((f64::NAN, f64::NAN), |x| x.1)
    }

    fn near(a: P, b: P) -> bool {
        (a.0 - b.0).hypot(a.1 - b.1) < 1e-6
    }

    #[test]
    fn an_arrow_changes_length_shaft_and_head_each_on_its_own() {
        let mut s = arrow();
        assert!(near(grip(&s, Grip::Length), (15.0, 0.0)) && near(grip(&s, Grip::Shaft), (-5.0, 4.0)) && near(grip(&s, Grip::Head), (5.0, 9.0)));
        s.drag_grip(Grip::Length, (45.0, 7.0));
        assert!(near(grip(&s, Grip::Length), (45.0, 0.0)), "along the arrow only");
        assert!(near(grip(&s, Grip::Head), (35.0, 9.0)), "the head keeps its size");
        assert!((s.w - 60.0).abs() < 1e-9 && (s.h - 18.0).abs() < 1e-9);
        s.drag_grip(Grip::Shaft, (0.0, 2.0));
        assert!((grip(&s, Grip::Shaft).1 - 2.0).abs() < 1e-9 && (s.h - 18.0).abs() < 1e-9);
        s.drag_grip(Grip::Head, (25.0, 12.0));
        assert!(near(grip(&s, Grip::Head), (25.0, 12.0)) && near(grip(&s, Grip::Length), (45.0, 0.0)) && (s.h - 24.0).abs() < 1e-9);
        assert!((grip(&s, Grip::Shaft).1 - 2.0).abs() < 1e-9);
        // Not beyond what makes sense.
        s.drag_grip(Grip::Shaft, (0.0, 50.0));
        assert!((grip(&s, Grip::Shaft).1 - 12.0).abs() < 1e-9, "not wider than the head");
        s.drag_grip(Grip::Length, (-200.0, 0.0));
        assert!(s.w >= 20.0, "not shorter than the head: {}", s.w);
        s.drag_grip(Grip::Head, (-500.0, 12.0));
        assert!(s.grips().iter().all(|g| g.1.0.is_finite()));
    }

    #[test]
    fn handles_follow_turning_mirroring_and_sizing() {
        for make in [arrow as fn() -> Shape, double_arrow] {
            let mut s = make();
            s.turn_about(90.0, (0.0, 0.0));
            assert!(near(grip(&s, Grip::Length), (0.0, 15.0)));
            s.drag_grip(Grip::Length, (3.0, 30.0));
            assert!(near(grip(&s, Grip::Length), (0.0, 30.0)), "{:?}", grip(&s, Grip::Length));
            let mut m = make();
            m.flip(true, (0.0, 0.0));
            assert!(near(grip(&m, Grip::Length), (if m.form == Some(Form::Arrow) { -15.0 } else { -15.0 }, 0.0)));
            m.drag_grip(Grip::Length, (-40.0, 0.0));
            assert!((m.w - 55.0).abs() < 1e-6);
            let mut z = make();
            z.w *= 2.0;
            z.h *= 2.0;
            let shaft = grip(&z, Grip::Shaft);
            z.drag_grip(Grip::Length, (40.0, 0.0));
            assert!((grip(&z, Grip::Shaft).1 - shaft.1).abs() < 1e-6, "as large as it was stretched");
            // Other points than an arrow has: no handles.
            let _ = z.remove_edit_point(1);
            assert!(z.grips().is_empty());
        }
    }

    #[test]
    fn a_pipe_is_drawn_anew_when_its_size_or_colour_changes() {
        let mut p = pipe(100.0, 6.0, [75, 172, 198], [30, 90, 110], "DCN");
        assert!(!p.tidy_pipe(), "right from the start");
        let r = p.children[1].w;
        p.w = 200.0;
        assert!(p.tidy_pipe());
        assert!((p.children[1].w - r).abs() < 1e-9, "the opening is not stretched");
        assert!((p.children[0].w - 200.0).abs() < 1e-9 && !p.tidy_pipe());
        let light = |p: &Shape| p.children[0].style.gradient.as_ref().and_then(|g| g.stops.get(1).map(|s| s.color));
        let before = light(&p);
        p.restyle(&|s| s.fill = Some([200, 40, 40]));
        assert_ne!(light(&p), before);
        assert_eq!(p.children[0].style.fill, Some([200, 40, 40]));
        assert_ne!(p.children[1].style.fill, p.children[0].style.fill, "the opening is darker");
        p.restyle(&|s| s.fill = None);
        assert!(p.children.iter().all(|c| c.style.fill.is_none() && c.style.gradient.is_none()));
        p.flip(true, p.pin);
        p.w = 150.0;
        p.tidy_pipe();
        assert!(p.children[1].pin.0 < 0.0, "mirrored it stays open on the left");
        let text = serde_json::to_string(&p).unwrap_or_default();
        assert_eq!(serde_json::from_str::<Shape>(&text).ok().map(|s| s.form), Some(Some(Form::Pipe)));
    }

    #[test]
    fn a_label_goes_where_it_is_dragged_and_grows_with_the_shape() {
        let mut s = crate::pictos::tile("c 0 0 3", "Server");
        assert_eq!(s.grips().len(), 1);
        s.drag_grip(Grip::Label, (12.0, 3.0));
        assert!(near(s.text_frame().c, (12.0, 3.0)));
        s.w *= 2.0;
        assert!(near(s.text_frame().c, (24.0, 3.0)));
        s.text.clear();
        assert!(s.grips().is_empty());
    }
}
