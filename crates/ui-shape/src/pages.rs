//! Several pages per drawing (tabs at the bottom), each with its own settings and frame; painting
//! of the frame on the page.

use egui::{Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, pos2};
use serde::{Deserialize, Serialize};

use crate::frames::{self, FrameTemplate, PageInfo};
use crate::page::{PageSettings, View};
use crate::{ShapeApp, tr};

/// One page of the drawing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PageEntry {
    pub name: String,
    /// Settings while the page is not the active one (the active page lives in `ShapeApp::page`).
    pub settings: PageSettings,
    /// Name of the frame (in the drawing's frames), if any.
    pub frame: Option<String>,
    /// Where the view was when the page was left.
    #[serde(skip)]
    pub view: Option<View>,
    /// Shapes while the page is not the active one (the active page's are in `ShapeApp::shapes`).
    pub shapes: Vec<crate::shapes::Shape>,
    #[serde(skip)]
    pub history: crate::shapes::History,
}

impl Default for PageEntry {
    fn default() -> Self {
        PageEntry { name: "Seite-1".into(), settings: PageSettings::default(), frame: None, view: None, shapes: Vec::new(), history: Default::default() }
    }
}

/// A page tab action, done after drawing the tabs.
#[derive(Clone, Debug, PartialEq)]
enum TabAct {
    Switch(usize),
    Add,
    Duplicate(usize),
    Delete(usize),
    /// Ctrl+click: add or take out a page of the selection; Shift+click: the range from the
    /// active page.
    Toggle(usize),
    Range(usize),
    /// Ask before deleting these pages.
    AskDelete(Vec<usize>),
    StartRename(usize),
    Rename(usize, String),
    Move(usize, isize),
    /// Open page setup, with the page part (true) or the frames marked.
    Setup(bool),
    /// Make the page a background sheet, or a page again.
    BgSheet(usize),
    /// Verschieben/Kopieren nach … for these pages.
    MoveCopy(Vec<usize>),
}

impl ShapeApp {
    /// Write the active page back into its entry.
    pub(crate) fn sync_page(&mut self) {
        let view = self.canvas.view;
        self.finish_text_edit();
        let shapes = self.closed_shapes();
        if let Some(e) = self.pages.get_mut(self.current) {
            e.settings = self.page.clone();
            e.view = Some(view);
            e.shapes = shapes;
            e.history = self.history.clone();
        }
    }

    /// Make page `i` the active one.
    pub(crate) fn switch_page(&mut self, i: usize) {
        self.tab_sel.clear();
        if i >= self.pages.len() || i == self.current {
            return;
        }
        self.sync_page();
        self.current = i;
        self.tsheet.fresh = true;
        self.page = self.pages[i].settings.clone();
        self.load_page_shapes();
        match self.pages[i].view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
        self.canvas.drag = crate::canvas::Drag::None;
        self.end_cline_tool();
    }

    /// Take the shapes and history of the active page out of its entry.
    pub(crate) fn load_page_shapes(&mut self) {
        if let Some(e) = self.pages.get(self.current) {
            self.shapes = e.shapes.clone();
            self.history = e.history.clone();
        }
        self.open_groups.clear();
        self.sel.clear();
        self.obj_drag = None;
        self.text_edit = None;
    }

    /// A page name not used yet: Seite-n.
    pub(crate) fn new_page_name(&self) -> String {
        let base = tr(self.lang, "page.prefix");
        (1..).map(|n| format!("{base}-{n}")).find(|n| !self.pages.iter().any(|p| &p.name == n)).unwrap_or_else(|| base.to_string())
    }

