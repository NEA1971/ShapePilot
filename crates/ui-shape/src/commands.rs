//! Every command of the ShapePilot interface, with its icon, and where it appears: the ribbon
//! tabs and groups, the Datei (File) page, the classic menu bar and its toolbar. Ribbon, menu,
//! Quick Access Toolbar and command search all reach the same command ids.

/// A command: its id (also the id of its text in [`crate::i18n`]) and its icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cmd {
    pub id: &'static str,
    pub icon: &'static str,
}

const fn c(id: &'static str, icon: &'static str) -> Cmd {
    Cmd { id, icon }
}

/// All commands, in the order the command search lists them.
pub const COMMANDS: &[Cmd] = &[
    // File
    c("file.new", "file-plus"),
    c("file.open", "folder-open"),
    c("file.recent", "clock"),
    c("file.save", "save"),
    c("file.save_as", "save-all"),
    c("file.export", "file-output"),
    c("file.page_setup", "file-cog"),
    c("file.print", "printer"),
    c("file.properties", "info"),
    c("file.exit", "log-out"),
    // Clipboard and editing
    c("edit.paste", "clipboard-paste"),
    c("edit.cut", "scissors"),
    c("edit.copy", "copy"),
    c("edit.format_painter", "paintbrush"),
    c("edit.undo", "undo-2"),
    c("edit.redo", "redo-2"),
    c("edit.delete", "x"),
    c("edit.select_all", "square-dashed-mouse-pointer"),
    c("edit.select", "square-dashed-mouse-pointer"),
    c("edit.find", "search"),
    c("edit.layers", "layers"),
    // Tools
    c("tool.pointer", "mouse-pointer-2"),
    c("tool.connector", "sp-connector"),
    c("tool.text", "type"),
    c("tool.connection_point", "crosshair"),
    // Drawing
    c("draw.rectangle", "square"),
    c("draw.ellipse", "circle"),
    c("draw.line", "slash"),
    c("draw.arc", "sp-arc"),
    c("draw.polyline", "sp-polyline"),
    c("draw.freeform", "pencil"),
    // Font and paragraph
    c("font.bold", "sp-bold"),
    c("font.italic", "italic"),
    c("font.underline", "underline"),
    c("font.color", "baseline"),
    c("para.left", "text-align-start"),
    c("para.center", "text-align-center"),
    c("para.right", "text-align-end"),
    // Shape format
    c("format.fill", "paint-bucket"),
    c("format.line", "pen-line"),
    c("format.shadow", "square-stack"),
    c("format.style", "palette"),
    c("format.text", "type"),
    // Arrange
    c("shape.front", "bring-to-front"),
    c("shape.back", "send-to-back"),
    c("shape.align", "align-center-vertical"),
    c("shape.distribute", "align-horizontal-distribute-center"),
    c("shape.group", "group"),
    c("shape.ungroup", "ungroup"),
    c("shape.rotate", "rotate-cw"),
    c("shape.flip", "sp-flip"),
    c("shape.connect", "route"),
    // Insert
    c("insert.page", "copy-plus"),
    c("insert.background_page", "layers-2"),
    c("insert.picture", "image"),
    c("insert.cad", "drafting-compass"),
    c("insert.textbox", "text-cursor-input"),
    c("insert.field", "brackets"),
    c("insert.hyperlink", "link"),
    // Page
    c("page.size", "file-text"),
    c("page.orientation", "rotate-ccw-square"),
    c("page.scale", "scaling"),
    c("page.units", "ruler"),
    c("page.background", "wallpaper"),
    c("page.frame", "panel-bottom"),
    c("page.layout", "layout-grid"),
    // Data
    c("data.define", "list-plus"),
    c("data.window", "table-2"),
    c("data.import", "file-input"),
    c("data.export", "sheet"),
    c("data.link", "database"),
    c("data.report", "file-chart-column"),
    // View
    c("view.rulers", "ruler"),
    c("view.grid", "grid-3x3"),
    c("view.guides", "separator-vertical"),
    c("view.connection_points", "crosshair"),
    c("view.page_breaks", "scissors-line-dashed"),
    c("view.zoom_in", "zoom-in"),
    c("view.zoom_out", "zoom-out"),
    c("view.whole_page", "maximize"),
    c("view.page_width", "move-horizontal"),
    c("view.zoom_100", "scan"),
    c("window.stencils", "shapes"),
    c("window.size_position", "move"),
    c("window.shape_data", "table-2"),
    c("window.layers", "layers"),
    c("view.ribbon_full", "panel-bottom"),
    c("view.ribbon_simple", "rows-2"),
    c("view.classic_menu", "menu"),
    c("view.ribbon_collapse", "chevron-up"),
    // Tools
    c("tools.snap", "magnet"),
    c("tools.language", "languages"),
    c("tools.open_cad", "drafting-compass"),
    c("tools.options", "settings"),
    // Help
    c("help.about", "circle-question-mark"),
    c("help.commands", "book-open"),
];

