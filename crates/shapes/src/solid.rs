//! Blocks that look solid (1.22.19): drawn from their size, a depth set with yellow handles and
//! one fill colour, from which light and shade are worked out.

use serde::{Deserialize, Serialize};

use crate::form::{Grip, even};
use crate::shapes::{Kind, P, Shape};
use crate::style::{BLACK, GradKind, GradStop, Gradient, Rgb, Style, WHITE, mix};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Body {
    /// Cube and plate.
    Box,
    Cylinder,
    Cone,
    Pyramid,
    Sphere,
    Prism,
    /// An open tube, standing.
    Tube,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Solid {
    pub body: Body,
    /// How far it goes back, across and up, mm; of round bodies the second is half the height of
    /// the ellipse on top, of a tube the first the thickness of its wall.
    pub depth: P,
}

impl Solid {
    pub fn sanitize(&mut self) {
        let f = |v: f64| if v.is_finite() { v.clamp(0.0, 1e5) } else { 1.0 };
        self.depth = (f(self.depth.0), f(self.depth.1));
    }
}

fn smooth(stops: &[(f64, Rgb)], angle: f64) -> Gradient {
    Gradient { kind: GradKind::Linear, angle, stops: stops.iter().map(|(pos, color)| GradStop { pos: *pos, color: *color, transparency: 0 }).collect(), ..Gradient::default() }
}

/// The faces of the body; the first is in the plain fill colour (or begins with it).
fn faces(s: &Solid, (w, h): P, st: &Style) -> Vec<Shape> {
    let (x0, y0, x1, y1) = (-w / 2.0, -h / 2.0, w / 2.0, h / 2.0);
    let dx = s.depth.0.min(w * 0.9);
    let dy = s.depth.1.min(h * 0.9);
    let fill = st.fill.filter(|_| st.pattern.is_none());
    let plain = Style { gradient: None, ..st.clone() };
    let tone = |light: f64| {
        let c = fill.map(|c| if light > 0.0 { mix(c, WHITE, light) } else { mix(c, BLACK, -light) });
        Style { fill: c.or(st.fill), ..plain.clone() }
    };
    let poly = |pts: &[P], st: Style| {
        let pts: Vec<P> = pts.iter().map(|p| even(*p)).collect();
        let mut s = Shape::poly(0, &pts, true);
        s.style = st;
        s
    };
    let oval = |c: P, rx: f64, ry: f64, st: Style| {
        let mut s = Shape::from_drag(0, Kind::Ellipse, (c.0 - rx, c.1 - ry), (c.0 + rx, c.1 + ry));
        s.style = st;
        s
    };
    // Round to the front: light a little left of the middle.
    let round = |c: Rgb| smooth(&[(0.0, c), (0.35, mix(c, WHITE, 0.5)), (0.65, c), (1.0, mix(c, BLACK, 0.35))], 0.0);
    let rounded = Style { gradient: fill.map(round), ..plain.clone() };
    // The lower half of the ellipse at the foot, from left to right.
    let foot = |ry: f64| -> Vec<P> {
        (0..=24)
            .map(|i| {
                let a = (180.0 + 180.0 * f64::from(i) / 24.0).to_radians();
                (w / 2.0 * a.cos(), y0 + ry + ry * a.sin())
            })
            .collect()
    };
    match s.body {
        Body::Box => vec![
            poly(&[(x0, y0), (x1 - dx, y0), (x1 - dx, y1 - dy), (x0, y1 - dy)], plain.clone()),
            poly(&[(x0, y1 - dy), (x1 - dx, y1 - dy), (x1, y1), (x0 + dx, y1)], tone(0.35)),
            poly(&[(x1 - dx, y0), (x1, y0 + dy), (x1, y1), (x1 - dx, y1 - dy)], tone(-0.3)),
        ],
        Body::Prism => {
            let m = (x0 + x1 - dx) / 2.0;
            vec![
                poly(&[(x0, y0), (x1 - dx, y0), (m, y1 - dy)], plain.clone()),
                poly(&[(x1 - dx, y0), (x1, y0 + dy), (m + dx, y1), (m, y1 - dy)], tone(-0.3)),
            ]
        }
        Body::Pyramid => {
            let top = (0.0, y1);
            vec![poly(&[(x0, y0), (x1 - dx, y0), top], plain.clone()), poly(&[(x1 - dx, y0), (x1, y0 + dy), top], tone(-0.3))]
        }
        Body::Sphere => {
            let g = fill.map(|c| Gradient { kind: GradKind::Radial, origin: (0.35, 0.68), stops: [(0.0, c), (0.02, mix(c, WHITE, 0.65)), (0.45, c), (1.0, mix(c, BLACK, 0.5))].iter().map(|(pos, color)| GradStop { pos: *pos, color: *color, transparency: 0 }).collect(), ..Gradient::default() });
            vec![oval((0.0, 0.0), w / 2.0, h / 2.0, Style { gradient: g, ..plain.clone() })]
        }
        Body::Cone => {
            let ry = s.depth.1.min(h * 0.45);
            let mut p = foot(ry);
            p.push((0.0, y1));
            vec![poly(&p, rounded)]
        }
        Body::Cylinder | Body::Tube => {
            let ry = s.depth.1.min(h * 0.45);
            let mut p = vec![(x0, y1 - ry)];
            p.extend(foot(ry));
            p.push((x1, y1 - ry));
            // Up to the lid, whose ellipse covers the rest.
            p.extend((0..=24).map(|i| {
                let a = (-180.0 * f64::from(i) / 24.0).to_radians();
                (w / 2.0 * a.cos(), y1 - ry + ry * a.sin())
            }));
            let mut v = vec![poly(&p, rounded), oval((0.0, y1 - ry), w / 2.0, ry, tone(0.35))];
            if s.body == Body::Tube {
                let k = 1.0 - (s.depth.0 / (w / 2.0)).clamp(0.02, 0.95);
                let hole = fill.map(|c| (mix(c, BLACK, 0.55), smooth(&[(0.0, mix(c, BLACK, 0.55)), (1.0, mix(c, BLACK, 0.1))], 0.0)));
                let st = match hole {
                    Some((c, g)) => Style { fill: Some(c), gradient: Some(g), ..plain.clone() },
                    None => plain.clone(),
                };
                v.push(oval((0.0, y1 - ry), w / 2.0 * k, ry * k, st));
            }
            v
        }
    }
}

/// Draw the body anew where needed; whether anything changed.
fn tidy_one(s: &mut Shape) -> bool {
    let Some(solid) = s.solid else { return false };
    if s.kind != Kind::Group || s.w < 1e-3 || s.h < 1e-3 {
        return false;
    }
    let st = s.children.first().map_or_else(Style::default, |c| c.style.clone());
    let mut new = faces(&solid, (s.w, s.h), &Style { shadow: None, ..st });
    for m in &mut new {
        m.conn = Some(Vec::new());
    }
    if s.base == (s.w, s.h) && crate::card::same(&s.children, &new) {
        return false;
    }
    for (n, o) in new.iter_mut().zip(&s.children) {
        n.id = o.id;
    }
    s.children = new;
    s.base = (s.w, s.h);
    true
}

/// Bring the bodies among `shapes` (also in groups) up to date; whether anything changed.
pub fn tidy(shapes: &mut [Shape]) -> bool {
    let mut any = false;
    for s in shapes {
        if s.solid.is_some() {
            any |= tidy_one(s);
        } else if !s.children.is_empty() {
            any |= tidy(&mut s.children);
        }
    }
    any
}

fn made(body: Body, w: f64, h: f64, depth: P) -> Shape {
    let mut s = Shape::from_drag(0, Kind::Group, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0));
    s.style = Style { fill: None, line: None, ..Style::default() };
    let mut first = Shape::from_drag(0, Kind::Rect, (-1.0, -1.0), (1.0, 1.0));
    first.style = Style { fill: Some([120, 170, 210]), line: Some([60, 90, 115]), line_w: 0.18, ..Style::default() };
    s.children = vec![first];
    s.solid = Some(Solid { body, depth });
    s.behavior.group_select = crate::sheet::GroupSelect::GroupOnly;
    // On the outline, also when the depth changes.
    s.conn = Some(match body {
        Body::Cone | Body::Pyramid => vec![(0.0, -0.5), (0.0, 0.5)],
        Body::Prism => vec![(0.0, -0.5), (-0.5, -0.5)],
        _ => vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)],
    });
    if body == Body::Box || body == Body::Prism {
        // The text on the front.
        let f = crate::shapes::TextFrame { c: (-depth.0 / 2.0, -depth.1 / 2.0), w: w - depth.0, h: h - depth.1, angle: 0.0 };
        s.set_text_frame(&f);
    }
    tidy_one(&mut s);
    s
}

