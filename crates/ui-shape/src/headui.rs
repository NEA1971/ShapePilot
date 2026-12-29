//! Choosing in the drawing what a field of a title block shows (1.22.11): the small arrow at the
//! field under the pointer, the window behind it, and fitting the texts of a head into their cells
//! wherever it is shown, printed or exported.

use egui::{Color32, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::head::{self, PAGE_VALUES, Show, Slot};
use crate::i18n::tr;
use crate::shapes::{Kind, Shape};
use crate::{Lang, ShapeApp, frames};

/// The field being chosen.
#[derive(Clone, Debug)]
pub(crate) struct HeadPick {
    /// The head on the active page and the way to the text in it.
    pub id: u64,
    pub path: Vec<usize>,
    /// Only this page's head changes.
    pub here: bool,
    /// Where the window opens.
    at: Pos2,
    lines: Vec<Show>,
    /// The page was remembered for undo.
    changed: bool,
}

/// Units per mm when the size of a text is measured.
const MEASURE: f32 = 8.0;

/// Shape `s` as it is shown: a title block with its texts fitted into their cells.
pub(crate) fn fitted(ctx: &egui::Context, fonts: &crate::fonts::FontStore, s: &mut Shape) {
    if s.kind != Kind::Group || (s.dock.is_none() && s.card.is_none() && s.unit.is_none() && s.fit.is_none()) {
        return;
    }
    let painter = egui::Painter::new(ctx.clone(), egui::LayerId::new(egui::Order::Background, egui::Id::new("sp_head_fit")), Rect::NOTHING);
    // Of a cabinet or device only its own text, the designation (its members are drawn to fit).
    let own = s.unit.is_some().then(|| (std::mem::replace(&mut s.kind, Kind::Rect), std::mem::take(&mut s.children)));
    head::fit_texts(s, &|t| {
        let g = crate::richtext::lay_out(&painter, fonts, &t.style.text, &t.text, &t.rich, MEASURE, f32::INFINITY).galley;
        (f64::from(g.rect.max.x.max(0.0) / MEASURE), f64::from(g.size().y / MEASURE))
    });
    if let Some((kind, children)) = own {
        (s.kind, s.children) = (kind, children);
    }
    // A head made smaller for its page.
    if let Some(f) = s.fit {
        head::shrink_texts(s, f.k);
    }
}

/// The name of what a line shows.
fn name_of(lang: Lang, s: &Show) -> String {
    match s {
        Show::Prop(k) => tr(lang, frames::PROP_FIELDS.iter().find(|p| p.0 == k).map_or("prop.title", |p| p.1)).to_string(),
        Show::Own(n) => n.clone(),
        Show::Page(k) => tr(lang, PAGE_VALUES.iter().find(|p| p.0 == k).map_or("fld.pagename", |p| p.1)).to_string(),
        Show::File => tr(lang, "fld.filename").to_string(),
        Show::Text(t) if t.is_empty() => tr(lang, "head.empty").to_string(),
        Show::Text(_) => tr(lang, "head.text").to_string(),
        Show::Mixed(t, _) => tr(lang, "head.mixed").replace("{}", t.trim()),
    }
}

impl ShapeApp {
    /// The field of a title block under `p` that can be chosen: head, way, its box on screen.
    fn head_field_at(&self, center: (f32, f32), p: Pos2) -> Option<(u64, Vec<usize>, Rect)> {
        let to = crate::connect::screen(self.canvas.view, center);
        for h in self.shapes.iter().rev().filter(|s| s.dock.is_some() && !s.lock.text && self.page.layers.visible(&s.layers)) {
            for (path, s) in head::slots(h) {
                let r = Rect::from_points(&s.corners().map(&to));
                if r.contains(p) {
                    return Some((h.id, path, r));
                }
            }
        }
        None
    }

    /// The arrow at the field under the pointer; a click opens the choice.
    pub(crate) fn head_arrow(&mut self, ui: &mut Ui, canvas: Rect, center: (f32, f32)) {
        let free = self.canvas.tool.is_none() && !self.viewing() && !self.protect && !self.editing_master() && self.text_edit.is_none();
        let Some(p) = ui.input(|i| i.pointer.hover_pos()).filter(|p| free && canvas.contains(*p)) else { return };
        // Not under a window or menu.
        if ui.ctx().layer_id_at(p).is_some_and(|l| l != ui.layer_id()) {
            return;
        }
        let Some((id, path, r)) = self.head_field_at(center, p) else { return };
        // Too small to aim at: zoom in first.
        if r.height() < 5.0 || r.width() < 12.0 {
            return;
        }
        let side = r.height().clamp(12.0, 18.0);
        let b = Rect::from_center_size(pos2(r.right() - side / 2.0, r.center().y), vec2(side, side));
        let resp = ui.interact(b, ui.id().with("sp_head_arrow"), Sense::click()).on_hover_text(tr(self.lang, "head.arrow"));
        // Not while a shape is dragged across.
        if ui.input(|i| i.pointer.primary_down()) && !resp.is_pointer_button_down_on() {
            return;
        }
        let painter = ui.painter_at(canvas);
        let accent = crate::widgets::accent();
        painter.rect_stroke(r, 0.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        painter.rect_filled(b, 2.0, if resp.hovered() { accent } else { Color32::from_gray(245) });
        painter.rect_stroke(b, 2.0, Stroke::new(1.0, accent), StrokeKind::Inside);
        let (c, k) = (b.center(), side * 0.22);
        let ink = if resp.hovered() { Color32::WHITE } else { accent };
        painter.add(egui::Shape::convex_polygon(vec![c + vec2(-k, -k * 0.55), c + vec2(k, -k * 0.55), c + vec2(0.0, k * 0.75)], ink, Stroke::NONE));
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if resp.clicked() {
            self.pick_head_field(id, path, b.left_bottom());
        }
    }

    /// Whether shape `id` is a cell of the revision table in an opened title block: a line of it is
    /// one version, so its cells are not edited one by one (1.22.13).
    pub(crate) fn revision_cell(&self, id: u64) -> bool {
        !self.editing_master()
            && self.open_groups.iter().any(|g| g.group.dock.is_some())
            && self.open_groups.iter().any(|g| g.members.contains(&id))
            && self.shapes.iter().any(|s| s.id == id && s.rich.has_fields() && head::revision_of(s).is_some())
    }

    /// Open the choice for the text at `path` of head `id`.
    pub(crate) fn pick_head_field(&mut self, id: u64, path: Vec<usize>, at: Pos2) {
        let Some(s) = self.shapes.iter().find(|s| s.id == id).and_then(|h| head::at(h, &path)) else { return };
        // The revision table shows what is ticked in the Versions window; a certain version chosen
        // for a row (only possible in 1.22.11) goes back to that.
        if let Some(rev) = head::revision_of(s) {
            if rev.version.is_some() {
                let mut pick = HeadPick { id, here: false, at, lines: Vec::new(), changed: false, path };
                self.change_head(&mut pick, &|h| head::choose_revision(h, rev.row, None));
            }
            self.open_versions();
            return;
        }
        self.head_pick = Some(HeadPick { id, here: false, at, lines: head::lines_of(s), changed: false, path });
    }

    /// Carry `change` out on the head of the pick, and unless only this page is meant on the same
    /// head of all other pages (same master, else same corner).
    fn change_head(&mut self, pick: &mut HeadPick, change: &dyn Fn(&mut Shape) -> bool) {
        let Some(h) = self.shapes.iter().find(|s| s.id == pick.id).cloned() else { return };
        if !std::mem::replace(&mut pick.changed, true) {
            self.remember();
            if !pick.here {
                let others: Vec<usize> = (0..self.pages.len()).filter(|i| *i != self.current).collect();
                for i in others {
                    self.remember_page(i);
                }
            }
        }
        if let Some(s) = self.shapes.iter_mut().find(|s| s.id == pick.id) {
            change(s);
        }
        if pick.here {
            return;
        }
        let current = self.current;
        for (i, e) in self.pages.iter_mut().enumerate().filter(|(i, _)| *i != current) {
            let _ = i;
            for s in e.shapes.iter_mut().filter(|s| s.dock.is_some() && s.children.len() == h.children.len()) {
                let same = if h.master.is_some() || s.master.is_some() { s.master == h.master } else { s.dock == h.dock };
                if same && head::at(s, &pick.path).is_some_and(head::choosable) {
                    change(s);
                }
            }
        }
        self.files.dirty = true;
    }

    /// The window with the choice.
    pub(crate) fn head_window(&mut self, ctx: &egui::Context) {
        let Some(mut pick) = self.head_pick.take() else { return };
        // Another page, or the head is gone.
        if self.viewing() || self.protect || self.shapes.iter().find(|s| s.id == pick.id).and_then(|h| head::at(h, &pick.path)).is_none() {
            return;
        }
        let lang = self.lang;
        let mut open = true;
        let mut lines = pick.lines.clone();
        let mut props = false;
        let own: Vec<String> = self.doc.own.iter().map(|p| p.name.clone()).collect();
        egui::Window::new(tr(lang, "head.window")).id(egui::Id::new("sp_head_pick")).open(&mut open).collapsible(false).resizable(false).default_pos(pick.at).show(ctx, |ui| {
            ui.set_min_width(270.0);
                let n = lines.len();
                let mut gone = None;
                for (k, l) in lines.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        choice(ui, lang, k, l, &own);
                        if let Show::Text(t) = l
                            && (!t.is_empty() || ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new(("sp_head_typed", k)))).unwrap_or(false))
                        {
                            ui.add(egui::TextEdit::singleline(t).id(egui::Id::new(("sp_head_text", k))).desired_width(170.0).char_limit(200));
                        }
                        if n > 1 && crate::widgets::icon_button(ui, "x", true).on_hover_text(tr(lang, "head.line_remove")).clicked() {
                            gone = Some(k);
                        }
                    });
                }
                if let Some(k) = gone {
                    lines.remove(k);
                }
                if n < 6 && ui.button(tr(lang, "head.line_add")).clicked() {
                    lines.push(Show::Prop("subtitle".into()));
                }
            ui.separator();
            ui.checkbox(&mut pick.here, tr(lang, "head.here")).on_hover_text(tr(lang, "head.here_tip"));
            props = ui.button(tr(lang, "file.properties")).on_hover_text(tr(lang, "head.props_tip")).clicked();
        });
        if lines != pick.lines {
            pick.lines.clone_from(&lines);
            let path = pick.path.clone();
            self.change_head(&mut pick, &|h| head::choose(h, &path, &lines));
        }
        if props {
            self.props_dlg = Some(self.doc.clone());
        }
        if open {
            self.head_pick = Some(pick);
        }
    }
}

