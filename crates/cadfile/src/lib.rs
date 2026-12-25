//! CAD drawings in ShapePilot (1.22.2): DXF and DWG files read as shapes or as a sharp picture, and
//! pages written as DXF or DWG. The files themselves are read and written by CADCraft
//! (`cadcraft-io`); here its drawing model is turned into shapes ([`read`]) and back ([`write`]).

pub mod read;
pub mod write;

use cadcraft_geom::Vec2;
use cadcraft_shapes::shapes::P;

/// Height of a capital letter as part of the text size: CAD programs give the first, ShapePilot
/// (as Visio) the second.
pub(crate) const CAPITAL: f64 = 0.716;

/// The application name under which AutoCAD keeps a hatch's background colour.
pub(crate) const HATCH_BACK: &str = "HATCHBACKGROUNDCOLOR";

/// The file endings of CAD drawings.
pub const EXTS: [&str; 2] = ["dxf", "dwg"];

/// Whether a path is a CAD drawing by its name.
pub fn is_cad(p: &std::path::Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

pub(crate) fn v2(p: P) -> Vec2 {
    Vec2::new(p.0, p.1)
}
