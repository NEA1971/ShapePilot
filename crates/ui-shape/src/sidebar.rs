//! Side bars: docked left, right, top or bottom; each holds one or more contents (stencils, size
//! and position, shape data, …), chosen through their title. A bar can hide itself into a narrow
//! strip that opens while the pointer is over it.

use egui::{Color32, DragValue, Id, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::canvas::Sel;
use crate::page::{self, CLine, GuideCross};
use crate::widgets::icon_button;
use crate::{ShapeApp, commands, icons, tr};

/// Where a bar is docked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Left, Side::Right, Side::Top, Side::Bottom];

    fn i(self) -> usize {
        match self {
            Side::Left => 0,
            Side::Right => 1,
            Side::Top => 2,
            Side::Bottom => 3,
        }
    }

    fn code(self) -> &'static str {
        match self {
            Side::Left => "L",
            Side::Right => "R",
            Side::Top => "T",
            Side::Bottom => "B",
        }
    }

    fn from_code(c: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.code() == c)
    }

    /// The command that switches the bar on and off.
    pub fn cmd(self) -> &'static str {
        match self {
            Side::Left => "dock.left",
            Side::Right => "dock.right",
            Side::Top => "dock.top",
            Side::Bottom => "dock.bottom",
        }
    }

    pub fn from_cmd(id: &str) -> Option<Side> {
        Side::ALL.into_iter().find(|s| s.cmd() == id)
    }

    fn name(self) -> &'static str {
        match self {
            Side::Left => "bar.left",
            Side::Right => "bar.right",
            Side::Top => "bar.top",
            Side::Bottom => "bar.bottom",
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }
}

/// What a bar can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Content {
    Stencils,
    SizePosition,
    Format,
    ShapeData,
    Layers,
    PanZoom,
    Explorer,
    Lines,
}

impl Content {
    pub const ALL: [Content; 8] =
        [Content::Stencils, Content::SizePosition, Content::Format, Content::ShapeData, Content::Layers, Content::PanZoom, Content::Explorer, Content::Lines];

    fn i(self) -> usize {
        Content::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }

    /// The command that shows and hides it (its text is the content's name).
    pub fn cmd(self) -> &'static str {
        match self {
            Content::Stencils => "window.stencils",
            Content::SizePosition => "window.size_position",
            Content::Format => "window.format",
            Content::ShapeData => "window.shape_data",
            Content::Layers => "window.layers",
            Content::PanZoom => "window.pan_zoom",
            Content::Explorer => "window.explorer",
            Content::Lines => "window.lines",
        }
    }

    pub fn from_cmd(id: &str) -> Option<Content> {
        Content::ALL.into_iter().find(|c| c.cmd() == id)
    }

    fn code(self) -> &'static str {
        match self {
            Content::Stencils => "stencils",
            Content::SizePosition => "size",
            Content::Format => "format",
            Content::ShapeData => "data",
            Content::Layers => "layers",
            Content::PanZoom => "panzoom",
            Content::Explorer => "explorer",
            Content::Lines => "lines",
        }
    }

    fn from_code(c: &str) -> Option<Content> {
        Content::ALL.into_iter().find(|x| x.code() == c)
    }

    /// Where it goes when shown for the first time.
    fn home(self) -> Side {
        if self == Content::Stencils { Side::Left } else { Side::Right }
    }
}

/// One content in a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item {
    pub content: Content,
    pub collapsed: bool,
}

/// One bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bar {
    pub open: bool,
    /// Pinned bars take their place; unpinned ones shrink to a strip.
    pub pinned: bool,
    pub items: Vec<Item>,
}

/// All four bars.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebars {
    pub bars: [Bar; 4],
    /// Where each content was last (for showing it again).
    last: [Side; 8],
    /// Unpinned bars that are open because the pointer is over them, and their overlay rect.
    hover: [Option<Rect>; 4],
}

