//! Pages as pictures, for printing under Windows: the page's egui shapes are turned into
//! triangles (as for the screen) and these are filled here on the processor, row band by row band,
//! onto white. Text comes from egui's font atlas, pictures from their files.

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, Mesh, Primitive};
use egui::{Color32, Pos2, Rect, Shape as EShape, TextureId};

use crate::output::ColorMode;

/// A texture: premultiplied RGBA, 0..1.
pub struct Tex {
    w: usize,
    h: usize,
    px: Vec<[f32; 4]>,
}

impl Tex {
    pub fn new(img: &egui::ColorImage) -> Tex {
        let [w, h] = img.size;
        let px = img.pixels.iter().map(|c| c.to_array().map(|v| f32::from(v) / 255.0)).collect();
        Tex { w, h, px }
    }

    /// Bilinear sample at texture coordinates `u`, `v` (0..1).
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        if self.w == 0 || self.h == 0 || self.px.len() < self.w * self.h {
            return [1.0; 4];
        }
        let x = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let at = |x: usize, y: usize| self.px[y * self.w + x];
        let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
        let mut out = [0.0; 4];
        for k in 0..4 {
            let top = a[k] + (b[k] - a[k]) * fx;
            let bottom = c[k] + (d[k] - c[k]) * fx;
            out[k] = top + (bottom - top) * fy;
        }
        out
    }
}

/// A page ready to be filled: its meshes (in picture pixels) and their textures.
pub struct Scene {
    meshes: Vec<(Mesh, Rect, Rect)>,
    textures: HashMap<TextureId, Tex>,
    pub width: usize,
    pub height: usize,
}

impl Scene {
    /// From tessellated shapes in picture pixels (`w` × `h`); `turn` turns the page a quarter to
    /// the right (the picture is then `h` × `w`). `texture` gives the pixels of a texture.
    pub fn new(prims: Vec<ClippedPrimitive>, (w, h): (usize, usize), turn: bool, texture: &mut dyn FnMut(TextureId) -> Option<Tex>) -> Scene {
        let mut meshes = Vec::new();
        let mut textures = HashMap::new();
        for p in prims {
            let Primitive::Mesh(mut m) = p.primitive else { continue };
            let mut clip = p.clip_rect;
            if turn {
                let t = |q: Pos2| Pos2::new(h as f32 - q.y, q.x);
                for v in &mut m.vertices {
                    v.pos = t(v.pos);
                }
                if clip.is_finite() {
                    clip = Rect::from_two_pos(t(clip.min), t(clip.max));
                }
            }
            if m.vertices.is_empty() || m.indices.is_empty() {
                continue;
            }
            let mut lo = Pos2::new(f32::INFINITY, f32::INFINITY);
            let mut hi = Pos2::new(f32::NEG_INFINITY, f32::NEG_INFINITY);
            for v in &m.vertices {
                lo = lo.min(v.pos);
                hi = hi.max(v.pos);
            }
            if !(lo.x <= hi.x && lo.y <= hi.y) {
                continue;
            }
            if !textures.contains_key(&m.texture_id)
                && let Some(t) = texture(m.texture_id)
            {
                textures.insert(m.texture_id, t);
            }
            meshes.push((m, Rect::from_min_max(lo, hi), clip));
        }
        let (width, height) = if turn { (h, w) } else { (w, h) };
        Scene { meshes, textures, width, height }
    }

    /// Rows `y0..y1` as B, G, R bytes, each row padded to a multiple of 4 bytes.
    pub fn band(&self, y0: usize, y1: usize) -> Vec<u8> {
        let w = self.width;
        let rows = y1.saturating_sub(y0);
        let mut buf = vec![[1.0f32; 3]; w * rows];
        let band = Rect::from_min_max(Pos2::new(0.0, y0 as f32), Pos2::new(w as f32, y1 as f32));
        for (m, bounds, clip) in &self.meshes {
            let area = bounds.intersect(band).intersect(if clip.is_finite() { *clip } else { Rect::EVERYTHING });
            if !(area.min.x < area.max.x && area.min.y < area.max.y) {
                continue;
            }
            let tex = self.textures.get(&m.texture_id);
            for t in m.indices.chunks_exact(3) {
                let v = |i: u32| m.vertices.get(i as usize);
                let (Some(a), Some(b), Some(c)) = (v(t[0]), v(t[1]), v(t[2])) else { continue };
                fill_triangle(&mut buf, w, y0, y1, area, [a, b, c], tex);
            }
        }
        let stride = (w * 3 + 3) / 4 * 4;
        let mut out = vec![255u8; stride * rows];
        for (r, row) in buf.chunks_exact(w.max(1)).enumerate().take(rows) {
            for (x, px) in row.iter().enumerate() {
                let o = r * stride + x * 3;
                let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                out[o] = b(px[2]);
                out[o + 1] = b(px[1]);
                out[o + 2] = b(px[0]);
            }
        }
        out
    }
}