    /// Add a page after the active one: default page settings, the same frame and title blocks.
    pub(crate) fn add_page(&mut self) {
        self.forget_page_transfer();
        self.tab_sel.clear();
        if self.pages.len() >= 999 {
            return;
        }
        self.sync_page();
        let mut settings = self.default_page.clone();
        settings.guides.clear();
        settings.crosses.clear();
        settings.clines.clear();
        settings.views.clear();
        let mut carry: Vec<crate::shapes::Shape> = self.shapes.iter().filter(|s| s.frame.is_some() || s.dock.is_some()).cloned().collect();
        let entry = PageEntry { name: self.new_page_name(), settings, ..PageEntry::default() };
        let at = (self.current + 1).min(self.pages.len());
        self.pages.insert(at, entry);
        // Make it active without writing the old page over it.
        self.current = at;
        self.page = self.pages[at].settings.clone();
        self.load_page_shapes();
        self.fresh_copy_names(&mut carry);
        let mut next = self.next_id + 1;
        for mut s in carry {
            s.renumber(&mut next);
            self.shapes.push(s);
        }
        self.next_id = next - 1;
        frames::fit_layout(&mut self.shapes, self.page.size_mm());
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
        self.canvas.selected = None;
    }

    /// A copy of page `i` with everything on it, right after it, made the active page.
    pub(crate) fn duplicate_page(&mut self, i: usize) {
        self.forget_page_transfer();
        self.tab_sel.clear();
        if self.pages.len() >= 999 || i >= self.pages.len() {
            return;
        }
        self.sync_page();
        let mut entry = self.pages[i].clone();
        entry.history = Default::default();
        // Named views stay with the original (viewports keep showing it).
        entry.settings.views.clear();
        // Its shapes get names of their own (no name twice in the drawing).
        let mut copies = std::mem::take(&mut entry.shapes);
        self.fresh_copy_names(&mut copies);
        entry.shapes = copies;
        let base = entry.name.clone();
        entry.name = (2..).map(|n| format!("{base} ({n})")).find(|n| !self.pages.iter().any(|p| &p.name == n)).unwrap_or(base);
        let view = entry.view;
        let at = i + 1;
        self.pages.insert(at, entry);
        self.current = at;
        self.page = self.pages[at].settings.clone();
        self.load_page_shapes();
        match view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
    }

    /// Delete page `i` (the last page stays).
    pub(crate) fn delete_page(&mut self, i: usize) {
        self.forget_page_transfer();
        self.tab_sel.clear();
        if self.pages.len() <= 1 || i >= self.pages.len() {
            return;
        }
        self.sync_page();
        self.pages.remove(i);
        let next = if self.current > i || self.current >= self.pages.len() { self.current.saturating_sub(1) } else { self.current };
        self.current = next.min(self.pages.len() - 1);
        self.page = self.pages[self.current].settings.clone();
        self.load_page_shapes();
        match self.pages[self.current].view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
    }

    /// Delete several pages (at least one page stays).
    pub(crate) fn delete_pages(&mut self, mut list: Vec<usize>) {
        list.sort_unstable();
        list.dedup();
        if list.is_empty() || list.len() >= self.pages.len() {
            return;
        }
        for i in list.into_iter().rev() {
            self.delete_page(i);
        }
        self.tab_sel.clear();
    }

    /// The selected pages: the active page and the ones added with Ctrl or Shift.
    pub(crate) fn selected_pages(&self) -> Vec<usize> {
        let mut v = self.tab_sel.clone();
        v.push(self.current);
        v.sort_unstable();
        v.dedup();
        v
    }

    /// Move page `i` by `by` places.
    pub(crate) fn move_page(&mut self, i: usize, by: isize) {
        self.forget_page_transfer();
        self.tab_sel.clear();
        let j = i as isize + by;
        if i >= self.pages.len() || j < 0 || j as usize >= self.pages.len() {
            return;
        }
        let j = j as usize;
        self.pages.swap(i, j);
        if self.current == i {
            self.current = j;
        } else if self.current == j {
            self.current = i;
        }
    }

    /// Rename page `i`; empty or duplicate names are refused.
    pub(crate) fn rename_page(&mut self, i: usize, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() || name.len() > 60 || self.pages.iter().enumerate().any(|(k, p)| k != i && p.name == name) {
            return false;
        }
        match self.pages.get_mut(i) {
            Some(p) => {
                p.name = name.to_string();
                true
            }
            None => false,
        }
    }

