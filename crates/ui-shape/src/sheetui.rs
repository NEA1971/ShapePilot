//! Styles (assign, define), layers (panel, properties, assign), protection, behaviour and
//! double click, Format › Special; and what layers and protection do on the page.

use egui::{Color32, RichText, Ui};

use crate::sheet::{self, Behavior, DoubleClick, GroupSelect, Layer, Lock, Part, Special, StyleDef};
use crate::shapes::{Kind, Shape};
use crate::frames::Dock;
use crate::{ShapeApp, tr};

/// State of the windows of this module and of protection.
#[derive(Default)]
pub(crate) struct SheetUi {
    assign: Option<AssignDlg>,
    define: Option<DefineDlg>,
    layers: Option<LayersDlg>,
    member: Option<MemberDlg>,
    behavior: Option<BehaviorDlg>,
    protect: Option<ProtectDlg>,
    special: Option<SpecialDlg>,
    /// Protected shapes as they were at the end of the last frame.
    pub snap: Vec<Shape>,
    /// Take the protected shapes as they are (after undo, a page change, opening).
    pub fresh: bool,
    /// The layer whose colour the colour window is choosing.
    color_for: Option<u32>,
    /// A shape protected against selection under the pointer at a right click.
    pub menu_locked: Option<u64>,
    /// The layer being renamed in the sidebar, its name so far, and whether the box still has to
    /// take the keyboard (with the whole name selected).
    rename: Option<(u32, String, bool)>,
}

#[derive(Clone)]
struct AssignDlg {
    /// For line, fill, text: `None` leaves it, `Some(None)` takes the style away.
    pick: [Option<Option<u32>>; 3],
    keep: bool,
}

#[derive(Clone)]
struct DefineDlg {
    list: Vec<StyleDef>,
    at: usize,
}

#[derive(Clone)]
struct LayersDlg {
    layers: sheet::Layers,
}

#[derive(Clone)]
struct MemberDlg {
    /// Per layer: Some(true) all selected shapes on it, Some(false) none, None some.
    on: Vec<(u32, Option<bool>)>,
    new_name: String,
}

#[derive(Clone)]
struct BehaviorDlg {
    tab: u8,
    b: Behavior,
    page: String,
}

#[derive(Clone, Debug)]
pub(crate) struct ProtectDlg {
    /// The shapes it is for.
    ids: Vec<u64>,
    /// Per protection: Some(on) for all selected shapes, None when mixed.
    on: Vec<Option<bool>>,
}

#[derive(Clone)]
struct SpecialDlg {
    id: u64,
    name: String,
    sp: Special,
}

/// The parts in the order of the windows and their text ids.
const PART_TEXT: [(Part, &str); 3] = [(Part::Line, "style.line"), (Part::Fill, "style.fill"), (Part::Text, "style.text")];

fn idx(p: Part) -> usize {
    match p {
        Part::Line => 0,
        Part::Fill => 1,
        Part::Text => 2,
    }
}

