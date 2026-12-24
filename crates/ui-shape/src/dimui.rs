//! Dimensions in the interface (1.22): the tools (click the points, then where the line runs, or
//! type its distance), the input bar, the window for texts and look, and the signs on screen.

use egui::{Color32, CursorIcon, Key, Modifiers, Pos2, RichText, Stroke, Ui, vec2};

use crate::dim::{self, Anchor, Arrow, Dim, DimKind, DimStyle, Env, Seen};
use crate::page::{self, Unit};
use crate::shapes::{P, Shape};
use crate::sheet::Layer;
use crate::widgets::accent;
use crate::{ShapeApp, icons, tr};

const ORANGE: Color32 = Color32::from_rgb(200, 110, 0);

/// The dimension tools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DimTool {
    Linear,
    Aligned,
    Angle,
    Radius,
    Diameter,
    /// One after the other on the same line.
    Chain,
    /// All from the first point, line above line.
    Baseline,
}

impl DimTool {
    pub(crate) const ALL: [DimTool; 7] =
        [DimTool::Linear, DimTool::Aligned, DimTool::Angle, DimTool::Radius, DimTool::Diameter, DimTool::Chain, DimTool::Baseline];

    pub(crate) fn cmd(self) -> &'static str {
        match self {
            DimTool::Linear => "dim.linear",
            DimTool::Aligned => "dim.aligned",
            DimTool::Angle => "dim.angle",
            DimTool::Radius => "dim.radius",
            DimTool::Diameter => "dim.diameter",
            DimTool::Chain => "dim.chain",
            DimTool::Baseline => "dim.baseline",
        }
    }

    pub(crate) fn from_cmd(id: &str) -> Option<DimTool> {
        DimTool::ALL.into_iter().find(|t| t.cmd() == id)
    }

    fn kind(self) -> DimKind {
        match self {
            DimTool::Linear | DimTool::Chain | DimTool::Baseline => DimKind::Linear,
            DimTool::Aligned => DimKind::Aligned,
            DimTool::Angle => DimKind::Angle,
            DimTool::Radius => DimKind::Radius,
            DimTool::Diameter => DimKind::Diameter,
        }
    }

    /// Starts by picking a circle instead of points.
    fn picks(self) -> bool {
        matches!(self, DimTool::Radius | DimTool::Diameter)
    }
}

/// A dimension tool at work.
#[derive(Clone, Debug)]
pub(crate) struct Draft {
    pub(crate) tool: DimTool,
    pub(crate) pts: Vec<Anchor>,
    /// Chain and baseline after their first dimension: the direction and the line of the last.
    run: Option<(bool, P)>,
    pub(crate) input: String,
    focus: bool,
}

impl Draft {
    fn new(tool: DimTool) -> Draft {
        Draft { tool, pts: Vec::new(), run: None, input: String::new(), focus: true }
    }

    /// The points are there; the next click says where the line runs.
    pub(crate) fn placing(&self) -> bool {
        self.run.is_none() && self.pts.len() == Dim::wants(self.tool.kind())
    }

    pub(crate) fn prompt(&self) -> &'static str {
        match (self.tool, self.pts.len()) {
            _ if self.run.is_some() => "dim.p_next",
            (DimTool::Radius | DimTool::Diameter, 0) => "dim.p_circle",
            (DimTool::Radius | DimTool::Diameter, _) => "dim.p_text",
            (DimTool::Angle, 0) => "dim.p_vertex",
            (DimTool::Angle, 1) => "dim.p_leg1",
            (DimTool::Angle, 2) => "dim.p_leg2",
            (DimTool::Angle, _) => "dim.p_arc",
            (_, 0) => "cl.p1",
            (_, 1) => "cl.p2",
            _ => "dim.p_line",
        }
    }
}

