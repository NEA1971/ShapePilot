//! Members of groups: a group opens in place when one of its members is selected (or by
//! Gruppe öffnen), its members are then shapes of the page like any other; when it closes they
//! become one group again, its frame fitted around them.
//!
//! While a group is open, everything that leaves the page (saving, undo steps, exports, the page
//! list) sees it closed ([`ShapeApp::closed_shapes`]).

use std::collections::HashMap;

use crate::ShapeApp;
use crate::shapes::{self, Kind, Shape};
use crate::sheet::GroupSelect;

/// A group taken apart in place.
#[derive(Clone, Debug)]
pub(crate) struct OpenGroup {
    /// The group as it was (its own format, text, data … stay with it).
    pub group: Shape,
    /// The ids of its members on the page.
    pub members: Vec<u64>,
    /// Opened by Gruppe öffnen (the rest of the page pale, new shapes join); otherwise opened
    /// by selecting a member, and closed as soon as no member is selected.
    pub explicit: bool,
    /// The last id given out when it opened: newer shapes may join.
    pub mark: u64,
    /// Taken out by Aus Gruppe entfernen (never join again).
    pub out: Vec<u64>,
}

/// What became of a group when it closed.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Closed {
    /// No member left.
    Gone,
    /// One member left: it stays on its own.
    One(u64),
    Group(u64),
}

/// The members of `og` in `shapes`, in their order: its members, and newer shapes that lie
/// among them (made from members: grouped, combined …) or, when opened by Gruppe öffnen, all
/// newer shapes.
fn member_ids(og: &OpenGroup, shapes: &[Shape]) -> Vec<u64> {
    let pos: Vec<usize> = shapes.iter().enumerate().filter(|(_, s)| og.members.contains(&s.id)).map(|(i, _)| i).collect();
    let range = pos.first().copied().zip(pos.last().copied());
    shapes
        .iter()
        .enumerate()
        .filter(|(i, s)| {
            !og.out.contains(&s.id) && (og.members.contains(&s.id) || (s.id > og.mark && (og.explicit || range.is_some_and(|(a, b)| *i >= a && *i <= b))))
        })
        .map(|(_, s)| s.id)
        .collect()
}

/// Group `members` (on the page) as `old` again: its own properties stay, its frame fits the
/// members; a turned group keeps its turn.
pub(crate) fn regroup(old: &Shape, members: Vec<Shape>) -> Shape {
    let (pin, a) = (old.pin, old.angle);
    let turned = a.abs() > 1e-9;
    let ms: Vec<Shape> = members
        .into_iter()
        .map(|mut m| {
            if turned {
                m.turn_about(-a, pin);
            }
            m
        })
        .collect();
    let mut g = Shape::group(old.id, ms);
    if turned {
        g.turn_about(a, pin);
    }
    let mut out = old.clone();
    out.pin = g.pin;
    out.w = g.w;
    out.h = g.h;
    out.angle = g.angle;
    out.base = g.base;
    out.children = g.children;
    out
}

/// Close `og` in `shapes`: its members become the group again where the lowest of them lies;
/// connectors glued to members are glued to the group's points.
fn close_into(shapes: &mut Vec<Shape>, og: &OpenGroup) -> Closed {
    let ids = member_ids(og, shapes);
    match ids.as_slice() {
        [] => return Closed::Gone,
        [one] => return Closed::One(*one),
        _ => {}
    }
    let at = shapes.iter().position(|s| ids.contains(&s.id)).unwrap_or(0);
    let members: Vec<Shape> = shapes.iter().filter(|s| ids.contains(&s.id)).cloned().collect();
    shapes.retain(|s| !ids.contains(&s.id));
    let g = regroup(&og.group, members.clone());
    // The group's points: its own, then those of each member in turn.
    let mut offset: HashMap<u64, usize> = HashMap::new();
    let mut o = g.own_conn_points().len();
    for m in &members {
        offset.insert(m.id, o);
        o += m.conn_points().len();
    }
    for s in shapes.iter_mut() {
        let Some(l) = s.link.as_mut() else { continue };
        for end in [&mut l.begin, &mut l.end] {
            if let Some(gl) = end.as_mut()
                && gl.at.is_some()
                && offset.contains_key(&gl.shape)
                && let Some((_, q)) = crate::glue::glue_pos(&members, gl)
            {
                *gl = crate::glue::Glue::place(&g, q, gl.edge);
                continue;
            }
            if let Some(gl) = end.as_mut()
                && gl.line.is_none()
                && gl.on.is_none()
                && let Some(off) = offset.get(&gl.shape)
            {
                gl.point += off;
                gl.shape = og.group.id;
            }
        }
    }
    let id = g.id;
    shapes.insert(at.min(shapes.len()), g);
    Closed::Group(id)
}

