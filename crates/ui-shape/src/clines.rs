//! Construction lines: the tools that make them (two points, point and angle, horizontal,
//! vertical, parallel at a distance, bisector), the input bar above the drawing, and painting.

use egui::{Color32, Key, Pos2, Rect, RichText, Shape, Stroke, Ui, pos2, vec2};

use crate::canvas::{Drag, Sel};
use crate::page::{self, CLine};
use crate::widgets::accent;
use crate::{ShapeApp, icons, tr};

/// Pick distance for lines in screen points.
const PICK_PX: f32 = 5.0;

/// The construction line tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClTool {
    TwoPoints,
    Angle,
    Horizontal,
    Vertical,
    Parallel,
    Bisector,
}

impl ClTool {
    pub const ALL: [ClTool; 6] = [ClTool::TwoPoints, ClTool::Angle, ClTool::Horizontal, ClTool::Vertical, ClTool::Parallel, ClTool::Bisector];

    /// The command that starts the tool.
    pub fn cmd(self) -> &'static str {
        match self {
            ClTool::TwoPoints => "cline.two_points",
            ClTool::Angle => "cline.angle",
            ClTool::Horizontal => "cline.horizontal",
            ClTool::Vertical => "cline.vertical",
            ClTool::Parallel => "cline.parallel",
            ClTool::Bisector => "cline.bisector",
        }
    }

    pub fn from_cmd(id: &str) -> Option<ClTool> {
        ClTool::ALL.into_iter().find(|t| t.cmd() == id)
    }

    /// Whether the tool starts by picking a line instead of a point.
    fn picks(self) -> bool {
        matches!(self, ClTool::Parallel | ClTool::Bisector)
    }
}

/// A construction line tool at work.
#[derive(Clone, Debug, PartialEq)]
pub struct ClDraft {
    pub tool: ClTool,
    /// First point (two points, point and angle).
    pub first: Option<(f32, f32)>,
    /// Picked line (parallel, bisector).
    pub reference: Option<CLine>,
    /// The input bar text.
    pub input: String,
    /// Put the keyboard focus into the input bar next frame.
    pub focus: bool,
}

impl ClDraft {
    pub fn new(tool: ClTool) -> ClDraft {
        ClDraft { tool, first: None, reference: None, input: String::new(), focus: true }
    }

    /// Text id of the prompt for the current step.
    pub fn prompt(&self) -> &'static str {
        match self.tool {
            ClTool::TwoPoints if self.first.is_none() => "cl.p1",
            ClTool::TwoPoints => "cl.p2",
            ClTool::Angle if self.first.is_none() => "cl.point",
            ClTool::Angle => "cl.angle",
            ClTool::Horizontal | ClTool::Vertical => "cl.point",
            ClTool::Parallel if self.reference.is_none() => "cl.pick_line",
            ClTool::Parallel => "cl.offset",
            ClTool::Bisector if self.reference.is_none() => "cl.pick_first",
            ClTool::Bisector => "cl.pick_second",
        }
    }

    /// Whether the next click picks a line.
    pub fn wants_line(&self) -> bool {
        self.tool.picks() && (self.tool == ClTool::Bisector || self.reference.is_none())
    }
}

/// What was typed for the second point of a line through two points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Second {
    /// X;Y.
    Point(f32, f32),
    /// @dX;dY, relative to the first point.
    Rel(f32, f32),
    /// <Winkel, from the X axis counter-clockwise.
    Angle(f32),
}

/// Read "X;Y", "@dX;dY" or "<Winkel"; `None` when it is none of them.
pub fn parse_second(text: &str, german: bool) -> Option<Second> {
    let t = text.trim();
    if let Some(rest) = t.strip_prefix('<') {
        let nums = page::parse_numbers(rest, german)?;
        return match nums.as_slice() {
            [a] => Some(Second::Angle(*a)),
            _ => None,
        };
    }
    let (rel, rest) = match t.strip_prefix('@') {
        Some(r) => (true, r),
        None => (false, t),
    };
    match page::parse_numbers(rest, german)?.as_slice() {
        [x, y] if rel => Some(Second::Rel(*x, *y)),
        [x, y] => Some(Second::Point(*x, *y)),
        _ => None,
    }
}

fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

impl ShapeApp {
    /// Start a construction line tool.
    pub(crate) fn start_cline_tool(&mut self, tool: ClTool) {
        let mut d = ClDraft::new(tool);
        if tool == ClTool::Angle {
            d.input = page::trim_num(self.canvas.last_angle);
        }
        self.canvas.tool = Some(d);
        self.canvas.selected = None;
        self.toggles.insert("view.clines".to_string());
    }

    /// End the construction line tool.
    pub(crate) fn end_cline_tool(&mut self) {
        self.canvas.tool = None;
    }

    fn add_cline(&mut self, l: CLine) {
        if l.point.0.is_finite() && l.point.1.is_finite() && self.page.clines.len() < 500 {
            self.page.clines.push(l);
            self.toggles.insert("view.clines".to_string());
        }
    }

    /// The tool got a point (clicked or typed), in page mm.
    pub(crate) fn cl_point(&mut self, p: (f32, f32)) {
        let Some(mut d) = self.canvas.tool.take() else { return };
        let mut made = None;
        match d.tool {
            ClTool::TwoPoints => match d.first {
                None => d.first = Some(p),
                Some(a) => {
                    if let Some(l) = CLine::through(a, p) {
                        made = Some(l);
                        d.first = None;
                    }
                }
            },
            ClTool::Angle => match d.first {
                None => d.first = Some(p),
                Some(a) => {
                    if let Some(l) = CLine::through(a, p) {
                        made = Some(l);
                        d.first = None;
                    }
                }
            },
            ClTool::Horizontal => made = Some(CLine::new(p, 0.0)),
            ClTool::Vertical => made = Some(CLine::new(p, 90.0)),
            ClTool::Parallel => {
                if let Some(r) = d.reference.take() {
                    made = Some(r.offset(r.distance(p)));
                }
            }
            ClTool::Bisector => {}
        }
        if let Some(l) = made {
            if d.tool == ClTool::Angle {
                self.canvas.last_angle = l.angle;
                d.input = page::trim_num(l.angle);
            } else {
                d.input.clear();
            }
            self.add_cline(l);
        } else if d.tool != ClTool::Angle || d.first.is_none() {
            d.input.clear();
        }
        d.focus = true;
        self.canvas.tool = Some(d);
    }

    /// The tool got a line (picked), with the pointer position.
    pub(crate) fn cl_pick(&mut self, line: Option<CLine>, at: (f32, f32)) {
        let Some(mut d) = self.canvas.tool.take() else { return };
        match (d.tool, d.reference, line) {
            (ClTool::Parallel, None, Some(l)) | (ClTool::Bisector, None, Some(l)) => d.reference = Some(l),
            (ClTool::Bisector, Some(a), Some(b)) => {
                self.add_cline(page::bisector(&a, &b, at));
                d.reference = None;
            }
            (_, _, None) => self.set_status(tr(self.lang, "cl.no_line")),
            _ => {}
        }
        d.focus = true;
        self.canvas.tool = Some(d);
    }

    /// The line through the first point and what is typed in the bar (second point, relative
    /// point or angle).
    fn second_line(&self, a: (f32, f32), typed: Second) -> Option<CLine> {
        let p = &self.page;
        match typed {
            Second::Angle(w) => Some(CLine::new(a, w)),
            Second::Point(x, y) => CLine::through(a, (p.from_shown(x, false), p.from_shown(y, true))),
            Second::Rel(dx, dy) => CLine::through(a, (a.0 + p.to_page(dx * p.unit.mm()), a.1 + p.to_page(dy * p.unit.mm()))),
        }
    }