    /// "1/3" and friends for the active page.
    pub(crate) fn page_info(&self) -> PageInfo {
        self.page_info_for(self.current, &self.page)
    }

    /// The page values of page `i` with settings `p`.
    pub(crate) fn page_info_for(&self, i: usize, p: &crate::page::PageSettings) -> PageInfo {
        let format = if p.format == crate::page::PaperFormat::Custom {
            let (w, h) = p.size_mm();
            format!("{} × {} mm", crate::page::trim_num(w), crate::page::trim_num(h))
        } else {
            p.format.name().to_string()
        };
        let (today, now) = frames::today_now(self.doc.date_fmt);
        // Background sheets are no pages of their own: they do not count.
        let sheet = |j: usize| if j == self.current { self.page.bg_sheet != 0 } else { self.pages.get(j).is_some_and(|e| e.settings.bg_sheet != 0) };
        let n = (0..self.pages.len()).filter(|&j| !sheet(j)).count();
        let no = (0..=i.min(self.pages.len().saturating_sub(1))).filter(|&j| !sheet(j)).count();
        PageInfo {
            page: self.pages.get(i).map(|e| e.name.clone()).unwrap_or_default(),
            sheet: format!("{no}/{n}"),
            pageno: no.to_string(),
            pages: n.to_string(),
            scale: p.scale_text(),
            format,
            today,
            now,
            file: self.files.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        }
    }

    /// The language of printed texts in this drawing.
    pub(crate) fn doc_lang(&self) -> crate::Lang {
        if self.doc.english { crate::Lang::En } else { crate::Lang::De }
    }