/// The list of all that a line can show.
fn choice(ui: &mut Ui, lang: Lang, k: usize, l: &mut Show, own: &[String]) {
    let typed = egui::Id::new(("sp_head_typed", k));
    egui::ComboBox::from_id_salt(("sp_head_show", k)).width(210.0).height(420.0).selected_text(name_of(lang, l)).show_ui(ui, |ui| {
        if ui.selectable_label(matches!(l, Show::Text(t) if t.is_empty()), tr(lang, "head.empty")).clicked() {
            ui.ctx().data_mut(|d| d.remove::<bool>(typed));
            *l = Show::Text(String::new());
        }
        if ui.selectable_label(matches!(l, Show::Text(t) if !t.is_empty()), tr(lang, "head.text")).clicked() && !matches!(l, Show::Text(_)) {
            *l = Show::Text(String::new());
            ui.ctx().data_mut(|d| d.insert_temp(typed, true));
            ui.memory_mut(|m| m.request_focus(egui::Id::new(("sp_head_text", k))));
        }
        ui.separator();
        let mut pick = |ui: &mut Ui, s: Show, name: String| {
            if ui.selectable_label(*l == s, name).clicked() {
                ui.ctx().data_mut(|d| d.remove::<bool>(typed));
                *l = s;
            }
        };
        ui.label(RichText::new(tr(lang, "fld.cat_doc")).small().weak());
        for (key, id) in frames::PROP_FIELDS {
            pick(ui, Show::Prop((*key).into()), tr(lang, id).to_string());
        }
        pick(ui, Show::File, tr(lang, "fld.filename").to_string());
        if !own.is_empty() {
            ui.separator();
            ui.label(RichText::new(tr(lang, "prop.own")).small().weak());
            for n in own {
                pick(ui, Show::Own(n.clone()), n.clone());
            }
        }
        ui.separator();
        ui.label(RichText::new(tr(lang, "head.page")).small().weak());
        for (key, id) in PAGE_VALUES {
            pick(ui, Show::Page((*key).into()), tr(lang, id).to_string());
        }
    });
}

