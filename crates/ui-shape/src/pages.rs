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
}

impl Default for PageEntry {
    fn default() -> Self {
        PageEntry { name: "Seite-1".into(), settings: PageSettings::default(), frame: None, view: None }
    }
}

/// A page tab action, done after drawing the tabs.
#[derive(Clone, Debug, PartialEq)]
enum TabAct {
    Switch(usize),
    Add,
    Delete(usize),
    StartRename(usize),
    Rename(usize, String),
    Move(usize, isize),
    Frames,
}

impl ShapeApp {
    /// Write the active page back into its entry.
    pub(crate) fn sync_page(&mut self) {
        let view = self.canvas.view;
        if let Some(e) = self.pages.get_mut(self.current) {
            e.settings = self.page.clone();
            e.view = Some(view);
        }
    }

    /// Make page `i` the active one.
    pub(crate) fn switch_page(&mut self, i: usize) {
        if i >= self.pages.len() || i == self.current {
            return;
        }
        self.sync_page();
        self.current = i;
        self.page = self.pages[i].settings.clone();
        match self.pages[i].view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
        self.canvas.drag = crate::canvas::Drag::None;
        self.end_cline_tool();
    }

    /// A page name not used yet: Seite-n.
    fn new_page_name(&self) -> String {
        let base = tr(self.lang, "page.prefix");
        (1..).map(|n| format!("{base}-{n}")).find(|n| !self.pages.iter().any(|p| &p.name == n)).unwrap_or_else(|| base.to_string())
    }

    /// Add a page after the active one: default page settings, the same frame.
    pub(crate) fn add_page(&mut self) {
        if self.pages.len() >= 999 {
            return;
        }
        self.sync_page();
        let mut settings = self.default_page.clone();
        settings.guides.clear();
        settings.crosses.clear();
        settings.clines.clear();
        let frame = self.pages.get(self.current).and_then(|p| p.frame.clone());
        let entry = PageEntry { name: self.new_page_name(), settings, frame, view: None };
        let at = (self.current + 1).min(self.pages.len());
        self.pages.insert(at, entry);
        // Make it active without writing the old page over it.
        self.current = at;
        self.page = self.pages[at].settings.clone();
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
        self.canvas.selected = None;
    }

    /// Delete page `i` (the last page stays).
    pub(crate) fn delete_page(&mut self, i: usize) {
        if self.pages.len() <= 1 || i >= self.pages.len() {
            return;
        }
        self.sync_page();
        self.pages.remove(i);
        let next = if self.current > i || self.current >= self.pages.len() { self.current.saturating_sub(1) } else { self.current };
        self.current = next.min(self.pages.len() - 1);
        self.page = self.pages[self.current].settings.clone();
        match self.pages[self.current].view {
            Some(v) => self.canvas.view = v,
            None => self.canvas.fit = Some(crate::canvas::Fit::WholePage),
        }
        self.canvas.selected = None;
    }

    /// Move page `i` by `by` places.
    pub(crate) fn move_page(&mut self, i: usize, by: isize) {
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
        let p = &self.page;
        let format = if p.format == crate::page::PaperFormat::Custom {
            let (w, h) = p.size_mm();
            format!("{} × {} mm", crate::page::trim_num(w), crate::page::trim_num(h))
        } else {
            p.format.name().to_string()
        };
        PageInfo {
            page: self.pages.get(self.current).map(|e| e.name.clone()).unwrap_or_default(),
            sheet: format!("{}/{}", self.current + 1, self.pages.len()),
            scale: p.scale_text(),
            format,
        }
    }

    /// The frame of the active page, if any.
    pub(crate) fn active_frame(&self) -> Option<&FrameTemplate> {
        let name = self.pages.get(self.current)?.frame.as_ref()?;
        self.frames.iter().find(|f| &f.name == name)
    }

