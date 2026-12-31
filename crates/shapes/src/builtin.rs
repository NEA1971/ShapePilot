//! The stencils ShapePilot came with up to 1.9.8, made in code. ShapePilot itself no longer has
//! them: they are written as stencil files (packaging/stencils) by the ignored test
//! `stencil::tests::write_shipped_stencils`, and the tests use them.

use crate::shapes::{Kind, P, Shape};
use crate::stencil::{Master, Stencil};

/// A polygon; its points go to 0.0001 mm, since sine and cosine differ in the last digit from
/// one processor to the other and the shipped files are compared with what is made here.
fn poly(points: &[P]) -> Shape {
    let points: Vec<P> = points.iter().map(|p| crate::form::even(*p)).collect();
    Shape::poly(0, &points, true)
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

/// Connection points of a polygon around (0, 0): where its outline is above, below, left and
/// right of the middle.
fn sided(mut s: Shape) -> Shape {
    let seg = s.segments();
    let out = |d: P| {
        let mut best = 0.0f64;
        for (a, b) in &seg {
            // The ray t·d meets the piece a + u·(b − a).
            let e = (b.0 - a.0, b.1 - a.1);
            let det = e.0 * d.1 - e.1 * d.0;
            if det.abs() < 1e-12 {
                continue;
            }
            let t = (e.0 * a.1 - e.1 * a.0) / det;
            let u = (d.0 * a.1 - d.1 * a.0) / det;
            if (-1e-9..=1.0 + 1e-9).contains(&u) {
                best = best.max(t);
            }
        }
        (d.0 * best, d.1 * best)
    };
    let pts = [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)].map(out);
    s.set_conn_page(&pts);
    s
}

/// Members as one shape with the four connection points of its box; the members have none.
fn grouped(mut members: Vec<Shape>) -> Shape {
    for m in &mut members {
        m.conn = Some(Vec::new());
    }
    let mut g = Shape::group(0, members);
    g.conn = Some(vec![(0.0, -0.5), (0.5, 0.0), (0.0, 0.5), (-0.5, 0.0)]);
    g
}

/// A cloud, 32 × 20 mm: bulges around an ellipse.
fn cloud() -> Shape {
    // The bulges: middle and radius; the outline is the way round all of them.
    let c: [(f64, f64, f64); 6] = [(-9.5, -3.5, 6.0), (-7.0, 3.0, 5.5), (0.5, 4.5, 6.5), (8.0, 2.0, 5.5), (10.0, -4.0, 5.5), (1.0, -4.5, 6.0)];
    let n = 120;
    let pts: Vec<P> = (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            let d = (t.cos(), t.sin());
            // The farthest place on the ray from the middle that one of the circles reaches.
            let far = c.iter().filter_map(|(x, y, r)| {
                let along = x * d.0 + y * d.1;
                let q = along * along - (x * x + y * y - r * r);
                (q >= 0.0).then(|| along + q.sqrt())
            });
            let r = far.fold(1.0f64, f64::max);
            (d.0 * r, d.1 * r)
        })
        .collect();
    sided(poly(&pts))
}

/// A flash of lightning, 18 × 28 mm.
fn flash() -> Shape {
    let mut s = poly(&[(-1.0, 14.0), (7.0, 14.0), (2.5, 4.5), (9.0, 4.5), (-5.0, -14.0), (-1.0, -1.5), (-9.0, -1.5)]);
    s.conn = Some(vec![(0.0, 0.5), (-0.278, -0.5)]);
    s
}