/// The A3 head with invented data in two halves, each field with its number, for the manual.
pub(crate) fn head_picture(lang: Lang) -> Vec<(Shape, Vec<(crate::shapes::P, u32)>)> {
    let en = lang == Lang::En;
    let t = |de: &str, e: &str| if en { e.to_string() } else { de.to_string() };
    let rev = |v: &str, d: &str, on: &str, n: &str| frames::Revision { version: v.into(), description: d.into(), date: on.into(), name: n.into() };
    let props = frames::DocProps {
        title: t("Übersichtsplan Leittechnik", "Control system overview"),
        project: t("Neubau Betriebshof", "New depot"),
        number: "4711-LT-001".into(),
        author: "A. Muster".into(),
        checker: "B. Beispiel".into(),
        approved: "C. Probe".into(),
        author_date: "2026-03-02".into(),
        checker_date: "2026-03-09".into(),
        approved_date: "2026-03-11".into(),
        organisation: t("Musterfirma", "Sample company"),
        classification: t("Intern", "Internal"),
        revisions: vec![
            rev("0.1", &t("Erster Entwurf", "First draft"), "2026-02-16", "A. Muster"),
            rev("0.2", &t("Kameras ergänzt", "Cameras added"), "2026-03-02", "A. Muster"),
            rev("1.0", &t("Freigabe", "Released"), "2026-03-11", "C. Probe"),
        ],
        english: en,
        ..Default::default()
    };
    let info = frames::PageInfo { page: t("Erdgeschoss", "Ground floor"), pageno: "2".into(), pages: "5".into(), file: "Plan-001.spdx".into(), ..Default::default() };
    let mut h = head::title_block_a3();
    let number = |s: &Shape| -> Option<u32> {
        if let Some(r) = head::revision_of(s) {
            return (r.key == "description" && r.row == 1).then_some(1);
        }
        if s.slot != Slot::Value {
            return None;
        }
        Some(match head::lines_of(s).first()? {
            Show::Prop(k) => match k.as_str() {
                "organisation" => 3,
                "author" => 4,
                "checker" => 5,
                "approved" => 6,
                "project" => 7,
                "number" => 8,
                "classification" => 10,
                _ => return None,
            },
            Show::File => 9,
            Show::Mixed(..) if s.pin.1 > h.pin.1 + 2.0 => 11,
            Show::Mixed(..) => 12,
            _ => return None,
        })
    };
    let mut marks: Vec<(crate::shapes::P, u32)> = h.members().iter().filter_map(|m| number(m).map(|n| ((m.pin.0 + m.w / 2.0 - 1.8, m.pin.1), n))).collect();
    if let Some(l) = h.members().iter().find(|m| m.logo) {
        marks.push(((l.pin.0 + l.w / 2.0 - 1.8, l.pin.1 + 3.0), 2));
    }
    // Room for the numbers in the narrow cells.
    let narrow: Vec<usize> = h.members().iter().enumerate().filter(|(_, m)| matches!(number(m), Some(4 | 5 | 6 | 11 | 12))).map(|(i, _)| i).collect();
    for i in narrow {
        if let Some(c) = h.children.get_mut(i) {
            c.style.text.halign = crate::style::HAlign::Left;
            c.w -= 2.0;
            c.pin.0 += 0.2;
        }
    }
    // The font of the manual.
    h.children.iter_mut().for_each(|c| c.style.text.font.clear());
    head::fill_plain(&mut h, &props, &info);
    head::logo_room(&mut h);
    let members = h.members();
    // Without the box behind all: each half gets its own cells.
    let cut = h.pin.0 - h.w / 2.0 + 124.0;
    [true, false]
        .into_iter()
        .map(|left| {
            let half: Vec<Shape> = members.iter().skip(1).filter(|m| (m.pin.0 < cut) == left).cloned().collect();
            let mut g = Shape::group(0, half);
            g.dock = Some(frames::Dock::BottomRight);
            (g, marks.iter().filter(|m| (m.0.0 < cut) == left).copied().collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revision_cells_are_not_edited_one_by_one() {
        let mut a = ShapeApp::new("x", Lang::De);
        let mut h = head::title_block_a3();
        h.id = a.new_id();
        let id = h.id;
        a.shapes.push(h);
        assert!(a.open_group(id, true));
        let cell = a.shapes.iter().find(|s| s.rich.has_fields() && head::revision_of(s).is_some()).map(|s| s.id).expect("cell");
        a.start_text_edit(cell);
        assert!(a.text_edit.is_none() && a.versions_win.is_some());
        let other = a.shapes.iter().find(|s| s.slot == head::Slot::Value && head::revision_of(s).is_none()).map(|s| s.id).expect("field");
        a.start_text_edit(other);
        assert!(a.text_edit.is_some());
    }

    #[test]
    fn a_choice_goes_to_all_pages_or_only_this() {
        let mut a = ShapeApp::new("x", Lang::De);
        let mut h = head::title_block_a3();
        h.id = a.new_id();
        a.shapes.push(h);
        a.add_page();
        assert_eq!(a.pages.len(), 2);
        let shows = |a: &ShapeApp, what: &Show| {
            let has = |v: &[Shape]| v.iter().filter(|s| s.dock.is_some()).any(|s| head::slots(s).iter().any(|(_, t)| head::lines_of(t) == [what.clone()]));
            (has(&a.shapes), a.pages.iter().enumerate().filter(|(i, _)| *i != a.current).all(|(_, e)| has(&e.shapes)))
        };
        let owner = Show::Prop("owner".into());
        let techref = Show::Prop("techref".into());
        let number = Show::Prop("number".into());
        assert_eq!(shows(&a, &number), (true, true), "the new page has the head too");
        let h = a.shapes.iter().find(|s| s.dock.is_some()).cloned().expect("head");
        let path = head::slots(&h).into_iter().find(|(_, t)| head::lines_of(t) == [number.clone()]).map(|x| x.0).expect("field");
        a.pick_head_field(h.id, path.clone(), pos2(0.0, 0.0));
        let mut p = a.head_pick.take().expect("open");
        a.change_head(&mut p, &|h| head::choose(h, &path, &[owner.clone()]));
        assert_eq!(shows(&a, &owner), (true, true));
        p.here = true;
        a.change_head(&mut p, &|h| head::choose(h, &path, &[techref.clone()]));
        assert_eq!(shows(&a, &techref), (true, false));
        a.undo();
        assert_eq!(shows(&a, &number).0, true, "one step back");
    }

    #[test]
    fn a_row_shows_the_version_chosen() {
        let mut a = ShapeApp::new("x", Lang::De);
        let mut h = head::title_block_a3();
        h.id = a.new_id();
        let id = h.id;
        let rev = |v: &str, n: &str| frames::Revision { version: v.into(), name: n.into(), ..Default::default() };
        a.doc.earlier = vec![frames::Earlier { revision: rev("0.1", "A"), shown: true }, frames::Earlier { revision: rev("1.0", "B"), shown: true }];
        a.revisions_frame();
        a.shapes.push(h);
        let row = |a: &mut ShapeApp, n: usize| -> Vec<String> {
            a.refresh_fields();
            let h = a.shapes.iter().find(|s| s.id == id).cloned().expect("head");
            head::slots(&h).iter().filter(|(_, s)| head::revision_of(s).is_some_and(|r| r.row == n)).map(|(_, s)| s.text.trim().to_string()).collect()
        };
        assert_eq!((row(&mut a, 1), row(&mut a, 2), row(&mut a, 3)), (vec![String::new(); 4], vec!["1.0".into(), String::new(), String::new(), "B".into()], vec!["0.1".into(), String::new(), String::new(), "A".into()]));
        for (v, want) in [(Some("0.1"), "A"), (Some(""), ""), (Some("9.9"), ""), (None, "")] {
            if let Some(h) = a.shapes.iter_mut().find(|s| s.id == id) {
                assert!(head::choose_revision(h, 1, v));
            }
            assert_eq!(row(&mut a, 1)[3], want, "{v:?}");
        }
        // The arrow there opens the versions; a version chosen in 1.22.11 goes back to the ticks.
        let h = a.shapes.iter_mut().find(|s| s.id == id).expect("head");
        head::choose_revision(h, 1, Some("0.1"));
        let path = head::slots(h).into_iter().find(|(_, s)| head::revision_of(s).is_some_and(|r| r.row == 1)).map(|x| x.0).expect("row");
        a.pick_head_field(id, path, pos2(0.0, 0.0));
        assert!(a.head_pick.is_none() && a.versions_win.is_some());
        assert_eq!(row(&mut a, 1)[3], "");
        // Own properties, by name in any case.
        a.doc.own = vec![frames::OwnProp { name: "Vertrag".into(), value: "V-7".into() }, frames::OwnProp { name: "title".into(), value: "x".into() }];
        a.doc.tidy_own();
        assert_eq!(a.doc.own[1].name, "title 2");
        assert_eq!(a.doc.field("vertrag"), "V-7");
    }

    #[test]
    fn the_picture_for_the_manual_has_all_numbers() {
        for lang in [Lang::De, Lang::En] {
            let mut n: Vec<u32> = head_picture(lang).iter().flat_map(|h| h.1.iter().map(|m| m.1)).collect();
            n.sort_unstable();
            assert_eq!(n, (1..=12).collect::<Vec<_>>());
        }
    }
}
