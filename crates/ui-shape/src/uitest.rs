//! The whole window driven by simulated mouse and keyboard input, to check what a user does.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};

use crate::ShapeApp;
use crate::shapes::{Kind, P, Shape};

struct H {
    ctx: egui::Context,
    app: ShapeApp,
    t: f64,
    mods: Modifiers,
}

impl H {
    fn new() -> Self {
        let mut h = H { ctx: egui::Context::default(), app: ShapeApp::new("ui", crate::Lang::De), t: 1.0, mods: Modifiers::NONE };
        for _ in 0..3 {
            h.frame(vec![]);
        }
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.frame_in((1400.0, 900.0), events);
    }

    fn frame_in(&mut self, size: (f32, f32), events: Vec<Event>) {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1))), time: Some(self.t), events, ..Default::default() };
        self.t += 0.03;
        let app = &mut self.app;
        self.ctx.run_ui(raw, |ui| app.ui(ui)).textures_delta.clear();
    }

    fn at(&self, p: P) -> Pos2 {
        let s = self.app.canvas.view.to_screen(self.app.canvas.center, (p.0 as f32, p.1 as f32));
        pos2(s.0, s.1)
    }

    fn button(&mut self, p: Pos2, pressed: bool, modifiers: Modifiers) {
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers }]);
    }

    fn click_mod(&mut self, p: Pos2, m: Modifiers) {
        self.pause();
        self.mods = m;
        self.frame(vec![Event::ModifiersChanged(m), Event::PointerMoved(p)]);
        self.button(p, true, m);
        self.button(p, false, m);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.mods = Modifiers::NONE;
    }

    /// Let time pass so the next click is not taken as a double-click.
    fn pause(&mut self) {
        self.t += 1.0;
        self.frame(vec![]);
    }

    fn click(&mut self, p: Pos2) {
        self.click_mod(p, Modifiers::NONE);
    }

    fn double_click(&mut self, p: Pos2) {
        self.pause();
        self.frame(vec![Event::PointerMoved(p)]);
        self.button(p, true, Modifiers::NONE);
        self.button(p, false, Modifiers::NONE);
        self.button(p, true, Modifiers::NONE);
        self.button(p, false, Modifiers::NONE);
        self.frame(vec![]);
    }

    fn add(&mut self, s: Shape) -> u64 {
        self.app.add_shape(s, false);
        self.app.sel.clear();
        self.app.shapes.last().map_or(0, |s| s.id)
    }

    fn conn_count(&self, id: u64) -> usize {
        self.app.shapes.iter().find(|s| s.id == id).map_or(0, |s| s.own_conn_points().len())
    }
}

#[test]
fn double_click_edits_the_text_with_the_pointer_tool() {
    let mut h = H::new();
    let id = h.add(Shape::from_drag(0, Kind::Ellipse, (40.0, 40.0), (80.0, 80.0)));
    let p = h.at((60.0, 60.0));
    h.double_click(p);
    assert_eq!(h.app.text_edit.as_ref().map(|t| t.0), Some(id), "double-click starts the text");
    h.frame(vec![Event::Text("Hallo".into())]);
    h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    h.frame(vec![]);
    assert_eq!(h.app.shapes.iter().find(|s| s.id == id).map(|s| s.text.clone()), Some("Hallo".into()));
}

#[test]
fn text_block_tool_selects_then_edits_and_moves() {
    let mut h = H::new();
    let id = h.add(Shape::from_drag(0, Kind::Ellipse, (40.0, 40.0), (80.0, 80.0)));
    h.app.set_tb_tool(true);
    let p = h.at((60.0, 60.0));
    h.click(p);
    assert_eq!(h.app.sel, vec![id], "a click selects");
    h.double_click(p);
    assert_eq!(h.app.text_edit.as_ref().map(|t| t.0), Some(id), "double-click starts the text");
    h.frame(vec![Event::Text("Hi".into())]);
    h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    h.frame(vec![]);
    assert_eq!(h.app.shapes.iter().find(|s| s.id == id).map(|s| s.text.clone()), Some("Hi".into()));
    assert!(h.app.text_edit.is_none());
    assert!(h.app.tb_tool, "Esc in the text keeps the tool");
    // Drag the block from its middle 10 mm to the right.
    let to = h.at((70.0, 60.0));
    h.frame(vec![Event::PointerMoved(p)]);
    h.button(p, true, Modifiers::NONE);
    for i in 1..=10 {
        let q = p + (to - p) * (i as f32 / 10.0);
        h.frame(vec![Event::PointerMoved(q)]);
    }
    h.button(to, false, Modifiers::NONE);
    h.frame(vec![]);
    let s = h.app.shapes.iter().find(|s| s.id == id).cloned().unwrap_or_default();
    let c = s.text_frame().c;
    assert!((c.0 - 70.0).abs() < 1.5 && (c.1 - 60.0).abs() < 1.5, "block moved: {c:?}");
}

#[test]
fn connection_point_between_group_members() {
    let mut h = H::new();
    let a = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0));
    let b = Shape::from_drag(0, Kind::Ellipse, (80.0, 20.0), (100.0, 40.0));
    let ia = h.add(a);
    let ib = h.add(b);
    h.app.sel = vec![ia, ib];
    h.app.group_selection();
    let g = h.app.sel.first().copied().unwrap_or(0);
    let before = h.conn_count(g);
    h.app.set_conn_tool(true);
    h.app.sel = vec![g];
    let p = h.at((60.0, 35.0));
    h.click(p);
    assert_eq!(h.app.sel, vec![g], "the group stays selected");
    assert_eq!(h.conn_count(g), before + 1, "a point between the members");
}

#[test]
fn ctrl_click_adds_stacked_shapes() {
    let mut h = H::new();
    let a = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    let b = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    let p = h.at((30.0, 30.0));
    h.click(p);
    h.click_mod(p, Modifiers::CTRL);
    let mut sel = h.app.sel.clone();
    sel.sort_unstable();
    assert_eq!(sel, vec![a, b]);
}

#[test]
fn master_circle_gets_text_by_double_click_and_text_block_tool() {
    let mut h = H::new();
    let kreis = crate::stencil::builtin(false).into_iter().flat_map(|st| st.masters).find(|m| m.name == "Kreis");
    let Some(m) = kreis else { panic!("no Kreis master") };
    h.app.place_master(&m, (60.0, 60.0));
    let id = h.app.shapes.last().map_or(0, |s| s.id);
    let c = h.app.shapes.last().map_or((0.0, 0.0), |s| s.pin);
    let p = h.at(c);
    h.app.sel.clear();
    // Pointer tool: double-click and type.
    h.double_click(p);
    assert_eq!(h.app.text_edit.as_ref().map(|t| t.0), Some(id), "double-click on the master starts the text");
    h.frame(vec![Event::Text("Pumpe".into())]);
    h.click(h.at((150.0, 150.0)));
    assert_eq!(h.app.shapes.iter().find(|s| s.id == id).map(|s| s.text.clone()), Some("Pumpe".into()));
    // Text block tool chosen from the ribbon command, shape selected first.
    h.click(p);
    h.app.run("tool.text_block");
    h.frame(vec![]);
    assert!(h.app.tb_tool);
    assert_eq!(h.app.sel, vec![id], "the selection stays when the tool is chosen");
    h.double_click(p);
    assert_eq!(h.app.text_edit.as_ref().map(|t| t.0), Some(id), "double-click in the block edits the text");
}

#[test]
fn connection_point_in_group_frame_via_command() {
    let mut h = H::new();
    let ia = h.add(Shape::poly(0, &[(20.0, 20.0), (40.0, 20.0), (30.0, 40.0)], true));
    let kreis = crate::stencil::builtin(false).into_iter().flat_map(|st| st.masters).find(|m| m.name == "Kreis");
    let Some(m) = kreis else { panic!("no Kreis master") };
    h.app.place_master(&m, (90.0, 30.0));
    let ib = h.app.shapes.last().map_or(0, |s| s.id);
    h.app.sel = vec![ia, ib];
    h.app.group_selection();
    h.app.sel.clear();
    let g = h.app.shapes.last().map_or(0, |s| s.id);
    let before = h.conn_count(g);
    h.click(h.at((30.0, 25.0)));
    assert_eq!(h.app.sel, vec![g], "a click on a member selects the group");
    h.app.run("tool.connection_point");
    h.frame(vec![]);
    let gap = h.app.shapes.iter().find(|s| s.id == g).map_or((0.0, 0.0), |s| s.pin);
    h.click(h.at((gap.0, gap.1 + 8.0)));
    assert_eq!(h.app.sel, vec![g], "the group stays selected");
    assert_eq!(h.conn_count(g), before + 1, "a point in the free part of the frame");
}

#[test]
fn settings_window_shows_every_tab() {
    let mut h = H::new();
    for (tab, jump) in [
        (crate::dialogs::Tab::General, None),
        (crate::dialogs::Tab::Tools, Some("snap")),
        (crate::dialogs::Tab::Drawing, Some("grid")),
        (crate::dialogs::Tab::Drawing, Some("page")),
        (crate::dialogs::Tab::Saving, None),
        (crate::dialogs::Tab::Keys, None),
        (crate::dialogs::Tab::Keys, Some("k_other")),
    ] {
        h.app.open_settings(tab, jump);
        // Enough frames to see a window that keeps growing.
        for _ in 0..6 {
            h.frame(vec![]);
        }
        let w6 = h.ctx.memory(|m| m.area_rect(egui::Id::new("sp_dlg_settings"))).map(|r| r.width());
        for _ in 0..6 {
            h.frame(vec![]);
        }
        let w12 = h.ctx.memory(|m| m.area_rect(egui::Id::new("sp_dlg_settings"))).map(|r| r.width());
        assert_eq!(w6, w12, "tab {tab:?}: the window keeps its width");
        assert!(matches!(&h.app.dialog, Some(crate::dialogs::Dialog::Settings(s)) if s.tab == tab && s.jump.is_none()), "tab {tab:?} stays open");
        let r = h.ctx.memory(|m| m.area_rect(egui::Id::new("sp_dlg_settings")));
        if let Some(r) = r {
            assert!(r.width() <= 1400.0 * 0.95 + 2.0 && r.height() <= 900.0 * 0.92 + 40.0, "tab {tab:?}: window {r:?} fits the screen; {:?}", match &h.app.dialog { Some(crate::dialogs::Dialog::Settings(s)) => s.measured.clone(), _ => vec![] });
        }
    }
    // A click in the list on the left marks that section.
    h.app.open_settings(crate::dialogs::Tab::Drawing, Some("clines"));
    // Scrolling there is animated.
    for _ in 0..60 {
        h.frame(vec![]);
    }
    assert!(matches!(&h.app.dialog, Some(crate::dialogs::Dialog::Settings(s)) if s.active == Some("clines")), "the section jumped to is marked: {:?}", match &h.app.dialog { Some(crate::dialogs::Dialog::Settings(s)) => s.active, _ => None });
    // The frame manager's page button leads to the Drawing tab.
    h.app.open_setup(true);
    assert!(matches!(&h.app.dialog, Some(crate::dialogs::Dialog::Settings(s)) if s.tab == crate::dialogs::Tab::Drawing));
}

