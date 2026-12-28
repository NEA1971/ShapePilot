//! Side bars: docked left, right, top or bottom; each holds one or more contents (stencils, size
//! and position, shape data, …), chosen through their title. A bar can hide itself into a narrow
//! strip that opens while the pointer is over it.

use egui::{Color32, CursorIcon, DragValue, Id, Key, LayerId, Order, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

use crate::canvas::Sel;
use crate::page::{self, CLine, GuideCross};
use crate::widgets::{accent, icon_button};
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

/// Marks a layout saved since 1.7.2 (format and object properties separate).
const LAYOUT_V2: &str = "V:2";

/// Width of the grip at the left of a content's title.
const GRIP_W: f32 = 12.0;

/// How many contents there are.
const N_CONTENT: usize = 8;

/// What a bar can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Content {
    Stencils,
    SizePosition,
    Props,
    Format,
    ShapeData,
    Layers,
    PanZoom,
    Lines,
}

impl Content {
    pub const ALL: [Content; N_CONTENT] = [
        Content::Stencils,
        Content::SizePosition,
        Content::Props,
        Content::Format,
        Content::ShapeData,
        Content::Layers,
        Content::PanZoom,
        Content::Lines,
    ];

    fn i(self) -> usize {
        Content::ALL.iter().position(|c| *c == self).unwrap_or(0)
    }

    /// The command that shows and hides it (its text is the content's name).
    pub fn cmd(self) -> &'static str {
        match self {
            Content::Stencils => "window.stencils",
            Content::SizePosition => "window.size_position",
            Content::Props => "window.props",
            Content::Format => "window.format",
            Content::ShapeData => "window.shape_data",
            Content::Layers => "window.layers",
            Content::PanZoom => "window.pan_zoom",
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
            Content::Props => "props",
            Content::Format => "format",
            Content::ShapeData => "data",
            Content::Layers => "layers",
            Content::PanZoom => "panzoom",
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

/// Position (outer, top left) and inner size of a floating window, in screen points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geom {
    pub pos: (f32, f32),
    pub size: (f32, f32),
}

/// Where a dragged content would go if dropped now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// Before item `usize` of a bar.
    Insert(Side, usize),
    /// At the end of a bar.
    Append(Side),
    /// Its own window at this pointer position (window coordinates).
    Float(Pos2),
}

/// Default size of a floating window.
const FLOAT_SIZE: (f32, f32) = (280.0, 360.0);

/// All four bars and the floating windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Sidebars {
    pub bars: [Bar; 4],
    /// Contents in their own windows.
    pub floating: Vec<Content>,
    /// Where each content was last docked (for docking it back or showing it again).
    last: [Side; N_CONTENT],
    /// Whether a content was floating when it was hidden.
    was_float: [bool; N_CONTENT],
    /// Where a floating window opens.
    spawn: [Option<Geom>; N_CONTENT],
    /// Where floating windows are now (stored on exit).
    geom: [Option<Geom>; N_CONTENT],
    /// Unpinned bars that are open because the pointer is over them, and their overlay rect.
    hover: [Option<Rect>; 4],
    /// The content being dragged by its grip.
    pub dnd: Option<Content>,
    /// Drop targets from this frame: items and bars.
    item_rects: Vec<(Side, usize, Rect)>,
    bar_rects: [Option<Rect>; 4],
    /// Bring all floating windows back next to the main window.
    pub home: bool,
    /// Last pointer position of a grip drag in the main window.
    dnd_last: Option<Pos2>,
    /// A content that just left the main window while dragged: its new window follows the mouse.
    start_drag: Option<Content>,
    /// A floating window dragged by its grip, to dock it if dropped over a bar or zone.
    redock: Option<Redock>,
}

/// A floating window being moved by its grip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Redock {
    content: Content,
    /// The grip point relative to the window's outer top left, in points.
    grab: Vec2,
    /// Window position seen last, and since when it has not moved.
    last: Option<(f32, f32)>,
    still_since: f64,
    /// Whether the window has moved since the grip was taken.
    moved: bool,
}

impl Default for Sidebars {
    fn default() -> Self {
        let bar = |open: bool, items: Vec<Content>| Bar { open, pinned: true, items: items.into_iter().map(|content| Item { content, collapsed: true }).collect() };
        Sidebars {
            bars: [bar(true, vec![Content::Stencils]), bar(false, vec![Content::SizePosition]), bar(false, vec![]), bar(false, vec![])],
            floating: Vec::new(),
            last: Content::ALL.map(Content::home),
            was_float: [false; N_CONTENT],
            spawn: [None; N_CONTENT],
            geom: [None; N_CONTENT],
            hover: [None; 4],
            dnd: None,
            item_rects: Vec::new(),
            bar_rects: [None; 4],
            home: false,
            dnd_last: None,
            start_drag: None,
            redock: None,
        }
    }
}

/// What a bar's context menu is about: the bar and the content under the pointer.
#[derive(Clone, Debug, PartialEq)]
struct BarMenu {
    side: Side,
    content: Option<Content>,
    pinned: bool,
    present: Vec<Content>,
    collapsed: (bool, bool),
}

/// Temp data: the bar menu of the content being drawn (for the end of the content's own
/// menus), and a change chosen there.
const BAR_MENU_CTX: &str = "sp_bar_menu_ctx";
const BAR_MENU_ACT: &str = "sp_bar_menu_act";