/// The commands that work in this version; the others are shown greyed out.
pub fn is_active(id: &str) -> bool {
    matches!(
        id,
        "file.exit"
            | "help.about"
            | "tools.language"
            | "tools.open_cad"
            | "view.ribbon_full"
            | "view.ribbon_simple"
            | "view.classic_menu"
            | "view.ribbon_collapse"
    )
}

/// The command with `id`, if there is one.
pub fn find(id: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The icon of command `id` (a plain square for an unknown id).
pub fn icon(id: &str) -> &'static str {
    find(id).map_or("square", |c| c.icon)
}

/// Keyboard shortcut shown next to a command, where it has one.
pub fn shortcut(id: &str) -> Option<&'static str> {
    Some(match id {
        "file.new" => "Strg+N",
        "file.open" => "Strg+O",
        "file.save" => "Strg+S",
        "file.print" => "Strg+P",
        "edit.undo" => "Strg+Z",
        "edit.redo" => "Strg+Y",
        "edit.cut" => "Strg+X",
        "edit.copy" => "Strg+C",
        "edit.paste" => "Strg+V",
        "edit.select_all" => "Strg+A",
        "edit.find" => "Strg+F",
        "font.bold" => "Strg+Umschalt+F",
        "font.italic" => "Strg+Umschalt+K",
        "font.underline" => "Strg+Umschalt+U",
        "view.ribbon_collapse" => "Strg+F1",
        _ => return None,
    })
}

/// One entry of a ribbon group.
#[derive(Clone, Copy, Debug)]
pub enum Item {
    /// A large button: icon over its label.
    Large(&'static str),
    /// A column of up to three small buttons (icon and label).
    Small(&'static [&'static str]),
    /// A row of icon-only buttons (formatting toggles).
    Icons(&'static [&'static str]),
    /// A drop-down field with a label id and a shown value, and its width.
    Combo(&'static str, &'static str, f32),
    /// The language choice (a large button with a menu).
    Language,
}

/// A group of a ribbon tab, with its title id.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub title: &'static str,
    pub items: &'static [Item],
}

/// A ribbon tab, with its title id.
#[derive(Clone, Copy, Debug)]
pub struct Tab {
    pub title: &'static str,
    pub groups: &'static [Group],
}

use Item::{Combo, Icons, Language, Large, Small};

/// The ribbon tabs after Datei (File), which opens its own page.
pub const TABS: &[Tab] = &[
    Tab {
        title: "tab.start",
        groups: &[
            Group { title: "grp.clipboard", items: &[Large("edit.paste"), Small(&["edit.cut", "edit.copy", "edit.format_painter"])] },
            Group {
                title: "grp.tools",
                items: &[Large("tool.pointer"), Large("tool.connector"), Small(&["tool.text", "tool.connection_point"])],
            },
            Group {
                title: "grp.draw",
                items: &[Small(&["draw.rectangle", "draw.ellipse", "draw.line"]), Small(&["draw.arc", "draw.polyline", "draw.freeform"])],
            },
            Group {
                title: "grp.font",
                items: &[
                    Combo("font.name", "Arial", 110.0),
                    Combo("font.size", "10 pt", 56.0),
                    Icons(&["font.bold", "font.italic", "font.underline", "font.color"]),
                ],
            },
            Group { title: "grp.paragraph", items: &[Icons(&["para.left", "para.center", "para.right"])] },
            Group {
                title: "grp.shape_format",
                items: &[Small(&["format.fill", "format.line", "format.shadow"]), Large("format.style")],
            },
            Group {
                title: "grp.arrange",
                items: &[
                    Small(&["shape.front", "shape.back", "shape.align"]),
                    Small(&["shape.distribute", "shape.group", "shape.ungroup"]),
                    Small(&["shape.rotate", "shape.flip"]),
                ],
            },
            Group { title: "grp.editing", items: &[Small(&["edit.find", "edit.select", "edit.layers"])] },
        ],
    },
    Tab {
        title: "tab.insert",
        groups: &[
            Group { title: "grp.pages", items: &[Large("insert.page"), Small(&["insert.background_page"])] },
            Group { title: "grp.graphics", items: &[Large("insert.picture"), Large("insert.cad")] },
            Group { title: "grp.text", items: &[Large("insert.textbox"), Small(&["insert.field"])] },
            Group { title: "grp.links", items: &[Large("insert.hyperlink"), Small(&["shape.connect"])] },
        ],
    },
    Tab {
        title: "tab.page",
        groups: &[
            Group {
                title: "grp.page_setup",
                items: &[Large("page.size"), Small(&["page.orientation", "page.scale", "page.units"])],
            },
            Group { title: "grp.background", items: &[Large("page.background")] },
            Group { title: "grp.frame", items: &[Large("page.frame")] },
            Group { title: "grp.layout", items: &[Large("page.layout")] },
        ],
    },
    Tab {
        title: "tab.data",
        groups: &[
            Group { title: "grp.shape_data", items: &[Large("data.define"), Large("data.window")] },
            Group { title: "grp.exchange", items: &[Large("data.import"), Large("data.export")] },
            Group { title: "grp.database", items: &[Large("data.link"), Large("data.report")] },
        ],
    },
    Tab {
        title: "tab.view",
        groups: &[
            Group {
                title: "grp.show",
                items: &[Small(&["view.rulers", "view.grid", "view.guides"]), Small(&["view.connection_points", "view.page_breaks"])],
            },
            Group {
                title: "grp.zoom",
                items: &[Large("view.zoom_100"), Small(&["view.zoom_in", "view.zoom_out"]), Small(&["view.whole_page", "view.page_width"])],
            },
            Group {
                title: "grp.window",
                items: &[Large("window.stencils"), Small(&["window.size_position", "window.shape_data", "window.layers"])],
            },
            Group {
                title: "grp.display",
                items: &[Small(&["view.ribbon_full", "view.ribbon_simple", "view.classic_menu"]), Large("view.ribbon_collapse")],
            },
        ],
    },
    Tab {
        title: "tab.tools",
        groups: &[
            Group { title: "grp.snap", items: &[Large("tools.snap")] },
            Group { title: "grp.language", items: &[Language] },
            Group { title: "grp.interface", items: &[Large("tools.open_cad")] },
            Group { title: "grp.options", items: &[Large("tools.options")] },
        ],
    },
];