fn key(h: &mut H, key: egui::Key, physical: egui::Key, m: Modifiers) {
    h.frame(vec![Event::ModifiersChanged(m), Event::Key { key, physical_key: Some(physical), pressed: true, repeat: false, modifiers: m }]);
    h.frame(vec![Event::Key { key, physical_key: Some(physical), pressed: false, repeat: false, modifiers: m }, Event::ModifiersChanged(Modifiers::NONE)]);
}

#[test]
fn shortcuts_run_their_commands() {
    let mut h = H::new();
    crate::keys::set_overrides(&std::collections::BTreeMap::new());
    let a = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    let b = h.add(Shape::from_drag(0, Kind::Rect, (50.0, 20.0), (70.0, 40.0)));
    let cs = Modifiers::COMMAND | Modifiers::SHIFT;
    h.app.sel = vec![a];
    key(&mut h, egui::Key::B, egui::Key::B, cs);
    assert!(h.app.shapes.iter().find(|s| s.id == a).is_some_and(|s| s.style.text.bold), "Ctrl+Shift+B: bold");
    let size = |h: &H| h.app.shapes.iter().find(|s| s.id == a).map_or(0.0, |s| s.style.text.size_pt);
    let before = size(&h);
    key(&mut h, egui::Key::Period, egui::Key::Period, cs);
    assert!(size(&h) > before, "Ctrl+Shift+.: bigger ({before} -> {})", size(&h));
    key(&mut h, egui::Key::Comma, egui::Key::Comma, cs);
    assert!((size(&h) - before).abs() < 1e-9, "Ctrl+Shift+,: back");
    h.app.sel = vec![a, b];
    key(&mut h, egui::Key::G, egui::Key::G, Modifiers::COMMAND);
    assert!(h.app.shapes.iter().any(|s| s.kind == Kind::Group), "Ctrl+G groups");
    key(&mut h, egui::Key::U, egui::Key::U, Modifiers::COMMAND);
    assert!(!h.app.shapes.iter().any(|s| s.kind == Kind::Group), "Ctrl+U ungroups (old Visio)");
    // Ctrl+Shift+1 arrives as "!" on the key; it means 1.
    key(&mut h, egui::Key::Exclamationmark, egui::Key::Num1, cs);
    assert!(h.app.conn_tool, "Ctrl+Shift+1: connection point tool");
    key(&mut h, egui::Key::Num1, egui::Key::Num1, Modifiers::COMMAND);
    assert!(!h.app.conn_tool, "Ctrl+1: pointer");
    // Ctrl+PageDown/PageUp go through the pages and stop at the ends.
    h.app.add_page();
    h.app.add_page();
    h.app.switch_page(0);
    key(&mut h, egui::Key::PageDown, egui::Key::PageDown, Modifiers::COMMAND);
    assert_eq!(h.app.current, 1, "Ctrl+PageDown: next page");
    key(&mut h, egui::Key::PageDown, egui::Key::PageDown, Modifiers::COMMAND);
    key(&mut h, egui::Key::PageDown, egui::Key::PageDown, Modifiers::COMMAND);
    assert_eq!(h.app.current, 2, "stays on the last page");
    key(&mut h, egui::Key::PageUp, egui::Key::PageUp, Modifiers::COMMAND);
    assert_eq!(h.app.current, 1, "Ctrl+PageUp: previous page");
}

#[test]
fn a_new_key_is_recorded_and_conflicts_are_asked() {
    let mut h = H::new();
    h.app.open_settings(crate::dialogs::Tab::Keys, None);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let set = |h: &mut H, id: &'static str| {
        if let Some(crate::dialogs::Dialog::Settings(s)) = &mut h.app.dialog {
            s.recording = Some(id);
        }
    };
    set(&mut h, "shape.group");
    key(&mut h, egui::Key::E, egui::Key::E, Modifiers::COMMAND);
    let st = |h: &H| match &h.app.dialog {
        Some(crate::dialogs::Dialog::Settings(s)) => Some((**s).clone()),
        _ => None,
    };
    let s = st(&h);
    assert_eq!(s.as_ref().and_then(|s| s.keys.get("shape.group").cloned()), Some("Ctrl+E".into()));
    assert!(s.as_ref().is_some_and(|s| s.recording.is_none()));
    // A key that is taken asks first.
    set(&mut h, "shape.group");
    key(&mut h, egui::Key::U, egui::Key::U, Modifiers::COMMAND);
    let s = st(&h);
    assert!(s.as_ref().is_some_and(|s| s.conflict.is_some_and(|c| c.2 == "shape.ungroup")), "{:?}", s.map(|s| s.conflict));
    // A letter alone is refused, the tool keeps waiting.
    set(&mut h, "shape.group");
    key(&mut h, egui::Key::Q, egui::Key::Q, Modifiers::NONE);
    let s = st(&h);
    assert!(s.as_ref().is_some_and(|s| s.recording == Some("shape.group") && s.key_note.is_some()));
    // Windows reports Ctrl alone as a key: recording waits for the real key (Ctrl+W).
    set(&mut h, "view.whole_page");
    key(&mut h, egui::Key::ControlLeft, egui::Key::ControlLeft, Modifiers::COMMAND);
    let s = st(&h);
    assert!(s.as_ref().is_some_and(|s| s.recording == Some("view.whole_page")), "still waiting after Ctrl alone");
    key(&mut h, egui::Key::W, egui::Key::W, Modifiers::COMMAND);
    let s = st(&h);
    assert_eq!(s.as_ref().and_then(|s| s.keys.get("view.whole_page").cloned()), Some("Ctrl+W".into()));
}

impl H {
    fn right_click(&mut self, p: Pos2) {
        self.pause();
        self.frame(vec![Event::PointerMoved(p)]);
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE }]);
        self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![]);
    }

    fn esc(&mut self) {
        self.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
        self.frame(vec![]);
    }

    fn menu_open(&self) -> bool {
        egui::Popup::is_any_open(&self.ctx)
    }
}

#[test]
fn right_click_selects_and_esc_only_closes_the_menu() {
    let mut h = H::new();
    let a = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    let b = h.add(Shape::from_drag(0, Kind::Ellipse, (60.0, 20.0), (80.0, 40.0)));
    h.right_click(h.at((30.0, 30.0)));
    assert_eq!(h.app.sel, vec![a], "right-click selects the shape");
    assert!(h.app.canvas.menu_obj && h.menu_open(), "the menu for shapes is open");
    h.esc();
    assert!(!h.menu_open(), "Esc closes the menu");
    assert_eq!(h.app.sel, vec![a], "Esc with a menu open keeps the selection");
    // Inside a selection of several shapes the selection stays.
    h.app.sel = vec![a, b];
    h.right_click(h.at((70.0, 30.0)));
    assert_eq!(h.app.sel, vec![a, b]);
    assert!(h.app.canvas.menu_obj);
    h.esc();
    // On the empty page: the page menu, the selection stays as it is.
    h.right_click(h.at((150.0, 150.0)));
    assert!(!h.app.canvas.menu_obj && h.menu_open(), "the page menu is open");
    h.esc();
    assert!(!h.menu_open());
}

#[test]
fn many_pages_scroll_and_keep_the_active_tab_in_view() {
    let mut h = H::new();
    for _ in 0..40 {
        h.app.add_page();
    }
    for _ in 0..30 {
        h.frame(vec![]);
    }
    assert_eq!(h.app.current, 40);
    assert!(h.app.tab_overflow, "the tabs do not fit any more");
    assert!(h.app.tab_scroll > 0.0, "the last page's tab was scrolled into view");
    h.app.switch_page(0);
    for _ in 0..30 {
        h.frame(vec![]);
    }
    assert!(h.app.tab_scroll < 1.0, "back to the first tab: {}", h.app.tab_scroll);
}

#[test]
fn right_click_in_the_side_bar_opens_its_menu() {
    let mut h = H::new();
    assert!(h.app.bars.bar(crate::sidebar::Side::Left).open, "the stencils bar is open");
    h.right_click(pos2(100.0, 760.0));
    // Over a master its own menu opens (with the bar's entries at the end), else the bar's menu.
    assert!(egui::Popup::is_any_open(&h.ctx), "the bar's menu is open");
    h.esc();
    assert!(!egui::Popup::is_any_open(&h.ctx));
}

#[test]
fn left_click_opens_the_align_and_distribute_menus() {
    let mut h = H::new();
    h.app.tab = 3;
    h.frame(vec![]);
    h.frame(vec![]);
    for id in ["shape.align", "shape.distribute"] {
        let r = h.app.dropdowns.iter().find(|(d, _)| *d == id).map(|(_, r)| *r);
        let Some(r) = r else { panic!("{id} is on the Shape tab") };
        h.click(r.center());
        assert!(h.menu_open(), "{id}: a left click opens the menu");
        h.esc();
        assert!(!h.menu_open());
    }
}

#[test]
fn start_tab_fits_without_scrolling() {
    let mut h = H::new();
    let mut widths = Vec::new();
    for t in 0..crate::commands::TABS.len() {
        h.app.tab = t;
        h.frame(vec![]);
        h.frame(vec![]);
        widths.push(h.app.ribbon_w);
        if t == 0 {
            println!("Start groups: {:?}", h.app.group_w);
        }
    }
    println!("ribbon widths: {widths:?}");
    for (t, w) in widths.iter().enumerate() {
        assert!(*w > 300.0 && *w <= 1380.0, "{} fits a 1400 px window: {w}", crate::commands::TABS[t].title);
    }
    // No group title is wider than its group.
    h.app.tab = 3;
    h.frame(vec![]);
    h.frame(vec![]);
    for (title, w) in h.app.group_w.clone() {
        let galley = h.ctx.fonts_mut(|f| f.layout_no_wrap(h.app.t(title), egui::FontId::proportional(10.5), egui::Color32::GRAY));
        assert!(galley.size().x <= w, "{title}: title {} wider than its group {w}", galley.size().x);
    }
}

#[test]
fn colour_buttons_and_select_open_their_menus() {
    let mut h = H::new();
    h.app.tab = 0;
    let id = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    h.app.sel = vec![id];
    h.frame(vec![]);
    h.frame(vec![]);
    for b in ["font.color", "format.fill_color", "format.line_color", "edit.select"] {
        let r = h.app.dropdowns.iter().find(|(d, _)| *d == b).map(|(_, r)| *r);
        let Some(r) = r else { panic!("{b} is on the Start tab") };
        h.app.sel = vec![id];
        h.click(r.center());
        assert!(h.menu_open(), "{b}: a left click opens the menu");
        h.esc();
    }
}

