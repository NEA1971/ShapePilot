//! The command line (1.22.3): commands by name, points and lengths typed or clicked, step by step.
//! Drawing and changing with points is done here ([`Work`]); for dimensions, construction lines and
//! the CAD tools the line leads the tool there is ([`ShapeApp::cmd_leads`]); every other command
//! just runs.

use std::collections::VecDeque;

use egui::{Align, Color32, CursorIcon, Id, Key, Layout, Modifiers, Pos2, RichText, Stroke, Ui, vec2};

use crate::cadui::CadTool;
use crate::clines::ClTool;
use crate::cmdwords::{self, Entry, Num, along};
use crate::page;
use crate::shapes::{Kind, P, Shape};
use crate::widgets::accent;
use crate::{Lang, ShapeApp, canvas, icons, tr};

/// Entries kept for the arrow keys, and messages.
const KEEP: usize = 100;
/// At most so many shapes are drawn as a preview.
const PREVIEW: usize = 300;

/// A command the line leads itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Line,
    Poly,
    Rect,
    Circle,
    Arc,
    Ellipse,
    Text,
    Move,
    Copy,
    Rotate,
    Mirror,
    Scale,
    Delete,
    Zoom,
}

impl Act {
    fn from_cmd(id: &str) -> Option<Act> {
        Some(match id {
            "draw.line" => Act::Line,
            "draw.polyline" => Act::Poly,
            "draw.rectangle" => Act::Rect,
            "cmd.circle" => Act::Circle,
            "draw.arc" => Act::Arc,
            "draw.ellipse" => Act::Ellipse,
            "tool.text" => Act::Text,
            "cmd.move" => Act::Move,
            "cmd.copy" => Act::Copy,
            "cmd.rotate" => Act::Rotate,
            "cmd.mirror" => Act::Mirror,
            "cmd.scale" => Act::Scale,
            "edit.delete" => Act::Delete,
            "cmd.zoom" => Act::Zoom,
            _ => return None,
        })
    }

    /// Works on the selected shapes.
    fn on_shapes(self) -> bool {
        matches!(self, Act::Move | Act::Copy | Act::Rotate | Act::Mirror | Act::Scale | Act::Delete)
    }
}

/// A choice offered in square brackets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Opt {
    Back,
    Close,
    Diameter,
    Radius,
    AsCopy,
    Reference,
    Yes,
    No,
    All,
    Page,
    Width,
    Window,
    Closer,
    Farther,
}

impl Opt {
    fn text(self) -> &'static str {
        match self {
            Opt::Back => "cmd.o_back",
            Opt::Close => "cmd.o_close",
            Opt::Diameter => "cmd.o_diameter",
            Opt::Radius => "cmd.o_radius",
            Opt::AsCopy => "cmd.o_copy",
            Opt::Reference => "cmd.o_ref",
            Opt::Yes => "cmd.o_yes",
            Opt::No => "cmd.o_no",
            Opt::All => "cmd.o_all",
            Opt::Page => "cmd.o_page",
            Opt::Width => "cmd.o_width",
            Opt::Window => "cmd.o_window",
            Opt::Closer => "cmd.o_closer",
            Opt::Farther => "cmd.o_farther",
        }
    }
}

/// A command at work.
#[derive(Clone, Debug)]
struct Work {
    act: Act,
    /// Shapes are still to be selected.
    selecting: bool,
    /// The points so far.
    pts: Vec<P>,
    /// The direction typed for the next point (`<45`).
    lock: Option<f64>,
    /// Circle: the diameter is asked for; turning: a copy is made; zoom: a window is drawn.
    flag: bool,
    /// Scaling: the length now, when the factor comes from two lengths.
    reference: Option<Option<f64>>,
    /// Lines made so far.
    made: Vec<u64>,
    page: (usize, bool),
}

/// A value for the step at work.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Val {
    At(P),
    /// As typed, and as a length on the page in mm.
    Num(f64, f64),
}

/// What the line asks for.
struct Step {
    prompt: &'static str,
    opts: &'static [Opt],
}

/// The command line's part of the window.
#[derive(Default)]
pub(crate) struct CmdLine {
    pub(crate) input: String,
    /// Give the field the keyboard.
    pub(crate) focus: bool,
    /// The field had the keyboard in the last frame.
    pub(crate) focused: bool,
    /// The messages above the line are shown.
    pub(crate) show_log: bool,
    log: VecDeque<(String, bool)>,
    past: Vec<String>,
    past_at: Option<usize>,
    last: Option<&'static str>,
    work: Option<Work>,
    /// The dimension, construction line or CAD tool at work was started here.
    lead: bool,
    /// The suggestion picked with the arrow keys.
    pick: usize,
    /// Where the pointer was last over the drawing.
    mouse: Option<P>,
}

fn dist(a: P, b: P) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn angle(a: P, b: P) -> f64 {
    (b.1 - a.1).atan2(b.0 - a.0).to_degrees()
}

/// Mirrored across the line through `a` and `b`, so that texts stay as upright as they can.
fn mirror(s: &mut Shape, a: P, b: P) {
    let w = angle(a, b).rem_euclid(180.0);
    let up = (45.0..135.0).contains(&w);
    s.flip(up, a);
    let turn = 2.0
        * if up {
            w - 90.0
        } else if w >= 135.0 {
            w - 180.0
        } else {
            w
        };
    if turn.abs() > 1e-9 {
        s.turn_about(turn, a);
    }
}

impl Work {
    fn step(&self) -> Step {
        let s = |prompt, opts| Step { prompt, opts };
        if self.selecting {
            return s("cmd.p_select", &[Opt::All]);
        }
        match (self.act, self.pts.len()) {
            (Act::Line | Act::Poly, 0) => s("cmd.p_first", &[]),
            (Act::Line | Act::Poly, 1) => s("cmd.p_next", &[Opt::Back]),
            (Act::Line | Act::Poly, 2) => s("cmd.p_next", &[Opt::Back]),
            (Act::Line | Act::Poly, _) => s("cmd.p_next", &[Opt::Close, Opt::Back]),
            (Act::Rect, 0) => s("cmd.p_corner", &[]),
            (Act::Rect, _) => s("cmd.p_corner2", &[]),
            (Act::Circle | Act::Ellipse, 0) => s("cmd.p_center", &[]),
            (Act::Circle, _) if self.flag => s("cmd.p_diameter", &[Opt::Radius]),
            (Act::Circle, _) => s("cmd.p_radius", &[Opt::Diameter]),
            (Act::Ellipse, 1) => s("cmd.p_axis", &[]),
            (Act::Ellipse, _) => s("cmd.p_axis2", &[]),
            (Act::Arc, 0) => s("cmd.p_start", &[]),
            (Act::Arc, 1) => s("cmd.p_through", &[]),
            (Act::Arc, _) => s("cmd.p_end", &[]),
            (Act::Text, _) => s("cmd.p_text", &[]),
            (Act::Move | Act::Copy | Act::Scale, 0) => s("cmd.p_base", &[]),
            (Act::Move | Act::Copy, _) => s("cmd.p_target", &[]),
            (Act::Rotate, 0) => s("cmd.p_pivot", &[]),
            (Act::Rotate, _) if self.flag => s("cmd.p_angle_copy", &[]),
            (Act::Rotate, _) => s("cmd.p_angle", &[Opt::AsCopy]),
            (Act::Mirror, 0) => s("cmd.p_axis_a", &[]),
            (Act::Mirror, 1) => s("cmd.p_axis_b", &[]),
            (Act::Mirror, _) => s("cmd.p_erase", &[Opt::Yes, Opt::No]),
            (Act::Scale, _) => match self.reference {
                None => s("cmd.p_factor", &[Opt::Reference]),
                Some(None) => s("cmd.p_ref_now", &[]),
                Some(Some(_)) => s("cmd.p_ref_new", &[]),
            },
            (Act::Delete, _) => s("cmd.p_select", &[Opt::All]),
            (Act::Zoom, 0) if self.flag => s("cmd.p_corner", &[]),
            (Act::Zoom, _) if self.flag => s("cmd.p_corner2", &[]),
            (Act::Zoom, _) => s("cmd.p_zoom", &[Opt::Page, Opt::Width, Opt::Window, Opt::Closer, Opt::Farther]),
        }
    }