/// The entries of a bar's context menu; returns the chosen change.
fn bar_menu_items(ui: &mut Ui, lang: crate::Lang, m: &BarMenu) -> Option<Act> {
    let mut act = None;
    ui.menu_button(tr(lang, "bar.add"), |ui| {
        for c in Content::ALL {
            if !m.present.contains(&c) && ui.button(tr(lang, c.cmd())).clicked() {
                act = Some(Act::Add(m.side, c));
                ui.close();
            }
        }
    });
    if ui.add_enabled(m.content.is_some(), egui::Button::new(tr(lang, "bar.remove"))).clicked()
        && let Some(c) = m.content
    {
        act = Some(Act::Remove(c));
        ui.close();
    }
    ui.add_enabled_ui(m.content.is_some(), |ui| {
        ui.menu_button(tr(lang, "bar.to_other"), |ui| {
            let Some(c) = m.content else { return };
            for to in Side::ALL {
                if to != m.side && ui.button(tr(lang, to.name())).clicked() {
                    act = Some(Act::Move(c, to));
                    ui.close();
                }
            }
            if ui.button(tr(lang, "bar.float")).clicked() {
                act = Some(Act::Float(c));
                ui.close();
            }
        });
    });
    ui.separator();
    // On a content: its own sections (stencils, groups of the object properties); contents
    // without sections have nothing to fold. On the bar itself: the contents.
    if let Some(c) = m.content {
        let all = match c {
            Content::Stencils => Some(Act::StencilsAll as fn(bool) -> Act),
            Content::Format => Some(Act::FormatAll as fn(bool) -> Act),
            Content::Props => Some(Act::PropsAll as fn(bool) -> Act),
            _ => None,
        };
        if let Some(f) = all {
            if ui.button(tr(lang, "bar.sections_collapse")).clicked() {
                act = Some(f(false));
                ui.close();
            }
            if ui.button(tr(lang, "bar.sections_expand")).clicked() {
                act = Some(f(true));
                ui.close();
            }
        }
    } else {
        if ui.add_enabled(m.collapsed.1, egui::Button::new(tr(lang, "bar.collapse_all"))).clicked() {
            act = Some(Act::CollapseAll(m.side, true));
            ui.close();
        }
        if ui.add_enabled(m.collapsed.0, egui::Button::new(tr(lang, "bar.expand_all"))).clicked() {
            act = Some(Act::CollapseAll(m.side, false));
            ui.close();
        }
    }
    ui.separator();
    if ui.button(tr(lang, if m.pinned { "bar.unpin" } else { "bar.pin" })).clicked() {
        act = Some(Act::Pin(m.side));
        ui.close();
    }
    if ui.button(tr(lang, "bar.close_bar")).clicked() {
        act = Some(Act::CloseBar(m.side));
        ui.close();
    }
    act
}