fn premul(c: Color32) -> [f32; 4] {
    c.to_array().map(|v| f32::from(v) / 255.0)
}

/// Fill one triangle into the band (rows `y0..y1` of a picture `w` wide), within `area`.
fn fill_triangle(buf: &mut [[f32; 3]], w: usize, y0: usize, y1: usize, area: Rect, v: [&egui::epaint::Vertex; 3], tex: Option<&Tex>) {
    let [a, b, c] = v;
    let (pa, pb, pc) = (a.pos, b.pos, c.pos);
    let area2 = (pb.x - pa.x) * (pc.y - pa.y) - (pb.y - pa.y) * (pc.x - pa.x);
    if !area2.is_finite() || area2.abs() < 1e-9 {
        return;
    }
    let x_lo = pa.x.min(pb.x).min(pc.x).max(area.min.x).floor().max(0.0) as usize;
    let x_hi = (pa.x.max(pb.x).max(pc.x).min(area.max.x).ceil().max(0.0) as usize).min(w);
    let y_lo = (pa.y.min(pb.y).min(pc.y).max(area.min.y).floor().max(y0 as f32) as usize).max(y0);
    let y_hi = (pa.y.max(pb.y).max(pc.y).min(area.max.y).ceil().max(0.0) as usize).min(y1);
    if x_lo >= x_hi || y_lo >= y_hi {
        return;
    }
    let inv = 1.0 / area2;
    let (ca, cb, cc) = (premul(a.color), premul(b.color), premul(c.color));
    let flat_uv = a.uv == b.uv && b.uv == c.uv;
    let flat_tex = match (flat_uv, tex) {
        (true, Some(t)) => Some(t.sample(a.uv.x, a.uv.y)),
        (true, None) => Some([1.0; 4]),
        _ => None,
    };
    // Edge functions; a pixel is filled when its centre lies inside (edges shared by two triangles
    // go to one of them only).
    let edge = |p: Pos2, q: Pos2, x: f32, y: f32| (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x);
    let owns = |p: Pos2, q: Pos2| {
        let (dx, dy) = ((q.x - p.x) * area2.signum(), (q.y - p.y) * area2.signum());
        dy < 0.0 || (dy == 0.0 && dx > 0.0)
    };
    let (o0, o1, o2) = (owns(pb, pc), owns(pc, pa), owns(pa, pb));
    for y in y_lo..y_hi {
        let py = y as f32 + 0.5;
        let row = (y - y0) * w;
        for x in x_lo..x_hi {
            let px = x as f32 + 0.5;
            let (e0, e1, e2) = (edge(pb, pc, px, py) * inv, edge(pc, pa, px, py) * inv, edge(pa, pb, px, py) * inv);
            let inside = |e: f32, own: bool| e > 0.0 || (e == 0.0 && own);
            if !(inside(e0, o0) && inside(e1, o1) && inside(e2, o2)) {
                continue;
            }
            let mut col = [0.0f32; 4];
            for k in 0..4 {
                col[k] = ca[k] * e0 + cb[k] * e1 + cc[k] * e2;
            }
            let t = match flat_tex {
                Some(t) => t,
                None => match tex {
                    Some(t) => t.sample(a.uv.x * e0 + b.uv.x * e1 + c.uv.x * e2, a.uv.y * e0 + b.uv.y * e1 + c.uv.y * e2),
                    None => [1.0; 4],
                },
            };
            let alpha = (col[3] * t[3]).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let Some(d) = buf.get_mut(row + x) else { continue };
            for k in 0..3 {
                d[k] = col[k] * t[k] + d[k] * (1.0 - alpha);
            }
        }
    }
}

/// The colours of painted shapes for the colour mode, as in the PDF (pictures keep theirs).
pub fn map_shapes(shapes: &mut [EShape], mode: ColorMode) {
    if mode == ColorMode::Color {
        return;
    }
    for s in shapes {
        map_shape(s, mode);
    }
}

fn mapped(c: Color32, mode: ColorMode, fill: bool) -> Color32 {
    let (rgb, a) = crate::output::map_color(c, mode, fill);
    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], (a * 255.0).round().clamp(0.0, 255.0) as u8)
}