/// Keep the group around `og` (if any) up to date after `og` closed as `res`.
fn after_close(outer: Option<&mut OpenGroup>, id: u64, res: Closed) {
    let Some(o) = outer else { return };
    match res {
        Closed::Gone => o.members.retain(|x| *x != id),
        Closed::One(m) => {
            o.members.retain(|x| *x != id);
            if !o.members.contains(&m) {
                o.members.push(m);
            }
        }
        Closed::Group(g) => {
            if !o.members.contains(&g) {
                o.members.push(g);
            }
        }
    }
}

impl ShapeApp {
    /// Whether shape `id` belongs to the innermost open group.
    pub(crate) fn in_open_group(&self, id: u64) -> bool {
        self.open_groups.last().is_some_and(|og| member_ids(og, &self.shapes).contains(&id))
    }

    /// The ids of the innermost open group's members.
    pub(crate) fn open_members(&self) -> Vec<u64> {
        self.open_groups.last().map(|og| member_ids(og, &self.shapes)).unwrap_or_default()
    }

    /// Open group `id` in place. `explicit`: Gruppe öffnen (the rest pale, new shapes join).
    pub(crate) fn open_group(&mut self, id: u64, explicit: bool) -> bool {
        if self.open_groups.len() >= 32 {
            return false;
        }
        // Drawn from its values: changes to its members would be gone at once.
        if self.shapes.iter().any(|s| s.id == id && (s.card.is_some() || s.solid.is_some() || s.is_pipe() || s.plan.as_ref().is_some_and(|p| p.what != crate::plan::What::Object))) {
            if explicit {
                self.set_status(self.t("grp.drawn"));
            }
            return false;
        }
        let Some(at) = self.shapes.iter().position(|s| s.id == id && s.kind == Kind::Group && !s.children.is_empty()) else {
            return false;
        };
        let g = self.shapes[at].clone();
        let mut members = g.members_full();
        // Members need ids of their own on the page.
        let top = members.iter().map(Shape::max_id).max().unwrap_or(0);
        self.next_id = self.next_id.max(top);
        let mut taken: std::collections::HashSet<u64> = self.shapes.iter().filter(|s| s.id != id).map(|s| s.id).collect();
        taken.insert(id);
        for m in &mut members {
            if !taken.insert(m.id) {
                m.id = self.new_id();
                taken.insert(m.id);
            }
        }
        // Connectors glued to the group's points: glued to the member that has the point.
        let own = g.own_conn_points().len();
        let mut ranges = Vec::new();
        let mut o = own;
        for m in &members {
            let n = m.conn_points().len();
            ranges.push((o, o + n, m.id));
            o += n;
        }
        for s in &mut self.shapes {
            let Some(l) = s.link.as_mut() else { continue };
            for end in [&mut l.begin, &mut l.end] {
                if let Some(gl) = end.as_mut()
                    && gl.shape == id
                    && gl.at.is_some()
                {
                    // At a place of the group: at the member whose outline is nearest.
                    if let Some((_, q)) = crate::glue::glue_pos(std::slice::from_ref(&g), gl)
                        && let Some(new) = crate::glue::place_near(members.iter(), q, gl.edge)
                    {
                        *gl = new;
                    }
                    continue;
                }
                if let Some(gl) = end.as_mut()
                    && gl.shape == id
                    && gl.line.is_none()
                    && gl.on.is_none()
                    && let Some((a, _, m)) = ranges.iter().find(|(a, b, _)| gl.point >= *a && gl.point < *b)
                {
                    gl.point -= a;
                    gl.shape = *m;
                }
            }
        }
        let ids: Vec<u64> = members.iter().map(|m| m.id).collect();
        self.shapes.splice(at..=at, members);
        self.open_groups.push(OpenGroup { group: g, members: ids, explicit, mark: self.next_id, out: Vec::new() });
        self.sel.retain(|x| *x != id);
        true
    }

