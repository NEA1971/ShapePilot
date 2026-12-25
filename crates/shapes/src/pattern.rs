//! Fill patterns and hatches (1.22.7): lines and dots over the fill colour of a shape. A pattern
//! keeps its size on paper when the shape is resized and turns with it.

use serde::{Deserialize, Serialize};

use crate::shapes::P;
use crate::style::Rgb;

/// One family of parallel lines, all lengths in units of the pattern's spacing: `delta` leads from
/// one line to the next (along the line, across it), `dashes` are drawn (> 0), left out (< 0) or a
/// dot (0); empty: a line without gaps. The same as a line of a CAD pattern file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Family {
    pub angle: f64,
    pub origin: P,
    pub delta: P,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dashes: Vec<f64>,
}

/// The pattern of a shape's fill. The fill colour of the shape is what shows between the lines.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pattern {
    /// One of [`DEFS`], or [`CUSTOM`] with lines of its own.
    pub kind: String,
    pub color: Rgb,
    /// Distance of the lines, mm on paper.
    pub spacing: f64,
    /// Turned by this much, degrees counterclockwise.
    pub angle: f64,
    /// The lines of a pattern from a CAD file, and its name there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<Family>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub name: String,
}

pub const CUSTOM: &str = "custom";

impl Default for Pattern {
    fn default() -> Self {
        Pattern::new("diag_up")
    }
}