/// The symbols of ISO 5807 (DIN 66001) the flowchart had not: storage, input and output,
/// processes, loops and remarks.
fn iso5807(english: bool) -> Vec<Master> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    let line = |a: P, b: P| Shape::line(0, a, b);
    let bare = |mut s: Shape| {
        s.style.fill = None;
        s
    };
    let stored = {
        let mut p = vec![(12.0, 7.5), (-12.0, 7.5)];
        p.extend(ellipse_arc((-12.0, 0.0), 6.0, 15.0, 90.0, 180.0, 18));
        p.push((12.0, -7.5));
        p.extend(ellipse_arc((12.0, 0.0), 6.0, 15.0, 270.0, -180.0, 18));
        sided(poly(&p))
    };
    let direct = {
        let mut p = vec![(12.0, 7.0), (-12.0, 7.0)];
        p.extend(ellipse_arc((-12.0, 0.0), 6.0, 14.0, 90.0, 180.0, 18));
        p.push((12.0, -7.0));
        p.extend(ellipse_arc((12.0, 0.0), 6.0, 14.0, -90.0, 180.0, 18));
        grouped(vec![poly(&p), Shape::from_drag(0, Kind::Ellipse, (9.0, -7.0), (15.0, 7.0))])
    };
    let internal = grouped(vec![rect(24.0, 18.0), line((-8.5, -9.0), (-8.5, 9.0)), line((-12.0, 5.5), (12.0, 5.5))]);
    let tape = {
        let mut g = grouped(vec![Shape::from_drag(0, Kind::Ellipse, (-9.0, -9.0), (9.0, 9.0)), line((0.0, -9.0), (10.0, -9.0))]);
        // The box is wider than the circle: the points lie on the circle.
        g.set_conn_page(&[(0.0, -9.0), (9.0, 0.0), (0.0, 9.0), (-9.0, 0.0)]);
        g
    };
    let paper = {
        let wave = |i: i32, y: f64| {
            let x = -15.0 + 30.0 * f64::from(i) / 24.0;
            (x, y + 2.0 * (std::f64::consts::TAU * f64::from(i) / 24.0).sin())
        };
        let mut p: Vec<P> = (0..=24).map(|i| wave(i, -5.5)).collect();
        p.extend((0..=24).rev().map(|i| wave(i, 5.5)));
        sided(poly(&p))
    };
    let display = {
        let mut p = vec![(9.0, 7.5), (-9.0, 7.5), (-15.0, 0.0), (-9.0, -7.5), (9.0, -7.5)];
        p.extend(ellipse_arc((9.0, 0.0), 12.0, 15.0, -90.0, 180.0, 18));
        sided(poly(&p))
    };
    let parallel = grouped(vec![line((-15.0, 1.5), (15.0, 1.5)), line((-15.0, -1.5), (15.0, -1.5))]);
    let loop_shape = |up: f64| sided(poly(&[(-15.0, -7.5 * up), (15.0, -7.5 * up), (15.0, 3.5 * up), (11.0, 7.5 * up), (-11.0, 7.5 * up), (-15.0, 3.5 * up)]));
    let note = {
        let mut dash = line((-22.0, 0.0), (-12.0, 0.0));
        dash.style.dash = crate::style::Dash::Dashed;
        let mut g = grouped(vec![bare(Shape::poly(0, &[(-9.0, 7.5), (-12.0, 7.5), (-12.0, -7.5), (-9.0, -7.5)], false)), dash]);
        g.conn = Some(vec![(-0.5, 0.0)]);
        g.text = t("Kommentar", "Comment").into();
        g.style.text.halign = crate::style::HAlign::Left;
        g.set_text_frame(&crate::shapes::TextFrame { c: (6.0, 0.0), w: 35.0, h: 14.0, angle: 0.0 });
        g.form = Some(crate::form::Form::Label);
        g
    };
    let dots = grouped(
        [-5.0, 0.0, 5.0]
            .into_iter()
            .map(|x| {
                let mut d = Shape::from_drag(0, Kind::Ellipse, (x - 1.0, -1.0), (x + 1.0, 1.0));
                d.style.fill = Some(crate::style::BLACK);
                d
            })
            .collect(),
    );
    vec![
        master("sp.flow.stored", t("Gespeicherte Daten", "Stored data"), stored),
        master("sp.flow.internal", t("Interner Speicher", "Internal storage"), internal),
        master("sp.flow.direct", t("Direktzugriffsspeicher", "Direct access storage"), direct),
        master("sp.flow.sequential", t("Sequentieller Speicher", "Sequential access storage"), tape),
        master("sp.flow.manual_input", t("Manuelle Eingabe", "Manual input"), sided(poly(&[(-15.0, -7.5), (15.0, -7.5), (15.0, 7.5), (-15.0, 2.0)]))),
        master("sp.flow.card", t("Lochkarte", "Card"), sided(poly(&[(-15.0, -7.5), (15.0, -7.5), (15.0, 7.5), (-10.0, 7.5), (-15.0, 2.5)]))),
        master("sp.flow.paper_tape", t("Lochstreifen", "Punched tape"), paper),
        master("sp.flow.display", t("Anzeige", "Display"), display),
        master("sp.flow.manual", t("Manuelle Verarbeitung", "Manual operation"), sided(poly(&[(-10.0, -7.5), (10.0, -7.5), (15.0, 7.5), (-15.0, 7.5)]))),
        master("sp.flow.preparation", t("Vorbereitung", "Preparation"), sided(poly(&[(-15.0, 0.0), (-10.0, -7.5), (10.0, -7.5), (15.0, 0.0), (10.0, 7.5), (-10.0, 7.5)]))),
        master("sp.flow.parallel", t("Parallelbetrieb", "Parallel mode"), parallel),
        master("sp.flow.loop_start", t("Schleife Anfang", "Loop start"), loop_shape(1.0)),
        master("sp.flow.loop_end", t("Schleife Ende", "Loop end"), loop_shape(-1.0)),
        master("sp.flow.connector", t("Verbindungsstelle", "Connector"), Shape::from_drag(0, Kind::Ellipse, (-5.0, -5.0), (5.0, 5.0))),
        master("sp.flow.annotation", t("Kommentar", "Annotation"), note),
        master("sp.flow.ellipsis", t("Auslassung", "Ellipsis"), dots),
    ]
}