/// The dimensions' part of the window.
#[derive(Default)]
pub(crate) struct DimUi {
    pub(crate) tool: Option<Draft>,
    /// The window with texts and look.
    pub(crate) open: bool,
    /// The look of the drawing's dimensions.
    pub(crate) style: DimStyle,
    seen: Seen,
    /// The page the above belongs to.
    page: (usize, bool),
    /// The shapes as they were when the drag going on (or just ended) began.
    before: Option<Vec<Shape>>,
}

impl ShapeApp {
    pub(crate) fn dim_env(&self) -> Env {
        self.dim_env_for(&self.page)
    }

    pub(crate) fn dim_env_for(&self, p: &page::PageSettings) -> Env {
        // As the scale is given, not rounded to single precision (1:3).
        let (a, b) = (f64::from(p.scale.0), f64::from(p.scale.1));
        let ratio = if a.is_finite() && b.is_finite() && a > 0.0 && b > 0.0 { a / b } else { f64::from(p.ratio()) };
        Env { style: self.dims.style.clone(), ratio, comma: !self.doc.english }
    }

    /// Start a dimension tool.
    pub(crate) fn start_dim_tool(&mut self, tool: DimTool) {
        self.finish_text_edit();
        self.set_draw_tool(None);
        self.sel.clear();
        self.canvas.selected = None;
        self.dims.tool = Some(Draft::new(tool));
    }

    /// After each frame: dimensions follow their shapes.
    pub(crate) fn dim_frame(&mut self) {
        let here = (self.current, self.editing_master());
        if self.dims.page != here {
            self.dims.page = here;
            self.dims.seen = Seen::default();
            self.dims.before = None;
        }
        if !dim::any(&self.shapes) {
            self.dims.seen = Seen::default();
            self.dims.before = None;
            return;
        }
        let dragging = match &self.obj_drag {
            Some(d) => {
                if self.dims.before.is_none()
                    && let Some(o) = d.orig()
                {
                    self.dims.before = Some(o.to_vec());
                }
                true
            }
            None => false,
        };
        let env = self.dim_env();
        dim::follow(&mut self.shapes, &mut self.dims.seen, &env, self.dims.before.as_deref());
        // The frame in which the button is let go still starts from the beginning of the drag.
        if !dragging {
            self.dims.before = None;
        }
    }

    /// The look or the scale changed: the dimensions of the other pages too.
    pub(crate) fn dims_everywhere(&mut self) {
        for i in 0..self.pages.len() {
            if i == self.current {
                continue;
            }
            let Some(env) = self.pages.get(i).map(|p| self.dim_env_for(&p.settings)) else { continue };
            if let Some(p) = self.pages.get_mut(i)
                && dim::any(&p.shapes)
            {
                dim::follow(&mut p.shapes, &mut Seen::default(), &env, None);
            }
        }
    }

    /// The layer for dimensions, made when it is not there; it is shown.
    fn dim_layer(&mut self) -> u32 {
        let names = [tr(crate::Lang::De, "dim.layer"), tr(crate::Lang::En, "dim.layer")];
        if let Some(l) = self.page.layers.list.iter_mut().find(|l| names.iter().any(|n| l.name.trim().eq_ignore_ascii_case(n))) {
            l.visible = true;
            return l.id;
        }
        let id = self.page.layers.next_id();
        let name = tr(self.doc_lang(), "dim.layer").to_string();
        // Other shapes do not snap or glue to dimensions.
        self.page.layers.list.push(Layer { id, name, snap: false, glue: false, ..Layer::default() });
        id
    }

    /// The point under the (snapped) pointer as a measured point.
    fn dim_anchor(&self, p: P) -> Anchor {
        let l = &self.page.layers;
        dim::anchor_at(self.shapes.iter().filter(|s| l.visible(&s.layers)), p)
    }

    /// The dimension the tool would make with its line through `pos`.
    fn dim_shape(&self, id: u64, d: &Draft, pos: P) -> Option<Shape> {
        let p: Vec<P> = d.pts.iter().map(|a| a.at).collect();
        let vertical = match (d.run, p.as_slice()) {
            (Some((v, _)), _) => v,
            (None, [a, b, ..]) => dim::is_vertical(*a, *b, pos),
            _ => false,
        };
        dim::make(id, d.tool.kind(), vertical, &d.pts, pos, &self.dim_env())
    }