type Fam = (f64, P, P, &'static [f64]);

/// A pattern to choose.
#[derive(Debug)]
pub struct Def {
    pub id: &'static str,
    pub de: &'static str,
    pub en: &'static str,
    /// The number of the nearest pattern in Visio (its own one for the first group).
    pub visio: u8,
    /// Usual spacing and line width, mm.
    pub spacing: f64,
    pub weight: f64,
    lines: &'static [Fam],
}

impl Def {
    /// Whether it belongs to the technical hatches.
    pub fn technical(&self) -> bool {
        self.id.starts_with("t_")
    }
}

const Z: P = (0.0, 0.0);
const N: P = (0.0, 1.0);
/// From one line to the next in a lattice of equal triangles; it looks the same every 60°.
const HEX: P = (1.5, 0.866_025_403_784_438_6);
const THIN: f64 = 0.18;
const FLAT: &[Fam] = &[(0.0, Z, N, &[])];
const UP: &[Fam] = &[(45.0, Z, N, &[])];
const DOWN: &[Fam] = &[(135.0, Z, N, &[])];
const STAND: &[Fam] = &[(90.0, Z, N, &[])];
const GRID: &[Fam] = &[(0.0, Z, N, &[]), (90.0, Z, N, &[])];
const DIAG: &[Fam] = &[(45.0, Z, N, &[]), (135.0, Z, N, &[])];
const DOTS: &[Fam] = &[(0.0, Z, (0.5, 0.5), &[0.0, -1.0])];
const DOT_GRID: &[Fam] = &[(0.0, Z, N, &[0.0, -1.0])];

const fn def(id: &'static str, de: &'static str, en: &'static str, visio: u8, spacing: f64, weight: f64, lines: &'static [Fam]) -> Def {
    Def { id, de, en, visio, spacing, weight, lines }
}

/// All patterns: first Visio's 23, then technical ones.
pub const DEFS: &[Def] = &[
    def("diag_up", "Schräg steigend", "Diagonal up", 2, 2.5, THIN, UP),
    def("diag_down", "Schräg fallend", "Diagonal down", 5, 2.5, THIN, DOWN),
    def("horizontal", "Waagerecht", "Horizontal", 6, 2.5, THIN, FLAT),
    def("vertical", "Senkrecht", "Vertical", 7, 2.5, THIN, STAND),
    def("cross", "Gitter", "Grid", 3, 2.5, THIN, GRID),
    def("diag_cross", "Schräges Gitter", "Diagonal grid", 4, 2.5, THIN, DIAG),
    def("diag_up_narrow", "Schräg steigend, eng", "Diagonal up, narrow", 16, 1.25, THIN, UP),
    def("diag_down_narrow", "Schräg fallend, eng", "Diagonal down, narrow", 15, 1.25, THIN, DOWN),
    def("horizontal_narrow", "Waagerecht, eng", "Horizontal, narrow", 13, 1.25, THIN, FLAT),
    def("vertical_narrow", "Senkrecht, eng", "Vertical, narrow", 14, 1.25, THIN, STAND),
    def("cross_narrow", "Gitter, eng", "Grid, narrow", 23, 1.25, THIN, GRID),
    def("diag_cross_narrow", "Schräges Gitter, eng", "Diagonal grid, narrow", 24, 1.25, THIN, DIAG),
    def("diag_up_bold", "Schräg steigend, fett", "Diagonal up, bold", 22, 1.25, 0.5, UP),
    def("diag_down_bold", "Schräg fallend, fett", "Diagonal down, bold", 21, 1.25, 0.5, DOWN),
    def("horizontal_bold", "Waagerecht, fett", "Horizontal, bold", 19, 1.25, 0.5, FLAT),
    def("vertical_bold", "Senkrecht, fett", "Vertical, bold", 20, 1.25, 0.5, STAND),
    def("dots_1", "Punkte, sehr weit", "Dots, very wide", 8, 3.0, 0.35, DOTS),
    def("dots_2", "Punkte, weit", "Dots, wide", 9, 2.2, 0.35, DOTS),
    def("dots_3", "Punkte, mittel", "Dots, medium", 10, 1.6, 0.35, DOTS),
    def("dots_4", "Punkte, dicht", "Dots, dense", 11, 1.2, 0.35, DOTS),
    def("dots_5", "Punkte, sehr dicht", "Dots, very dense", 12, 0.9, 0.35, DOTS),
    def("dots_grid", "Punktraster", "Dot grid", 17, 1.25, 0.35, DOT_GRID),
    def("dots_big", "Punktraster, fett", "Dot grid, bold", 18, 1.6, 0.8, DOT_GRID),
    def("t_steel", "Stahl", "Steel", 2, 4.0, THIN, &[(45.0, Z, N, &[]), (45.0, (0.35, 0.0), N, &[])]),
    def("t_aluminium", "Leichtmetall", "Light metal", 4, 2.5, THIN, &[(45.0, Z, N, &[]), (135.0, Z, (1.0, 2.0), &[1.0, -1.0])]),
    def("t_masonry", "Mauerwerk", "Masonry", 2, 3.0, THIN, UP),
    def(
        "t_brick",
        "Ziegelverband",
        "Brick bond",
        3,
        2.5,
        THIN,
        &[(0.0, Z, N, &[]), (90.0, Z, (0.0, 2.0), &[1.0, -1.0]), (90.0, (1.0, 0.0), (0.0, 2.0), &[-1.0, 1.0])],
    ),
    def(
        "t_concrete",
        "Beton",
        "Concrete",
        10,
        5.0,
        0.2,
        &[
            (50.0, Z, (1.6, 1.0), &[0.35, -2.6]),
            (355.0, (0.6, 0.3), (1.1, 1.2), &[0.3, -2.1]),
            (100.0, (0.5, 0.2), (1.4, 1.3), &[0.28, -2.2]),
            (0.0, (0.28, 0.08), (0.84, 0.68), &[0.0, -1.6]),
        ],
    ),
    def("t_reinforced", "Stahlbeton", "Reinforced concrete", 2, 4.0, THIN, &[(45.0, Z, N, &[]), (45.0, (0.7, 0.0), N, &[1.0, -0.5])]),
    def(
        "t_earth",
        "Erdreich",
        "Earth",
        3,
        5.0,
        THIN,
        &[
            (0.0, Z, (1.0, 1.0), &[1.0, -1.0]),
            (0.0, (0.0, 0.375), (1.0, 1.0), &[1.0, -1.0]),
            (0.0, (0.0, 0.75), (1.0, 1.0), &[1.0, -1.0]),
            (90.0, (0.125, 0.875), (1.0, 1.0), &[1.0, -1.0]),
            (90.0, (0.5, 0.875), (1.0, 1.0), &[1.0, -1.0]),
            (90.0, (0.875, 0.875), (1.0, 1.0), &[1.0, -1.0]),
        ],
    ),
    def(
        "t_sand",
        "Sand",
        "Sand",
        11,
        2.0,
        0.25,
        &[
            (37.5, Z, (1.12, 0.91), &[0.0, -2.2, 0.0, -1.4]),
            (7.5, Z, (1.57, 0.72), &[0.0, -1.9, 0.0, -3.1]),
            (-32.5, Z, (0.91, 1.31), &[0.0, -2.7, 0.0, -1.1]),
        ],
    ),
    def(
        "t_gravel",
        "Kies",
        "Gravel",
        9,
        3.0,
        0.2,
        &[
            (120.0, (0.6, 0.0), HEX, &[0.6, -2.4]),
            (180.0, (0.3, 0.519615242), HEX, &[0.6, -2.4]),
            (240.0, (-0.3, 0.519615242), HEX, &[0.6, -2.4]),
            (300.0, (-0.6, 0.0), HEX, &[0.6, -2.4]),
            (0.0, (-0.3, -0.519615242), HEX, &[0.6, -2.4]),
            (60.0, (0.3, -0.519615242), HEX, &[0.6, -2.4]),
            (120.0, (1.3, 0.0), HEX, &[0.3, -2.7]),
            (180.0, (1.15, 0.259807621), HEX, &[0.3, -2.7]),
            (240.0, (0.85, 0.259807621), HEX, &[0.3, -2.7]),
            (300.0, (0.7, 0.0), HEX, &[0.3, -2.7]),
            (0.0, (0.85, -0.259807621), HEX, &[0.3, -2.7]),
            (60.0, (1.15, -0.259807621), HEX, &[0.3, -2.7]),
        ],
    ),
    def(
        "t_soft",
        "Dämmung, weich",
        "Insulation, soft",
        4,
        4.0,
        THIN,
        &[(60.0, Z, (0.5, -0.866_025_403_784_438_6), &[1.0, -1.0]), (120.0, (1.0, 0.0), (-0.5, -0.866_025_403_784_438_6), &[1.0, -1.0])],
    ),
    def(
        "t_hard",
        "Dämmung, hart",
        "Insulation, rigid",
        4,
        5.0,
        THIN,
        &[(0.0, Z, HEX, &[1.0, -2.0]), (120.0, Z, HEX, &[1.0, -2.0]), (60.0, (1.0, 0.0), HEX, &[1.0, -2.0])],
    ),
    def("t_wood", "Holz", "Wood", 13, 1.5, THIN, &[(0.0, Z, (3.7, 1.0), &[7.0, -0.6, 2.2, -0.6]), (0.0, (2.0, 0.5), (5.3, 2.0), &[3.0, -7.4])]),
    def("t_glass", "Glas", "Glass", 2, 4.0, THIN, &[(45.0, Z, (1.25, 1.0), &[1.2, -1.3]), (45.0, (0.3, 0.0), (1.25, 1.0), &[0.6, -1.9])]),
    def(
        "t_grass",
        "Rasen",
        "Grass",
        8,
        6.0,
        THIN,
        &[
            (90.0, Z, (std::f64::consts::FRAC_1_SQRT_2, std::f64::consts::FRAC_1_SQRT_2), &[0.25, -1.164_213_562_373_095]),
            (60.0, Z, (0.258_819_045_102_520_8, 0.965_925_826_289_068_3), &[0.2, -100.0]),
            (45.0, Z, N, &[0.22, -0.78]),
            (135.0, Z, N, &[0.22, -0.78]),
        ],
    ),
    def("t_water", "Wasser", "Water", 13, 2.0, THIN, &[(0.0, Z, (1.7, 1.0), &[2.4, -1.0])]),
];

pub fn def_of(id: &str) -> Option<&'static Def> {
    DEFS.iter().find(|d| d.id == id)
}

