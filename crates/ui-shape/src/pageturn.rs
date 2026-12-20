//! Seite drehen and Ansicht drehen (1.15.4).
//!
//! Seite drehen turns the page a quarter to the left or right: width and height swap, shapes,
//! guides, named views and the background turn along; frame and title block do not turn, they
//! dock again. Each time a small window asks whether texts turn along or stay level (the last
//! choice is preselected). One undo step.
//!
//! Ansicht drehen turns only the view on screen in quarter turns, per page, kept with the file;
//! print and export do not see it.

use egui::{Color32, RichText};

use crate::shapes::{self, Shape};
use crate::{ShapeApp, tr};

/// The open "Seite drehen" window: which way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TurnDlg {
    pub left: bool,
}

/// Turn a shape's texts back by `deg` (they stay level) or turn fixed ones along (`along`), the
/// members of groups included.
pub(crate) fn turn_texts(s: &mut Shape, deg: f64, along: bool) {
    if !s.text.trim().is_empty() {
        let mut b = s.text_block();
        let change = match (along, b.fixed) {
            // A fixed block keeps its angle to the page: turned along by hand.
            (true, true) => Some(deg),
            // A block turning with the shape: turned back.
            (false, false) => Some(-deg),
            _ => None,
        };
        if let Some(d) = change {
            b.angle = shapes::norm_angle(b.angle + d);
            s.tb = Some(b);
        }
    }
    for c in &mut s.children {
        turn_texts(c, deg, along);
    }
}

/// Turn shapes of a page of `size` a quarter (frames and docked shapes are left to dock again);
/// the ids of the shapes turned.
pub(crate) fn turn_shapes(list: &mut [Shape], size: (f32, f32), left: bool, texts_along: bool) -> Vec<u64> {
    let deg = if left { 90.0 } else { -90.0 };
    let shift = if left { (f64::from(size.1), 0.0) } else { (0.0, f64::from(size.0)) };
    let mut ids = Vec::new();
    for s in list.iter_mut().filter(|s| s.frame.is_none() && s.dock.is_none()) {
        s.turn_about(deg, (0.0, 0.0));
        s.shift(shift);
        turn_texts(s, deg, texts_along);
        ids.push(s.id);
    }
    ids
}

impl ShapeApp {
    /// The background sheet of the current page, if only this page lies on it (it turns along).
    fn own_sheet(&self) -> Option<usize> {
        let id = self.page.background.as_ref().map(|b| b.sheet).filter(|&id| id != 0)?;
        let j = self.pages.iter().position(|e| e.settings.bg_sheet == id)?;
        let shared =
            self.pages.iter().enumerate().any(|(k, e)| k != self.current && k != j && e.settings.background.as_ref().is_some_and(|b| b.sheet == id));
        (!shared && j != self.current).then_some(j)
    }

    /// The name of a background sheet the current page shares with other pages (it stays).
    fn shared_sheet(&self) -> Option<String> {
        let id = self.page.background.as_ref().map(|b| b.sheet).filter(|&id| id != 0)?;
        if self.own_sheet().is_some() {
            return None;
        }
        self.pages.iter().find(|e| e.settings.bg_sheet == id).map(|e| e.name.clone())
    }

    /// Turn the current page a quarter.
    pub(crate) fn turn_page(&mut self, left: bool, texts_along: bool) {
        let sheet = self.own_sheet();
        let snap = self.remember_pages();
        let size = self.page.size_mm();
        let ids = turn_shapes(&mut self.shapes, size, left, texts_along);
        self.page.turn_quarter(left);
        crate::frames::fit_layout(&mut self.shapes, self.page.size_mm());
        self.glue_moved(&ids);
        if let Some(j) = sheet
            && let Some(e) = self.pages.get_mut(j)
        {
            let size = e.settings.size_mm();
            turn_shapes(&mut e.shapes, size, left, texts_along);
            e.settings.turn_quarter(left);
            let size = e.settings.size_mm();
            crate::frames::fit_layout(&mut e.shapes, size);
        }
        self.sync_page();
        self.canvas.fit = Some(crate::canvas::Fit::WholePage);
        self.tsheet.fresh = true;
        self.files.dirty = true;
        self.pages_changed(snap);
    }

    /// Ansicht drehen: a quarter to the left (-1) or right (+1); 0 sets it back.
    pub(crate) fn turn_view(&mut self, by: i8) {
        let v = &mut self.canvas.view;
        v.turn = if by == 0 { 0 } else { (i16::from(v.turn) + i16::from(by)).rem_euclid(4) as u8 };
    }

    /// The "Seite drehen" window.
    pub(crate) fn turn_window(&mut self, ctx: &egui::Context) {
        let Some(d) = self.turn_dlg else { return };
        let lang = self.lang;
        let shared = self.shared_sheet();
        let mut along = self.turn_texts;
        let mut open = true;
        let (mut ok, mut cancel) = (false, false);
        egui::Window::new(tr(lang, if d.left { "page.rotate_left" } else { "page.rotate_right" }))
            .id(egui::Id::new("sp_turn_page"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.radio_value(&mut along, true, tr(lang, "turn.texts_along"));
                ui.radio_value(&mut along, false, tr(lang, "turn.texts_level"));
                ui.label(RichText::new(tr(lang, "turn.note")).small().color(Color32::GRAY));
                if let Some(n) = &shared {
                    ui.label(RichText::new(tr(lang, "turn.sheet_shared").replace("{}", n)).small().color(Color32::GRAY));
                }
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ok = ui.button(tr(lang, "dlg.ok")).clicked();
                    cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
                });
            });
        self.turn_texts = along;
        if ok {
            self.turn_dlg = None;
            self.turn_page(d.left, along);
        } else if cancel || !open {
            self.turn_dlg = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::Kind;

    #[test]
    fn shapes_turn_with_the_page_and_texts_can_stay_level() {
        let mut s = Shape::from_drag(1, Kind::Rect, (10.0, 20.0), (50.0, 30.0));
        s.text = "Pumpe".into();
        let mut list = vec![s];
        let size = (297.0, 210.0);
        turn_shapes(&mut list, size, true, false);
        // Centre (30, 25) → (210 − 25, 30).
        assert!((list[0].pin.0 - 185.0).abs() < 1e-9 && (list[0].pin.1 - 30.0).abs() < 1e-9, "{:?}", list[0].pin);
        assert!((list[0].angle - 90.0).abs() < 1e-9);
        assert!(list[0].text_frame().angle.abs() < 1e-9, "the text stays level");
        // Along: the text turns with the shape.
        let mut t = Shape::from_drag(2, Kind::Rect, (10.0, 20.0), (50.0, 30.0));
        t.text = "Ventil".into();
        let mut list = vec![t];
        turn_shapes(&mut list, size, false, true);
        assert!((list[0].text_frame().angle - 270.0).abs() < 1e-9 || (list[0].text_frame().angle + 90.0).abs() < 1e-9);
        assert!((list[0].pin.0 - 25.0).abs() < 1e-9 && (list[0].pin.1 - 267.0).abs() < 1e-9, "{:?}", list[0].pin);
    }
}