fn map_shape(s: &mut EShape, mode: ColorMode) {
    match s {
        EShape::Vec(v) => {
            for x in v {
                map_shape(x, mode);
            }
        }
        EShape::LineSegment { stroke, .. } => stroke.color = mapped(stroke.color, mode, false),
        EShape::Path(p) => {
            p.fill = mapped(p.fill, mode, true);
            if let egui::epaint::ColorMode::Solid(c) = &mut p.stroke.color {
                *c = mapped(*c, mode, false);
            }
        }
        EShape::Circle(c) => {
            c.fill = mapped(c.fill, mode, true);
            c.stroke.color = mapped(c.stroke.color, mode, false);
        }
        EShape::Rect(r) => {
            r.fill = mapped(r.fill, mode, true);
            r.stroke.color = mapped(r.stroke.color, mode, false);
        }
        EShape::Text(t) => {
            let base = t.galley.job.sections.first().map(|s| s.format.color).unwrap_or(t.fallback_color);
            let color = t.override_text_color.unwrap_or(if base == Color32::PLACEHOLDER { t.fallback_color } else { base });
            t.override_text_color = Some(mapped(color, mode, false));
        }
        EShape::Mesh(m) if crate::pictures::of_texture(m.texture_id).is_none() => {
            let m = std::sync::Arc::make_mut(m);
            for v in &mut m.vertices {
                v.color = mapped(v.color, mode, true);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(x0: f32, y0: f32, x1: f32, y1: f32, c: Color32) -> ClippedPrimitive {
        let mut m = Mesh::default();
        m.add_colored_rect(Rect::from_min_max(Pos2::new(x0, y0), Pos2::new(x1, y1)), c);
        ClippedPrimitive { clip_rect: Rect::EVERYTHING, primitive: Primitive::Mesh(m) }
    }

    #[test]
    fn rectangles_fill_their_pixels() {
        let mut none = |_| None;
        let s = Scene::new(vec![quad(2.0, 1.0, 6.0, 3.0, Color32::from_rgb(255, 0, 0))], (8, 4), false, &mut none);
        let px = s.band(0, 4);
        let stride = 24;
        let at = |x: usize, y: usize| &px[y * stride + x * 3..y * stride + x * 3 + 3];
        assert_eq!(at(0, 0), [255, 255, 255]);
        assert_eq!(at(3, 2), [0, 0, 255], "B, G, R");
        assert_eq!(at(6, 2), [255, 255, 255]);
        // Bands give the same rows.
        assert_eq!(&s.band(2, 3)[..stride], &px[2 * stride..3 * stride]);
    }

    #[test]
    fn half_transparent_blends_and_shared_edges_once() {
        let mut none = |_| None;
        let c = Color32::from_rgba_unmultiplied(0, 0, 0, 128);
        let s = Scene::new(vec![quad(0.0, 0.0, 4.0, 4.0, c)], (4, 4), false, &mut none);
        let px = s.band(0, 4);
        // Every pixel half grey, also along the diagonal both triangles share.
        assert!(px.chunks_exact(3).all(|p| (120..=135).contains(&p[0])), "{px:?}");
    }

    #[test]
    fn turned_page() {
        let mut none = |_| None;
        // Wide picture 8 × 4, black square at the left; turned it is 4 × 8 with the square on top.
        let s = Scene::new(vec![quad(0.0, 0.0, 2.0, 4.0, Color32::BLACK)], (8, 4), true, &mut none);
        assert_eq!((s.width, s.height), (4, 8));
        let px = s.band(0, 8);
        let stride = 12;
        assert_eq!(px[0], 0);
        assert_eq!(px[7 * stride], 255);
    }

    #[test]
    fn grey_and_black_and_white() {
        let red = Color32::from_rgb(200, 0, 0);
        let mut v = vec![EShape::rect_filled(Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), 0.0, red)];
        map_shapes(&mut v, ColorMode::Gray);
        let EShape::Rect(r) = &v[0] else { panic!() };
        assert_eq!(r.fill.r(), r.fill.g());
        let mut v = vec![EShape::line_segment([Pos2::ZERO, Pos2::new(1.0, 1.0)], egui::Stroke::new(1.0, red))];
        map_shapes(&mut v, ColorMode::Mono);
        let EShape::LineSegment { stroke, .. } = &v[0] else { panic!() };
        assert_eq!(stroke.color, Color32::BLACK);
    }
}
