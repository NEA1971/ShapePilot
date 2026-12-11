//! The stencils ShapePilot came with up to 1.9.8, made in code. ShapePilot itself no longer has
//! them: they are written as stencil files (packaging/stencils) by the ignored test
//! `stencil::tests::write_shipped_stencils`, and the tests use them.

use crate::shapes::{Kind, P, Shape};
use crate::stencil::{Master, Stencil};

fn poly(points: &[P]) -> Shape {
    Shape::poly(0, points, true)
}

/// A regular polygon with `n` corners, radius `r`, one corner on top.
fn regular(n: usize, r: f64) -> Vec<P> {
    (0..n)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64;
            (r * t.cos(), r * t.sin())
        })
        .collect()
}

fn star(n: usize, r: f64, inner: f64) -> Vec<P> {
    (0..2 * n)
        .map(|i| {
            let t = std::f64::consts::FRAC_PI_2 + std::f64::consts::PI * i as f64 / n as f64;
            let rr = if i % 2 == 0 { r } else { inner };
            (rr * t.cos(), rr * t.sin())
        })
        .collect()
}

fn rect(w: f64, h: f64) -> Shape {
    Shape::from_drag(0, Kind::Rect, (-w / 2.0, -h / 2.0), (w / 2.0, h / 2.0))
}

/// Points along the half ellipse of width `w`, height `h` around `c`, from angle `a0` by `sweep`.
fn ellipse_arc(c: P, w: f64, h: f64, a0: f64, sweep: f64, n: usize) -> Vec<P> {
    (0..=n)
        .map(|i| {
            let t = (a0 + sweep * i as f64 / n as f64).to_radians();
            (c.0 + w / 2.0 * t.cos(), c.1 + h / 2.0 * t.sin())
        })
        .collect()
}

/// A master with its pin at (0, 0).
fn master(id: &str, name: &str, mut shape: Shape) -> Master {
    let pin = shape.pin;
    shape.shift((-pin.0, -pin.1));
    shape.id = 0;
    Master { id: id.into(), name: name.into(), shape }
}