    /// Put a dimension onto the page.
    fn add_dim(&mut self, d: &Draft, pos: P) -> bool {
        let id = self.next_id + 1;
        let Some(mut s) = self.dim_shape(id, d, pos) else {
            self.set_status(self.t("dim.no_size"));
            return false;
        };
        self.remember();
        let layer = self.dim_layer();
        s.layers = vec![layer];
        let mut next = id;
        s.renumber(&mut next);
        self.next_id = next - 1;
        self.shapes.push(s);
        true
    }

    /// The tool got a point (clicked or typed), in page mm.
    pub(crate) fn dim_point(&mut self, c: P) {
        let Some(mut d) = self.dims.tool.take() else { return };
        d.input.clear();
        d.focus = true;
        if let Some((vertical, pos)) = d.run {
            // The next one of a chain or of a stack.
            let a = self.dim_anchor(c);
            let mut one = d.clone();
            one.pts.push(a.clone());
            let first = one.pts.first().map_or(c, |a| a.at);
            let pos = if d.tool == DimTool::Baseline { dim::next_line(vertical, first, pos, self.dims.style.step) } else { pos };
            if self.add_dim(&one, pos) {
                d.run = Some((vertical, pos));
                if d.tool == DimTool::Chain {
                    d.pts = vec![a];
                }
            }
        } else if d.placing() {
            let ends: Vec<P> = d.pts.iter().map(|a| a.at).collect();
            let made = self.add_dim(&d, c);
            let next = match (d.tool, d.pts.as_slice(), ends.as_slice()) {
                (DimTool::Chain, [_, b], [p, q]) if made => Some((b.clone(), dim::is_vertical(*p, *q, c))),
                (DimTool::Baseline, [a, _], [p, q]) if made => Some((a.clone(), dim::is_vertical(*p, *q, c))),
                _ => None,
            };
            match next {
                Some((from, vertical)) => {
                    d.pts = vec![from];
                    d.run = Some((vertical, c));
                }
                None => d.pts.clear(),
            }
        } else if d.tool.picks() {
            let l = &self.page.layers;
            let tol = 6.0 / f64::from(self.canvas.view.zoom.max(page::ZOOM_MIN));
            match dim::circle_at(self.shapes.iter().filter(|s| l.visible(&s.layers)), c, tol) {
                Some(a) => d.pts = a.to_vec(),
                None => self.set_status(self.t("dim.no_circle")),
            }
        } else {
            let a = self.dim_anchor(c);
            // Twice the same point measures nothing.
            if d.pts.iter().all(|b| (b.at.0 - a.at.0).hypot(b.at.1 - a.at.1) > 1e-3) {
                d.pts.push(a);
            }
        }
        self.dims.tool = Some(d);
    }

    /// Where the line runs for a typed distance (mm on paper), on the pointer's side.
    fn dim_typed(&self, d: &Draft, mm: f64) -> Option<P> {
        let p: Vec<P> = d.pts.iter().map(|a| a.at).collect();
        let [a, b, ..] = p.as_slice() else { return None };
        let c = self.canvas.cursor.map_or(((a.0 + b.0) / 2.0, a.1.min(b.1) - 1.0), |c| (f64::from(c.0), f64::from(c.1)));
        dim::at_distance(d.tool.kind(), dim::is_vertical(*a, *b, c), &d.pts, c, mm)
    }

    /// Enter in the input bar.
    pub(crate) fn dim_enter(&mut self) {
        let Some(d) = self.dims.tool.clone() else { return };
        let nums = page::parse_numbers(&d.input, self.lang == crate::Lang::De).unwrap_or_default();
        match nums.as_slice() {
            [mm] if d.placing() => {
                if let Some(p) = self.dim_typed(&d, f64::from(*mm)) {
                    self.dim_point(p);
                }
            }
            [x, y] => {
                let p = (self.page.from_shown(*x, false), self.page.from_shown(*y, true));
                self.dim_point((f64::from(p.0), f64::from(p.1)));
            }
            _ => self.set_status(self.t(if d.placing() { "dim.need_distance" } else { "cl.need_point" })),
        }
    }