/// The entries of the Datei (File) page; `None` is a separator.
pub const BACKSTAGE: &[Option<&str>] = &[
    Some("file.new"),
    Some("file.open"),
    Some("file.recent"),
    None,
    Some("file.save"),
    Some("file.save_as"),
    Some("file.export"),
    None,
    Some("file.page_setup"),
    Some("file.print"),
    Some("file.properties"),
    None,
    Some("tools.options"),
    Some("help.about"),
    Some("file.exit"),
];

/// One entry of a classic menu.
#[derive(Clone, Copy, Debug)]
pub enum MenuEntry {
    Cmd(&'static str),
    Separator,
    /// The language submenu.
    Language,
}

use MenuEntry::{Cmd as M, Separator as S};

/// The classic menu bar (Visio 2000 style): `(title id, entries)`.
pub const MENUS: &[(&str, &[MenuEntry])] = &[
    (
        "menu.file",
        &[
            M("file.new"),
            M("file.open"),
            M("file.recent"),
            M("file.save"),
            M("file.save_as"),
            M("file.export"),
            S,
            M("file.page_setup"),
            M("file.print"),
            S,
            M("file.properties"),
            S,
            M("file.exit"),
        ],
    ),
    (
        "menu.edit",
        &[
            M("edit.undo"),
            M("edit.redo"),
            S,
            M("edit.cut"),
            M("edit.copy"),
            M("edit.paste"),
            M("edit.format_painter"),
            M("edit.delete"),
            S,
            M("edit.select_all"),
            M("edit.select"),
            M("edit.find"),
            S,
            M("edit.layers"),
        ],
    ),
    (
        "menu.view",
        &[
            M("view.rulers"),
            M("view.grid"),
            M("view.guides"),
            M("view.connection_points"),
            M("view.page_breaks"),
            S,
            M("view.zoom_100"),
            M("view.zoom_in"),
            M("view.zoom_out"),
            M("view.whole_page"),
            M("view.page_width"),
            S,
            M("view.ribbon_full"),
            M("view.ribbon_simple"),
            M("view.classic_menu"),
        ],
    ),
    (
        "menu.insert",
        &[
            M("insert.page"),
            M("insert.background_page"),
            S,
            M("insert.picture"),
            M("insert.cad"),
            S,
            M("insert.textbox"),
            M("insert.field"),
            M("insert.hyperlink"),
        ],
    ),
    (
        "menu.format",
        &[
            M("format.text"),
            M("format.line"),
            M("format.fill"),
            M("format.shadow"),
            S,
            M("format.style"),
            S,
            M("font.bold"),
            M("font.italic"),
            M("font.underline"),
            M("font.color"),
            S,
            M("para.left"),
            M("para.center"),
            M("para.right"),
        ],
    ),
    (
        "menu.tools",
        &[
            M("tool.pointer"),
            M("tool.connector"),
            M("tool.text"),
            M("tool.connection_point"),
            S,
            M("draw.rectangle"),
            M("draw.ellipse"),
            M("draw.line"),
            M("draw.arc"),
            M("draw.polyline"),
            M("draw.freeform"),
            S,
            M("tools.snap"),
            MenuEntry::Language,
            M("tools.open_cad"),
            S,
            M("tools.options"),
        ],
    ),
    (
        "menu.shape",
        &[
            M("shape.group"),
            M("shape.ungroup"),
            S,
            M("shape.front"),
            M("shape.back"),
            S,
            M("shape.align"),
            M("shape.distribute"),
            S,
            M("shape.rotate"),
            M("shape.flip"),
            S,
            M("shape.connect"),
        ],
    ),
    (
        "menu.data",
        &[M("data.define"), M("data.window"), S, M("data.import"), M("data.export"), S, M("data.link"), M("data.report")],
    ),
    (
        "menu.page",
        &[M("page.size"), M("page.orientation"), M("page.scale"), M("page.units"), S, M("page.background"), M("page.frame"), M("page.layout")],
    ),
    ("menu.window", &[M("window.stencils"), M("window.size_position"), M("window.shape_data"), M("window.layers")]),
    ("menu.help", &[M("help.commands"), S, M("help.about")]),
];

/// The toolbar under the classic menu bar; `None` is a separator.
pub const CLASSIC_TOOLBAR: &[Option<&str>] = &[
    Some("file.new"),
    Some("file.open"),
    Some("file.save"),
    Some("file.print"),
    None,
    Some("edit.undo"),
    Some("edit.redo"),
    None,
    Some("tool.pointer"),
    Some("tool.connector"),
    Some("tool.text"),
    None,
    Some("draw.rectangle"),
    Some("draw.ellipse"),
    Some("draw.line"),
    None,
    Some("view.zoom_in"),
    Some("view.zoom_out"),
];

/// The Quick Access Toolbar's commands until the user changes them.
pub const QAT_DEFAULT: &[&str] = &["file.save", "edit.undo", "edit.redo"];

/// Commands offered in the Quick Access Toolbar's own menu.
pub const QAT_OFFER: &[&str] = &["file.new", "file.open", "file.save", "file.print", "edit.undo", "edit.redo", "view.zoom_in", "view.zoom_out"];

/// Every command id the ribbon, the Datei page, the classic menus and the toolbars use.
pub fn used_ids() -> Vec<&'static str> {
    let mut ids = Vec::new();
    for tab in TABS {
        for g in tab.groups {
            for item in g.items {
                match item {
                    Item::Large(id) => ids.push(*id),
                    Item::Small(list) | Item::Icons(list) => ids.extend_from_slice(list),
                    Item::Combo(..) => {}
                    Item::Language => ids.push("tools.language"),
                }
            }
        }
    }
    ids.extend(BACKSTAGE.iter().flatten().copied());
    for (_, entries) in MENUS {
        for e in *entries {
            if let MenuEntry::Cmd(id) = e {
                ids.push(*id);
            }
        }
    }
    ids.extend(CLASSIC_TOOLBAR.iter().flatten().copied());
    ids.extend_from_slice(QAT_DEFAULT);
    ids.extend_from_slice(QAT_OFFER);
    ids
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_used_id_is_a_command_with_an_icon() {
        for id in used_ids() {
            let cmd = find(id).unwrap_or_else(|| panic!("{id} is not in COMMANDS"));
            assert!(crate::icons::has(cmd.icon), "{id}: icon {} missing", cmd.icon);
        }
    }

