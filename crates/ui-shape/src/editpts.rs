//! Form bearbeiten: the points of a polyline, polygon, line, arc or box (a box becomes a
//! polygon) are moved one by one, put on an edge and taken away. A member of a group is edited
//! in its group. The picked point is red; the input bar sets its place exactly.

use egui::{Color32, CursorIcon, Key, Pos2, Rect, RichText, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::shapes::{self, Kind, Shape};
use crate::widgets::accent;
use crate::{ShapeApp, icons, tr};

/// Screen distance (points) within which a point or an edge is taken.
const GRAB_PX: f32 = 7.0;

/// What the right mouse button hit in Form bearbeiten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PtMenu {
    /// Edit point `i`.
    Point(usize),
    /// The edge after point `i`, at page point `p`.
    Edge(usize, shapes::P),
}

fn p32(p: shapes::P) -> (f32, f32) {
    (p.0 as f32, p.1 as f32)
}

/// Nearest point to `p` on the segment `a`–`b`.
fn on_segment(p: shapes::P, a: shapes::P, b: shapes::P) -> shapes::P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-18 {
        return a;
    }
    let t = (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / l2).clamp(0.0, 1.0);
    (a.0 + dx * t, a.1 + dy * t)
}

impl ShapeApp {
    /// Switch Form bearbeiten on or off.
    pub(crate) fn set_pts_tool(&mut self, on: bool) {
        self.set_draw_tool(None);
        self.pts_tool = on;
        if on {
            self.set_status(self.t("pts.hint"));
            if self.selected_shape().is_some_and(|s| !s.point_editable() && s.kind != Kind::Group) {
                self.set_status(self.t("pts.not_editable"));
            }
        }
    }

    /// The shape whose points are edited, as it lies on the page: the selected shape, or the
    /// picked member of the selected group.
    pub(crate) fn edit_target(&self) -> Option<Shape> {
        let s = self.selected_shape()?;
        let t = match (s.kind, self.pt_member) {
            (Kind::Group, Some(k)) => s.members().into_iter().nth(k)?,
            _ => s.clone(),
        };
        t.point_editable().then_some(t)
    }

    /// Give the edited shape new points (page); a member is written back into its group.
    pub(crate) fn set_target_points(&mut self, pts: &[shapes::P]) {
        let Some(id) = self.selected_shape().map(|s| s.id) else { return };
        let member = self.pt_member;
        let Some(s) = self.shapes.iter_mut().find(|s| s.id == id) else { return };
        match (s.kind, member) {
            (Kind::Group, Some(k)) => {
                let local: Vec<shapes::P> = pts.iter().map(|p| s.page_to_inner(*p)).collect();
                if let Some(c) = s.children.get_mut(k) {
                    c.set_edit_points(&local);
                }
                // An upright group fits its box to the members again.
                if s.angle.abs() < 1e-9 {
                    let mut n = Shape::group(s.id, s.members());
                    n.name = s.name.clone();
                    n.master = s.master.clone();
                    n.text = s.text.clone();
                    n.style = s.style.clone();
                    n.tb = s.tb.clone();
                    n.conn = s.conn.clone();
                    n.refp = s.refp;
                    *s = n;
                }
            }
            _ => s.set_edit_points(pts),
        }
    }

    /// Whether the edited shape is closed (a polygon keeps three points, a polyline two).
    fn target_min_points(t: &Shape) -> usize {
        match t.kind {
            Kind::Rect => 3,
            Kind::Poly if t.closed => 3,
            Kind::Poly => 2,
            // Lines and arcs keep all their points.
            _ => usize::MAX,
        }
    }

    /// Whether point `i` of the edited shape can be taken away.
    pub(crate) fn edit_point_removable(&self) -> bool {
        self.edit_target().is_some_and(|t| t.edit_points().len() > Self::target_min_points(&t))
    }

    /// The edit point under screen position `p`.
    pub(crate) fn edit_point_at(&self, center: (f32, f32), p: Pos2) -> Option<usize> {
        let t = self.edit_target()?;
        t.edit_points().iter().position(|q| {
            let s = self.canvas.view.to_screen(center, p32(*q));
            (s.0 - p.x).abs() <= GRAB_PX && (s.1 - p.y).abs() <= GRAB_PX
        })
    }