    /// The mouse gives the value of this step.
    fn takes_clicks(&self) -> bool {
        !self.selecting
            && match self.act {
                Act::Mirror => self.pts.len() < 2,
                Act::Zoom => self.flag,
                Act::Scale => self.pts.is_empty() || self.reference.is_some(),
                Act::Delete => false,
                _ => true,
            }
    }

    /// A direction counts here: the switches Ortho and Polar act.
    fn directed(&self) -> bool {
        !self.pts.is_empty() && matches!(self.act, Act::Line | Act::Poly | Act::Move | Act::Copy | Act::Rotate | Act::Mirror | Act::Ellipse)
    }

    /// A number is a value of its own here, not the length to the next point.
    fn takes_number(&self) -> bool {
        match self.act {
            Act::Circle | Act::Rotate | Act::Scale => !self.pts.is_empty(),
            Act::Ellipse => self.pts.len() == 2,
            Act::Zoom => !self.flag,
            _ => false,
        }
    }
}

impl ShapeApp {
    pub(crate) fn cmd_shown(&self) -> bool {
        self.toggles.contains("view.cmdline")
    }

    /// Whether the tool at work was started in the line, which then takes its input.
    pub(crate) fn cmd_leads(&self) -> bool {
        self.cmd.lead && self.cmd_shown() && self.cmd_tool()
    }

    fn cmd_tool(&self) -> bool {
        self.dims.tool.is_some() || self.cad.tool.is_some() || self.canvas.tool.is_some()
    }

    fn cmd_busy(&self) -> bool {
        self.cmd.work.is_some() || self.cmd_leads()
    }

    /// Whether the field has the keyboard but nothing in it: shortcuts work as without it.
    pub(crate) fn cmd_idle_focus(&self) -> bool {
        self.cmd.focused && self.cmd.input.is_empty()
    }

    fn cmd_say(&mut self, text: impl Into<String>, error: bool) {
        self.cmd.log.push_back((text.into(), error));
        while self.cmd.log.len() > KEEP {
            self.cmd.log.pop_front();
        }
    }

    /// An error: in the status bar and among the messages.
    fn cmd_error(&mut self, id: &str) {
        let t = self.t(id);
        self.set_status(t.clone());
        self.cmd_say(t, true);
    }

    fn cmd_new(&self, act: Act) -> Work {
        Work {
            act,
            selecting: act.on_shapes() && self.sel.is_empty(),
            pts: Vec::new(),
            lock: None,
            flag: false,
            reference: None,
            made: Vec::new(),
            page: (self.current, self.editing_master()),
        }
    }

    /// Start a command from the line.
    pub(crate) fn cmd_start(&mut self, id: &'static str) {
        self.status = None;
        self.cmd.lead = false;
        self.cmd.work = None;
        self.cmd.last = Some(id);
        let name = cmdwords::name(self.lang, id);
        let Some(act) = Act::from_cmd(id) else {
            self.cmd_say(name.clone(), false);
            // A tool from the ribbon ends; what only switches or opens something leaves it.
            if CadTool::from_cmd(id).is_some() || ClTool::from_cmd(id).is_some() || crate::dimui::DimTool::from_cmd(id).is_some() {
                self.set_draw_tool(None);
                self.run(id);
                self.cmd.lead = true;
            } else {
                self.run(id);
            }
            if crate::commands::is_toggle(id) && id != "view.cmdline" {
                let on = self.t(if self.toggles.contains(id) { "cmd.on" } else { "cmd.off" });
                self.cmd_say(format!("{name}: {on}"), false);
            }
            if let Some(m) = self.status.clone() {
                self.cmd_say(m, true);
            }
            return;
        };
        self.finish_text_edit();
        if act == Act::Zoom {
            // Looking closer does not end anything but a drawing tool.
            self.set_draw_tool(None);
        } else {
            let sel = std::mem::take(&mut self.sel);
            self.set_draw_tool(None);
            self.canvas.selected = None;
            if act.on_shapes() {
                self.sel = sel;
            }
        }
        self.cmd_say(name, false);
        let w = self.cmd_new(act);
        let ready = act == Act::Delete && !w.selecting;
        self.cmd.work = Some(w);
        if ready {
            self.cmd_delete();
        }
    }

    fn cmd_delete(&mut self) {
        self.cmd.work = None;
        let n = self.sel.len();
        self.delete_selected_shapes();
        let gone = n - self.sel.len().min(n);
        self.cmd_say(self.t("cmd.deleted").replace("{n}", &gone.to_string()), false);
        if let Some(m) = self.status.clone() {
            self.cmd_say(m, true);
        }
    }

    /// End the command or tool without finishing what is not there yet.
    fn cmd_cancel(&mut self) {
        if let Some(w) = self.cmd.work.take() {
            self.cmd_made(&w);
        } else if self.cmd_leads() {
            self.set_draw_tool(None);
        }
        self.cmd.lead = false;
        self.cmd.input.clear();
        self.cmd_say(self.t("cmd.cancelled"), false);
    }

    /// The lines drawn stay and are selected together.
    fn cmd_made(&mut self, w: &Work) {
        if w.act == Act::Line {
            self.sel = w.made.clone();
            self.keep_selection_valid();
        }
    }

    // --- Points and values ---------------------------------------------------------------------

    /// Page mm per mm in the drawing.
    fn cmd_ratio(&self) -> f64 {
        self.dim_env().ratio
    }

    /// A typed length on the page.
    fn cmd_len(&self, n: Num) -> f64 {
        n.v * n.mm.unwrap_or_else(|| f64::from(self.page.unit.mm())) * self.cmd_ratio()
    }

    /// Ruler zero on the page.
    fn cmd_zero(&self) -> P {
        let z = self.page.ruler.zero_mm;
        (f64::from(z.0) * self.cmd_ratio(), f64::from(z.1) * self.cmd_ratio())
    }

    /// The point a typed entry stands for, from `from`.
    fn cmd_place(&self, e: Entry, from: Option<P>) -> Option<P> {
        let z = self.cmd_zero();
        match e {
            Entry::Xy { rel, x, y } => {
                let o = if rel { from? } else { z };
                Some((o.0 + self.cmd_len(x), o.1 + self.cmd_len(y)))
            }
            Entry::Polar { rel, len, angle } => Some(along(if rel { from? } else { z }, self.cmd_len(len), angle)),
            Entry::Angle(_) | Entry::One(_) => None,
        }
    }

    /// Where the next point goes for the pointer at `c`: along a typed direction, or by Ortho and
    /// Polar as long as it does not snap to a point of a shape.
    fn cmd_aim(&self, w: &Work, c: P) -> P {
        let Some(from) = w.pts.last().copied() else { return c };
        if let Some(a) = w.lock {
            let u = along((0.0, 0.0), 1.0, a);
            return along(from, (c.0 - from.0) * u.0 + (c.1 - from.1) * u.1, a);
        }
        if !w.directed() || self.canvas.snap_kind.is_some() {
            return c;
        }
        let step = if self.toggles.contains("draw.ortho") {
            90.0
        } else if self.toggles.contains("draw.polar") {
            f64::from(self.polar_step.max(1))
        } else {
            return c;
        };
        let a = (angle(from, c) / step).round() * step;
        let u = along((0.0, 0.0), 1.0, a);
        along(from, (c.0 - from.0) * u.0 + (c.1 - from.1) * u.1, a)
    }

