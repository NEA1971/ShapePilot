//! The CAD editing tools (1.22.1): parallel copies, trim, extend, round and cut off corners. Each
//! works out what a click would do as a [`Plan`], shows it under the pointer, and carries it out.

use egui::{Color32, CursorIcon, Key, Modifiers, Pos2, RichText, Stroke, Ui, vec2};

use crate::cad::{self, Cut, Edge, Res};
use crate::dim::{self, Anchor, DimKind};
use crate::page;
use crate::shapes::{Kind, P, Shape};
use crate::widgets::accent;
use crate::{Lang, ShapeApp, icons, tr};

const RED: Color32 = Color32::from_rgb(210, 40, 40);

/// The tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CadTool {
    Parallel,
    Trim,
    Extend,
    Round,
    Bevel,
}

impl CadTool {
    const ALL: [CadTool; 5] = [CadTool::Parallel, CadTool::Trim, CadTool::Extend, CadTool::Round, CadTool::Bevel];

    pub(crate) fn cmd(self) -> &'static str {
        match self {
            CadTool::Parallel => "cad.parallel",
            CadTool::Trim => "cad.trim",
            CadTool::Extend => "cad.extend",
            CadTool::Round => "cad.round",
            CadTool::Bevel => "cad.bevel",
        }
    }

    pub(crate) fn from_cmd(id: &str) -> Option<CadTool> {
        CadTool::ALL.into_iter().find(|t| t.cmd() == id)
    }

    /// Has a length to type.
    pub(crate) fn field(self) -> Option<usize> {
        match self {
            CadTool::Parallel => Some(0),
            CadTool::Round => Some(1),
            CadTool::Bevel => Some(2),
            CadTool::Trim | CadTool::Extend => None,
        }
    }
}

/// The tools' part of the window.
pub(crate) struct CadUi {
    pub(crate) tool: Option<CadTool>,
    /// The first click of a tool that needs two: the shape and where.
    pub(crate) first: Option<(u64, P)>,
    /// What was typed for distance, radius and bevel; stays for the next time.
    pub(crate) input: [String; 3],
    focus: bool,
    /// The pointer on the page, not snapped.
    pub(crate) hover: Option<P>,
    shift: bool,
}

impl Default for CadUi {
    fn default() -> Self {
        CadUi { tool: None, first: None, input: ["10".into(), "5".into(), "5".into()], focus: false, hover: None, shift: false }
    }
}

/// What a click does.
#[derive(Clone, Debug, Default)]
struct Plan {
    /// Shapes that change (by id).
    change: Vec<Shape>,
    new: Vec<Shape>,
    gone: Option<u64>,
    /// Ends that moved, for the dimensions on them.
    moved: Vec<(P, P)>,
    /// Points to show as taken away and as added.
    cut: Vec<P>,
    add: Vec<P>,
    /// A text to show afterwards.
    note: Option<&'static str>,
}

/// Whether the shape may be changed by these tools.
fn free(s: &Shape) -> Res<()> {
    let l = &s.lock;
    if l.width || l.height || l.x || l.y || l.begin || l.end || l.select {
        return Err("cad.e_locked");
    }
    if ["width", "height", "angle", "x", "y"].iter().any(|k| s.formulas.contains_key(*k)) {
        return Err("cad.e_formula");
    }
    Ok(())
}

impl ShapeApp {
    pub(crate) fn start_cad_tool(&mut self, tool: CadTool) {
        self.finish_text_edit();
        self.set_draw_tool(None);
        self.sel.clear();
        self.canvas.selected = None;
        self.cad.tool = Some(tool);
        self.cad.focus = true;
    }

    /// The tool at work now: Shift turns trimming into extending and back.
    fn cad_now(&self) -> Option<CadTool> {
        match (self.cad.tool, self.cad.shift) {
            (Some(CadTool::Trim), true) => Some(CadTool::Extend),
            (Some(CadTool::Extend), true) => Some(CadTool::Trim),
            (t, _) => t,
        }
    }