    /// The edge under screen position `p`: the point before it and the nearest point on it.
    pub(crate) fn edit_edge_at(&self, center: (f32, f32), p: Pos2) -> Option<(usize, shapes::P)> {
        let t = self.edit_target()?;
        let raw = self.canvas.view.to_page(center, (p.x, p.y));
        let raw = (f64::from(raw.0), f64::from(raw.1));
        let reach = f64::from(GRAB_PX / self.canvas.view.zoom.max(crate::page::ZOOM_MIN));
        t.edit_edges()
            .into_iter()
            .map(|(i, a, b)| (i, on_segment(raw, a, b)))
            .filter(|(_, q)| (q.0 - raw.0).hypot(q.1 - raw.1) <= reach)
            .min_by(|x, y| {
                let d = |q: shapes::P| (q.0 - raw.0).hypot(q.1 - raw.1);
                d(x.1).total_cmp(&d(y.1))
            })
    }

    /// Take the picked point away.
    pub(crate) fn delete_edit_point(&mut self) {
        let (Some(i), Some(t)) = (self.pt_sel, self.edit_target()) else { return };
        let mut pts = t.edit_points();
        if i >= pts.len() || pts.len() <= Self::target_min_points(&t) {
            self.set_status(self.t("pts.keep"));
            return;
        }
        self.remember();
        pts.remove(i);
        self.set_target_points(&pts);
        self.pt_sel = Some(i.min(pts.len().saturating_sub(1)));
    }

    /// Put a new point `p` on the edge after point `after`; it becomes the picked point.
    pub(crate) fn insert_edit_point(&mut self, after: usize, p: shapes::P) {
        let Some(t) = self.edit_target() else { return };
        if t.edit_edges().iter().all(|(i, ..)| *i != after) {
            return;
        }
        self.remember();
        let mut pts = t.edit_points();
        pts.insert(after + 1, p);
        self.set_target_points(&pts);
        self.pt_sel = Some(after + 1);
    }

    /// Where a dragged point goes: Shift or Ortho keep 90° (Shift 45°) and Polar its steps from
    /// the point before it.
    pub(crate) fn pt_constrain(&self, start: &[shapes::P], idx: usize, c: shapes::P, shift: bool) -> shapes::P {
        let before = if idx > 0 { start.get(idx - 1) } else { start.get(idx + 1) };
        let Some(b) = before.copied() else { return c };
        let step = if shift {
            45.0
        } else if self.toggles.contains("draw.ortho") {
            90.0
        } else if self.toggles.contains("draw.polar") {
            f64::from(self.polar_step.max(1))
        } else {
            return c;
        };
        let (dx, dy) = (c.0 - b.0, c.1 - b.1);
        let len = dx.hypot(dy);
        let ang = (dy.atan2(dx).to_degrees() / step).round() * step;
        let r = ang.to_radians();
        (b.0 + len * r.cos(), b.1 + len * r.sin())
    }

    /// Mouse work in Form bearbeiten. Returns true when it took the pointer.
    pub(crate) fn pts_tool_input(&mut self, ctx: &egui::Context, resp: &egui::Response, center: (f32, f32), press: Option<Pos2>, pointer: Option<Pos2>, raw: Option<shapes::P>) -> bool {
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(p) = press
            && let Some(i) = self.edit_point_at(center, p)
            && let Some(t) = self.edit_target()
        {
            self.pt_sel = Some(i);
            self.pt_focus = true;
            self.obj_drag = Some(crate::objects::ObjDrag::EditPt { idx: i, orig: self.shapes.clone(), start: t.edit_points() });
        } else if resp.clicked()
            && let Some(p) = pointer
        {
            if let Some(i) = self.edit_point_at(center, p) {
                self.pt_sel = Some(i);
                self.pt_focus = true;
            } else if let Some(r) = raw {
                self.pt_pick(r);
            }
        }
        resp.hovered()
    }