    /// Enter in the input bar: take the typed point, angle or distance.
    pub(crate) fn cl_enter(&mut self) {
        let Some(d) = self.canvas.tool.clone() else { return };
        let german = self.lang == crate::Lang::De;
        if let (ClTool::TwoPoints, Some(a)) = (d.tool, d.first) {
            match parse_second(&d.input, german).and_then(|t| self.second_line(a, t)) {
                Some(l) => {
                    self.add_cline(l);
                    if let Some(t) = self.canvas.tool.as_mut() {
                        t.first = None;
                        t.input.clear();
                        t.focus = true;
                    }
                }
                None => self.set_status(tr(self.lang, "cl.need_second")),
            }
            return;
        }
        let Some(nums) = page::parse_numbers(&d.input, german) else {
            self.set_status(tr(self.lang, "cl.bad_input"));
            return;
        };
        match (d.tool, d.first, d.reference) {
            (ClTool::Angle, Some(a), _) => {
                let [angle] = *nums.as_slice() else {
                    self.set_status(tr(self.lang, "cl.need_angle"));
                    return;
                };
                let l = CLine::new(a, angle);
                self.canvas.last_angle = l.angle;
                self.add_cline(l);
                if let Some(t) = self.canvas.tool.as_mut() {
                    t.first = None;
                    t.input = page::trim_num(l.angle);
                    t.focus = true;
                }
            }
            (ClTool::Parallel, _, Some(r)) => {
                let [dist] = *nums.as_slice() else {
                    self.set_status(tr(self.lang, "cl.need_distance"));
                    return;
                };
                // The side the pointer is on (left when unknown).
                let side = self.canvas.cursor.map_or(1.0, |c| if r.distance(c) < 0.0 { -1.0 } else { 1.0 });
                let page_dist = self.page.to_page(dist.abs() * self.page.unit.mm());
                self.add_cline(r.offset(side * page_dist));
                if let Some(t) = self.canvas.tool.as_mut() {
                    t.reference = None;
                    t.input.clear();
                    t.focus = true;
                }
            }
            _ if d.wants_line() => self.set_status(tr(self.lang, "cl.no_line")),
            _ => {
                let [x, y] = *nums.as_slice() else {
                    self.set_status(tr(self.lang, "cl.need_point"));
                    return;
                };
                let p = (self.page.from_shown(x, false), self.page.from_shown(y, true));
                self.cl_point(p);
            }
        }
    }