/// The stencil: (id, name, shape).
pub fn stencil(english: bool) -> Vec<(&'static str, &'static str, Shape)> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    vec![
        ("cube", t("Würfel", "Cube"), made(Body::Box, 24.0, 24.0, (7.0, 7.0))),
        ("plate", t("Platte", "Plate"), made(Body::Box, 40.0, 14.0, (12.0, 10.0))),
        ("cylinder", t("Zylinder", "Cylinder"), made(Body::Cylinder, 20.0, 26.0, (0.0, 3.0))),
        ("tube", t("Rohr", "Tube"), made(Body::Tube, 20.0, 26.0, (3.0, 3.0))),
        ("cone", t("Kegel", "Cone"), made(Body::Cone, 22.0, 26.0, (0.0, 3.0))),
        ("pyramid", t("Pyramide", "Pyramid"), made(Body::Pyramid, 26.0, 24.0, (8.0, 5.0))),
        ("prism", t("Prisma", "Prism"), made(Body::Prism, 32.0, 22.0, (12.0, 6.0))),
        ("sphere", t("Kugel", "Sphere"), made(Body::Sphere, 22.0, 22.0, (0.0, 0.0))),
    ]
}

impl Shape {
    /// Its light and shade after a change of colour.
    pub(crate) fn tidy_solid(&mut self) {
        tidy_one(self);
    }