/// The bar's entries at the end of a content's own context menu (only while the content is
/// drawn in a bar).
pub(crate) fn bar_menu_tail(ui: &mut Ui, lang: crate::Lang) {
    let Some(m) = ui.ctx().data(|d| d.get_temp::<Option<BarMenu>>(Id::new(BAR_MENU_CTX))).flatten() else { return };
    ui.separator();
    if let Some(a) = bar_menu_items(ui, lang, &m) {
        ui.ctx().data_mut(|d| d.insert_temp(Id::new(BAR_MENU_ACT), Some(a)));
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
    /// Collapse (true) or expand all contents of a bar.
    CollapseAll(Side, bool),
    /// Open (true) or close all stencils in the Schablonen content.
    StencilsAll(bool),
    /// Open or close all groups of the format.
    FormatAll(bool),
    /// Open or close all groups of the object properties.
    PropsAll(bool),
    StartDrag(Content),
    Float(Content),
    DockBack(Content),
}

impl Sidebars {
    pub fn bar(&self, side: Side) -> &Bar {
        &self.bars[side.i()]
    }

    /// Where a content is.
    pub fn locate(&self, c: Content) -> Option<(Side, usize)> {
        Side::ALL.into_iter().find_map(|s| self.bars[s.i()].items.iter().position(|it| it.content == c).map(|j| (s, j)))
    }

    /// Whether a content is in its own window.
    pub fn is_floating(&self, c: Content) -> bool {
        self.floating.contains(&c)
    }

    /// Whether a content is visible (in an open bar or its own window).
    pub fn shown(&self, c: Content) -> bool {
        self.is_floating(c) || self.locate(c).is_some_and(|(s, _)| self.bars[s.i()].open)
    }

    /// Shown and not collapsed.
    pub fn open_to_see(&self, c: Content) -> bool {
        self.is_floating(c) || self.locate(c).and_then(|(s, j)| self.bars[s.i()].items.get(j).filter(|_| self.bars[s.i()].open)).is_some_and(|it| !it.collapsed)
    }

    pub fn remove(&mut self, c: Content) {
        if let Some((s, j)) = self.locate(c) {
            self.bars[s.i()].items.remove(j);
            self.last[c.i()] = s;
            self.was_float[c.i()] = false;
        }
        if let Some(j) = self.floating.iter().position(|x| *x == c) {
            self.floating.remove(j);
            self.was_float[c.i()] = true;
            if let Some(g) = self.geom[c.i()] {
                self.spawn[c.i()] = Some(g);
            }
        }
    }

    /// Put a content at the end of a bar (taking it away from where it was) and open the bar.
    pub fn add(&mut self, side: Side, c: Content) {
        let n = self.bars[side.i()].items.len();
        self.insert(side, n + 1, c);
    }

    /// Put a content before item `idx` of a bar (counted before taking it away from where it was).
    pub fn insert(&mut self, side: Side, idx: usize, c: Content) {
        let mut idx = idx;
        if let Some((s, j)) = self.locate(c)
            && s == side
            && j < idx
        {
            idx -= 1;
        }
        let collapsed = self.locate(c).and_then(|(s, j)| self.bars[s.i()].items.get(j)).is_some_and(|it| it.collapsed);
        self.remove(c);
        let bar = &mut self.bars[side.i()];
        let idx = idx.min(bar.items.len());
        bar.items.insert(idx, Item { content: c, collapsed });
        bar.open = true;
        self.last[c.i()] = side;
        self.was_float[c.i()] = false;
    }

    /// Show a content in its own window, at `pos` (screen points) or where it was last.
    pub fn float(&mut self, c: Content, pos: Option<(f32, f32)>) {
        self.remove(c);
        self.floating.push(c);
        self.was_float[c.i()] = false;
        let size = self.geom[c.i()].or(self.spawn[c.i()]).map_or(FLOAT_SIZE, |g| g.size);
        if let Some(pos) = pos {
            self.spawn[c.i()] = Some(Geom { pos, size });
        }
    }

    /// Dock a floating content back where it was docked last.
    pub fn dock_back(&mut self, c: Content) {
        let side = self.last[c.i()];
        self.add(side, c);
    }

    /// Where a dragged content goes when dropped at `p` (window coordinates); `screen` is the
    /// whole window, whose edges are docking zones.
    pub fn drop_target(&self, p: Pos2, screen: Rect) -> Target {
        for (side, idx, r) in &self.item_rects {
            if r.contains(p) {
                let before = if side.vertical() { p.y < r.center().y } else { p.x < r.center().x };
                return Target::Insert(*side, if before { *idx } else { idx + 1 });
            }
        }
        for s in Side::ALL {
            if self.bar_rects[s.i()].is_some_and(|r| r.contains(p)) {
                return Target::Append(s);
            }
        }
        for s in Side::ALL {
            if zone(screen, s).contains(p) {
                return Target::Append(s);
            }
        }
        Target::Float(p)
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
            _ => self.remove(c),
        }
        if let Some(it) = self.bars[side.i()].items.get_mut(idx) {
            *it = Item { content: c, collapsed: true };
        }
        self.last[old.i()] = side;
        self.last[c.i()] = side;
    }

    /// Show or hide a content.
    pub fn toggle(&mut self, c: Content) {
        if self.shown(c) {
            self.remove(c);
        } else if self.was_float[c.i()] {
            self.float(c, None);
        } else {
            let side = self.locate(c).map_or(self.last[c.i()], |(s, _)| s);
            self.add(side, c);
        }
    }

    /// Show a content: add it where it was last, open its bar and expand it.
    pub fn reveal(&mut self, c: Content) {
        if !self.shown(c) {
            self.toggle(c);
        }
        if let Some((s, j)) = self.locate(c) {
            self.bars[s.i()].open = true;
            if let Some(it) = self.bars[s.i()].items.get_mut(j) {
                it.collapsed = false;
            }
        }
    }

    /// Open or close a bar.
    pub fn toggle_bar(&mut self, side: Side) {
        let bar = &mut self.bars[side.i()];
        bar.open = !bar.open;
    }

    /// As text for the settings: `L:1:1:stencils.0+lines.1/R:0:1:size.0/…/F:panzoom@x,y,w,h`.
    pub fn to_code(&self) -> String {
        let mut parts: Vec<String> = Side::ALL
            .iter()
            .map(|s| {
                let b = &self.bars[s.i()];
                let items: Vec<String> = b.items.iter().map(|it| format!("{}.{}", it.content.code(), u8::from(it.collapsed))).collect();
                format!("{}:{}:{}:{}", s.code(), u8::from(b.open), u8::from(b.pinned), items.join("+"))
            })
            .collect();
        let floats: Vec<String> = self
            .floating
            .iter()
            .map(|c| match self.geom[c.i()].or(self.spawn[c.i()]) {
                Some(g) => format!("{}@{},{},{},{}", c.code(), g.pos.0.round() as i32, g.pos.1.round() as i32, g.size.0.round() as i32, g.size.1.round() as i32),
                None => c.code().to_string(),
            })
            .collect();
        parts.push(format!("F:{}", floats.join("+")));
        parts.push(LAYOUT_V2.to_string());
        parts.join("/")
    }

    /// From [`Self::to_code`]; unknown parts are left out, every content appears at most once.
    pub fn from_code(text: &str) -> Sidebars {
        // Up to 1.7.1 "Objekteigenschaften" held the format too; it is now two contents, and
        // where the old one was, the object properties come first and the format below.
        let split = !text.split('/').any(|p| p.trim() == LAYOUT_V2);
        let mut out = Sidebars::default();
        for b in &mut out.bars {
            b.items.clear();
            b.open = false;
        }
        for part in text.split('/') {
            let f: Vec<&str> = part.split(':').collect();
            if f.first().is_some_and(|c| c.trim() == "F") {
                for it in f.get(1).copied().unwrap_or("").split('+') {
                    let (code, geom) = it.split_once('@').unwrap_or((it, ""));
                    let Some(c) = Content::from_code(code.trim()) else { continue };
                    if out.locate(c).is_some() || out.floating.contains(&c) {
                        continue;
                    }
                    let n: Vec<f32> = geom.split(',').filter_map(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).collect();
                    if let [x, y, w, h] = n[..] {
                        let g = Geom { pos: (x.clamp(-20_000.0, 20_000.0), y.clamp(-20_000.0, 20_000.0)), size: (w.clamp(150.0, 4000.0), h.clamp(100.0, 4000.0)) };
                        out.spawn[c.i()] = Some(g);
                    }
                    if split && c == Content::Format && !out.floating.contains(&Content::Props) && out.locate(Content::Props).is_none() {
                        out.floating.push(Content::Props);
                    }
                    out.floating.push(c);
                }
                continue;
            }
            let Some(side) = f.first().and_then(|c| Side::from_code(c.trim())) else { continue };
            let bar = &mut out.bars[side.i()];
            bar.open = f.get(1).is_some_and(|v| v.trim() == "1");
            bar.pinned = f.get(2).is_none_or(|v| v.trim() != "0");
            for it in f.get(3).copied().unwrap_or("").split('+') {
                let (code, collapsed) = it.split_once('.').unwrap_or((it, "0"));
                if let Some(c) = Content::from_code(code.trim()) {
                    let seen = out.bars.iter().any(|b| b.items.iter().any(|x| x.content == c)) || out.floating.contains(&c);
                    if !seen {
                        let props_seen = out.bars.iter().any(|b| b.items.iter().any(|x| x.content == Content::Props)) || out.floating.contains(&Content::Props);
                        if split && c == Content::Format && !props_seen {
                            out.bars[side.i()].items.push(Item { content: Content::Props, collapsed: collapsed.trim() == "1" });
                            out.last[Content::Props.i()] = side;
                        }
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
            Act::StencilsAll(_) | Act::FormatAll(_) | Act::PropsAll(_) => {}
            Act::CollapseAll(s, on) => {
                for it in &mut self.bars[s.i()].items {
                    it.collapsed = on;
                }
            }
            Act::StartDrag(c) => self.dnd = Some(c),
            Act::Float(c) => self.float(c, None),
            Act::DockBack(c) => self.dock_back(c),
        }
    }
}

/// The docking zone along one edge of the window while dragging.
fn zone(screen: Rect, side: Side) -> Rect {
    const T: f32 = 28.0;
    const M: f32 = 80.0;
    match side {
        Side::Left => Rect::from_min_max(pos2(screen.left(), screen.top() + M), pos2(screen.left() + T, screen.bottom() - M)),
        Side::Right => Rect::from_min_max(pos2(screen.right() - T, screen.top() + M), pos2(screen.right(), screen.bottom() - M)),
        Side::Top => Rect::from_min_max(pos2(screen.left() + M, screen.top()), pos2(screen.right() - M, screen.top() + T)),
        Side::Bottom => Rect::from_min_max(pos2(screen.left() + M, screen.bottom() - T), pos2(screen.right() - M, screen.bottom())),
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
        self.bars.item_rects.clear();
        self.bars.bar_rects = [None; 4];
        for side in Side::ALL {
            if !self.bars.bar(side).open {
                continue;
            }
            let rect = if self.bars.bar(side).pinned { self.bar_pinned(ui, side, &mut acts) } else { self.bar_strip(ui, side, &mut acts) };
            self.bars.bar_rects[side.i()] = Some(rect);
        }
        if let Some(a) = ui.ctx().data_mut(|d| d.remove_temp::<Option<Act>>(Id::new(BAR_MENU_ACT))).flatten() {
            acts.push(a);
        }
        for a in acts {
            match a {
                Act::StencilsAll(open) => self.stencils.set_all = Some(open),
                Act::FormatAll(open) => self.fmt.all = Some(open),
                Act::PropsAll(open) => self.fmt.props_all = Some(open),
                a => self.bars.apply(a),
            }
        }
    }

    /// The bar's menu for this side, with the content at `p` (screen) if any.
    fn bar_menu(&self, side: Side, p: Option<Pos2>) -> BarMenu {
        let bar = self.bars.bar(side);
        let content = p.and_then(|p| {
            self.bars.item_rects.iter().find(|(s, _, r)| *s == side && r.contains(p)).and_then(|(_, i, _)| bar.items.get(*i)).map(|it| it.content)
        });
        BarMenu {
            side,
            content,
            pinned: bar.pinned,
            present: bar.items.iter().map(|it| it.content).collect(),
            collapsed: (bar.items.iter().any(|it| it.collapsed), bar.items.iter().any(|it| !it.collapsed)),
        }
    }

    /// Right-click anywhere in a bar (where no content opened its own menu) opens the bar's
    /// menu.
    fn bar_context(&mut self, ui: &Ui, side: Side, rect: Rect, acts: &mut Vec<Act>) {
        let ctx = ui.ctx().clone();
        let id = Id::new(("sp_bar_menu", side));
        let (clicked, pos) = ctx.input(|i| (i.pointer.secondary_clicked(), i.pointer.interact_pos()));
        let hit = clicked && pos.is_some_and(|p| rect.contains(p));
        let taken = egui::Popup::is_any_open(&ctx) && !egui::Popup::is_id_open(&ctx, id);
        let open_now = hit && !taken;
        if !open_now && !egui::Popup::is_id_open(&ctx, id) {
            return;
        }
        // The content under the pointer when the menu opened.
        let at = if open_now { pos } else { ctx.data(|d| d.get_temp::<Pos2>(id.with("at"))) };
        if open_now && let Some(p) = pos {
            ctx.data_mut(|d| d.insert_temp(id.with("at"), p));
        }
        let m = self.bar_menu(side, at);
        let lang = self.lang;
        let mut pick = None;
        egui::Popup::new(id, ctx.clone(), egui::PopupAnchor::PointerFixed, ui.layer_id())
            .kind(egui::PopupKind::Menu)
            .layout(egui::Layout::top_down_justified(egui::Align::Min))
            .style(egui::containers::menu::menu_style)
            .open_memory(if open_now { Some(egui::SetOpenCommand::Bool(true)) } else { None })
            .show(|ui| pick = bar_menu_items(ui, lang, &m));
        if let Some(a) = pick {
            acts.push(a);
        }
    }

    fn bar_pinned(&mut self, ui: &mut Ui, side: Side, acts: &mut Vec<Act>) -> Rect {
        let panel = match side {
            Side::Left => egui::Panel::left("sp_bar_left").default_size(BAR_W).min_size(150.0),
            Side::Right => egui::Panel::right("sp_bar_right").default_size(BAR_W).min_size(150.0),
            Side::Top => egui::Panel::top("sp_bar_top").default_size(BAR_H).min_size(80.0),
            Side::Bottom => egui::Panel::bottom("sp_bar_bottom").default_size(BAR_H).min_size(80.0),
        };
        let rect = panel.resizable(true).show(ui, |ui| self.bar_body(ui, side, acts)).response.rect;
        self.bar_context(ui, side, rect, acts);
        rect
    }

    /// An unpinned bar: a strip with the contents' symbols; over it, the bar opens on top of the
    /// drawing until the pointer leaves.
    fn bar_strip(&mut self, ui: &mut Ui, side: Side, acts: &mut Vec<Act>) -> Rect {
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
            return strip;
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
        self.bar_context(ui, side, resp.response.rect.union(strip), acts);
        resp.response.rect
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
        let rect = ui.vertical(|ui| self.bar_item_inner(ui, side, idx, it, acts)).response.rect;
        self.bars.item_rects.push((side, idx, rect));
    }

    fn bar_item_inner(&mut self, ui: &mut Ui, side: Side, idx: usize, it: Item, acts: &mut Vec<Act>) {
        let lang = self.lang;
        let dragging = self.bars.dnd == Some(it.content);
        ui.horizontal(|ui| {
            let (grect, grip) = ui.allocate_exact_size(vec2(GRIP_W, 20.0), Sense::drag());
            let gcol = if dragging || grip.hovered() { accent() } else { Color32::from_gray(150) };
            icons::paint(ui.painter(), "grip-vertical", grect.expand2(vec2(3.0, 0.0)), gcol);
            let grip = grip.on_hover_text(tr(lang, "bar.grip"));
            if grip.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if grip.drag_started() {
                acts.push(Act::StartDrag(it.content));
            }
            let chevron = if it.collapsed { "chevron-right" } else { "chevron-down" };
            if icon_button(ui, chevron, true).on_hover_text(tr(lang, "bar.collapse")).clicked() {
                acts.push(Act::Collapse(side, idx));
            }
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
                    if ui.button(tr(lang, "bar.float")).clicked() {
                        acts.push(Act::Float(it.content));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button(tr(lang, "bar.close")).clicked() {
                        acts.push(Act::Remove(it.content));
                        ui.close();
                    }
                });
                // What the buttons leave is for the choice, so nothing lies on one another.
                ui.add_space(4.0);
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt(("sp_bar_item", side, idx)).width(ui.available_width().clamp(40.0, 170.0)).truncate().selected_text(RichText::new(tr(lang, it.content.cmd())).strong()).show_ui(
                        ui,
                        |ui| {
                            for c in Content::ALL {
                                if ui.selectable_label(c == it.content, tr(lang, c.cmd())).clicked() {
                                    acts.push(Act::Replace(side, idx, c));
                                }
                            }
                        },
                    );
                });
            });
        });
        if !it.collapsed {
            // Menus of the content end with the bar's entries.
            let m = BarMenu { content: Some(it.content), ..self.bar_menu(side, None) };
            ui.ctx().data_mut(|d| d.insert_temp(Id::new(BAR_MENU_CTX), Some(m)));
            ui.push_id(("sp_bar_content", it.content), |ui| self.content_body(ui, it.content));
            ui.ctx().data_mut(|d| d.insert_temp::<Option<BarMenu>>(Id::new(BAR_MENU_CTX), None));
        }
    }

    /// The floating contents, each in its own window (inside the main window where the system
    /// offers no extra windows).
    pub(crate) fn floating_windows(&mut self, ctx: &egui::Context) {
        let main = ctx.input(|i| i.viewport().inner_rect);
        let home = std::mem::take(&mut self.bars.home);
        let lang = self.lang;
        let mut acts = Vec::new();
        for (k, c) in self.bars.floating.clone().into_iter().enumerate() {
            let id = egui::ViewportId::from_hash_of(("sp_float", c));
            if home {
                let base = main.map_or(pos2(60.0, 60.0), |r| r.min + vec2(60.0, 90.0));
                let p = base + vec2(30.0, 30.0) * k as f32;
                ctx.send_viewport_cmd_to(id, egui::ViewportCommand::OuterPosition(p));
            }
            let g = self.bars.spawn[c.i()];
            let size = g.map_or(FLOAT_SIZE, |g| g.size);
            let mut builder = egui::ViewportBuilder::default()
                .with_title(format!("{} – ShapePilot", tr(lang, c.cmd())))
                .with_inner_size(vec2(size.0, size.1))
                .with_min_inner_size(vec2(180.0, 120.0))
                .with_window_level(egui::WindowLevel::AlwaysOnTop)
                .with_taskbar(false);
            if let Some(g) = g {
                builder = builder.with_position(pos2(g.pos.0, g.pos.1));
            }
            ctx.show_viewport_immediate(id, builder, |ui, class| {
                let (close, outer, inner) = ui.input(|i| (i.viewport().close_requested(), i.viewport().outer_rect, i.viewport().inner_rect));
                if close {
                    acts.push(Act::Remove(c));
                }
                if let (Some(o), Some(inn)) = (outer, inner) {
                    self.bars.geom[c.i()] = Some(Geom { pos: (o.min.x, o.min.y), size: (inn.width(), inn.height()) });
                }
                // Just pulled out of the main window: the system moves it with the mouse.
                if self.bars.start_drag == Some(c) {
                    self.bars.start_drag = None;
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if class == egui::ViewportClass::EmbeddedWindow {
                    self.float_body(ui, c, &mut acts);
                } else {
                    egui::CentralPanel::default().show(ui, |ui| self.float_body(ui, c, &mut acts));
                }
            });
        }
        for a in acts {
            match a {
                Act::StencilsAll(open) => self.stencils.set_all = Some(open),
                Act::FormatAll(open) => self.fmt.all = Some(open),
                Act::PropsAll(open) => self.fmt.props_all = Some(open),
                a => self.bars.apply(a),
            }
        }
    }

    /// Title (double-click docks back), menu and content of a floating window.
    fn float_body(&mut self, ui: &mut Ui, c: Content, acts: &mut Vec<Act>) {
        let lang = self.lang;
        let mut grabbed: Option<Vec2> = None;
        ui.horizontal(|ui| {
            let (grect, grip) = ui.allocate_exact_size(vec2(GRIP_W, 20.0), Sense::drag());
            let gcol = if grip.hovered() { accent() } else { Color32::from_gray(150) };
            icons::paint(ui.painter(), "grip-vertical", grect.expand2(vec2(3.0, 0.0)), gcol);
            let grip = grip.on_hover_text(tr(lang, "bar.grip_float"));
            if grip.hovered() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            }
            if grip.drag_started() {
                let (outer, inner, p) = ui.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect, i.pointer.press_origin()));
                if let (Some(o), Some(inn), Some(p)) = (outer, inner, p) {
                    grabbed = Some(inn.min + p.to_vec2() - o.min);
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
            }
            let r = ui.add(egui::Label::new(RichText::new(tr(lang, c.cmd())).strong()).sense(Sense::click())).on_hover_text(tr(lang, "bar.dock_hint"));
            if r.double_clicked() {
                acts.push(Act::DockBack(c));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let m = icon_button(ui, "ellipsis-vertical", true).on_hover_text(tr(lang, "bar.more"));
                egui::Popup::menu(&m).show(|ui| {
                    ui.label(RichText::new(tr(lang, "bar.dock_to")).weak());
                    for to in Side::ALL {
                        if ui.button(tr(lang, to.name())).clicked() {
                            acts.push(Act::Move(c, to));
                            ui.close();
                        }
                    }
                    ui.separator();
                    if ui.button(tr(lang, "bar.close")).clicked() {
                        acts.push(Act::Remove(c));
                        ui.close();
                    }
                });
            });
        });
        if let Some(grab) = grabbed {
            let now = ui.input(|i| i.time);
            self.bars.redock = Some(Redock { content: c, grab, last: None, still_since: now, moved: false });
        }
        ui.separator();
        egui::ScrollArea::vertical().id_salt(("sp_float_scroll", c)).auto_shrink([false, false]).show(ui, |ui| {
            ui.push_id(("sp_float_content", c), |ui| self.content_body(ui, c));
        });
    }

    /// While a content is dragged by its grip: show where it would go, and put it there on
    /// release. Esc cancels.
    pub(crate) fn bar_dnd(&mut self, ui: &mut Ui) {
        self.redock_ui(ui);
        let Some(c) = self.bars.dnd else {
            self.bars.dnd_last = None;
            return;
        };
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.bars.dnd = None;
            return;
        }
        let (pointer, down, inner) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.viewport().inner_rect));
        let screen = ctx.content_rect();
        // Leaving the main window with the button held: the content becomes its own window right
        // there, and the system moves it with the mouse until the button is let go.
        let left = pointer.is_none_or(|p| !screen.contains(p));
        if left && down {
            let p = pointer.or(self.bars.dnd_last).unwrap_or(screen.center());
            let at = inner.map_or(p, |r| r.min + p.to_vec2());
            self.bars.dnd = None;
            self.bars.float(c, Some((at.x - 30.0, at.y - 12.0)));
            self.bars.start_drag = Some(c);
            ctx.request_repaint();
            return;
        }
        let Some(p) = pointer else {
            self.bars.dnd = None;
            return;
        };
        self.bars.dnd_last = Some(p);
        let target = self.bars.drop_target(p, screen);
        ctx.set_cursor_icon(CursorIcon::Grabbing);
        self.paint_drop(&ctx, target, screen, Some((p, c)));
        if !down {
            self.bars.dnd = None;
            match target {
                Target::Insert(side, idx) => self.bars.insert(side, idx, c),
                Target::Append(side) => self.bars.add(side, c),
                Target::Float(q) => {
                    let screen_pos = inner.map_or(q, |r| r.min + q.to_vec2());
                    self.bars.float(c, Some((screen_pos.x - 30.0, screen_pos.y - 15.0)));
                }
            }
        }
    }

    /// A floating window moved by its grip: show the bar or zone under the grip point, and dock
    /// it there once the window has come to rest.
    fn redock_ui(&mut self, ui: &mut Ui) {
        let Some(mut r) = self.bars.redock else { return };
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        let (now, main) = ctx.input(|i| (i.time, i.viewport().inner_rect));
        let screen = ctx.content_rect();
        if !self.bars.is_floating(r.content) {
            self.bars.redock = None;
            return;
        }
        let Some(g) = self.bars.geom[r.content.i()] else { return };
        if r.last != Some(g.pos) {
            r.moved |= r.last.is_some();
            r.last = Some(g.pos);
            r.still_since = now;
        }
        // Never moved: give up after a while.
        if !r.moved && now - r.still_since > 3.0 {
            self.bars.redock = None;
            return;
        }
        let target = main.and_then(|m| {
            let p = pos2(g.pos.0, g.pos.1) + r.grab - m.min.to_vec2();
            if !screen.contains(p) {
                return None;
            }
            match self.bars.drop_target(p, screen) {
                Target::Float(_) => None,
                t => Some(t),
            }
        });
        if let Some(t) = target {
            self.paint_drop(&ctx, t, screen, None);
        }
        if r.moved && now - r.still_since > 0.6 {
            self.bars.redock = None;
            match target {
                Some(Target::Insert(side, idx)) => self.bars.insert(side, idx, r.content),
                Some(Target::Append(side)) => self.bars.add(side, r.content),
                _ => {}
            }
            return;
        }
        self.bars.redock = Some(r);
    }

    /// Drop feedback: the edge zones, the insert line or bar outline, and the dragged name.
    fn paint_drop(&self, ctx: &egui::Context, target: Target, screen: Rect, label: Option<(Pos2, Content)>) {
        let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("sp_dnd")));
        let soft = accent().gamma_multiply(0.18);
        let strong = accent().gamma_multiply(0.45);
        for s in Side::ALL {
            let hit = target == Target::Append(s) && self.bars.bar_rects[s.i()].is_none();
            painter.rect_filled(zone(screen, s), 3.0, if hit { strong } else { soft });
        }
        match target {
            Target::Insert(side, idx) => {
                let rects: Vec<Rect> = self.bars.item_rects.iter().filter(|(s, _, _)| *s == side).map(|(_, _, r)| *r).collect();
                let line = if let Some(r) = rects.get(idx) {
                    Some(if side.vertical() { [r.left_top(), r.right_top()] } else { [r.left_top(), r.left_bottom()] })
                } else {
                    rects.last().map(|r| if side.vertical() { [r.left_bottom(), r.right_bottom()] } else { [r.right_top(), r.right_bottom()] })
                };
                if let Some(line) = line {
                    painter.line_segment(line, Stroke::new(3.0, accent()));
                }
            }
            Target::Append(side) => {
                if let Some(r) = self.bars.bar_rects[side.i()] {
                    painter.rect_stroke(r.shrink(1.0), 2.0, Stroke::new(2.0, accent()), StrokeKind::Inside);
                }
            }
            Target::Float(_) => {}
        }
        // The content's name follows the pointer.
        if let Some((p, c)) = label {
            let galley = painter.layout_no_wrap(tr(self.lang, c.cmd()).to_string(), egui::FontId::proportional(12.0), Color32::WHITE);
            let at = p + vec2(14.0, 10.0);
            painter.rect_filled(Rect::from_min_size(at, galley.size()).expand(4.0), 3.0, accent());
            painter.galley(at, galley, Color32::WHITE);
        }
    }

    /// The content, indented past the grip so it starts under the collapse arrow.
    fn content_body(&mut self, ui: &mut Ui, c: Content) {
        let pad = (GRIP_W + ui.spacing().item_spacing.x).round().clamp(0.0, 60.0) as i8;
        egui::Frame::NONE.inner_margin(egui::Margin { left: pad, ..egui::Margin::ZERO }).show(ui, |ui| self.content_inner(ui, c));
    }

    fn content_inner(&mut self, ui: &mut Ui, c: Content) {
        match c {
            Content::PanZoom => self.pan_zoom_ui(ui),
            Content::Lines => self.lines_ui(ui),
            Content::SizePosition => self.size_position_ui(ui),
            Content::Format => self.format_ui(ui),
            Content::Props => self.props_ui(ui),
            Content::ShapeData => self.data_ui(ui),
            Content::Stencils => self.stencils_ui(ui),
            Content::Layers => self.layers_ui(ui),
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
        let (hw, hh) = if v.sideways() { (hh, hw) } else { (hw, hh) };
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
    fn icons_used_here_exist() {
        for n in ["grip-vertical", "pin", "pin-off", "x", "plus", "chevron-down", "chevron-right", "ellipsis-vertical"] {
            assert!(icons::has(n), "{n}");
        }
    }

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
    fn insert_float_and_dock_back() {
        let mut s = Sidebars::default();
        s.add(Side::Left, Content::Lines);
        s.add(Side::Left, Content::PanZoom);
        // Left: stencils, lines, panzoom. Move panzoom before lines.
        s.insert(Side::Left, 1, Content::PanZoom);
        let order: Vec<Content> = s.bar(Side::Left).items.iter().map(|i| i.content).collect();
        assert_eq!(order, vec![Content::Stencils, Content::PanZoom, Content::Lines]);
        // Move stencils behind lines (index counted before taking it out).
        s.insert(Side::Left, 3, Content::Stencils);
        let order: Vec<Content> = s.bar(Side::Left).items.iter().map(|i| i.content).collect();
        assert_eq!(order, vec![Content::PanZoom, Content::Lines, Content::Stencils]);
        // Float, hide and show again: floating again.
        s.float(Content::Lines, Some((100.0, 50.0)));
        assert!(s.is_floating(Content::Lines) && s.shown(Content::Lines) && s.locate(Content::Lines).is_none());
        s.toggle(Content::Lines);
        assert!(!s.shown(Content::Lines));
        s.toggle(Content::Lines);
        assert!(s.is_floating(Content::Lines));
        // Dock back where it was.
        s.dock_back(Content::Lines);
        assert_eq!(s.locate(Content::Lines).map(|l| l.0), Some(Side::Left));
        assert!(!s.is_floating(Content::Lines));
    }

    #[test]
    fn drop_targets() {
        let mut s = Sidebars::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        s.item_rects = vec![(Side::Left, 0, Rect::from_min_size(pos2(0.0, 100.0), vec2(200.0, 100.0)))];
        s.bar_rects[0] = Some(Rect::from_min_size(pos2(0.0, 90.0), vec2(200.0, 600.0)));
        assert_eq!(s.drop_target(pos2(50.0, 120.0), screen), Target::Insert(Side::Left, 0));
        assert_eq!(s.drop_target(pos2(50.0, 180.0), screen), Target::Insert(Side::Left, 1));
        assert_eq!(s.drop_target(pos2(50.0, 400.0), screen), Target::Append(Side::Left));
        assert_eq!(s.drop_target(pos2(990.0, 400.0), screen), Target::Append(Side::Right));
        assert_eq!(s.drop_target(pos2(500.0, 795.0), screen), Target::Append(Side::Bottom));
        assert_eq!(s.drop_target(pos2(500.0, 400.0), screen), Target::Float(pos2(500.0, 400.0)));
    }

    #[test]
    fn old_object_properties_become_two_contents() {
        // Saved by 1.7.1: the right bar with size/position and the old object properties.
        let t = Sidebars::from_code("L:1:1:stencils.0/R:1:1:size.0+format.1");
        let order: Vec<Content> = t.bar(Side::Right).items.iter().map(|i| i.content).collect();
        assert_eq!(order, vec![Content::SizePosition, Content::Props, Content::Format]);
        assert!(t.bar(Side::Right).items[1].collapsed);
        // Saved with both: nothing is added.
        let mut s = Sidebars::default();
        s.add(Side::Right, Content::Format);
        let t = Sidebars::from_code(&s.to_code());
        assert_eq!(t.locate(Content::Props), None);
        assert!(t.locate(Content::Format).is_some());
    }

    #[test]
    fn code_round_trip_and_junk() {
        let mut s = Sidebars::default();
        s.add(Side::Top, Content::Lines);
        s.bars[0].pinned = false;
        s.bars[2].items[0].collapsed = true;
        s.float(Content::PanZoom, Some((-1200.0, 300.0)));
        let t = Sidebars::from_code(&s.to_code());
        assert_eq!(t.bars, s.bars);
        assert_eq!(t.floating, vec![Content::PanZoom]);
        assert_eq!(t.spawn[Content::PanZoom.i()].map(|g| g.pos), Some((-1200.0, 300.0)));
        let j = Sidebars::from_code("L:1:1:stencils.0+stencils.1+nonsense/X:1:1:lines.0/R:1");
        assert_eq!(j.bar(Side::Left).items.len(), 1);
        assert!(j.bar(Side::Right).open && j.bar(Side::Right).items.is_empty());
        assert_eq!(j.locate(Content::Lines), None);
    }
}