    /// The value a typed entry gives for the step at work.
    fn cmd_value(&self, w: &Work, e: Entry) -> Result<Val, &'static str> {
        let from = w.pts.last().copied();
        match e {
            Entry::One(n) if w.takes_number() => Ok(Val::Num(n.v, self.cmd_len(n))),
            Entry::Angle(a) if w.act == Act::Rotate && !w.pts.is_empty() => Ok(Val::Num(a, 0.0)),
            Entry::One(n) => {
                let Some(from) = from else { return Err("cmd.need_point") };
                let a = match w.lock {
                    Some(a) => a,
                    None => {
                        let c = self.cmd.mouse.map(|c| self.cmd_aim(w, c)).filter(|c| dist(*c, from) > 1e-6).ok_or("cmd.need_direction")?;
                        // Without noise when it runs along the sheet.
                        match (c.0 - from.0, c.1 - from.1) {
                            (x, y) if y.abs() < 1e-6 * x.abs() => {
                                if x > 0.0 {
                                    0.0
                                } else {
                                    180.0
                                }
                            }
                            (x, y) if x.abs() < 1e-6 * y.abs() => {
                                if y > 0.0 {
                                    90.0
                                } else {
                                    270.0
                                }
                            }
                            _ => angle(from, c),
                        }
                    }
                };
                Ok(Val::At(along(from, self.cmd_len(n), a)))
            }
            _ => self.cmd_place(e, from).map(Val::At).ok_or(if from.is_none() { "cmd.need_first" } else { "cmd.need_point" }),
        }
    }

    /// The shapes a value makes of the points so far: for the preview and for carrying it out.
    /// Changed shapes keep their ids.
    fn cmd_result(&self, w: &Work, v: Val) -> Option<Vec<Shape>> {
        let p = w.pts.as_slice();
        let sel = |f: &dyn Fn(&mut Shape)| -> Vec<Shape> {
            let mut out = self.selected_shapes();
            out.iter_mut().for_each(f);
            out
        };
        let one = |s: Shape| Some(vec![s]);
        match (w.act, p, v) {
            (Act::Line, [.., a], Val::At(b)) if dist(*a, b) > 1e-6 => one(Shape::line(0, *a, b)),
            (Act::Poly, [.., a], Val::At(b)) => {
                let mut v = p.to_vec();
                if dist(*a, b) > 1e-6 {
                    v.push(b);
                }
                (v.len() > 1).then(|| vec![Shape::poly(0, &v, false)])
            }
            (Act::Rect, [a], Val::At(b)) if (a.0 - b.0).abs() > 1e-6 && (a.1 - b.1).abs() > 1e-6 => one(Shape::from_drag(0, Kind::Rect, *a, b)),
            (Act::Circle, [c], v) => {
                let r = match v {
                    Val::At(b) => dist(*c, b),
                    Val::Num(_, l) => l,
                } * if w.flag { 0.5 } else { 1.0 };
                (r > 1e-6).then(|| vec![Shape::from_drag(0, Kind::Ellipse, (c.0 - r, c.1 - r), (c.0 + r, c.1 + r))])
            }
            (Act::Ellipse, [c], Val::At(b)) if dist(*c, b) > 1e-6 => one(Shape::line(0, *c, b)),
            (Act::Ellipse, [c, a], v) => {
                let rx = dist(*c, *a);
                let t = angle(*c, *a);
                let ry = match v {
                    // How far from the first axis.
                    Val::At(b) => {
                        let u = along((0.0, 0.0), 1.0, t);
                        ((b.0 - c.0) * u.1 - (b.1 - c.1) * u.0).abs()
                    }
                    Val::Num(_, l) => l,
                };
                (ry > 1e-6).then(|| {
                    let mut s = Shape::from_drag(0, Kind::Ellipse, (c.0 - rx, c.1 - ry), (c.0 + rx, c.1 + ry));
                    s.angle = crate::shapes::norm_angle(t);
                    vec![s]
                })
            }
            (Act::Arc, [a], Val::At(b)) if dist(*a, b) > 1e-6 => one(Shape::line(0, *a, b)),
            (Act::Arc, [a, m], Val::At(b)) if dist(*a, b) > 1e-6 && dist(*m, b) > 1e-6 => one(Shape::arc(0, *a, *m, b)),
            (Act::Move | Act::Copy, [a], Val::At(b)) => Some(sel(&|s| s.shift((b.0 - a.0, b.1 - a.1)))),
            (Act::Rotate, [c], v) => {
                let deg = match v {
                    Val::At(b) if dist(*c, b) > 1e-6 => angle(*c, b),
                    Val::At(_) => return None,
                    Val::Num(a, _) => a,
                };
                Some(sel(&|s| s.turn_about(deg, *c)))
            }
            (Act::Mirror, [a], Val::At(b)) if dist(*a, b) > 1e-6 => Some(sel(&|s| mirror(s, *a, b))),
            (Act::Mirror, [a, b], _) => Some(sel(&|s| mirror(s, *a, *b))),
            (Act::Scale, [c], v) => {
                let f = match (w.reference, v) {
                    (None, Val::Num(f, _)) => f,
                    (Some(Some(was)), Val::Num(_, l)) => l / was,
                    (Some(Some(was)), Val::At(b)) => dist(*c, b) / was,
                    _ => return None,
                };
                (f.is_finite() && (1e-4..=1e4).contains(&f)).then(|| {
                    sel(&|s| {
                        s.scale_from_origin(f);
                        s.shift((c.0 * (1.0 - f), c.1 * (1.0 - f)));
                    })
                })
            }
            (Act::Zoom, [a], Val::At(b)) => one(Shape::from_drag(0, Kind::Rect, *a, b)),
            _ => None,
        }
    }

    /// Put changed shapes in the places of the selected ones.
    fn cmd_change(&mut self, new: Vec<Shape>) {
        self.remember();
        for n in new {
            if let Some(s) = self.shapes.iter_mut().find(|s| s.id == n.id) {
                *s = n;
            }
        }
        let sel = self.sel.clone();
        self.glue_moved(&sel);
    }

    /// Add shapes as copies; what was glued together inside stays so.
    fn cmd_add_copies(&mut self, new: &[Shape]) -> Vec<u64> {
        self.remember();
        // `next_id` is the last id given out.
        let mut next = self.next_id + 1;
        let mut copies = crate::array::copy_unit(new, &mut next);
        self.next_id = next - 1;
        self.fresh_copy_names(&mut copies);
        let ids: Vec<u64> = copies.iter().map(|s| s.id).collect();
        self.shapes.extend(copies);
        ids
    }

    /// The step at work gets a value.
    fn cmd_take(&mut self, v: Val) {
        let Some(mut w) = self.cmd.work.take() else { return };
        w.lock = None;
        // Steps that only gather points.
        let gathers = match w.act {
            Act::Line | Act::Rect | Act::Circle | Act::Move | Act::Copy | Act::Rotate | Act::Mirror | Act::Scale => w.pts.is_empty(),
            Act::Zoom => w.flag && w.pts.is_empty(),
            Act::Ellipse | Act::Arc => w.pts.len() < 2,
            Act::Poly => true,
            Act::Text | Act::Delete => false,
        };
        if gathers {
            if let Val::At(p) = v {
                let reach = f64::from(self.snap_px / self.canvas.view.zoom.max(page::ZOOM_MIN));
                if w.act == Act::Poly && w.pts.len() >= 3 && w.pts.first().is_some_and(|f| dist(*f, p) <= reach.min(0.5)) {
                    // Back at the start: closed.
                    self.add_shape(Shape::poly(0, &w.pts, true), false);
                    return;
                }
                if w.pts.last().is_none_or(|l| dist(*l, p) > 1e-6) {
                    w.pts.push(p);
                }
            }
            self.cmd.work = Some(w);
            return;
        }
        match (w.act, v) {
            (Act::Text, Val::At(p)) => {
                self.add_click_text(p);
                return;
            }
            (Act::Scale, v) if w.reference == Some(None) => {
                let l = match (v, w.pts.first()) {
                    (Val::Num(_, l), _) => l,
                    (Val::At(b), Some(c)) => dist(*c, b),
                    _ => 0.0,
                };
                if l > 1e-6 {
                    w.reference = Some(Some(l));
                } else {
                    self.cmd_error("cmd.need_length");
                }
                self.cmd.work = Some(w);
                return;
            }
            (Act::Zoom, Val::Num(pct, _)) => {
                if pct > 0.0 {
                    self.canvas.view.zoom = (page::ZOOM_100 * pct as f32 / 100.0).clamp(page::ZOOM_MIN, page::ZOOM_MAX);
                } else {
                    self.cmd_error("cmd.not_understood");
                    self.cmd.work = Some(w);
                }
                return;
            }
            (Act::Zoom, Val::At(b)) => {
                let Some(a) = w.pts.first().copied().filter(|a| (a.0 - b.0).abs() > 1e-6 && (a.1 - b.1).abs() > 1e-6) else {
                    self.cmd.work = Some(w);
                    return;
                };
                let size = ((b.0 - a.0).abs() as f32, (b.1 - a.1).abs() as f32);
                let v = &mut self.canvas.view;
                let (cw, ch) = if v.sideways() { (self.canvas.size.1, self.canvas.size.0) } else { self.canvas.size };
                v.zoom = (cw / size.0).min(ch / size.1).clamp(page::ZOOM_MIN, page::ZOOM_MAX);
                v.center = (((a.0 + b.0) / 2.0) as f32, ((a.1 + b.1) / 2.0) as f32);
                return;
            }
            (Act::Mirror, Val::At(b)) if w.pts.len() == 1 => {
                if w.pts.first().is_some_and(|a| dist(*a, b) > 1e-6) {
                    w.pts.push(b);
                }
                self.cmd.work = Some(w);
                return;
            }
            _ => {}
        }
        let Some(new) = self.cmd_result(&w, v) else {
            self.cmd_error("cmd.no_size");
            self.cmd.work = Some(w);
            return;
        };
        match (w.act, v) {
            (Act::Line, Val::At(b)) => {
                for s in new {
                    self.add_shape(s, false);
                    w.made.extend(self.shapes.last().map(|s| s.id));
                }
                w.pts.push(b);
                self.cmd.work = Some(w);
            }
            (Act::Copy, _) => {
                self.cmd_add_copies(&new);
                self.cmd.work = Some(w);
            }
            (Act::Rotate, _) if w.flag => {
                self.sel = self.cmd_add_copies(&new);
            }
            (Act::Move | Act::Rotate | Act::Scale, _) => self.cmd_change(new),
            _ => {
                for s in new {
                    self.add_shape(s, false);
                }
            }
        }
    }

    /// A choice in square brackets was made.
    fn cmd_choose(&mut self, o: Opt) {
        let Some(mut w) = self.cmd.work.take() else { return };
        match o {
            Opt::All => {
                self.select_all_shapes();
                self.cmd.work = Some(w);
                self.cmd_go();
                return;
            }
            Opt::Back => {
                w.lock = None;
                if w.act == Act::Line
                    && let Some(id) = w.made.pop()
                {
                    if self.shapes.last().is_some_and(|s| s.id == id) {
                        self.undo();
                    }
                }
                w.pts.pop();
            }
            Opt::Close => {
                let first = w.pts.first().copied();
                if w.act == Act::Poly {
                    self.add_shape(Shape::poly(0, &w.pts, true), false);
                } else if let Some(p) = first {
                    if w.pts.last().is_some_and(|l| dist(*l, p) > 1e-6) {
                        self.cmd.work = Some(w);
                        self.cmd_take(Val::At(p));
                        w = match self.cmd.work.take() {
                            Some(w) => w,
                            None => return,
                        };
                    }
                    self.cmd_made(&w);
                }
                return;
            }
            Opt::Diameter | Opt::AsCopy | Opt::Window => w.flag = true,
            Opt::Radius => w.flag = false,
            Opt::Reference => w.reference = Some(None),
            Opt::Yes | Opt::No => {
                if let (Some(b), Some(new)) = (w.pts.last().copied(), self.cmd_result(&w, Val::At((0.0, 0.0)))) {
                    let _ = b;
                    if o == Opt::Yes {
                        self.cmd_change(new);
                    } else {
                        self.sel = self.cmd_add_copies(&new);
                    }
                }
                return;
            }
            Opt::Page => {
                self.canvas.fit = Some(canvas::Fit::WholePage);
                return;
            }
            Opt::Width => {
                self.canvas.fit = Some(canvas::Fit::PageWidth);
                return;
            }
            Opt::Closer | Opt::Farther => {
                self.zoom_center(if o == Opt::Closer { 1.25 } else { 0.8 });
                return;
            }
        }
        self.cmd.work = Some(w);
    }

    /// Enter without anything typed while shapes are selected: on with them.
    fn cmd_go(&mut self) {
        if self.sel.is_empty() {
            self.cmd_error("cmd.none_selected");
            return;
        }
        self.finish_text_edit();
        match self.cmd.work.as_mut() {
            Some(w) if w.act == Act::Delete => self.cmd_delete(),
            Some(w) => w.selecting = false,
            None => {}
        }
    }

    /// Enter without anything typed: finish.
    fn cmd_finish(&mut self) {
        let Some(w) = self.cmd.work.clone() else { return };
        if w.selecting {
            return self.cmd_go();
        }
        match w.act {
            Act::Mirror if w.pts.len() == 2 => self.cmd_choose(Opt::No),
            Act::Poly if w.pts.len() > 1 => {
                self.cmd.work = None;
                self.add_shape(Shape::poly(0, &w.pts, false), false);
            }
            Act::Line | Act::Poly | Act::Copy | Act::Zoom => {
                self.cmd.work = None;
                self.cmd_made(&w);
            }
            _ if w.pts.is_empty() => self.cmd.work = None,
            _ => self.cmd_error("cmd.need_value"),
        }
    }

    // --- What is typed -------------------------------------------------------------------------

    /// Enter: take what was typed.
    pub(crate) fn cmd_enter(&mut self) {
        let text = std::mem::take(&mut self.cmd.input).trim().to_string();
        let pick = std::mem::take(&mut self.cmd.pick);
        self.cmd.past_at = None;
        self.cmd.focus = true;
        if !text.is_empty() {
            if self.cmd.past.last() != Some(&text) {
                self.cmd.past.push(text.clone());
            }
            if self.cmd.past.len() > KEEP {
                self.cmd.past.remove(0);
            }
        }
        if self.cmd.work.is_some() {
            self.cmd_enter_work(&text);
        } else if self.cmd_leads() {
            self.cmd_enter_tool(&text);
        } else if text.is_empty() {
            if let Some(id) = self.cmd.last {
                self.cmd_start(id);
            }
        } else {
            let hits = cmdwords::hits(self.lang, &text, 8);
            match hits.get(pick).or(hits.first()) {
                Some(h) => self.cmd_start(h.id),
                None => {
                    let m = self.t("cmd.unknown").replace("{x}", &text);
                    self.set_status(m.clone());
                    self.cmd_say(m, true);
                }
            }
        }
    }

    fn cmd_enter_work(&mut self, text: &str) {
        let Some(w) = self.cmd.work.clone() else { return };
        self.status = None;
        let step = w.step();
        self.cmd_say(format!("{} {text}", self.t(step.prompt)), false);
        if text.is_empty() {
            return self.cmd_finish();
        }
        let t = text.to_lowercase();
        let begins = |lang: Lang| step.opts.iter().find(|o| tr(lang, o.text()).to_lowercase().starts_with(&t)).copied();
        let (mine, other) = if self.lang == Lang::De { (Lang::De, Lang::En) } else { (Lang::En, Lang::De) };
        if let Some(o) = begins(mine).or_else(|| begins(other)) {
            return self.cmd_choose(o);
        }
        let Some(e) = cmdwords::entry(text, self.lang == Lang::De).filter(|_| !w.selecting) else {
            return self.cmd_error("cmd.not_understood");
        };
        if let Entry::Angle(a) = e
            && !(w.act == Act::Rotate && !w.pts.is_empty())
        {
            // The direction of the next point; its length or a click follows.
            if w.pts.is_empty() || !w.takes_clicks() {
                return self.cmd_error("cmd.need_first");
            }
            if let Some(w) = self.cmd.work.as_mut() {
                w.lock = Some(a);
            }
            return;
        }
        match self.cmd_value(&w, e) {
            Ok(v) => self.cmd_take(v),
            Err(m) => self.cmd_error(m),
        }
    }

    /// Input for a tool there is: dimensions, construction lines, CAD tools.
    fn cmd_enter_tool(&mut self, text: &str) {
        self.status = None;
        self.cmd_say(format!("{} {text}", self.cmd_tool_prompt()), false);
        if text.is_empty() {
            self.set_draw_tool(None);
            self.cmd.lead = false;
            return;
        }
        let german = self.lang == Lang::De;
        let nums = cmdwords::numbers(text, german);
        let e = cmdwords::entry(text, german);
        let show = |v: f64| format!("{v}");
        if let Some(tool) = self.cad.tool {
            let one = matches!(nums.as_deref(), Some([_])) || (tool == CadTool::Bevel && matches!(nums.as_deref(), Some([_, _])));
            if let (Some(i), Some(n), true) = (tool.field(), &nums, one) {
                // The tools read their lengths in the unit of the dimensions.
                let unit = f64::from(self.dims.style.unit.mm());
                let v: Vec<String> = n.iter().map(|n| show(n.v * n.mm.unwrap_or_else(|| f64::from(self.page.unit.mm())) / unit)).collect();
                if let Some(x) = self.cad.input.get_mut(i) {
                    *x = v.join("; ");
                }
            } else {
                match e.and_then(|e| self.cmd_place(e, self.cad.first.map(|f| f.1))) {
                    Some(p) => self.cad_click(p),
                    None => return self.cmd_error("cmd.not_understood"),
                }
            }
        } else if let Some(d) = self.dims.tool.clone() {
            let from = d.pts.last().map(|a| a.at);
            match e {
                Some(Entry::One(n)) if d.placing() => {
                    if let Some(t) = self.dims.tool.as_mut() {
                        // On paper, as in the tool's own field.
                        t.input = show(n.v * n.mm.unwrap_or(1.0));
                    }
                    self.dim_enter();
                }
                Some(e) => match self.cmd_place(e, from) {
                    Some(p) => self.dim_point(p),
                    None => return self.cmd_error("cmd.need_point"),
                },
                None => return self.cmd_error("cmd.not_understood"),
            }
        } else if let Some(d) = self.canvas.tool.clone() {
            let from = d.first.map(|p| (f64::from(p.0), f64::from(p.1)));
            let own = match e {
                Some(Entry::Angle(a)) if from.is_some() => Some(if d.tool == ClTool::Angle { show(a) } else { format!("<{}", show(a)) }),
                Some(Entry::One(n)) if d.tool == ClTool::Angle && from.is_some() => Some(show(n.v)),
                Some(Entry::One(n)) if d.tool == ClTool::Parallel && d.reference.is_some() => {
                    Some(show(n.v * n.mm.unwrap_or_else(|| f64::from(self.page.unit.mm())) / f64::from(self.page.unit.mm())))
                }
                _ => None,
            };
            if let Some(t) = own {
                if let Some(d) = self.canvas.tool.as_mut() {
                    d.input = t;
                }
                self.cl_enter();
            } else if d.wants_line() {
                return self.cmd_error("cl.no_line");
            } else {
                match e.and_then(|e| self.cmd_place(e, from)) {
                    Some(p) => self.cl_point((p.0 as f32, p.1 as f32)),
                    None => return self.cmd_error("cmd.not_understood"),
                }
            }
        }
        if let Some(m) = self.status.clone() {
            self.cmd_say(m, true);
        }
    }

    fn cmd_tool_prompt(&self) -> String {
        let t = if self.cad.tool.is_some() {
            self.cad_prompt()
        } else if let Some(d) = &self.dims.tool {
            d.prompt()
        } else if let Some(d) = &self.canvas.tool {
            d.prompt()
        } else {
            ""
        };
        let mut s = tr(self.lang, t).trim_end_matches(':').to_string();
        // The length that applies, to be typed over.
        if let Some(tool) = self.cad.tool
            && let Some(v) = tool.field().and_then(|i| self.cad.input.get(i))
        {
            let v = if self.lang == Lang::De { v.replace('.', ",") } else { v.clone() };
            s = format!("{} <{v} {}>  ·  {s}", tr(self.lang, crate::cadui::field_text(tool)), self.dims.style.unit.symbol());
        }
        s + ":"
    }

    // --- Mouse and keys ------------------------------------------------------------------------

    /// Mouse work of the command; whether it has the pointer.
    pub(crate) fn cmd_input(&mut self, ctx: &egui::Context, resp: &egui::Response) -> bool {
        if let Some(c) = self.canvas.cursor {
            self.cmd.mouse = Some((f64::from(c.0), f64::from(c.1)));
        }
        let Some(w) = self.cmd.work.clone().filter(Work::takes_clicks) else { return false };
        if resp.hovered() {
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
        if resp.clicked()
            && let Some(c) = self.cmd.mouse
        {
            self.status = None;
            let p = self.cmd_aim(&w, c);
            let (x, y) = (self.page.show_coord(p.0 as f32, false), self.page.show_coord(p.1 as f32, true));
            let k = self.page.unit.decimals();
            self.cmd_say(format!("{} {};{}", self.t(w.step().prompt), crate::num_text(x, k, self.lang), crate::num_text(y, k, self.lang)), false);
            self.cmd.input.clear();
            self.cmd_take(Val::At(p));
            self.cmd.focus = self.text_edit.is_none();
        }
        true
    }

    /// Keys for the line, before anything else gets them.
    pub(crate) fn cmd_keys(&mut self, ctx: &egui::Context) {
        if !self.cmd_shown() || self.backstage || self.text_edit.is_some() || !(self.cmd.focused || self.cmd_busy()) {
            return;
        }
        // Another field or a window has the keyboard.
        if !self.cmd.focused && ctx.egui_wants_keyboard_input() {
            return;
        }
        let key = |k: Key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if key(Key::Escape) {
            if self.cmd_busy() {
                self.cmd_cancel();
                self.cmd.focus = true;
            } else if self.cmd.input.is_empty() {
                self.cmd.focused = false;
                ctx.memory_mut(|m| m.surrender_focus(field()));
            } else {
                self.cmd.input.clear();
                self.cmd.past_at = None;
                self.cmd.focus = true;
            }
            return;
        }
        if !self.cmd.focused {
            return;
        }
        // Ctrl+Z in the middle of a command takes back its last point only.
        if self.cmd.input.is_empty() && self.cmd.work.is_some() && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
            if self.cmd.work.as_ref().is_some_and(|w| w.step().opts.contains(&Opt::Back)) {
                self.cmd_choose(Opt::Back);
            }
            return;
        }
        if self.cmd.input.is_empty() && !self.cmd_busy() && !self.sel.is_empty() && key(Key::Delete) {
            self.delete_selected_shapes();
            return;
        }
        let n = if self.cmd_busy() || self.cmd.past_at.is_some() { 0 } else { cmdwords::hits(self.lang, &self.cmd.input, 8).len() };
        if n > 0 {
            if key(Key::ArrowDown) {
                self.cmd.pick = (self.cmd.pick + 1) % n;
            }
            if key(Key::ArrowUp) {
                self.cmd.pick = (self.cmd.pick + n - 1) % n;
            }
            if key(Key::Tab)
                && let Some(h) = cmdwords::hits(self.lang, &self.cmd.input, 8).get(self.cmd.pick)
            {
                self.cmd.input = h.name.clone();
                self.cmd.pick = 0;
                cursor_to_end(ctx, &self.cmd.input);
            }
            return;
        }
        let _ = key(Key::Tab);
        let len = self.cmd.past.len();
        let at = self.cmd.past_at;
        let new = if key(Key::ArrowUp) {
            at.map_or(len.checked_sub(1), |i| Some(i.saturating_sub(1)))
        } else if key(Key::ArrowDown) {
            at.map(|i| i + 1)
        } else {
            return;
        };
        self.cmd.past_at = new.filter(|i| *i < len);
        self.cmd.input = self.cmd.past_at.and_then(|i| self.cmd.past.get(i)).cloned().unwrap_or_default();
        cursor_to_end(ctx, &self.cmd.input);
    }

    /// Before the frame's panels: a command ends when its page is left or another tool starts.
    fn cmd_check(&mut self) {
        let here = (self.current, self.editing_master());
        let other = self.cmd_tool()
            || self.draw_tool.is_some()
            || self.link_tool
            || self.conn_tool
            || self.tb_tool
            || self.pts_tool
            || self.opsui.tool.is_some();
        if self.cmd.work.as_ref().is_some_and(|w| w.page != here) || (self.cmd.work.is_some() && other) {
            self.cmd.work = None;
        }
        // Everything was let go of in between: ask again.
        if let Some(w) = self.cmd.work.as_mut()
            && w.act.on_shapes()
            && self.sel.is_empty()
        {
            w.selecting = true;
            w.pts.clear();
        }
        if !self.cmd_tool() {
            self.cmd.lead = false;
        }
    }

    // --- Drawn ---------------------------------------------------------------------------------

    /// The preview on the drawing.
    pub(crate) fn paint_cmd(&self, painter: &egui::Painter, to: &impl Fn(P) -> Pos2) {
        let Some(w) = self.cmd.work.as_ref().filter(|w| !w.selecting) else { return };
        let blue = accent();
        for p in w.pts.iter().skip(if matches!(w.act, Act::Line) { w.pts.len().saturating_sub(1) } else { 0 }) {
            painter.circle_stroke(to(*p), 4.0, Stroke::new(1.5, blue));
        }
        // What is typed counts, else the pointer.
        let typed = cmdwords::entry(&self.cmd.input, self.lang == Lang::De)
            .filter(|e| !matches!(e, Entry::Angle(_)) || w.act == Act::Rotate)
            .and_then(|e| self.cmd_value(w, e).ok());
        let mouse = self.canvas.cursor.map(|c| self.cmd_aim(w, (f64::from(c.0), f64::from(c.1))));
        let v = typed.or(mouse.filter(|_| w.takes_clicks()).map(Val::At));
        let v = if w.act == Act::Mirror && w.pts.len() == 2 { Some(Val::At((0.0, 0.0))) } else { v };
        let Some(v) = v else { return };
        for mut s in self.cmd_result(w, v).unwrap_or_default().into_iter().take(PREVIEW) {
            s.restyle(&|st| {
                st.line = st.line.map(|_| [30, 120, 230]);
                st.fill = None;
                st.text.color = [30, 120, 230];
            });
            crate::format::paint_shape(painter, &s, to, self.canvas.view.zoom, &self.fonts, false);
        }
        // Length and direction beside the pointer.
        if let (Some(a), Val::At(b), true) = (w.pts.last().copied(), v, w.directed() || matches!(w.act, Act::Circle | Act::Rect))
            && self.canvas.cursor.is_some()
        {
            if matches!(w.act, Act::Move | Act::Copy | Act::Rotate | Act::Mirror) {
                painter.line_segment([to(a), to(b)], Stroke::new(1.0, blue.gamma_multiply(0.6)));
            }
            let k = self.page.unit.decimals();
            let len = |v: f64| crate::num_text((v / self.cmd_ratio() / f64::from(self.page.unit.mm())) as f32, k, self.lang);
            let sym = self.page.unit.symbol();
            let text = match w.act {
                Act::Rect => format!("{} × {} {sym}", len((b.0 - a.0).abs()), len((b.1 - a.1).abs())),
                Act::Circle => format!("{} {sym}", len(dist(a, b))),
                Act::Rotate => format!("{}°", crate::num_text(angle(a, b) as f32, 1, self.lang)),
                _ => format!("{} {sym} < {}°", len(dist(a, b)), crate::num_text(angle(a, b) as f32, 1, self.lang)),
            };
            let g = painter.layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::BLACK);
            let r = egui::Align2::LEFT_TOP.anchor_size(to(b) + vec2(14.0, 14.0), g.size()).expand(3.0);
            painter.rect_filled(r, 3.0, Color32::from_white_alpha(230));
            painter.galley(r.min + vec2(3.0, 3.0), g, Color32::BLACK);
        }
    }

    /// The line above the status bar.
    pub(crate) fn cmd_panel(&mut self, ui: &mut Ui) {
        if !self.cmd_shown() {
            self.cmd.work = None;
            self.cmd.lead = false;
            self.cmd.focused = false;
            return;
        }
        self.cmd_check();
        let lang = self.lang;
        let step = self.cmd.work.as_ref().map(Work::step);
        let prompt = match &step {
            Some(s) => tr(lang, s.prompt).to_string(),
            None if self.cmd_leads() => self.cmd_tool_prompt(),
            None => tr(lang, "cmd.prompt").to_string(),
        };
        let lock = self.cmd.work.as_ref().and_then(|w| w.lock);
        let mut chosen = None;
        let mut start = None;
        let mut enter = false;
        let panel = egui::Panel::bottom("sp_cmdline").show(ui, |ui| {
            if self.cmd.show_log {
                egui::ScrollArea::vertical()
                    .id_salt("sp_cmd_log")
                    .max_height(84.0)
                    .min_scrolled_height(84.0)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        for (t, error) in &self.cmd.log {
                            let r = RichText::new(t).small();
                            ui.label(if *error { r.color(Color32::from_rgb(180, 40, 30)) } else { r.weak() });
                        }
                    });
                ui.separator();
            }
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
                icons::paint(ui.painter(), "square-terminal", rect, accent());
                ui.label(RichText::new(prompt).strong());
                if let Some(s) = step.filter(|s| !s.opts.is_empty()) {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    ui.label("[");
                    for (i, o) in s.opts.iter().enumerate() {
                        if i > 0 {
                            ui.label("/");
                        }
                        if ui.link(tr(lang, o.text())).clicked() {
                            chosen = Some(*o);
                        }
                    }
                    ui.label("]");
                    ui.spacing_mut().item_spacing.x = 8.0;
                }
                if let Some(a) = lock {
                    ui.label(RichText::new(format!("<{}°", crate::num_text(a as f32, 1, lang))).color(accent()));
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = crate::widgets::icon_button(ui, if self.cmd.show_log { "chevron-down" } else { "chevron-up" }, true)
                        .on_hover_text(tr(lang, "cmd.log"));
                    if r.clicked() {
                        self.cmd.show_log = !self.cmd.show_log;
                    }
                    let busy = self.cmd.work.is_some() || self.cmd.lead;
                    let number = self.cmd.work.as_ref().is_some_and(Work::takes_number);
                    let hint = tr(
                        lang,
                        if number {
                            "cmd.hint_num"
                        } else if busy {
                            "cmd.hint_busy"
                        } else {
                            "cmd.hint"
                        },
                    );
                    // Tab completes a name, it does not leave the field.
                    let edit =
                        egui::TextEdit::singleline(&mut self.cmd.input).id(field()).lock_focus(true).hint_text(hint).desired_width(f32::INFINITY);
                    let r = ui.add(edit);
                    if r.changed() {
                        self.cmd.pick = 0;
                        self.cmd.past_at = None;
                    }
                    enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    r
                })
                .inner
            })
            .inner
        });
        let r = panel.inner;
        // The tool's preview goes by what is typed.
        if r.changed() && self.cmd_leads() {
            if let Some(d) = self.dims.tool.as_mut() {
                d.input = self.cmd.input.clone();
            }
            if let Some(d) = self.canvas.tool.as_mut() {
                d.input = self.cmd.input.clone();
            }
        }
        // Suggestions above the field.
        let hits = if self.cmd_busy() || self.cmd.past_at.is_some() { Vec::new() } else { cmdwords::hits(lang, &self.cmd.input, 8) };
        if !hits.is_empty() && !enter {
            egui::Area::new(Id::new("sp_cmd_hits"))
                .order(egui::Order::Foreground)
                .pivot(egui::Align2::LEFT_BOTTOM)
                .fixed_pos(r.rect.left_top() + vec2(0.0, -4.0))
                .show(ui.ctx(), |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        egui::Grid::new("sp_cmd_hits_grid").num_columns(3).spacing([14.0, 4.0]).show(ui, |ui| {
                            for (i, h) in hits.iter().enumerate() {
                                if ui.selectable_label(i == self.cmd.pick.min(hits.len() - 1), RichText::new(&h.name).strong()).clicked() {
                                    start = Some(h.id);
                                }
                                ui.label(RichText::new(&h.short).monospace());
                                let help = cmdwords::help(lang, h.id);
                                let cut: String =
                                    if help.chars().count() > 90 { help.chars().take(88).chain(['…']).collect() } else { help.to_string() };
                                ui.label(RichText::new(cut).small().weak()).on_hover_text(help);
                                ui.end_row();
                            }
                        });
                    });
                });
        }
        if let Some(id) = start {
            self.cmd.input.clear();
            self.cmd_start(id);
            self.cmd.focus = true;
        }
        if let Some(o) = chosen {
            self.cmd_say(format!("{} {}", self.t(o.text()), ""), false);
            self.cmd.input.clear();
            self.cmd_choose(o);
            self.cmd.focus = true;
        }
        if enter {
            self.cmd_enter();
        }
        // While a command waits, typing goes to the line unless another field is used.
        let free = ui.ctx().memory(|m| m.focused().is_none()) && self.text_edit.is_none();
        if std::mem::take(&mut self.cmd.focus) || (free && self.cmd_busy()) {
            if self.text_edit.is_none() {
                ui.ctx().memory_mut(|m| m.request_focus(field()));
            }
        }
        self.cmd.focused = ui.ctx().memory(|m| m.has_focus(field()));
    }
}

