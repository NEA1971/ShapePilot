//! Editing the selection: clipboard (the system's, so between windows too), duplicate, group and
//! ungroup, order, align and distribute, flip and turn.

use serde::{Deserialize, Serialize};

use crate::shapes::{self, Kind, Shape};
use crate::{ShapeApp, tr};

/// First line of shapes on the clipboard.
pub const CLIP_HEAD: &str = "ShapePilot-Shapes 1";
/// How far a paste over its own original or a duplicate moves, mm.
pub const PASTE_OFFSET: f64 = 5.0;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Clip {
    shapes: Vec<Shape>,
    /// The pictures the shapes show (id → file contents as base64), so they reach other windows.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    media: std::collections::BTreeMap<String, String>,
}

/// Clipboard work that needs the window (done in the next frame).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipAsk {
    Copy,
    Cut,
    Paste,
}

/// How to align.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
    Top,
    Middle,
    Bottom,
}

/// Shapes as clipboard text.
pub fn clip_text(shapes: &[Shape]) -> String {
    use base64::Engine;
    let media = crate::media::used(shapes.iter()).into_iter().filter_map(|id| crate::media::get(&id).map(|b| (id, base64::engine::general_purpose::STANDARD.encode(b.as_slice())))).collect();
    let json = serde_json::to_string(&Clip { shapes: shapes.to_vec(), media }).unwrap_or_default();
    format!("{CLIP_HEAD}\n{json}")
}

/// Shapes from clipboard text, if it holds some.
pub fn clip_shapes(text: &str) -> Option<Vec<Shape>> {
    let rest = text.strip_prefix(CLIP_HEAD)?;
    let mut c: Clip = serde_json::from_str(rest.trim_start()).ok()?;
    c.shapes.truncate(100_000);
    {
        use base64::Engine;
        for (id, b64) in c.media.iter().take(10_000) {
            if crate::media::get(id).is_none()
                && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b64)
            {
                crate::media::put(bytes);
            }
        }
    }
    for s in &mut c.shapes {
        s.sanitize();
    }
    Some(c.shapes)
}

fn union(b: Option<(f64, f64, f64, f64)>, q: (f64, f64, f64, f64)) -> Option<(f64, f64, f64, f64)> {
    Some(match b {
        None => q,
        Some(b) => (b.0.min(q.0), b.1.min(q.1), b.2.max(q.2), b.3.max(q.3)),
    })
}

impl ShapeApp {
    /// The selected shapes, in drawing order.
    pub(crate) fn selected_shapes(&self) -> Vec<Shape> {
        self.shapes.iter().filter(|s| self.sel.contains(&s.id)).cloned().collect()
    }

    /// Bounds of the selection.
    fn sel_bounds(&self) -> Option<(f64, f64, f64, f64)> {
        self.shapes.iter().filter(|s| self.sel.contains(&s.id)).fold(None, |b, s| union(b, s.bounds()))
    }

    pub(crate) fn sel_center(&self) -> Option<shapes::P> {
        self.sel_bounds().map(|b| ((b.0 + b.2) / 2.0, (b.1 + b.3) / 2.0))
    }