impl Default for Sidebars {
    fn default() -> Self {
        let bar = |open: bool, items: Vec<Content>| Bar { open, pinned: true, items: items.into_iter().map(|content| Item { content, collapsed: false }).collect() };
        Sidebars {
            bars: [bar(true, vec![Content::Stencils]), bar(false, vec![Content::SizePosition]), bar(false, vec![]), bar(false, vec![])],
            last: Content::ALL.map(Content::home),
            hover: [None; 4],
        }
    }
}

/// A change asked for in a bar, done after drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Act {
    Pin(Side),
    CloseBar(Side),
    Add(Side, Content),
    Replace(Side, usize, Content),
    Remove(Content),
    Move(Content, Side),
    Collapse(Side, usize),
}

impl Sidebars {
    pub fn bar(&self, side: Side) -> &Bar {
        &self.bars[side.i()]
    }

    /// Where a content is.
    pub fn locate(&self, c: Content) -> Option<(Side, usize)> {
        Side::ALL.into_iter().find_map(|s| self.bars[s.i()].items.iter().position(|it| it.content == c).map(|j| (s, j)))
    }

    /// Whether a content is visible (in an open bar).
    pub fn shown(&self, c: Content) -> bool {
        self.locate(c).is_some_and(|(s, _)| self.bars[s.i()].open)
    }

    pub fn remove(&mut self, c: Content) {
        if let Some((s, j)) = self.locate(c) {
            self.bars[s.i()].items.remove(j);
            self.last[c.i()] = s;
        }
    }

    /// Put a content at the end of a bar (taking it away from where it was) and open the bar.
    pub fn add(&mut self, side: Side, c: Content) {
        self.remove(c);
        let bar = &mut self.bars[side.i()];
        bar.items.push(Item { content: c, collapsed: false });
        bar.open = true;
        self.last[c.i()] = side;
    }

    /// Show `c` in place of item `idx` of a bar; if `c` is elsewhere it comes over from there.
    pub fn replace(&mut self, side: Side, idx: usize, c: Content) {
        let Some(old) = self.bars[side.i()].items.get(idx).map(|it| it.content) else { return };
        if old == c {
            return;
        }
        match self.locate(c) {
            Some((s, j)) if s == side => {
                // Both in this bar: swap them.
                self.bars[side.i()].items.swap(idx, j);
                return;
            }
            Some(_) => self.remove(c),
            None => {}
        }
        if let Some(it) = self.bars[side.i()].items.get_mut(idx) {
            *it = Item { content: c, collapsed: false };
        }
        self.last[old.i()] = side;
        self.last[c.i()] = side;
    }

    /// Show or hide a content.
    pub fn toggle(&mut self, c: Content) {
        if self.shown(c) {
            self.remove(c);
        } else {
            let side = self.locate(c).map_or(self.last[c.i()], |(s, _)| s);
            self.add(side, c);
        }
    }

    /// Open or close a bar.
    pub fn toggle_bar(&mut self, side: Side) {
        let bar = &mut self.bars[side.i()];
        bar.open = !bar.open;
    }

    /// As text for the settings: `L:1:1:stencils.0+lines.1/R:0:1:size.0/…`.
    pub fn to_code(&self) -> String {
        Side::ALL
            .iter()
            .map(|s| {
                let b = &self.bars[s.i()];
                let items: Vec<String> = b.items.iter().map(|it| format!("{}.{}", it.content.code(), u8::from(it.collapsed))).collect();
                format!("{}:{}:{}:{}", s.code(), u8::from(b.open), u8::from(b.pinned), items.join("+"))
            })
            .collect::<Vec<_>>()
            .join("/")
    }

