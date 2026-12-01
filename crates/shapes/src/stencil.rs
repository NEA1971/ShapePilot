//! Masters and stencils.
//!
//! A master is a named shape (often a group) kept in a stencil; dropping it on a page makes a copy
//! that remembers which master it came from ([`Shape::master`]), and the master itself goes into
//! the drawing's document stencil. A stencil file (.spss) is a ZIP with indented JSON:
//! `stencil.json` (format, name, master files in order) and `masters/master-N.json`.
//!
//! The built-in stencils (basic shapes, flowchart) are drawn here, so they carry no licence.

use std::io::{Cursor, Read, Write};

use serde::{Deserialize, Serialize};

use crate::shapes::{Kind, P, Shape};

/// Stencil file extension.
pub const EXT: &str = "spss";
/// Version of the stencil file layout.
pub const FORMAT: u32 = 1;
const MAX_PART: u64 = 64 << 20;

/// A master shape.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Master {
    /// Stable id (built-in ones start with `sp.`).
    pub id: String,
    pub name: String,
    /// Its shape, pin at (0, 0).
    pub shape: Shape,
}

impl Master {
    /// A copy for the page with its pin at `at`.
    pub fn instance(&self, at: P) -> Shape {
        let mut s = self.shape.clone();
        s.pin = at;
        s.master = Some(self.id.clone());
        s
    }
}

/// A stencil: masters under a name.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stencil {
    pub name: String,
    pub masters: Vec<Master>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Head {
    format: u32,
    name: String,
    masters: Vec<String>,
}

/// The file contents of a stencil.
pub fn write(s: &Stencil) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let names: Vec<String> = (0..s.masters.len()).map(|i| format!("masters/master-{}.json", i + 1)).collect();
    let head = Head { format: FORMAT, name: s.name.clone(), masters: names.clone() };
    let mut part = |name: &str, text: String| -> Result<(), String> {
        z.start_file(name, opt).map_err(|e| e.to_string())?;
        z.write_all(text.as_bytes()).map_err(|e| e.to_string())
    };
    part("stencil.json", serde_json::to_string_pretty(&head).map_err(|e| e.to_string())?)?;
    for (n, m) in names.iter().zip(&s.masters) {
        part(n, serde_json::to_string_pretty(m).map_err(|e| e.to_string())?)?;
    }
    z.finish().map(Cursor::into_inner).map_err(|e| e.to_string())
}

/// Read a stencil file.
pub fn read(bytes: &[u8]) -> Result<Stencil, String> {
    let mut z = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("keine ShapePilot-Schablone ({e})"))?;
    let mut text = |name: &str| -> Option<String> {
        let f = z.by_name(name).ok()?;
        let mut s = String::new();
        f.take(MAX_PART).read_to_string(&mut s).ok()?;
        Some(s)
    };
    let head: Head = serde_json::from_str(&text("stencil.json").ok_or("stencil.json fehlt")?).map_err(|e| format!("stencil.json: {e}"))?;
    let mut masters = Vec::new();
    for n in head.masters.iter().take(10_000) {
        if let Some(t) = text(n)
            && let Ok(mut m) = serde_json::from_str::<Master>(&t)
        {
            m.shape.sanitize();
            m.name.truncate(200);
            masters.push(m);
        }
    }
    Ok(Stencil { name: head.name.chars().take(200).collect(), masters })
}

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
    vec![basic, flow]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_stencils_are_sound() {
        for english in [false, true] {
            let b = builtin(english);
            assert_eq!(b.len(), 2);
            let mut ids = Vec::new();
            for st in &b {
                for m in &st.masters {
                    assert!(m.shape.pin.0.abs() < 1e-9 && m.shape.pin.1.abs() < 1e-9, "{}", m.id);
                    assert!(m.shape.w > 0.0 && m.shape.h > 0.0, "{}", m.id);
                    ids.push(m.id.clone());
                }
            }
            let n = ids.len();
            ids.sort();
            ids.dedup();
            assert_eq!(ids.len(), n, "ids are unique");
        }
        assert_eq!(builtin(true)[0].masters[0].name, "Rectangle");
    }

    #[test]
    fn instances_remember_their_master() {
        let m = &builtin(false)[1].masters[5];
        let s = m.instance((100.0, 50.0));
        assert_eq!(s.pin, (100.0, 50.0));
        assert_eq!(s.master.as_deref(), Some("sp.flow.subprocess"));
        assert_eq!(s.kind, Kind::Group);
    }

    #[test]
    fn stencil_file_round_trip() {
        let st = builtin(false).remove(0);
        let bytes = write(&st).unwrap_or_default();
        let back = read(&bytes).unwrap_or_default();
        assert_eq!(back, st);
        assert!(read(b"nope").is_err());
    }
}
