//! The context menus of the drawing: for the selected shapes and for the page. Entries are
//! commands where one exists, so they show the same text and shortcut as in the menus.

use egui::Ui;

use crate::format::Target;
use crate::shapes::Kind;
use crate::widgets::{Look, cmd_button};
use crate::{ShapeApp, commands, tr};

impl ShapeApp {
    /// A command entry; returns whether it was chosen (the menu is closed then).
    fn menu_cmd(&self, ui: &mut Ui, id: &'static str, chosen: &mut Option<&'static str>) {
        if cmd_button(ui, self.lang, id, Look::Menu, commands::is_active(id), false).clicked() {
            *chosen = Some(id);
            ui.close();
        }
    }

    /// The menu for the selected shapes: only what fits them.
    pub(crate) fn object_menu(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let n = self.sel.len();
        let picked: Vec<(Kind, bool)> = self.shapes.iter().filter(|s| self.sel.contains(&s.id)).map(|s| (s.kind, s.is_open())).collect();
        let groups = picked.iter().filter(|(k, _)| *k == Kind::Group).count();
        let closable = picked.iter().any(|(k, open)| *open && matches!(k, Kind::Poly | Kind::Arc));
        let mut chosen: Option<&'static str> = None;
        for id in ["edit.cut", "edit.copy", "edit.paste", "edit.duplicate", "edit.series", "edit.delete"] {
            self.menu_cmd(ui, id, &mut chosen);
        }
        ui.separator();
        let mut follow: Option<crate::rich::Hyperlink> = None;
        if !self.sel_cards().is_empty() {
            self.menu_cmd(ui, "shape.card", &mut chosen);
        }
        if n == 1 {
            self.menu_cmd(ui, "edit.text", &mut chosen);
            if ui.button(tr(lang, "ctx.text_block")).clicked() {
                chosen = Some("tool.text_block");
                ui.close();
            }
            self.menu_cmd(ui, "format.text_path", &mut chosen);
        }
        // Format: how it looks. Object properties: what it is and how it behaves (the same
        // split as in the sidebar).
        ui.menu_button(tr(lang, "ctx.format_menu"), |ui| {
            self.menu_cmd(ui, "format.style", &mut chosen);
            ui.separator();
            ui.menu_button(tr(lang, "ctx.fill"), |ui| self.color_menu(ui, Target::Fill));
            ui.menu_button(tr(lang, "ctx.line"), |ui| self.color_menu(ui, Target::Line));
            ui.menu_button(tr(lang, "ctx.text"), |ui| self.color_menu(ui, Target::Text));
            self.menu_cmd(ui, "format.shadow", &mut chosen);
            ui.separator();
            self.menu_cmd(ui, "format.text", &mut chosen);
        });
        ui.menu_button(tr(lang, "ctx.props_menu"), |ui| {
            self.menu_cmd(ui, "data.window", &mut chosen);
            self.menu_cmd(ui, "data.define", &mut chosen);
            ui.separator();
            self.menu_cmd(ui, "shape.layer", &mut chosen);
            // Away from the master: the shape stays as it is, under the name it has now.
            if self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.master.is_some())
                && ui.button(tr(lang, "ctx.unlink_master")).on_hover_text(tr(lang, "ctx.unlink_master_tip")).clicked()
            {
                self.unlink_master();
                ui.close();
            }
            // A title block (docked shape) onto every page.
            if n == 1
                && self.pages.len() > 1
                && self.shapes.iter().any(|s| self.sel.contains(&s.id) && s.dock.is_some())
                && ui.button(tr(lang, "ctx.head_all_pages")).clicked()
            {
                self.head_on_all_pages();
                ui.close();
            }
            if n == 1 {
                // Hyperlinks: open one, or change them.
                let links = self.sel.first().map(|id| self.shape_links(*id)).unwrap_or_default();
                ui.menu_button(tr(lang, "hl.menu"), |ui| {
                    for l in &links {
                        if ui.button(format!("🔗 {}", l.label())).clicked() {
                            follow = Some(l.clone());
                            ui.close();
                        }
                    }
                    if !links.is_empty() {
                        ui.separator();
                    }
                    self.menu_cmd(ui, "insert.hyperlink", &mut chosen);
                });
            }
            self.db_menu(ui);
            self.spell_language_menu(ui);
            ui.separator();
            for c in ["format.behavior", "format.double_click", "format.protection", "format.special"] {
                self.menu_cmd(ui, c, &mut chosen);
            }
        });
        if closable && !self.only_links_selected() {
            self.menu_cmd(ui, "shape.close", &mut chosen);
        }
        // Connectors: how they run.
        if self.only_links_selected() {
            self.link_choices(ui, true);
            ui.separator();
        }
        let editable = n == 1 && self.selected_shape().is_some_and(|s| s.point_editable() || s.kind == Kind::Group);
        if editable {
            self.menu_cmd(ui, "tool.edit_points", &mut chosen);
        }
        if n == 1 || closable || editable {
            ui.separator();
        }
        ui.menu_button(tr(lang, "grp.rotate_flip"), |ui| {
            for id in ["shape.rotate_right", "shape.rotate_left", "shape.rotate_180", "shape.rotate_angle", "shape.flip_h", "shape.flip_v"] {
                self.menu_cmd(ui, id, &mut chosen);
            }
        });
        ui.menu_button(tr(lang, "grp.operations"), |ui| {
            for id in ["ops.union", "ops.combine", "ops.fragment", "ops.intersect", "ops.subtract", "ops.trim", "cad.trim", "cad.extend", "cad.parallel", "cad.round", "cad.bevel", "ops.join"] {
                self.menu_cmd(ui, id, &mut chosen);
            }
        });
        ui.menu_button(tr(lang, "grp.order"), |ui| {
            for id in ["shape.front", "shape.back", "shape.forward", "shape.backward"] {
                self.menu_cmd(ui, id, &mut chosen);
            }
        });
        if n >= 2 {
            ui.menu_button(tr(lang, "shape.align"), |ui| {
                for id in ["align.left", "align.center", "align.right", "align.top", "align.middle", "align.bottom"] {
                    self.menu_cmd(ui, id, &mut chosen);
                }
            });
        }
        if n >= 3 {
            ui.menu_button(tr(lang, "shape.distribute"), |ui| {
                for id in ["dist.across", "dist.up"] {
                    self.menu_cmd(ui, id, &mut chosen);
                }
            });
        }
        if n >= 1 {
            self.menu_cmd(ui, "shape.array", &mut chosen);
        }
        if n >= 2 || groups > 0 {
            ui.separator();
            if n >= 2 {
                self.menu_cmd(ui, "shape.group", &mut chosen);
            }
            if groups > 0 {
                self.menu_cmd(ui, "shape.ungroup", &mut chosen);
            }
            if groups == 1 && n >= 2 {
                self.menu_cmd(ui, "shape.add_to_group", &mut chosen);
            }
        }
        // Members of groups: open in place, close, take out.
        let members = self.open_members();
        let in_group = self.sel.iter().any(|x| members.contains(x));
        if (groups == 1 && n == 1) || !self.open_groups.is_empty() {
            ui.separator();
            if groups == 1 && n == 1 {
                self.menu_cmd(ui, "shape.open_group", &mut chosen);
            }
            if in_group {
                self.menu_cmd(ui, "shape.remove_from_group", &mut chosen);
            }
            if !self.open_groups.is_empty() {
                self.menu_cmd(ui, "shape.close_group", &mut chosen);
            }
        }
        ui.separator();
        if ui.button(tr(lang, "ctx.size_position")).clicked() {
            if !self.bars.shown(crate::sidebar::Content::SizePosition) {
                self.bars.toggle(crate::sidebar::Content::SizePosition);
            }
            ui.close();
        }
        if let Some(l) = follow {
            self.follow_link(&l);
        }
        if let Some(id) = chosen {
            self.run(id);
        }
    }

    /// The menu for the page (no shape under the pointer).
    pub(crate) fn page_menu(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let mut chosen: Option<&'static str> = None;
        for id in ["edit.paste_here", "edit.select_all"] {
            self.menu_cmd(ui, id, &mut chosen);
        }
        ui.separator();
        for id in ["file.page_setup", "tools.ruler_grid"] {
            self.menu_cmd(ui, id, &mut chosen);
        }
        ui.separator();
        for id in ["insert.page", "page.duplicate", "page.rotate_left", "page.rotate_right"] {
            self.menu_cmd(ui, id, &mut chosen);
        }
        ui.separator();
        ui.menu_button(tr(lang, "ctx.zoom"), |ui| {
            for id in ["view.whole_page", "view.page_width", "view.zoom_100", "view.zoom_in", "view.zoom_out"] {
                self.menu_cmd(ui, id, &mut chosen);
            }
        });
        ui.menu_button(tr(lang, "menu.view_turn"), |ui| {
            for id in ["view.turn_left", "view.turn_right", "view.turn_reset"] {
                self.menu_cmd(ui, id, &mut chosen);
            }
        });
        // Picture, PDF page or background sheet behind the page.
        ui.menu_button(tr(lang, "ctx.background"), |ui| self.background_menu(ui));
        if let Some(id) = chosen {
            self.run(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::shapes::{Kind, Shape};
    use crate::{Lang, ShapeApp};

    fn app() -> ShapeApp {
        let mut a = ShapeApp::new("t", Lang::De);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (0.0, 0.0), (10.0, 10.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Ellipse, (20.0, 5.0), (30.0, 20.0)), false);
        a.add_shape(Shape::from_drag(0, Kind::Rect, (50.0, 0.0), (54.0, 4.0)), false);
        a
    }

    #[test]
    fn align_and_distribute_commands() {
        let mut a = app();
        a.sel = a.shapes.iter().map(|s| s.id).collect();
        a.run("align.left");
        assert!(a.shapes.iter().all(|s| s.bounds().0.abs() < 1e-9), "all left edges on the first shape's");
        a.run("align.top");
        assert!(a.shapes.iter().all(|s| (s.bounds().3 - 10.0).abs() < 1e-9));
        a.undo();
        a.undo();
        a.run("dist.across");
        let b: Vec<(f64, f64, f64, f64)> = a.shapes.iter().map(|s| s.bounds()).collect();
        assert!(((b[1].0 - b[0].2) - (b[2].0 - b[1].2)).abs() < 1e-9, "equal gaps");
    }

    #[test]
    fn close_shape_and_add_to_group() {
        let mut a = app();
        a.add_shape(Shape::poly(0, &[(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)], false), false);
        a.add_shape(Shape::arc(0, (0.0, 0.0), (5.0, 5.0), (10.0, 0.0)), false);
        let (p, arc) = (a.shapes[3].id, a.shapes[4].id);
        a.sel = vec![p, arc];
        a.run("shape.close");
        assert!(a.shapes.iter().filter(|s| s.id == p || s.id == arc).all(|s| s.kind == Kind::Poly && s.closed && !s.is_open()));
        // A group and one more shape: the shape goes into the group.
        a.sel = vec![a.shapes[0].id, a.shapes[1].id];
        a.run("shape.group");
        let g = a.sel[0];
        let count = a.shapes.len();
        let other = a.shapes.iter().find(|s| s.id != g).map(|s| s.id).unwrap_or(0);
        a.sel = vec![g, other];
        a.run("shape.add_to_group");
        assert_eq!(a.shapes.len(), count - 1);
        assert_eq!(a.sel, vec![g]);
        assert_eq!(a.shapes.iter().find(|s| s.id == g).map(|s| s.members().len()), Some(3));
        a.undo();
        assert_eq!(a.shapes.len(), count);
    }

    #[test]
    fn wrap_and_paragraph_buttons_restyle_the_selection() {
        let mut a = app();
        let id = a.shapes[0].id;
        a.sel = vec![id];
        assert!(a.shapes[0].style.text.wrap, "wrapping is on by default");
        a.run("font.wrap");
        assert!(!a.shapes[0].style.text.wrap);
        a.run("font.wrap");
        assert!(a.shapes[0].style.text.wrap);
        a.run("para.right");
        a.run("para.bottom");
        assert_eq!(a.shapes[0].style.text.halign, crate::style::HAlign::Right);
        assert_eq!(a.shapes[0].style.text.valign, crate::style::VAlign::Bottom);
        assert_eq!(a.shapes[1].style.text.halign, crate::style::HAlign::Center, "only the selection");
        // Old files without the field keep wrapping.
        let t: crate::style::TextStyle = serde_json::from_str("{\"size_pt\": 12.0}").unwrap();
        assert!(t.wrap);
    }

    #[test]
    fn duplicate_page_copies_shapes() {
        let mut a = app();
        a.run("page.duplicate");
        assert_eq!((a.pages.len(), a.current), (2, 1));
        assert_eq!(a.pages[1].name, "Seite-1 (2)");
        assert_eq!(a.shapes.len(), 3);
        a.switch_page(0);
        a.run("page.duplicate");
        assert_eq!(a.pages[1].name, "Seite-1 (3)");
    }
}