/// A rectangle whose label sits where its control handle is (example for control handles).
fn movable_label(english: bool) -> Shape {
    use crate::shapes::{ControlHandle, Motion};
    let name = if english { "Label" } else { "Beschriftung" };
    let mut s = rect(30.0, 20.0);
    s.text = name.into();
    s.tb = Some(crate::shapes::TextBlock { w: 1.6, h: 0.5, ..Default::default() });
    s.controls = vec![ControlHandle {
        name: name.into(),
        x: 15.0,
        y: -6.0,
        motion: Motion::Free,
        tip: if english { "Drag the label" } else { "Beschriftung verschieben" }.into(),
        ..Default::default()
    }];
    s.formulas.insert("text_x".into(), format!("HANDLE(\"{name}\"; \"x\")"));
    s.formulas.insert("text_y".into(), format!("HANDLE(\"{name}\"; \"y\")"));
    s
}

/// A bar whose colour and percentage follow its control handle (example for control handles).
fn slider(english: bool) -> Shape {
    use crate::shapes::{ControlHandle, Motion};
    let name = if english { "Value" } else { "Wert" };
    let mut s = rect(40.0, 10.0);
    s.controls = vec![ControlHandle {
        name: name.into(),
        x: 20.0,
        y: 5.0,
        motion: Motion::Horizontal,
        min_x: Some(0.0),
        max_x: Some(40.0),
        tip: if english { "Set the value" } else { "Wert einstellen" }.into(),
        ..Default::default()
    }];
    let h = format!("HANDLE(\"{name}\"; \"x\")");
    s.formulas.insert("fill".into(), format!("IF({h}<13.33; RGB(220;60;60); IF({h}<26.67; RGB(240;190;40); RGB(60;170;80)))"));
    s.formulas.insert("text".into(), format!("ROUND({h}/40*100; 0)&\" %\""));
    s
}