#[test]
fn ctrl_and_shift_click_pick_page_tabs() {
    let mut h = H::new();
    for _ in 0..4 {
        h.app.add_page();
    }
    h.app.switch_page(0);
    for _ in 0..5 {
        h.frame(vec![]);
    }
    // What a click on a tab does with Ctrl or Shift held.
    h.app.tab_sel.clear();
    h.app.run_tab_click(2, Modifiers::COMMAND);
    h.app.run_tab_click(4, Modifiers::COMMAND);
    assert_eq!(h.app.selected_pages(), vec![0, 2, 4]);
    h.app.run_tab_click(2, Modifiers::COMMAND);
    assert_eq!(h.app.selected_pages(), vec![0, 4]);
    h.app.run_tab_click(3, Modifiers::SHIFT);
    assert_eq!(h.app.selected_pages(), vec![0, 1, 2, 3]);
    h.app.delete_pages(h.app.selected_pages());
    assert_eq!(h.app.pages.len(), 1);
    assert_eq!(h.app.pages[0].name, "Seite-5");
    h.app.delete_pages(vec![0]);
    assert_eq!(h.app.pages.len(), 1, "the last page stays");
}

#[test]
fn page_background_menu_opens_on_the_format_tab() {
    let mut h = H::new();
    h.app.tab = 2;
    h.frame(vec![]);
    h.frame(vec![]);
    let r = h.app.dropdowns.iter().find(|(d, _)| *d == "page.background").map(|(_, r)| *r);
    let Some(r) = r else { panic!("Hintergrund is on the Format tab") };
    h.click(r.center());
    assert!(h.menu_open(), "a left click opens the (greyed) background menu");
    h.esc();
    assert!(crate::commands::TABS.iter().all(|t| t.title != "tab.page"), "no Seite tab any more");
}

#[test]
fn edit_shape_drags_points_and_offers_insert_on_an_edge() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    let id = h.add(Shape::poly(0, &[(20.0, 20.0), (60.0, 20.0), (60.0, 50.0)], true));
    h.app.sel = vec![id];
    h.app.run("tool.edit_points");
    h.frame(vec![]);
    // Drag the corner (60, 50) to (70, 60).
    let from = h.at((60.0, 50.0));
    let to = h.at((70.0, 60.0));
    h.pause();
    h.frame(vec![Event::PointerMoved(from)]);
    h.button(from, true, Modifiers::NONE);
    for i in 1..=10 {
        h.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 10.0))]);
    }
    h.button(to, false, Modifiers::NONE);
    h.frame(vec![]);
    let p = h.app.shapes.iter().find(|s| s.id == id).map(|s| s.edit_points()[2]).unwrap_or_default();
    assert!((p.0 - 70.0).abs() < 1.0 && (p.1 - 60.0).abs() < 1.0, "point dragged: {p:?}");
    assert_eq!(h.app.pt_sel, Some(2), "the dragged point is the red one");
    // Right-click on the bottom edge: the menu offers a new point there.
    h.right_click(h.at((40.0, 20.0)));
    assert!(matches!(h.app.pt_menu, Some(crate::editpts::PtMenu::Edge(0, _))), "{:?}", h.app.pt_menu);
    h.esc();
    // Del removes the red point only if the polygon keeps three.
    h.frame(vec![Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    h.frame(vec![]);
    assert_eq!(h.app.shapes.iter().find(|s| s.id == id).map(|s| s.edit_points().len()), Some(3));
    assert!(h.app.shapes.iter().any(|s| s.id == id), "the shape stays");
}

/// Drag with the left button from `from` to `to` in ten steps.
fn drag(h: &mut H, from: Pos2, to: Pos2) {
    h.pause();
    h.frame(vec![Event::PointerMoved(from)]);
    h.button(from, true, Modifiers::NONE);
    for i in 1..=10 {
        h.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 10.0))]);
    }
    h.button(to, false, Modifiers::NONE);
    h.frame(vec![]);
    h.frame(vec![]);
}

#[test]
fn connector_glues_to_points_and_follows_the_shape() {
    let mut h = H::new();
    for t in ["snap.enabled", "snap.to_connection_points"] {
        h.app.toggles.insert(t.to_string());
    }
    h.app.toggles.remove("snap.to_grid");
    let a = h.add(Shape::from_drag(0, crate::shapes::Kind::Rect, (20.0, 20.0), (50.0, 40.0)));
    let b = h.add(Shape::from_drag(0, crate::shapes::Kind::Rect, (100.0, 60.0), (130.0, 80.0)));
    h.app.sel.clear();
    h.app.run("tool.connector");
    h.frame(vec![]);
    // From the right middle of a to the left middle of b (a little off: snapping finds the points).
    let (f, t) = (h.at((50.5, 30.4)), h.at((99.6, 70.3)));
    drag(&mut h, f, t);
    let link = h.app.shapes.iter().find(|s| s.link.is_some()).cloned();
    let Some(link) = link else { panic!("a connector was drawn") };
    let l = link.link.clone().unwrap_or_default();
    assert_eq!(l.begin.as_ref().map(|g| g.shape), Some(a), "begin glued to a");
    assert_eq!(l.end.as_ref().map(|g| g.shape), Some(b), "end glued to b");
    assert_eq!(crate::glue::link_ends(&link), Some(((50.0, 30.0), (100.0, 70.0))));
    // Move b with the pointer tool: the connector follows.
    h.app.run("tool.pointer");
    h.frame(vec![]);
    let (f, t) = (h.at((115.0, 75.0)), h.at((115.0, 95.0)));
    drag(&mut h, f, t);
    let now = h.app.shapes.iter().find(|s| s.id == link.id).and_then(crate::glue::link_ends);
    let end = now.map(|e| e.1).unwrap_or_default();
    assert!((end.0 - 100.0).abs() < 0.01 && (end.1 - 90.0).abs() < 0.01, "the end followed: {end:?}");
    // Straight instead of right-angled.
    h.app.sel = vec![link.id];
    h.app.set_link_route(crate::glue::Route::Straight);
    assert_eq!(h.app.shapes.iter().find(|s| s.id == link.id).map(|s| s.path().len()), Some(2));
}

#[test]
fn a_device_snaps_into_a_cabinet_and_moves_with_it() {
    let mut h = H::new();
    for t in ["snap.enabled", "snap.to_connection_points"] {
        h.app.toggles.insert(t.to_string());
    }
    h.app.toggles.remove("snap.to_grid");
    let mut cab = Shape::from_drag(0, crate::shapes::Kind::Rect, (20.0, 20.0), (70.0, 120.0));
    cab.set_conn_page(&[(20.0, 110.0), (20.0, 100.0)]);
    let cab = h.add(cab);
    let mut dev = Shape::from_drag(0, crate::shapes::Kind::Rect, (100.0, 50.0), (140.0, 60.0));
    dev.set_conn_page(&[(100.0, 60.0)]);
    let dev = h.add(dev);
    h.app.sel.clear();
    h.frame(vec![]);
    // Drag the device by its middle so its top left point comes near the cabinet's point at 100 mm.
    let (f, t) = (h.at((120.0, 55.0)), h.at((40.7, 94.6)));
    drag(&mut h, f, t);
    let d = h.app.shapes.iter().find(|s| s.id == dev).cloned().unwrap_or_default();
    let p = d.conn_points()[0];
    assert!((p.0 - 20.0).abs() < 1e-6 && (p.1 - 100.0).abs() < 1e-6, "snapped exactly onto the point: {p:?}");
    assert_eq!(d.stuck.len(), 1, "and sticks there");
    // Moving the cabinet takes the device along.
    let (f, t) = (h.at((60.0, 30.0)), h.at((90.0, 30.0)));
    drag(&mut h, f, t);
    let d = h.app.shapes.iter().find(|s| s.id == dev).cloned().unwrap_or_default();
    let c = h.app.shapes.iter().find(|s| s.id == cab).cloned().unwrap_or_default();
    assert_eq!(d.conn_points()[0], c.conn_points()[1], "the device moved with the cabinet");
    assert!((c.pin.0 - 75.0).abs() < 0.6, "the cabinet moved: {:?}", c.pin);
}

#[test]
fn page_view_opens_turns_pages_and_closes() {
    let mut h = H::new();
    crate::keys::set_overrides(&std::collections::BTreeMap::new());
    h.add(Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (40.0, 40.0)));
    h.app.add_page();
    h.app.switch_page(0);
    key(&mut h, egui::Key::F2, egui::Key::F2, Modifiers::COMMAND);
    let pv = |h: &H| h.app.output.preview.as_ref().map(|p| (p.at, p.zoom));
    assert!(pv(&h).is_some_and(|(at, z)| at == 0 && z > 0.0), "Ctrl+F2 opens the page view on the whole page: {:?}", pv(&h));
    key(&mut h, egui::Key::PageDown, egui::Key::PageDown, Modifiers::NONE);
    assert_eq!(pv(&h).map(|p| p.0), Some(1), "Page Down: next page");
    key(&mut h, egui::Key::PageDown, egui::Key::PageDown, Modifiers::NONE);
    assert_eq!(pv(&h).map(|p| p.0), Some(1), "stays on the last page");
    assert_eq!(h.app.current, 0, "the drawing stays on its page");
    // The wheel zooms.
    let z = pv(&h).map_or(0.0, |p| p.1);
    h.frame(vec![Event::PointerMoved(pos2(700.0, 500.0))]);
    h.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, 120.0), modifiers: Modifiers::NONE, phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown }]);
    for _ in 0..10 {
        h.frame(vec![]);
    }
    assert!(pv(&h).is_some_and(|p| p.1 > z), "the wheel zooms in");
    h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(h.app.output.preview.is_none(), "Esc closes");
    // From the print window: back there when closed.
    h.app.run("file.print");
    h.frame(vec![]);
    assert!(h.app.output.print.is_some());
    let d = h.app.output.print.take().unwrap_or_else(|| unreachable!());
    h.app.preview_from_print(d, vec![0, 1]);
    h.frame(vec![]);
    h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(h.app.output.preview.is_none() && h.app.output.print.is_some(), "closing goes back to the print window");
}

#[test]
fn connectors_run_around_shapes_and_jump() {
    let mut h = H::new();
    let a = h.add(Shape::from_drag(0, Kind::Rect, (20.0, 80.0), (40.0, 100.0)));
    let b = h.add(Shape::from_drag(0, Kind::Rect, (160.0, 80.0), (180.0, 100.0)));
    h.app.sel = vec![a, b];
    h.app.connect_selected();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let link = |h: &H| h.app.shapes.iter().find(|s| s.link.is_some()).map(|s| (s.id, s.path())).unwrap_or_default();
    let (lid, before) = link(&h);
    assert!(lid != 0 && before.len() == 2, "straight across at first: {before:?}");
    // A shape put in the way: the connector runs around it, keeping its distance.
    let block = (90.0, 70.0, 110.0, 110.0);
    h.add(Shape::from_drag(0, Kind::Rect, (block.0, block.1), (block.2, block.3)));
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let (_, around) = link(&h);
    assert!(around.len() > 2 && !crate::route::path_cuts(&around, &[(block.0 - 4.9, block.1 - 4.9, block.2 + 4.9, block.3 + 4.9)]), "{around:?}");
    assert_eq!((around.first(), around.last()), (before.first(), before.last()), "the ends stay glued");
    // Switched off for this connector: back to the plain way.
    h.app.sel = vec![lid];
    if let Some(l) = h.app.shapes.iter_mut().find(|s| s.id == lid).and_then(|s| s.link.as_mut()) {
        l.avoid = crate::route::Tri::Never;
    }
    h.app.reset_links();
    for _ in 0..3 {
        h.frame(vec![]);
    }
    assert_eq!(link(&h).1.len(), 2, "never: straight through");
    // A line crossing the connector: the connector jumps (horizontal pieces jump by default).
    h.add(Shape::line(0, (60.0, 40.0), (60.0, 140.0)));
    let j = crate::route::jumps(&h.app.shapes, &h.app.page.routing);
    assert_eq!(j.get(&lid).map(Vec::len), Some(1), "{j:?}");
}