/// The id of the input field.
fn field() -> Id {
    Id::new("sp_cmd_in")
}

/// Put the text cursor behind a text the program wrote.
fn cursor_to_end(ctx: &egui::Context, text: &str) {
    if let Some(mut st) = egui::TextEdit::load_state(ctx, field()) {
        let at = egui::text::CCursor::new(text.chars().count());
        st.cursor.set_char_range(Some(egui::text::CCursorRange::one(at)));
        st.store(ctx, field());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dim::Dim;

    fn app(shapes: Vec<Shape>) -> ShapeApp {
        let mut a = ShapeApp::new("x", Lang::De);
        a.doc.english = false;
        a.canvas.view.zoom = 4.0;
        a.toggles.insert("view.cmdline".into());
        for s in shapes {
            a.add_shape(s, false);
        }
        a.sel.clear();
        a
    }

    fn feed(a: &mut ShapeApp, list: &[&str]) {
        for t in list {
            a.cmd.input = (*t).to_string();
            a.cmd_enter();
        }
    }

    fn near(a: P, b: P) -> bool {
        dist(a, b) < 1e-6
    }

    /// Points that must be equal up to rounding.
    fn same(a: &[P], b: &[P]) {
        assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| near(*a, *b)), "{a:?} instead of {b:?}");
    }

    #[test]
    fn lines_by_points_lengths_and_directions() {
        let mut a = app(vec![]);
        a.cmd.mouse = Some((90.0, 10.3));
        a.toggles.insert("draw.ortho".into());
        feed(&mut a, &["linie", "10;10", "@50;0", "@20<90", "<180"]);
        assert!(a.cmd.work.as_ref().is_some_and(|w| w.lock == Some(180.0)));
        feed(&mut a, &["50", "s"]);
        assert!(a.cmd.work.is_none());
        let ends: Vec<P> = a.shapes.iter().map(|s| s.ends().1).collect();
        same(&ends, &[(60.0, 10.0), (60.0, 30.0), (10.0, 30.0), (10.0, 10.0)]);
        assert_eq!(a.sel.len(), 4, "the lines are selected together");
        // Each one is a step back.
        a.undo();
        assert_eq!(a.shapes.len(), 3);
        // Enter alone repeats; a number goes where the mouse points, by Ortho exactly across.
        feed(&mut a, &["", "0;0", "25", ""]);
        same(&[a.shapes[3].ends().1], &[(25.0, 0.0)]);
        // Back takes the last line away.
        feed(&mut a, &["L", "0;0", "@5;0", "@5;0", "z", "@0;7", ""]);
        assert_eq!(a.shapes.len(), 6);
        same(&[a.shapes[5].ends().1], &[(5.0, 7.0)]);
    }

    #[test]
    fn real_size_unit_and_ruler_zero() {
        let mut a = app(vec![]);
        a.page.scale = (1.0, 20.0);
        a.page.unit = page::Unit::Cm;
        a.page.ruler.zero_mm = (200.0, 400.0);
        feed(&mut a, &["rechteck", "0;0", "@60;1,2 m"]);
        assert_eq!(a.shapes[0].bounds(), (10.0, 20.0, 40.0, 80.0));
        a.lang = Lang::En;
        feed(&mut a, &["circle", "100,100", "d", "50 cm"]);
        let b = a.shapes[1].bounds();
        same(&[(b.0, b.1), (b.2, b.3)], &[(47.5, 57.5), (72.5, 82.5)]);
    }

    #[test]
    fn all_that_draws() {
        let mut a = app(vec![]);
        feed(&mut a, &["PL", "0;0", "@10;0", "@0;10", "schl"]);
        assert!(a.shapes[0].closed && a.shapes[0].pts.len() == 3);
        feed(&mut a, &["pl", "0;0", "@10;0", ""]);
        assert!(!a.shapes[1].closed);
        feed(&mut a, &["bogen", "0;0", "5;5", "10;0"]);
        assert_eq!(a.shapes[2].kind, Kind::Arc);
        feed(&mut a, &["ellipse", "50;50", "@20<30", "8"]);
        let e = &a.shapes[3];
        assert!((e.w - 40.0).abs() < 1e-9 && (e.h - 16.0).abs() < 1e-9 && (e.angle - 30.0).abs() < 1e-9);
        feed(&mut a, &["text", "30;40"]);
        assert!(a.text_edit.is_some() && near(a.shapes[4].pin, (30.0, 40.0)));
    }

    #[test]
    fn changing_shapes() {
        let r = || Shape::from_drag(0, Kind::Rect, (10.0, 10.0), (30.0, 20.0));
        let mut a = app(vec![r()]);
        // Nothing selected: it asks first.
        feed(&mut a, &["schieben", ""]);
        assert!(a.cmd.work.as_ref().is_some_and(|w| w.selecting));
        assert_eq!(a.status.as_deref(), Some(tr(Lang::De, "cmd.none_selected")));
        a.sel = vec![a.shapes[0].id];
        feed(&mut a, &["", "0;0", "@5;5"]);
        assert_eq!(a.shapes[0].bounds(), (15.0, 15.0, 35.0, 25.0));
        // Selected already: straight on. Copies go on until Enter.
        feed(&mut a, &["KO", "0;0", "@50;0", "@100;0", ""]);
        assert_eq!(a.shapes.len(), 3);
        assert_eq!((a.shapes[1].bounds().0, a.shapes[2].bounds().0), (65.0, 115.0), "both from the base point");
        assert_eq!(a.sel, vec![a.shapes[0].id]);
        feed(&mut a, &["dh", "15;15", "90"]);
        let b = a.shapes[0].bounds();
        same(&[(b.0, b.1), (b.2, b.3)], &[(5.0, 15.0), (15.0, 35.0)]);
        a.undo();
        // Mirrored across an upright axis: the original stays unless told otherwise.
        feed(&mut a, &["spiegeln", "40;0", "40;50", ""]);
        assert_eq!(a.shapes.len(), 4);
        let m = &a.shapes[3];
        assert!(near(m.pin, (55.0, 20.0)) && m.angle == 0.0, "texts stay upright");
        a.undo();
        a.sel = vec![a.shapes[0].id];
        feed(&mut a, &["sp", "40;0", "40;50", "j"]);
        assert_eq!(a.shapes.len(), 3);
        assert!(near(a.shapes[0].pin, (55.0, 20.0)));
        // By a factor, and by two lengths.
        feed(&mut a, &["v", "45;15", "2"]);
        let b = a.shapes[0].bounds();
        same(&[(b.0, b.1), (b.2, b.3)], &[(45.0, 15.0), (85.0, 35.0)]);
        feed(&mut a, &["v", "45;15", "b", "40", "10"]);
        assert!((a.shapes[0].w - 10.0).abs() < 1e-9 && (a.shapes[0].h - 5.0).abs() < 1e-9);
        feed(&mut a, &["e"]);
        assert_eq!(a.shapes.len(), 2);
        a.undo();
        assert_eq!(a.shapes.len(), 3);
    }

    #[test]
    fn mirroring_is_right_for_every_axis() {
        for w in [0.0, 20.0, 45.0, 70.0, 90.0, 120.0, 135.0, 170.0] {
            let mut s = Shape::poly(1, &[(10.0, 0.0), (30.0, 5.0), (12.0, 18.0)], true);
            s.turn_about(33.0, (0.0, 0.0));
            let (a, b) = ((4.0, 7.0), along((4.0, 7.0), 25.0, w));
            let want: Vec<P> = s
                .path()
                .iter()
                .map(|p| {
                    let u = along((0.0, 0.0), 1.0, w);
                    let k = (p.0 - a.0) * u.0 + (p.1 - a.1) * u.1;
                    let foot = (a.0 + k * u.0, a.1 + k * u.1);
                    (2.0 * foot.0 - p.0, 2.0 * foot.1 - p.1)
                })
                .collect();
            mirror(&mut s, a, b);
            same(&s.path(), &want);
        }
    }

    #[test]
    fn tools_take_their_input_from_the_line() {
        let mut a = app(vec![Shape::line(0, (0.0, 50.0), (100.0, 50.0))]);
        a.page.scale = (1.0, 10.0);
        a.page.unit = page::Unit::Cm;
        // 5 cm in real size: 5 mm on paper.
        feed(&mut a, &["versetzen", "5"]);
        assert!(a.cmd_leads() && a.cmd_tool_prompt().starts_with("Abstand <50 mm>"), "{}", a.cmd_tool_prompt());
        feed(&mut a, &["50;50", "50;40", ""]);
        assert!(!a.cmd_leads() && a.cad.tool.is_none());
        assert!((a.shapes[1].pin.1 - 45.0).abs() < 1e-6);
        feed(&mut a, &["bem", "0;50", "100;50", "50;70", ""]);
        a.dim_frame();
        assert_eq!(
            a.shapes.iter().filter_map(|s| s.dim.as_deref()).map(|d: &Dim| d.pts.iter().filter(|p| p.to.is_some()).count()).collect::<Vec<_>>(),
            [2]
        );
        assert!(a.dims.tool.is_none());
        feed(&mut a, &["klinie", "10;10", "<45", "0;0", "@5;0", ""]);
        assert_eq!(a.page.clines.iter().map(|l| l.angle).collect::<Vec<_>>(), [45.0, 0.0]);
        // A tool from the ribbon keeps its own bar.
        a.run("cad.trim");
        assert!(!a.cmd_leads());
    }

    #[test]
    fn other_commands_switches_and_mistakes() {
        let mut a = app(vec![]);
        feed(&mut a, &["Raster"]);
        assert!(!a.toggles.contains("view.grid"));
        assert!(a.cmd.log.back().is_some_and(|m| m.0.ends_with(": aus")), "{:?}", a.cmd.log);
        feed(&mut a, &["Seite einrichten"]);
        assert!(a.dialog.is_some());
        feed(&mut a, &["100;50"]);
        assert_eq!(a.status.as_deref(), Some("Unbekannter Befehl: 100;50"));
        feed(&mut a, &["linie", "@5;5"]);
        assert_eq!(a.status.as_deref(), Some(tr(Lang::De, "cmd.need_first")));
        feed(&mut a, &["quatsch"]);
        assert_eq!(a.status.as_deref(), Some(tr(Lang::De, "cmd.not_understood")));
        a.cmd.mouse = None;
        feed(&mut a, &["0;0", "50"]);
        assert_eq!(a.status.as_deref(), Some(tr(Lang::De, "cmd.need_direction")));
        a.cmd_cancel();
        feed(&mut a, &["zoom", "200"]);
        assert!((a.canvas.view.percent() - 200.0).abs() < 0.01 && a.cmd.work.is_none());
        feed(&mut a, &["z", "f", "100;100", "200;150"]);
        assert_eq!(a.canvas.view.center, (150.0, 125.0));
        // It is kept with the settings.
        a.cmd.show_log = true;
        let mut b = ShapeApp::new("x", Lang::De);
        assert!(!b.cmd_shown(), "off at first");
        b.apply_settings(&a.settings());
        assert!(b.cmd_shown() && b.cmd.show_log);
    }
}