/// The built-in stencils: basic shapes and flowchart, named in German or English.
pub fn builtin(english: bool) -> Vec<Stencil> {
    let t = |de: &'static str, en: &'static str| if english { en } else { de };
    // Their ids are from the old architecture stencil.
    let helpers = crate::pictos::helpers(english).into_iter().map(|(id, name, s)| master(&format!("sp.arch.{id}"), name, s));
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
            master("sp.basic.triangle", t("Dreieck", "Triangle"), sided(poly(&[(-12.0, -10.0), (12.0, -10.0), (0.0, 10.0)]))),
            master("sp.basic.diamond", t("Raute", "Diamond"), sided(poly(&[(0.0, -12.0), (15.0, 0.0), (0.0, 12.0), (-15.0, 0.0)]))),
            master("sp.basic.pentagon", t("Fünfeck", "Pentagon"), sided(poly(&regular(5, 12.0)))),
            master("sp.basic.hexagon", t("Sechseck", "Hexagon"), sided(poly(&regular(6, 12.0)))),
            master("sp.basic.star", t("Stern", "Star"), sided(poly(&star(5, 12.0, 5.0)))),
            master("sp.basic.trapezoid", t("Trapez", "Trapezoid"), sided(poly(&[(-15.0, -8.0), (15.0, -8.0), (9.0, 8.0), (-9.0, 8.0)]))),
            master("sp.basic.parallelogram", t("Parallelogramm", "Parallelogram"), sided(poly(&[(-15.0, -8.0), (9.0, -8.0), (15.0, 8.0), (-9.0, 8.0)]))),
            master("sp.basic.arrow_right", t("Einfachpfeil", "Arrow"), crate::form::arrow()),
            master("sp.basic.arrow_double", t("Doppelpfeil", "Double arrow"), crate::form::double_arrow()),
            master("sp.basic.cloud", t("Wolke", "Cloud"), cloud()),
            master("sp.basic.flash", t("Blitz", "Lightning"), flash()),
            master("sp.basic.movable_label", t("Rechteck mit verschiebbarer Beschriftung", "Rectangle with movable label"), movable_label(english)),
            master("sp.basic.slider", t("Wertregler", "Value slider"), slider(english)),
        ]
        .into_iter()
        .chain(helpers)
        .collect(),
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
            master("sp.flow.decision", t("Entscheidung", "Decision"), sided(poly(&[(0.0, -10.0), (15.0, 0.0), (0.0, 10.0), (-15.0, 0.0)]))),
            master("sp.flow.terminator", t("Start/Ende", "Start/End"), {
                let mut s = rect(30.0, 12.0);
                s.style.radius = 6.0;
                s
            }),
            master("sp.flow.data", t("Daten", "Data"), sided(poly(&[(-15.0, -7.5), (10.0, -7.5), (15.0, 7.5), (-10.0, 7.5)]))),
            master("sp.flow.document", t("Dokument", "Document"), sided(doc)),
            master("sp.flow.subprocess", t("Unterprozess", "Subprocess"), sub),
            master("sp.flow.database", t("Datenbank", "Database"), db),
        ]
        .into_iter()
        .chain(iso5807(english))
        .collect(),
    };
    let tiles = |prefix: &str, list: &[crate::pictos::Picto]| -> Vec<Master> {
        list.iter().map(|(id, de, en, d)| master(&format!("sp.{prefix}.{id}"), t(de, en), crate::pictos::tile(d, t(de, en)))).collect()
    };
    let mut net = Stencil { name: t("Netzwerk", "Network").into(), masters: tiles("net", crate::pictos::NETWORK) };
    net.masters.push(master("sp.net.pipe", t("Netzwerkbalken (Rohr)", "Network bar (pipe)"), crate::pictos::pipe("LAN")));
    let scada = Stencil { name: t("SCADA und Leittechnik", "SCADA and control").into(), masters: tiles("scada", crate::pictos::SCADA) };
    let comm_masters = tiles("comm", crate::pictos::COMMUNICATION);
    let comm = Stencil { name: t("Kommunikation und Sicherheit", "Communication and security").into(), masters: comm_masters };
    let arch = Stencil {
        name: t("Architektur", "Architecture").into(),
        masters: crate::plan::stencil(english).into_iter().map(|(id, name, s)| master(&format!("sp.plan.{id}"), name, s)).collect(),
    };
    let org = Stencil {
        name: t("Org-Charts", "Org charts").into(),
        masters: [
            (crate::card::Card::TagsBelow, "below", t("Org-Box, Tags unten", "Org box, tags below")),
            (crate::card::Card::TagsBeside, "beside", t("Org-Box, Tags rechts", "Org box, tags beside")),
            (crate::card::Card::TagsHanging, "hanging", t("Org-Box, Tags angehängt", "Org box, tags hanging")),
            (crate::card::Card::TitleBeside, "title", t("Org-Box, Titel links", "Org box, title beside")),
        ]
        .into_iter()
        .map(|(k, id, name)| master(&format!("sp.org.{id}"), name, crate::card::make(k, english)))
        .collect(),
    };
    let rack = Stencil {
        name: t("19-Zoll-Shapes", "19-inch shapes").into(),
        masters: crate::rack::stencil(english).into_iter().map(|(id, name, s)| master(&format!("sp.rack.{id}"), name, s)).collect(),
    };
    let solid = Stencil {
        name: t("3D-Blöcke", "3D blocks").into(),
        masters: crate::solid::stencil(english).into_iter().map(|(id, name, s)| master(&format!("sp.solid.{id}"), name, s)).collect(),
    };
    let iface = Stencil {
        name: t("Schnittstellen-Management", "Interface management").into(),
        masters: vec![master("sp.iface.system", "System", crate::iface::system()), master("sp.iface.line", t("Schnittstelle", "Interface"), crate::iface::line())],
    };
    let norm = |prefix: &str, list: &[crate::pictos::Picto], beside| -> Vec<Master> {
        list.iter().map(|(id, de, en, d)| master(&format!("sp.{prefix}.{id}"), t(de, en), crate::norm::symbol(d, beside, english))).collect()
    };
    let installation = Stencil {
        name: t("Elektroinstallation", "Electrical installation").into(),
        masters: norm("elinst", crate::norm::INSTALLATION, crate::norm::Beside::Above),
    };
    let circuit = Stencil {
        name: t("Stromlaufplan", "Circuit diagram").into(),
        masters: norm("circuit", crate::norm::CIRCUIT, crate::norm::Beside::Left),
    };
    let water = Stencil {
        name: t("Wasser und Abwasser", "Water and drainage").into(),
        masters: norm("water", crate::norm::WATER, crate::norm::Beside::Pipe),
    };
    let hvac = Stencil {
        name: t("Heizung, Klima, Lüftung", "Heating, cooling, ventilation").into(),
        masters: norm("hvac", crate::norm::HVAC, crate::norm::Beside::Pipe),
    };
    let furniture = Stencil {
        name: t("Einbauten und Möbel", "Fittings and furniture").into(),
        masters: crate::norm::furniture(english).into_iter().map(|(id, name, s)| master(&format!("sp.furniture.{id}"), name, s)).collect(),
    };
    let fire = Stencil {
        name: t("Brandschutz und Rettung", "Fire protection and escape").into(),
        masters: crate::norm::signs(english)
            .into_iter()
            .chain(crate::norm::FIRE.iter().map(|(id, de, en, d)| (*id, t(de, en), crate::norm::plan_symbol(id, d, english))))
            .map(|(id, name, s)| master(&format!("sp.fire.{id}"), name, s))
            .collect(),
    };
    vec![basic, flow, net, scada, comm, arch, crate::frames::frame_stencil(english), org, rack, solid, iface, installation, circuit, water, hvac, furniture, fire]
}

