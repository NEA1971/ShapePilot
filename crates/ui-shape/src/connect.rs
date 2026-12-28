//! Verbinder und Kleben: the connector tool (drag from point to point; ends glue to connection
//! points, to guides and construction lines, or dynamically to a shape), connector ends and middle
//! pieces moved with their handles, curved connectors, "Verbinden" for the selected shapes,
//! shapes snapping with their connection points onto points of other shapes or onto lines while
//! moved or dropped from a stencil (they stick and follow), the green marks of glued points, and
//! the check after every frame that keeps glued things together ([`crate::glue::resolve`]).

use egui::{Color32, Pos2, Rect, RichText, Stroke, StrokeKind, Ui, pos2, vec2};

use std::collections::HashMap;

use crate::glue::{self, Glue, Route};
use crate::route::{self, Routing, Tri};
use crate::objects::ObjDrag;
use crate::shapes::{P, Shape};
use crate::{ShapeApp, tr};

/// Colour of glued points and connector ends.
pub fn glue_green() -> Color32 {
    Color32::from_rgb(40, 170, 60)
}

/// What the connectors around shapes were last run for: the page, its setting, the boxes of the
/// shapes and what each connector looked like (ends, glue, choices).
#[derive(Clone, Debug, Default)]
pub(crate) struct RouteSeen {
    page: (usize, bool),
    routing: Option<Routing>,
    boxes: HashMap<u64, route::R>,
    links: HashMap<u64, String>,
}

/// What decides a connector's way, besides the shapes around it.
fn link_key(s: &crate::shapes::Shape) -> Option<String> {
    let l = s.link.as_ref()?;
    let ends = glue::link_ends(s)?;
    Some(format!("{ends:?}{:?}{:?}{:?}{:?}{:?}{:?}", l.route, l.mid, l.avoid, l.begin, l.end, l.points))
}

fn meets(a: &route::R, b: &route::R) -> bool {
    a.0 <= b.2 && b.0 <= a.2 && a.1 <= b.3 && b.1 <= a.3
}

impl ShapeApp {
    /// Connector tool on or off.
    pub(crate) fn set_link_tool(&mut self, on: bool) {
        self.set_draw_tool(None);
        self.link_tool = on;
        self.link_hop = false;
        self.link_iface = false;
        if on {
            self.set_status(self.t("link.hint"));
        }
    }

    /// The directions in which a connector leaves the points its ends are glued to.
    fn glue_dirs(&self, a: Option<&Glue>, b: Option<&Glue>) -> [Option<P>; 2] {
        let dir = |g: Option<&Glue>| g.and_then(|g| glue::glue_pos(&self.shapes, g)).and_then(|(s, p)| glue::exit_dir(s, p));
        [dir(a), dir(b)]
    }