/// A piece of a pattern, in the shape's box from its centre (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Line(P, P),
    Dot(P),
}

/// `v` as an angle of a line without direction, 0 up to 180.
fn half(v: f64) -> f64 {
    let a = v.rem_euclid(180.0);
    if a > 179.99 { 0.0 } else { a }
}

fn same(a: f64, b: f64) -> bool {
    let d = half(a - b);
    d < 0.01 || d > 179.98
}

impl Pattern {
    /// Pattern `id` in black with its usual spacing.
    pub fn new(id: &str) -> Pattern {
        Pattern {
            kind: id.to_string(),
            color: [0, 0, 0],
            spacing: def_of(id).map_or(2.5, |d| d.spacing),
            angle: 0.0,
            lines: Vec::new(),
            name: String::new(),
        }
    }

    /// Bring values into safe ranges (they may come from a file); whether it can be drawn.
    pub fn sanitize(&mut self) -> bool {
        self.spacing = if self.spacing.is_finite() { self.spacing.clamp(0.1, 1000.0) } else { 2.5 };
        self.angle = if self.angle.is_finite() { self.angle.rem_euclid(360.0) } else { 0.0 };
        self.name = self.name.chars().filter(|c| !c.is_control()).take(60).collect();
        if self.kind != CUSTOM {
            self.lines.clear();
            return def_of(&self.kind).is_some();
        }
        self.lines.truncate(64);
        self.lines.retain_mut(|l| {
            l.dashes.truncate(32);
            let all = [l.angle, l.origin.0, l.origin.1, l.delta.0, l.delta.1];
            all.iter().chain(&l.dashes).all(|v| v.is_finite() && v.abs() < 1e6) && l.delta.1.abs() > 1e-3
        });
        !self.lines.is_empty()
    }