#[test]
fn ctrl_click_follows_a_link_to_a_page() {
    let mut h = H::new();
    h.app.add_page();
    h.app.switch_page(0);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let target = h.app.pages.get(1).map(|p| p.name.clone()).unwrap_or_default();
    // A shape without fill: a click inside counts for its link, too.
    let mut s = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (60.0, 40.0));
    s.text = "Weiter".into();
    let id = h.add(s);
    if let Some(s) = h.app.shapes.iter_mut().find(|s| s.id == id) {
        s.style.fill = None;
        s.rich.links = vec![crate::rich::Hyperlink { text: "Detail".into(), address: String::new(), page: target }];
    }
    let p = h.at((35.0, 33.0));
    h.click(p);
    assert_eq!(h.app.current, 0, "a plain click does not follow the link");
    h.click_mod(p, Modifiers::CTRL);
    assert_eq!(h.app.current, 1, "Ctrl+click goes to the linked page");
}

#[test]
fn ctrl_click_on_a_linked_word_along_a_circle() {
    let mut h = H::new();
    h.app.add_page();
    h.app.switch_page(0);
    for _ in 0..3 {
        h.frame(vec![]);
    }
    let target = h.app.pages.get(1).map(|p| p.name.clone()).unwrap_or_default();
    let mut s = Shape::from_drag(0, Kind::Ellipse, (20.0, 20.0), (60.0, 60.0));
    s.text = "Blablabla".into();
    let id = h.add(s);
    if let Some(s) = h.app.shapes.iter_mut().find(|s| s.id == id) {
        s.style.fill = None;
        s.style.text.size_pt = 20.0;
        s.rich.path = Some(crate::rich::PathText { offset: 1.0, ..Default::default() });
        let link = crate::rich::Hyperlink { text: "Detail".into(), address: String::new(), page: target };
        s.rich.runs = vec![crate::rich::Span { a: 0, b: 9, f: crate::rich::CharFmt { link: Some(link), ..Default::default() } }];
    }
    // The middle of the text, above the circle (outside the shape's box).
    let p = h.at((40.0, 63.0));
    h.click_mod(p, Modifiers::CTRL);
    assert_eq!(h.app.current, 1, "Ctrl+click on the linked word goes to the page");
}

#[test]
fn esc_ends_the_stamp_and_clears_its_hint() {
    let mut h = H::new();
    h.app.run("tool.stamp");
    h.frame(vec![]);
    assert!(h.app.opsui.tool.is_some() && h.app.status.is_some());
    key(&mut h, egui::Key::Escape, egui::Key::Escape, Modifiers::NONE);
    assert!(h.app.opsui.tool.is_none(), "Esc ends the stamp");
    assert!(h.app.status.is_none(), "and its hint goes");
}