    /// A click on the page in Form bearbeiten: picks the shape (or the member of a group) there.
    pub(crate) fn pt_pick(&mut self, r: shapes::P) {
        let tol = f64::from(GRAB_PX / self.canvas.view.zoom.max(crate::page::ZOOM_MIN));
        let Some(id) = self.shapes_at(r).first().copied() else {
            self.sel.clear();
            self.pt_sel = None;
            self.pt_member = None;
            return;
        };
        let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() else { return };
        let member = if s.kind == Kind::Group { s.members().iter().position(|m| m.point_editable() && m.hit(r, tol)) } else { None };
        if self.sel != vec![id] || self.pt_member != member {
            self.sel = vec![id];
            self.pt_member = member;
            self.pt_sel = None;
        }
        if s.kind == Kind::Group && member.is_none() {
            self.set_status(self.t("pts.group"));
        } else if !s.point_editable() && s.kind != Kind::Group {
            self.set_status(self.t("pts.not_editable"));
        }
    }

    /// The points of the edited shape: small squares, the picked one red.
    pub(crate) fn paint_edit_points(&self, painter: &egui::Painter, center: (f32, f32)) {
        if !self.pts_tool {
            return;
        }
        let Some(t) = self.edit_target() else { return };
        let to = |p: shapes::P| {
            let s = self.canvas.view.to_screen(center, p32(p));
            pos2(s.0, s.1)
        };
        let blue = Color32::from_rgb(30, 120, 230);
        let outline: Vec<Pos2> = t.edit_points().into_iter().map(to).collect();
        let closed = matches!(t.kind, Kind::Rect) || (t.kind == Kind::Poly && t.closed);
        let mut line = outline.clone();
        if closed && let Some(f) = outline.first() {
            line.push(*f);
        }
        painter.extend(egui::Shape::dashed_line(&line, Stroke::new(1.0, blue), 4.0, 3.0));
        for (i, q) in outline.iter().enumerate() {
            let fill = if Some(i) == self.pt_sel { Color32::from_rgb(220, 30, 30) } else { Color32::WHITE };
            painter.rect(Rect::from_center_size(*q, vec2(8.0, 8.0)), 1.0, fill, Stroke::new(1.2, blue), StrokeKind::Middle);
        }
    }

    /// The menu of a point or an edge in Form bearbeiten; false when there is none.
    pub(crate) fn edit_point_menu(&mut self, ui: &mut Ui) -> bool {
        let Some(m) = self.pt_menu else { return false };
        let lang = self.lang;
        match m {
            PtMenu::Point(i) => {
                if ui.add_enabled(self.edit_point_removable(), egui::Button::new(tr(lang, "pts.delete"))).clicked() {
                    self.pt_sel = Some(i);
                    self.delete_edit_point();
                    ui.close();
                }
                if ui.button(tr(lang, "pts.round")).clicked() {
                    self.open_format(1);
                    ui.close();
                }
            }
            PtMenu::Edge(after, p) => {
                if ui.button(tr(lang, "pts.insert")).clicked() {
                    self.insert_edit_point(after, p);
                    ui.close();
                }
                if ui.button(tr(lang, "pts.round")).clicked() {
                    self.open_format(1);
                    ui.close();
                }
            }
        }
        true
    }