    /// What a connector end at `p` glues to (the other end at `toward`), and where the end goes:
    /// a connection point; else a corner, handle or edge near it, if switched on; else a guide or
    /// construction line it lies on; else, with `dynamic` (placed by hand), the shape it lies on
    /// (the end goes to the point nearest `toward`).
    fn end_glue(&self, p: P, toward: P, skip: &[u64], dynamic: bool) -> (Option<Glue>, P) {
        if !self.toggles.contains("glue.enabled") {
            return (None, p);
        }
        // Shapes on layers without gluing (or hidden) take no connectors.
        let mut skip = skip.to_vec();
        skip.extend(self.shapes.iter().filter(|s| !self.page.layers.glues(&s.layers) || !self.page.layers.visible(&s.layers)).map(|s| s.id));
        let skip = skip.as_slice();
        if self.toggles.contains("glue.to_connection_points")
            && let Some(g) = glue::glue_at(&self.shapes, p, skip)
        {
            return (Some(g), p);
        }
        // On a pipe: square on it, sliding along it with the other end.
        if let Some(t) = glue::pipe_at(&self.shapes, p, if dynamic { self.snap_reach() } else { 1e-3 }, skip) {
            let g = Glue::sliding(t, toward);
            let q = glue::glue_pos(std::slice::from_ref(t), &g).map_or(p, |x| x.1);
            return (Some(g), q);
        }
        let on = |t: &str| self.toggles.contains(t);
        let places = glue::Places { vertices: on("glue.to_vertices"), handles: on("glue.to_handles"), edges: on("glue.to_geometry") };
        if places != glue::Places::default() {
            // By hand within reach, a connection point still first; else only right on it.
            let reach = if dynamic { self.snap_reach() } else { 1e-3 };
            if dynamic && on("glue.to_connection_points") {
                let near = self.shapes.iter().rev().filter(|s| s.link.is_none() && s.frame.is_none() && !skip.contains(&s.id)).flat_map(|s| s.conn_points().into_iter().enumerate().map(|(i, q)| (s.id, i, q)));
                let d = |q: P| (q.0 - p.0).hypot(q.1 - p.1);
                if let Some((id, i, q)) = near.filter(|x| d(x.2) <= reach).min_by(|a, b| d(a.2).total_cmp(&d(b.2))) {
                    return (Some(Glue::point(id, i)), q);
                }
            }
            if let Some((g, q)) = glue::place_at(&self.shapes, p, reach, places, skip) {
                return (Some(g), q);
            }
        }
        // Onto another connector (its corners, else its pieces): only when an end is placed by hand.
        if dynamic
            && self.toggles.contains("glue.to_connection_points")
            && let Some((g, q)) = glue::link_at(&self.shapes, p, self.snap_reach(), skip.first().copied().unwrap_or(0), skip)
        {
            return (Some(g), q);
        }
        if self.toggles.contains("glue.to_guides")
            && let Some(r) = glue::line_at(&glue::page_lines(&self.page), p)
        {
            return (Some(Glue::line(r)), p);
        }
        if dynamic
            && let Some(id) = glue::shape_over(&self.shapes, p, skip)
            && let Some(t) = self.shapes.iter().find(|s| s.id == id)
        {
            let (q, point) = glue::nearest_point(t, toward);
            return (Some(Glue::dynamic(id, point)), q);
        }
        (None, p)
    }

    /// Move end `e` of connector `s` to `p`; it runs anew (the other end keeps its glue). Over a
    /// shape the end already shows where it will glue.
    pub(crate) fn drag_link_end(&self, s: &mut Shape, e: u8, p: P) {
        let Some((a, b)) = glue::link_ends(s) else { return };
        let other = if e == 0 { b } else { a };
        let (g, q) = self.end_glue(p, other, &[s.id], true);
        let keep = |which: u8| s.link.as_ref().and_then(|l| if which == 0 { l.begin.clone() } else { l.end.clone() });
        let (a, b, ga, gb) = if e == 0 { (q, b, g, keep(1)) } else { (a, q, keep(0), g) };
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        glue::reroute(s, a, b, da, db);
    }

    /// Drag the middle handle of connector `s` to `p`.
    pub(crate) fn bend_link(&self, s: &mut Shape, p: P) {
        let (ga, gb) = s.link.as_ref().map_or((None, None), |l| (l.begin.clone(), l.end.clone()));
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        glue::bend_to(s, p, da, db);
    }