/// Wait until the page is checked in the background.
fn checked(h: &mut H) {
    for _ in 0..400 {
        h.t += 0.5;
        h.frame(vec![]);
        if h.app.spell_marks(&h.ctx.clone()) > 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

#[test]
fn a_right_click_on_a_misspelled_word_offers_better_ones() {
    let mut h = H::new();
    h.app.doc.english = false;
    let mut s = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (100.0, 60.0));
    s.text = "Schaltschrnak".into();
    s.style.text.size_pt = 24.0;
    let id = h.add(s);
    checked(&mut h);
    assert_eq!(h.app.spell_marks(&h.ctx.clone()), 1);
    h.right_click(h.at((60.0, 40.0)));
    assert!(h.menu_open());
    assert_eq!(h.app.spell_offer(), Some("Schaltschrank".to_string()));
    h.esc();
    // Beside the word the menu has no suggestions.
    h.right_click(h.at((25.0, 25.0)));
    assert_eq!(h.app.spell_offer(), None);
    h.esc();
    // The same while the text is being edited.
    h.app.start_text_edit(id);
    for _ in 0..6 {
        h.t += 0.5;
        h.frame(vec![]);
    }
    h.right_click(h.at((60.0, 40.0)));
    assert!(h.menu_open(), "the menu over the editor");
    assert_eq!(h.app.spell_offer(), Some("Schaltschrank".to_string()));
    h.esc();
    assert!(!h.menu_open());
    assert!(h.app.text_edit.is_some(), "Esc closed the menu, not the text");
    // Undo and the marks: a corrected word is not marked any more.
    h.app.finish_text_edit();
    if let Some(s) = h.app.shapes.iter_mut().find(|s| s.id == id) {
        s.text = "Schaltschrank".into();
    }
    for _ in 0..40 {
        h.t += 0.5;
        h.frame(vec![]);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(h.app.spell_marks(&h.ctx.clone()), 0);
}

#[test]
fn shift_f7_opens_the_spelling_window() {
    let mut h = H::new();
    h.app.doc.english = false;
    let mut s = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (100.0, 60.0));
    s.text = "Fehlre".into();
    h.add(s);
    let grid = h.app.toggles.contains("view.grid");
    let m = Modifiers::SHIFT;
    h.frame(vec![Event::ModifiersChanged(m), Event::Key { key: egui::Key::F7, physical_key: None, pressed: true, repeat: false, modifiers: m }]);
    h.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    assert_eq!(h.app.toggles.contains("view.grid"), grid, "F7 alone is the grid");
    for _ in 0..200 {
        h.frame(vec![]);
        if h.app.spell_window_word().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(h.app.spell_window_word().as_deref(), Some("Fehlre"));
}

#[test]
fn linked_shapes_show_a_sign_and_the_windows_open() {
    let mut h = H::new();
    let mut s = Shape::from_drag(0, Kind::Rect, (20.0, 20.0), (100.0, 60.0));
    s.data = vec![crate::shapes::DataField { name: "Nr".into(), value: "1".into(), ..Default::default() }];
    let id = h.add(s);
    h.app.sources = vec![crate::link::Source { id: "q".into(), name: "Liste".into(), key: "Nr".into(), fields: vec![crate::link::Map::of("Nr")], ..Default::default() }];
    if let Some(s) = h.app.shapes.iter_mut().find(|s| s.id == id) {
        s.row = Some(crate::link::DataLink { source: "q".into(), key: "1".into(), ..Default::default() });
    }
    h.app.run("data.link");
    for _ in 0..4 {
        h.frame(vec![]);
    }
    assert_eq!(h.app.db_signs().len(), 1);
    assert!(h.app.db_signs()[0].1);
    // Each window draws without trouble and leaves its buttons on the screen.
    h.app.db_all_windows();
    for _ in 0..4 {
        h.frame(vec![]);
    }
    for id in ["sp_db", "sp_db_source", "sp_db_make", "sp_db_conns", "sp_db_greet", "sp_db_place", "sp_db_write", "sp_db_log"] {
        let r = h.ctx.memory(|m| m.area_rect(egui::Id::new(id))).unwrap_or(egui::Rect::EVERYTHING);
        assert!(r.height() < 560.0, "{id}: {r:?}");
    }
    // Out of the way for the context menu.
    h.app.db = Default::default();
    h.frame(vec![]);
    h.frame(vec![]);
    h.app.sel = vec![id];
    h.right_click(h.at((60.0, 40.0)));
    assert!(h.menu_open());
}

#[test]
fn a_table_row_dragged_with_the_mouse_links_or_makes_a_shape() {
    use shapepilot_data::{ColKind, Column, Rows};
    let mut h = H::new();
    let there = h.add(Shape::from_drag(0, Kind::Rect, (200.0, 20.0), (240.0, 40.0)));
    h.app.sources = vec![crate::link::Source { id: "q".into(), name: "Liste".into(), key: "Nr".into(), fields: vec![crate::link::Map::of("Nr")], ..Default::default() }];
    let rows = ["1", "2", "3"].map(|n| vec![Some(n.to_string())]).to_vec();
    h.app.db.rows.insert("q".into(), Rows { columns: vec![Column { name: "Nr".into(), kind: ColKind::Text }], rows, cut: false });
    h.app.run("data.link");
    for _ in 0..4 {
        h.frame(vec![]);
    }
    // Where the rows are: a click marks one.
    let w = h.ctx.memory(|m| m.area_rect(egui::Id::new("sp_db"))).expect("window");
    let mut at = std::collections::HashMap::new();
    let mut y = w.top() + 90.0;
    while y < w.top() + 260.0 {
        h.click(pos2(w.left() + 50.0, y));
        for k in h.app.db.marked.drain() {
            at.entry(k).or_insert(y + 4.0);
        }
        y += 6.0;
    }
    assert_eq!(at.len(), 3, "{at:?}");
    let from = |k: &str| pos2(w.left() + 50.0, at.get(k).copied().unwrap_or_default());
    let place = |h: &H, p: P| {
        let q = h.at(p);
        assert!(!w.contains(q), "the window covers {q:?}");
        q
    };
    let to = place(&h, (220.0, 30.0));
    drag(&mut h, from("2"), to);
    let key = |h: &H, id: u64| h.app.shapes.iter().find(|s| s.id == id).and_then(|s| s.row.as_ref()).map(|r| r.key.clone());
    assert_eq!((h.app.shapes.len(), key(&h, there).as_deref()), (1, Some("2")));
    let to = place(&h, (150.0, 30.0));
    drag(&mut h, from("3"), to);
    assert_eq!(h.app.shapes.len(), 2);
    let new = h.app.shapes[1].clone();
    assert_eq!((new.text.as_str(), new.row.map(|r| r.key)), ("3", Some("3".to_string())));
    assert!((new.pin.0 - 150.0).abs() < 6.0 && (new.pin.1 - 30.0).abs() < 6.0, "{:?}", new.pin);
}

#[test]
fn dimensions_with_the_mouse() {
    let mut h = H::new();
    let id = h.add(Shape::from_drag(0, Kind::Rect, (40.0, 60.0), (100.0, 90.0)));
    h.app.run("dim.linear");
    h.frame(vec![]);
    // Near the corners, then below: the points snap to the corners.
    for p in [(40.3, 60.2), (99.8, 60.3), (70.0, 45.0)] {
        let q = h.at(p);
        h.click(q);
    }
    let text = |h: &H| h.app.shapes.iter().find(|s| s.dim.is_some()).and_then(|s| s.children.last()).map(|t| t.text.clone()).unwrap_or_default();
    assert_eq!((h.app.shapes.len(), text(&h).as_str()), (2, "60"));
    h.frame(vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert!(h.app.dims.tool.is_none());
    let line = |h: &H| {
        let s = h.app.shapes.iter().find(|s| s.dim.is_some()).expect("dimension");
        (s.pin.0 + s.dim.as_deref().expect("dim").pos.0, s.pin.1 + s.dim.as_deref().expect("dim").pos.1)
    };
    let y = line(&h).1;
    // The rectangle dragged: the dimension goes along, also after letting go.
    h.app.toggles.remove("snap.enabled");
    let (a, b) = (h.at((70.0, 75.0)), h.at((90.0, 85.0)));
    drag(&mut h, a, b);
    h.frame(vec![]);
    let up = h.app.shapes.iter().find(|s| s.id == id).map_or(0.0, |s| s.pin.1) - 75.0;
    assert!(up > 5.0 && (line(&h).1 - y - up).abs() < 1e-6, "{up} {:?} {y}", line(&h));
    assert_eq!(text(&h), "60");
    // The dimension dragged by its line: only that moves.
    let l = line(&h);
    let (a, b) = (h.at((l.0 - 15.0, l.1)), h.at((l.0 + 5.0, l.1 - 8.0)));
    drag(&mut h, a, b);
    h.frame(vec![]);
    assert!(l.1 - line(&h).1 > 5.0 && (l.0 - line(&h).0).abs() < 20.0, "{l:?} {:?}", line(&h));
    assert_eq!((text(&h).as_str(), h.app.dim_signs().len()), ("60", 0));
    // A double click opens its window.
    let l = line(&h);
    let q = h.at((l.0 - 15.0, l.1));
    h.double_click(q);
    h.frame(vec![]);
    assert!(h.app.dims.open);
    let r = h.ctx.memory(|m| m.area_rect(egui::Id::new("sp_dim"))).expect("window");
    assert!(r.height() < 620.0 && r.width() < 420.0, "{r:?}");
}

#[test]
fn trimming_and_rounding_with_the_mouse() {
    let mut h = H::new();
    let id = h.add(Shape::line(0, (40.0, 60.0), (100.0, 60.0)));
    h.add(Shape::line(0, (70.0, 40.0), (70.0, 90.0)));
    let r = h.add(Shape::from_drag(0, Kind::Rect, (110.0, 40.0), (150.0, 70.0)));
    h.app.run("cad.trim");
    h.frame(vec![]);
    let q = h.at((90.0, 60.2));
    h.click(q);
    let w = |h: &H, id: u64| h.app.shapes.iter().find(|s| s.id == id).map_or(0.0, |s| s.w);
    assert!((w(&h, id) - 30.0).abs() < 1e-6, "{}", w(&h, id));
    // The radius is typed right away: the field has the keyboard.
    h.app.run("cad.round");
    h.app.cad.input[1].clear();
    h.frame(vec![]);
    h.frame(vec![]);
    h.frame(vec![Event::Text("8".into())]);
    let q = h.at((149.8, 69.8));
    h.click(q);
    let s = h.app.shapes.iter().find(|s| s.id == r).cloned().expect("shape");
    assert_eq!(s.corners.iter().map(|c| (c.at, c.cut)).collect::<Vec<_>>(), [(2, crate::cad::Cut::Round(8.0))]);
    // Esc: first out of the first click, then out of the tool; the pointer selects again.
    let q = h.at((130.0, 40.0));
    h.click(q);
    assert!(h.app.cad.first.is_some());
    let esc = || vec![Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }];
    h.frame(esc());
    assert!(h.app.cad.first.is_none() && h.app.cad.tool.is_some());
    h.frame(esc());
    assert!(h.app.cad.tool.is_none());
    let q = h.at((130.0, 55.0));
    h.click(q);
    assert_eq!(h.app.sel, [r]);
}

fn press(h: &mut H, k: egui::Key) {
    key(h, k, k, Modifiers::NONE);
}

fn typed(h: &mut H, text: &str) {
    h.frame(vec![Event::Text(text.into())]);
}

/// The command line as a user works with it: keys, suggestions, mouse and typing mixed.
#[test]
fn the_command_line_by_keyboard_and_mouse() {
    use egui::Key;
    let mut h = H::new();
    crate::keys::set_overrides(&std::collections::BTreeMap::new());
    key(&mut h, Key::Space, Key::Space, Modifiers::COMMAND);
    h.frame(vec![]);
    assert!(h.app.cmd_shown() && h.app.cmd.focused, "the key shows the line and goes there");
    // Suggestions: down to the second one, Tab writes its name.
    typed(&mut h, "li");
    press(&mut h, Key::Tab);
    assert_eq!(h.app.cmd.input, "LINIE");
    press(&mut h, Key::Enter);
    h.frame(vec![]);
    // A click, then typed, and a click again: the line keeps the keyboard.
    let p = h.at((20.0, 20.0));
    h.click(p);
    assert!(h.app.cmd.focused);
    typed(&mut h, "@30;0");
    press(&mut h, Key::Enter);
    h.frame(vec![]);
    assert_eq!(h.app.shapes.len(), 1);
    let p = h.at((50.0, 60.0));
    h.click(p);
    assert_eq!(h.app.shapes.len(), 2);
    // Ctrl+Z in between: only the last line; function keys act.
    key(&mut h, Key::Z, Key::Z, Modifiers::COMMAND);
    assert_eq!(h.app.shapes.len(), 1);
    let ortho = h.app.toggles.contains("draw.ortho");
    press(&mut h, Key::F8);
    assert_ne!(h.app.toggles.contains("draw.ortho"), ortho);
    press(&mut h, Key::Escape);
    h.frame(vec![]);
    assert!(h.app.cmd.focused && h.app.shapes.len() == 1);
    // The arrow brings back what was typed.
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.app.cmd.input, "@30;0");
    press(&mut h, Key::ArrowUp);
    assert_eq!(h.app.cmd.input, "LINIE");
    press(&mut h, Key::Escape);
    h.frame(vec![]);
    assert!(h.app.cmd.input.is_empty() && h.app.cmd.focused);
    // Moving with the selection made while it asks.
    typed(&mut h, "s");
    press(&mut h, Key::Enter);
    h.frame(vec![]);
    let on = h.at((35.0, 20.0));
    h.app.sel.clear();
    h.frame(vec![]);
    h.click(on);
    assert_eq!(h.app.sel.len(), 1);
    press(&mut h, Key::Enter);
    h.frame(vec![]);
    typed(&mut h, "0;0");
    press(&mut h, Key::Enter);
    typed(&mut h, "@0;5");
    press(&mut h, Key::Enter);
    h.frame(vec![]);
    assert!((h.app.shapes[0].pin.1 - 25.0).abs() < 0.6, "{:?}", h.app.shapes[0].pin);
    // Esc in the empty line gives the keyboard back; then nothing typed goes there.
    press(&mut h, Key::Escape);
    h.frame(vec![]);
    assert!(!h.app.cmd.focused);
    typed(&mut h, "x");
    assert!(h.app.cmd.input.is_empty());
}

fn drag_mm(h: &mut H, a: P, b: P) {
    h.pause();
    let (p, q) = (h.at(a), h.at(b));
    h.frame(vec![Event::PointerMoved(p)]);
    h.button(p, true, Modifiers::NONE);
    for i in 1..=8 {
        h.frame(vec![Event::PointerMoved(p + (q - p) * (i as f32 / 8.0))]);
    }
    h.button(q, false, Modifiers::NONE);
    h.frame(vec![]);
}

/// What goes out to Visio and draw.io comes back as it was (1.22.5).
#[test]
fn turned_shapes_lines_and_holes_survive_visio_and_drawio() {
    use crate::shapes::{Kind, Shape};
    use crate::style::{EndKind, EndSize};
    let mut a = crate::ShapeApp::new("x", crate::Lang::De);
    let mut add = |s: Shape, angle: f64| {
        a.add_shape(s, false);
        if let Some(l) = a.shapes.last_mut() {
            l.angle = angle;
        }
    };
    let rect = |x: f64| Shape::from_drag(0, Kind::Rect, (x, 100.0), (x + 30.0, 115.0));
    add(rect(20.0), 30.0);
    add(Shape::from_drag(0, Kind::Ellipse, (70.0, 100.0), (100.0, 115.0)), 45.0);
    let (mut m, mut n) = (rect(120.0), rect(155.0));
    (m.id, n.id) = (900, 901);
    n.angle = 20.0;
    add(Shape::group(0, vec![m, n]), 15.0);
    add(rect(220.0), 180.0);
    let ring = Shape::poly_with_holes(0, &[(20.0, 20.0), (60.0, 20.0), (60.0, 50.0), (20.0, 50.0)], &[vec![(30.0, 25.0), (50.0, 25.0), (50.0, 45.0), (30.0, 45.0)]]);
    add(ring, 0.0);
    a.add_shape(Shape::line(0, (100.0, 20.0), (150.0, 45.0)), false);
    if let Some(l) = a.shapes.last_mut() {
        l.style.begin.kind = EndKind::Dot;
        l.style.begin.size = EndSize::Large;
        l.style.end.kind = EndKind::Bar;
    }
    let near = |a: f64, b: f64| (a - b).abs() < 0.05;
    for ext in ["vsdx", "drawio"] {
        let p = std::env::temp_dir().join(format!("sp_round_{}.{ext}", std::process::id()));
        let to = p.clone();
        a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        a.run(if ext == "vsdx" { "file.export_visio" } else { "file.export_drawio" });
        let mut b = crate::ShapeApp::new("x", crate::Lang::De);
        b.open_file(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(b.shapes.len(), 6, "{ext}: nothing is lost");
        for s in a.shapes.iter().filter(|s| s.kind != Kind::Line) {
            // draw.io's groups cannot be turned: their members are.
            if ext == "drawio" && s.kind == Kind::Group {
                let m = b.shapes.iter().find(|t| t.kind == Kind::Group).map(Shape::members).unwrap_or_default();
                for (x, y) in m.iter().zip(s.members()) {
                    assert!(near(x.angle, y.angle) && near(x.pin.0, y.pin.0) && near(x.pin.1, y.pin.1), "{ext}: {:?} {:?}", x.pin, y.pin);
                }
                assert_eq!(m.len(), 2, "{ext}");
                continue;
            }
            let t = b.shapes.iter().find(|t| near(t.pin.0, s.pin.0) && near(t.pin.1, s.pin.1)).unwrap_or_else(|| panic!("{ext}: {s:?}"));
            assert_eq!((t.kind, t.holes.len()), (s.kind, s.holes.len()), "{ext}");
            assert!(near(t.angle, s.angle) && near(t.w, s.w) && near(t.h, s.h), "{ext}: {} {} {} / {} {} {}", t.angle, t.w, t.h, s.angle, s.w, s.h);
        }
        let l = b.shapes.iter().find(|s| s.link.is_some() || s.kind == Kind::Line).map(|s| (crate::sizepos::ends_of(s), s.style.begin.clone(), s.style.end.clone()));
        let Some(((p, q), begin, end)) = l else { panic!("{ext}: the line is lost") };
        assert!(near(p.0, 100.0) && near(p.1, 20.0) && near(q.0, 150.0) && near(q.1, 45.0), "{ext}: {p:?} {q:?}");
        assert_eq!(begin.kind, EndKind::Dot, "{ext}");
        if ext == "vsdx" {
            assert_eq!((begin.size, end.kind), (EndSize::Large, EndKind::Bar));
        }
    }
}

/// The beginning of a line dragged with Shift goes in 45° steps from its end (1.22.5).
#[test]
fn shift_at_the_beginning_of_a_line_counts_from_its_end() {
    let mut h = H::new();
    h.app.add_shape(crate::shapes::Shape::line(0, (60.0, 60.0), (100.0, 60.0)), false);
    h.app.sel = vec![h.app.shapes[0].id];
    h.app.toggles.remove("snap.enabled");
    h.frame(vec![]);
    let (from, to) = (h.at((60.0, 60.0)), h.at((72.0, 90.0)));
    h.pause();
    let m = Modifiers::SHIFT;
    h.frame(vec![Event::ModifiersChanged(Modifiers::NONE), Event::PointerMoved(from)]);
    h.button(from, true, Modifiers::NONE);
    h.frame(vec![Event::ModifiersChanged(m), Event::PointerMoved(pos2((from.x + to.x) / 2.0, (from.y + to.y) / 2.0))]);
    h.frame(vec![Event::PointerMoved(to)]);
    h.button(to, false, m);
    h.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
    let (a, b) = h.app.shapes[0].ends();
    assert!((b.0 - 100.0).abs() < 0.01 && (b.1 - 60.0).abs() < 0.01, "the end stays: {b:?}");
    assert!(((b.0 - a.0) - (a.1 - b.1)).abs() < 0.05, "45° from the end: {a:?}");
}

/// Ortho and Polar while drawing and moving with the mouse (1.22.4).
#[test]
fn ortho_and_polar_with_the_mouse() {
    let mut h = H::new();
    let near = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1) < 1e-3;
    h.app.toggles.insert("draw.ortho".into());
    // A line runs exactly across or up, wherever the pointer is.
    h.app.run("draw.line");
    drag_mm(&mut h, (20.0, 20.0), (60.0, 27.0));
    let (a, b) = h.app.shapes[0].ends();
    assert!(near(a, (20.0, 20.0)) && (b.1 - 20.0).abs() < 1e-3 && b.0 > 55.0, "{a:?} {b:?}");
    // So do the pieces of a polyline.
    h.app.run("draw.polyline");
    for p in [(20.0, 60.0), (50.0, 66.0), (44.0, 90.0)] {
        let p = h.at(p);
        h.click(p);
    }
    press(&mut h, egui::Key::Enter);
    let v = h.app.shapes[1].path();
    assert!((v[0].1 - v[1].1).abs() < 1e-3 && (v[1].0 - v[2].0).abs() < 1e-3, "{v:?}");
    // Moving: a rectangle keeps its height on the page.
    let id = h.add(Shape::from_drag(0, Kind::Rect, (100.0, 20.0), (120.0, 30.0)));
    let at = |h: &H| h.app.shapes.iter().find(|s| s.id == id).map_or((0.0, 0.0), |s| s.pin);
    drag_mm(&mut h, (110.0, 25.0), (140.0, 34.0));
    assert!((at(&h).1 - 25.0).abs() < 1e-3 && at(&h).0 > 135.0, "{:?}", at(&h));
    // By Polar in steps; both off: anywhere.
    h.app.toggles.remove("draw.ortho");
    h.app.toggles.insert("draw.polar".into());
    h.app.polar_step = 45;
    let from = at(&h);
    drag_mm(&mut h, from, (from.0 + 30.0, from.1 + 24.0));
    let d = (at(&h).0 - from.0, at(&h).1 - from.1);
    assert!((d.0 - d.1).abs() < 1e-3 && d.0 > 20.0, "{d:?}");
    h.app.toggles.remove("draw.polar");
    let from = at(&h);
    drag_mm(&mut h, from, (from.0 + 30.0, from.1 + 10.0));
    let d = (at(&h).0 - from.0, at(&h).1 - from.1);
    assert!((d.0 - 30.0).abs() < 3.0 && (d.1 - 10.0).abs() < 3.0, "{d:?}");
}

/// A point of a shape goes before Ortho; a rectangle is not bent by it.
#[test]
fn points_of_shapes_go_before_ortho() {
    let mut h = H::new();
    h.app.toggles.insert("draw.ortho".into());
    h.app.toggles.insert("snap.to_vertices".into());
    h.add(Shape::from_drag(0, Kind::Rect, (100.0, 50.0), (130.0, 70.0)));
    h.app.run("draw.line");
    drag_mm(&mut h, (20.0, 40.0), (100.2, 50.2));
    let b = h.app.shapes[1].ends().1;
    assert!((b.0 - 100.0).abs() < 1e-3 && (b.1 - 50.0).abs() < 1e-3, "{b:?}");
    h.app.run("draw.rectangle");
    drag_mm(&mut h, (20.0, 100.0), (60.0, 120.0));
    let s = &h.app.shapes[2];
    assert!(s.w > 35.0 && s.h > 15.0);
}

/// Patterns go to Visio and draw.io and come back, are drawn, and leave with a gradient (1.22.7).
#[test]
fn patterns_are_drawn_and_survive_visio_and_drawio() {
    use crate::pattern::Pattern;
    use crate::shapes::{Kind, Shape};
    let mut h = H::new();
    let looks = [
        (Some([255, 255, 200]), Pattern { color: [200, 0, 0], ..Pattern::new("diag_down") }),
        (None, Pattern { color: [0, 90, 0], spacing: 3.3, angle: 20.0, ..Pattern::new("t_concrete") }),
        (Some([255, 255, 255]), Pattern::new("dots_3")),
        (None, Pattern { spacing: 1.5, ..Pattern::new("cross") }),
    ];
    for (i, (fill, p)) in looks.iter().enumerate() {
        let x = 20.0 + 45.0 * i as f64;
        h.app.add_shape(Shape::from_drag(0, Kind::Rect, (x, 100.0), (x + 35.0, 130.0)), false);
        if let Some(s) = h.app.shapes.last_mut() {
            (s.style.fill, s.style.pattern) = (*fill, Some(p.clone()));
            s.angle = 10.0 * i as f64;
        }
    }
    for ext in ["vsdx", "drawio"] {
        let p = std::env::temp_dir().join(format!("sp_pattern_{}.{ext}", std::process::id()));
        let to = p.clone();
        h.app.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        h.app.run(if ext == "vsdx" { "file.export_visio" } else { "file.export_drawio" });
        let mut b = crate::ShapeApp::new("x", crate::Lang::De);
        b.open_file(&p);
        let _ = std::fs::remove_file(&p);
        assert_eq!(b.shapes.len(), 4, "{ext}");
        for (s, (fill, p)) in b.shapes.iter().zip(&looks) {
            assert_eq!((&s.style.fill, s.style.pattern.as_ref()), (fill, Some(p)), "{ext}");
        }
    }
    // Drawn as single lines and dots; without fill it is still picked inside.
    let count = |h: &mut H| {
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), ..Default::default() };
        let app = &mut h.app;
        let mut out = h.ctx.run_ui(raw, |ui| app.ui(ui));
        out.textures_delta.clear();
        out.shapes.len()
    };
    let with = count(&mut h);
    h.click(h.at((85.0, 115.0)));
    assert_eq!(h.app.sel, vec![h.app.shapes[1].id]);
    for s in &mut h.app.shapes {
        s.style.set_pattern(None);
    }
    h.app.sel.clear();
    h.frame(vec![]);
    assert!(with > count(&mut h) + 100);
    // A gradient and a pattern never stay together.
    let mut st = crate::style::Style { gradient: Some(crate::style::Gradient::default()), ..Default::default() };
    st.set_pattern(Some("cross"));
    assert!(st.gradient.is_none() && st.pattern.is_some());
}