    /// Close the innermost open group; selected members make the group selected.
    pub(crate) fn close_group(&mut self) {
        let Some(og) = self.open_groups.pop() else { return };
        let ids = member_ids(&og, &self.shapes);
        let had = self.sel.iter().any(|x| ids.contains(x));
        let res = close_into(&mut self.shapes, &og);
        after_close(self.open_groups.last_mut(), og.group.id, res);
        if let Closed::Group(g) = res {
            self.sel.retain(|x| !ids.contains(x));
            if had {
                self.sel.push(g);
            }
        }
        self.keep_selection_valid();
    }

    /// Close every open group.
    pub(crate) fn close_all_groups(&mut self) {
        while !self.open_groups.is_empty() {
            self.close_group();
        }
    }

    /// `shapes` (taken while the groups were open as they are now) with every open group closed.
    pub(crate) fn closed_form(&self, mut shapes: Vec<Shape>) -> Vec<Shape> {
        let mut stack = self.open_groups.clone();
        while let Some(og) = stack.pop() {
            let res = close_into(&mut shapes, &og);
            after_close(stack.last_mut(), og.group.id, res);
        }
        shapes
    }

    /// The page's shapes as saved: open groups closed.
    pub(crate) fn closed_shapes(&self) -> Vec<Shape> {
        if self.open_groups.is_empty() { self.shapes.clone() } else { self.closed_form(self.shapes.clone()) }
    }

    /// The shape a click or press at `r` is on, open groups taken into account: a shape outside
    /// the innermost open group closes it (an empty place too when `empty_closes`).
    pub(crate) fn pick_through_groups(&mut self, r: shapes::P, empty_closes: bool) -> Option<u64> {
        for _ in 0..64 {
            let hit = self.shape_at(r);
            if self.open_groups.is_empty() {
                return hit;
            }
            match hit {
                Some(h) if self.in_open_group(h) => return hit,
                None if !empty_closes => return None,
                _ => self.close_group(),
            }
        }
        self.shape_at(r)
    }

    /// The member of the innermost open group at `r`.
    fn member_at(&self, r: shapes::P) -> Option<u64> {
        let ids = self.open_members();
        let tol = self.pick_tol();
        self.shapes.iter().rev().find(|s| ids.contains(&s.id) && self.pickable(s) && s.hit(r, tol)).map(|s| s.id)
    }

    /// A click (or the start of a drag when `press`) on group `id` at `r`: by its behaviour the
    /// group opens and the member there is selected. Returns the member, or `None` when the
    /// group itself is meant.
    pub(crate) fn group_member_pick(&mut self, id: u64, r: shapes::P, press: bool) -> Option<u64> {
        let mut id = id;
        let mut picked = None;
        for depth in 0..32 {
            let Some(s) = self.shapes.iter().find(|s| s.id == id) else { break };
            if s.kind != Kind::Group || s.children.is_empty() {
                break;
            }
            let open = match s.behavior.group_select {
                GroupSelect::GroupOnly => false,
                GroupSelect::MembersFirst => true,
                // A second click on the selected group (not the start of moving it).
                GroupSelect::GroupFirst => depth == 0 && !press && self.sel == [id],
            };
            if !open || !self.open_group(id, false) {
                break;
            }
            match self.member_at(r) {
                Some(m) => {
                    picked = Some(m);
                    id = m;
                }
                None => {
                    // Between the members: the group itself.
                    self.close_group();
                    break;
                }
            }
        }
        picked
    }

    /// Every frame: a group opened by selecting a member closes when none is selected any more.
    pub(crate) fn tidy_open_groups(&mut self) {
        if self.obj_drag.is_some() || self.text_edit.is_some() {
            return;
        }
        while let Some(og) = self.open_groups.last() {
            if og.explicit {
                break;
            }
            let ids = member_ids(og, &self.shapes);
            if self.sel.iter().any(|x| ids.contains(x)) {
                break;
            }
            self.close_group();
        }
    }