    /// The lengths typed for the tool, in mm on the page.
    fn cad_lengths(&self, tool: CadTool) -> Res<Vec<f64>> {
        let text = tool.field().and_then(|i| self.cad.input.get(i)).map_or("", String::as_str);
        // As the dimensions show it: real size in their unit.
        let k = f64::from(self.dims.style.unit.mm()) * self.dim_env().ratio;
        let v: Vec<f64> = page::parse_numbers(text, self.lang == Lang::De).unwrap_or_default().into_iter().map(|v| f64::from(v) * k).collect();
        match (tool, v.as_slice()) {
            (CadTool::Parallel, [d]) if *d > 0.0 => Ok(v),
            (CadTool::Round, [r]) if *r >= 0.0 => Ok(v),
            (CadTool::Bevel, [a] | [a, _]) if *a >= 0.0 && v.iter().all(|x| *x >= 0.0) => Ok(v),
            (CadTool::Parallel, _) => Err("cad.need_distance"),
            (CadTool::Round, _) => Err("cad.need_radius"),
            (CadTool::Bevel, _) => Err("cad.need_bevel"),
            _ => Ok(Vec::new()),
        }
    }

    fn cad_reach(&self) -> f64 {
        7.0 / f64::from(self.canvas.view.zoom.max(page::ZOOM_MIN))
    }

    /// The shape whose line is at `p`; `change`: it must be free to change.
    fn cad_pick(&self, p: P, change: bool) -> Res<&Shape> {
        let l = &self.page.layers;
        let tol = self.cad_reach();
        let mut best: Option<(f64, &Shape)> = None;
        let mut why = "cad.e_nothing";
        for s in self.shapes.iter().rev().filter(|s| l.visible(&s.layers) && !s.hidden) {
            let (x0, y0, x1, y1) = s.bounds();
            if p.0 < x0 - tol || p.0 > x1 + tol || p.1 < y0 - tol || p.1 > y1 + tol {
                continue;
            }
            let Some(d) = cad::distance(s, p) else {
                if why == "cad.e_nothing" && s.frame.is_none() && s.hit(p, tol) {
                    why = match s {
                        _ if s.dim.is_some() => "cad.e_dim",
                        _ if s.link.is_some() => "cad.e_connector",
                        _ if s.kind == Kind::Group => "cad.e_group",
                        _ => why,
                    };
                }
                continue;
            };
            if d > tol {
                continue;
            }
            if change {
                if l.locked(&s.layers) {
                    why = "cad.e_locked";
                    continue;
                }
                if let Err(e) = free(s) {
                    why = e;
                    continue;
                }
            }
            if best.is_none_or(|b| d < b.0 - 1e-6) {
                best = Some((d, s));
            }
        }
        best.map(|b| b.1).ok_or(why)
    }

    /// Everything that cuts shape `id`, or that it can be extended to.
    fn cad_edges(&self, id: u64) -> Vec<Edge> {
        let l = &self.page.layers;
        let mut out = Vec::new();
        for s in self.shapes.iter().filter(|s| s.id != id && l.visible(&s.layers)) {
            cad::edges(s, &mut out);
        }
        if self.toggles.contains("view.clines") {
            out.extend(self.page.clines.iter().map(|c| {
                let a = f64::from(c.angle).to_radians();
                Edge::Endless((f64::from(c.point.0), f64::from(c.point.1)), (a.cos(), a.sin()))
            }));
        }
        out
    }

