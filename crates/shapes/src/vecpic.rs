//! A picture made of lines and areas (1.22.2): a CAD drawing inserted as a fixed picture. It lies in
//! the picture store like any other ([`crate::media`], format `spv`) but stays sharp at any size and
//! goes to paper and PDF as lines.
//!
//! The file: "SPV1", the size in pixels to assume where only pixels will do, then packed: size in
//! mm and the pieces with their points (mm, from the lower left corner).

use std::io::{Read, Write};

use crate::shapes::P;
use crate::style::Rgb;

/// The first bytes of the format.
pub const MAGIC: &[u8; 4] = b"SPV1";
/// Longer side in pixels where a picture of pixels is needed.
pub const PIXELS: f64 = 4000.0;
/// Most points read (a broken or hostile file).
const MAX_POINTS: usize = 20_000_000;

/// One piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub color: Rgb,
    /// Opacity, 0–255.
    pub alpha: u8,
    /// Width of the line in mm; `None`: an area, three points a triangle.
    pub width: Option<f32>,
    pub pts: Vec<[f32; 2]>,
}

/// The picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VecPic {
    /// Size, mm.
    pub w: f64,
    pub h: f64,
    pub pieces: Vec<Piece>,
}

impl VecPic {
    /// Its size in pixels, for programs that only know those.
    pub fn px(&self) -> (u32, u32) {
        let k = PIXELS / self.w.max(self.h).max(1e-6);
        let f = |v: f64| ((v * k).round().clamp(1.0, PIXELS)) as u32;
        (f(self.w), f(self.h))
    }

    /// As a file for the picture store.
    pub fn write(&self) -> Vec<u8> {
        let mut raw = Vec::with_capacity(self.pieces.iter().map(|p| p.pts.len() * 8 + 12).sum::<usize>() + 32);
        raw.extend(self.w.to_le_bytes());
        raw.extend(self.h.to_le_bytes());
        raw.extend((self.pieces.len() as u32).to_le_bytes());
        for p in &self.pieces {
            raw.extend(p.color);
            raw.push(p.alpha);
            raw.extend(p.width.map_or(-1.0f32, |w| w.max(0.0)).to_le_bytes());
            raw.extend((p.pts.len() as u32).to_le_bytes());
            for q in &p.pts {
                raw.extend(q[0].to_le_bytes());
                raw.extend(q[1].to_le_bytes());
            }
        }
        let (w, h) = self.px();
        let mut out = MAGIC.to_vec();
        out.extend(w.to_le_bytes());
        out.extend(h.to_le_bytes());
        let mut z = flate2::write::ZlibEncoder::new(out, flate2::Compression::default());
        // Writing to memory does not fail.
        let _ = z.write_all(&raw);
        z.finish().unwrap_or_default()
    }

    /// Read a file made by [`VecPic::write`].
    pub fn read(bytes: &[u8]) -> Option<VecPic> {
        let packed = bytes.strip_prefix(MAGIC)?.get(8..)?;
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(packed).take(MAX_POINTS as u64 * 9).read_to_end(&mut raw).ok()?;
        let mut at = 0usize;
        let mut next = |n: usize| {
            let s = raw.get(at..at.checked_add(n)?)?;
            at += n;
            Some(s)
        };
        let f8 = |b: &[u8]| b.try_into().ok().map(f64::from_le_bytes);
        let f4 = |b: &[u8]| b.try_into().ok().map(f32::from_le_bytes);
        let n4 = |b: &[u8]| b.try_into().ok().map(u32::from_le_bytes);
        let (w, h) = (f8(next(8)?)?, f8(next(8)?)?);
        if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
            return None;
        }
        let count = n4(next(4)?)?;
        let (mut pieces, mut total) = (Vec::new(), 0usize);
        for _ in 0..count {
            let c = next(4)?;
            let (color, alpha) = ([*c.first()?, *c.get(1)?, *c.get(2)?], *c.get(3)?);
            let width = f4(next(4)?)?;
            let n = n4(next(4)?)? as usize;
            total = total.checked_add(n)?;
            if total > MAX_POINTS {
                return None;
            }
            let pts = next(n.checked_mul(8)?)?
                .chunks_exact(8)
                .filter_map(|b| Some([f4(b.get(..4)?)?, f4(b.get(4..)?)?]))
                .filter(|p| p[0].is_finite() && p[1].is_finite())
                .collect();
            pieces.push(Piece { color, alpha, width: (width >= 0.0).then_some(width.min(1000.0)), pts });
        }
        Some(VecPic { w, h, pieces })
    }

    /// The pieces inside the visible part `v` (left, bottom, right, top as parts of the whole, see
    /// [`crate::media::Picture::visible`]), cut off at its edges, with points as parts of that part.
    pub fn visible(&self, v: [f64; 4]) -> Vec<Piece> {
        let (x0, y0, x1, y1) = (v[0] * self.w, v[1] * self.h, v[2] * self.w, v[3] * self.h);
        let (sx, sy) = ((x1 - x0).max(1e-9), (y1 - y0).max(1e-9));
        let part = |p: P| [((p.0 - x0) / sx) as f32, ((p.1 - y0) / sy) as f32];
        let whole = v == [0.0, 0.0, 1.0, 1.0];
        let mut out = Vec::with_capacity(self.pieces.len());
        for p in &self.pieces {
            let pts: Vec<P> = p.pts.iter().map(|q| (f64::from(q[0]), f64::from(q[1]))).collect();
            let mut put = |pts: Vec<[f32; 2]>| out.push(Piece { pts, ..Piece { color: p.color, alpha: p.alpha, width: p.width, pts: Vec::new() } });
            let within = |q: &P| q.0 >= x0 && q.0 <= x1 && q.1 >= y0 && q.1 <= y1;
            if whole || pts.iter().all(within) {
                put(pts.into_iter().map(part).collect());
                continue;
            }
            if p.width.is_none() {
                let mut tris = Vec::new();
                for t in pts.chunks_exact(3) {
                    let c = clip_area(t, (x0, y0, x1, y1));
                    for w in c.windows(2).skip(1) {
                        if let (Some(a), [b, d]) = (c.first(), w) {
                            tris.extend([part(*a), part(*b), part(*d)]);
                        }
                    }
                }
                if !tris.is_empty() {
                    put(tris);
                }
                continue;
            }
            let mut run: Vec<[f32; 2]> = Vec::new();
            for w in pts.windows(2) {
                let [a, b] = w else { continue };
                match clip_line(*a, *b, (x0, y0, x1, y1)) {
                    Some((c, d)) => {
                        if run.last() != Some(&part(c)) {
                            if run.len() > 1 {
                                put(std::mem::take(&mut run));
                            }
                            run = vec![part(c)];
                        }
                        run.push(part(d));
                    }
                    None if run.len() > 1 => put(std::mem::take(&mut run)),
                    None => run.clear(),
                }
            }
            if run.len() > 1 {
                put(run);
            }
        }
        out
    }
}