    /// Gruppe öffnen: the one selected group, in place; the rest of the page pale.
    pub(crate) fn open_selected_group(&mut self) {
        let id = match self.sel.as_slice() {
            [id] if self.shapes.iter().any(|s| s.id == *id && s.kind == Kind::Group && !s.children.is_empty()) => *id,
            _ => {
                self.set_status(self.t("grp.need_one_group"));
                return;
            }
        };
        self.finish_text_edit();
        if self.open_group(id, true) {
            self.sel.clear();
            self.set_status(self.t("grp.opened"));
        }
    }

    /// Gruppe schließen.
    pub(crate) fn close_group_cmd(&mut self) {
        if self.open_groups.is_empty() {
            return;
        }
        self.finish_text_edit();
        self.close_group();
    }

    /// Aus Gruppe entfernen: the selected members leave their group and stay on the page above
    /// it; a group left with one member dissolves.
    pub(crate) fn remove_from_group(&mut self) {
        let members = self.open_members();
        let picked: Vec<u64> = self.sel.iter().copied().filter(|x| members.contains(x)).collect();
        if picked.is_empty() {
            self.set_status(self.t("grp.no_member"));
            return;
        }
        self.finish_text_edit();
        self.remember();
        if let Some(og) = self.open_groups.last_mut() {
            og.members.retain(|x| !picked.contains(x));
            og.out.extend(picked.iter().copied());
        }
        self.close_group();
        self.sel = picked;
        self.keep_selection_valid();
    }

