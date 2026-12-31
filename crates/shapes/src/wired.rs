//! Symbols of circuit diagrams on the page (`Shape::wired`, 1.23.0): their terminals go onto the
//! grid, not their middle.

use crate::shapes::{P, Shape};

/// The grid of circuit diagrams, mm.
pub const STEP: f64 = 2.5;

/// What of `s` snaps while it is moved: its first terminal for a symbol of a circuit diagram.
pub fn anchor(s: &Shape) -> P {
    if s.wired && let Some(c) = s.conn_points().first() { *c } else { s.ref_point() }
}

/// A symbol of a circuit diagram just put at a point on the grid: its terminals go onto the grid.
pub fn onto_grid(s: &mut Shape) {
    if !s.wired {
        return;
    }
    let (a, p) = (anchor(s), s.pin);
    let off = |d: f64| (d / STEP).round() * STEP - d;
    s.shift((off(a.0 - p.0), off(a.1 - p.1)));
}