    /// Width of the lines (size of the dots), mm.
    pub fn weight(&self) -> f64 {
        def_of(&self.kind).map_or(THIN, |d| d.weight)
    }

    /// Its name to show.
    pub fn title(&self, english: bool) -> String {
        match def_of(&self.kind) {
            Some(d) => if english { d.en } else { d.de }.to_string(),
            None if self.name.is_empty() => if english { "From a file" } else { "Aus einer Datei" }.to_string(),
            None => self.name.clone(),
        }
    }

    /// The families of lines (lengths in units of the spacing).
    pub fn families(&self) -> Vec<Family> {
        match def_of(&self.kind) {
            Some(d) => d
                .lines
                .iter()
                .map(|(angle, origin, delta, dashes)| Family { angle: *angle, origin: *origin, delta: *delta, dashes: dashes.to_vec() })
                .collect(),
            None => self.lines.clone(),
        }
    }

    /// About how much of the area it covers, 0–1: for drawing it as a tint when it is too fine.
    pub fn cover(&self) -> f64 {
        let w = self.weight() / self.spacing.max(0.01);
        let one = |l: &Family| {
            let across = l.delta.1.abs().max(0.01);
            if l.dashes.is_empty() {
                return w / across;
            }
            let all: f64 = l.dashes.iter().map(|d| d.abs()).sum::<f64>().max(1e-6);
            let drawn: f64 = l.dashes.iter().map(|d| if *d == 0.0 { w } else { d.max(0.0) }).sum();
            w / across * (drawn / all).min(1.0)
        };
        self.families().iter().map(one).sum::<f64>().clamp(0.04, 0.9)
    }