    /// The pale page and the dashed frame of the innermost open group.
    pub(crate) fn paint_open_group(&self, painter: &egui::Painter, center: (f32, f32)) {
        let Some(og) = self.open_groups.last() else { return };
        let ids = member_ids(og, &self.shapes);
        let mut b: Option<(f64, f64, f64, f64)> = None;
        for s in self.shapes.iter().filter(|s| ids.contains(&s.id)) {
            let q = s.bounds();
            b = Some(b.map_or(q, |o| (o.0.min(q.0), o.1.min(q.1), o.2.max(q.2), o.3.max(q.3))));
        }
        let Some((x0, y0, x1, y1)) = b else { return };
        let v = self.canvas.view;
        let to = |x: f64, y: f64| {
            let s = v.to_screen(center, (x as f32, y as f32));
            egui::pos2(s.0, s.1)
        };
        let r = egui::Rect::from_two_pos(to(x0, y0), to(x1, y1)).expand(4.0);
        let ring = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
        painter.extend(egui::Shape::dashed_line(&ring, egui::Stroke::new(1.2, egui::Color32::from_rgb(90, 110, 140)), 6.0, 4.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glue::{Glue, Link};

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", crate::Lang::De);
        a.canvas.view = crate::page::View { center: (50.0, 50.0), zoom: 4.0, turn: 0 };
        let r1 = Shape::from_drag(1, Kind::Rect, (10.0, 10.0), (30.0, 20.0));
        let mut r2 = Shape::from_drag(2, Kind::Ellipse, (40.0, 10.0), (60.0, 30.0));
        r2.name = Some("Kreis".into());
        let mut g = Shape::group(3, vec![r1, r2]);
        g.text = "Gruppe".into();
        let other = Shape::from_drag(4, Kind::Rect, (100.0, 100.0), (120.0, 120.0));
        a.shapes = vec![g, other];
        a.next_id = 4;
        a
    }

    #[test]
    fn a_group_opens_and_closes_without_losing_anything() {
        let mut a = app();
        let before = a.shapes.clone();
        assert!(a.open_group(3, false));
        assert_eq!(a.shapes.len(), 3, "two members and the other shape");
        assert!(a.shapes.iter().any(|s| s.name.as_deref() == Some("Kreis")), "members keep their names");
        assert_eq!(a.closed_shapes(), before, "seen from outside the page is unchanged");
        a.close_group();
        assert_eq!(a.shapes, before);
    }

    #[test]
    fn a_moved_member_fits_the_group_and_undo_sees_it_closed() {
        let mut a = app();
        a.open_group(3, false);
        a.sel = vec![1];
        a.remember();
        if let Some(s) = a.shapes.iter_mut().find(|s| s.id == 1) {
            s.shift((-5.0, 0.0));
        }
        a.close_group();
        let g = a.shapes.iter().find(|s| s.id == 3).unwrap_or_else(|| panic!("group"));
        let (x0, ..) = g.bounds();
        assert!((x0 - 5.0).abs() < 1e-9, "the frame follows the member: {x0}");
        assert_eq!(g.text, "Gruppe", "the group keeps its own text");
        assert_eq!(a.sel, vec![3], "a selected member makes the group selected");
        a.undo();
        let g = a.shapes.iter().find(|s| s.id == 3).unwrap_or_else(|| panic!("group after undo"));
        assert!((g.bounds().0 - 10.0).abs() < 1e-9);
    }

    #[test]
    fn second_click_selects_the_member_and_leaving_closes() {
        let mut a = app();
        a.sel = vec![3];
        let m = a.group_member_pick(3, (15.0, 15.0), false);
        assert_eq!(m, Some(1));
        a.sel = vec![1];
        a.tidy_open_groups();
        assert_eq!(a.open_groups.len(), 1, "stays open while a member is selected");
        a.sel = vec![4];
        a.tidy_open_groups();
        assert!(a.open_groups.is_empty(), "closes when something else is selected");
        assert!(a.shapes.iter().any(|s| s.id == 3 && s.kind == Kind::Group));
        // Group only: never opens.
        if let Some(g) = a.shapes.iter_mut().find(|s| s.id == 3) {
            g.behavior.group_select = GroupSelect::GroupOnly;
        }
        a.sel = vec![3];
        assert_eq!(a.group_member_pick(3, (15.0, 15.0), false), None);
        // Members first: the first click already picks the member.
        if let Some(g) = a.shapes.iter_mut().find(|s| s.id == 3) {
            g.behavior.group_select = GroupSelect::MembersFirst;
        }
        a.sel.clear();
        assert_eq!(a.group_member_pick(3, (50.0, 20.0), false), Some(2));
    }

    #[test]
    fn remove_from_group_and_dissolve() {
        let mut a = app();
        a.open_group(3, false);
        a.sel = vec![2];
        a.remove_from_group();
        assert!(a.open_groups.is_empty());
        assert_eq!(a.sel, vec![2]);
        assert!(a.shapes.iter().any(|s| s.id == 2 && s.kind == Kind::Ellipse), "on its own on the page");
        assert!(!a.shapes.iter().any(|s| s.id == 3), "one member left: the group dissolves");
        assert!(a.shapes.iter().any(|s| s.id == 1 && s.kind == Kind::Rect));
    }

    #[test]
    fn connectors_stay_glued_to_the_member() {
        let mut a = app();
        let g = a.shapes[0].clone();
        let pts = g.conn_points();
        let own = g.own_conn_points().len();
        let n1 = g.children[0].conn_points().len();
        // Glued to the first point of the second member.
        let idx = own + n1;
        let mut c = Shape::poly(9, &[pts[idx], (200.0, 200.0)], false);
        c.link = Some(Link { begin: Some(Glue::point(3, idx)), ..Link::default() });
        a.shapes.push(c);
        a.next_id = 9;
        a.open_group(3, false);
        let gl = a.shapes.iter().find(|s| s.id == 9).and_then(|s| s.link.as_ref()).and_then(|l| l.begin.clone()).unwrap_or_else(|| panic!("glue"));
        assert_eq!((gl.shape, gl.point), (2, 0), "glued to the member while open");
        a.close_group();
        let gl = a.shapes.iter().find(|s| s.id == 9).and_then(|s| s.link.as_ref()).and_then(|l| l.begin.clone()).unwrap_or_else(|| panic!("glue"));
        assert_eq!((gl.shape, gl.point), (3, idx), "and to the group again");
    }

    #[test]
    fn a_box_can_be_handled_as_a_line() {
        let mut s = Shape::from_drag(1, Kind::Rect, (0.0, 0.0), (20.0, 4.0));
        s.behavior.as_line = Some(true);
        let h = s.handles(5.0);
        assert_eq!(h.len(), 2);
        s.move_end(1, (0.0, 22.0));
        assert_eq!(s.kind, Kind::Rect, "stays a box");
        assert!((s.angle - 90.0).abs() < 1e-6 && (s.w - 20.0).abs() < 1e-6 && (s.h - 4.0).abs() < 1e-9);
    }
}