    /// Page tabs at the bottom: click switches, double-click renames, right-click for more.
    pub(crate) fn page_tabs(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut acts: Vec<TabAct> = Vec::new();
        let names: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let sheets: Vec<bool> = (0..self.pages.len()).map(|i| self.is_bg_sheet(i)).collect();
        let current = self.current;
        let count = names.len();
        let renaming = self.renaming.clone();
        // Scroll by the arrows; make the active tab visible when it changed.
        let mut scroll_by = 0.0;
        let reveal = self.tab_shown != Some(current);
        let overflow = self.tab_overflow;
        let offset = self.tab_scroll;
        let mut seen: Option<(f32, bool)> = None;
        let picked = self.selected_pages();
        let mods = ui.input(|i| i.modifiers);
        egui::Panel::bottom("sp_pages").exact_size(24.0).show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if overflow {
                    if ui.add(egui::Button::new("◀").small().frame(false)).on_hover_text(tr(lang, "pages.prev")).clicked() {
                        scroll_by -= 160.0;
                    }
                    if ui.add(egui::Button::new("▶").small().frame(false)).on_hover_text(tr(lang, "pages.next")).clicked() {
                        scroll_by += 160.0;
                    }
                }
                // Room for "+" and the page list on the right.
                let room = (ui.available_width() - if overflow { 130.0 } else { 30.0 }).max(60.0);
                let mut area = egui::ScrollArea::horizontal()
                    .id_salt("sp_page_tabs")
                    .max_width(room)
                    .auto_shrink([true, true])
                    .scroll_bar_visibility(egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden);
                if scroll_by != 0.0 {
                    area = area.horizontal_scroll_offset((offset + scroll_by).max(0.0));
                }
                ui.style_mut().always_scroll_the_only_direction = true;
                let out = area.show(ui, |ui| {
                    ui.horizontal_centered(|ui| {
                        for (i, name) in names.iter().enumerate() {
                            if let Some((ri, text)) = &renaming
                                && *ri == i
                            {
                                let mut t = text.clone();
                                let r = ui.add(egui::TextEdit::singleline(&mut t).desired_width(110.0));
                                r.request_focus();
                                let (enter, esc) = ui.input(|inp| (inp.key_pressed(egui::Key::Enter), inp.key_pressed(egui::Key::Escape)));
                                if esc {
                                    acts.push(TabAct::StartRename(usize::MAX));
                                } else if enter || r.lost_focus() {
                                    acts.push(TabAct::Rename(i, t));
                                } else {
                                    acts.push(TabAct::Rename(usize::MAX - 1, t));
                                }
                                continue;
                            }
                            // Background sheets: italic and grey.
                            let is_sheet = sheets.get(i).copied().unwrap_or(false);
                            let label = if is_sheet { egui::RichText::new(name.as_str()).italics().color(egui::Color32::from_gray(120)) } else { egui::RichText::new(name.as_str()) };
                            let tip = if is_sheet { tr(lang, "bg.sheet_tab_hint") } else { tr(lang, "pages.tab_hint") };
                            let r = ui.selectable_label(picked.contains(&i), label).on_hover_text(tip);
                            if i == current && reveal && scroll_by == 0.0 {
                                r.scroll_to_me(None);
                            }
                            if r.double_clicked() {
                                acts.push(TabAct::StartRename(i));
                            } else if r.clicked() {
                                acts.push(if mods.command {
                                    TabAct::Toggle(i)
                                } else if mods.shift {
                                    TabAct::Range(i)
                                } else {
                                    TabAct::Switch(i)
                                });
                            }
                            r.context_menu(|ui| {
                                if ui.button(tr(lang, "insert.page")).clicked() {
                                    acts.push(TabAct::Switch(i));
                                    acts.push(TabAct::Add);
                                    ui.close();
                                }
                                if ui.button(tr(lang, "page.duplicate")).clicked() {
                                    acts.push(TabAct::Duplicate(i));
                                    ui.close();
                                }
                                if ui.button(tr(lang, "pages.rename")).clicked() {
                                    acts.push(TabAct::StartRename(i));
                                    ui.close();
                                }
                                let move_text = if picked.len() > 1 && picked.contains(&i) {
                                    format!("{} ({})", tr(lang, "page.move_copy"), picked.len())
                                } else {
                                    tr(lang, "page.move_copy").to_string()
                                };
                                if ui.button(move_text).clicked() {
                                    acts.push(TabAct::MoveCopy(if picked.contains(&i) { picked.clone() } else { vec![i] }));
                                    ui.close();
                                }
                                let key = if is_sheet { "bg.sheet_off" } else { "bg.sheet_on" };
                                if ui.button(tr(lang, key)).clicked() {
                                    acts.push(TabAct::BgSheet(i));
                                    ui.close();
                                }
                                if picked.len() > 1 && picked.contains(&i) {
                                    let text = format!("{} ({})", tr(lang, "pages.delete_some"), picked.len());
                                    if ui.add_enabled(picked.len() < count, egui::Button::new(text)).clicked() {
                                        acts.push(TabAct::AskDelete(picked.clone()));
                                        ui.close();
                                    }
                                } else if ui.add_enabled(count > 1, egui::Button::new(tr(lang, "pages.delete"))).clicked() {
                                    acts.push(TabAct::Delete(i));
                                    ui.close();
                                }
                                ui.separator();
                                if ui.add_enabled(i > 0, egui::Button::new(tr(lang, "pages.left"))).clicked() {
                                    acts.push(TabAct::Move(i, -1));
                                    ui.close();
                                }
                                if ui.add_enabled(i + 1 < count, egui::Button::new(tr(lang, "pages.right"))).clicked() {
                                    acts.push(TabAct::Move(i, 1));
                                    ui.close();
                                }
                                ui.separator();
                                if ui.button(tr(lang, "setup.format")).clicked() {
                                    acts.push(TabAct::Switch(i));
                                    acts.push(TabAct::Setup(true));
                                    ui.close();
                                }
                            });
                        }
                    });
                });
                seen = Some((out.state.clamped_offset().x, out.content_size.x > out.inner_rect.width() + 1.0));
                if crate::widgets::icon_button(ui, "plus", true).on_hover_text(tr(lang, "insert.page")).clicked() {
                    acts.push(TabAct::Add);
                }
                if overflow {
                    let all = ui.add(egui::Button::new(format!("{} ▾", tr(lang, "pages.all"))).small()).on_hover_text(tr(lang, "pages.all"));
                    egui::Popup::menu(&all).show(|ui| {
                        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                            for (i, name) in names.iter().enumerate() {
                                if ui.selectable_label(i == current, name.as_str()).clicked() {
                                    acts.push(TabAct::Switch(i));
                                    ui.close();
                                }
                            }
                        });
                    });
                }
            });
        });
        if let Some((x, over)) = seen {
            self.tab_scroll = x;
            self.tab_overflow = over;
        }
        self.tab_shown = Some(current);
        // Asked before deleting several pages.
        if let Some(list) = self.tab_delete.clone() {
            let mut answer = None;
            let modal = egui::Modal::new(egui::Id::new("sp_pages_delete")).show(ui.ctx(), |ui| {
                ui.set_max_width(340.0);
                ui.label(tr(lang, "pages.delete_ask").replace("{n}", &list.len().to_string()));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(tr(lang, "pages.delete_some")).clicked() {
                        answer = Some(true);
                    }
                    if ui.button(tr(lang, "dlg.cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
            if modal.should_close() && answer.is_none() {
                answer = Some(false);
            }
            match answer {
                Some(true) => {
                    self.tab_delete = None;
                    self.delete_pages(list);
                }
                Some(false) => self.tab_delete = None,
                None => {}
            }
        }
        for a in acts {
            self.tab_act(a);
        }
    }

    /// What a click on page tab `i` does with the held keys: Ctrl adds or takes out, Shift
    /// picks the range from the active page, otherwise the page is opened.
    pub(crate) fn run_tab_click(&mut self, i: usize, mods: egui::Modifiers) {
        self.tab_act(if mods.command {
            TabAct::Toggle(i)
        } else if mods.shift {
            TabAct::Range(i)
        } else {
            TabAct::Switch(i)
        });
    }

    fn tab_act(&mut self, a: TabAct) {
        let lang = self.lang;
        if !matches!(a, TabAct::Toggle(_) | TabAct::Range(_) | TabAct::AskDelete(_) | TabAct::StartRename(_) | TabAct::Rename(..) | TabAct::Setup(_) | TabAct::MoveCopy(_)) {
            self.tab_sel.clear();
        }
        // A change of the pages: the page transfer before it can no longer be undone on its own.
        if matches!(a, TabAct::Add | TabAct::Duplicate(_) | TabAct::Delete(_) | TabAct::Rename(..) | TabAct::Move(..) | TabAct::BgSheet(_)) {
            self.forget_page_transfer();
        }
        match a {
            TabAct::Switch(i) => self.switch_page(i),
            TabAct::Add => self.add_page(),
            TabAct::Duplicate(i) => self.duplicate_page(i),
            TabAct::MoveCopy(list) => self.open_pagemove(list),
            TabAct::Delete(i) => self.delete_page(i),
            TabAct::Toggle(i) => {
                if i != self.current {
                    match self.tab_sel.iter().position(|x| *x == i) {
                        Some(k) => {
                            self.tab_sel.remove(k);
                        }
                        None => self.tab_sel.push(i),
                    }
                }
            }
            TabAct::Range(i) => {
                let (a, b) = (i.min(self.current), i.max(self.current));
                self.tab_sel = (a..=b).collect();
            }
            TabAct::AskDelete(list) => self.tab_delete = Some(list),
            TabAct::StartRename(i) => {
                self.renaming = self.pages.get(i).map(|p| (i, p.name.clone()));
            }
            TabAct::Rename(i, t) => {
                if i == usize::MAX - 1 {
                    // Still typing.
                    if let Some(r) = self.renaming.as_mut() {
                        r.1 = t;
                    }
                } else {
                    if !self.rename_page(i, &t) {
                        self.set_status(tr(lang, "pages.bad_name"));
                    }
                    self.renaming = None;
                }
            }
            TabAct::Move(i, by) => self.move_page(i, by),
            TabAct::Setup(page) => self.open_setup(page),
            TabAct::BgSheet(i) => self.toggle_bg_sheet(i),
        }
    }
}

/// Paint frame `t` for a page of `size` mm, with `zoom` points per page mm and `to` mapping page
/// mm to the screen (also used for the preview in the frame manager).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_frame_on(
    painter: &egui::Painter,
    t: &FrameTemplate,
    size: (f32, f32),
    props: &frames::DocProps,
    info: &PageInfo,
    zoom: f32,
    to: impl Fn((f32, f32)) -> Pos2,
    lang: crate::Lang,
) {
    let Some((x0, y0, x1, y1)) = t.frame_rect(size) else { return };
    let outer = t.outer_rect(size).unwrap_or((x0, y0, x1, y1));
    let ink = Color32::from_gray(30);
    let thick = Stroke::new((t.line_mm * zoom).max(1.0), ink);
    let thin = Stroke::new((0.25 * zoom).max(0.6), ink);
    let rect = |a: (f32, f32), b: (f32, f32), s: Stroke| {
        let r = Rect::from_two_pos(to(a), to(b));
        painter.rect_stroke(r, 0.0, s, egui::StrokeKind::Middle);
    };
    let line = |a: (f32, f32), b: (f32, f32), s: Stroke| {
        painter.line_segment([to(a), to(b)], s);
    };
    // A turned view (Ansicht drehen) turns the frame's texts with it.
    let turn = {
        let d = to((1.0, 0.0)) - to((0.0, 0.0));
        if d.x.is_finite() && d.y.is_finite() && d.length_sq() > 0.0 { d.y.atan2(d.x) } else { 0.0 }
    };
    let text = |p: (f32, f32), s: &str, mm: f32, align: Align2| {
        let px = mm * zoom;
        if px >= 4.0 && !s.is_empty() {
            crate::richtext::text_turned(painter, to(p), align, s, FontId::proportional(px), ink, turn);
        }
    };
    // Outer line (thin) and inner line (frame line width); the frame thickness between them.
    let band = t.band_mm;
    if band > 0.05 {
        rect((outer.0, outer.1), (outer.2, outer.3), thin);
    }
    rect((x0, y0), (x1, y1), thick);

    // Grid reference fields in the frame band: dividers across the band; numbers across (left to
    // right), letters down (top to bottom), on all four sides.
    if t.zones && band > 0.5 {
        let (dx, cx) = frames::zone_marks(x0, x1, t.zone_mm);
        for x in dx {
            line((x, y1), (x, outer.3), thin);
            line((x, y0), (x, outer.1), thin);
        }
        for (i, x) in cx.iter().enumerate() {
            let n = (i + 1).to_string();
            text((*x, (y1 + outer.3) / 2.0), &n, t.text_mm, Align2::CENTER_CENTER);
            text((*x, (y0 + outer.1) / 2.0), &n, t.text_mm, Align2::CENTER_CENTER);
        }
        let (dy, cy) = frames::zone_marks(y0, y1, t.zone_mm);
        for y in dy {
            line((x0, y), (outer.0, y), thin);
            line((x1, y), (outer.2, y), thin);
        }
        for (i, y) in cy.iter().rev().enumerate() {
            let l = frames::zone_letter(i);
            text(((x0 + outer.0) / 2.0, *y), &l, t.text_mm, Align2::CENTER_CENTER);
            text(((x1 + outer.2) / 2.0, *y), &l, t.text_mm, Align2::CENTER_CENTER);
        }
    }
    let (w, h) = size;
    // Centring marks: from the paper edge to just inside the frame, in the middle of each side.
    if t.center_marks {
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let mark = Stroke::new((0.7 * zoom).max(1.0), ink);
        line((mx, h), (mx, y1 - 5.0), mark);
        line((mx, 0.0), (mx, y0 + 5.0), mark);
        line((0.0, my), (x0 + 5.0, my), mark);
        line((w, my), (x1 - 5.0, my), mark);
    }
    // Fold marks (DIN 824): dotted, 8 mm in from the paper edges, so they read as marks and not
    // as lines of the drawing.
    let (fx, fy) = frames::fold_lines(t.fold, w, h);
    let dot = (0.25 * zoom).max(0.9);
    let dots = |a: (f32, f32), b: (f32, f32)| {
        let n = 8;
        for i in 0..=n {
            let k = i as f32 / n as f32;
            painter.circle_filled(to((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)), dot, ink);
        }
    };
    for x in fx {
        dots((x, h), (x, h - 8.0));
        dots((x, 0.0), (x, 8.0));
    }
    for y in fy {
        dots((0.0, y), (8.0, y));
        dots((w, y), (w - 8.0, y));
    }
    // Header and footer, only on frames without fields: in the margin if there is room, else
    // just inside the frame.
    if !t.zones {
        let room = t.text_mm * 1.8;
        let header = frames::fill(&t.header, props, info);
        let footer = frames::fill(&t.footer, props, info);
        let hy = if h - outer.3 >= room { (outer.3 + h) / 2.0 } else { y1 - room / 2.0 };
        let fy = if outer.1 >= room { outer.1 / 2.0 } else { y0 + room / 2.0 };
        text(((x0 + x1) / 2.0, hy), &header, t.text_mm, Align2::CENTER_CENTER);
        text(((x0 + x1) / 2.0, fy), &footer, t.text_mm, Align2::CENTER_CENTER);
    }
    // Title block.
    let cells = frames::title_cells(t, (x0, y0, x1, y1));
    let mut title_left = x1;
    if !cells.is_empty() {
        let x_min = cells.iter().map(|c| c.rect.0).fold(f32::INFINITY, f32::min);
        let y_max = cells.iter().map(|c| c.rect.3).fold(f32::NEG_INFINITY, f32::max);
        title_left = x_min;
        let r = Rect::from_two_pos(to((x_min, y0)), to((x1, y_max)));
        painter.rect_filled(r, 0.0, Color32::WHITE);
        for c in &cells {
            rect((c.rect.0, c.rect.1), (c.rect.2, c.rect.3), thin);
            let pad = 1.0;
            text((c.rect.0 + pad, c.rect.3 - pad), tr(lang, c.label), t.text_mm * 0.7, Align2::LEFT_TOP);
            let value = frames::field_value(c.key, props, info);
            text((c.rect.0 + pad, c.rect.1 + pad), &value, t.text_mm * 1.3, Align2::LEFT_BOTTOM);
        }
        rect((x_min, y0), (x1, y_max), thick);
    }
    // Legal notice.
    let notice = props.notice.trim();
    let px = t.notice_mm * zoom;
    if !notice.is_empty() && px >= 3.0 && t.notice != frames::NoticePos::None {
        let font = FontId::proportional(px);
        // Along the left edge: in the margin left of the frame if it is wide enough, else
        // just inside the frame.
        let left_room = outer.0;
        let along = (y1 - y0 - 4.0).max(10.0) * zoom;
        match t.notice {
            frames::NoticePos::LeftUp | frames::NoticePos::LeftDown => {
                let galley = painter.layout(notice.to_string(), font, ink, along);
                let thick_mm = galley.size().y / zoom.max(1e-6);
                let centre_x = if left_room * zoom >= thick_mm * zoom + 2.0 { left_room / 2.0 } else { x0 + 1.0 + thick_mm / 2.0 };
                if t.notice == frames::NoticePos::LeftUp {
                    let p = to((centre_x - thick_mm / 2.0, y0 + 2.0));
                    painter.add(egui::epaint::TextShape::new(p, galley, ink).with_angle(-std::f32::consts::FRAC_PI_2 + turn));
                } else {
                    let p = to((centre_x + thick_mm / 2.0, y1 - 2.0));
                    painter.add(egui::epaint::TextShape::new(p, galley, ink).with_angle(std::f32::consts::FRAC_PI_2 + turn));
                }
            }
            frames::NoticePos::BottomLeft => {
                let wrap = ((title_left - x0 - 4.0).max(10.0)) * zoom;
                let galley = painter.layout(notice.to_string(), font, ink, wrap);
                let p = to((x0 + 2.0, y0 + 2.0 + galley.size().y / zoom.max(1e-6)));
                painter.add(egui::epaint::TextShape::new(p, galley, ink).with_angle(turn));
            }
            frames::NoticePos::None => {}
        }
    }
}

/// A small picture of a frame on a page, for the frame manager.
pub(crate) fn frame_preview(ui: &mut Ui, t: &FrameTemplate, size: (f32, f32), props: &frames::DocProps, info: &PageInfo, lang: crate::Lang) {
    let w = ui.available_width().clamp(160.0, 270.0);
    let scale = (w / size.0).min(260.0 / size.1);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size.0 * scale, size.1 * scale), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::WHITE);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, Color32::from_gray(120)), egui::StrokeKind::Outside);
    let to = |p: (f32, f32)| pos2(rect.left() + p.0 * scale, rect.bottom() - p.1 * scale);
    paint_frame_on(&painter, t, size, props, info, scale, to, lang);
    ui.label(RichText::new(format!("{} × {} mm", crate::page::trim_num(size.0), crate::page::trim_num(size.1))).small().weak());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lang;

    #[test]
    fn add_switch_delete_move_rename() {
        let mut a = ShapeApp::new("x", Lang::De);
        assert_eq!(a.pages.len(), 1);
        a.page.scale = (1.0, 50.0);
        a.add_page();
        assert_eq!((a.pages.len(), a.current), (2, 1));
        assert_eq!(a.pages[1].name, "Seite-2");
        // The new page starts with the default, the first kept its scale.
        assert_eq!(a.page.scale, (1.0, 1.0));
        a.switch_page(0);
        assert_eq!(a.page.scale, (1.0, 50.0));
        a.add_page();
        assert_eq!(a.pages.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Seite-1", "Seite-3", "Seite-2"]);
        assert_eq!(a.page_info().sheet, "2/3");
        assert!(a.rename_page(1, "Übersicht"));
        assert!(!a.rename_page(1, "Seite-1"));
        assert!(!a.rename_page(1, "  "));
        a.move_page(1, 1);
        assert_eq!(a.current, 2);
        assert_eq!(a.pages[2].name, "Übersicht");
        a.delete_page(2);
        assert_eq!((a.pages.len(), a.current), (2, 1));
        a.delete_page(0);
        a.delete_page(0);
        assert_eq!(a.pages.len(), 1, "the last page stays");
        assert_eq!(a.page_info().sheet, "1/1");
    }

    #[test]
    fn shapes_belong_to_their_page() {
        let mut a = ShapeApp::new("x", Lang::De);
        a.add_shape(crate::shapes::Shape::from_drag(0, crate::shapes::Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.add_page();
        assert!(a.shapes.is_empty());
        a.switch_page(0);
        assert_eq!(a.shapes.len(), 1);
        a.undo();
        assert!(a.shapes.is_empty(), "the history went along with the page");
    }

    #[test]
    fn frame_per_page() {
        let mut a = ShapeApp::new("x", Lang::De);
        let [iso, _] = frames::frame_templates(false);
        a.use_frame(&iso);
        let head = frames::title_block(frames::TitleKind::Simple, false);
        assert!(head.is_some());
        if let Some(h) = head {
            a.add_shape(h, false);
        }
        a.add_page();
        assert!(a.active_frame().is_some(), "a new page takes the frame of the page before");
        assert_eq!(a.shapes.iter().filter(|s| s.dock.is_some()).count(), 1, "and its title block");
        a.clear_frame();
        assert!(a.active_frame().is_none());
        a.switch_page(0);
        assert!(a.active_frame().is_some());
    }
}