/// The built-in stencils: basic shapes and flowchart, named in German or English.
pub fn builtin(english: bool) -> Vec<Stencil> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let basic = Stencil {
        name: t("Standardformen", "Basic Shapes").into(),
        masters: vec![
            master("sp.basic.rect", t("Rechteck", "Rectangle"), rect(30.0, 20.0)),
            master("sp.basic.square", t("Quadrat", "Square"), rect(20.0, 20.0)),
            master("sp.basic.rounded", t("Abgerundetes Rechteck", "Rounded rectangle"), {
                let mut s = rect(30.0, 20.0);
                s.style.radius = 3.0;
                s
            }),
            master("sp.basic.circle", t("Kreis", "Circle"), Shape::from_drag(0, Kind::Ellipse, (-10.0, -10.0), (10.0, 10.0))),
            master("sp.basic.ellipse", t("Ellipse", "Ellipse"), Shape::from_drag(0, Kind::Ellipse, (-15.0, -10.0), (15.0, 10.0))),
            master("sp.basic.triangle", t("Dreieck", "Triangle"), poly(&[(-12.0, -10.0), (12.0, -10.0), (0.0, 10.0)])),
            master("sp.basic.diamond", t("Raute", "Diamond"), poly(&[(0.0, -12.0), (15.0, 0.0), (0.0, 12.0), (-15.0, 0.0)])),
            master("sp.basic.pentagon", t("Fünfeck", "Pentagon"), poly(&regular(5, 12.0))),
            master("sp.basic.hexagon", t("Sechseck", "Hexagon"), poly(&regular(6, 12.0))),
            master("sp.basic.star", t("Stern", "Star"), poly(&star(5, 12.0, 5.0))),
            master("sp.basic.arrow_right", t("Pfeil nach rechts", "Right arrow"), poly(&[(-15.0, -4.0), (5.0, -4.0), (5.0, -9.0), (15.0, 0.0), (5.0, 9.0), (5.0, 4.0), (-15.0, 4.0)])),
            master(
                "sp.basic.arrow_double",
                t("Doppelpfeil", "Double arrow"),
                poly(&[(-15.0, 0.0), (-6.0, -8.0), (-6.0, -4.0), (6.0, -4.0), (6.0, -8.0), (15.0, 0.0), (6.0, 8.0), (6.0, 4.0), (-6.0, 4.0), (-6.0, 8.0)]),
            ),
            master("sp.basic.arrow_up", t("Pfeil nach oben", "Up arrow"), poly(&[(-4.0, -15.0), (4.0, -15.0), (4.0, 5.0), (9.0, 5.0), (0.0, 15.0), (-9.0, 5.0), (-4.0, 5.0)])),
        ],
    };
    let doc = {
        // Wavy bottom edge.
        let mut pts = vec![(-15.0, 10.0), (15.0, 10.0)];
        pts.extend((0..=16).map(|i| {
            let x = 15.0 - 30.0 * f64::from(i) / 16.0;
            let y = -8.0 + 2.5 * (std::f64::consts::TAU * f64::from(i) / 16.0).sin();
            (x, y)
        }));
        poly(&pts)
    };
    let sub = {
        let r = rect(30.0, 15.0);
        let a = Shape::line(0, (-12.0, -7.5), (-12.0, 7.5));
        let b = Shape::line(0, (12.0, -7.5), (12.0, 7.5));
        Shape::group(0, vec![r, a, b])
    };
    let db = {
        // Body: sides and bottom half ellipse; top ellipse.
        let mut body = vec![(-12.0, 10.0)];
        body.extend(ellipse_arc((0.0, -10.0), 24.0, 6.0, 180.0, 180.0, 18));
        body.push((12.0, 10.0));
        body.extend(ellipse_arc((0.0, 10.0), 24.0, 6.0, 0.0, -180.0, 18));
        let top = Shape::from_drag(0, Kind::Ellipse, (-12.0, 7.0), (12.0, 13.0));
        Shape::group(0, vec![poly(&body), top])
    };
    let flow = Stencil {
        name: t("Flussdiagramm", "Flowchart").into(),
        masters: vec![
            master("sp.flow.process", t("Prozess", "Process"), rect(30.0, 15.0)),
            master("sp.flow.decision", t("Entscheidung", "Decision"), poly(&[(0.0, -10.0), (15.0, 0.0), (0.0, 10.0), (-15.0, 0.0)])),
            master("sp.flow.terminator", t("Start/Ende", "Start/End"), {
                let mut s = rect(30.0, 12.0);
                s.style.radius = 6.0;
                s
            }),
            master("sp.flow.data", t("Daten", "Data"), poly(&[(-15.0, -7.5), (10.0, -7.5), (15.0, 7.5), (-10.0, 7.5)])),
            master("sp.flow.document", t("Dokument", "Document"), doc),
            master("sp.flow.subprocess", t("Unterprozess", "Subprocess"), sub),
            master("sp.flow.database", t("Datenbank", "Database"), db),
        ],
    };
    let tiles = |prefix: &str, list: &[crate::pictos::Picto]| -> Vec<Master> {
        list.iter().map(|(id, de, en, d)| master(&format!("sp.{prefix}.{id}"), t(de, en), crate::pictos::tile(d, t(de, en)))).collect()
    };
    let net = Stencil { name: t("Netzwerk", "Network").into(), masters: tiles("net", crate::pictos::NETWORK) };
    let scada = Stencil { name: t("SCADA und Leittechnik", "SCADA and control").into(), masters: tiles("scada", crate::pictos::SCADA) };
    let comm_masters = tiles("comm", crate::pictos::COMMUNICATION);
    let comm = Stencil { name: t("Kommunikation und Sicherheit", "Communication and security").into(), masters: comm_masters };
    let arch = Stencil {
        name: t("Architektur und Blöcke", "Architecture and blocks").into(),
        masters: crate::pictos::architecture(english).into_iter().map(|(id, name, s)| master(&format!("sp.arch.{id}"), name, s)).collect(),
    };
    vec![basic, flow, net, scada, comm, arch, crate::frames::frame_stencil(english)]
}

