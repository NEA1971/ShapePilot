//! Buttons for the ribbon, toolbars, menus and the Datei (File) page, drawn with icons from
//! [`crate::icons`].

use egui::{Color32, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::{Lang, commands, icons, tr};

/// ShapePilot's accent colour (the blue of the icon).
pub(crate) fn accent() -> Color32 {
    Color32::from_rgb(31, 78, 140)
}

const HOVER: Color32 = Color32::from_rgb(222, 234, 248);
const HOVER_LINE: Color32 = Color32::from_rgb(160, 190, 228);
const CHECKED: Color32 = Color32::from_rgb(200, 220, 244);
const DISABLED: Color32 = Color32::from_rgb(165, 165, 165);
const ICON: Color32 = Color32::from_rgb(45, 55, 72);

/// How a command button looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Icon over the label (ribbon).
    Large,
    /// Small icon and label in one line (ribbon).
    Small,
    /// Icon only, label in the tooltip (toolbars, formatting toggles).
    Icon,
    /// A menu line with icon, label and shortcut.
    Menu,
    /// A line on the Datei (File) page.
    Backstage,
}

/// The shortcut text for command `id` in `lang`.
fn shortcut(lang: Lang, id: &str) -> Option<String> {
    let s = commands::shortcut(id)?;
    Some(match lang {
        Lang::De => s.to_string(),
        Lang::En => s.replace("Strg", "Ctrl").replace("Umschalt", "Shift"),
    })
}

/// A button for command `id`. A command that is not `active` yet is drawn grey and says so in its
/// tooltip; it still reports clicks, so the caller can tell the user. `checked` draws it pressed.
pub(crate) fn cmd_button(ui: &mut Ui, lang: Lang, id: &str, look: Look, active: bool, checked: bool) -> Response {
    let label = tr(lang, id).to_string();
    let backstage = look == Look::Backstage;
    let fg = match (active, backstage) {
        (true, true) => Color32::WHITE,
        (false, true) => Color32::from_rgb(170, 190, 215),
        (true, false) => ui.visuals().text_color(),
        (false, false) => DISABLED,
    };
    let icon_color = match (active, backstage) {
        (_, true) => fg,
        (true, false) => ICON,
        (false, false) => DISABLED,
    };
    let painter = ui.painter().clone();
    let sc = shortcut(lang, id);
    let (galley, size) = match look {
        Look::Large => {
            let g = painter.layout(label.clone(), FontId::proportional(11.5), fg, 78.0);
            let w = (g.size().x + 10.0).max(48.0);
            (Some(g), vec2(w, 70.0))
        }
        Look::Small => {
            let g = painter.layout_no_wrap(label.clone(), FontId::proportional(12.0), fg);
            let w = 26.0 + g.size().x + 6.0;
            (Some(g), vec2(w, 22.0))
        }
        Look::Icon => (None, vec2(24.0, 24.0)),
        Look::Menu => {
            let g = painter.layout_no_wrap(label.clone(), FontId::proportional(13.0), fg);
            let extra = sc.as_ref().map_or(0.0, |s| painter.layout_no_wrap(s.clone(), FontId::proportional(12.0), fg).size().x + 24.0);
            let w = (28.0 + g.size().x + 12.0 + extra).max(ui.available_width().min(260.0));
            (Some(g), vec2(w, 24.0))
        }
        Look::Backstage => {
            let g = painter.layout_no_wrap(label.clone(), FontId::proportional(14.0), fg);
            (Some(g), vec2(ui.available_width().max(120.0), 32.0))
        }
    };
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        if checked {
            painter.rect_filled(rect, 3.0, CHECKED);
        }
        if resp.hovered() {
            if backstage {
                painter.rect_filled(rect, 3.0, Color32::from_white_alpha(30));
            } else {
                painter.rect_filled(rect, 3.0, if active { HOVER } else { Color32::from_gray(238) });
                painter.rect_stroke(rect, 3.0, Stroke::new(1.0, if active { HOVER_LINE } else { Color32::from_gray(210) }), StrokeKind::Inside);
            }
        }
        let icon = commands::icon(id);
        match look {
            Look::Large => {
                icons::paint(&painter, icon, Rect::from_center_size(pos2(rect.center().x, rect.top() + 20.0), vec2(28.0, 28.0)), icon_color);
                if let Some(g) = galley {
                    let x = rect.center().x - g.size().x / 2.0;
                    painter.galley(pos2(x, rect.top() + 38.0), g, fg);
                }
            }
            Look::Icon => {
                icons::paint(&painter, icon, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), icon_color);
            }
            Look::Small | Look::Menu | Look::Backstage => {
                let side = if backstage { 18.0 } else { 16.0 };
                let icon_rect = Rect::from_center_size(pos2(rect.left() + 4.0 + side / 2.0, rect.center().y), vec2(side, side));
                icons::paint(&painter, icon, icon_rect, icon_color);
                if let Some(g) = galley {
                    let y = rect.center().y - g.size().y / 2.0;
                    painter.galley(pos2(icon_rect.right() + 6.0, y), g, fg);
                }
                if look == Look::Menu
                    && let Some(s) = &sc
                {
                    let g = painter.layout_no_wrap(s.clone(), FontId::proportional(12.0), DISABLED);
                    painter.galley(pos2(rect.right() - 6.0 - g.size().x, rect.center().y - g.size().y / 2.0), g, DISABLED);
                }
            }
        }
    }
    let mut tip = label;
    if let Some(s) = sc {
        tip = format!("{tip} ({s})");
    }
    if !active {
        tip = format!("{tip}\n{}", tr(lang, "status.soon"));
    }
    resp.on_hover_text(tip)
}

/// A small icon-only button that is not a command (ribbon collapse, back arrow).
pub(crate) fn icon_button(ui: &mut Ui, icon: &str, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let override_color = ui.visuals().override_text_color;
        if resp.hovered() {
            let fill = if override_color.is_some() { Color32::from_white_alpha(30) } else { HOVER };
            ui.painter().rect_filled(rect, 3.0, fill);
        }
        let color = override_color.unwrap_or(if enabled { ICON } else { DISABLED });
        icons::paint(ui.painter(), icon, Rect::from_center_size(rect.center(), vec2(16.0, 16.0)), color);
    }
    resp
}
