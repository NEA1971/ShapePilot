//! Verbinder und Kleben: the connector tool (drag from point to point; ends glue to connection
//! points), connector ends moved with their handles, shapes snapping with their connection points
//! onto points of other shapes while moved or dropped from a stencil (they stick and follow), the
//! green marks of glued points, and the check after every frame that keeps glued things together
//! ([`crate::glue::resolve`]).

use egui::{Color32, Pos2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::glue::{self, Route};
use crate::objects::ObjDrag;
use crate::shapes::{P, Shape};
use crate::{ShapeApp, tr};

/// Colour of glued points and connector ends.
pub fn glue_green() -> Color32 {
    Color32::from_rgb(40, 170, 60)
}

impl ShapeApp {
    /// Connector tool on or off.
    pub(crate) fn set_link_tool(&mut self, on: bool) {
        self.set_draw_tool(None);
        self.link_tool = on;
        if on {
            self.set_status(self.t("link.hint"));
        }
    }

    /// The directions in which a connector leaves the points its ends are glued to.
    fn glue_dirs(&self, a: Option<&glue::Glue>, b: Option<&glue::Glue>) -> [Option<P>; 2] {
        let dir = |g: Option<&glue::Glue>| g.and_then(|g| glue::glue_pos(&self.shapes, g)).and_then(|(s, p)| glue::exit_dir(s, p));
        [dir(a), dir(b)]
    }

    /// The connection point at `p` (not of a connector, not of `skip`).
    fn glue_here(&self, p: P, skip: &[u64]) -> Option<glue::Glue> {
        glue::glue_at(&self.shapes, p, skip)
    }

    /// Move end `e` of connector `s` to `p`; it runs anew (the other end keeps its point).
    pub(crate) fn drag_link_end(&self, s: &mut Shape, e: u8, p: P) {
        let Some((a, b)) = glue::link_ends(s) else { return };
        let (a, b) = if e == 0 { (p, b) } else { (a, p) };
        let ga = if e == 0 { self.glue_here(a, &[s.id]) } else { s.link.as_ref().and_then(|l| l.begin.clone()) };
        let gb = if e == 1 { self.glue_here(b, &[s.id]) } else { s.link.as_ref().and_then(|l| l.end.clone()) };
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        glue::reroute(s, a, b, da, db);
    }

    /// Glue the ends of connector `id` to the connection points they lie on (or loosen them).
    pub(crate) fn glue_link_ends(&mut self, id: u64) {
        let Some(s) = self.shapes.iter().find(|s| s.id == id) else { return };
        let Some((a, b)) = glue::link_ends(s) else { return };
        let (ga, gb) = (self.glue_here(a, &[id]), self.glue_here(b, &[id]));
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            if let Some(l) = s.link.as_mut() {
                l.begin = ga;
                l.end = gb;
            }
            glue::reroute(s, a, b, da, db);
        }
    }

    /// After shapes were moved or dropped: a connector glues its ends, any other shape sticks
    /// with its connection points to points of other shapes it now lies on.
    pub(crate) fn glue_moved(&mut self, ids: &[u64]) {
        for id in ids {
            let Some(i) = self.shapes.iter().position(|s| s.id == *id) else { continue };
            if self.shapes[i].link.is_some() {
                self.glue_link_ends(*id);
                continue;
            }
            let st = glue::sticks_for(&self.shapes[i], &self.shapes, &[]);
            self.shapes[i].stuck = st;
        }
    }

    /// While shapes are moved by `delta` (from their places in `orig`): the move that puts one of
    /// their connection points exactly on one of another shape, if one is within `reach` mm.
    pub(crate) fn snap_on_delta(&self, orig: &[Shape], moving: &[u64], delta: P, reach: f64) -> Option<P> {
        if !(self.toggles.contains("snap.enabled") && self.toggles.contains("snap.to_connection_points")) {
            return None;
        }
        let mut skip = moving.to_vec();
        skip.extend(glue::followers(&self.shapes, moving));
        let own: Vec<P> = orig.iter().filter(|s| moving.contains(&s.id) && s.link.is_none()).flat_map(Shape::conn_points).take(2000).collect();
        if own.is_empty() {
            return None;
        }
        let mut best: Option<(P, f64)> = None;
        for t in self.shapes.iter().filter(|s| s.link.is_none() && !skip.contains(&s.id)) {
            let (x0, y0, x1, y1) = t.bounds();
            for o in &own {
                let q = (o.0 + delta.0, o.1 + delta.1);
                if q.0 < x0 - reach || q.0 > x1 + reach || q.1 < y0 - reach || q.1 > y1 + reach {
                    continue;
                }
                for p in t.conn_points() {
                    let d = (p.0 - q.0).hypot(p.1 - q.1);
                    if d <= reach && best.is_none_or(|b| d < b.1) {
                        best = Some(((p.0 - o.0, p.1 - o.1), d));
                    }
                }
            }
        }
        best.map(|b| b.0)
    }

    /// How far (mm) snapping reaches at the current zoom.
    pub(crate) fn snap_reach(&self) -> f64 {
        let zoom = self.canvas.view.zoom.max(crate::page::ZOOM_MIN);
        f64::from(self.snap_px.clamp(2.0, 50.0) / zoom)
    }

    /// A shape just dropped from a stencil snaps onto a point within reach and sticks there.
    pub(crate) fn snap_on_dropped(&mut self, id: u64) {
        let reach = self.snap_reach();
        let orig = self.shapes.clone();
        if let Some(d) = self.snap_on_delta(&orig, &[id], (0.0, 0.0), reach)
            && let Some(s) = self.shapes.iter_mut().find(|s| s.id == id)
        {
            s.shift(d);
        }
        self.glue_moved(&[id]);
    }

    /// A new connector from `a` to `b`, glued where its ends lie on connection points.
    pub(crate) fn add_connector(&mut self, a: P, b: P) {
        self.remember();
        let id = self.new_id();
        let mut s = glue::connector(id, a, b, Route::Ortho);
        s.style = self.default_style.clone();
        s.style.end.kind = crate::style::EndKind::Filled;
        self.shapes.push(s);
        self.glue_link_ends(id);
        self.sel = vec![id];
    }

    /// Linienführung of the selected connectors (one undo step).
    pub(crate) fn set_link_route(&mut self, route: Route) {
        let ids: Vec<u64> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.link.as_ref().is_some_and(|l| l.route != route)).map(|s| s.id).collect();
        if ids.is_empty() {
            return;
        }
        self.remember();
        for id in ids {
            if let Some(l) = self.shapes.iter_mut().find(|s| s.id == id).and_then(|s| s.link.as_mut()) {
                l.route = route;
            }
            self.glue_link_ends(id);
        }
    }

    /// The route all selected connectors have, if they agree.
    pub(crate) fn selected_route(&self) -> Option<Route> {
        let mut r = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).filter_map(|s| s.link.as_ref().map(|l| l.route));
        let first = r.next()?;
        r.all(|x| x == first).then_some(first)
    }

    /// Whether the selection is only connectors.
    pub(crate) fn only_links_selected(&self) -> bool {
        !self.sel.is_empty() && self.shapes.iter().filter(|s| self.sel.contains(&s.id)).all(|s| s.link.is_some())
    }

    /// After each frame: glued shapes and connectors follow what they are glued to.
    pub(crate) fn glue_frame(&mut self) {
        if glue::any_glue(&self.shapes) {
            glue::resolve(&mut self.shapes, &self.glue_seen);
            self.glue_seen = glue::seen(&self.shapes);
        } else if !self.glue_seen.is_empty() {
            self.glue_seen.clear();
        }
    }

    /// Linienführung in the Format window for selected connectors.
    pub(crate) fn link_ui(&mut self, ui: &mut Ui) {
        if !self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.link.is_some()) {
            return;
        }
        let lang = self.lang;
        let now = self.selected_route();
        let mut pick = None;
        egui::CollapsingHeader::new(tr(lang, "link.section")).id_salt("fmt_link").default_open(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(lang, "link.route"));
                if ui.selectable_label(now == Some(Route::Ortho), tr(lang, "link.ortho")).clicked() {
                    pick = Some(Route::Ortho);
                }
                if ui.selectable_label(now == Some(Route::Straight), tr(lang, "link.straight")).clicked() {
                    pick = Some(Route::Straight);
                }
            });
        });
        if let Some(r) = pick {
            self.set_link_route(r);
        }
    }

    /// Glued points of the selected shapes in green, and the connector being drawn.
    pub(crate) fn paint_glue(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        let green = glue_green();
        let mark = |q: Pos2| {
            painter.rect(Rect::from_center_size(q, vec2(8.0, 8.0)), 1.0, green, Stroke::new(1.2, Color32::from_rgb(20, 90, 30)), StrokeKind::Middle);
        };
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
            if let (Some(l), Some((a, b))) = (&s.link, glue::link_ends(s)) {
                if l.begin.is_some() {
                    mark(to(a));
                }
                if l.end.is_some() {
                    mark(to(b));
                }
            }
            let pts = s.conn_points();
            for st in &s.stuck {
                if let Some(p) = pts.get(st.own) {
                    mark(to(*p));
                }
            }
        }
        if let Some(ObjDrag::Link { a, b }) = &self.obj_drag {
            let (ga, gb) = (self.glue_here(*a, &[]), self.glue_here(*b, &[]));
            let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
            let line: Vec<Pos2> = glue::route_points(*a, *b, Route::Ortho, da, db).into_iter().map(to).collect();
            painter.add(egui::Shape::line(line, Stroke::new(1.5, crate::widgets::accent())));
            for (g, p) in [(ga, *a), (gb, *b)] {
                if g.is_some() {
                    mark(to(p));
                }
            }
        }
    }
}

/// A point of the page as a screen point.
pub(crate) fn screen(view: crate::page::View, center: (f32, f32)) -> impl Fn(P) -> Pos2 {
    move |p: P| {
        let s = view.to_screen(center, (p.0 as f32, p.1 as f32));
        pos2(s.0, s.1)
    }
}