    /// The construction line within pick distance of screen position `p`.
    pub(crate) fn cline_at(&self, center: (f32, f32), p: Pos2) -> Option<usize> {
        if !self.toggles.contains("view.clines") {
            return None;
        }
        let v = &self.canvas.view;
        let q = v.to_page(center, (p.x, p.y));
        let reach = PICK_PX / v.zoom.max(page::ZOOM_MIN);
        self.page
            .clines
            .iter()
            .enumerate()
            .map(|(i, l)| (i, l.distance(q).abs()))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// The construction line or guide under screen position `p`, as a line.
    pub(crate) fn line_ref_at(&self, center: (f32, f32), p: Pos2) -> Option<CLine> {
        if let Some(i) = self.cline_at(center, p) {
            return self.page.clines.get(i).copied();
        }
        let v = &self.canvas.view;
        let q = v.to_page(center, (p.x, p.y));
        let reach = PICK_PX / v.zoom.max(page::ZOOM_MIN);
        self.guide_positions()
            .into_iter()
            .map(|(vertical, pos)| CLine::of_guide(&page::Guide { vertical, pos }))
            .find(|l| l.distance(q).abs() <= reach)
    }

    /// Visible lines to snap to (construction lines and guides), without the one being dragged.
    pub(crate) fn snap_lines(&self) -> Vec<CLine> {
        let mut out = Vec::new();
        if self.toggles.contains("view.clines") {
            let skip = match self.canvas.drag {
                Drag::CLine { index, .. } => Some(index),
                _ => None,
            };
            out.extend(self.page.clines.iter().enumerate().filter(|(i, _)| Some(*i) != skip).map(|(_, l)| *l));
        }
        out.extend(self.guide_positions().into_iter().map(|(vertical, pos)| CLine::of_guide(&page::Guide { vertical, pos })));
        out
    }

    /// Snap to intersections and construction lines (before the per-axis snapping).
    pub(crate) fn snap_to_lines(&self, raw: (f32, f32), reach: f32) -> Option<(f32, f32)> {
        let lines = self.snap_lines();
        let dist = |p: (f32, f32)| (p.0 - raw.0).hypot(p.1 - raw.1);
        if self.toggles.contains("snap.to_intersections") && lines.len() <= 300 {
            let mut best: Option<((f32, f32), f32)> = None;
            for (i, a) in lines.iter().enumerate() {
                // Only lines near the pointer can give a near intersection.
                if a.distance(raw).abs() > reach {
                    continue;
                }
                for b in lines.iter().skip(i + 1) {
                    if b.distance(raw).abs() > reach {
                        continue;
                    }
                    if let Some(p) = a.intersect(b) {
                        let d = dist(p);
                        if d <= reach && best.is_none_or(|(_, bd)| d < bd) {
                            best = Some((p, d));
                        }
                    }
                }
            }
            if let Some((p, _)) = best {
                return Some(p);
            }
        }
        if self.toggles.contains("snap.to_clines") && self.toggles.contains("view.clines") {
            let skip = match self.canvas.drag {
                Drag::CLine { index, .. } => Some(index),
                _ => None,
            };
            return self
                .page
                .clines
                .iter()
                .enumerate()
                .filter(|(i, _)| Some(*i) != skip)
                .map(|(_, l)| (l.project(raw), l.distance(raw).abs()))
                .filter(|(_, d)| *d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(p, _)| p);
        }
        None
    }

    /// Finish dragging a construction line: move it, or delete it when dropped off the canvas.
    pub(crate) fn finish_cline_drag(&mut self, on_canvas: bool) {
        if let Drag::CLine { index, point } = self.canvas.drag
            && index < self.page.clines.len()
        {
            if on_canvas {
                self.page.clines[index].point = point;
            } else {
                self.delete_sel(Sel::CLine(index));
            }
        }
        self.canvas.drag = Drag::None;
    }

    /// The line the tool would make now (preview).
    fn cl_preview(&self) -> Option<CLine> {
        let d = self.canvas.tool.as_ref()?;
        let c = self.canvas.cursor;
        let german = self.lang == crate::Lang::De;
        let typed = page::parse_numbers(&d.input, german).filter(|n| n.len() == 1).map(|n| n[0]);
        match d.tool {
            ClTool::TwoPoints => {
                let a = d.first?;
                match parse_second(&d.input, german) {
                    Some(t) => self.second_line(a, t),
                    None => CLine::through(a, c?),
                }
            }
            ClTool::Angle => {
                let a = d.first?;
                match typed {
                    Some(angle) => Some(CLine::new(a, angle)),
                    None => CLine::through(a, c?),
                }
            }
            ClTool::Horizontal => Some(CLine::new(c?, 0.0)),
            ClTool::Vertical => Some(CLine::new(c?, 90.0)),
            ClTool::Parallel => {
                let r = d.reference?;
                let c = c?;
                match typed {
                    Some(dist) => {
                        let side = if r.distance(c) < 0.0 { -1.0 } else { 1.0 };
                        Some(r.offset(side * self.page.to_page(dist.abs() * self.page.unit.mm())))
                    }
                    None => Some(r.offset(r.distance(c))),
                }
            }
            ClTool::Bisector => Some(page::bisector(&d.reference?, &self.canvas.hover_line?, c?)),
        }
    }

    /// One endless line across the canvas, dash-dotted.
    fn paint_line(&self, painter: &egui::Painter, canvas: Rect, center: (f32, f32), l: &CLine, stroke: Stroke, dashed: bool) {
        let v = &self.canvas.view;
        let mid = v.to_page(center, center);
        let foot = l.project(mid);
        let s = v.to_screen(center, foot);
        let (c, sn) = l.dir();
        let len = canvas.width().hypot(canvas.height());
        let d = vec2(c, -sn) * len;
        let p = pos2(s.0, s.1);
        let pts = [p - d, p + d];
        if dashed {
            painter.extend(Shape::dashed_line_with_offset(&pts, stroke, &[12.0, 2.0], &[3.0, 3.0], 0.0));
        } else {
            painter.line_segment(pts, stroke);
        }
    }

    /// Construction lines, the one being dragged, the tool preview and the picked reference.
    pub(crate) fn paint_clines(&self, painter: &egui::Painter, canvas: Rect, center: (f32, f32)) {
        let color = c32(self.page.cline_color);
        if self.toggles.contains("view.clines") {
            for (i, l) in self.page.clines.iter().enumerate() {
                if let Drag::CLine { index, .. } = self.canvas.drag
                    && index == i
                {
                    continue;
                }
                let w = if self.canvas.selected == Some(Sel::CLine(i)) { 2.5 } else { 1.0 };
                self.paint_line(painter, canvas, center, l, Stroke::new(w, color), true);
            }
        }
        if let Drag::CLine { index, point } = self.canvas.drag
            && let Some(l) = self.page.clines.get(index)
        {
            let moved = CLine { point, angle: l.angle };
            self.paint_line(painter, canvas, center, &moved, Stroke::new(1.5, accent()), true);
        }
        let Some(d) = &self.canvas.tool else { return };
        let mark = Stroke::new(2.0, accent());
        if let Some(r) = d.reference {
            self.paint_line(painter, canvas, center, &r, Stroke::new(3.0, accent().gamma_multiply(0.45)), false);
        }
        if d.wants_line()
            && let Some(h) = self.canvas.hover_line
        {
            self.paint_line(painter, canvas, center, &h, Stroke::new(3.0, accent().gamma_multiply(0.3)), false);
        }
        if let Some(l) = self.cl_preview() {
            self.paint_line(painter, canvas, center, &l, Stroke::new(1.5, accent()), true);
        }
        if let Some(a) = d.first {
            let s = self.canvas.view.to_screen(center, a);
            painter.circle_stroke(pos2(s.0, s.1), 4.0, mark);
        }
    }

    /// The input bar above the drawing while a construction line tool is at work.
    pub(crate) fn cline_bar(&mut self, ui: &mut Ui) {
        // The command line takes the input of the tools started in it.
        if self.cmd_leads() {
            return;
        }
        let Some(d) = self.canvas.tool.clone() else { return };
        let lang = self.lang;
        let mut enter = false;
        let mut finish = false;
        let mut text = d.input.clone();
        egui::Panel::top("sp_cline_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let icon = crate::commands::icon(d.tool.cmd());
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), icon, rect, accent());
                ui.label(RichText::new(tr(lang, d.tool.cmd())).strong());
                ui.separator();
                ui.label(tr(lang, d.prompt()));
                let r = ui.add(egui::TextEdit::singleline(&mut text).desired_width(150.0).hint_text(tr(lang, "cl.hint")));
                if d.focus {
                    r.request_focus();
                }
                if r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    enter = true;
                }
                if ui.button(tr(lang, "dlg.ok")).clicked() {
                    enter = true;
                }
                if ui.button(tr(lang, "cl.finish")).clicked() {
                    finish = true;
                }
                ui.label(RichText::new(tr(lang, "cl.esc")).weak().small());
            });
        });
        if let Some(t) = self.canvas.tool.as_mut() {
            t.input = text;
            t.focus = false;
        }
        if enter {
            self.cl_enter();
            if let Some(t) = self.canvas.tool.as_mut() {
                t.focus = true;
            }
        }
        if finish {
            self.end_cline_tool();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::page::View;

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.canvas.view = View { center: (100.0, 100.0), zoom: 4.0, turn: 0 };
        a.canvas.center = (400.0, 300.0);
        a
    }

    #[test]
    fn two_points_and_repeat() {
        let mut a = app();
        a.run("cline.two_points");
        a.cl_point((0.0, 0.0));
        assert!(a.page.clines.is_empty());
        a.cl_point((10.0, 10.0));
        assert_eq!(a.page.clines.len(), 1);
        assert!((a.page.clines[0].angle - 45.0).abs() < 1e-3);
        // The tool stays for the next line.
        assert_eq!(a.canvas.tool.as_ref().map(|d| d.first), Some(None));
    }

    #[test]
    fn point_and_typed_angle() {
        let mut a = app();
        a.run("cline.angle");
        a.canvas.tool.as_mut().unwrap().input = "10;20".into();
        a.cl_enter();
        assert_eq!(a.canvas.tool.as_ref().unwrap().first, Some((10.0, 20.0)));
        a.canvas.tool.as_mut().unwrap().input = "30°".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 1);
        assert!((a.page.clines[0].angle - 30.0).abs() < 1e-4);
        assert_eq!(a.page.clines[0].point, (10.0, 20.0));
        // Wrong input does not add anything.
        a.canvas.tool.as_mut().unwrap().input = "abc".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 1);
    }

    #[test]
    fn second_point_typed_as_point_relative_or_angle() {
        assert_eq!(parse_second("<45", true), Some(Second::Angle(45.0)));
        assert_eq!(parse_second(" @10;-5 ", true), Some(Second::Rel(10.0, -5.0)));
        assert_eq!(parse_second("2,5;3", true), Some(Second::Point(2.5, 3.0)));
        assert_eq!(parse_second("<", true), None);
        assert_eq!(parse_second("@1", true), None);
        let mut a = app();
        a.run("cline.two_points");
        a.cl_point((10.0, 10.0));
        a.canvas.tool.as_mut().unwrap().input = "<45".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 1);
        assert!((a.page.clines[0].angle - 45.0).abs() < 1e-3);
        assert_eq!(a.page.clines[0].point, (10.0, 10.0));
        assert_eq!(a.canvas.tool.as_ref().map(|d| d.first), Some(None), "ready for the next line");
        a.cl_point((10.0, 10.0));
        a.canvas.tool.as_mut().unwrap().input = "@0;20".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 2);
        assert!((a.page.clines[1].angle - 90.0).abs() < 1e-3);
        a.cl_point((0.0, 0.0));
        a.canvas.tool.as_mut().unwrap().input = "abc".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 2, "wrong input adds nothing");
    }

    #[test]
    fn horizontal_vertical_parallel_bisector() {
        let mut a = app();
        a.run("cline.horizontal");
        a.cl_point((0.0, 5.0));
        a.run("cline.vertical");
        a.cl_point((3.0, 0.0));
        assert_eq!(a.page.clines.len(), 2);
        a.run("cline.parallel");
        a.cl_pick(Some(a.page.clines[0]), (0.0, 0.0));
        a.canvas.cursor = Some((50.0, 1.0));
        a.canvas.tool.as_mut().unwrap().input = "2".into();
        a.cl_enter();
        assert_eq!(a.page.clines.len(), 3);
        // Below the line, because the pointer is below it.
        assert!(a.page.clines[2].distance((0.0, 3.0)).abs() < 1e-4);
        a.run("cline.bisector");
        let (h, v) = (a.page.clines[0], a.page.clines[1]);
        a.cl_pick(Some(h), (0.0, 0.0));
        a.cl_pick(Some(v), (8.0, 10.0));
        assert_eq!(a.page.clines.len(), 4);
        assert!((a.page.clines[3].angle - 45.0).abs() < 1e-3);
    }

    #[test]
    fn snaps_to_intersections_and_lines() {
        let mut a = app();
        a.page.clines.push(CLine::new((0.0, 50.0), 0.0));
        a.page.clines.push(CLine::new((40.0, 0.0), 60.0));
        let x = a.page.clines[0].intersect(&a.page.clines[1]).unwrap();
        let ((sx, sy), f) = a.snap((x.0 + 1.0, x.1 - 1.0));
        assert!(f.0 && f.1);
        assert!((sx - x.0).abs() < 1e-3 && (sy - x.1).abs() < 1e-3);
        // Far from the intersection: onto the line.
        a.toggles.remove("snap.to_grid");
        a.toggles.remove("snap.to_ruler");
        let ((_, sy), _) = a.snap((150.0, 51.0));
        assert!((sy - 50.0).abs() < 1e-3);
    }

    #[test]
    fn drag_moves_or_deletes() {
        let mut a = app();
        a.page.clines.push(CLine::new((0.0, 0.0), 30.0));
        a.canvas.selected = Some(Sel::CLine(0));
        a.canvas.drag = Drag::CLine { index: 0, point: (5.0, 5.0) };
        a.finish_cline_drag(true);
        assert_eq!(a.page.clines[0].point, (5.0, 5.0));
        a.canvas.drag = Drag::CLine { index: 0, point: (5.0, 5.0) };
        a.finish_cline_drag(false);
        assert!(a.page.clines.is_empty());
        assert_eq!(a.canvas.selected, None);
    }
}