    /// The input bar while a point is picked: its place as X;Y or @dX;dY.
    pub(crate) fn pts_bar(&mut self, ui: &mut Ui) {
        if !self.pts_tool {
            return;
        }
        let lang = self.lang;
        let picked = self.pt_sel.and_then(|i| self.edit_target().and_then(|t| t.edit_points().get(i).copied()));
        let mut text = self.pt_input.clone();
        let mut enter = false;
        let mut finish = false;
        let focus = std::mem::take(&mut self.pt_focus);
        egui::Panel::top("sp_pts_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), crate::commands::icon("tool.edit_points"), rect, accent());
                ui.label(RichText::new(tr(lang, "tool.edit_points")).strong());
                ui.separator();
                match picked {
                    Some(p) => {
                        let num = |v: f32| crate::page::trim_num(v);
                        let shown = format!("{}; {}", num(self.page.show_coord(p.0 as f32, false)), num(self.page.show_coord(p.1 as f32, true)));
                        ui.label(format!("{} ({shown}):", tr(lang, "pts.prompt")));
                        let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0).hint_text(tr(lang, "pts.hint_input")));
                        if focus {
                            r.request_focus();
                        }
                        if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                            enter = true;
                        }
                        if ui.button(tr(lang, "dlg.ok")).clicked() {
                            enter = true;
                        }
                    }
                    None => {
                        ui.label(tr(lang, "pts.hint"));
                    }
                }
                if ui.button(tr(lang, "pts.finish")).clicked() {
                    finish = true;
                }
            });
        });
        self.pt_input = text;
        if enter {
            self.pt_enter();
        }
        if finish {
            self.set_draw_tool(None);
        }
    }

    /// Enter in the input bar: move the picked point to the typed place.
    pub(crate) fn pt_enter(&mut self) {
        let (Some(i), Some(t)) = (self.pt_sel, self.edit_target()) else { return };
        let german = self.lang == crate::Lang::De;
        let mut pts = t.edit_points();
        let Some(cur) = pts.get(i).copied() else { return };
        let p = &self.page;
        let to = match crate::clines::parse_second(&self.pt_input, german) {
            Some(crate::clines::Second::Point(x, y)) => (f64::from(p.from_shown(x, false)), f64::from(p.from_shown(y, true))),
            Some(crate::clines::Second::Rel(dx, dy)) => (cur.0 + f64::from(p.to_page(dx * p.unit.mm())), cur.1 + f64::from(p.to_page(dy * p.unit.mm()))),
            _ => {
                self.set_status(self.t("pts.need"));
                return;
            }
        };
        self.remember();
        pts[i] = to;
        self.set_target_points(&pts);
        self.pt_input.clear();
        self.pt_focus = true;
    }
}

#[cfg(test)]
mod tests {
    use crate::shapes::{Kind, Shape};
    use crate::{Lang, ShapeApp};

    #[test]
    fn edit_points_of_a_box_and_a_group_member() {
        let mut a = ShapeApp::new("t", Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 20.0)), false);
        let id = a.shapes[0].id;
        a.sel = vec![id];
        a.run("tool.edit_points");
        assert!(a.pts_tool);
        assert_eq!(a.edit_target().map(|t| t.edit_points().len()), Some(4));
        // Typed place for the picked point; the box became a polygon.
        a.pt_sel = Some(2);
        a.pt_input = "50;30".into();
        a.pt_enter();
        assert_eq!(a.shapes[0].kind, Kind::Poly);
        let p = a.shapes[0].edit_points()[2];
        assert!((p.0 - 50.0).abs() < 1e-3 && (p.1 - 30.0).abs() < 1e-3, "{p:?}");
        a.pt_input = "@-10;0".into();
        a.pt_enter();
        let p = a.shapes[0].edit_points()[2];
        assert!((p.0 - 40.0).abs() < 1e-3, "{p:?}");
        // Insert on the first edge, delete again, down to three; then no more.
        a.insert_edit_point(0, (20.0, -5.0));
        assert_eq!(a.shapes[0].edit_points().len(), 5);
        assert_eq!(a.pt_sel, Some(1));
        a.delete_edit_point();
        a.delete_edit_point();
        assert_eq!(a.shapes[0].edit_points().len(), 3);
        a.delete_edit_point();
        assert_eq!(a.shapes[0].edit_points().len(), 3, "a polygon keeps three points");
        a.undo();
        assert_eq!(a.shapes[0].edit_points().len(), 4);
        // A member of a group: its points change in the group.
        a.add_shape(Shape::poly(0, &[(100.0, 0.0), (120.0, 0.0), (120.0, 20.0)], true), false);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (130.0, 0.0), (140.0, 10.0)), false);
        a.sel = vec![a.shapes[1].id, a.shapes[2].id];
        a.group_selection();
        a.pt_pick((119.0, 1.0));
        assert_eq!(a.pt_member, Some(0), "the polygon in the group");
        let before = a.edit_target().map(|t| t.edit_points()).unwrap_or_default();
        let mut pts = before.clone();
        pts[2] = (125.0, 25.0);
        a.set_target_points(&pts);
        let after = a.edit_target().map(|t| t.edit_points()).unwrap_or_default();
        assert!((after[2].0 - 125.0).abs() < 1e-6 && (after[2].1 - 25.0).abs() < 1e-6, "{after:?}");
        assert!((after[0].0 - before[0].0).abs() < 1e-6);
        // Esc ends the mode.
        a.set_draw_tool(None);
        assert!(!a.pts_tool && a.pt_sel.is_none());
    }
}
