//! Boxes of an organisation chart and 19-inch cabinets in the interface (1.22.18): the window for
//! the values of one or several boxes, and what follows after each frame (boxes drawn from their
//! data, devices in their cabinet, texts that are a data field).

use egui::{RichText, Ui, vec2};

use crate::card::{TAG_CHARS, Values};
use crate::shapes::Shape;
use crate::style::{self, Rgb};
use crate::{ShapeApp, card, iface, label, plan, rack, solid, tr};

/// The window "Org-Box": the boxes it is for, their values at first and as changed.
#[derive(Clone)]
pub(crate) struct CardDlg {
    ids: Vec<u64>,
    was: Values,
    v: Values,
}

/// What is compared from frame to frame.
#[derive(Default)]
pub(crate) struct CardUi {
    pub dlg: Option<CardDlg>,
    /// The page the comparison is for (and whether it is a master); `None` after loading.
    pub page: Option<(usize, bool)>,
    racks: rack::Seen,
    labels: label::Seen,
    plans: plan::Seen,
    /// Interface numbers used between different systems.
    doubles: std::collections::BTreeSet<String>,
    /// The drawing's colour of safety related interfaces.
    pub safety: Option<Rgb>,
}

impl CardUi {
    /// Whether interface `s` has a number that is also used between other systems.
    pub fn is_double(&self, s: &Shape) -> bool {
        !self.doubles.is_empty() && s.iface == Some(iface::Iface::Line) && self.doubles.contains(s.text.trim())
    }
}

/// What differs between `was` and `now` goes into `to`.
fn take_over(to: &mut Values, was: &Values, now: &Values) {
    macro_rules! field {
        ($($f:ident),*) => { $(if was.$f != now.$f { to.$f = now.$f.clone(); })* };
    }
    field!(title, name, unit, frame, head);
    for ((t, w), n) in to.tags.iter_mut().zip(&was.tags).zip(&now.tags) {
        if w.on != n.on {
            t.on = n.on;
        }
        if w.text != n.text {
            t.text = n.text.clone();
        }
        if w.colour != n.colour {
            t.colour = n.colour;
        }
    }
}

/// A colour to choose: the palette, the last colours, or any as #RRGGBB.
pub(crate) fn colour_box(ui: &mut Ui, id: &str, c: &mut Rgb, recent: &[Rgb]) {
    let resp = crate::format::swatch(ui, vec2(46.0, 18.0), Some(Some(*c)), false).on_hover_text(style::to_hex(*c));
    egui::Popup::menu(&resp).id(ui.make_persistent_id(("sp_card_colour", id))).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        let mut row = |ui: &mut Ui, colours: &[Rgb]| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 3.0;
                for k in colours {
                    if crate::format::swatch(ui, vec2(18.0, 18.0), Some(Some(*k)), k == c).on_hover_text(style::to_hex(*k)).clicked() {
                        *c = *k;
                        ui.close();
                    }
                }
            });
        };
        for r in style::PALETTE.chunks(10) {
            row(ui, r);
        }
        if !recent.is_empty() {
            ui.separator();
            row(ui, recent);
        }
        ui.separator();
        let key = ui.id().with("hex");
        let mut hex = ui.data(|d| d.get_temp::<String>(key)).unwrap_or_else(|| style::to_hex(*c));
        if ui.add(egui::TextEdit::singleline(&mut hex).desired_width(90.0).char_limit(7)).changed()
            && let Some(n) = style::from_hex(&hex)
        {
            *c = n;
        }
        ui.data_mut(|d| d.insert_temp(key, hex));
    });
}

impl ShapeApp {
    /// The selected boxes of an organisation chart.
    pub(crate) fn sel_cards(&self) -> Vec<u64> {
        self.shapes.iter().filter(|s| s.card.is_some() && self.sel.contains(&s.id)).map(|s| s.id).collect()
    }

    /// Open the window for the selected boxes.
    pub(crate) fn open_card(&mut self) {
        let ids = self.sel_cards();
        let Some(s) = self.shapes.iter().find(|s| ids.first() == Some(&s.id)) else {
            self.set_status(self.t("card.none"));
            return;
        };
        let v = Values::read(s);
        self.cards.dlg = Some(CardDlg { ids, was: v.clone(), v });
    }