    /// What a click at `p` would do; `None`: it only picks the first of two.
    fn cad_plan(&self, p: P) -> Res<Option<Plan>> {
        let Some(tool) = self.cad_now() else { return Ok(None) };
        let first = self.cad.first.and_then(|(id, at)| self.shapes.iter().find(|s| s.id == id).map(|s| (s, at)));
        match tool {
            CadTool::Trim | CadTool::Extend => {
                let s = self.cad_pick(p, true)?;
                let edges = self.cad_edges(s.id);
                let t = if tool == CadTool::Trim { cad::trim(s, p, &edges)? } else { cad::extend(s, p, &edges)? };
                let mut parts = t.parts.into_iter();
                let mut plan = Plan { change: parts.next().into_iter().collect(), new: parts.collect(), moved: t.moved, ..Plan::default() };
                if tool == CadTool::Trim {
                    plan.cut = t.piece;
                    let lost = t.opened && (!s.text.trim().is_empty() || s.style.fill.is_some());
                    plan.note = lost.then_some("cad.opened");
                } else {
                    plan.add = t.piece;
                }
                Ok(Some(plan))
            }
            CadTool::Parallel => {
                let d = self.cad_lengths(tool)?.first().copied().unwrap_or_default();
                let Some((s, _)) = first else {
                    self.cad_pick(p, false)?;
                    return Ok(None);
                };
                let n = cad::parallel(s, d, p)?;
                Ok(Some(Plan { add: closed_way(&n), new: vec![n], ..Plan::default() }))
            }
            CadTool::Round | CadTool::Bevel => {
                let v = self.cad_lengths(tool)?;
                let cut = match (tool, v.as_slice()) {
                    (CadTool::Bevel, [a, b]) => Cut::Bevel(*a, *b),
                    (CadTool::Bevel, [a]) => Cut::Bevel(*a, *a),
                    (_, [r, ..]) => Cut::Round(*r),
                    _ => return Err("cad.need_radius"),
                };
                let Some((a, pa)) = first else { return self.cad_corner(p, cut) };
                let b = self.cad_pick(p, true)?;
                let j = cad::join(a, pa, b, p, cut)?;
                Ok(Some(self.cad_joined(j.shape, a, b)))
            }
        }
    }

    /// Two shapes made one, or a corner of one shape.
    fn cad_joined(&self, n: Shape, a: &Shape, b: &Shape) -> Plan {
        let add = closed_way(&n);
        let other = a.id != b.id;
        let lost = other && (!b.text.trim().is_empty() || !b.data.is_empty() || b.row.is_some());
        Plan { change: vec![n], gone: other.then_some(b.id), add, note: lost.then_some("cad.lost"), ..Plan::default() }
    }