    #[test]
    fn command_ids_are_unique() {
        for (i, c) in COMMANDS.iter().enumerate() {
            assert!(COMMANDS.iter().skip(i + 1).all(|d| d.id != c.id), "duplicate {}", c.id);
        }
    }

    #[test]
    fn every_command_reaches_the_ribbon_or_the_file_page() {
        // The classic menu has them all too; the ribbon (with the Datei page) must not lose any.
        let mut ribbon: Vec<&str> = Vec::new();
        for tab in TABS {
            for g in tab.groups {
                for item in g.items {
                    match item {
                        Item::Large(id) => ribbon.push(*id),
                        Item::Small(l) | Item::Icons(l) => ribbon.extend_from_slice(l),
                        Item::Language => ribbon.push("tools.language"),
                        Item::Combo(..) => {}
                    }
                }
            }
        }
        ribbon.extend(BACKSTAGE.iter().flatten().copied());
        // Reached by the Quick Access Toolbar and the help button instead.
        let elsewhere = ["edit.undo", "edit.redo", "edit.delete", "edit.select_all", "format.text", "help.commands"];
        for c in COMMANDS {
            assert!(ribbon.contains(&c.id) || elsewhere.contains(&c.id), "{} has no place in the ribbon", c.id);
        }
    }
}