    pub(crate) fn card_window(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.cards.dlg.take() else { return };
        let lang = self.lang;
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let recent = self.fmt.recent.clone();
        let one = d.ids.len() == 1;
        egui::Window::new(tr(lang, "card.window")).id(egui::Id::new("sp_card")).default_pos(ctx.content_rect().center() - vec2(200.0, 200.0)).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
            if !one {
                ui.label(tr(lang, "card.many").replace("{n}", &d.ids.len().to_string()));
            }
            egui::Grid::new("sp_card_g").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                let text = |ui: &mut Ui, id: &str, t: &mut String| {
                    ui.label(tr(lang, id));
                    if one {
                        ui.add_sized([230.0, 20.0], egui::TextEdit::singleline(t).char_limit(200));
                    } else {
                        ui.label(RichText::new("–").weak());
                    }
                };
                text(ui, "card.title", &mut d.v.title);
                colour_box(ui, "head", &mut d.v.head, &recent);
                ui.end_row();
                text(ui, "card.name", &mut d.v.name);
                ui.end_row();
                text(ui, "card.unit", &mut d.v.unit);
                ui.end_row();
                ui.label(tr(lang, "card.frame"));
                ui.label("");
                colour_box(ui, "frame", &mut d.v.frame, &recent);
                ui.end_row();
                for (k, t) in d.v.tags.iter_mut().enumerate() {
                    ui.checkbox(&mut t.on, format!("Tag {}", k + 1));
                    ui.add_enabled_ui(t.on, |ui| ui.add_sized([60.0, 20.0], egui::TextEdit::singleline(&mut t.text).char_limit(TAG_CHARS)));
                    colour_box(ui, &format!("tag{k}"), &mut t.colour, &recent);
                    ui.end_row();
                }
            });
            ui.label(RichText::new(tr(lang, "card.hint")).small().weak());
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button(tr(lang, "dlg.ok")).clicked();
                cancel = ui.button(tr(lang, "dlg.cancel")).clicked();
            });
        });
        if ok {
            self.apply_card(&d);
        } else if open && !cancel {
            self.cards.dlg = Some(d);
        }
    }

    fn apply_card(&mut self, d: &CardDlg) {
        if d.v == d.was {
            return;
        }
        self.remember();
        for s in self.shapes.iter_mut().filter(|s| d.ids.contains(&s.id)) {
            let mut v = Values::read(s);
            take_over(&mut v, &d.was, &d.v);
            v.write(s);
        }
        let mut new = vec![(d.was.head, d.v.head), (d.was.frame, d.v.frame)];
        new.extend(d.was.tags.iter().zip(&d.v.tags).map(|(a, b)| (a.colour, b.colour)));
        for (a, b) in new {
            if a != b {
                self.add_recent(b);
            }
        }
    }

    /// The page's scale as a number: 100 for 1:100.
    pub(crate) fn page_scale(&self) -> f64 {
        let r = self.dim_env().ratio;
        if r > 0.0 { 1.0 / r } else { 1.0 }
    }

    /// One interface number for different systems: marked, and said once when it comes up.
    fn check_numbers(&mut self) {
        let current = self.current;
        let other = self.pages.iter().enumerate().filter(|(i, _)| *i != current).flat_map(|(_, p)| &p.shapes);
        let found = iface::doubles(self.shapes.iter().chain(other));
        let new = found.iter().find(|(n, _)| !self.cards.doubles.contains(*n)).map(|(n, pairs)| {
            let list: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} – {b}")).collect();
            self.t("iface.double").replace("{n}", n).replace("{p}", &list.join(", "))
        });
        self.cards.doubles = found.into_keys().collect();
        if let Some(t) = new {
            self.set_status(t);
        }
    }

    /// Below the values of a selected interface: the colour of safety related ones.
    pub(crate) fn safety_ui(&mut self, ui: &mut Ui) {
        if !self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.iface == Some(iface::Iface::Line)) {
            return;
        }
        ui.separator();
        let mut on = self.cards.safety.is_some();
        ui.horizontal(|ui| {
            if ui.checkbox(&mut on, self.t("iface.safety")).on_hover_text(self.t("iface.safety_tip")).changed() {
                self.cards.safety = on.then_some(iface::SAFETY_COLOUR);
            }
            if let Some(mut c) = self.cards.safety {
                colour_box(ui, "safety", &mut c, &self.fmt.recent.clone());
                self.cards.safety = Some(c);
            }
        });
        ui.label(RichText::new(self.t("iface.safety_all")).small().weak());
    }

    /// After each frame, before gluing: texts and their fields, boxes, devices in cabinets.
    pub(crate) fn drawn_frame(&mut self) {
        let here = (self.current, self.editing_master());
        if self.cards.page != Some(here) {
            // Another page: nothing to compare with, what is there stays.
            self.cards.page = Some(here);
            self.cards.racks = rack::seen(&self.shapes);
            self.cards.labels.clear();
            self.cards.plans = plan::seen(&self.shapes);
        }
        let editing = self.text_edit.as_ref().map(|t| t.0);
        label::follow(&mut self.shapes, &mut self.cards.labels, editing);
        card::tidy(&mut self.shapes);
        solid::tidy(&mut self.shapes);
        rack::follow(&mut self.shapes, &mut self.cards.racks);
        let scale = self.page_scale();
        plan::follow(&mut self.shapes, &mut self.cards.plans, scale);
        iface::follow(&mut self.shapes);
        let safety = self.cards.safety;
        iface::colour_safety(&mut self.shapes, safety);
        // Values from a table or a report change on other pages too.
        let current = self.current;
        for (i, p) in self.pages.iter_mut().enumerate() {
            let drawn = |s: &Shape| s.text_field.is_some() || s.card.is_some() || s.iface.is_some();
            if i != current && p.shapes.iter().any(drawn) {
                label::follow(&mut p.shapes, &mut label::Seen::new(), None);
                card::tidy(&mut p.shapes);
                iface::follow(&mut p.shapes);
                iface::colour_safety(&mut p.shapes, safety);
            }
        }
        self.check_numbers();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Card;

    fn frame(a: &mut ShapeApp) {
        a.drawn_frame();
    }

    #[test]
    fn colours_and_ticks_go_to_all_selected_boxes_texts_stay() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let org = crate::stencil::builtin(false)[7].clone();
        for (k, m) in org.masters.iter().take(2).enumerate() {
            a.place_master(m, (50.0 + 80.0 * k as f64, 50.0));
        }
        for (k, n) in ["Anna", "Bert"].iter().enumerate() {
            let mut v = Values::read(&a.shapes[k]);
            v.name = (*n).into();
            v.write(&mut a.shapes[k]);
        }
        frame(&mut a);
        a.sel = a.shapes.iter().map(|s| s.id).collect();
        a.open_card();
        let mut d = a.cards.dlg.take().expect("window");
        assert_eq!(d.ids.len(), 2);
        d.v.head = [200, 0, 0];
        d.v.tags[2].on = false;
        a.apply_card(&d);
        frame(&mut a);
        for (s, n) in a.shapes.iter().zip(["Anna", "Bert"]) {
            let v = Values::read(s);
            assert_eq!((v.name.as_str(), v.head, v.tags[2].on, v.tags[3].on), (n, [200, 0, 0], false, true));
            assert!(s.children.iter().any(|c| c.text == n) && s.children.len() == 7);
        }
        a.undo();
        frame(&mut a);
        assert_eq!(a.shapes[1].children.len(), 8, "one undo step");
        // Double click and F2 open the window, no text on the group.
        let id = a.shapes[0].id;
        a.start_text_edit(id);
        assert!(a.cards.dlg.is_some() && a.text_edit.is_none());
        assert!(a.shapes[0].card == Some(Card::TagsBelow) && !a.open_group(id, true), "its members are drawn");
    }

    #[test]
    fn a_device_dropped_into_a_cabinet_moves_with_it() {
        let mut a = ShapeApp::new("t", crate::Lang::De);
        let r = crate::stencil::builtin(false)[8].clone();
        a.place_master(&r.masters[0], (100.0, 100.0));
        frame(&mut a);
        a.place_master(&r.masters[2], (105.0, 101.0));
        frame(&mut a);
        let sits = |a: &ShapeApp| a.shapes[1].unit.as_ref().and_then(|u| u.sits);
        assert!(sits(&a).is_some() && (a.shapes[1].pin.0 - 100.0).abs() < 1e-9);
        let c = a.shapes[0].id;
        assert_eq!(crate::glue::followers(&a.shapes, &[c]), [a.shapes[1].id]);
        a.shapes[0].shift((30.0, 0.0));
        frame(&mut a);
        assert!((a.shapes[1].pin.0 - 130.0).abs() < 1e-9);
        // The designation is the text.
        a.shapes[1].text = "SW-01".into();
        frame(&mut a);
        assert_eq!(a.shapes[1].data[0].value, "SW-01");
    }
}