    /// From [`Self::to_code`]; unknown parts are left out, every content appears at most once.
    pub fn from_code(text: &str) -> Sidebars {
        let mut out = Sidebars::default();
        for b in &mut out.bars {
            b.items.clear();
            b.open = false;
        }
        for part in text.split('/') {
            let f: Vec<&str> = part.split(':').collect();
            let Some(side) = f.first().and_then(|c| Side::from_code(c.trim())) else { continue };
            let bar = &mut out.bars[side.i()];
            bar.open = f.get(1).is_some_and(|v| v.trim() == "1");
            bar.pinned = f.get(2).is_none_or(|v| v.trim() != "0");
            for it in f.get(3).copied().unwrap_or("").split('+') {
                let (code, collapsed) = it.split_once('.').unwrap_or((it, "0"));
                if let Some(c) = Content::from_code(code.trim()) {
                    let seen = out.bars.iter().any(|b| b.items.iter().any(|x| x.content == c));
                    if !seen {
                        out.bars[side.i()].items.push(Item { content: c, collapsed: collapsed.trim() == "1" });
                        out.last[c.i()] = side;
                    }
                }
            }
        }
        out
    }

    fn apply(&mut self, a: Act) {
        match a {
            Act::Pin(s) => {
                let b = &mut self.bars[s.i()];
                b.pinned = !b.pinned;
                self.hover[s.i()] = None;
            }
            Act::CloseBar(s) => self.bars[s.i()].open = false,
            Act::Add(s, c) | Act::Move(c, s) => self.add(s, c),
            Act::Replace(s, i, c) => self.replace(s, i, c),
            Act::Remove(c) => self.remove(c),
            Act::Collapse(s, i) => {
                if let Some(it) = self.bars[s.i()].items.get_mut(i) {
                    it.collapsed = !it.collapsed;
                }
            }
        }
    }
}

/// A change asked for in the line list.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LineAct {
    Select(Sel),
    Delete(Sel),
    Guide(usize, f32),
    Cross(usize, GuideCross),
    CLine(usize, CLine),
}

const BAR_W: f32 = 240.0;
const BAR_H: f32 = 180.0;
const STRIP: f32 = 26.0;

impl ShapeApp {
    /// All open bars, before the drawing area takes the rest.
    pub(crate) fn sidebars(&mut self, ui: &mut Ui) {
        let mut acts = Vec::new();
        for side in Side::ALL {
            if !self.bars.bar(side).open {
                continue;
            }
            if self.bars.bar(side).pinned {
                self.bar_pinned(ui, side, &mut acts);
            } else {
                self.bar_strip(ui, side, &mut acts);
            }
        }
        for a in acts {
            self.bars.apply(a);
        }
    }

    fn bar_pinned(&mut self, ui: &mut Ui, side: Side, acts: &mut Vec<Act>) {
        let panel = match side {
            Side::Left => egui::Panel::left("sp_bar_left").default_size(BAR_W).min_size(150.0),
            Side::Right => egui::Panel::right("sp_bar_right").default_size(BAR_W).min_size(150.0),
            Side::Top => egui::Panel::top("sp_bar_top").default_size(BAR_H).min_size(80.0),
            Side::Bottom => egui::Panel::bottom("sp_bar_bottom").default_size(BAR_H).min_size(80.0),
        };
        panel.resizable(true).show(ui, |ui| self.bar_body(ui, side, acts));
    }