fn rgb32(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl ShapeApp {
    fn style_name(&self, id: Option<u32>) -> String {
        match id {
            None => "–".into(),
            Some(i) => self.styles.iter().find(|s| s.id == i).map_or_else(|| format!("#{i}"), |s| s.name.clone()),
        }
    }

    /// The selected shapes' style for part `p`: `Some(x)` when they all agree.
    fn sel_style(&self, p: Part) -> Option<Option<u32>> {
        let mut it = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).map(|s| s.styles.get(p));
        let first = it.next()?;
        it.all(|x| x == first).then_some(first)
    }

    /// Give the selected shapes style `id` for part `p`.
    fn assign_style(&mut self, p: Part, id: Option<u32>, keep: bool) {
        if self.sel.is_empty() {
            return;
        }
        self.remember();
        let sel = self.sel.clone();
        let styles = self.styles.clone();
        let mut held = 0;
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            if s.lock.format {
                held += 1;
                continue;
            }
            sheet::assign(&styles, s, p, id, keep);
            for m in &mut s.children {
                sheet::assign(&styles, m, p, id, keep);
            }
        }
        if held > 0 {
            self.set_status(self.t("lock.held"));
        }
    }

    /// The drop-down lists for the line, fill and text style in the ribbon.
    pub(crate) fn style_combo(&mut self, ui: &mut Ui, id: &str, width: f32) {
        let p = match id {
            "style.line" => Part::Line,
            "style.fill" => Part::Fill,
            _ => Part::Text,
        };
        let cur = self.sel_style(p);
        let shown = match cur {
            Some(x) => self.style_name(x),
            None if self.sel.is_empty() => tr(self.lang, id).to_string(),
            None => "…".into(),
        };
        let mut pick: Option<Option<u32>> = None;
        let list: Vec<(u32, String)> = self.styles.iter().filter(|s| sheet::Styles(&self.styles).source(s.id, p).is_some()).map(|s| (s.id, s.name.clone())).collect();
        ui.add_enabled_ui(!self.sel.is_empty(), |ui| {
            egui::ComboBox::from_id_salt(("sp_style_combo", id)).width(width).selected_text(shown).show_ui(ui, |ui| {
                if ui.selectable_label(cur == Some(None), "–").clicked() {
                    pick = Some(None);
                }
                for (i, n) in &list {
                    if ui.selectable_label(cur == Some(Some(*i)), n).clicked() {
                        pick = Some(Some(*i));
                    }
                }
            })
            .response
            .on_hover_text(tr(self.lang, id));
        });
        if let Some(x) = pick {
            self.assign_style(p, x, true);
        }
    }

    /// The layers of the current page as the panel in the sidebar: name, visible, print,
    /// locked, active; the rest in the properties window.
    pub(crate) fn layers_ui(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let locked = self.protect;
        let mut ls = self.page.layers.clone();
        if ls.list.is_empty() {
            ui.label(RichText::new(tr(lang, "layer.none")).small().weak());
        }
        let mut start_rename: Option<(u32, String)> = None;
        let mut rename_done = false;
        ui.add_enabled_ui(!locked, |ui| {
            egui::Grid::new("sp_layers_panel").num_columns(5).spacing([8.0, 3.0]).show(ui, |ui| {
                if !ls.list.is_empty() {
                    ui.label(RichText::new(tr(lang, "layer.name")).small().weak());
                    for (icon, tip) in [("eye", "layer.visible"), ("printer", "layer.print"), ("lock", "layer.lock_tip"), ("circle-dot", "layer.active_tip")] {
                        let (r, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
                        crate::icons::paint(ui.painter(), icon, r, ui.visuals().weak_text_color());
                        ui.interact(r, ui.id().with(("layer_head", icon)), egui::Sense::hover()).on_hover_text(tr(lang, tip));
                    }
                    ui.end_row();
                }
                let active = ls.active;
                let mut set_active = None;
                for l in &mut ls.list {
                    let r = match self.tsheet.rename.as_mut().filter(|e| e.0 == l.id) {
                        Some(e) => {
                            // Typing the name: Enter takes it, Esc keeps the old one.
                            let id = ui.id().with(("layer_rename", l.id));
                            if std::mem::take(&mut e.2) {
                                let mut st = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                                st.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(e.1.chars().count()))));
                                st.store(ui.ctx(), id);
                                ui.memory_mut(|m| m.request_focus(id));
                            }
                            let r = ui.add(egui::TextEdit::singleline(&mut e.1).id(id).desired_width(140.0));
                            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            if r.lost_focus() {
                                let name: String = e.1.trim().chars().take(200).collect();
                                if !esc && !name.is_empty() {
                                    l.name = name;
                                }
                                rename_done = true;
                            }
                            r
                        }
                        None => {
                            let r = ui.add(egui::Label::new(&l.name).sense(egui::Sense::click())).on_hover_text(tr(lang, "layer.rename_tip"));
                            if r.double_clicked() {
                                start_rename = Some((l.id, l.name.clone()));
                            }
                            r
                        }
                    };
                    if let Some(c) = l.color {
                        ui.painter().circle_filled(r.rect.left_center() - egui::vec2(6.0, 0.0), 3.0, rgb32(c));
                    }
                    ui.checkbox(&mut l.visible, "").on_hover_text(tr(lang, "layer.visible"));
                    ui.checkbox(&mut l.print, "").on_hover_text(tr(lang, "layer.print"));
                    ui.checkbox(&mut l.locked, "").on_hover_text(tr(lang, "layer.lock_tip"));
                    if ui.radio(active == Some(l.id), "").on_hover_text(tr(lang, "layer.active_tip")).clicked() {
                        set_active = Some(if active == Some(l.id) { None } else { Some(l.id) });
                    }
                    ui.end_row();
                }
                if let Some(a) = set_active {
                    ls.active = a;
                }
            });
        });
        ui.horizontal(|ui| {
            if ui.add_enabled(!locked, egui::Button::new(tr(lang, "layer.new"))).clicked() {
                let id = ls.next_id();
                let name = format!("{} {}", tr(lang, "layer.prefix"), id + 1);
                ls.list.push(Layer { id, name: name.clone(), ..Default::default() });
                // The name is ready to be typed over.
                start_rename = Some((id, name));
            }
            if ui.button(tr(lang, "layer.props")).clicked() {
                self.run("edit.layers");
            }
        });
        if rename_done {
            self.tsheet.rename = None;
        }
        if let Some((id, name)) = start_rename
            && !locked
        {
            self.tsheet.rename = Some((id, name, true));
        }
        if locked {
            ui.label(RichText::new(tr(lang, "set.protected_note")).small().weak());
        }
        if ls != self.page.layers {
            self.page.layers = ls;
            self.files.dirty = true;
        }
    }

    /// The section "Ebenen" of the object properties: each layer of the page as a tick box.
    pub(crate) fn layers_section(&mut self, ui: &mut Ui, sel: &[Shape]) {
        let lang = self.lang;
        let mut change: Option<(u32, bool)> = None;
        let list = self.page.layers.list.clone();
        let mut props = false;
        egui::CollapsingHeader::new(tr(lang, "fmt.layers")).id_salt("fmt_layers").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            if list.is_empty() {
                ui.label(RichText::new(tr(lang, "layer.none")).small().weak());
            }
            for l in &list {
                let n = sel.iter().filter(|s| s.layers.contains(&l.id)).count();
                let mut v = n == sel.len() && n > 0;
                let mixed = n > 0 && n < sel.len();
                if ui.add(egui::Checkbox::new(&mut v, &l.name).indeterminate(mixed)).changed() {
                    change = Some((l.id, v));
                }
            }
            if ui.small_button(tr(lang, "layer.props")).clicked() {
                props = true;
            }
        });
        if props {
            self.tsheet.layers = Some(LayersDlg { layers: self.page.layers.clone() });
        }
        if let Some((id, on)) = change {
            self.remember();
            let ids: Vec<u64> = sel.iter().map(|s| s.id).collect();
            for s in self.shapes.iter_mut().filter(|s| ids.contains(&s.id)) {
                if on && !s.layers.contains(&id) {
                    s.layers.push(id);
                } else if !on {
                    s.layers.retain(|x| *x != id);
                }
            }
        }
    }

    /// The group "Formatvorlage" of the format: line, fill and text style.
    pub(crate) fn style_section(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        egui::CollapsingHeader::new(tr(lang, "fmt.styles")).id_salt("fmt_styles").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            egui::Grid::new("fmt_styles_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                for (_, id) in PART_TEXT {
                    ui.label(tr(lang, id));
                    self.style_combo(ui, id, 130.0);
                    ui.end_row();
                }
            });
            ui.horizontal_wrapped(|ui| {
                if ui.small_button(tr(lang, "format.style")).clicked() {
                    self.run("format.style");
                }
                if ui.small_button(tr(lang, "format.style_define")).clicked() {
                    self.run("format.style_define");
                }
            });
        });
    }

    /// Change the selected shapes from the object properties (one undo step per second).
    pub(crate) fn edit_selected(&mut self, ui: &Ui, f: impl Fn(&mut Shape)) {
        let now = ui.input(|i| i.time);
        if now - self.fmt.last_change > 1.0 {
            self.remember();
        }
        self.fmt.last_change = now;
        let sel = self.sel.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            f(s);
        }
    }

    /// The groups of the object properties after the connection points: hyperlinks,
    /// behaviour, double click, protection, special.
    pub(crate) fn props_sections(&mut self, ui: &mut Ui, sel: &[Shape]) {
        if let [one] = sel {
            self.frame_section(ui, one);
            self.viewport_section(ui, one);
            self.formulas_section(ui, one);
            self.controls_section(ui, one);
            self.hyperlinks_section(ui, one);
        }
        self.behavior_section(ui, sel);
        self.double_click_section(ui, sel);
        self.protect_section(ui, sel);
        if let [one] = sel {
            self.special_section(ui, one);
        }
    }

    /// Formeln: formulas that drive the shape's properties and calculated shape data.
    fn formulas_section(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let mut rows: Vec<(String, String)> =
            ["width", "height", "angle", "fill", "line", "line_w", "text", "text_x", "text_y", "text_w", "text_h", "visible"].iter().map(|k| ((*k).to_string(), tr(lang, &format!("fx.row.{k}")).to_string())).collect();
        for d in &s.data {
            let label = if d.label.trim().is_empty() { d.name.clone() } else { d.label.clone() };
            rows.push((format!("data:{}", d.name), format!("{} {label}", tr(lang, "fx.data"))));
        }
        let mut commit: Option<(String, String)> = None;
        egui::CollapsingHeader::new(tr(lang, "fx.section")).id_salt("fmt_formulas").default_open(!s.formulas.is_empty()).open(self.fmt.all_now).show(ui, |ui| {
            egui::Grid::new("fmt_formulas_g").num_columns(3).spacing([6.0, 3.0]).show(ui, |ui| {
                for (key, label) in &rows {
                    ui.label(label.as_str());
                    let id = egui::Id::new(("sp_fx", s.id, key.as_str()));
                    let cur = s.formulas.get(key).cloned().unwrap_or_default();
                    let mut buf: String = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_else(|| cur.clone());
                    let out = crate::fxhelp::formula_edit(ui, lang, &mut buf, id.with("te"), 190.0, false);
                    let r = out.resp;
                    if r.has_focus() || out.inserted {
                        ui.data_mut(|d| d.insert_temp(id, buf.clone()));
                    }
                    if r.lost_focus() {
                        let v = buf.trim().trim_start_matches('=').trim().to_string();
                        if v != cur.trim() {
                            commit = Some((key.clone(), v));
                        }
                        ui.data_mut(|d| d.remove::<String>(id));
                    }
                    match self.formula_results.get(&(s.id, key.clone())) {
                        Some(Ok(v)) => {
                            ui.label(RichText::new(v.chars().take(40).collect::<String>()).weak());
                        }
                        Some(Err(e)) => {
                            ui.label(RichText::new(format!("⚠ {e}")).color(egui::Color32::from_rgb(200, 60, 60)));
                        }
                        None => {
                            ui.label("");
                        }
                    }
                    ui.end_row();
                }
            });
            ui.label(RichText::new(tr(lang, "fx.hint")).small().weak());
        });
        if let Some((key, v)) = commit {
            self.edit_selected(ui, move |s| {
                if v.is_empty() {
                    s.formulas.remove(&key);
                } else {
                    s.formulas.insert(key.clone(), v.clone());
                }
            });
        }
    }

    /// Steuergriffe: control handles of the shape.
    fn controls_section(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let old = s.controls.clone();
        let mut list = old.clone();
        let mut remove = None;
        let opt = |ui: &mut Ui, v: &mut Option<f64>, salt: (u64, usize, u8)| {
            let id = egui::Id::new(("sp_ctl_lim", salt));
            let shown = v.map(|x| crate::page::trim_num(x as f32)).unwrap_or_default();
            let mut buf: String = ui.data(|d| d.get_temp::<String>(id)).unwrap_or(shown.clone());
            let r = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(42.0));
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(id, buf.clone()));
            }
            if r.lost_focus() {
                *v = buf.trim().replace(',', ".").parse::<f64>().ok().filter(|x| x.is_finite());
                ui.data_mut(|d| d.remove::<String>(id));
            }
        };
        egui::CollapsingHeader::new(tr(lang, "ctl.section")).id_salt("fmt_controls").default_open(!old.is_empty()).open(self.fmt.all_now).show(ui, |ui| {
            for (i, c) in list.iter_mut().enumerate() {
                ui.push_id(("sp_ctl", s.id, i), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "ctl.name"));
                        ui.add(egui::TextEdit::singleline(&mut c.name).desired_width(120.0));
                        if ui.small_button("×").on_hover_text(tr(lang, "ctl.remove")).clicked() {
                            remove = Some(i);
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("X");
                        ui.add(egui::DragValue::new(&mut c.x).speed(0.5).max_decimals(2).suffix(" mm"));
                        ui.label("Y");
                        ui.add(egui::DragValue::new(&mut c.y).speed(0.5).max_decimals(2).suffix(" mm"));
                        egui::ComboBox::from_id_salt("motion").selected_text(tr(lang, c.motion.text_id())).show_ui(ui, |ui| {
                            for m in crate::shapes::Motion::ALL {
                                ui.selectable_value(&mut c.motion, m, tr(lang, m.text_id()));
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "ctl.limits"));
                        ui.label("X");
                        opt(ui, &mut c.min_x, (s.id, i, 0));
                        ui.label("…");
                        opt(ui, &mut c.max_x, (s.id, i, 1));
                        ui.label("Y");
                        opt(ui, &mut c.min_y, (s.id, i, 2));
                        ui.label("…");
                        opt(ui, &mut c.max_y, (s.id, i, 3));
                    });
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "ctl.tip"));
                        ui.add(egui::TextEdit::singleline(&mut c.tip).desired_width(170.0));
                    });
                    ui.separator();
                });
            }
            if ui.button(tr(lang, "ctl.add")).clicked() && list.len() < 50 {
                let n = (1..).map(|k| format!("{} {k}", tr(lang, "ctl.default_name"))).find(|n| !list.iter().any(|c| &c.name == n)).unwrap_or_default();
                list.push(crate::shapes::ControlHandle { name: n, x: s.w / 2.0, y: s.h / 2.0, ..Default::default() });
            }
            ui.label(RichText::new(tr(lang, "ctl.hint")).small().weak());
        });
        if let Some(i) = remove {
            list.remove(i);
        }
        for c in &mut list {
            c.name = c.name.chars().take(60).collect();
            c.tip = c.tip.chars().take(200).collect();
            c.clamp();
        }
        if list != old {
            self.edit_selected(ui, move |s| s.controls = list.clone());
        }
    }

    /// Rahmen: the settings of a frame shape.
    fn frame_section(&mut self, ui: &mut Ui, s: &Shape) {
        let Some(old) = s.frame.as_deref().cloned() else { return };
        let lang = self.lang;
        let mut t = old.clone();
        let mut props = false;
        egui::CollapsingHeader::new(tr(lang, "frame.section")).id_salt("fmt_frame").default_open(true).open(self.fmt.all_now).show(ui, |ui| {
            crate::framedlg::template_ui(ui, lang, &mut t);
            props = ui.button(tr(lang, "file.properties")).clicked();
        });
        if t != old {
            t.sanitize();
            self.edit_selected(ui, move |s| s.frame = Some(Box::new(t.clone())));
        }
        if props {
            self.props_dlg = Some(self.doc.clone());
        }
    }

    fn hyperlinks_section(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let links = self.shape_links(s.id);
        let mut follow = None;
        let mut edit = false;
        egui::CollapsingHeader::new(tr(lang, "hl.menu")).id_salt("fmt_hyperlinks").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            if links.is_empty() {
                ui.label(RichText::new(tr(lang, "hl.none_here")).small().weak());
            }
            for l in &links {
                let target = if l.address.trim().is_empty() { l.page.clone() } else { l.address.clone() };
                if ui.link(l.label()).on_hover_text(target).clicked() {
                    follow = Some(l.clone());
                }
            }
            edit = ui.small_button(tr(lang, "insert.hyperlink")).clicked();
        });
        if let Some(l) = follow {
            self.follow_link(&l);
        }
        if edit {
            self.run("insert.hyperlink");
        }
    }

    fn behavior_section(&mut self, ui: &mut Ui, sel: &[Shape]) {
        let lang = self.lang;
        let Some(first) = sel.first().map(|s| s.behavior.clone()) else { return };
        let mut b = first.clone();
        let group = sel.iter().any(|s| s.kind == Kind::Group);
        let frame = sel.iter().any(|s| s.frame.is_some());
        let first_dock = sel.first().and_then(|s| s.dock);
        let mut dock = first_dock;
        egui::CollapsingHeader::new(tr(lang, "beh.tab")).id_salt("fmt_behavior").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            ui.label(RichText::new(tr(lang, "beh.style")).strong());
            ui.radio_value(&mut b.as_line, None, tr(lang, "beh.auto"));
            ui.radio_value(&mut b.as_line, Some(true), tr(lang, "beh.line"));
            ui.radio_value(&mut b.as_line, Some(false), tr(lang, "beh.box"));
            ui.checkbox(&mut b.handles, tr(lang, "beh.handles"));
            if !frame {
                ui.horizontal(|ui| {
                    ui.label(tr(lang, "dock.label"));
                    let shown = |d: Option<Dock>| tr(lang, d.map_or("dock.off", Dock::text_id)).to_string();
                    egui::ComboBox::from_id_salt("fmt_dock").selected_text(shown(dock)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut dock, None, shown(None));
                        for d in Dock::ALL {
                            ui.selectable_value(&mut dock, Some(d), shown(Some(d)));
                        }
                    });
                });
            }
            ui.add_enabled_ui(group, |ui| {
                ui.label(RichText::new(tr(lang, "beh.group")).strong());
                ui.radio_value(&mut b.group_select, GroupSelect::GroupFirst, tr(lang, "beh.group_first"));
                ui.radio_value(&mut b.group_select, GroupSelect::MembersFirst, tr(lang, "beh.members_first"));
                ui.radio_value(&mut b.group_select, GroupSelect::GroupOnly, tr(lang, "beh.group_only"));
                ui.checkbox(&mut b.group_text, tr(lang, "beh.group_text"));
            });
            ui.label(RichText::new(tr(lang, "beh.later")).small().weak());
        });
        // Only what was changed goes to all selected shapes.
        if b.as_line != first.as_line {
            let v = b.as_line;
            self.edit_selected(ui, |s| s.behavior.as_line = v);
        }
        if dock != first_dock {
            self.edit_selected(ui, |s| s.dock = dock);
        }
        if b.handles != first.handles {
            let v = b.handles;
            self.edit_selected(ui, |s| s.behavior.handles = v);
        }
        if b.group_select != first.group_select {
            let v = b.group_select;
            self.edit_selected(ui, |s| s.behavior.group_select = v);
        }
        if b.group_text != first.group_text {
            let v = b.group_text;
            self.edit_selected(ui, |s| s.behavior.group_text = v);
        }
    }

    fn double_click_section(&mut self, ui: &mut Ui, sel: &[Shape]) {
        let lang = self.lang;
        let Some(first) = sel.first().map(|s| s.behavior.double_click.clone()) else { return };
        let pages: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let mixed = sel.iter().any(|s| s.behavior.double_click != first);
        let was = match &first {
            DoubleClick::Nothing => 0,
            DoubleClick::EditText => 1,
            DoubleClick::OpenGroup => 2,
            DoubleClick::FollowLink => 3,
            DoubleClick::Format => 4,
            DoubleClick::Page(_) => 5,
        };
        let mut k = was;
        let mut page = match &first {
            DoubleClick::Page(p) => p.clone(),
            _ => String::new(),
        };
        let old_page = page.clone();
        egui::CollapsingHeader::new(tr(lang, "beh.dbl_tab")).id_salt("fmt_double_click").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            if mixed {
                ui.label(RichText::new(tr(lang, "fmt.mixed")).small().weak());
            }
            for (i, t) in ["dbl.nothing", "dbl.text", "dbl.group", "dbl.link", "dbl.format", "dbl.page"].iter().enumerate() {
                ui.radio_value(&mut k, i, tr(lang, t));
            }
            ui.add_enabled_ui(k == 5, |ui| {
                let shown = if page.is_empty() { "–".to_string() } else { page.clone() };
                egui::ComboBox::from_id_salt("fmt_dbl_page").width(150.0).selected_text(shown).show_ui(ui, |ui| {
                    for p in &pages {
                        ui.selectable_value(&mut page, p.clone(), p);
                    }
                });
            });
        });
        if k == 5 && page.is_empty() {
            page = pages.first().cloned().unwrap_or_default();
        }
        if k != was || (k == 5 && page != old_page) {
            let d = match k {
                0 => DoubleClick::Nothing,
                2 => DoubleClick::OpenGroup,
                3 => DoubleClick::FollowLink,
                4 => DoubleClick::Format,
                5 => DoubleClick::Page(page),
                _ => DoubleClick::EditText,
            };
            self.edit_selected(ui, move |s| s.behavior.double_click = d.clone());
        }
    }

    fn protect_section(&mut self, ui: &mut Ui, sel: &[Shape]) {
        let lang = self.lang;
        let n = Lock::default().fields().len();
        // Per protection: Some(on) for all selected shapes, None when mixed.
        let on: Vec<Option<bool>> = (0..n)
            .map(|k| {
                let vals: Vec<bool> = sel.iter().map(|s| s.lock.clone().fields().get(k).is_some_and(|f| *f.1)).collect();
                if vals.iter().all(|v| *v) {
                    Some(true)
                } else if vals.iter().all(|v| !*v) {
                    Some(false)
                } else {
                    None
                }
            })
            .collect();
        let names: Vec<&'static str> = Lock::default().fields().iter().map(|f| f.0).collect();
        let mut set: Vec<(usize, bool)> = Vec::new();
        egui::CollapsingHeader::new(tr(lang, "lock.section")).id_salt("fmt_protect").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            for (k, name) in names.iter().enumerate() {
                let cur = on.get(k).copied().flatten();
                let mut v = cur.unwrap_or(false);
                if ui.add(egui::Checkbox::new(&mut v, tr(lang, name)).indeterminate(cur.is_none())).changed() {
                    set.push((k, v));
                }
            }
            ui.horizontal(|ui| {
                if ui.small_button(tr(lang, "lock.all")).clicked() {
                    set = (0..n).map(|k| (k, true)).collect();
                }
                if ui.small_button(tr(lang, "lock.none")).clicked() {
                    set = (0..n).map(|k| (k, false)).collect();
                }
            });
            ui.label(RichText::new(tr(lang, "lock.hint")).small().weak());
        });
        if !set.is_empty() && !self.guard.is_empty() {
            // With a protection password the change asks for it first, as in the window.
            let on = (0..n).map(|k| set.iter().find(|(i, _)| *i == k).map(|(_, v)| *v)).collect();
            self.ask_pw(crate::protect_ui::PwFor::ShapeLocks(ProtectDlg { ids: sel.iter().map(|s| s.id).collect(), on }));
        } else if !set.is_empty() {
            self.edit_selected(ui, |s| {
                for (k, f) in s.lock.fields().into_iter().enumerate() {
                    if let Some((_, v)) = set.iter().find(|(i, _)| *i == k) {
                        *f.1 = *v;
                    }
                }
            });
            // The new protection holds from now on, not the old one.
            self.tsheet.fresh = true;
        }
    }

    fn special_section(&mut self, ui: &mut Ui, s: &Shape) {
        let lang = self.lang;
        let mut sp = s.special.clone();
        egui::CollapsingHeader::new(tr(lang, "spec.section")).id_salt("fmt_special").default_open(false).open(self.fmt.all_now).show(ui, |ui| {
            egui::Grid::new("fmt_special_g").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(tr(lang, "spec.id"));
                ui.label(s.id.to_string());
                ui.end_row();
                ui.label(tr(lang, "spec.help"));
                ui.add(egui::TextEdit::multiline(&mut sp.help).desired_width(150.0).desired_rows(2));
                ui.end_row();
            });
            ui.label(RichText::new(tr(lang, "spec.help_hint")).small().weak());
        });
        if sp != s.special {
            self.edit_selected(ui, move |x| x.special = sp.clone());
        }
    }

    /// Whether shape `s` of this page can be picked (visible, not on a locked layer, not
    /// protected against selection).
    pub(crate) fn pickable(&self, s: &Shape) -> bool {
        let l = &self.page.layers;
        l.visible(&s.layers) && !l.locked(&s.layers) && !s.lock.select
    }

    /// New shapes go on the active layer.
    pub(crate) fn on_active_layer(&self, s: &mut Shape) {
        if let Some(a) = self.page.layers.active {
            s.layers = vec![a];
        }
    }

    /// Put back what protection forbids (called at the end of each frame).
    pub(crate) fn hold_locks(&mut self) {
        if !std::mem::take(&mut self.tsheet.fresh) {
            let mut held = false;
            for s in self.shapes.iter_mut().filter(|s| s.lock.any()) {
                if let Some(w) = self.tsheet.snap.iter_mut().find(|x| x.id == s.id) {
                    // A title block follows the corner of the frame by itself: that is no move
                    // its protection holds back (1.22.12).
                    if s.dock.is_some() {
                        w.pin = s.pin;
                        if w.fit != s.fit {
                            (w.w, w.h) = (s.w, s.h);
                        }
                    }
                    // So does the frame itself: it covers the page, whatever its format (1.22.24).
                    if s.frame.is_some() {
                        (w.pin, w.w, w.h, w.angle) = (s.pin, s.w, s.h, s.angle);
                    }
                    held |= sheet::hold(w, s);
                }
            }
            if held {
                self.set_status(self.t("lock.held"));
            }
        }
        self.tsheet.snap = self.shapes.iter().filter(|s| s.lock.any()).cloned().collect();
    }

    /// The selected shapes that may be deleted; says so when some are protected.
    pub(crate) fn deletable(&mut self) -> Vec<u64> {
        let (ok, held): (Vec<u64>, Vec<u64>) = self.sel.iter().copied().partition(|id| self.shapes.iter().find(|s| s.id == *id).is_none_or(|s| !s.lock.delete));
        if !held.is_empty() {
            self.set_status(self.t("lock.no_delete"));
        }
        ok
    }

    /// What a double click on shape `id` does; false when it is to edit the text as before.
    pub(crate) fn double_click(&mut self, id: u64) -> bool {
        let Some(s) = self.shapes.iter().find(|s| s.id == id).cloned() else { return false };
        match &s.behavior.double_click {
            DoubleClick::OpenGroup if s.kind == crate::shapes::Kind::Group && !s.children.is_empty() => {
                self.finish_text_edit();
                if self.open_group(id, true) {
                    self.sel.clear();
                    self.set_status(self.t("grp.opened"));
                }
                true
            }
            DoubleClick::EditText | DoubleClick::OpenGroup => {
                if s.lock.text {
                    self.set_status(self.t("lock.no_text"));
                    return true;
                }
                if s.kind == Kind::Group && !s.behavior.group_text {
                    return true;
                }
                false
            }
            DoubleClick::Nothing => true,
            DoubleClick::FollowLink => {
                if let Some(l) = self.shape_links(id).into_iter().next() {
                    self.follow_link(&l);
                }
                true
            }
            DoubleClick::Format => {
                self.sel = vec![id];
                self.run("format.fill");
                true
            }
            DoubleClick::Page(p) => {
                match self.pages.iter().position(|e| e.name == *p) {
                    Some(i) => self.switch_page(i),
                    None => self.set_status(format!("{}: {p}", self.t("hl.no_page"))),
                }
                true
            }
        }
    }

    /// Run a command of this module; false if it is not one.
    pub(crate) fn run_sheet(&mut self, id: &str) -> bool {
        let one = || self.shapes.iter().find(|s| self.sel.contains(&s.id)).cloned();
        match id {
            "format.style" => {
                if self.sel.is_empty() {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                }
                self.tsheet.assign = Some(AssignDlg { pick: [self.sel_style(Part::Line), self.sel_style(Part::Fill), self.sel_style(Part::Text)], keep: true });
            }
            "format.style_define" => {
                let mut list = self.styles.clone();
                if list.is_empty() {
                    list = sheet::default_styles(self.doc.english);
                }
                self.tsheet.define = Some(DefineDlg { list, at: 0 });
            }
            "edit.layers" => self.tsheet.layers = Some(LayersDlg { layers: self.page.layers.clone() }),
            "shape.layer" => {
                if self.sel.is_empty() {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                }
                let sel: Vec<&Shape> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).collect();
                let on = self
                    .page
                    .layers
                    .list
                    .iter()
                    .map(|l| {
                        let n = sel.iter().filter(|s| s.layers.contains(&l.id)).count();
                        (l.id, if n == 0 { Some(false) } else if n == sel.len() { Some(true) } else { None })
                    })
                    .collect();
                self.tsheet.member = Some(MemberDlg { on, new_name: String::new() });
            }
            "format.behavior" | "format.double_click" => {
                let Some(s) = one() else {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                };
                let page = match &s.behavior.double_click {
                    DoubleClick::Page(p) => p.clone(),
                    _ => String::new(),
                };
                self.tsheet.behavior = Some(BehaviorDlg { tab: u8::from(id == "format.double_click"), b: s.behavior.clone(), page });
            }
            "format.protection" => {
                // Without a selection: the shapes protected against selection (else they could
                // never be freed again).
                let freed = self.sel.is_empty();
                if freed {
                    self.sel = self.shapes.iter().filter(|s| s.lock.select).map(|s| s.id).collect();
                }
                if self.sel.is_empty() {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                }
                let sel: Vec<Lock> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).map(|s| s.lock).collect();
                let on = (0..12)
                    .map(|k| {
                        let vals: Vec<bool> = sel.iter().map(|l| *l.clone().fields()[k].1).collect();
                        if vals.iter().all(|v| *v) {
                            Some(true)
                        } else if vals.iter().all(|v| !*v) {
                            Some(false)
                        } else {
                            None
                        }
                    })
                    .collect();
                self.tsheet.protect = Some(ProtectDlg { ids: self.sel.clone(), on });
                // Shapes protected against selection do not stay selected.
                if freed {
                    self.sel.clear();
                }
            }
            "format.special" => {
                let Some(s) = one() else {
                    self.set_status(self.t("ops.need_one"));
                    return true;
                };
                self.tsheet.special = Some(SpecialDlg { id: s.id, name: s.name.clone().unwrap_or_default(), sp: s.special.clone() });
            }
            _ => return false,
        }
        true
    }

    /// The windows of this module.
    pub(crate) fn sheet_windows(&mut self, ctx: &egui::Context) {
        self.assign_window(ctx);
        self.define_window(ctx);
        self.layers_window(ctx);
        self.member_window(ctx);
        self.behavior_window(ctx);
        self.protect_window(ctx);
        self.special_window(ctx);
    }

    fn assign_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.assign.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let names: Vec<(u32, String)> = self.styles.iter().map(|s| (s.id, s.name.clone())).collect();
        egui::Window::new(tr(lang, "format.style")).id(egui::Id::new("sp_style_assign")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            egui::Grid::new("sp_style_assign_g").num_columns(2).show(ui, |ui| {
                for (p, t) in PART_TEXT {
                    ui.label(tr(lang, t));
                    let k = idx(p);
                    let shown = match d.pick[k] {
                        None => "…".to_string(),
                        Some(None) => "–".into(),
                        Some(Some(i)) => names.iter().find(|(x, _)| *x == i).map_or_else(|| format!("#{i}"), |n| n.1.clone()),
                    };
                    egui::ComboBox::from_id_salt(("sp_assign", k)).width(200.0).selected_text(shown).show_ui(ui, |ui| {
                        ui.selectable_value(&mut d.pick[k], Some(None), "–");
                        for (i, n) in &names {
                            ui.selectable_value(&mut d.pick[k], Some(Some(*i)), n);
                        }
                    });
                    ui.end_row();
                }
            });
            ui.checkbox(&mut d.keep, tr(lang, "style.keep"));
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            for (p, _) in PART_TEXT {
                if let Some(x) = d.pick[idx(p)] {
                    self.assign_style(p, x, d.keep);
                }
            }
        }
        self.tsheet.assign = if ok || cancel || !open { None } else { Some(d) };
    }

    fn define_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.define.clone() else { return };
        let lang = self.lang;
        let locked = self.protect;
        let (mut ok, mut cancel, mut open, mut take) = (false, false, true, false);
        let fonts = self.fonts.names();
        let builtin = self.builtin_font();
        egui::Window::new(tr(lang, "format.style_define")).id(egui::Id::new("sp_style_define")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            if locked {
                ui.label(RichText::new(tr(lang, "set.protected_note")).color(Color32::from_rgb(180, 60, 40)));
            }
            ui.add_enabled_ui(!locked, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(170.0);
                        egui::ScrollArea::vertical().id_salt("sp_style_list").max_height(300.0).show(ui, |ui| {
                            for (i, s) in d.list.iter().enumerate() {
                                if ui.selectable_label(d.at == i, &s.name).clicked() {
                                    d.at = i;
                                }
                            }
                        });
                        ui.horizontal(|ui| {
                            if ui.button(tr(lang, "style.new")).clicked() {
                                let id = d.list.iter().map(|s| s.id + 1).max().unwrap_or(1).max(100);
                                let base = d.list.get(d.at).map(|s| s.style.clone()).unwrap_or_default();
                                d.list.push(StyleDef { id, name: format!("{} {}", tr(lang, "style.prefix"), d.list.len() + 1), based_on: d.list.get(d.at).map(|s| s.id), style: base, ..Default::default() });
                                d.at = d.list.len() - 1;
                            }
                            if ui.button(tr(lang, "style.delete")).clicked() && d.at < d.list.len() {
                                let gone = d.list.remove(d.at).id;
                                for s in &mut d.list {
                                    if s.based_on == Some(gone) {
                                        s.based_on = None;
                                    }
                                }
                                d.at = d.at.saturating_sub(1);
                            }
                        });
                    });
                    ui.separator();
                    let others: Vec<(u32, String)> = d.list.iter().map(|s| (s.id, s.name.clone())).collect();
                    if let Some(s) = d.list.get_mut(d.at) {
                        ui.vertical(|ui| {
                            egui::Grid::new("sp_style_def_g").num_columns(2).show(ui, |ui| {
                                ui.label(tr(lang, "style.name"));
                                ui.text_edit_singleline(&mut s.name);
                                ui.end_row();
                                ui.label(tr(lang, "style.based_on"));
                                let shown = s.based_on.and_then(|b| others.iter().find(|(x, _)| *x == b).map(|x| x.1.clone())).unwrap_or_else(|| "–".into());
                                egui::ComboBox::from_id_salt("sp_style_based").width(180.0).selected_text(shown).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut s.based_on, None, "–");
                                    for (i, n) in others.iter().filter(|(i, _)| *i != s.id) {
                                        ui.selectable_value(&mut s.based_on, Some(*i), n);
                                    }
                                });
                                ui.end_row();
                                ui.label(tr(lang, "style.parts"));
                                ui.horizontal(|ui| {
                                    ui.checkbox(&mut s.line, tr(lang, "style.line"));
                                    ui.checkbox(&mut s.fill, tr(lang, "style.fill"));
                                    ui.checkbox(&mut s.text, tr(lang, "style.text"));
                                });
                                ui.end_row();
                            });
                            ui.separator();
                            let st = &mut s.style;
                            egui::Grid::new("sp_style_vals").num_columns(2).show(ui, |ui| {
                                if s.line {
                                    ui.label(RichText::new(tr(lang, "style.line")).strong());
                                    ui.horizontal(|ui| {
                                        let mut on = st.line.is_some();
                                        ui.checkbox(&mut on, "");
                                        let mut c = st.line.unwrap_or([0, 0, 0]);
                                        ui.color_edit_button_srgb(&mut c);
                                        st.line = on.then_some(c);
                                        ui.add(egui::DragValue::new(&mut st.line_w).speed(0.05).range(0.0..=20.0).suffix(" mm"));
                                    });
                                    ui.end_row();
                                }
                                if s.fill {
                                    ui.label(RichText::new(tr(lang, "style.fill")).strong());
                                    ui.horizontal(|ui| {
                                        let mut on = st.fill.is_some();
                                        ui.checkbox(&mut on, "");
                                        let mut c = st.fill.unwrap_or([255, 255, 255]);
                                        ui.color_edit_button_srgb(&mut c);
                                        st.fill = on.then_some(c);
                                        ui.add(egui::DragValue::new(&mut st.transparency).range(0..=100).suffix(" %"));
                                    });
                                    ui.end_row();
                                }
                                if s.text {
                                    ui.label(RichText::new(tr(lang, "style.text")).strong());
                                    ui.horizontal(|ui| {
                                        let shown = if st.text.font.is_empty() { builtin.clone() } else { st.text.font.clone() };
                                        egui::ComboBox::from_id_salt("sp_style_font").width(130.0).selected_text(shown).show_ui(ui, |ui| {
                                            ui.selectable_value(&mut st.text.font, String::new(), &builtin);
                                            for f in &fonts {
                                                ui.selectable_value(&mut st.text.font, f.clone(), f);
                                            }
                                        });
                                        ui.add(egui::DragValue::new(&mut st.text.size_pt).speed(0.5).range(1.0..=500.0).suffix(" pt"));
                                        ui.color_edit_button_srgb(&mut st.text.color);
                                        ui.toggle_value(&mut st.text.bold, RichText::new("F").strong());
                                        ui.toggle_value(&mut st.text.italic, RichText::new("K").italics());
                                    });
                                    ui.end_row();
                                }
                            });
                            if ui.button(tr(lang, "style.take")).on_hover_text(tr(lang, "style.take_tip")).clicked() {
                                take = true;
                            }
                        });
                    }
                });
            });
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.add_enabled(!locked, egui::Button::new(tr(lang, "dlg.ok"))).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if take
            && let Some(from) = self.shapes.iter().find(|s| self.sel.contains(&s.id))
            && let Some(s) = d.list.get_mut(d.at)
        {
            s.style = from.style.clone();
        }
        if ok {
            for s in &mut d.list {
                s.style.sanitize();
                s.name = s.name.trim().chars().take(200).collect();
            }
            let before = self.styles.clone();
            let after = d.list.clone();
            // Shapes whose style is gone keep their values, the link goes.
            let gone: Vec<u32> = before.iter().map(|s| s.id).filter(|i| !after.iter().any(|a| a.id == *i)).collect();
            self.remember();
            for (k, e) in self.pages.iter_mut().enumerate() {
                if k != self.current {
                    e.history.push(e.shapes.clone());
                }
            }
            let fix = |shapes: &mut Vec<Shape>| {
                for s in after.iter() {
                    if before.iter().find(|b| b.id == s.id) != Some(s) {
                        sheet::restyle_users(&before, &after, s.id, shapes);
                    }
                }
                for s in shapes.iter_mut() {
                    for p in sheet::PARTS {
                        if s.styles.get(p).is_some_and(|i| gone.contains(&i)) {
                            s.styles.set(p, None);
                        }
                    }
                }
            };
            fix(&mut self.shapes);
            let cur = self.current;
            for (k, e) in self.pages.iter_mut().enumerate() {
                if k != cur {
                    fix(&mut e.shapes);
                }
            }
            self.styles = after;
            self.files.dirty = true;
        }
        self.tsheet.define = if ok || cancel || !open { None } else { Some(d) };
    }

    /// A colour chosen in the colour window for a layer.
    pub(crate) fn layer_color_taken(&mut self, c: [u8; 3]) {
        if let (Some(id), Some(d)) = (self.tsheet.color_for.take(), self.tsheet.layers.as_mut())
            && let Some(l) = d.layers.list.iter_mut().find(|l| l.id == id)
        {
            l.color = Some(c);
        }
    }

    fn layers_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.layers.clone() else { return };
        let lang = self.lang;
        let locked = self.protect;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let counts: Vec<(u32, usize)> = d.layers.list.iter().map(|l| (l.id, self.shapes.iter().filter(|s| s.layers.contains(&l.id)).count())).collect();
        let recent = self.fmt.recent.clone();
        let mut custom: Option<(u32, [u8; 3])> = None;
        egui::Window::new(tr(lang, "layer.title")).id(egui::Id::new("sp_layer_props3")).collapsible(false).resizable(true).default_width(980.0).min_width(760.0).open(&mut open).show(ctx, |ui| {
            if locked {
                ui.label(RichText::new(tr(lang, "set.protected_note")).color(Color32::from_rgb(180, 60, 40)));
            }
            ui.add_enabled_ui(!locked, |ui| {
                let mut remove = None;
                // Name takes what the other columns leave (at least 260); the tick columns are
                // narrow and all equally wide.
                const TICK_W: f32 = 58.0;
                const COLOR_W: f32 = 230.0;
                // What the columns besides the name took last time (measured), so the name gets
                // exactly the rest and nothing runs out on the right.
                // The colour column is as wide as its content needs (measured, only ever growing,
                // so nothing swings); the name takes what is left.
                let color_id = egui::Id::new("sp_layer_color_w");
                let color_w = ui.data(|d| d.get_temp::<f32>(color_id)).unwrap_or(COLOR_W).max(COLOR_W);
                let rest = 7.0 * TICK_W + color_w + 30.0 + 9.0 * 10.0;
                let name_w = (ui.available_width() - rest - 24.0).max(200.0);
                let mut color_seen = color_w;
                let center = |ui: &mut Ui, add: &mut dyn FnMut(&mut Ui) -> egui::Response| ui.allocate_ui_with_layout(egui::vec2(TICK_W, 20.0), egui::Layout::top_down(egui::Align::Center), |ui| add(ui)).inner;
                egui::ScrollArea::vertical().id_salt("sp_layer_scroll").max_height(360.0).auto_shrink([false, true]).show(ui, |ui| {
                    egui::Grid::new("sp_layer_grid3").num_columns(10).spacing([10.0, 6.0]).striped(true).show(ui, |ui| {
                        let head = |ui: &mut Ui, t: &str, tip: &str, w: f32, mid: bool| {
                            let r = ui.allocate_ui_with_layout(egui::vec2(w, 18.0), egui::Layout::top_down(if mid { egui::Align::Center } else { egui::Align::Min }), |ui| {
                                ui.set_min_width(w);
                                ui.label(RichText::new(tr(lang, t)).small().strong())
                            });
                            if !tip.is_empty() {
                                r.inner.on_hover_text(tr(lang, tip));
                            }
                        };
                        head(ui, "layer.name", "", name_w, false);
                        for (t, tip) in [("layer.count_s", "layer.count_tip"), ("layer.visible", ""), ("layer.print", ""), ("layer.active", "layer.active_tip"), ("layer.lock", "layer.lock_tip"), ("layer.snap", "layer.snap_tip"), ("layer.glue", "layer.glue_tip")] {
                            head(ui, t, tip, TICK_W, true);
                        }
                        head(ui, "layer.color", "layer.color_tip", color_w, false);
                        ui.label("");
                        ui.end_row();
                        let active = d.layers.active;
                        let mut set_active = None;
                        for (i, l) in d.layers.list.iter_mut().enumerate() {
                            ui.add(egui::TextEdit::singleline(&mut l.name).desired_width(name_w));
                            let n = counts.iter().find(|c| c.0 == l.id).map_or(0, |c| c.1).to_string();
                            center(ui, &mut |ui| ui.label(n.as_str()).on_hover_text(tr(lang, "layer.count_tip")));
                            center(ui, &mut |ui| ui.checkbox(&mut l.visible, ""));
                            center(ui, &mut |ui| ui.checkbox(&mut l.print, ""));
                            if center(ui, &mut |ui| ui.radio(active == Some(l.id), "")).clicked() {
                                set_active = Some(if active == Some(l.id) { None } else { Some(l.id) });
                            }
                            center(ui, &mut |ui| ui.checkbox(&mut l.locked, ""));
                            center(ui, &mut |ui| ui.checkbox(&mut l.snap, ""));
                            center(ui, &mut |ui| ui.checkbox(&mut l.glue, ""));
                            let cell = ui.horizontal(|ui| {
                                ui.set_min_width(color_w);
                                // A shorter transparency slider.
                                ui.spacing_mut().slider_width = 70.0;
                                let mut on = l.color.is_some();
                                ui.checkbox(&mut on, "").on_hover_text(tr(lang, "layer.color_tip"));
                                ui.add_enabled_ui(on, |ui| {
                                    let c = l.color.unwrap_or([200, 30, 30]);
                                    let mut px = [c[0], c[1], c[2], (255.0 * (100.0 - f32::from(l.transparency)) / 100.0).round() as u8];
                                    let mut ask = crate::format::ColorAsk::default();
                                    // Each layer its own colour list (else one click opened all of them).
                                    ui.push_id(("sp_layer_color", l.id), |ui| crate::format::page_color(ui, lang, crate::format::Target::Layer, &mut px, &recent, &mut ask));
                                    if on {
                                        l.color = Some([px[0], px[1], px[2]]);
                                        l.transparency = ((255.0 - f32::from(px[3])) / 255.0 * 100.0).round().clamp(0.0, 100.0) as u8;
                                    }
                                    if let Some((_, cur)) = ask.custom {
                                        custom = Some((l.id, cur));
                                    }
                                });
                                if !on {
                                    l.color = None;
                                }
                            });
                            color_seen = color_seen.max(cell.response.rect.width());
                            let del = crate::widgets::icon_button(ui, "trash", true).on_hover_text(tr(lang, "layer.delete"));
                            if del.clicked() {
                                remove = Some(i);
                            }
                            ui.end_row();
                        }
                        if let Some(a) = set_active {
                            d.layers.active = a;
                        }
                    });
                    if color_seen > color_w + 0.5 && color_seen.is_finite() {
                        ui.data_mut(|d| d.insert_temp(color_id, color_seen.min(600.0)));
                        ui.ctx().request_repaint();
                    }
                });
                // A little room below the list.
                ui.add_space(8.0);
                if let Some(i) = remove {
                    d.layers.list.remove(i);
                }
                if ui.button(tr(lang, "layer.new")).clicked() {
                    let id = d.layers.next_id();
                    d.layers.list.push(Layer { id, name: format!("{} {}", tr(lang, "layer.prefix"), id + 1), ..Default::default() });
                }
                ui.label(RichText::new(tr(lang, "layer.hint")).small().weak());
            });
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.add_enabled(!locked, egui::Button::new(tr(lang, "dlg.ok"))).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if let Some((id, cur)) = custom {
            self.tsheet.color_for = Some(id);
            self.fmt.color_dlg = Some(crate::format::ColorDlg::new(crate::format::Target::Layer, cur));
        }
        if ok && d.layers != self.page.layers {
            d.layers.sanitize();
            // Shapes leave deleted layers.
            let ids: Vec<u32> = d.layers.list.iter().map(|l| l.id).collect();
            if self.shapes.iter().any(|s| s.layers.iter().any(|x| !ids.contains(x))) {
                self.remember();
                for s in &mut self.shapes {
                    s.layers.retain(|x| ids.contains(x));
                }
            }
            self.page.layers = d.layers.clone();
            self.files.dirty = true;
        }
        self.tsheet.layers = if ok || cancel || !open { None } else { Some(d) };
    }

    fn member_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.member.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open, mut add) = (false, false, true, false);
        let names: Vec<(u32, String)> = self.page.layers.list.iter().map(|l| (l.id, l.name.clone())).collect();
        egui::Window::new(tr(lang, "shape.layer")).id(egui::Id::new("sp_layer_member")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            if names.is_empty() {
                ui.label(RichText::new(tr(lang, "layer.none")).small().weak());
            }
            for (id, on) in &mut d.on {
                let name = names.iter().find(|n| n.0 == *id).map(|n| n.1.clone()).unwrap_or_default();
                let mut v = on.unwrap_or(false);
                let r = ui.add(egui::Checkbox::new(&mut v, name).indeterminate(on.is_none()));
                if r.changed() {
                    *on = Some(v);
                }
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut d.new_name).hint_text(tr(lang, "layer.new_name")).desired_width(160.0));
                if ui.add_enabled(!self.protect && !d.new_name.trim().is_empty(), egui::Button::new(tr(lang, "layer.new"))).clicked() {
                    add = true;
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if add {
            let id = self.page.layers.next_id();
            self.page.layers.list.push(Layer { id, name: d.new_name.trim().chars().take(200).collect(), ..Default::default() });
            d.on.push((id, Some(true)));
            d.new_name.clear();
            self.files.dirty = true;
        }
        if ok {
            self.remember();
            let sel = self.sel.clone();
            for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
                for (id, on) in &d.on {
                    match on {
                        Some(true) if !s.layers.contains(id) => s.layers.push(*id),
                        Some(false) => s.layers.retain(|x| x != id),
                        _ => {}
                    }
                }
            }
        }
        self.tsheet.member = if ok || cancel || !open { None } else { Some(d) };
    }

    fn behavior_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.behavior.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let pages: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let group = self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.kind == Kind::Group);
        egui::Window::new(tr(lang, "format.behavior")).id(egui::Id::new("sp_behavior")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut d.tab, 0, tr(lang, "beh.tab"));
                ui.selectable_value(&mut d.tab, 1, tr(lang, "beh.dbl_tab"));
            });
            ui.separator();
            if d.tab == 0 {
                ui.label(RichText::new(tr(lang, "beh.style")).strong());
                ui.horizontal(|ui| {
                    ui.radio_value(&mut d.b.as_line, None, tr(lang, "beh.auto"));
                    ui.radio_value(&mut d.b.as_line, Some(true), tr(lang, "beh.line"));
                    ui.radio_value(&mut d.b.as_line, Some(false), tr(lang, "beh.box"));
                });
                ui.checkbox(&mut d.b.handles, tr(lang, "beh.handles"));
                ui.add_space(6.0);
                ui.add_enabled_ui(group, |ui| {
                    ui.label(RichText::new(tr(lang, "beh.group")).strong());
                    ui.radio_value(&mut d.b.group_select, GroupSelect::GroupFirst, tr(lang, "beh.group_first"));
                    ui.radio_value(&mut d.b.group_select, GroupSelect::MembersFirst, tr(lang, "beh.members_first"));
                    ui.radio_value(&mut d.b.group_select, GroupSelect::GroupOnly, tr(lang, "beh.group_only"));
                    ui.checkbox(&mut d.b.group_text, tr(lang, "beh.group_text"));
                });
                ui.label(RichText::new(tr(lang, "beh.later")).small().weak());
            } else {
                let mut k = match &d.b.double_click {
                    DoubleClick::Nothing => 0,
                    DoubleClick::EditText => 1,
                    DoubleClick::OpenGroup => 2,
                    DoubleClick::FollowLink => 3,
                    DoubleClick::Format => 4,
                    DoubleClick::Page(_) => 5,
                };
                for (i, t) in ["dbl.nothing", "dbl.text", "dbl.group", "dbl.link", "dbl.format", "dbl.page"].iter().enumerate() {
                    ui.radio_value(&mut k, i, tr(lang, t));
                }
                ui.add_enabled_ui(k == 5, |ui| {
                    egui::ComboBox::from_id_salt("sp_dbl_page").width(200.0).selected_text(if d.page.is_empty() { "–".to_string() } else { d.page.clone() }).show_ui(ui, |ui| {
                        for p in &pages {
                            ui.selectable_value(&mut d.page, p.clone(), p);
                        }
                    });
                });
                d.b.double_click = match k {
                    0 => DoubleClick::Nothing,
                    2 => DoubleClick::OpenGroup,
                    3 => DoubleClick::FollowLink,
                    4 => DoubleClick::Format,
                    5 => DoubleClick::Page(d.page.clone()),
                    _ => DoubleClick::EditText,
                };
            }
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            self.remember();
            let sel = self.sel.clone();
            for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
                s.behavior = d.b.clone();
            }
        }
        self.tsheet.behavior = if ok || cancel || !open { None } else { Some(d) };
    }

    fn protect_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.protect.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let names: Vec<&'static str> = Lock::default().fields().iter().map(|f| f.0).collect();
        egui::Window::new(tr(lang, "format.protection")).id(egui::Id::new("sp_protect")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            egui::Grid::new("sp_protect_g").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                for (k, n) in names.iter().enumerate() {
                    if let Some(on) = d.on.get_mut(k) {
                        let mut v = on.unwrap_or(false);
                        if ui.add(egui::Checkbox::new(&mut v, tr(lang, n)).indeterminate(on.is_none())).changed() {
                            *on = Some(v);
                        }
                    }
                    if k % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "lock.all")).clicked() {
                    d.on.iter_mut().for_each(|x| *x = Some(true));
                }
                if ui.button(tr(lang, "lock.none")).clicked() {
                    d.on.iter_mut().for_each(|x| *x = Some(false));
                }
            });
            ui.label(RichText::new(tr(lang, "lock.hint")).small().weak());
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            // With a protection password the change asks for it first (1.19).
            if self.guard.is_empty() {
                self.apply_locks(&d);
            } else {
                self.ask_pw(crate::protect_ui::PwFor::ShapeLocks(d.clone()));
            }
        }
        self.tsheet.protect = if ok || cancel || !open { None } else { Some(d) };
    }

    /// Take over the settings of the Protection window.
    pub(crate) fn apply_locks(&mut self, d: &ProtectDlg) {
        self.remember();
        let sel = d.ids.clone();
        for s in self.shapes.iter_mut().filter(|s| sel.contains(&s.id)) {
            for (k, f) in s.lock.fields().into_iter().enumerate() {
                if let Some(Some(v)) = d.on.get(k) {
                    *f.1 = *v;
                }
            }
        }
        self.tsheet.fresh = true;
    }

    fn special_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.tsheet.special.clone() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let Some(s) = self.shapes.iter().find(|s| s.id == d.id).cloned() else {
            self.tsheet.special = None;
            return;
        };
        let layers: Vec<String> = s.layers.iter().filter_map(|i| self.page.layers.get(*i).map(|l| l.name.clone())).collect();
        let kind = format!("{:?}", s.kind);
        egui::Window::new(tr(lang, "format.special")).id(egui::Id::new("sp_special")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            egui::Grid::new("sp_special_g").num_columns(2).show(ui, |ui| {
                ui.label(tr(lang, "spec.name"));
                ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(260.0));
                ui.end_row();
                ui.label(tr(lang, "spec.id"));
                ui.label(s.id.to_string());
                ui.end_row();
                ui.label(tr(lang, "spec.kind"));
                ui.label(kind);
                ui.end_row();
                ui.label(tr(lang, "spec.master"));
                ui.label(s.master.clone().unwrap_or_else(|| "–".into()));
                ui.end_row();
                ui.label(tr(lang, "spec.layers"));
                ui.label(if layers.is_empty() { "–".to_string() } else { layers.join(", ") });
                ui.end_row();
                ui.label(tr(lang, "spec.help"));
                ui.add(egui::TextEdit::multiline(&mut d.sp.help).desired_width(260.0).desired_rows(2));
                ui.end_row();
            });
            ui.label(RichText::new(tr(lang, "spec.help_hint")).small().weak());
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            self.remember();
            if let Some(x) = self.shapes.iter_mut().find(|x| x.id == d.id) {
                let n = d.name.trim();
                x.name = (!n.is_empty()).then(|| n.chars().take(200).collect());
                x.special = d.sp.clone();
            }
        }
        self.tsheet.special = if ok || cancel || !open { None } else { Some(d) };
    }

    /// The colour shapes on coloured layers take (painted shape, not stored).
    pub(crate) fn layer_colored(&self, s: &Shape) -> Option<Shape> {
        layer_colored(&self.page.layers, s)
    }
}