    /// Page tabs at the bottom: click switches, double-click renames, right-click for more.
    pub(crate) fn page_tabs(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut acts: Vec<TabAct> = Vec::new();
        let names: Vec<String> = self.pages.iter().map(|p| p.name.clone()).collect();
        let current = self.current;
        let count = names.len();
        let renaming = self.renaming.clone();
        egui::Panel::bottom("sp_pages").exact_size(24.0).show(ui, |ui| {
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
                    let r = ui.selectable_label(i == current, name.as_str()).on_hover_text(tr(lang, "pages.tab_hint"));
                    if r.double_clicked() {
                        acts.push(TabAct::StartRename(i));
                    } else if r.clicked() {
                        acts.push(TabAct::Switch(i));
                    }
                    r.context_menu(|ui| {
                        if ui.button(tr(lang, "insert.page")).clicked() {
                            acts.push(TabAct::Switch(i));
                            acts.push(TabAct::Add);
                            ui.close();
                        }
                        if ui.button(tr(lang, "pages.rename")).clicked() {
                            acts.push(TabAct::StartRename(i));
                            ui.close();
                        }
                        if ui.add_enabled(count > 1, egui::Button::new(tr(lang, "pages.delete"))).clicked() {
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
                        if ui.button(tr(lang, "page.frame")).clicked() {
                            acts.push(TabAct::Switch(i));
                            acts.push(TabAct::Frames);
                            ui.close();
                        }
                    });
                }
                if crate::widgets::icon_button(ui, "plus", true).on_hover_text(tr(lang, "insert.page")).clicked() {
                    acts.push(TabAct::Add);
                }
            });
        });
        for a in acts {
            match a {
                TabAct::Switch(i) => self.switch_page(i),
                TabAct::Add => self.add_page(),
                TabAct::Delete(i) => self.delete_page(i),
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
                TabAct::Frames => self.open_frames(),
            }
        }
    }

    /// The frame of the active page, painted on the page.
    pub(crate) fn paint_frame(&self, painter: &egui::Painter, center: (f32, f32)) {
        let Some(t) = self.active_frame() else { return };
        let info = self.page_info();
        let v = self.canvas.view;
        let to = |p: (f32, f32)| {
            let s = v.to_screen(center, p);
            pos2(s.0, s.1)
        };
        paint_frame_on(painter, t, self.page.size_mm(), &self.doc, &info, v.zoom, to, self.lang);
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
    let ink = Color32::from_gray(30);
    let thick = Stroke::new((t.line_mm * zoom).max(1.0), ink);
    let thin = Stroke::new((0.25 * zoom).max(0.6), ink);
    let rect = |a: (f32, f32), b: (f32, f32), s: Stroke| {
        let r = Rect::from_two_pos(to(a), to(b));
        painter.rect_stroke(r, 0.0, s, egui::StrokeKind::Middle);
    };
    let line = |a: (f32, f32), b: (f32, f32), s: Stroke| painter.line_segment([to(a), to(b)], s);
    let text_px = t.text_mm * zoom;
    let text = |p: (f32, f32), s: &str, mm: f32, align: Align2| {
        let px = mm * zoom;
        if px >= 4.0 && !s.is_empty() {
            painter.text(to(p), align, s, FontId::proportional(px), ink);
        }
    };
    rect((x0, y0), (x1, y1), thick);

    // Grid reference fields: dividers from the frame line out through the label band; numbers
    // across (left to right), letters down (top to bottom), on all four sides.
    let band = t.band_mm.min(t.margin.iter().copied().fold(f32::INFINITY, f32::min));
    if t.zones && band > 0.5 {
        rect((x0 - band, y0 - band), (x1 + band, y1 + band), thin);
        let (dx, cx) = frames::zone_marks(x0, x1, t.zone_mm);
        for x in dx {
            line((x, y1), (x, y1 + band), thin);
            line((x, y0), (x, y0 - band), thin);
        }
        for (i, x) in cx.iter().enumerate() {
            let n = (i + 1).to_string();
            text((*x, y1 + band / 2.0), &n, t.text_mm, Align2::CENTER_CENTER);
            text((*x, y0 - band / 2.0), &n, t.text_mm, Align2::CENTER_CENTER);
        }
        let (dy, cy) = frames::zone_marks(y0, y1, t.zone_mm);
        for y in dy {
            line((x0, y), (x0 - band, y), thin);
            line((x1, y), (x1 + band, y), thin);
        }
        // Letters from the top.
        for (i, y) in cy.iter().rev().enumerate() {
            let l = frames::zone_letter(i);
            text((x0 - band / 2.0, *y), &l, t.text_mm, Align2::CENTER_CENTER);
            text((x1 + band / 2.0, *y), &l, t.text_mm, Align2::CENTER_CENTER);
        }
    }
    // Centring marks: from the paper edge to just inside the frame, in the middle of each side.
    if t.center_marks {
        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        let (w, h) = size;
        let mark = Stroke::new((0.7 * zoom).max(1.0), ink);
        line((mx, h), (mx, y1 - 5.0), mark);
        line((mx, 0.0), (mx, y0 + 5.0), mark);
        line((0.0, my), (x0 + 5.0, my), mark);
        line((w, my), (x1 - 5.0, my), mark);
    }
    // Header and footer, in the margins.
    let header = frames::fill(&t.header, props, info);
    let footer = frames::fill(&t.footer, props, info);
    text(((x0 + x1) / 2.0, (y1 + size.1) / 2.0), &header, t.text_mm, Align2::CENTER_CENTER);
    text(((x0 + x1) / 2.0, y0 / 2.0), &footer, t.text_mm, Align2::CENTER_CENTER);
    // Title block.
    let cells = frames::title_cells(t, (x0, y0, x1, y1));
    if !cells.is_empty() {
        let x_min = cells.iter().map(|c| c.rect.0).fold(f32::INFINITY, f32::min);
        let y_max = cells.iter().map(|c| c.rect.3).fold(f32::NEG_INFINITY, f32::max);
        // Paper behind it, then the outline thick, the cells thin.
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
    let _ = text_px;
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
    fn frame_per_page() {
        let mut a = ShapeApp::new("x", Lang::De);
        let t = FrameTemplate::presets().remove(0);
        a.use_frame(&t, false);
        assert_eq!(a.active_frame().map(|f| f.name.clone()), Some(t.name.clone()));
        a.add_page();
        assert!(a.active_frame().is_some(), "a new page takes the frame of the page before");
        a.clear_frame(false);
        assert!(a.active_frame().is_none());
        a.switch_page(0);
        assert!(a.active_frame().is_some());
        a.use_frame(&t, true);
        a.switch_page(1);
        assert!(a.active_frame().is_some());
    }
}