    /// An unpinned bar: a strip with the contents' symbols; over it, the bar opens on top of the
    /// drawing until the pointer leaves.
    fn bar_strip(&mut self, ui: &mut Ui, side: Side, acts: &mut Vec<Act>) {
        let panel = match side {
            Side::Left => egui::Panel::left("sp_strip_left"),
            Side::Right => egui::Panel::right("sp_strip_right"),
            Side::Top => egui::Panel::top("sp_strip_top"),
            Side::Bottom => egui::Panel::bottom("sp_strip_bottom"),
        };
        let lang = self.lang;
        let items = self.bars.bar(side).items.clone();
        let strip = panel
            .exact_size(STRIP)
            .resizable(false)
            .show(ui, |ui| {
                let inner = |ui: &mut Ui| {
                    if icon_button(ui, "pin-off", true).on_hover_text(tr(lang, "bar.pin")).clicked() {
                        acts.push(Act::Pin(side));
                    }
                    for it in &items {
                        let cmd = it.content.cmd();
                        let (rect, r) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::hover());
                        icons::paint(ui.painter(), commands::icon(cmd), rect.shrink(1.0), Color32::from_gray(70));
                        let _ = r.on_hover_text(tr(lang, cmd));
                    }
                };
                if side.vertical() {
                    ui.vertical_centered(inner);
                } else {
                    ui.horizontal_centered(inner);
                }
            })
            .response
            .rect;
        let pointer = ui.input(|i| i.pointer.latest_pos());
        let over = |r: Rect| pointer.is_some_and(|p| r.expand(6.0).contains(p));
        let was = self.bars.hover[side.i()];
        let open = over(strip) || was.is_some_and(over);
        if !open {
            self.bars.hover[side.i()] = None;
            return;
        }
        let (pos, size) = match side {
            Side::Left => (strip.right_top(), vec2(BAR_W, strip.height())),
            Side::Right => (pos2(strip.left() - BAR_W, strip.top()), vec2(BAR_W, strip.height())),
            Side::Top => (strip.left_bottom(), vec2(strip.width(), BAR_H)),
            Side::Bottom => (pos2(strip.left(), strip.top() - BAR_H), vec2(strip.width(), BAR_H)),
        };
        let id = Id::new(("sp_bar_overlay", side));
        let resp = egui::Area::new(id).order(Order::Foreground).fixed_pos(pos).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_size(size - vec2(16.0, 16.0));
                ui.set_max_size(size - vec2(16.0, 16.0));
                self.bar_body(ui, side, acts);
            });
        });
        self.bars.hover[side.i()] = Some(resp.response.rect);
    }

    /// The bar header (pin, add, close) and its contents.
    fn bar_body(&mut self, ui: &mut Ui, side: Side, acts: &mut Vec<Act>) {
        let lang = self.lang;
        let pinned = self.bars.bar(side).pinned;
        let items = self.bars.bar(side).items.clone();
        ui.horizontal(|ui| {
            let (icon, hint) = if pinned { ("pin", "bar.unpin") } else { ("pin-off", "bar.pin") };
            if icon_button(ui, icon, true).on_hover_text(tr(lang, hint)).clicked() {
                acts.push(Act::Pin(side));
            }
            ui.label(RichText::new(tr(lang, side.name())).weak().small());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, "x", true).on_hover_text(tr(lang, "bar.close_bar")).clicked() {
                    acts.push(Act::CloseBar(side));
                }
                let r = icon_button(ui, "plus", true).on_hover_text(tr(lang, "bar.add"));
                egui::Popup::menu(&r).show(|ui| {
                    for c in Content::ALL {
                        if items.iter().any(|it| it.content == c) {
                            continue;
                        }
                        if ui.button(tr(lang, c.cmd())).clicked() {
                            acts.push(Act::Add(side, c));
                            ui.close();
                        }
                    }
                });
            });
        });
        ui.separator();
        if items.is_empty() {
            ui.label(RichText::new(tr(lang, "bar.empty")).weak().small());
            return;
        }
        if side.vertical() {
            egui::ScrollArea::vertical().id_salt(("sp_bar_scroll", side)).auto_shrink([false, false]).show(ui, |ui| {
                for (idx, it) in items.iter().enumerate() {
                    self.bar_item(ui, side, idx, *it, acts);
                    ui.separator();
                }
            });
        } else {
            egui::ScrollArea::horizontal().id_salt(("sp_bar_scroll", side)).auto_shrink([false, false]).show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for (idx, it) in items.iter().enumerate() {
                        ui.allocate_ui(vec2(BAR_W, ui.available_height()), |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(BAR_W);
                                egui::ScrollArea::vertical().id_salt(("sp_bar_item_scroll", side, idx)).show(ui, |ui| {
                                    self.bar_item(ui, side, idx, *it, acts);
                                });
                            });
                        });
                        ui.separator();
                    }
                });
            });
        }
    }

    /// One content: title with chooser, collapse, move and close; then the content.
    fn bar_item(&mut self, ui: &mut Ui, side: Side, idx: usize, it: Item, acts: &mut Vec<Act>) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            let chevron = if it.collapsed { "chevron-right" } else { "chevron-down" };
            if icon_button(ui, chevron, true).on_hover_text(tr(lang, "bar.collapse")).clicked() {
                acts.push(Act::Collapse(side, idx));
            }
            egui::ComboBox::from_id_salt(("sp_bar_item", side, idx)).width(140.0).selected_text(RichText::new(tr(lang, it.content.cmd())).strong()).show_ui(
                ui,
                |ui| {
                    for c in Content::ALL {
                        if ui.selectable_label(c == it.content, tr(lang, c.cmd())).clicked() {
                            acts.push(Act::Replace(side, idx, c));
                        }
                    }
                },
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, "x", true).on_hover_text(tr(lang, "bar.close")).clicked() {
                    acts.push(Act::Remove(it.content));
                }
                let m = icon_button(ui, "ellipsis-vertical", true).on_hover_text(tr(lang, "bar.more"));
                egui::Popup::menu(&m).show(|ui| {
                    ui.label(RichText::new(tr(lang, "bar.move")).weak());
                    for to in Side::ALL {
                        if to != side && ui.button(tr(lang, to.name())).clicked() {
                            acts.push(Act::Move(it.content, to));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(tr(lang, "bar.close")).clicked() {
                        acts.push(Act::Remove(it.content));
                        ui.close();
                    }
                });
            });
        });
        if !it.collapsed {
            ui.push_id(("sp_bar_content", it.content), |ui| self.content_body(ui, it.content));
        }
    }

    fn content_body(&mut self, ui: &mut Ui, c: Content) {
        let lang = self.lang;
        match c {
            Content::PanZoom => self.pan_zoom_ui(ui),
            Content::Lines => self.lines_ui(ui),
            Content::Stencils => {
                ui.label(RichText::new(tr(lang, "stencils.empty")).small().weak());
            }
            _ => {
                ui.label(RichText::new(tr(lang, "bar.soon")).small().weak());
            }
        }
    }

    /// The page in small with the visible part as a frame: click or drag moves the view, the
    /// wheel zooms.
    fn pan_zoom_ui(&mut self, ui: &mut Ui) {
        let (pw, ph) = self.page.size_mm();
        let m = 0.08 * pw.max(ph);
        let (bx0, by1) = (-m, ph + m);
        let (bw, bh) = (pw + 2.0 * m, ph + 2.0 * m);
        let w = ui.available_width().clamp(100.0, 420.0);
        let h = (w * bh / bw).clamp(60.0, 320.0);
        let scale = (w / bw).min(h / bh);
        let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click_and_drag());
        let origin = rect.center() - vec2(bw * scale / 2.0, bh * scale / 2.0);
        let to_mini = |p: (f32, f32)| pos2(origin.x + (p.0 - bx0) * scale, origin.y + (by1 - p.1) * scale);
        let from_mini = |q: Pos2| (bx0 + (q.x - origin.x) / scale, by1 - (q.y - origin.y) / scale);
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 2.0, Color32::from_rgb(160, 168, 180));
        let page_rect = Rect::from_two_pos(to_mini((0.0, ph)), to_mini((pw, 0.0)));
        painter.rect_filled(page_rect, 0.0, Color32::WHITE);
        painter.rect_stroke(page_rect, 0.0, Stroke::new(1.0, Color32::from_gray(110)), StrokeKind::Outside);
        let v = self.canvas.view;
        let z = v.zoom.max(page::ZOOM_MIN);
        let (hw, hh) = (self.canvas.size.0 / 2.0 / z, self.canvas.size.1 / 2.0 / z);
        let view_rect = Rect::from_two_pos(to_mini((v.center.0 - hw, v.center.1 + hh)), to_mini((v.center.0 + hw, v.center.1 - hh)));
        painter.rect_stroke(view_rect.intersect(rect), 0.0, Stroke::new(1.5, Color32::from_rgb(210, 40, 30)), StrokeKind::Inside);
        if (resp.clicked() || resp.dragged())
            && let Some(p) = resp.interact_pointer_pos()
        {
            self.canvas.view.center = from_mini(p);
        }
        if resp.hovered() {
            let s = ui.input(|i| i.smooth_scroll_delta.y);
            if s != 0.0 {
                self.zoom_center((s * 0.0025).exp());
            }
        }
        ui.label(RichText::new(tr(self.lang, "panzoom.hint")).small().weak());
    }

    /// Guides, guide crosses and construction lines with their values.
    fn lines_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut acts: Vec<LineAct> = Vec::new();
        ui.horizontal(|ui| {
            let mut g = self.toggles.contains("view.guides");
            if ui.checkbox(&mut g, tr(lang, "view.guides")).changed() {
                self.run("view.guides");
            }
            let mut c = self.toggles.contains("view.clines");
            if ui.checkbox(&mut c, tr(lang, "view.clines")).changed() {
                self.run("view.clines");
            }
        });
        let page = self.page.clone();
        let sym = page.unit.symbol();
        let sel = self.canvas.selected;
        let drag = |ui: &mut Ui, v: &mut f32, suffix: &str| ui.add(DragValue::new(v).speed(0.1).max_decimals(3).suffix(suffix.to_string())).changed();
        let unit_suffix = format!(" {sym}");
        if page.guides.is_empty() && page.crosses.is_empty() && page.clines.is_empty() {
            ui.label(RichText::new(tr(lang, "lines.none")).small().weak());
            return;
        }
        egui::Grid::new("sp_lines").num_columns(3).spacing([6.0, 4.0]).striped(true).show(ui, |ui| {
            for (i, g) in page.guides.iter().enumerate() {
                let s = Sel::Guide(i);
                let name = tr(lang, if g.vertical { "lines.vertical" } else { "lines.horizontal" });
                if ui.selectable_label(sel == Some(s), name).clicked() {
                    acts.push(LineAct::Select(s));
                }
                let mut v = page.show_coord(g.pos, !g.vertical);
                ui.horizontal(|ui| {
                    ui.label(if g.vertical { "X" } else { "Y" });
                    if drag(ui, &mut v, &unit_suffix) {
                        acts.push(LineAct::Guide(i, page.from_shown(v, !g.vertical)));
                    }
                });
                if icon_button(ui, "x", true).on_hover_text(tr(lang, "lines.delete")).clicked() {
                    acts.push(LineAct::Delete(s));
                }
                ui.end_row();
            }
            for (i, c) in page.crosses.iter().enumerate() {
                let s = Sel::Cross(i);
                if ui.selectable_label(sel == Some(s), tr(lang, "lines.cross")).clicked() {
                    acts.push(LineAct::Select(s));
                }
                let (mut x, mut y) = (page.show_coord(c.x, false), page.show_coord(c.y, true));
                ui.horizontal(|ui| {
                    ui.label("X");
                    let cx = drag(ui, &mut x, &unit_suffix);
                    ui.label("Y");
                    let cy = drag(ui, &mut y, &unit_suffix);
                    if cx || cy {
                        acts.push(LineAct::Cross(i, GuideCross { x: page.from_shown(x, false), y: page.from_shown(y, true) }));
                    }
                });
                if icon_button(ui, "x", true).on_hover_text(tr(lang, "lines.delete")).clicked() {
                    acts.push(LineAct::Delete(s));
                }
                ui.end_row();
            }
            for (i, l) in page.clines.iter().enumerate() {
                let s = Sel::CLine(i);
                if ui.selectable_label(sel == Some(s), tr(lang, "lines.cline")).clicked() {
                    acts.push(LineAct::Select(s));
                }
                let (mut x, mut y, mut a) = (page.show_coord(l.point.0, false), page.show_coord(l.point.1, true), l.angle);
                ui.horizontal(|ui| {
                    ui.label("X");
                    let cx = drag(ui, &mut x, &unit_suffix);
                    ui.label("Y");
                    let cy = drag(ui, &mut y, &unit_suffix);
                    let ca = drag(ui, &mut a, " °");
                    if cx || cy || ca {
                        acts.push(LineAct::CLine(i, CLine::new((page.from_shown(x, false), page.from_shown(y, true)), a)));
                    }
                });
                if icon_button(ui, "x", true).on_hover_text(tr(lang, "lines.delete")).clicked() {
                    acts.push(LineAct::Delete(s));
                }
                ui.end_row();
            }
        });
        for a in acts {
            match a {
                LineAct::Select(s) => self.canvas.selected = Some(s),
                LineAct::Delete(s) => self.delete_sel(s),
                LineAct::Guide(i, pos) => {
                    if let Some(g) = self.page.guides.get_mut(i)
                        && pos.is_finite()
                    {
                        g.pos = pos;
                    }
                }
                LineAct::Cross(i, c) => {
                    if let Some(x) = self.page.crosses.get_mut(i)
                        && c.x.is_finite()
                        && c.y.is_finite()
                    {
                        *x = c;
                    }
                }
                LineAct::CLine(i, l) => {
                    if let Some(x) = self.page.clines.get_mut(i)
                        && l.point.0.is_finite()
                        && l.point.1.is_finite()
                    {
                        *x = l;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout() {
        let s = Sidebars::default();
        assert!(s.shown(Content::Stencils));
        assert_eq!(s.locate(Content::SizePosition), Some((Side::Right, 0)));
        assert!(!s.shown(Content::SizePosition), "right bar starts closed");
    }

    #[test]
    fn toggle_add_move_replace() {
        let mut s = Sidebars::default();
        s.toggle(Content::PanZoom);
        assert_eq!(s.locate(Content::PanZoom), Some((Side::Right, 1)));
        assert!(s.bar(Side::Right).open);
        s.toggle(Content::PanZoom);
        assert_eq!(s.locate(Content::PanZoom), None);
        // Shown again where it was last.
        s.add(Side::Bottom, Content::PanZoom);
        s.toggle(Content::PanZoom);
        s.toggle(Content::PanZoom);
        assert_eq!(s.locate(Content::PanZoom), Some((Side::Bottom, 0)));
        // Moving keeps every content once.
        s.add(Side::Left, Content::PanZoom);
        assert_eq!(s.locate(Content::PanZoom), Some((Side::Left, 1)));
        assert!(s.bar(Side::Bottom).items.is_empty());
        // Replace with a content from another bar: it comes over.
        s.replace(Side::Left, 0, Content::SizePosition);
        assert_eq!(s.locate(Content::SizePosition), Some((Side::Left, 0)));
        assert_eq!(s.locate(Content::Stencils), None);
        assert!(s.bar(Side::Right).items.is_empty());
        // Replace with one from the same bar: they swap.
        s.replace(Side::Left, 0, Content::PanZoom);
        assert_eq!(s.locate(Content::PanZoom), Some((Side::Left, 0)));
        assert_eq!(s.locate(Content::SizePosition), Some((Side::Left, 1)));
    }

    #[test]
    fn code_round_trip_and_junk() {
        let mut s = Sidebars::default();
        s.add(Side::Top, Content::Lines);
        s.bars[0].pinned = false;
        s.bars[2].items[0].collapsed = true;
        let t = Sidebars::from_code(&s.to_code());
        assert_eq!(t.bars, s.bars);
        let j = Sidebars::from_code("L:1:1:stencils.0+stencils.1+nonsense/X:1:1:lines.0/R:1");
        assert_eq!(j.bar(Side::Left).items.len(), 1);
        assert!(j.bar(Side::Right).open && j.bar(Side::Right).items.is_empty());
        assert_eq!(j.locate(Content::Lines), None);
    }
}