/// The part of a line in a box (left, bottom, right, top).
fn clip_line(a: P, b: P, r: (f64, f64, f64, f64)) -> Option<(P, P)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.0 - r.0), (dx, r.2 - a.0), (-dy, a.1 - r.1), (dy, r.3 - a.1)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
        } else if p < 0.0 {
            t0 = t0.max(q / p);
        } else {
            t1 = t1.min(q / p);
        }
    }
    (t0 < t1).then(|| ((a.0 + dx * t0, a.1 + dy * t0), (a.0 + dx * t1, a.1 + dy * t1)))
}

/// The part of a convex area in a box.
fn clip_area(v: &[P], r: (f64, f64, f64, f64)) -> Vec<P> {
    let mut v = v.to_vec();
    // Each side as: how far a point is inside.
    let sides: [&dyn Fn(P) -> f64; 4] = [&|p| p.0 - r.0, &|p| r.2 - p.0, &|p| p.1 - r.1, &|p| r.3 - p.1];
    for d in sides {
        let mut o = Vec::with_capacity(v.len() + 2);
        for (i, a) in v.iter().enumerate() {
            let Some(b) = v.get((i + 1) % v.len()) else { continue };
            let (da, db) = (d(*a), d(*b));
            if da >= 0.0 {
                o.push(*a);
            }
            if (da >= 0.0) != (db >= 0.0) {
                let t = da / (da - db);
                o.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
            }
        }
        v = o;
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pic() -> VecPic {
        VecPic {
            w: 100.0,
            h: 50.0,
            pieces: vec![
                Piece { color: [255, 0, 0], alpha: 255, width: Some(0.25), pts: vec![[0.0, 25.0], [100.0, 25.0]] },
                Piece { color: [0, 0, 0], alpha: 128, width: None, pts: vec![[0.0, 0.0], [100.0, 0.0], [0.0, 50.0]] },
            ],
        }
    }

    #[test]
    fn written_and_read_again() {
        let p = pic();
        let b = p.write();
        assert_eq!(VecPic::read(&b), Some(p.clone()));
        assert_eq!(p.px(), (4000, 2000));
        assert_eq!((crate::media::sniff(&b), crate::media::dims(&b)), (Some("spv"), Some((4000, 2000))));
        let id = crate::media::put(b.clone()).expect("stored");
        assert!(crate::media::valid_id(&id) && crate::media::is_picture(&id));
        for cut in [3, 8, 20, b.len() - 4] {
            assert_eq!(VecPic::read(&b[..cut]), None);
        }
    }

    #[test]
    fn cropped_at_its_edges() {
        let v = pic().visible([0.25, 0.0, 0.75, 1.0]);
        assert_eq!(v[0].pts, [[0.0, 0.5], [1.0, 0.5]]);
        // The triangle becomes four corners, two triangles.
        assert_eq!(v[1].pts.len(), 6);
        assert!(v[1].pts.iter().all(|p| (-1e-6..=1.000_001).contains(&p[0])));
        assert_eq!(pic().visible([0.0, 0.6, 1.0, 1.0]).iter().filter(|p| p.width.is_some()).count(), 0);
    }
}