    /// Mouse work of the tool; whether it has the pointer.
    pub(crate) fn dim_input(&mut self, ctx: &egui::Context, resp: &egui::Response) -> bool {
        let Some(picks) = self.dims.tool.as_ref().map(|d| d.tool.picks() && d.pts.is_empty()) else { return false };
        if resp.hovered() {
            ctx.set_cursor_icon(if picks { CursorIcon::PointingHand } else { CursorIcon::Crosshair });
        }
        if resp.clicked()
            && let Some(c) = self.canvas.cursor
        {
            self.dim_point((f64::from(c.0), f64::from(c.1)));
        }
        true
    }

    /// Esc: back to the first point, then out of the tool.
    pub(crate) fn dim_keys(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.dims.tool else { return };
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if d.pts.is_empty() {
                self.dims.tool = None;
            } else {
                *d = Draft::new(d.tool);
            }
        }
    }

    /// What the tool would make now, the points so far.
    pub(crate) fn paint_dim_tool(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        let Some(d) = &self.dims.tool else { return };
        let blue = accent();
        for a in &d.pts {
            painter.circle_stroke(to(a.at), 4.0, Stroke::new(2.0, blue));
        }
        let Some(c) = self.canvas.cursor.map(|c| (f64::from(c.0), f64::from(c.1))) else { return };
        let shown = if let Some((vertical, pos)) = d.run {
            let mut one = d.clone();
            one.pts.push(Anchor::free(c));
            let first = one.pts.first().map_or(c, |a| a.at);
            let pos = if d.tool == DimTool::Baseline { dim::next_line(vertical, first, pos, self.dims.style.step) } else { pos };
            self.dim_shape(0, &one, pos)
        } else if d.placing() {
            let typed = page::parse_numbers(&d.input, self.lang == crate::Lang::De).filter(|n| n.len() == 1).and_then(|n| n.first().copied());
            let pos = typed.and_then(|mm| self.dim_typed(d, f64::from(mm))).unwrap_or(c);
            self.dim_shape(0, d, pos)
        } else {
            if let Some(a) = d.pts.first() {
                painter.line_segment([to(a.at), to(c)], Stroke::new(1.0, blue));
            }
            None
        };
        if let Some(mut s) = shown {
            s.restyle(&|st| {
                st.line = st.line.map(|_| [30, 120, 230]);
                st.fill = st.fill.map(|_| [30, 120, 230]);
                st.text.color = [30, 120, 230];
            });
            crate::format::paint_shape(painter, &s, to, self.canvas.view.zoom, &self.fonts, false);
        }
    }

    /// Signs on screen: a dimension whose shape is gone, and one with a value typed by hand.
    pub(crate) fn paint_dim_signs(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        if self.viewing() {
            return;
        }
        for (p, lost) in self.dim_signs() {
            let r = egui::Rect::from_center_size(to(p) + vec2(0.0, -14.0), vec2(16.0, 16.0));
            if r.intersects(painter.clip_rect()) {
                painter.rect(r, 3.0, Color32::from_white_alpha(235), Stroke::new(1.0, ORANGE), egui::StrokeKind::Inside);
                icons::paint(painter, if lost { "link-2-off" } else { "pencil-line" }, r.shrink(2.0), ORANGE);
            }
        }
    }

    /// Where the signs are; `true` for a shape that is gone.
    pub(crate) fn dim_signs(&self) -> Vec<(P, bool)> {
        let mut v = Vec::new();
        for s in self.shapes.iter().filter(|s| self.page.layers.visible(&s.layers)) {
            let Some(d) = s.dim.as_deref() else { continue };
            let lost = dim::is_lost(d, &self.shapes);
            if lost || d.text.is_some() {
                let at = s.members().last().map_or(s.pin, |t| t.pin);
                v.push((at, lost));
            }
        }
        v
    }

    /// The input bar above the drawing while a tool is at work.
    pub(crate) fn dim_bar(&mut self, ui: &mut Ui) {
        if self.cmd_leads() {
            return;
        }
        let Some(d) = self.dims.tool.clone() else { return };
        let lang = self.lang;
        let (mut enter, mut finish) = (false, false);
        let mut text = d.input.clone();
        egui::Panel::top("sp_dim_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), crate::commands::icon(d.tool.cmd()), rect, accent());
                ui.label(RichText::new(tr(lang, d.tool.cmd())).strong());
                ui.separator();
                ui.label(tr(lang, d.prompt()));
                if !(d.tool.picks() && d.pts.is_empty()) {
                    let hint = tr(lang, if d.placing() { "dim.hint_mm" } else { "cl.hint" });
                    let r = ui.add(egui::TextEdit::singleline(&mut text).id_salt("sp_dim_in").desired_width(120.0).hint_text(hint));
                    if d.focus {
                        r.request_focus();
                    }
                    enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                }
                finish = ui.button(tr(lang, "cl.finish")).clicked();
                ui.label(RichText::new(tr(lang, "cl.esc")).weak().small());
            });
        });
        if let Some(t) = self.dims.tool.as_mut() {
            t.input = text;
            t.focus = false;
        }
        if enter {
            self.dim_enter();
            if let Some(t) = self.dims.tool.as_mut() {
                t.focus = true;
            }
        }
        if finish {
            self.dims.tool = None;
        }
    }

    /// Bemaßung…: texts and look of the selected dimensions, and the look for the drawing.
    pub(crate) fn dim_window(&mut self, ctx: &egui::Context) {
        if !self.dims.open {
            return;
        }
        let lang = self.lang;
        let sel: Vec<Dim> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).filter_map(|s| s.dim.as_deref().cloned()).collect();
        let mut open = true;
        let mut new: Option<Dim> = None;
        let mut style = self.dims.style.clone();
        let fonts = self.fonts.names();
        // First opened below the ribbon at the right, where it hides neither the commands nor the drawing's start.
        let at = egui::pos2((ctx.content_rect().right() - 600.0).max(8.0), 190.0);
        egui::Window::new(tr(lang, "dim.title")).id(egui::Id::new("sp_dim")).default_pos(at).collapsible(true).resizable(false).open(&mut open).show(
            ctx,
            |ui| {
                ui.set_width(330.0);
                ui.label(RichText::new(tr(lang, "dim.selected")).strong());
                if let Some(first) = sel.first() {
                    let mut d = first.clone();
                    egui::Grid::new("sp_dim_one").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label(tr(lang, "dim.before"));
                        ui.add(egui::TextEdit::singleline(&mut d.before).desired_width(170.0));
                        ui.end_row();
                        ui.label(tr(lang, "dim.after"));
                        ui.add(egui::TextEdit::singleline(&mut d.after).desired_width(170.0));
                        ui.end_row();
                        let mut own = d.text.is_some();
                        ui.checkbox(&mut own, tr(lang, "dim.own_value"));
                        if own != d.text.is_some() {
                            d.text = own.then(String::new);
                        }
                        match &mut d.text {
                            Some(t) => {
                                ui.add(egui::TextEdit::singleline(t).desired_width(170.0));
                            }
                            None => {
                                ui.label(RichText::new(tr(lang, "dim.measured")).weak());
                            }
                        }
                        ui.end_row();
                    });
                    let mut own = d.look.is_some();
                    ui.checkbox(&mut own, tr(lang, "dim.own_look"));
                    if own != d.look.is_some() {
                        d.look = own.then(|| self.dims.style.clone());
                    }
                    if let Some(l) = &mut d.look {
                        style_ui(ui, lang, "own", l, &fonts);
                    }
                    if d != *first {
                        new = Some(d);
                    }
                } else {
                    ui.label(RichText::new(tr(lang, "dim.none_selected")).weak());
                }
                ui.separator();
                ui.label(RichText::new(tr(lang, "dim.drawing")).strong());
                style_ui(ui, lang, "all", &mut style, &fonts);
                if ui.add_enabled(!style.is_default(), egui::Button::new(tr(lang, "dim.reset"))).clicked() {
                    style = DimStyle::default();
                }
            },
        );
        self.dims.open = open;
        if let (Some(n), Some(o)) = (new, sel.first()) {
            self.change_dims(ctx, o, &n);
        }
        if style != self.dims.style {
            style.sanitize();
            self.dims.style = style;
            self.dims_everywhere();
        }
    }

    /// Give the selected dimensions what is different between `was` and `now`.
    fn change_dims(&mut self, ctx: &egui::Context, was: &Dim, now: &Dim) {
        let t = ctx.input(|i| i.time);
        // Typing is one undo step.
        if t - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = t;
        let sel = self.sel.clone();
        for d in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)).filter_map(|s| s.dim.as_deref_mut()) {
            if was.before != now.before {
                d.before.clone_from(&now.before);
            }
            if was.after != now.after {
                d.after.clone_from(&now.after);
            }
            if was.text != now.text {
                d.text.clone_from(&now.text);
            }
            if was.look != now.look {
                d.look.clone_from(&now.look);
            }
            d.sanitize();
        }
    }
}