/// Snapping and gluing in the Settings window wait for OK (1.22.7).
#[test]
fn snapping_in_the_settings_waits_for_ok() {
    let mut h = H::new();
    let open = |h: &mut H| {
        h.app.open_settings(crate::dialogs::Tab::Tools, Some("snap"));
        h.frame(vec![]);
        match &mut h.app.dialog {
            Some(crate::dialogs::Dialog::Settings(s)) => {
                assert!(s.snap.contains("snap.to_grid") && !s.snap.contains("ext.isometric"));
                s.snap.remove("snap.to_grid");
                s.snap.insert("ext.isometric");
                s.snap_px = 22.0;
                s.iso = vec![15.0];
                (**s).clone()
            }
            _ => panic!("the window"),
        }
    };
    let before = (h.app.toggles.clone(), h.app.snap_px, h.app.iso_angles.clone());
    open(&mut h);
    h.frame(vec![]);
    h.app.dialog = None;
    h.frame(vec![]);
    assert_eq!((h.app.toggles.clone(), h.app.snap_px, h.app.iso_angles.clone()), before, "cancelled");
    let st = open(&mut h);
    // A switch flipped in the status bar meanwhile stays.
    h.app.run("snap.to_guides");
    let guides = h.app.toggles.contains("snap.to_guides");
    h.app.apply_settings_edit(&st);
    assert!(!h.app.toggles.contains("snap.to_grid") && h.app.toggles.contains("ext.isometric"));
    assert_eq!((h.app.toggles.contains("snap.to_guides"), h.app.snap_px, h.app.iso_angles.clone()), (guides, 22.0, vec![15.0]));
}

/// The findings of 1.22.8: help as a window of its own whose texts keep to its width, Open on the
/// File page, the manual's file name (1.22.9).
#[test]
fn help_keeps_its_width_and_open_asks_for_a_file() {
    use std::sync::{Arc, Mutex};
    let mut h = H::new();
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let log = asked.clone();
    h.app.file_dialog = Some(Box::new(move |a: &crate::docfile::FileAsk| {
        if let Ok(mut l) = log.lock() {
            l.push(a.name.clone());
        }
        None
    }));
    h.app.backstage = true;
    h.app.run("file.open");
    assert!(h.app.backstage && asked.lock().is_ok_and(|l| l.len() == 1), "the file dialog opens at once; cancelled, the page stays");
    h.app.version = "1.22.9 (dev)".into();
    for p in [crate::handbook::Part::Whole, crate::handbook::Part::Commands, crate::handbook::Part::Formulas] {
        h.app.book_output(p, false);
    }
    let names: Vec<String> = asked.lock().map(|l| l[1..].to_vec()).unwrap_or_default();
    assert_eq!(names, ["ShapePilot-Handbuch_1.22.9.pdf", "ShapePilot-Befehlsreferenz_1.22.9.pdf", "ShapePilot-Formelreferenz_1.22.9.pdf"]);
    // Every chapter at two widths: nothing is wider than its room.
    for width in [330.0, 800.0] {
        for ci in 0..crate::handbook::book().len() {
            let mut got = 0.0;
            let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0))), ..Default::default() };
            let ctx = h.ctx.clone();
            ctx.run_ui(raw, |ui| {
                ui.set_max_width(width);
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                crate::handbook::chapter_ui(ui, crate::Lang::De, ci, &mut String::new());
                got = ui.min_rect().width();
            })
            .textures_delta
            .clear();
            assert!(got <= width + 1.0, "chapter {ci} at {width}: {got}");
        }
    }
}