    /// Glue the ends of connector `id` where they lie (only end `which`, if given); `dynamic`
    /// lets an end on a shape glue to the shape as a whole.
    pub(crate) fn glue_link_ends(&mut self, id: u64, which: Option<u8>, dynamic: bool) {
        let Some(s) = self.shapes.iter().find(|s| s.id == id) else { return };
        let Some((a, b)) = glue::link_ends(s) else { return };
        let old = s.link.clone().unwrap_or_default();
        let (mut ga, mut gb) = (old.begin.clone(), old.end.clone());
        let (mut a2, mut b2) = (a, b);
        if which != Some(1) {
            (ga, a2) = self.end_glue(a, b, &[id], dynamic);
        }
        if which != Some(0) {
            (gb, b2) = self.end_glue(b, a2, &[id], dynamic);
        }
        // An interface put onto a system as a whole takes the next free point, so that several
        // between the same systems lie side by side.
        if s.iface == Some(crate::iface::Iface::Line) {
            let system = |g: &Option<Glue>| {
                let g = g.as_ref().filter(|g| g.dynamic)?;
                self.shapes.iter().find(|t| t.id == g.shape && t.iface == Some(crate::iface::Iface::System))
            };
            match (system(&ga), system(&gb)) {
                (Some(x), Some(y)) if x.id != y.id => {
                    if let Some([p, q]) = crate::iface::free_pair(&self.shapes, x, y, id) {
                        (ga, a2, gb, b2) = (Some(Glue::point(x.id, p.0)), p.1, Some(Glue::point(y.id, q.0)), q.1);
                    }
                }
                (Some(x), _) => {
                    if let Some(p) = crate::iface::free_point(&self.shapes, x, b2, id) {
                        (ga, a2) = (Some(Glue::point(x.id, p.0)), p.1);
                    }
                }
                (None, Some(y)) => {
                    if let Some(p) = crate::iface::free_point(&self.shapes, y, a2, id) {
                        (gb, b2) = (Some(Glue::point(y.id, p.0)), p.1);
                    }
                }
                (None, None) => {}
            }
        }
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            if let Some(l) = s.link.as_mut() {
                l.begin = ga;
                l.end = gb;
            }
            glue::reroute(s, a2, b2, da, db);
        }
    }

    /// After shapes were moved or dropped: a connector glues its ends, any other shape sticks
    /// with its connection points to points of other shapes and to lines it now lies on.
    pub(crate) fn glue_moved(&mut self, ids: &[u64]) {
        let lines = if self.toggles.contains("glue.enabled") && self.toggles.contains("glue.to_guides") { glue::page_lines(&self.page) } else { Vec::new() };
        for id in ids {
            let Some(i) = self.shapes.iter().position(|s| s.id == *id) else { continue };
            if self.shapes[i].link.is_some() {
                self.glue_link_ends(*id, None, false);
                continue;
            }
            let mut st = glue::sticks_for(&self.shapes[i], &self.shapes, &[]);
            st.extend(glue::line_sticks(&self.shapes[i], &lines));
            self.shapes[i].stuck = st;
        }
    }

    /// While shapes are moved by `delta` (from their places in `orig`): the move that puts one of
    /// their connection points exactly on one of another shape, or else on a guide or
    /// construction line, if one is within `reach` mm; and whether it is a point of a shape.
    pub(crate) fn snap_on_delta(&self, orig: &[Shape], moving: &[u64], delta: P, reach: f64) -> Option<(P, bool)> {
        if !self.toggles.contains("snap.enabled") {
            return None;
        }
        let mut skip = moving.to_vec();
        skip.extend(glue::followers(&self.shapes, moving));
        skip.extend(self.shapes.iter().filter(|s| !self.page.layers.snaps(&s.layers) || !self.page.layers.visible(&s.layers)).map(|s| s.id));
        let own: Vec<P> = orig.iter().filter(|s| moving.contains(&s.id) && s.link.is_none()).flat_map(Shape::conn_points).take(2000).collect();
        if own.is_empty() {
            return None;
        }
        let mut best: Option<(P, f64)> = None;
        if self.toggles.contains("snap.to_connection_points") {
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
        }
        let on_shape = best.is_some();
        if best.is_none() && self.toggles.contains("snap.to_guides") {
            for (_, l) in glue::page_lines(&self.page) {
                for o in &own {
                    let q = (o.0 + delta.0, o.1 + delta.1);
                    let f = glue::foot(&l, q);
                    let d = (f.0 - q.0).hypot(f.1 - q.1);
                    if d <= reach && best.is_none_or(|b| d < b.1) {
                        best = Some(((delta.0 + f.0 - q.0, delta.1 + f.1 - q.1), d));
                    }
                }
            }
        }
        best.map(|b| (b.0, on_shape))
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
        if let Some((d, _)) = self.snap_on_delta(&orig, &[id], (0.0, 0.0), reach)
            && let Some(s) = self.shapes.iter_mut().find(|s| s.id == id)
        {
            s.shift(d);
        }
        self.glue_moved(&[id]);
    }

    /// A new connector (style of new shapes, arrow at the end).
    fn new_connector(&mut self, a: P, b: P) -> u64 {
        let id = self.new_id();
        let mut s = glue::connector(id, a, b, Route::Ortho);
        // As set with "Als Standard" on a connector; else as shapes, without ends.
        s.style = self.link_style.clone().unwrap_or_else(|| {
            let mut st = self.default_style.clone();
            st.begin = crate::style::LineEnd::default();
            st.end = crate::style::LineEnd::default();
            st
        });
        if self.link_tool
            && self.link_hop
            && let Some(l) = s.link.as_mut()
        {
            l.hop = Some(glue::Hop::default());
        }
        if self.link_tool && self.link_iface {
            crate::iface::make_line(&mut s, self.lang == crate::Lang::En);
        }
        self.shapes.push(s);
        id
    }

    /// A new connector from `a` to `b`, glued where its ends lie.
    pub(crate) fn add_connector(&mut self, a: P, b: P) {
        self.remember();
        let id = self.new_connector(a, b);
        self.glue_link_ends(id, None, true);
        self.sel = vec![id];
    }

    /// A line pulled out of pipe `pipe` to `b`. The pipe stays selected, for the next line; let go
    /// on the pipe itself there is none.
    pub(crate) fn add_tap(&mut self, pipe: u64, a: P, b: P) {
        let outside = self.shapes.iter().find(|s| s.id == pipe).is_some_and(|s| s.to_local(b).1.abs() > s.h / 2.0 + 0.5);
        if outside {
            self.add_connector(a, b);
            self.sel = vec![pipe];
        }
    }

    /// "Verbinden": the selected shapes in the order they were picked, each to the next, with
    /// right-angled connectors glued dynamically (one undo step).
    pub(crate) fn connect_selected(&mut self) {
        let picked: Vec<u64> = self.sel.iter().copied().filter(|id| self.shapes.iter().any(|s| s.id == *id && s.link.is_none())).collect();
        if picked.len() < 2 {
            self.set_status(self.t("link.need_two"));
            return;
        }
        self.remember();
        for w in picked.windows(2) {
            let (Some(sa), Some(sb)) = (self.shapes.iter().find(|s| s.id == w[0]), self.shapes.iter().find(|s| s.id == w[1])) else { continue };
            // A pipe takes the line where it stands square on it.
            let whole = |s: &Shape, toward: P| {
                if s.is_pipe() {
                    let g = Glue::sliding(s, toward);
                    let q = glue::glue_pos(std::slice::from_ref(s), &g).map_or(s.pin, |x| x.1);
                    (q, g)
                } else {
                    let (p, i) = glue::nearest_point(s, toward);
                    (p, Glue::dynamic(s.id, i))
                }
            };
            let (first, _) = whole(sa, sb.pin);
            let (pb, gb) = whole(sb, if sb.is_pipe() { sa.pin } else { first });
            let (pa, ga) = whole(sa, if sa.is_pipe() { pb } else { sb.pin });
            let [da, db] = self.glue_dirs(Some(&ga), Some(&gb));
            let id = self.new_connector(pa, pb);
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
                if let Some(l) = s.link.as_mut() {
                    l.begin = Some(ga);
                    l.end = Some(gb);
                }
                glue::reroute(s, pa, pb, da, db);
            }
        }
        self.set_status(self.t("link.connected").replace("{n}", &(picked.len() - 1).to_string()));
    }

    /// Run connector `id` anew from where its ends are (after its way changed).
    fn rerun_link(&mut self, id: u64) {
        let Some(s) = self.shapes.iter().find(|s| s.id == id) else { return };
        let Some((a, b)) = glue::link_ends(s) else { return };
        let (ga, gb) = s.link.as_ref().map_or((None, None), |l| (l.begin.clone(), l.end.clone()));
        let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) {
            glue::reroute(s, a, b, da, db);
        }
    }

    /// Change the selected connectors with `f` (one undo step) and run them anew.
    fn change_links(&mut self, f: &dyn Fn(&mut glue::Link)) {
        let ids: Vec<u64> = self.shapes.iter().filter(|s| self.sel.contains(&s.id) && s.link.is_some()).map(|s| s.id).collect();
        if ids.is_empty() {
            return;
        }
        self.remember();
        for id in ids {
            if let Some(l) = self.shapes.iter_mut().find(|s| s.id == id).and_then(|s| s.link.as_mut()) {
                f(l);
            }
            self.rerun_link(id);
        }
    }

    /// Linienführung of the selected connectors.
    pub(crate) fn set_link_route(&mut self, route: Route) {
        if self.selected_route() == Some(route) {
            return;
        }
        self.change_links(&|l| {
            l.route = route;
            l.mid = None;
            l.points.clear();
            l.ends = None;
        });
    }

    /// "Verbinder zurücksetzen": the way is found anew (moved middle piece, bend forgotten).
    pub(crate) fn reset_links(&mut self) {
        self.change_links(&|l| {
            l.mid = None;
            l.bulge = None;
            l.points.clear();
            l.ends = None;
        });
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

    /// The choices for connectors (Format window and context menu).
    pub(crate) fn link_choices(&mut self, ui: &mut Ui, menu: bool) {
        let lang = self.lang;
        let now = self.selected_route();
        for (r, t) in [(Route::Ortho, "link.ortho"), (Route::Straight, "link.straight"), (Route::Curve, "link.curve")] {
            let picked = if menu { ui.radio(now == Some(r), tr(lang, t)).clicked() } else { ui.selectable_label(now == Some(r), tr(lang, t)).clicked() };
            if picked {
                self.set_link_route(r);
                if menu {
                    ui.close();
                }
            }
        }
        if menu {
            ui.separator();
            self.tri_choices(ui, true);
        }
        if ui.button(tr(lang, "link.reset")).on_hover_text(tr(lang, "link.reset_tip")).clicked() {
            self.reset_links();
            if menu {
                ui.close();
            }
        }
        // Sprungverbinder on or off.
        let all_hop = self.selected_hop().is_some();
        if ui.button(tr(lang, if all_hop { "hop.unmake" } else { "hop.make" })).on_hover_text(tr(lang, "hop.make_tip")).clicked() {
            self.change_links(&|l| l.hop = if all_hop { None } else { Some(l.hop.take().unwrap_or_default()) });
            if menu {
                ui.close();
            }
        }
    }

    /// The settings of the first selected connector when all selected ones are Sprungverbinder.
    fn selected_hop(&self) -> Option<glue::Hop> {
        let mut v = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).filter_map(|s| s.link.as_ref());
        let first = v.next()?.hop.clone()?;
        v.all(|l| l.hop.is_some()).then_some(first)
    }

    /// The two pieces of the selected Sprungverbinder: length, line ends, text.
    fn hop_ui(&mut self, ui: &mut Ui) {
        let Some(h) = self.selected_hop() else { return };
        let lang = self.lang;
        let mut changed: Option<(usize, glue::HopPiece)> = None;
        for (k, title) in [(0usize, "hop.begin_piece"), (1, "hop.end_piece")] {
            let mut p = h.pieces[k].clone();
            let before = p.clone();
            ui.label(RichText::new(tr(lang, title)).strong());
            egui::Grid::new(("sp_hop_g", k)).num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "hop.len"));
                ui.add(egui::DragValue::new(&mut p.len).speed(0.2).range(0.5..=glue::HOP_MAX).max_decimals(1).suffix(" mm"));
                ui.end_row();
                for (end, label) in [(0, "hop.at_shape"), (1, "hop.outer")] {
                    ui.label(tr(lang, label));
                    let e = if end == 0 { &mut p.begin } else { &mut p.end };
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt(("sp_hop_k", k, end)).width(100.0).selected_text(tr(lang, crate::format::end_text(e.kind))).show_ui(ui, |ui| {
                            for x in crate::style::EndKind::ALL {
                                ui.selectable_value(&mut e.kind, x, tr(lang, crate::format::end_text(x)));
                            }
                        });
                        egui::ComboBox::from_id_salt(("sp_hop_s", k, end)).width(70.0).selected_text(tr(lang, crate::format::size_text(e.size))).show_ui(ui, |ui| {
                            for x in crate::style::EndSize::ALL {
                                ui.selectable_value(&mut e.size, x, tr(lang, crate::format::size_text(x)));
                            }
                        });
                    });
                    ui.end_row();
                }
                ui.label(tr(lang, "hop.text"));
                ui.add(egui::TextEdit::singleline(&mut p.text).hint_text(tr(lang, "hop.text_hint")).desired_width(160.0));
                ui.end_row();
            });
            if p != before {
                changed = Some((k, p));
            }
        }
        let Some((k, p)) = changed else { return };
        // One undo step per second of editing.
        let now = ui.input(|i| i.time);
        if now - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = now;
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            if let Some(hop) = s.link.as_mut().and_then(|l| l.hop.as_mut()) {
                hop.pieces[k] = p.clone();
            }
        }
    }

    /// After each frame: glued shapes and connectors follow what they are glued to (shapes,
    /// guides, construction lines).
    pub(crate) fn glue_frame(&mut self) {
        // A connection point being moved is out of its shape meanwhile: what is glued to it waits
        // until it is put down again (then follows it).
        if matches!(self.obj_drag, Some(ObjDrag::Conn { .. })) {
            return;
        }
        let lines = glue::page_lines(&self.page);
        let here = (self.current, self.editing_master());
        if self.glue_page != here {
            // Another page (or the master page): nothing to compare with yet.
            self.glue_page = here;
            self.glue_seen = glue::seen(&self.shapes);
            self.lines_seen = lines;
            return;
        }
        if glue::any_glue(&self.shapes) {
            if lines.len() != self.lines_seen.len() || lines.iter().zip(&self.lines_seen).any(|(a, b)| a.0 != b.0) {
                glue::remap_lines(&mut self.shapes, &self.lines_seen, &lines);
            } else {
                glue::resolve_lines(&mut self.shapes, &self.glue_seen, &self.lines_seen, &lines);
            }
            glue::resolve(&mut self.shapes, &self.glue_seen);
            self.glue_seen = glue::seen(&self.shapes);
        } else if !self.glue_seen.is_empty() {
            self.glue_seen.clear();
        }
        self.lines_seen = lines;
        self.route_frame();
    }

    /// After each frame: right-angled connectors run around the shapes of the page anew where
    /// something changed – a shape moved, appeared or went, a connector's ends or choices changed,
    /// or the page's setting. A page just opened keeps its connectors as they are.
    fn route_frame(&mut self) {
        let here = (self.current, self.editing_master());
        let r = self.page.routing;
        let boxes: HashMap<u64, route::R> = route::obstacles(&self.shapes).into_iter().collect();
        let links: HashMap<u64, String> = self.shapes.iter().filter_map(|s| Some((s.id, link_key(s)?))).collect();
        let Some(seen) = self.route_seen.as_ref().filter(|s| s.page == here) else {
            self.route_seen = Some(RouteSeen { page: here, routing: Some(r), boxes, links });
            return;
        };
        let all = seen.routing != Some(r);
        // Boxes that changed, where they were and where they are now, grown by the distance.
        let g = r.gap_mm() + 0.5;
        let grow = |b: &route::R| (b.0 - g, b.1 - g, b.2 + g, b.3 + g);
        let mut changed: Vec<route::R> = Vec::new();
        for (id, b) in &boxes {
            if seen.boxes.get(id) != Some(b) {
                changed.push(grow(b));
                if let Some(old) = seen.boxes.get(id) {
                    changed.push(grow(old));
                }
            }
        }
        for (id, b) in &seen.boxes {
            if !boxes.contains_key(id) {
                changed.push(grow(b));
            }
        }
        if !all && changed.is_empty() && links == seen.links {
            return;
        }
        let affected = |s: &crate::shapes::Shape| -> bool {
            if all || links.get(&s.id) != seen.links.get(&s.id) {
                return true;
            }
            let b = crate::shapes::bounds_of(&s.path());
            changed.iter().any(|c| meets(c, &b))
        };
        let pick: Vec<u64> = self.shapes.iter().filter(|s| route::goes_around(s, &r) && affected(s)).map(|s| s.id).collect();
        if !pick.is_empty() {
            route::run_all_around(&mut self.shapes, &r, &|s| pick.contains(&s.id));
        }
        // Interfaces do not lie on each other.
        let near: Vec<u64> = self.shapes.iter().filter(|s| s.iface.is_some() && s.link.is_some() && (pick.contains(&s.id) || affected(s))).map(|s| s.id).collect();
        let list: Vec<(u64, route::R)> = boxes.iter().map(|(k, b)| (*k, *b)).collect();
        let spread = !near.is_empty() && crate::iface::spread(&mut self.shapes, &|s| near.contains(&s.id), &list);
        let links: HashMap<u64, String> = self.shapes.iter().filter_map(|s| Some((s.id, link_key(s)?))).collect();
        self.route_seen = Some(RouteSeen { page: here, routing: Some(r), boxes, links });
        if !pick.is_empty() || spread {
            self.glue_seen = glue::seen(&self.shapes);
        }
    }

    /// The choice all selected connectors share for running around shapes (`jumps` false) or for
    /// jumping (true).
    fn selected_tri(&self, jumps: bool) -> Option<Tri> {
        let mut v = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).filter_map(|s| s.link.as_ref().map(|l| if jumps { l.jumps } else { l.avoid }));
        let first = v.next()?;
        v.all(|x| x == first).then_some(first)
    }

    /// The choices "around shapes" and "jumps" for the selected connectors.
    fn tri_choices(&mut self, ui: &mut Ui, menu: bool) {
        let lang = self.lang;
        for (jumps, title) in [(false, "link.avoid"), (true, "link.jumps")] {
            let now = self.selected_tri(jumps);
            let mut pick = None;
            let mut items = |ui: &mut Ui| {
                for (t, key) in [(Tri::Page, "link.tri_page"), (Tri::Always, "link.tri_always"), (Tri::Never, "link.tri_never")] {
                    if ui.radio(now == Some(t), tr(lang, key)).clicked() {
                        pick = Some(t);
                        if menu {
                            ui.close();
                        }
                    }
                }
            };
            if menu {
                ui.menu_button(tr(lang, title), |ui| items(ui));
            } else {
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr(lang, title));
                    items(ui);
                });
            }
            if let Some(t) = pick {
                self.change_links(&|l| if jumps { l.jumps = t } else { l.avoid = t });
            }
        }
    }
    pub(crate) fn link_ui(&mut self, ui: &mut Ui) {
        if !self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.link.is_some()) {
            return;
        }
        let lang = self.lang;
        egui::CollapsingHeader::new(tr(lang, "link.section")).id_salt("fmt_link").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr(lang, "link.route"));
                self.link_choices(ui, false);
            });
            self.tri_choices(ui, false);
        });
        if self.selected_hop().is_some() {
            egui::CollapsingHeader::new(tr(lang, "hop.section")).id_salt("fmt_hop").default_open(true).open(self.fmt.all_now).show(ui, |ui| self.hop_ui(ui));
        }
    }

    /// Glued points of the selected shapes in green (a circle for an end glued to a shape as a
    /// whole), and the connector being drawn.
    pub(crate) fn paint_glue(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        let green = glue_green();
        let dark = Stroke::new(1.2, Color32::from_rgb(20, 90, 30));
        let mark = |q: Pos2, round: bool| {
            if round {
                painter.circle(q, 4.5, green, dark);
            } else {
                painter.rect(Rect::from_center_size(q, vec2(8.0, 8.0)), 1.0, green, dark, StrokeKind::Middle);
            }
        };
        for s in self.shapes.iter().filter(|s| self.sel.contains(&s.id)) {
            if let (Some(l), Some((a, b))) = (&s.link, glue::link_ends(s)) {
                for (g, p) in [(&l.begin, a), (&l.end, b)] {
                    if let Some(g) = g {
                        mark(to(p), g.dynamic);
                    }
                }
            }
            let pts = s.conn_points();
            for st in &s.stuck {
                let p = if st.own == glue::REF_POINT { Some(s.ref_point()) } else { pts.get(st.own).copied() };
                if let Some(p) = p {
                    mark(to(p), false);
                }
            }
        }
        if let Some(ObjDrag::Link { a, b, .. }) = &self.obj_drag {
            let (ga, pa) = self.end_glue(*a, *b, &[], true);
            let (gb, pb) = self.end_glue(*b, pa, &[], true);
            let [da, db] = self.glue_dirs(ga.as_ref(), gb.as_ref());
            let line: Vec<Pos2> = glue::route_points(pa, pb, Route::Ortho, da, db).into_iter().map(to).collect();
            painter.add(egui::Shape::line(line, Stroke::new(1.5, crate::widgets::accent())));
            for (g, p) in [(ga, pa), (gb, pb)] {
                if let Some(g) = g {
                    mark(to(p), g.dynamic);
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

#[cfg(test)]
mod tests {
    use crate::ShapeApp;
    use crate::shapes::{Kind, Shape};

    #[test]
    fn verbinden_links_the_picked_shapes_in_order() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        for (x, y) in [(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)] {
            a.add_shape(Shape::from_drag(0, Kind::Rect, (x, y), (x + 20.0, y + 10.0)), false);
        }
        let ids: Vec<u64> = a.shapes.iter().map(|s| s.id).collect();
        a.sel = ids.clone();
        a.run("shape.connect");
        let links: Vec<&Shape> = a.shapes.iter().filter(|s| s.link.is_some()).collect();
        assert_eq!(links.len(), 2);
        let l = links[0].link.clone().unwrap_or_default();
        assert_eq!((l.begin.map(|g| (g.shape, g.dynamic)), l.end.map(|g| (g.shape, g.dynamic))), (Some((ids[0], true)), Some((ids[1], true))));
        assert_eq!(crate::glue::link_ends(links[0]), Some(((20.0, 5.0), (60.0, 5.0))), "nearest points");
        a.undo();
        assert!(a.shapes.iter().all(|s| s.link.is_none()), "one undo step");
    }

    #[test]
    fn shapes_and_ends_go_with_a_moved_guide() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.page.guides.push(crate::page::Guide { vertical: true, pos: 50.0 });
        let mut r = Shape::from_drag(0, Kind::Rect, (40.0, 20.0), (60.0, 30.0));
        r.set_conn_page(&[(50.0, 30.0)]);
        a.add_shape(r, false);
        let id = a.shapes[0].id;
        a.glue_moved(&[id]);
        assert_eq!(a.shapes[0].stuck.len(), 1, "on the guide");
        a.glue_frame();
        a.glue_frame();
        a.page.guides[0].pos = 80.0;
        a.glue_frame();
        let p = a.shapes[0].conn_points()[0];
        assert!((p.0 - 80.0).abs() < 1e-3, "moved with the guide: {p:?}");
    }
}