    /// Rounding or cutting with one click: a corner of a shape, or where two lines end together.
    fn cad_corner(&self, p: P, cut: Cut) -> Res<Option<Plan>> {
        let s = self.cad_pick(p, true)?;
        let tol = self.cad_reach();
        if let Some((i, _)) = cad::corner_at(s, p, tol) {
            let n = cad::cut_corner(s, i, cut)?;
            return Ok(Some(Plan { add: closed_way(&n), change: vec![n], ..Plan::default() }));
        }
        let ends = |s: &Shape| -> Vec<P> {
            let v = s.edit_points();
            if s.kind == Kind::Line || (s.kind == Kind::Poly && !s.closed) {
                v.first().into_iter().chain(v.last()).copied().collect()
            } else {
                Vec::new()
            }
        };
        let far = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
        let Some(end) = ends(s).into_iter().find(|e| far(*e, p) <= tol) else { return Ok(None) };
        let l = &self.page.layers;
        let other = self
            .shapes
            .iter()
            .rev()
            .filter(|o| o.id != s.id && l.visible(&o.layers) && !l.locked(&o.layers) && o.link.is_none() && !o.hidden && free(o).is_ok())
            .find(|o| ends(o).iter().any(|e| far(*e, end) < 1e-3));
        let Some(o) = other else { return Ok(None) };
        // On each the middle of the piece that ends there stands for the click.
        let mid = |s: &Shape| {
            let v = s.edit_points();
            let k = v.len();
            let (a, b) = if v.first().is_some_and(|e| far(*e, end) < 1e-2) { (v.first(), v.get(1)) } else { (v.last(), v.get(k.saturating_sub(2))) };
            a.zip(b).map_or(end, |(a, b)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0))
        };
        let j = cad::join(s, mid(s), o, mid(o), cut)?;
        Ok(Some(self.cad_joined(j.shape, s, o)))
    }

    /// The tool got a click at `p` (page mm).
    pub(crate) fn cad_click(&mut self, p: P) {
        let Some(tool) = self.cad_now() else { return };
        match self.cad_plan(p) {
            Err(e) => self.set_status(self.t(e)),
            Ok(None) => {
                let s = self.cad_pick(p, tool != CadTool::Parallel).map(|s| s.id);
                match s {
                    Ok(id) => self.cad.first = Some((id, p)),
                    Err(e) => self.set_status(self.t(e)),
                }
            }
            Ok(Some(plan)) => {
                self.cad.first = None;
                self.status = None;
                if let Some(n) = plan.note {
                    self.set_status(self.t(n));
                }
                self.cad_apply(plan);
            }
        }
    }

    fn cad_apply(&mut self, plan: Plan) {
        self.remember();
        let touched: Vec<u64> = plan.change.iter().map(|s| s.id).chain(plan.gone).collect();
        let old: Vec<Shape> = self.shapes.iter().filter(|s| touched.contains(&s.id)).cloned().collect();
        let mut at = self.shapes.len();
        for n in plan.change {
            if let Some(i) = self.shapes.iter().position(|s| s.id == n.id)
                && let Some(s) = self.shapes.get_mut(i)
            {
                *s = n;
                at = i + 1;
            }
        }
        for mut n in plan.new {
            n.id = self.new_id();
            self.shapes.insert(at.min(self.shapes.len()), n);
            at += 1;
        }
        if let Some(id) = plan.gone {
            self.shapes.retain(|s| s.id != id);
        }
        self.cad_rehang(&old, &plan.moved);
    }

    /// Dimensions and connectors on changed shapes: they stay on the points that are still there,
    /// go along with an end that moved, and let go of what is gone.
    fn cad_rehang(&mut self, old: &[Shape], moved: &[(P, P)]) {
        let ids: Vec<u64> = old.iter().map(|s| s.id).collect();
        let near = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1) < 1e-3;
        let l = &self.page.layers;
        let now: Vec<Shape> = self.shapes.iter().filter(|s| s.dim.is_none() && l.visible(&s.layers)).cloned().collect();
        // Dimensions.
        for s in &mut self.shapes {
            let frame = s.clone();
            let Some(d) = s.dim.as_deref_mut() else { continue };
            // A radius goes on measuring its circle, also as an arc.
            if matches!(d.kind, DimKind::Radius | DimKind::Diameter) {
                continue;
            }
            for a in &mut d.pts {
                if !a.to.as_ref().is_some_and(|o| ids.contains(&o.shape)) {
                    continue;
                }
                let q = frame.inner_at(a.at);
                let q = moved.iter().find(|m| near(m.0, q)).map_or(q, |m| m.1);
                let new = dim::anchor_at(now.iter(), q);
                *a = Anchor { at: frame.page_to_inner(q), to: new.to };
            }
        }
        // Connectors and shapes snapped on: by connection points.
        let was: Vec<(u64, Vec<P>)> = old.iter().map(|s| (s.id, s.conn_points())).collect();
        let is: Vec<(u64, Vec<P>)> = now.iter().filter(|s| s.link.is_none()).map(|s| (s.id, s.conn_points())).collect();
        let find = |id: u64, k: usize| -> Option<(u64, usize)> {
            let q = was.iter().find(|w| w.0 == id)?.1.get(k).copied()?;
            let q = moved.iter().find(|m| near(m.0, q)).map_or(q, |m| m.1);
            is.iter().find_map(|(i, v)| v.iter().position(|x| near(*x, q)).map(|k| (*i, k)))
        };
        for s in &mut self.shapes {
            if let Some(link) = &mut s.link {
                for g in [&mut link.begin, &mut link.end] {
                    let Some(x) = g.as_mut().filter(|g| ids.contains(&g.shape) && g.line.is_none() && g.on.is_none()) else { continue };
                    if x.at.is_some() {
                        // A place: on the nearest of the new outlines.
                        let q = crate::glue::glue_pos(old, x).map(|p| moved.iter().find(|m| near(m.0, p.1)).map_or(p.1, |m| m.1));
                        *g = q.and_then(|q| crate::glue::place_near(now.iter(), q, x.edge));
                        continue;
                    }
                    if x.dynamic {
                        // It looks for its place itself, as long as there is one.
                        if !is.iter().any(|(i, v)| *i == x.shape && !v.is_empty()) {
                            *g = None;
                        }
                        continue;
                    }
                    match find(x.shape, x.point) {
                        Some((id, k)) => (x.shape, x.point) = (id, k),
                        None => *g = None,
                    }
                }
            }
            s.stuck.retain_mut(|t| {
                if t.line.is_some() || !ids.contains(&t.to) {
                    return true;
                }
                find(t.to, t.point).map(|(id, k)| (t.to, t.point) = (id, k)).is_some()
            });
        }
    }

    /// Mouse work of the tool; whether it has the pointer.
    pub(crate) fn cad_input(&mut self, ctx: &egui::Context, resp: &egui::Response, raw: Option<P>) -> bool {
        if self.cad.tool.is_none() {
            return false;
        }
        self.cad.shift = ctx.input(|i| i.modifiers.shift);
        self.cad.hover = raw.filter(|_| resp.hovered());
        if resp.hovered() {
            // Nothing to be done here: shown before clicking.
            let can = raw.is_some_and(|p| self.cad_plan(p).is_ok());
            ctx.set_cursor_icon(if can { CursorIcon::Crosshair } else { CursorIcon::Default });
        }
        if resp.clicked()
            && let Some(p) = raw
        {
            self.cad_click(p);
        }
        true
    }

    /// Esc: back to the first click, then out of the tool.
    pub(crate) fn cad_keys(&mut self, ctx: &egui::Context) {
        if self.cad.tool.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) && self.cad.first.take().is_none() {
            self.cad.tool = None;
            self.status = None;
        }
    }

    /// What a click would do now.
    pub(crate) fn paint_cad_tool(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        let Some(tool) = self.cad_now() else { return };
        let line = |pts: &[P], w: f32, c: Color32| {
            painter.add(egui::Shape::line(pts.iter().map(|p| to(*p)).collect(), Stroke::new(w, c)));
        };
        let blue = accent();
        if let Some((s, at)) = self.cad.first.and_then(|(id, at)| self.shapes.iter().find(|s| s.id == id).map(|s| (s, at))) {
            line(&closed_way(s), 3.0, blue.gamma_multiply(0.45));
            if tool != CadTool::Parallel {
                painter.circle_filled(to(at), 3.5, blue);
            }
        }
        let Some(p) = self.cad.hover else { return };
        match self.cad_plan(p) {
            Ok(Some(plan)) => {
                if plan.cut.len() > 1 {
                    line(&plan.cut, 4.0, RED);
                }
                if plan.add.len() > 1 {
                    line(&plan.add, 2.5, blue);
                }
            }
            Ok(None) => {
                if let Ok(s) = self.cad_pick(p, tool != CadTool::Parallel) {
                    line(&closed_way(s), 3.0, blue.gamma_multiply(0.45));
                }
            }
            Err(_) => {}
        }
    }

    /// What the tool asks for (text id).
    pub(crate) fn cad_prompt(&self) -> &'static str {
        match (self.cad_now(), self.cad.first.is_some()) {
            (Some(CadTool::Trim), _) => "cad.p_trim",
            (Some(CadTool::Extend), _) => "cad.p_extend",
            (Some(CadTool::Parallel), false) => "cad.p_line",
            (Some(CadTool::Parallel), true) => "cad.p_side",
            (_, false) => "cad.p_corner",
            (_, true) => "cad.p_second",
        }
    }

    /// The input bar above the drawing while a tool is at work.
    pub(crate) fn cad_bar(&mut self, ui: &mut Ui) {
        if self.cmd_leads() {
            return;
        }
        let (Some(tool), Some(base)) = (self.cad_now(), self.cad.tool) else { return };
        let lang = self.lang;
        let mut finish = false;
        let unit = self.dims.style.unit.symbol();
        let prompt = self.cad_prompt();
        let focus = std::mem::take(&mut self.cad.focus);
        let input = &mut self.cad.input;
        egui::Panel::top("sp_cad_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), crate::commands::icon(tool.cmd()), rect, accent());
                ui.label(RichText::new(tr(lang, tool.cmd())).strong());
                ui.separator();
                if let Some(text) = tool.field().and_then(|i| input.get_mut(i)) {
                    ui.label(tr(lang, field_text(tool)));
                    let r = ui.add(egui::TextEdit::singleline(text).id_salt("sp_cad_in").desired_width(70.0));
                    if focus {
                        r.request_focus();
                    }
                    if tool == CadTool::Bevel {
                        r.on_hover_text(tr(lang, "cad.bevel_tip"));
                    }
                    ui.label(unit);
                    ui.separator();
                }
                ui.label(tr(lang, prompt));
                finish = ui.button(tr(lang, "cl.finish")).clicked();
                ui.label(RichText::new(tr(lang, "cl.esc")).weak().small());
                if matches!(base, CadTool::Trim | CadTool::Extend) {
                    ui.label(RichText::new(tr(lang, if base == CadTool::Trim { "cad.shift_extend" } else { "cad.shift_trim" })).weak().small());
                }
            });
        });
        if finish {
            self.cad.tool = None;
            self.cad.first = None;
        }
    }
}