#[test]
fn yellow_handles_change_an_arrow_and_move_a_label() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    let mut a = crate::form::arrow();
    a.shift((60.0, 60.0));
    let id = h.add(a);
    h.app.sel = vec![id];
    drag_mm(&mut h, (75.0, 60.0), (105.0, 62.0));
    let s = h.app.shapes[0].clone();
    assert!((s.w - 60.0).abs() < 0.3 && (s.h - 18.0).abs() < 1e-6, "{} × {}", s.w, s.h);
    drag_mm(&mut h, (95.0, 69.0), (85.0, 75.0));
    let s = h.app.shapes[0].clone();
    assert!((s.w - 60.0).abs() < 0.3 && (s.h - 30.0).abs() < 0.3, "{} × {}", s.w, s.h);
    h.app.undo();
    h.app.undo();
    assert!((h.app.shapes[0].w - 30.0).abs() < 1e-6, "one step each");
    let mut t = crate::stencil::builtin(false)[2].masters[0].shape.clone();
    t.shift((150.0, 60.0));
    let id = h.add(t);
    h.app.sel = vec![id];
    let c = h.app.shapes[1].text_frame().c;
    drag_mm(&mut h, c, (165.0, 75.0));
    let c = h.app.shapes[1].text_frame().c;
    assert!((c.0 - 165.0).hypot(c.1 - 75.0) < 0.3, "{c:?}");
    assert!((h.app.shapes[1].pin.0 - 150.0).abs() < 1e-6, "the shape itself stays");
}

#[test]
fn lines_pulled_out_of_a_pipe_glue_to_the_device_and_slide() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    let mut p = crate::form::pipe(120.0, 6.0, [75, 172, 198], [0, 0, 0], "");
    p.shift((100.0, 100.0));
    let pipe = h.add(p);
    let dev = h.add(Shape::from_drag(0, Kind::Rect, (60.0, 130.0), (80.0, 140.0)));
    h.app.sel = vec![pipe];
    let tap = h.app.shapes[0].grips()[0].1;
    drag_mm(&mut h, tap, (70.0, 135.0));
    drag_mm(&mut h, tap, (120.0, 70.0));
    assert_eq!(h.app.sel, [pipe], "the pipe stays selected");
    // Let go on the pipe: nothing.
    drag_mm(&mut h, tap, (90.0, 101.0));
    assert_eq!(h.app.shapes.len(), 4);
    let ends = |h: &H, i: usize| crate::glue::link_ends(&h.app.shapes[i]).unwrap_or_default();
    let is = |a: (P, P), b: (P, P)| (a.0.0 - b.0.0).hypot(a.0.1 - b.0.1) < 0.3 && (a.1.0 - b.1.0).hypot(a.1.1 - b.1.1) < 0.3;
    assert!(is(ends(&h, 2), ((70.0, 103.0), (70.0, 130.0))), "{:?}", ends(&h, 2));
    assert!(is(ends(&h, 3), ((120.0, 97.0), (120.0, 70.0))), "{:?}", ends(&h, 3));
    // The device is dragged: the line slides along.
    h.app.sel = vec![dev];
    drag_mm(&mut h, (65.0, 137.0), (105.0, 147.0));
    assert!(is(ends(&h, 2), ((110.0, 103.0), (110.0, 140.0))), "{:?}", ends(&h, 2));
    // The free line moved as a whole slides as well; pulled off it is loose.
    h.app.sel = vec![h.app.shapes[3].id];
    drag_mm(&mut h, (120.0, 90.0), (130.0, 90.0));
    assert!(h.app.shapes[3].link.as_ref().is_some_and(|l| l.begin.as_ref().is_some_and(|g| g.slide)), "{:?}", h.app.shapes[3].link);
    assert!((ends(&h, 3).0.0 - 130.0).abs() < 0.5, "{:?}", ends(&h, 3));
    // The connector tool ends on the pipe the same way.
    h.app.sel.clear();
    h.app.set_link_tool(true);
    drag_mm(&mut h, (60.0, 60.0), (60.0, 100.0));
    let last = h.app.shapes.len() - 1;
    assert!(h.app.shapes[last].link.as_ref().is_some_and(|l| l.end.as_ref().is_some_and(|g| g.slide)));
    assert!(is(ends(&h, last), ((60.0, 60.0), (60.0, 97.0))), "{:?}", ends(&h, last));
}

/// A pipe, a line pulled out of it and a label put elsewhere, in the files of other programs.
#[test]
fn a_pipe_and_its_line_survive_visio_and_drawio() {
    let mut a = ShapeApp::new("x", crate::Lang::De);
    let net = crate::stencil::builtin(false)[2].clone();
    let mut p = net.masters.last().map(|m| m.shape.clone()).unwrap_or_else(|| panic!("pipe"));
    p.shift((100.0, 100.0));
    a.add_shape(p, false);
    let mut d = net.masters[0].shape.clone();
    d.shift((70.0, 140.0));
    d.drag_grip(crate::form::Grip::Label, (90.0, 140.0));
    a.add_shape(d, false);
    a.add_tap(a.shapes[0].id, (100.0, 100.0), (70.0, 140.0));
    assert_eq!(a.shapes.len(), 3);
    for ext in ["vsdx", "drawio"] {
        let f = std::env::temp_dir().join(format!("sp_pipe_{}.{ext}", std::process::id()));
        let to = f.clone();
        a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        a.run(if ext == "vsdx" { "file.export_visio" } else { "file.export_drawio" });
        let mut b = ShapeApp::new("x", crate::Lang::De);
        b.open_file(&f);
        let _ = std::fs::remove_file(&f);
        let l = b.shapes.iter().find(|s| s.link.is_some()).unwrap_or_else(|| panic!("{ext}: the line is lost"));
        let Some((x, y)) = crate::glue::link_ends(l) else { panic!("{ext}: no ends") };
        assert!((x.0 - 70.0).abs() < 0.1 && (x.1 - 103.0).abs() < 0.1 && (y.0 - 70.0).abs() < 0.1 && (y.1 - 135.0).abs() < 0.1, "{ext}: {x:?} {y:?}");
        assert!(l.link.as_ref().is_some_and(|k| k.begin.is_some() && k.end.is_some()), "{ext}: glued {:?}", l.link);
        if ext == "vsdx" {
            let s = b.shapes.iter().find(|s| s.text.contains("Server")).unwrap_or_else(|| panic!("server"));
            assert!((s.text_frame().c.0 - 90.0).abs() < 0.1, "{:?}", s.text_frame());
        }
    }
}

#[test]
fn a_floor_plan_is_drawn_in_scale_and_doors_go_into_walls() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    h.app.page.scale = (1.0, 50.0);
    let arch = crate::stencil::builtin(false)[5].clone();
    let m = |id: &str| arch.masters.iter().find(|m| m.id == format!("sp.plan.{id}")).cloned().unwrap_or_else(|| panic!("{id}"));
    h.app.place_master(&m("wall_inner"), (100.0, 100.0));
    h.frame(vec![]);
    assert!((h.app.shapes[0].w - 80.0).abs() < 1e-6, "4 m at 1:50");
    // Its end dragged up: longer and turned.
    drag_mm(&mut h, (140.0, 100.0), (150.0, 150.0));
    let w = h.app.shapes[0].clone();
    assert!((w.w - 90.0f64.hypot(50.0)).abs() < 0.3 && (w.angle - 50.0f64.atan2(90.0).to_degrees()).abs() < 0.3, "{} {}", w.w, w.angle);
    h.app.undo();
    h.app.place_master(&m("door"), (100.0, 130.0));
    h.frame(vec![]);
    assert!((h.app.shapes[1].w - 20.0).abs() < 1e-6 && h.app.shapes[0].children.len() == 1);
    // Taken at the leaf, dropped on the wall.
    let leaf = h.app.shapes[1].members()[0].pin;
    drag_mm(&mut h, leaf, (leaf.0 + 5.0, leaf.1 - 29.5));
    assert!(h.app.shapes[1].plan.as_ref().is_some_and(|p| p.sits.is_some()), "{:?}", h.app.shapes[1].pin);
    assert_eq!(h.app.shapes[0].children.len(), 2);
    // Its handle turns it to the other side.
    h.app.sel = vec![h.app.shapes[1].id];
    let g = h.app.shapes[1].grips()[0].1;
    drag_mm(&mut h, g, (115.0, 85.0));
    assert!(h.app.shapes[1].plan.as_ref().is_some_and(|p| p.right && p.out));
    h.app.undo();
    h.frame(vec![]);
    assert!(h.app.shapes[1].plan.as_ref().is_some_and(|p| !p.right && !p.out && p.sits.is_some()));
    // A page of 1:1 has no room for buildings.
    h.app.page.scale = (1.0, 1.0);
    h.app.place_master(&m("table"), (60.0, 40.0));
    assert!((h.app.shapes[2].w - 16.0).abs() < 1e-6);
}

#[test]
fn interfaces_between_two_systems_lie_side_by_side_and_carry_their_number() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    let m = crate::stencil::builtin(false)[10].masters.clone();
    for (x, n) in [(50.0, "SCADA"), (180.0, "PIDS")] {
        h.app.place_master(&m[0], (x, 100.0));
        h.frame(vec![]);
        if let Some(s) = h.app.shapes.last_mut() {
            s.text = n.into();
        }
        h.frame(vec![]);
    }
    assert_eq!(h.app.shapes[1].data[0].value, "PIDS", "the text is the field");
    for _ in 0..2 {
        h.app.sel.clear();
        h.app.run("tool.interface");
        drag_mm(&mut h, (52.0, 103.0), (178.0, 103.0));
    }
    h.app.run("tool.pointer");
    let get = |h: &H, i: usize, f: &str| h.app.shapes[i].data.iter().find(|d| d.name == f).map(|d| d.value.clone()).unwrap_or_default();
    assert_eq!(h.app.shapes.len(), 4);
    let ends: Vec<_> = (2..4).map(|i| crate::glue::link_ends(&h.app.shapes[i]).unwrap_or_default()).collect();
    for (i, (a, b)) in ends.iter().enumerate() {
        assert_eq!((get(&h, i + 2, "System_A"), get(&h, i + 2, "System_B")), ("SCADA".into(), "PIDS".into()));
        assert!((a.0 - 75.0).abs() < 1e-6 && (b.0 - 155.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6, "{a:?} {b:?}");
    }
    assert!((ends[0].0.1 - ends[1].0.1).abs() > 4.9, "not on top of each other");
    // The number is typed on the line.
    h.double_click(h.at((115.0, ends[0].0.1)));
    assert!(h.app.text_edit.is_some());
    h.frame(vec![Event::Text("801".into())]);
    h.app.finish_text_edit();
    h.frame(vec![]);
    assert_eq!(get(&h, 2, "Interface_ID"), "801");
    // The same number between the same systems is fine, between others it is marked.
    h.app.shapes[3].text = "801".into();
    h.frame(vec![]);
    assert!(!h.app.cards.is_double(&h.app.shapes[3]));
    h.app.place_master(&m[0], (115.0, 30.0));
    h.app.run("tool.interface");
    drag_mm(&mut h, (52.0, 80.0), (113.0, 32.0));
    if let Some(s) = h.app.shapes.last_mut() {
        s.text = "801".into();
    }
    h.frame(vec![]);
    h.frame(vec![]);
    assert!(h.app.cards.is_double(&h.app.shapes[3]), "{:?}", h.app.shapes.last().map(|s| s.data.clone()));
    // A system moved takes its interfaces along.
    h.app.shapes[1].shift((20.0, 0.0));
    h.frame(vec![]);
    let b = crate::glue::link_ends(&h.app.shapes[2]).unwrap_or_default().1;
    assert!((b.0 - 175.0).abs() < 1e-6);
}