/// Shape `s` in the colour of its layers in `ls`, if one of them has a colour.
pub(crate) fn layer_colored(ls: &sheet::Layers, s: &Shape) -> Option<Shape> {
    let (c, t) = ls.color(&s.layers)?;
    let mut x = s.clone();
    recolor(&mut x, c, t);
    Some(x)
}

/// Paint a shape (and its members) in a layer colour.
fn recolor(s: &mut Shape, c: [u8; 3], transparency: u8) {
    if s.style.line.is_some() {
        s.style.line = Some(c);
    }
    if let Some(p) = &mut s.style.pattern {
        p.color = c;
        s.style.transparency = transparency.max(s.style.transparency);
    } else if s.style.fill.is_some() {
        s.style.fill = Some(c);
        s.style.transparency = transparency.max(s.style.transparency);
        s.style.gradient = None;
    }
    s.style.text.color = c;
    for r in &mut s.rich.runs {
        if r.f.color.is_some() {
            r.f.color = Some(c);
        }
    }
    for m in &mut s.children {
        recolor(m, c, transparency);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_hide_lock_and_take_new_shapes() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.page.layers.list = vec![Layer { id: 0, name: "Kabel".into(), ..Default::default() }, Layer { id: 1, name: "Geräte".into(), locked: true, ..Default::default() }];
        a.page.layers.active = Some(0);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        let s = a.shapes.last().cloned().unwrap_or_default();
        assert_eq!(s.layers, vec![0], "new shapes on the active layer");
        assert!(a.pickable(&s));
        let mut t = s.clone();
        t.layers = vec![1];
        assert!(!a.pickable(&t), "locked layer");
        a.page.layers.list[0].visible = false;
        assert!(!a.pickable(&s), "hidden layer");
    }

    #[test]
    fn protection_holds_and_deleting_asks() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let mut s = Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0));
        s.lock = Lock { x: true, delete: true, ..Default::default() };
        a.add_shape(s, false);
        a.hold_locks();
        let id = a.shapes.last().map_or(0, |s| s.id);
        let x0 = a.shapes.last().map_or(0.0, |s| s.pin.0);
        if let Some(s) = a.shapes.last_mut() {
            s.pin.0 += 7.0;
            s.pin.1 += 3.0;
        }
        a.hold_locks();
        let s = a.shapes.last().cloned().unwrap_or_default();
        assert!((s.pin.0 - x0).abs() < 1e-9, "x is held");
        a.sel = vec![id];
        a.run("edit.delete");
        assert!(a.shapes.iter().any(|s| s.id == id), "protected against deleting");
    }

    #[test]
    fn define_styles_changes_their_shapes() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.sel = a.shapes.iter().map(|s| s.id).collect();
        a.assign_style(Part::Line, Some(2), false);
        let mut list = a.styles.clone();
        if let Some(n) = list.iter_mut().find(|s| s.id == 2) {
            n.style.line = Some([0, 128, 0]);
        }
        a.tsheet.define = Some(DefineDlg { list: list.clone(), at: 0 });
        // As if OK was pressed.
        let before = a.styles.clone();
        sheet::restyle_users(&before, &list, 2, &mut a.shapes);
        assert_eq!(a.shapes[0].style.line, Some([0, 128, 0]));
    }
}