    /// Do clipboard work asked for by a command (it needs the window).
    pub(crate) fn clipboard_frame(&mut self, ctx: &egui::Context) {
        match self.clip_ask.take() {
            Some(ClipAsk::Copy) => self.copy_to(ctx, false),
            Some(ClipAsk::Cut) => self.copy_to(ctx, true),
            Some(ClipAsk::Paste) => {
                if let Some((_, until)) = self.paste_at.as_mut() {
                    *until = ctx.input(|i| i.time) + 2.0;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            None => {}
        }
    }

    /// Strg+C / Strg+X / Strg+V as they arrive from the system (not while typing).
    pub(crate) fn clipboard_events(&mut self, ctx: &egui::Context) {
        let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        for e in events {
            match e {
                egui::Event::Copy => self.copy_to(ctx, false),
                egui::Event::Cut => self.copy_to(ctx, true),
                egui::Event::Paste(text) => {
                    // "Hier einfügen" waits a moment for the system's clipboard.
                    let now = ctx.input(|i| i.time);
                    let at = self.paste_at.take().filter(|(_, until)| now <= *until).map(|(p, _)| p);
                    self.paste_text(&text, at);
                }
                egui::Event::PasteImage(img) => {
                    let now = ctx.input(|i| i.time);
                    let at = self.paste_at.take().filter(|(_, until)| now <= *until).map(|(p, _)| p);
                    self.paste_picture(&img, at);
                }
                _ => {}
            }
        }
    }

    fn copy_to(&mut self, ctx: &egui::Context, cut: bool) {
        let sel = self.selected_shapes();
        if sel.is_empty() {
            return;
        }
        ctx.copy_text(clip_text(&sel));
        if cut {
            self.delete_selected_shapes();
        }
    }

    /// Paste clipboard text: shapes, or plain text as a text shape in the middle of the view;
    /// with `at` (Hier einfügen) around that page point.
    pub(crate) fn paste_text(&mut self, text: &str, at: Option<shapes::P>) {
        if let Some(mut shapes) = clip_shapes(text) {
            if let Some(p) = at {
                Self::place_at(&mut shapes, p);
            }
            self.paste_shapes(shapes, false);
        } else if !text.trim().is_empty() {
            let c = self.canvas.view.center;
            let c = at.unwrap_or((f64::from(c.0), f64::from(c.1)));
            let mut s = Shape::from_drag(0, Kind::Text, (c.0 - 30.0, c.1 - 7.5), (c.0 + 30.0, c.1 + 7.5));
            s.text = text.chars().take(10_000).collect();
            self.add_shape(s, false);
        }
    }

    /// Add copies of `shapes` and select them. Lying exactly on shapes that are there (pasting
    /// next to the originals, duplicating) they move down to the right until free.
    pub(crate) fn paste_shapes(&mut self, mut shapes: Vec<Shape>, offset_now: bool) {
        if shapes.is_empty() {
            return;
        }
        self.remember();
        let taken = |me: &ShapeApp, s: &[Shape]| s.iter().any(|n| me.shapes.iter().any(|o| o.kind == n.kind && (o.pin.0 - n.pin.0).abs() < 1e-6 && (o.pin.1 - n.pin.1).abs() < 1e-6));
        let mut tries = 0;
        while (offset_now && tries == 0) || (taken(self, &shapes) && tries < 50) {
            for s in &mut shapes {
                s.shift((PASTE_OFFSET, -PASTE_OFFSET));
            }
            tries += 1;
        }
        // No name twice in the drawing.
        self.fresh_copy_names(&mut shapes);
        // `next_id` is the last id given out.
        let mut next = self.next_id + 1;
        let mut ids = Vec::new();
        crate::dim::renumber_all(&mut shapes, &mut next, false);
        ids.extend(shapes.iter().map(|s| s.id));
        self.shapes.extend(shapes);
        self.next_id = next - 1;
        self.sel = ids;
    }

    /// Strg+D: copies of the selection, a little down to the right.
    pub(crate) fn duplicate(&mut self) {
        let sel = self.selected_shapes();
        self.paste_shapes(sel, true);
    }

    /// Group the selection (at least two shapes); the group goes where the top one was.
    pub(crate) fn group_selection(&mut self) {
        if self.sel.len() < 2 {
            self.set_status(self.t("arr.need_two"));
            return;
        }
        self.remember();
        let top = self.shapes.iter().rposition(|s| self.sel.contains(&s.id)).unwrap_or(self.shapes.len());
        let members = self.selected_shapes();
        let before = self.shapes[..top].iter().filter(|s| self.sel.contains(&s.id)).count();
        self.shapes.retain(|s| !self.sel.contains(&s.id));
        let id = self.new_id();
        let g = Shape::group(id, members);
        let at = (top - before).min(self.shapes.len());
        self.shapes.insert(at, g);
        self.sel = vec![id];
    }

    /// Ungroup the selected groups: their members take their place.
    pub(crate) fn ungroup_selection(&mut self) {
        if !self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.kind == Kind::Group) {
            self.set_status(self.t("arr.no_group"));
            return;
        }
        self.remember();
        let mut out = Vec::with_capacity(self.shapes.len());
        let mut sel = Vec::new();
        // `next_id` is the last id given out.
        let mut next = self.next_id + 1;
        let mut map = std::collections::HashMap::new();
        for s in std::mem::take(&mut self.shapes) {
            if self.sel.contains(&s.id) && s.kind == Kind::Group {
                let mut members = s.members();
                map.extend(crate::dim::renumber_all(&mut members, &mut next, true));
                sel.extend(members.iter().map(|m| m.id));
                out.extend(members);
            } else {
                if self.sel.contains(&s.id) {
                    sel.push(s.id);
                }
                out.push(s);
            }
        }
        self.next_id = next - 1;
        // Dimensions outside the groups that hang on their members.
        crate::dim::rehang(&mut out, &map, true);
        self.shapes = out;
        self.sel = sel;
    }

    /// In front (`Some(true)` all the way, `None` one step) or behind (`Some(false)`, `forward`
    /// false for one step).
    pub(crate) fn reorder(&mut self, all_the_way: bool, forward: bool) {
        if self.sel.is_empty() {
            return;
        }
        self.remember();
        let is_sel = |s: &Shape, sel: &[u64]| sel.contains(&s.id);
        if all_the_way {
            let (mut picked, rest): (Vec<Shape>, Vec<Shape>) = std::mem::take(&mut self.shapes).into_iter().partition(|s| is_sel(s, &self.sel));
            self.shapes = if forward {
                let mut v = rest;
                v.append(&mut picked);
                v
            } else {
                picked.extend(rest);
                picked
            };
            return;
        }
        let n = self.shapes.len();
        if forward {
            for i in (0..n.saturating_sub(1)).rev() {
                if is_sel(&self.shapes[i], &self.sel) && !is_sel(&self.shapes[i + 1], &self.sel) {
                    self.shapes.swap(i, i + 1);
                }
            }
        } else {
            for i in 1..n {
                if is_sel(&self.shapes[i], &self.sel) && !is_sel(&self.shapes[i - 1], &self.sel) {
                    self.shapes.swap(i, i - 1);
                }
            }
        }
    }

    /// Align the selection to the first selected shape.
    pub(crate) fn align(&mut self, how: Align) {
        let Some(first) = self.sel.first().and_then(|id| self.shapes.iter().find(|s| s.id == *id)).map(Shape::bounds) else { return };
        if self.sel.len() < 2 {
            self.set_status(self.t("arr.need_two"));
            return;
        }
        self.remember();
        let lead = self.sel[0];
        for s in &mut self.shapes {
            if !self.sel.contains(&s.id) || s.id == lead {
                continue;
            }
            let b = s.bounds();
            let d = match how {
                Align::Left => (first.0 - b.0, 0.0),
                Align::Right => (first.2 - b.2, 0.0),
                Align::Center => ((first.0 + first.2 - b.0 - b.2) / 2.0, 0.0),
                Align::Bottom => (0.0, first.1 - b.1),
                Align::Top => (0.0, first.3 - b.3),
                Align::Middle => (0.0, (first.1 + first.3 - b.1 - b.3) / 2.0),
            };
            s.shift(d);
        }
    }

    /// Distribute the selection (at least three) with equal gaps across (`horizontal`) or up.
    pub(crate) fn distribute(&mut self, horizontal: bool) {
        if self.sel.len() < 3 {
            self.set_status(self.t("arr.need_three"));
            return;
        }
        self.remember();
        let axis = |b: (f64, f64, f64, f64)| if horizontal { (b.0, b.2) } else { (b.1, b.3) };
        let mut items: Vec<(u64, f64, f64)> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).map(|s| {
            let (a, b) = axis(s.bounds());
            (s.id, a, b)
        }).collect();
        items.sort_by(|x, y| (x.1 + x.2).total_cmp(&(y.1 + y.2)));
        let (Some(f), Some(l)) = (items.first().copied(), items.last().copied()) else { return };
        let total: f64 = items.iter().map(|i| i.2 - i.1).sum();
        let gap = ((l.2 - f.1) - total) / (items.len() - 1) as f64;
        let mut pos = f.1;
        for (id, a, b) in items {
            let d = pos - a;
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                s.shift(if horizontal { (d, 0.0) } else { (0.0, d) });
            }
            pos += (b - a) + gap;
        }
    }

    /// Mirror the selection across its middle.
    pub(crate) fn flip_selection(&mut self, horizontal: bool) {
        let Some(c) = self.sel_center() else { return };
        self.remember();
        for s in &mut self.shapes {
            if self.sel.contains(&s.id) {
                s.flip(horizontal, c);
            }
        }
        // Connector ends glued to a place of a mirrored shape (a line keeps its own axis).
        let ids: Vec<u64> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.kind != Kind::Line).map(|s| s.id).collect();
        for l in self.shapes.iter_mut().filter_map(|s| s.link.as_mut()) {
            for g in [&mut l.begin, &mut l.end].into_iter().flatten().filter(|g| ids.contains(&g.shape)) {
                g.flip(horizontal);
            }
        }
    }

    /// Turn the selection by `deg` around its middle.
    pub(crate) fn turn_selection(&mut self, deg: f64) {
        let Some(c) = self.sel_center() else { return };
        self.remember();
        for s in &mut self.shapes {
            if self.sel.contains(&s.id) {
                s.turn_about(deg, c);
            }
        }
    }

    /// Close the selected open polylines (a polygon) and arcs (a segment).
    pub(crate) fn close_selected_shapes(&mut self) {
        if !self.shapes.iter().any(|s| self.sel.contains(&s.id) && matches!(s.kind, Kind::Poly | Kind::Arc) && s.is_open()) {
            return;
        }
        self.remember();
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id) && s.is_open()) {
            match s.kind {
                Kind::Poly => s.closed = true,
                Kind::Arc => {
                    let mut n = Shape::poly(s.id, &s.outline(), true);
                    n.style = s.style.clone();
                    n.text = s.text.clone();
                    n.name = s.name.clone();
                    n.master = s.master.clone();
                    *s = n;
                }
                _ => {}
            }
        }
    }

    /// Put the other selected shapes into the one selected group.
    pub(crate) fn add_to_group(&mut self) {
        let groups: Vec<u64> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.kind == Kind::Group).map(|s| s.id).collect();
        let [gid] = groups.as_slice() else {
            self.set_status(self.t("arr.need_group"));
            return;
        };
        let gid = *gid;
        if self.sel.len() < 2 {
            self.set_status(self.t("arr.need_group"));
            return;
        }
        self.remember();
        let Some(at) = self.shapes.iter().position(|s| s.id == gid) else { return };
        let g = self.shapes[at].clone();
        let mut members = g.members();
        let others: Vec<Shape> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.id != gid).cloned().collect();
        members.extend(others);
        let mut n = Shape::group(gid, members);
        n.name = g.name.clone();
        n.master = g.master.clone();
        n.text = g.text.clone();
        n.style.text = g.style.text.clone();
        self.shapes[at] = n;
        let sel = self.sel.clone();
        self.shapes.retain(|s| s.id == gid || !sel.contains(&s.id));
        self.sel = vec![gid];
    }

    /// Move shapes so that the middle of their bounds lies on page point `at`.
    pub(crate) fn place_at(shapes: &mut [Shape], at: shapes::P) {
        let Some(b) = shapes.iter().fold(None, |b, s| union(b, s.bounds())) else { return };
        let d = (at.0 - (b.0 + b.2) / 2.0, at.1 - (b.1 + b.3) / 2.0);
        for s in shapes {
            s.shift(d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_never_take_a_name_twice() {
        let mut a = app();
        a.shapes[0].name = Some("Firewall".into());
        a.shapes[1].name = Some("Kamera".into());
        a.shapes[1].master = Some("m1".into());
        a.sel = vec![a.shapes[0].id, a.shapes[1].id];
        a.duplicate();
        let n = a.shapes.len();
        assert_eq!(a.shapes[n - 2].name.as_deref(), Some("Firewall (2)"));
        assert_eq!(a.shapes[n - 1].name, None, "with a master: called after the master");
        a.sel = vec![a.shapes[n - 2].id];
        a.duplicate();
        assert_eq!(a.shapes.last().and_then(|s| s.name.as_deref()), Some("Firewall (3)"));
        let taken = a.names_in_drawing(None);
        assert!(taken.iter().filter(|t| t.0 == "firewall").count() == 1);
    }

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (20.0, 5.0), (30.0, 20.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (50.0, 0.0), (54.0, 4.0)), false);
        a
    }

    #[test]
    fn clipboard_round_trip_and_paste_offsets() {
        let mut a = app();
        a.sel = vec![a.shapes[0].id];
        let text = clip_text(&a.selected_shapes());
        assert!(text.starts_with(CLIP_HEAD));
        assert!(clip_shapes("hello").is_none());
        a.paste_text(&text, None);
        assert_eq!(a.shapes.len(), 4);
        let p = &a.shapes[3];
        assert_ne!(p.id, a.shapes[0].id);
        assert_eq!(p.pin, (a.shapes[0].pin.0 + PASTE_OFFSET, a.shapes[0].pin.1 - PASTE_OFFSET), "moved off the original");
        assert_eq!(a.sel, vec![p.id]);
        a.paste_text("Nur Text", None);
        assert_eq!(a.shapes.last().map(|s| (s.kind, s.text.as_str())), Some((Kind::Text, "Nur Text")));
        a.undo();
        a.undo();
        assert_eq!(a.shapes.len(), 3);
        a.sel = vec![a.shapes[1].id];
        a.duplicate();
        assert_eq!(a.shapes.len(), 4);
    }

    #[test]
    fn group_ungroup_and_order() {
        let mut a = app();
        let ids: Vec<u64> = a.shapes.iter().map(|s| s.id).collect();
        a.sel = vec![ids[0], ids[1]];
        a.group_selection();
        assert_eq!(a.shapes.len(), 2);
        assert_eq!(a.shapes[0].kind, Kind::Group, "where the top member was, below the third");
        let g = a.shapes[0].id;
        a.ungroup_selection();
        assert_eq!(a.shapes.len(), 3);
        assert_eq!(a.sel.len(), 2);
        assert!(a.shapes.iter().all(|s| s.kind != Kind::Group) && a.shapes.iter().all(|s| s.id != g));
        let ids: Vec<u64> = a.shapes.iter().map(|s| s.id).collect();
        a.sel = vec![ids[0]];
        a.reorder(true, true);
        assert_eq!(a.shapes.last().map(|s| s.id), Some(ids[0]));
        a.reorder(false, false);
        assert_eq!(a.shapes[1].id, ids[0]);
        a.reorder(true, false);
        assert_eq!(a.shapes[0].id, ids[0]);
    }

    #[test]
    fn align_distribute_flip_turn() {
        let mut a = app();
        let ids: Vec<u64> = a.shapes.iter().map(|s| s.id).collect();
        a.sel = vec![ids[0], ids[1], ids[2]];
        a.align(Align::Left);
        assert!(a.shapes.iter().all(|s| (s.bounds().0 - 0.0).abs() < 1e-9));
        a.undo();
        a.distribute(true);
        let b: Vec<(f64, f64, f64, f64)> = a.shapes.iter().map(Shape::bounds).collect();
        assert!(((b[1].0 - b[0].2) - (b[2].0 - b[1].2)).abs() < 1e-9, "{b:?}");
        a.sel = vec![ids[0]];
        a.turn_selection(90.0);
        assert!((a.shapes[0].angle - 90.0).abs() < 1e-9);
        a.flip_selection(true);
        assert!((a.shapes[0].angle + 90.0).abs() < 1e-9);
    }
}