/// A field for a length in mm.
fn mm(v: &mut f64, lo: f64, hi: f64, step: f64) -> egui::DragValue<'_> {
    egui::DragValue::new(v)
        .range(lo..=hi)
        .speed(step)
        .max_decimals(2)
        .suffix(" mm")
        .custom_parser(|t| t.trim().trim_end_matches("mm").trim().replace(',', ".").parse().ok())
}

/// The settings of a look.
fn style_ui(ui: &mut Ui, lang: crate::Lang, salt: &str, s: &mut DimStyle, fonts: &[String]) {
    egui::Grid::new(("sp_dim_style", salt)).num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
        ui.label(tr(lang, "dim.font"));
        ui.horizontal(|ui| {
            let std = tr(lang, "dim.font_std");
            egui::ComboBox::from_id_salt(("sp_dim_font", salt))
                .width(110.0)
                .selected_text(if s.font.is_empty() { std } else { s.font.as_str() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut s.font, String::new(), std);
                    for f in fonts.iter().filter(|f| !f.is_empty()) {
                        ui.selectable_value(&mut s.font, f.clone(), f);
                    }
                });
            ui.add(egui::DragValue::new(&mut s.size_pt).range(1.0..=200.0).speed(0.2).max_decimals(1).suffix(" pt"));
        });
        ui.end_row();
        ui.label(tr(lang, "dim.line"));
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut s.color);
            ui.add(mm(&mut s.line_w, 0.01, 10.0, 0.01));
        });
        ui.end_row();
        ui.label(tr(lang, "dim.arrows"));
        ui.horizontal(|ui| {
            let name = |a: Arrow| {
                tr(
                    lang,
                    match a {
                        Arrow::Filled => "dim.arrow_filled",
                        Arrow::Open => "dim.arrow_open",
                        Arrow::Slash => "dim.arrow_slash",
                    },
                )
            };
            egui::ComboBox::from_id_salt(("sp_dim_arrow", salt)).width(110.0).selected_text(name(s.arrow)).show_ui(ui, |ui| {
                for a in Arrow::ALL {
                    ui.selectable_value(&mut s.arrow, a, name(a));
                }
            });
            ui.add(mm(&mut s.arrow_len, 0.2, 50.0, 0.1));
        });
        ui.end_row();
        ui.label(tr(lang, "dim.unit"));
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt(("sp_dim_unit", salt)).width(50.0).selected_text(s.unit.symbol()).show_ui(ui, |ui| {
                for u in Unit::ALL {
                    ui.selectable_value(&mut s.unit, u, u.symbol());
                }
            });
            ui.checkbox(&mut s.show_unit, tr(lang, "dim.show_unit"));
        });
        ui.end_row();
        ui.label(tr(lang, "dim.decimals"));
        ui.add(egui::DragValue::new(&mut s.decimals).range(0..=6).speed(0.05));
        ui.end_row();
        ui.label(tr(lang, "dim.ext"));
        ui.horizontal(|ui| {
            ui.add(mm(&mut s.gap, 0.0, 100.0, 0.1)).on_hover_text(tr(lang, "dim.gap_tip"));
            ui.add(mm(&mut s.over, 0.0, 100.0, 0.1)).on_hover_text(tr(lang, "dim.over_tip"));
        });
        ui.end_row();
        ui.label(tr(lang, "dim.step"));
        ui.add(mm(&mut s.step, 1.0, 200.0, 0.1)).on_hover_text(tr(lang, "dim.step_tip"));
        ui.end_row();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;
    use crate::shapes::Kind;

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.doc.english = false;
        a.add_shape(Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (50.0, 30.0)), false);
        a.dim_frame();
        a
    }

    fn texts(a: &ShapeApp) -> Vec<String> {
        a.shapes.iter().filter(|s| s.dim.is_some()).filter_map(|s| s.children.last().map(|t| t.text.clone())).collect()
    }

    fn typed(a: &mut ShapeApp, t: &str) {
        a.dims.tool.as_mut().expect("tool").input = t.into();
        a.dim_enter();
    }

    #[test]
    fn two_points_then_the_distance() {
        let mut a = app();
        a.run("dim.linear");
        a.dim_point((10.0, 10.0));
        a.dim_point((10.0, 10.0));
        a.dim_point((50.0, 10.0));
        a.canvas.cursor = Some((30.0, -50.0));
        typed(&mut a, "12,5");
        assert_eq!(texts(&a), ["40"]);
        let s = a.shapes.last().cloned().expect("dimension");
        let d = s.dim.as_deref().expect("dim");
        assert!(
            (s.members().iter().filter(|m| m.kind == Kind::Line).map(|m| m.bounds().1).fold(f64::INFINITY, f64::min) - (10.0 - 12.5 - 2.0)).abs()
                < 1e-6,
            "{d:?}"
        );
        // On its own layer, which nothing snaps to.
        let l = a.page.layers.get(s.layers[0]).expect("layer");
        assert_eq!((l.name.as_str(), l.snap), ("Bemaßung", false));
        assert!(!a.shapes[0].layers.contains(&l.id));
        // The tool stays; one step takes the dimension back, the next one the rectangle.
        assert!(a.dims.tool.as_ref().is_some_and(|d| d.pts.is_empty()));
        a.undo();
        assert_eq!((texts(&a).len(), a.shapes.len()), (0, 1));
    }

    #[test]
    fn chain_and_baseline() {
        let mut a = app();
        for (cmd, want) in [("dim.chain", ["40", "20", "10"]), ("dim.baseline", ["40", "60", "70"])] {
            a.shapes.truncate(1);
            a.run(cmd);
            for p in [(10.0, 10.0), (50.0, 10.0), (30.0, -5.0), (70.0, 10.0), (80.0, 10.0)] {
                a.dim_point(p);
            }
            assert_eq!(texts(&a), want);
            let y: Vec<f64> = a.shapes.iter().filter_map(|s| s.dim.as_deref().map(|d| s.pin.1 + d.pos.1)).collect();
            let step = if cmd == "dim.chain" { 0.0 } else { 8.0 };
            assert!((y[0] - y[1] - step).abs() < 1e-9 && (y[1] - y[2] - step).abs() < 1e-9, "{y:?}");
        }
    }

    #[test]
    fn it_follows_and_shows_what_is_wrong() {
        let mut a = app();
        a.run("dim.linear");
        for p in [(50.0, 10.0), (50.0, 30.0), (60.0, 20.0)] {
            a.dim_point(p);
        }
        a.dim_frame();
        assert_eq!(texts(&a), ["20"], "up, beside the shape");
        a.shapes[0].resize(0, 1, (30.0, 45.0), false);
        a.dim_frame();
        assert_eq!(texts(&a), ["35"]);
        // The scale of the page counts.
        a.page.scale = (1.0, 100.0);
        a.dim_frame();
        assert_eq!(texts(&a), ["3500"]);
        assert!(a.dim_signs().is_empty());
        // A value typed by hand, and a shape that is gone.
        let id = a.shapes[1].id;
        a.sel = vec![id];
        let was = a.shapes[1].dim.as_deref().cloned().expect("dim");
        a.change_dims(&egui::Context::default(), &was, &Dim { text: Some("3600".into()), before: "ca. ".into(), ..was.clone() });
        a.dim_frame();
        assert_eq!(texts(&a), ["ca. 3600"]);
        assert_eq!(a.dim_signs().iter().map(|s| s.1).collect::<Vec<_>>(), [false]);
        a.shapes.remove(0);
        a.dim_frame();
        assert_eq!(a.dim_signs().iter().map(|s| s.1).collect::<Vec<_>>(), [true]);
        // Saved with the look of the drawing.
        a.dims.style.decimals = 2;
        let bytes = crate::doc::write(&a.drawing()).expect("written");
        let mut b = ShapeApp::new("y", Lang::De);
        b.load_drawing(crate::doc::read(&bytes).expect("read").0, None);
        assert_eq!(b.dims.style.decimals, 2);
        assert_eq!(texts(&b), ["ca. 3600"]);
    }

    #[test]
    fn copies_and_ungrouping_hang_on_the_right_shapes() {
        let mut a = app();
        a.run("dim.linear");
        for p in [(10.0, 10.0), (50.0, 10.0), (30.0, 0.0)] {
            a.dim_point(p);
        }
        a.dims.tool = None;
        let on = |a: &ShapeApp, i: usize| a.shapes[i].dim.as_deref().and_then(|d| d.pts[0].to.as_ref().map(|o| o.shape));
        a.sel = a.shapes.iter().map(|s| s.id).collect();
        a.duplicate();
        assert_eq!((a.shapes.len(), on(&a, 3)), (4, Some(a.shapes[2].id)));
        a.sel = a.shapes.iter().skip(2).map(|s| s.id).collect();
        a.group_selection();
        a.dim_frame();
        a.ungroup_selection();
        a.dim_frame();
        assert_eq!(on(&a, 3), Some(a.shapes[2].id));
        // The first one still hangs on the first rectangle, also when that goes into a group.
        a.sel = vec![a.shapes[0].id, a.shapes[2].id];
        a.group_selection();
        a.dim_frame();
        assert!(a.dim_signs().is_empty());
        a.ungroup_selection();
        a.dim_frame();
        assert!(a.dim_signs().is_empty());
        assert_eq!(texts(&a), ["40", "40"]);
        // A dimension taken apart is lines and text.
        a.sel = a.shapes.iter().filter(|s| s.dim.is_some()).map(|s| s.id).collect();
        a.ungroup_selection();
        assert!(a.shapes.iter().all(|s| s.dim.is_none() && s.kind != Kind::Group));
        assert!(a.shapes.iter().any(|s| s.text == "40"));
    }

    #[test]
    fn the_cad_tab_is_off_at_first() {
        let mut a = ShapeApp::new("x", Lang::De);
        let shown = |a: &ShapeApp| crate::commands::TABS.iter().filter(|t| a.tab_shown(t)).count();
        let n = shown(&a);
        a.run("view.cad_tab");
        assert_eq!(shown(&a), n + 1);
        assert_eq!(crate::commands::TABS[a.tab].title, "tab.cad", "it opens");
        a.run("view.cad_tab");
        assert_eq!((shown(&a), a.tab), (n, 0));
    }
}