/// Numbers of interfaces arrive in Visio and draw.io files.
#[test]
fn interface_numbers_are_exported_as_boxes() {
    let mut a = ShapeApp::new("x", crate::Lang::De);
    let mut l = crate::iface::line();
    l.text = "801".into();
    l.shift((100.0, 100.0));
    a.shapes.push(Shape { id: 1, ..l });
    for ext in ["vsdx", "drawio"] {
        let f = std::env::temp_dir().join(format!("sp_iface_{}.{ext}", std::process::id()));
        let to = f.clone();
        a.file_dialog = Some(Box::new(move |_| Some(to.clone())));
        a.run(if ext == "vsdx" { "file.export_visio" } else { "file.export_drawio" });
        let mut b = ShapeApp::new("x", crate::Lang::De);
        b.open_file(&f);
        let _ = std::fs::remove_file(&f);
        assert_eq!(b.shapes.iter().filter(|s| s.text.trim() == "801").count(), 2, "{ext}");
        assert_eq!(b.shapes.len(), 3, "{ext}");
    }
}

#[test]
fn the_right_handle_of_a_pyramid_changes_it_while_it_is_dragged() {
    let mut h = H::new();
    h.app.toggles.remove("snap.enabled");
    let blocks = crate::stencil::builtin(false)[9].masters.clone();
    for (id, g) in [("sp.solid.pyramid", crate::form::Grip::Rise), ("sp.solid.cone", crate::form::Grip::Depth)] {
        let m = blocks.iter().find(|m| m.id == id).cloned().unwrap_or_else(|| panic!("{id}"));
        h.app.place_master(&m, (100.0, 100.0));
        h.frame(vec![]);
        let i = h.app.shapes.len() - 1;
        let was = h.app.shapes[i].children.clone();
        let p = h.app.shapes[i].grips().into_iter().find(|x| x.0 == g).map(|x| x.1).unwrap_or_default();
        drag_mm(&mut h, p, (p.0, p.1 + 4.0));
        assert_ne!(was, h.app.shapes[i].children, "{id}");
        h.app.shapes.clear();
        h.app.sel.clear();
    }
}

#[test]
fn interfaces_between_four_systems_do_not_cover_each_other() {
    let mut a = ShapeApp::new("ui", crate::Lang::De);
    let m = crate::stencil::builtin(false)[10].masters.clone();
    a.glue_frame();
    for (x, y, n) in [(50.0, 160.0, "SCADA"), (180.0, 160.0, "PIDS"), (50.0, 60.0, "PABX"), (180.0, 60.0, "CBTC")] {
        a.place_master(&m[0], (x, y)); a.drawn_frame(); a.glue_frame();
        if let Some(s) = a.shapes.last_mut() { s.text = n.into(); } a.drawn_frame();
    }
    a.set_link_tool(true); a.link_iface = true;
    for (p, q, n) in [((50.0,160.0),(180.0,160.0),"801"),((50.0,160.0),(180.0,160.0),"802"),((50.0,160.0),(50.0,60.0),"803"),((50.0,160.0),(180.0,60.0),"804"),((50.0,60.0),(180.0,60.0),"805"),((50.0,60.0),(180.0,160.0),"806"),((50.0,60.0),(180.0,160.0),"807"),((50.0,160.0),(180.0,60.0),"808")] {
        a.add_connector(p, q);
        if let Some(s) = a.shapes.last_mut() { s.text = n.into(); } a.drawn_frame(); a.glue_frame();
    }
    a.set_link_tool(false); a.sel.clear();
    let v: Vec<(String, Vec<P>)> = a.shapes.iter().filter(|s| s.link.is_some()).map(|s| (s.text.clone(), s.path())).collect();
    assert_eq!(v.len(), 8);
    for (i, (n, p)) in v.iter().enumerate() {
        for (m, q) in &v[..i] {
            for (s, t) in p.windows(2).flat_map(|s| q.windows(2).map(move |t| (s, t))) {
                for (k, o) in [(0, 1), (1, 0)] {
                    let c = |p: &P, k: usize| if k == 0 { p.0 } else { p.1 };
                    let same = (c(&s[0], k) - c(&s[1], k)).abs() < 1e-6 && (c(&t[0], k) - c(&t[1], k)).abs() < 1e-6 && (c(&s[0], k) - c(&t[0], k)).abs() < 1.0;
                    let len = c(&s[0], o).max(c(&s[1], o)).min(c(&t[0], o).max(c(&t[1], o))) - c(&s[0], o).min(c(&s[1], o)).max(c(&t[0], o).min(c(&t[1], o)));
                    assert!(!same || len < 0.1, "{n} {p:?} on {m} {q:?}");
                }
            }
        }
    }
}

#[test]
fn the_colour_of_safety_related_interfaces_is_kept_with_the_drawing() {
    let mut a = ShapeApp::new("ui", crate::Lang::De);
    a.set_link_tool(true);
    a.link_iface = true;
    a.add_connector((20.0, 50.0), (120.0, 50.0));
    a.set_link_tool(false);
    a.drawn_frame();
    let (id, own) = (a.shapes[0].id, a.shapes[0].style.line);
    a.set_data_value("Safety_related", "yes", &[id]);
    a.cards.safety = Some([1, 2, 200]);
    a.drawn_frame();
    assert_eq!(a.shapes[0].style.line, Some([1, 2, 200]));
    let f = std::env::temp_dir().join(format!("sp_safety_{}.spdx", std::process::id()));
    assert!(a.save_to(&f, false));
    let mut b = ShapeApp::new("ui", crate::Lang::De);
    b.open_file(&f);
    b.drawn_frame();
    let _ = std::fs::remove_file(&f);
    assert_eq!((b.cards.safety, b.shapes[0].style.line), (Some([1, 2, 200]), Some([1, 2, 200])));
    b.cards.safety = None;
    b.drawn_frame();
    assert_eq!(b.shapes[0].style.line, own);
}

#[test]
fn a_frame_from_the_stencil_follows_the_page() {
    use crate::page::PaperFormat;
    let masters = crate::stencil::builtin(false)[6].masters.clone();
    for m in &masters[..2] {
        let mut h = H::new();
        (h.app.page.format, h.app.page.landscape) = (PaperFormat::A3, true);
        h.app.place_master(m, (100.0, 100.0));
        h.app.place_master(&masters[2], (100.0, 100.0));
        for (f, turn) in [(PaperFormat::A3, false), (PaperFormat::A4, false), (PaperFormat::A4, true), (PaperFormat::A1, false), (PaperFormat::A1, true)] {
            h.app.page.format = f;
            if turn {
                h.app.run("page.orientation");
            }
            h.frame(vec![]);
            let (w, x) = h.app.page.size_mm();
            let frame = h.app.shapes.iter().find(|s| s.frame.is_some()).cloned();
            assert_eq!(frame.as_ref().map(Shape::bounds), Some((0.0, 0.0, f64::from(w), f64::from(x))), "{} {f:?}", m.id);
            let area = crate::frames::dock_area(frame.as_ref().and_then(|s| s.frame.as_deref()), (w, x));
            let head = h.app.shapes.iter().find(|s| s.dock.is_some()).map(Shape::bounds).unwrap_or_default();
            assert!((head.2 - area.2).abs() < 1e-6 && (head.1 - area.1).abs() < 1e-6);
        }
        // Its protection still holds against the user.
        if let Some(s) = h.app.shapes.iter_mut().find(|s| s.frame.is_some()) {
            s.shift((20.0, 0.0));
        }
        h.frame(vec![]);
        assert!(h.app.shapes.iter().any(|s| s.frame.is_some() && s.bounds().0.abs() < 1e-9));
    }
}

#[test]
fn the_whole_page_stays_whole_while_the_window_grows_after_the_start() {
    let whole = |h: &H| {
        let v = crate::page::View::fit_turned(h.app.canvas.size, h.app.page.size_mm(), 24.0, false, 0);
        (h.app.canvas.view.zoom / v.zoom - 1.0).abs()
    };
    let mut h = H { ctx: egui::Context::default(), app: ShapeApp::new("ui", crate::Lang::De), t: 1.0, mods: Modifiers::NONE };
    for _ in 0..3 {
        h.frame_in((700.0, 500.0), vec![]);
    }
    let small = h.app.canvas.view.zoom;
    for _ in 0..3 {
        h.frame_in((1900.0, 1000.0), vec![]);
    }
    let big = h.app.canvas.view.zoom;
    assert!(big > small * 1.5 && whole(&h) < 0.1, "{small} {big}");
    // Once the user works, the view is theirs.
    h.click(pos2(900.0, 500.0));
    let big = h.app.canvas.view.zoom;
    for _ in 0..3 {
        h.frame_in((1200.0, 700.0), vec![]);
    }
    assert_eq!(h.app.canvas.view.zoom, big);
}

#[test]
fn the_a3_head_fits_a4_and_gets_its_size_back() {
    use crate::page::PaperFormat;
    let masters = crate::stencil::builtin(false)[6].masters.clone();
    for m in [&masters[3], &masters[4]] {
        let mut h = H::new();
        (h.app.page.format, h.app.page.landscape) = (PaperFormat::A3, true);
        h.app.place_master(&masters[0], (100.0, 100.0));
        h.app.place_master(m, (100.0, 100.0));
        h.frame(vec![]);
        let own = h.app.shapes.iter().find(|s| s.dock.is_some()).cloned().expect("head");
        for (f, wide, w) in [(PaperFormat::A4, true, 287.0), (PaperFormat::A4, false, 200.0), (PaperFormat::A3, true, 295.0)] {
            (h.app.page.format, h.app.page.landscape) = (f, wide);
            for _ in 0..2 {
                h.frame(vec![]);
            }
            let s = h.app.shapes.iter().find(|s| s.dock.is_some()).cloned().expect("head");
            assert!((s.w - w).abs() < 1e-6 && (s.w / s.h - own.w / own.h).abs() < 1e-6, "{} {f:?} {}", m.id, s.w);
            assert!((s.bounds().1 - 5.0).abs() < 1e-6);
            let size = |s: &Shape| s.leaves().iter().map(|l| l.style.text.size_pt).fold(0.0, f64::max);
            let (mut a, mut b) = (own.clone(), s.clone());
            crate::headui::fitted(&h.ctx, &h.app.fonts, &mut a);
            crate::headui::fitted(&h.ctx, &h.app.fonts, &mut b);
            assert!((size(&b) / size(&a) - w / 295.0).abs() < 1e-3, "texts go along");
        }
        assert_eq!(h.app.shapes.iter().find(|s| s.dock.is_some()).cloned(), Some(own));
    }
}