    pub(crate) fn solid_grips(&self) -> Vec<(Grip, P)> {
        let Some(s) = &self.solid else { return Vec::new() };
        let (x, y) = (self.w / 2.0, self.h / 2.0);
        let (dx, dy) = (s.depth.0.min(self.w * 0.9), s.depth.1.min(self.h * 0.9));
        let ry = s.depth.1.min(self.h * 0.45);
        let v = match s.body {
            Body::Box => vec![(Grip::Depth, (x - dx, y - dy))],
            Body::Prism => vec![(Grip::Depth, ((-x + x - dx) / 2.0, y - dy))],
            Body::Pyramid => vec![(Grip::Depth, (x - dx, -y)), (Grip::Rise, (x, dy - y))],
            Body::Cylinder => vec![(Grip::Depth, (0.0, y - 2.0 * ry))],
            Body::Cone => vec![(Grip::Depth, (x, ry - y))],
            Body::Tube => vec![(Grip::Depth, (0.0, y - 2.0 * ry)), (Grip::Wall, (x - s.depth.0.clamp(0.02 * x, 0.95 * x), y - ry))],
            Body::Sphere => Vec::new(),
        };
        v.into_iter().map(|(g, p)| (g, self.to_page(p))).collect()
    }

    pub(crate) fn drag_solid(&mut self, g: Grip, p: P) {
        let l = self.to_local(p);
        let (w, h) = (self.w, self.h);
        let (x, y) = (w / 2.0, h / 2.0);
        let Some(s) = self.solid.as_mut() else { return };
        let up = |v: f64| v.clamp(0.0, h * 0.9);
        match (g, s.body) {
            (Grip::Depth, Body::Box) => s.depth = ((x - l.0).clamp(0.0, w * 0.9), up(y - l.1)),
            (Grip::Depth, Body::Prism) => s.depth = ((-2.0 * l.0).clamp(0.0, w * 0.9), up(y - l.1)),
            (Grip::Depth, Body::Pyramid) => s.depth.0 = (x - l.0).clamp(0.0, w * 0.9),
            (Grip::Rise, Body::Pyramid) => s.depth.1 = up(l.1 + y),
            (Grip::Depth, Body::Cylinder | Body::Tube) => s.depth.1 = ((y - l.1) / 2.0).clamp(0.2, h * 0.45),
            (Grip::Depth, Body::Cone) => s.depth.1 = (l.1 + y).clamp(0.2, h * 0.45),
            (Grip::Wall, Body::Tube) => s.depth.0 = (x - l.0).clamp(0.02 * x, 0.95 * x),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_keep_within_their_box_and_take_their_shade_from_the_fill() {
        for (id, _, mut s) in stencil(false) {
            assert!(!tidy(std::slice::from_mut(&mut s)), "{id}: right from the start");
            let inside = |s: &Shape| {
                let b = s.children.iter().map(Shape::bounds).fold((0.0f64, 0.0f64, 0.0f64, 0.0f64), |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
                let e = 1e-3;
                (b.0 + s.w / 2.0).abs() < e && (b.2 - s.w / 2.0).abs() < e && (b.1 + s.h / 2.0).abs() < e && (b.3 - s.h / 2.0).abs() < e
            };
            assert!(inside(&s), "{id}");
            s.w *= 1.7;
            tidy(std::slice::from_mut(&mut s));
            assert!(inside(&s), "{id} wider");
            s.restyle(&|st| st.fill = Some([200, 60, 60]));
            assert_eq!(s.children[0].style.fill, Some([200, 60, 60]), "{id}");
            assert!(s.children.len() == 1 || s.children[1].style.fill != s.children[0].style.fill, "{id}");
            s.restyle(&|st| st.clear_fill());
            assert!(s.children.iter().all(|c| !c.style.filled()), "{id}");
            // Each handle leads to where it is dragged.
            for (g, p) in s.solid_grips() {
                let q = (p.0 - 0.5, p.1 - 0.5);
                let mut t = s.clone();
                t.drag_solid(g, q);
                assert!(t.solid.is_some_and(|x| Some(x) != s.solid), "{id} {g:?}");
                // The picture changes at once, not only the value (1.22.21).
                assert!(tidy(std::slice::from_mut(&mut t)), "{id} {g:?}: drawn anew");
                assert!(inside(&t), "{id} {g:?}");
            }
        }
    }
}