/// The name of the tool's length (text id).
pub(crate) fn field_text(tool: CadTool) -> &'static str {
    match tool {
        CadTool::Parallel => "cad.distance",
        CadTool::Round => "cad.radius",
        _ => "cad.length",
    }
}

/// The outline as points to draw as one line.
fn closed_way(s: &Shape) -> Vec<P> {
    let mut v = s.outline();
    if !s.is_open()
        && let Some(f) = v.first().copied()
    {
        v.push(f);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(shapes: Vec<Shape>) -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.doc.english = false;
        a.canvas.view.zoom = 4.0;
        for s in shapes {
            a.add_shape(s, false);
        }
        a.dim_frame();
        a
    }

    fn dim(a: &mut ShapeApp, p: [P; 3]) {
        a.run("dim.linear");
        p.into_iter().for_each(|p| a.dim_point(p));
        a.dims.tool = None;
        a.dim_frame();
    }

    fn texts(a: &ShapeApp) -> Vec<String> {
        a.shapes.iter().filter(|s| s.dim.is_some()).filter_map(|s| s.children.last().map(|t| t.text.clone())).collect()
    }

    #[test]
    fn trim_and_extend_with_one_click_each() {
        let mut a = app(vec![Shape::line(0, (0.0, 50.0), (100.0, 50.0)), Shape::line(0, (40.0, 0.0), (40.0, 80.0))]);
        dim(&mut a, [(0.0, 50.0), (100.0, 50.0), (50.0, 20.0)]);
        assert_eq!(texts(&a), ["100"]);
        a.run("cad.trim");
        a.cad_click((80.0, 50.5));
        a.dim_frame();
        assert_eq!((a.shapes[0].w, texts(&a)), (40.0, vec!["40".to_string()]), "the dimension goes along with the end");
        assert!(a.dim_signs().is_empty());
        // Shift: the other way round, up to a construction line.
        a.page.clines.push(page::CLine::new((70.0, 0.0), 90.0));
        a.cad.shift = true;
        a.cad_click((38.0, 50.0));
        a.dim_frame();
        assert_eq!((a.shapes[0].w, texts(&a)), (70.0, vec!["70".to_string()]));
        // Each click is one step back.
        a.undo();
        assert_eq!(a.shapes[0].w, 40.0);
        a.undo();
        assert_eq!(a.shapes[0].w, 100.0);
        // Hidden construction lines do not count.
        a.cad.shift = false;
        a.toggles.remove("view.clines");
        a.cad_click((90.0, 50.0));
        assert_eq!(a.shapes[0].w, 40.0);
    }

    #[test]
    fn what_cannot_be_trimmed_says_why() {
        let mut a = app(vec![Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 20.0)), Shape::line(0, (20.0, -10.0), (20.0, 30.0))]);
        a.shapes[0].text = "Schrank".into();
        a.run("cad.trim");
        a.shapes[0].lock.width = true;
        assert_eq!(a.cad_plan((10.0, 0.0)).err(), Some("cad.e_locked"));
        a.shapes[0].lock.width = false;
        a.shapes[0].formulas.insert("width".into(), "40".into());
        assert_eq!(a.cad_plan((10.0, 0.0)).err(), Some("cad.e_formula"));
        a.shapes[0].formulas.clear();
        a.cad_click((10.0, 0.0));
        assert!(a.shapes[0].is_open() && a.shapes[0].text.is_empty());
        assert_eq!(a.status.as_deref(), Some(tr(Lang::De, "cad.opened")));
        // A group first has to be opened, but it cuts.
        a.undo();
        a.sel = vec![a.shapes[0].id];
        let line = a.shapes[1].id;
        a.shapes.push(Shape::group(99, vec![Shape::line(98, (0.0, 25.0), (40.0, 25.0))]));
        assert_eq!(a.cad_plan((10.0, 25.0)).err(), Some("cad.e_group"));
        a.cad_click((20.0, 28.0));
        assert!((a.shapes.iter().find(|s| s.id == line).expect("line").bounds().3 - 25.0).abs() < 1e-6);
    }

    #[test]
    fn parallel_in_real_size() {
        let mut a = app(vec![Shape::line(0, (0.0, 50.0), (100.0, 50.0))]);
        a.page.scale = (1.0, 10.0);
        a.run("cad.parallel");
        a.cad.input[0] = "125,5".into();
        a.cad_click((30.0, 50.0));
        assert_eq!(a.shapes.len(), 1);
        a.cad_click((30.0, 10.0));
        assert_eq!(a.shapes.len(), 2);
        assert!((a.shapes[1].pin.1 - (50.0 - 12.55)).abs() < 1e-4, "{:?}", a.shapes[1].pin);
        assert_eq!(a.shapes[1].layers, a.shapes[0].layers);
        a.cad.input[0] = "x".into();
        assert_eq!(a.cad_plan((30.0, 50.0)).err(), Some("cad.need_distance"));
    }

    #[test]
    fn round_a_corner_and_two_lines() {
        let mut a = app(vec![
            Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 20.0)),
            Shape::line(0, (60.0, 0.0), (90.0, 0.0)),
            Shape::line(0, (60.0, 0.0), (60.0, 30.0)),
        ]);
        dim(&mut a, [(0.0, 0.0), (40.0, 0.0), (20.0, -10.0)]);
        a.run("cad.round");
        a.cad_click((40.2, 20.1));
        a.dim_frame();
        assert_eq!((a.shapes[0].kind, a.shapes[0].corners.len(), texts(&a)), (Kind::Poly, 1, vec!["40".to_string()]));
        assert!(a.dim_signs().is_empty());
        // The common end of two lines: one click.
        a.cad_click((60.0, 0.1));
        assert_eq!(a.shapes.iter().filter(|s| s.dim.is_none()).count(), 2);
        assert_eq!(a.shapes[1].corners.first().map(|c| c.cut), Some(Cut::Round(5.0)));
        a.undo();
        // Two clicks on two lines.
        a.run("cad.bevel");
        a.cad.input[2] = "3; 6".into();
        a.cad_click((80.0, 0.0));
        assert!(a.cad.first.is_some());
        a.cad_click((60.0, 20.0));
        assert_eq!(a.shapes[1].corners.first().map(|c| c.cut), Some(Cut::Bevel(3.0, 6.0)));
    }

    #[test]
    fn connectors_stay_where_their_point_is() {
        let mut a = app(vec![Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (40.0, 20.0)), Shape::line(0, (30.0, -10.0), (30.0, 30.0))]);
        let id = a.shapes[0].id;
        let mut c = crate::glue::connector(50, (40.0, 10.0), (80.0, 10.0), crate::glue::Route::Straight);
        if let Some(l) = &mut c.link {
            l.begin = Some(crate::glue::Glue::point(id, 1));
        }
        a.next_id = 60;
        a.shapes.push(c);
        a.glue_frame();
        a.run("cad.round");
        a.cad_click((40.0, 20.0));
        a.glue_frame();
        let at = |a: &ShapeApp| a.shapes.last().and_then(|s| s.link.clone()).and_then(|l| l.begin).map(|g| (g.shape, g.point));
        assert_eq!(at(&a), Some((id, 1)));
        // The side with the point trimmed away: the connector stays, but loose.
        a.run("cad.trim");
        a.cad_click((40.0, 5.0));
        a.glue_frame();
        assert_eq!(at(&a), None);
        assert_eq!(a.shapes.last().and_then(|s| s.path().first().copied()), Some((40.0, 10.0)));
    }
}