    /// The pieces of the pattern inside `rings` (outline and holes, in the shape's box from its
    /// centre; covered an odd number of times counts), as far as they reach into `view` (left,
    /// bottom, right, top). `None` if there would be more than `max`.
    pub fn pieces(&self, rings: &[Vec<P>], view: Option<[f64; 4]>, max: usize) -> Option<Vec<Piece>> {
        let mut out = Vec::new();
        let mut work = 0usize;
        for f in self.families() {
            let (s, c) = (f.angle + self.angle).to_radians().sin_cos();
            // Along and across the lines.
            let turn = |p: P| (p.0 * c + p.1 * s, p.1 * c - p.0 * s);
            let back = |u: f64, v: f64| (u * c - v * s, u * s + v * c);
            let (sa, ca) = self.angle.to_radians().sin_cos();
            let o = (f.origin.0 * self.spacing, f.origin.1 * self.spacing);
            let o = turn((o.0 * ca - o.1 * sa, o.0 * sa + o.1 * ca));
            let (du, dv) = (f.delta.0 * self.spacing, f.delta.1 * self.spacing);
            if dv.abs() < 1e-6 {
                continue;
            }
            let mut edges: Vec<(P, P)> = Vec::new();
            for r in rings {
                for i in 0..r.len() {
                    edges.push((turn(r[i]), turn(r[(i + 1) % r.len()])));
                }
            }
            let (mut lo, mut hi) = edges.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, e| (a.0.min(e.0.1), a.1.max(e.0.1)));
            let (mut ulo, mut uhi) = (f64::NEG_INFINITY, f64::INFINITY);
            if let Some([x0, y0, x1, y1]) = view {
                let q = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(turn);
                lo = lo.max(q.iter().map(|p| p.1).fold(f64::INFINITY, f64::min));
                hi = hi.min(q.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max));
                ulo = q.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
                uhi = q.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            }
            if !(lo.is_finite() && hi.is_finite()) || hi < lo {
                continue;
            }
            let (a, b) = ((lo - o.1) / dv, (hi - o.1) / dv);
            let (k0, k1) = (a.min(b).ceil(), a.max(b).floor());
            if k1 - k0 > max as f64 {
                return None;
            }
            let period: f64 = f.dashes.iter().map(|d| d.abs()).sum::<f64>() * self.spacing;
            let mut cuts: Vec<f64> = Vec::new();
            let mut k = k0;
            while k <= k1 {
                let v = o.1 + k * dv;
                let start = o.0 + k * du;
                k += 1.0;
                cuts.clear();
                for (p, q) in &edges {
                    // Half open, so a corner on the line counts once.
                    if (p.1 <= v) != (q.1 <= v) {
                        cuts.push(p.0 + (q.0 - p.0) * (v - p.1) / (q.1 - p.1));
                    }
                }
                cuts.sort_by(f64::total_cmp);
                for w in cuts.chunks_exact(2) {
                    let (u0, u1) = (w[0].max(ulo), w[1].min(uhi));
                    if u1 <= u0 {
                        continue;
                    }
                    if f.dashes.is_empty() || period < 1e-6 {
                        out.push(Piece::Line(back(u0, v), back(u1, v)));
                    } else {
                        let n = ((u0 - start) / period).floor();
                        let mut at = start + n * period;
                        work += ((u1 - at) / period) as usize * f.dashes.len();
                        if work > max * 4 {
                            return None;
                        }
                        while at < u1 {
                            for d in &f.dashes {
                                let end = at + d.abs() * self.spacing;
                                if *d == 0.0 {
                                    if at >= u0 && at <= u1 {
                                        out.push(Piece::Dot(back(at, v)));
                                    }
                                } else if *d > 0.0 && end > u0 && at < u1 {
                                    out.push(Piece::Line(back(at.max(u0), v), back(end.min(u1), v)));
                                }
                                at = end;
                            }
                        }
                    }
                    if out.len() > max {
                        return None;
                    }
                }
            }
        }
        Some(out)
    }

    /// The angles of plain lines without gaps, all the same distance apart; `None` for others.
    fn plain(&self) -> Option<(Vec<f64>, f64)> {
        let f = self.families();
        let d = f.first()?.delta.1.abs();
        // Two families are a grid only at right angles; others go on as they are.
        if f.len() > 2
            || (f.len() == 2 && !same(f[0].angle - f[1].angle, 90.0))
            || f.iter().any(|l| !l.dashes.is_empty() || (l.delta.1.abs() - d).abs() > d * 0.01)
        {
            return None;
        }
        Some((f.iter().map(|l| half(l.angle + self.angle)).collect(), d * self.spacing))
    }

    /// The number of Visio's pattern (2–24) nearest to it.
    pub fn visio(&self) -> u8 {
        let own = def_of(&self.kind);
        let Some((a, d)) = self.plain() else {
            if let Some(d) = own {
                return d.visio;
            }
            // Lines of another program: like its first ones.
            let first = self.lines.first().cloned().map(|l| Family { origin: Z, delta: (0.0, l.delta.1), dashes: Vec::new(), ..l });
            return first.map_or(2, |l| Pattern { lines: vec![l], ..self.clone() }.visio());
        };
        let (narrow, bold) = (d < 1.9, self.weight() > 0.35);
        let near = |x: f64| {
            [0.0, 45.0, 90.0, 135.0]
                .into_iter()
                .min_by(|p, q| half(x - p).min(180.0 - half(x - p)).total_cmp(&half(x - q).min(180.0 - half(x - q))))
                .unwrap_or(0.0) as i64
        };
        match a.as_slice() {
            [x] => match (near(*x), bold, narrow) {
                (0, true, _) => 19,
                (90, true, _) => 20,
                (135, true, _) => 21,
                (_, true, _) => 22,
                (0, _, true) => 13,
                (90, _, true) => 14,
                (135, _, true) => 15,
                (_, _, true) => 16,
                (0, ..) => 6,
                (90, ..) => 7,
                (135, ..) => 5,
                _ => 2,
            },
            [x, ..] => match (near(*x) % 90, narrow) {
                (0, false) => 3,
                (0, true) => 23,
                (_, false) => 4,
                (_, true) => 24,
            },
            [] => 2,
        }
    }

    /// Visio's pattern `n` (2–24).
    pub fn from_visio(n: i64, color: Rgb) -> Option<Pattern> {
        DEFS.iter().find(|d| !d.technical() && i64::from(d.visio) == n).map(|d| Pattern { color, ..Pattern::new(d.id) })
    }

    /// All but the colour in one text, to find it again in a file of another program.
    pub fn code(&self) -> String {
        let f = |v: f64| format!("{}", (v * 1e4).round() / 1e4);
        format!("{}/{}/{}", self.kind, f(self.spacing), f(self.angle))
    }

    /// Read [`Self::code`] (patterns with lines of their own are not in it).
    pub fn from_code(text: &str, color: Rgb) -> Option<Pattern> {
        let mut t = text.split('/');
        let mut p = Pattern { color, ..Pattern::new(t.next()?) };
        p.spacing = t.next()?.parse().ok()?;
        p.angle = t.next()?.parse().ok()?;
        (p.kind != CUSTOM && p.sanitize()).then_some(p)
    }

    /// The pattern with the families `lines` (lengths in mm, already turned): plain lines and grids
    /// become the ones to choose, others keep their lines.
    pub fn from_lines(name: &str, mut lines: Vec<Family>, color: Rgb) -> Option<Pattern> {
        let unit = lines.first()?.delta.1.abs();
        if !unit.is_finite() || unit < 1e-6 {
            return None;
        }
        for l in &mut lines {
            for v in [&mut l.origin.0, &mut l.origin.1, &mut l.delta.0, &mut l.delta.1].into_iter().chain(l.dashes.iter_mut()) {
                *v /= unit;
            }
        }
        let unit = (unit * 1e6).round() / 1e6;
        let mut p = Pattern { kind: CUSTOM.into(), color, spacing: unit, angle: 0.0, lines, name: name.to_string() };
        if let Some((a, _)) = p.plain() {
            let known = match a.as_slice() {
                [x] => [("horizontal", 0.0), ("diag_up", 45.0), ("vertical", 90.0), ("diag_down", 135.0)]
                    .into_iter()
                    .find(|k| same(*x, k.1))
                    .map_or(Some(("horizontal", *x)), |k| Some((k.0, 0.0))),
                [x, y] if same(x - y, 90.0) => Some(if same(*x, 0.0) || same(*x, 90.0) {
                    ("cross", 0.0)
                } else if same(*x, 45.0) || same(*x, 135.0) {
                    ("diag_cross", 0.0)
                } else {
                    ("cross", x.min(*y))
                }),
                _ => None,
            };
            if let Some((kind, angle)) = known {
                p = Pattern { spacing: unit, angle, color, ..Pattern::new(kind) };
            }
        }
        p.sanitize().then_some(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(a: f64) -> Vec<P> {
        vec![(-a, -a), (a, -a), (a, a), (-a, a)]
    }

    #[test]
    fn every_pattern_stays_inside_and_draws_something() {
        assert_eq!(DEFS.iter().filter(|d| !d.technical()).map(|d| d.visio).collect::<std::collections::BTreeSet<_>>(), (2..=24).collect());
        for d in DEFS {
            for angle in [0.0, 30.0] {
                let p = Pattern { angle, ..Pattern::new(d.id) };
                // A frame: a square with a hole.
                let v = p.pieces(&[square(20.0), square(8.0)], None, 100_000).unwrap();
                assert!(v.len() > 5, "{}: {}", d.id, v.len());
                let ok = |q: P| {
                    let m = q.0.abs().max(q.1.abs());
                    (8.0 - 1e-6..=20.0 + 1e-6).contains(&m)
                };
                for x in v {
                    match x {
                        Piece::Dot(q) => assert!(ok(q), "{} {q:?}", d.id),
                        Piece::Line(a, b) => assert!(ok(a) && ok(b) && ok(((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0)), "{} {a:?} {b:?}", d.id),
                    }
                }
            }
        }
    }

    #[test]
    fn lines_lie_the_spacing_apart_and_the_view_cuts() {
        let p = Pattern { spacing: 4.0, ..Pattern::new("horizontal") };
        let v = p.pieces(&[square(10.0)], None, 100).unwrap();
        assert_eq!(v.len(), 5, "-8, -4, 0, 4, 8");
        assert_eq!(
            p.pieces(&[square(10.0)], Some([0.0, -5.0, 3.0, 5.0]), 100).unwrap(),
            vec![Piece::Line((0.0, -4.0), (3.0, -4.0)), Piece::Line((0.0, 0.0), (3.0, 0.0)), Piece::Line((0.0, 4.0), (3.0, 4.0))]
        );
        assert!(p.pieces(&[square(10_000.0)], None, 100).is_none(), "too many");
        let dots = Pattern { spacing: 5.0, ..Pattern::new("dots_grid") };
        assert_eq!(dots.pieces(&[square(6.0)], None, 100).unwrap().len(), 9);
    }

    #[test]
    fn numbers_codes_and_lines_of_other_programs() {
        for d in DEFS.iter().filter(|d| !d.technical()) {
            let p = Pattern::from_visio(i64::from(d.visio), [1, 2, 3]).unwrap();
            assert_eq!((p.kind.as_str(), p.visio()), (d.id, d.visio));
        }
        let turned = Pattern { angle: 45.0, ..Pattern::new("horizontal") };
        assert_eq!(turned.visio(), 2);
        assert_eq!((Pattern::new("t_steel").visio(), Pattern::new("t_concrete").visio()), (2, 10));
        assert_eq!(Pattern { angle: 45.0, ..Pattern::new("cross") }.visio(), 4);
        let p = Pattern { spacing: 3.25, angle: 12.5, color: [9, 9, 9], ..Pattern::new("t_concrete") };
        assert_eq!(Pattern::from_code(&p.code(), [9, 9, 9]), Some(p));
        assert!(
            Pattern::from_code("nix/1/2", [0; 3]).is_none()
                && Pattern::from_code("custom/1/2", [0; 3]).is_none()
                && Pattern::from_code("", [0; 3]).is_none()
        );
        let l = |angle: f64, d: f64, dashes: Vec<f64>| Family { angle, delta: (0.0, d), dashes, ..Family::default() };
        let x = Pattern::from_lines("ANSI31", vec![l(45.0, 3.175, vec![])], [0; 3]).unwrap();
        assert_eq!((x.kind.as_str(), x.spacing), ("diag_up", 3.175));
        let x = Pattern::from_lines("X", vec![l(20.0, 2.0, vec![])], [0; 3]).unwrap();
        assert_eq!((x.kind.as_str(), x.angle), ("horizontal", 20.0));
        let x = Pattern::from_lines("ANSI37", vec![l(45.0, 3.0, vec![]), l(135.0, 3.0, vec![])], [0; 3]).unwrap();
        assert_eq!(x.kind, "diag_cross");
        let x = Pattern::from_lines("DASH", vec![l(0.0, 2.0, vec![4.0, -2.0])], [0; 3]).unwrap();
        assert_eq!((x.kind.as_str(), x.lines[0].dashes.clone(), x.title(false)), (CUSTOM, vec![2.0, -1.0], "DASH".to_string()));
        assert!(Pattern::from_lines("", vec![l(0.0, 0.0, vec![])], [0; 3]).is_none());
        let mut bad = Pattern { spacing: f64::NAN, angle: f64::INFINITY, ..Pattern::new("cross") };
        assert!(bad.sanitize() && bad.spacing == 2.5 && bad.angle == 0.0);
    }
}
