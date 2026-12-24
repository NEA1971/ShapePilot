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
    c("file.save_template", "stamp"),
    c("file.close", "x"),
    c("file.export", "file-output"),
    c("file.export_visio", "file-output"),
    c("file.export_drawio", "file-output"),
    c("file.export_cad", "file-output"),
    c("file.page_setup", "file-cog"),
    c("file.print", "printer"),
    c("file.properties", "info"),
    c("file.versions", "file-clock"),
    c("file.protect", "lock"),
    c("file.exit", "log-out"),
    // Clipboard and editing
    c("edit.paste", "clipboard-paste"),
    c("edit.cut", "scissors"),
    c("edit.copy", "copy"),
    c("edit.duplicate", "copy-plus"),
    c("edit.series", "layout-grid"),
    c("edit.format_painter", "paintbrush"),
    c("edit.undo", "undo-2"),
    c("edit.redo", "redo-2"),
    c("edit.delete", "x"),
    c("edit.select_all", "square-dashed-mouse-pointer"),
    c("edit.select", "square-dashed-mouse-pointer"),
    c("edit.find", "search"),
    c("edit.replace", "replace"),
    c("tools.spell", "spell-check"),
    c("edit.layers", "layers"),
    c("edit.text", "type"),
    c("edit.paste_here", "clipboard-paste"),
    // Tools
    c("tool.pointer", "mouse-pointer-2"),
    c("tool.connector", "sp-connector"),
    c("tool.jump_connector", "sp-jump-connector"),
    c("tool.text", "type"),
    c("tool.connection_point", "crosshair"),
    c("tool.text_block", "text-cursor"),
    c("tool.stamp", "stamp"),
    c("tool.rotate", "rotate-3d"),
    // Drawing
    c("draw.rectangle", "square"),
    c("draw.ellipse", "circle"),
    c("draw.line", "slash"),
    c("draw.arc", "sp-arc"),
    c("draw.polyline", "sp-polyline"),
    c("draw.freeform", "pencil"),
    c("draw.pencil", "pencil-line"),
    c("cline.two_points", "sp-cline-2p"),
    c("cline.angle", "sp-cline-angle"),
    c("cline.horizontal", "sp-cline-h"),
    c("cline.vertical", "sp-cline-v"),
    c("cline.parallel", "sp-cline-par"),
    c("cad.parallel", "sp-cad-par"),
    c("cad.trim", "sp-cad-trim"),
    c("cad.extend", "sp-cad-extend"),
    c("cad.round", "sp-cad-round"),
    c("cad.bevel", "sp-cad-bevel"),
    c("dim.linear", "ruler-dimension-line"),
    c("dim.aligned", "sp-dim-aligned"),
    c("dim.angle", "sp-dim-angle"),
    c("dim.radius", "radius"),
    c("dim.diameter", "diameter"),
    c("dim.chain", "sp-dim-chain"),
    c("dim.baseline", "sp-dim-base"),
    c("dim.settings", "sliders-horizontal"),
    c("cline.bisector", "sp-cline-bis"),
    // Font and paragraph
    c("font.bold", "sp-bold"),
    c("font.italic", "italic"),
    c("font.underline", "underline"),
    c("font.grow", "chevrons-up"),
    c("font.shrink", "chevrons-down"),
    c("font.color", "baseline"),
    c("font.wrap", "text-wrap"),
    c("para.left", "text-align-start"),
    c("para.center", "text-align-center"),
    c("para.right", "text-align-end"),
    c("para.top", "align-vertical-justify-start"),
    c("para.middle", "align-vertical-justify-center"),
    c("para.bottom", "align-vertical-justify-end"),
    // Shape format
    c("format.fill", "paint-bucket"),
    c("format.line", "pen-line"),
    c("format.fill_color", "paint-bucket"),
    c("format.line_color", "pen-line"),
    c("format.shadow", "square-stack"),
    c("format.style", "palette"),
    c("format.text", "type"),
    c("format.corners", "square-round-corner"),
    c("format.style_define", "pencil-ruler"),
    c("format.behavior", "settings-2"),
    c("format.double_click", "mouse-pointer-click"),
    c("format.protection", "lock"),
    c("format.special", "sliders-horizontal"),
    c("shape.layer", "layers"),
    // Arrange
    c("shape.front", "bring-to-front"),
    c("shape.back", "send-to-back"),
    c("shape.align", "align-center-vertical"),
    c("shape.distribute", "align-horizontal-distribute-center"),
    c("shape.array", "layout-grid"),
    c("shape.group", "group"),
    c("shape.ungroup", "ungroup"),
    c("shape.forward", "chevrons-up"),
    c("shape.backward", "chevrons-down"),
    c("shape.rotate_right", "rotate-cw"),
    c("shape.rotate_left", "rotate-ccw"),
    c("shape.rotate_180", "refresh-cw"),
    c("shape.flip_h", "sp-flip"),
    c("shape.flip_v", "sp-flip-v"),
    c("shape.rotate_angle", "radius"),
    c("shape.close", "sp-polyline"),
    c("tool.edit_points", "spline-pointer"),
    c("shape.add_to_group", "group"),
    c("shape.open_group", "folder-open"),
    c("shape.close_group", "square"),
    c("shape.remove_from_group", "log-out"),
    // Align and distribute (in the menus under "Ausrichten" and "Verteilen")
    c("align.left", "text-align-start"),
    c("align.center", "text-align-center"),
    c("align.right", "text-align-end"),
    c("align.top", "align-vertical-justify-start"),
    c("align.middle", "align-vertical-justify-center"),
    c("align.bottom", "align-vertical-justify-end"),
    c("dist.across", "align-horizontal-distribute-center"),
    c("dist.up", "align-center-vertical"),
    // Shape operations
    c("ops.union", "squares-unite"),
    c("ops.combine", "combine"),
    c("ops.fragment", "puzzle"),
    c("ops.intersect", "squares-intersect"),
    c("ops.subtract", "squares-subtract"),
    c("ops.join", "merge"),
    c("ops.trim", "scissors"),
    c("ops.offset", "sp-offset"),
    c("shape.connect", "route"),
    // Insert
    c("insert.page", "copy-plus"),
    c("page.duplicate", "copy"),
    c("page.move_copy", "file-output"),
    c("page.prev", "chevron-up"),
    c("page.next", "chevron-down"),
    c("insert.picture", "image"),
    c("insert.logo", "stamp"),
    c("insert.viewport", "app-window"),
    c("insert.drawio", "file-input"),
    c("view.views", "scan-search"),
    c("insert.cad", "drafting-compass"),
    c("insert.crop", "crop"),
    c("insert.textbox", "text-cursor-input"),
    c("insert.field", "brackets"),
    c("insert.hyperlink", "link"),
    c("font.superscript", "sp-superscript"),
    c("font.subscript", "sp-subscript"),
    c("para.bullets", "list"),
    c("format.text_path", "sp-text-path"),
    // Page
    c("page.size", "file-text"),
    c("page.orientation", "rotate-ccw-square"),
    c("page.rotate_left", "rotate-ccw-square"),
    c("page.rotate_right", "rotate-cw-square"),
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
    c("data.refresh", "refresh-cw"),
    c("data.write_back", "database-arrow-up"),
    c("data.report", "file-chart-column"),
    // View
    c("view.rulers", "ruler"),
    c("view.grid", "grid-3x3"),
    c("view.guides", "separator-vertical"),
    c("view.clines", "sp-clines"),
    c("view.connection_points", "crosshair"),
    c("view.cad_tab", "drafting-compass"),
    c("view.cmdline", "square-terminal"),
    c("cmdline.focus", "text-cursor-input"),
    c("view.data_links", "link-2"),
    c("view.page_breaks", "scissors-line-dashed"),
    c("view.zoom_in", "zoom-in"),
    c("view.zoom_out", "zoom-out"),
    c("view.whole_page", "maximize"),
    c("view.page_width", "move-horizontal"),
    c("view.turn_left", "rotate-ccw"),
    c("view.turn_right", "rotate-cw"),
    c("view.turn_reset", "undo-2"),
    c("view.zoom_100", "scan"),
    c("view.preview", "eye"),
    c("window.stencils", "shapes"),
    c("window.doc_stencil", "book-open"),
    c("window.size_position", "move"),
    c("window.format", "paint-bucket"),
    c("window.props", "sliders-horizontal"),
    c("window.lines", "list"),
    c("window.float_home", "app-window"),
    c("window.shape_data", "table-2"),
    c("window.layers", "layers"),
    c("window.pan_zoom", "scan-search"),
    c("window.explorer", "folder-tree"),
    c("dock.left", "panel-left"),
    c("dock.right", "panel-right"),
    c("dock.top", "panel-top"),
    c("dock.bottom", "panel-bottom"),
    c("view.ribbon_full", "panel-bottom"),
    c("view.ribbon_simple", "rows-2"),
    c("view.classic_menu", "menu"),
    c("view.ribbon_collapse", "chevron-up"),
    // Tools
    c("tools.snap", "magnet"),
    c("tools.ruler_grid", "ruler"),
    // Snap & Glue switches (status bar and Tools tab)
    c("snap.enabled", "magnet"),
    c("glue.enabled", "paperclip"),
    c("snap.to_ruler", "ruler"),
    c("snap.to_grid", "grid-2x2-check"),
    c("snap.to_alignment_box", "square-dashed-mouse-pointer"),
    c("snap.to_extensions", "move-diagonal-2"),
    c("snap.to_geometry", "square"),
    c("snap.to_guides", "separator-vertical"),
    c("snap.to_clines", "sp-clines"),
    c("snap.to_intersections", "sp-intersect"),
    c("snap.to_handles", "move"),
    c("snap.to_vertices", "sp-polyline"),
    c("snap.to_connection_points", "crosshair"),
    c("glue.to_geometry", "square"),
    c("glue.to_guides", "separator-vertical"),
    c("glue.to_handles", "move"),
    c("glue.to_vertices", "sp-polyline"),
    c("glue.to_connection_points", "crosshair"),
    c("ext.tangent", "spline"),
    c("ext.endpoint", "slash"),
    c("ext.midpoint", "align-center-vertical"),
    c("ext.linear", "move-diagonal-2"),
    c("ext.alignment_box", "square-dashed-mouse-pointer"),
    c("ext.center_axes", "crosshair"),
    c("ext.horz_endpoint", "move-horizontal"),
    c("ext.vert_endpoint", "separator-vertical"),
    c("ext.ellipse_center", "circle"),
    c("ext.isometric", "drafting-compass"),
    c("draw.ortho", "corner-down-right"),
    c("draw.polar", "compass"),
    c("polar.5", "compass"),
    c("polar.15", "compass"),
    c("polar.30", "compass"),
    c("polar.45", "compass"),
    c("polar.90", "compass"),
    c("tools.language", "languages"),
    c("tools.open_cad", "drafting-compass"),
    c("tools.options", "settings"),
    // Help
    c("help.about", "circle-question-mark"),
    c("help.commands", "book-open"),
    c("help.formulas", "brackets"),
    c("help.manual", "file-text"),
    c("help.updates", "refresh-cw"),
];

/// Switches that are kept as on/off state (Snap & Glue, grid, ortho, polar, stencil window).
pub fn is_toggle(id: &str) -> bool {
    id.starts_with("snap.") || id.starts_with("glue.") || id.starts_with("ext.") || matches!(id, "view.grid" | "view.rulers" | "view.guides" | "view.clines" | "view.connection_points" | "view.data_links" | "view.cad_tab" | "view.cmdline" | "draw.ortho" | "draw.polar")
}

/// The commands that work in this version; the others are shown greyed out.
pub fn is_active(id: &str) -> bool {
    is_toggle(id)
        || id.starts_with("polar.")
        || id.starts_with("dock.")
        || id.starts_with("cline.")
        || id.starts_with("dim.")
        || id.starts_with("cad.")
        || id == "cmdline.focus"
        || id.starts_with("window.")
        || matches!(
            id,
            "file.exit"
                | "file.new"
                | "file.open"
                | "file.recent"
                | "file.save"
                | "file.save_as"
                | "file.save_template"
                | "file.close"
                | "file.export"
                | "file.export_visio"
                | "file.export_drawio"
                | "file.export_cad"
                | "file.print"
                | "help.about"
                | "help.commands"
                | "help.formulas"
                | "help.manual"
                | "help.updates"
                | "tools.language"
                | "tools.open_cad"
                | "view.ribbon_full"
                | "view.ribbon_simple"
                | "view.classic_menu"
                | "view.ribbon_collapse"
                | "view.zoom_in"
                | "view.zoom_out"
                | "view.zoom_100"
                | "view.whole_page"
                | "view.page_width"
                | "view.preview"
                | "file.page_setup"
                | "edit.undo"
                | "edit.copy"
                | "edit.cut"
                | "edit.paste"
                | "edit.duplicate"
                | "edit.series"
                | "edit.find"
                | "edit.replace"
                | "tools.spell"
                | "insert.textbox"
                | "insert.hyperlink"
                | "font.superscript"
                | "font.subscript"
                | "para.bullets"
                | "format.text_path"
                | "format.style"
                | "format.style_define"
                | "format.behavior"
                | "format.double_click"
                | "format.protection"
                | "format.special"
                | "edit.layers"
                | "shape.layer"
                | "data.define"
                | "data.export"
                | "data.import"
                | "data.report"
                | "data.link"
                | "data.refresh"
                | "data.write_back"
                | "data.window"
                | "insert.field"
                | "ops.union"
                | "ops.combine"
                | "ops.fragment"
                | "ops.intersect"
                | "ops.subtract"
                | "ops.join"
                | "ops.trim"
                | "ops.offset"
                | "shape.rotate_angle"
                | "tool.rotate"
                | "tool.stamp"
                | "draw.freeform"
                | "draw.pencil"
                | "draw.polyline"
                | "draw.arc"
                | "shape.group"
                | "shape.ungroup"
                | "shape.front"
                | "shape.back"
                | "shape.forward"
                | "shape.backward"
                | "shape.align"
                | "shape.distribute"
                | "shape.array"
                | "align.left"
                | "align.center"
                | "align.right"
                | "align.top"
                | "align.middle"
                | "align.bottom"
                | "dist.across"
                | "dist.up"
                | "edit.text"
                | "edit.paste_here"
                | "shape.close"
                | "shape.add_to_group"
                | "shape.open_group"
                | "shape.close_group"
                | "shape.remove_from_group"
                | "page.duplicate"
                | "page.move_copy"
                | "page.prev"
                | "page.next"
                | "font.wrap"
                | "page.background"
                | "tool.edit_points"
                | "font.color"
                | "format.fill_color"
                | "format.line_color"
                | "font.name"
                | "font.size"
                | "edit.select"
                | "para.left"
                | "para.center"
                | "para.right"
                | "para.top"
                | "para.middle"
                | "para.bottom"
                | "shape.flip_h"
                | "shape.flip_v"
                | "shape.rotate_left"
                | "shape.rotate_right"
                | "shape.rotate_180"
                | "format.fill"
                | "format.shadow"
                | "format.line"
                | "format.text"
                | "format.corners"
                | "edit.format_painter"
                | "edit.redo"
                | "edit.delete"
                | "edit.select_all"
                | "tool.pointer"
                | "tool.text"
                | "tool.connection_point"
                | "tool.connector"
                | "tool.jump_connector"
                | "shape.connect"
                | "tool.text_block"
                | "font.bold"
                | "font.italic"
                | "font.underline"
                | "font.grow"
                | "font.shrink"
                | "draw.rectangle"
                | "draw.ellipse"
                | "draw.line"
                | "tools.snap"
                | "file.properties"
                | "file.versions"
                | "file.protect"
                | "insert.page"
                | "insert.picture"
                | "insert.logo"
                | "insert.viewport"
                | "insert.drawio"
                | "insert.cad"
                | "view.views"
                | "insert.crop"
                | "page.frame"
                | "page.size"
                | "page.orientation"
                | "page.rotate_left"
                | "page.rotate_right"
                | "view.turn_left"
                | "view.turn_right"
                | "view.turn_reset"
                | "page.scale"
                | "page.units"
                | "tools.ruler_grid"
                | "tools.options"
        )
}

/// The switches that are on in a new installation (as in Visio: snap and glue on, snap to ruler,
/// grid, alignment box and connection points, glue to guides and connection points, the centre
/// axes and linear extensions, grid shown).
/// Switches added with version 0.4 or later: stored settings without a "seen" list (from 0.3.x)
/// did not know them, so they start with their default.
pub const TOGGLES_SINCE_0_4: &[&str] = &["view.rulers", "view.guides", "view.clines", "snap.to_guides", "snap.to_clines", "snap.to_intersections"];

/// All switches.
pub fn all_toggles() -> Vec<&'static str> {
    COMMANDS.iter().map(|c| c.id).filter(|id| is_toggle(id)).collect()
}

pub const TOGGLES_DEFAULT: &[&str] = &[
    "snap.enabled",
    "glue.enabled",
    "view.grid",
    "view.rulers",
    "view.guides",
    "view.clines",
    "view.connection_points",
    "view.data_links",
    "snap.to_ruler",
    "snap.to_grid",
    "snap.to_guides",
    "snap.to_clines",
    "snap.to_intersections",
    "snap.to_alignment_box",
    "snap.to_connection_points",
    "glue.to_guides",
    "glue.to_connection_points",
    "ext.center_axes",
    "ext.linear",
];

/// The switches in the status bar (right side), in order.
pub const STATUS_TOGGLES: &[&str] =
    &["snap.enabled", "glue.enabled", "view.grid", "snap.to_grid", "snap.to_intersections", "snap.to_extensions", "draw.ortho", "draw.polar"];

/// Switches that are offered but do nothing yet; the interface says so.
pub const NO_EFFECT: &[&str] = &[
    "snap.to_alignment_box",
    "snap.to_handles",
    "snap.to_extensions",
    "glue.to_geometry",
    "glue.to_handles",
    "glue.to_vertices",
    "ext.tangent",
    "ext.endpoint",
    "ext.midpoint",
    "ext.linear",
    "ext.alignment_box",
    "ext.center_axes",
    "ext.horz_endpoint",
    "ext.vert_endpoint",
    "ext.ellipse_center",
    "ext.isometric",
];

/// Options in the right-click menu of a status bar switch.
pub fn toggle_options(id: &str) -> &'static [&'static str] {
    match id {
        "snap.enabled" => &[
            "snap.to_ruler",
            "snap.to_grid",
            "snap.to_alignment_box",
            "snap.to_extensions",
            "snap.to_geometry",
            "snap.to_guides",
            "snap.to_clines",
            "snap.to_intersections",
            "snap.to_handles",
            "snap.to_vertices",
            "snap.to_connection_points",
        ],
        "glue.enabled" => &["glue.to_geometry", "glue.to_guides", "glue.to_handles", "glue.to_vertices", "glue.to_connection_points"],
        "snap.to_extensions" => &[
            "ext.tangent",
            "ext.endpoint",
            "ext.midpoint",
            "ext.linear",
            "ext.alignment_box",
            "ext.center_axes",
            "ext.horz_endpoint",
            "ext.vert_endpoint",
            "ext.ellipse_center",
            "ext.isometric",
        ],
        "draw.polar" => &["polar.5", "polar.15", "polar.30", "polar.45", "polar.90"],
        _ => &[],
    }
}

/// The settings dialog a status bar switch's menu offers.
pub fn toggle_settings(id: &str) -> &'static str {
    match id {
        "view.grid" | "snap.to_grid" => "tools.ruler_grid",
        _ => "tools.snap",
    }
}

/// The command with `id`, if there is one.
pub fn find(id: &str) -> Option<&'static Cmd> {
    COMMANDS.iter().find(|c| c.id == id)
}

/// The icon of command `id` (a plain square for an unknown id).
pub fn icon(id: &str) -> &'static str {
    find(id).map_or("square", |c| c.icon)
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
    /// Rows of icon-only buttons, stacked.
    IconRows(&'static [&'static [&'static str]]),
    /// A drop-down field with a label id and a shown value, and its width.
    Combo(&'static str, &'static str, f32),
    /// The language choice (a large button with a menu).
    Language,
    /// Rows of items (Schriftart: name, size, larger/smaller over the formatting buttons).
    Stack(&'static [&'static [Item]]),
}

impl Item {
    /// The command ids on this item (with the combos' label ids when `combos`).
    pub fn ids(&self, combos: bool, out: &mut Vec<&'static str>) {
        match self {
            Item::Large(id) => out.push(id),
            Item::Small(list) | Item::Icons(list) => out.extend_from_slice(list),
            Item::IconRows(rows) => rows.iter().for_each(|r| out.extend_from_slice(r)),
            Item::Combo(id, ..) => {
                if combos {
                    out.push(id);
                }
            }
            Item::Language => out.push("tools.language"),
            Item::Stack(rows) => rows.iter().flat_map(|r| r.iter()).for_each(|i| i.ids(combos, out)),
        }
    }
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

use Item::{Combo, IconRows, Icons, Language, Large, Small, Stack};

/// The ribbon tabs after Datei (File), which opens its own page. Format, Shape and Extras follow
/// the menus of Visio 2000; Start collects the most used commands.
pub const TABS: &[Tab] = &[
    Tab {
        title: "tab.start",
        groups: &[
            Group { title: "grp.clipboard", items: &[Large("edit.paste"), IconRows(&[&["edit.cut", "edit.copy", "edit.series"], &["edit.duplicate", "edit.format_painter"]])] },
            Group {
                title: "grp.tools",
                items: &[
                    Large("tool.pointer"),
                    Large("tool.connector"),
                    IconRows(&[&["tool.jump_connector", "tool.text", "tool.text_block"], &["tool.connection_point", "tool.stamp"]]),
                ],
            },
            Group {
                title: "grp.draw",
                items: &[IconRows(&[&["draw.rectangle", "draw.ellipse", "draw.line", "draw.arc"], &["draw.polyline", "draw.freeform", "draw.pencil"]])],
            },
            Group {
                title: "grp.clines",
                items: &[
                    IconRows(&[&["cline.two_points", "cline.angle", "cline.horizontal"], &["cline.vertical", "cline.parallel", "cline.bisector"]]),
                ],
            },
            Group {
                title: "grp.font",
                items: &[Stack(&[
                    &[Combo("font.name", "Arial", 120.0), Combo("font.size", "10 pt", 56.0), Icons(&["font.grow", "font.shrink"])],
                    &[Icons(&["font.bold", "font.italic", "font.underline", "font.superscript", "font.subscript", "font.color", "font.wrap"])],
                ])],
            },
            Group {
                title: "grp.paragraph",
                items: &[IconRows(&[&["para.left", "para.center", "para.right", "para.bullets"], &["para.top", "para.middle", "para.bottom", "format.text_path"]])],
            },
            Group { title: "grp.colors", items: &[Small(&["format.fill_color", "format.line_color"])] },
            Group { title: "grp.editing", items: &[Small(&["edit.find", "edit.replace", "edit.select"]), Small(&["tools.spell"])] },
        ],
    },
    Tab {
        title: "tab.insert",
        groups: &[
            Group { title: "grp.pages", items: &[Large("insert.page"), Small(&["page.duplicate", "page.move_copy", "insert.drawio"])] },
            Group { title: "grp.graphics", items: &[Large("insert.picture"), Large("insert.cad"), Small(&["insert.crop", "insert.logo", "insert.viewport"])] },
            Group { title: "grp.text", items: &[Large("insert.textbox"), Small(&["insert.field"])] },
            Group { title: "grp.links", items: &[Large("insert.hyperlink")] },
        ],
    },
    Tab {
        title: "tab.format",
        groups: &[
            Group { title: "grp.shape_format", items: &[Small(&["format.text", "format.line", "format.fill"]), Small(&["format.corners", "format.shadow"])] },
            Group { title: "grp.styles", items: &[Stack(&[&[Combo("style.line", "", 120.0)], &[Combo("style.fill", "", 120.0)], &[Combo("style.text", "", 120.0)]]), Small(&["format.style", "format.style_define"])] },
            Group {
                title: "grp.page_setup",
                items: &[Large("page.size"), Small(&["page.orientation", "page.rotate_left", "page.rotate_right"]), Small(&["page.scale", "page.units"])],
            },
            Group { title: "grp.background_frame", items: &[Small(&["page.background"])] },
        ],
    },
    Tab {
        title: "tab.shape",
        groups: &[
            Group { title: "grp.order", items: &[IconRows(&[&["shape.front", "shape.forward"], &["shape.back", "shape.backward"]])] },
            Group { title: "grp.group", items: &[IconRows(&[&["shape.group", "shape.ungroup", "shape.add_to_group"], &["shape.open_group", "shape.close_group", "shape.remove_from_group"]])] },
            Group { title: "grp.layers", items: &[Small(&["shape.layer", "edit.layers"])] },
            Group {
                title: "grp.behavior_protection",
                items: &[Small(&["format.behavior", "format.double_click"]), Small(&["format.protection", "format.special"])],
            },
            Group {
                title: "grp.rotate_flip",
                items: &[IconRows(&[
                    &["shape.rotate_right", "shape.rotate_left", "shape.rotate_180", "shape.rotate_angle"],
                    &["shape.flip_h", "shape.flip_v", "tool.rotate"],
                ])],
            },
            Group { title: "grp.align_distribute", items: &[Large("shape.align"), Large("shape.distribute"), Large("shape.array"), Large("page.layout")] },
            Group {
                title: "grp.operations",
                items: &[Large("tool.edit_points"), IconRows(&[
                    &["ops.union", "ops.combine", "ops.fragment"],
                    &["ops.intersect", "ops.subtract", "ops.join"],
                    &["ops.trim", "ops.offset", "shape.close"],
                ])],
            },
            Group { title: "grp.connect", items: &[Large("shape.connect")] },
        ],
    },
    Tab {
        title: "tab.data",
        groups: &[
            Group { title: "grp.shape_data", items: &[Large("data.define"), Large("data.window")] },
            Group { title: "grp.exchange", items: &[Large("data.import"), Large("data.export")] },
            Group { title: "grp.database", items: &[Large("data.link"), Large("data.refresh"), Large("data.write_back")] },
            Group { title: "grp.report", items: &[Large("data.report")] },
        ],
    },
    Tab {
        title: "tab.view",
        groups: &[
            Group {
                title: "grp.show",
                items: &[IconRows(&[&["view.rulers", "view.grid", "view.guides"], &["view.clines", "view.connection_points", "view.page_breaks", "view.data_links"]])],
            },
            Group {
                title: "grp.zoom",
                items: &[Large("view.zoom_100"), IconRows(&[&["view.zoom_in", "view.zoom_out"], &["view.whole_page", "view.page_width"]]), Small(&["view.turn_left", "view.turn_right", "view.turn_reset"]), Large("view.preview"), Large("view.views")],
            },
            Group {
                title: "grp.window",
                items: &[
                    Large("window.stencils"),
                    IconRows(&[
                        &["window.size_position", "window.props", "window.format", "window.shape_data"],
                        &["window.layers", "window.pan_zoom", "window.explorer", "window.lines"],
                        &["window.doc_stencil", "window.float_home"],
                    ]),
                ],
            },
            Group { title: "grp.dock", items: &[IconRows(&[&["dock.left", "dock.right"], &["dock.top", "dock.bottom"]])] },
            Group {
                title: "grp.display",
                items: &[Small(&["view.ribbon_full", "view.ribbon_simple", "view.classic_menu"]), Large("view.cad_tab"), Small(&["view.cmdline"])],
            },
        ],
    },
    Tab {
        title: "tab.tools",
        groups: &[
            Group {
                title: "grp.snap",
                items: &[
                    Large("tools.snap"),
                    IconRows(&[&["snap.enabled", "glue.enabled", "snap.to_grid", "snap.to_intersections"], &["snap.to_extensions", "draw.ortho", "draw.polar"]]),
                ],
            },
            Group { title: "grp.settings", items: &[Small(&["tools.ruler_grid", "tools.options"])] },
            Group { title: "grp.language", items: &[Language] },
            Group { title: "grp.interface", items: &[Large("tools.open_cad")] },
        ],
    },
    // Only shown when switched on (view.cad_tab); last, so the others keep their places.
    Tab {
        title: "tab.cad",
        groups: &[
            Group {
                title: "grp.dims",
                items: &[
                    Large("dim.linear"),
                    Small(&["dim.aligned", "dim.chain", "dim.baseline"]),
                    Small(&["dim.angle", "dim.radius", "dim.diameter"]),
                    Large("dim.settings"),
                ],
            },
            Group {
                title: "grp.clines",
                items: &[IconRows(&[&["cline.two_points", "cline.angle", "cline.horizontal"], &["cline.vertical", "cline.parallel", "cline.bisector"]])],
            },
            Group { title: "grp.cad_edit", items: &[Large("cad.trim"), Small(&["cad.extend", "cad.parallel"]), Small(&["cad.round", "cad.bevel"]), Small(&["ops.offset", "ops.trim", "ops.join"])] },
            Group {
                title: "grp.snap",
                items: &[IconRows(&[&["snap.enabled", "snap.to_vertices", "snap.to_geometry", "snap.to_intersections"], &["snap.to_grid", "snap.to_extensions", "draw.ortho", "draw.polar"]])],
            },
            Group { title: "grp.cmdline", items: &[Small(&["view.cmdline", "cmdline.focus"])] },
            Group { title: "grp.cad_files", items: &[Small(&["insert.cad", "file.export_cad"])] },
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
    Some("file.save_template"),
    Some("file.export"),
    Some("file.export_visio"),
    Some("file.export_drawio"),
    Some("file.export_cad"),
    Some("file.close"),
    None,
    Some("file.page_setup"),
    Some("view.preview"),
    Some("file.print"),
    Some("file.properties"),
    Some("file.versions"),
    Some("file.protect"),
    None,
    Some("tools.options"),
    Some("help.updates"),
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
    /// A submenu with a title id.
    Sub(&'static str, &'static [MenuEntry]),
}

use MenuEntry::{Cmd as M, Separator as S, Sub};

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
            M("file.save_template"),
            Sub("menu.export", &[M("file.export"), M("file.export_visio"), M("file.export_drawio"), M("file.export_cad")]),
            S,
            M("file.close"),
            S,
            M("file.page_setup"),
            M("view.preview"),
            M("file.print"),
            S,
            M("file.properties"),
            M("file.versions"),
            M("file.protect"),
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
            M("edit.duplicate"),
            M("edit.series"),
            M("edit.format_painter"),
            M("edit.text"),
            M("edit.delete"),
            S,
            M("edit.select_all"),
            Sub("edit.select", SELECT_MENU),
            M("edit.find"),
            M("edit.replace"),
            S,
            M("edit.layers"),
            M("shape.layer"),
        ],
    ),
    (
        "menu.view",
        &[
            M("view.rulers"),
            M("view.grid"),
            M("view.guides"),
            M("view.clines"),
            M("view.connection_points"),
            M("view.cad_tab"),
            M("view.cmdline"),
            M("cmdline.focus"),
            M("view.data_links"),
            M("view.page_breaks"),
            S,
            M("view.views"),
            S,
            M("view.zoom_100"),
            M("view.zoom_in"),
            M("view.zoom_out"),
            M("view.whole_page"),
            M("view.page_width"),
            Sub("menu.view_turn", &[M("view.turn_left"), M("view.turn_right"), M("view.turn_reset")]),
            M("view.preview"),
            S,
            M("window.size_position"),
            M("window.pan_zoom"),
            M("window.explorer"),
            M("window.shape_data"),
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
            M("page.duplicate"),
            M("page.move_copy"),
            M("insert.drawio"),
            S,
            M("insert.picture"),
            M("insert.logo"),
            M("insert.viewport"),
            M("insert.cad"),
            M("insert.crop"),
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
            M("format.corners"),
            M("format.shadow"),
            S,
            M("format.style"),
            M("format.style_define"),
            S,
            M("font.bold"),
            M("font.grow"),
            M("font.shrink"),
            M("font.italic"),
            M("font.underline"),
            M("font.superscript"),
            M("font.subscript"),
            M("font.color"),
            M("font.wrap"),
            S,
            M("para.left"),
            M("para.center"),
            M("para.right"),
            M("para.top"),
            M("para.middle"),
            M("para.bottom"),
            M("para.bullets"),
            S,
            M("format.text_path"),
        ],
    ),
    (
        "menu.tools",
        &[
            M("tools.spell"),
            S,
            Sub(
                "grp.tools",
                &[M("tool.pointer"), M("tool.text"), M("tool.text_block"), M("tool.connector"), M("tool.jump_connector"), M("tool.connection_point"), M("tool.stamp"), M("tool.rotate")],
            ),
            Sub(
                "grp.draw",
                &[M("draw.pencil"), M("draw.freeform"), M("draw.line"), M("draw.arc"), M("draw.rectangle"), M("draw.ellipse"), M("draw.polyline")],
            ),
            Sub(
                "grp.clines",
                &[M("cline.two_points"), M("cline.angle"), M("cline.horizontal"), M("cline.vertical"), M("cline.parallel"), M("cline.bisector")],
            ),
            Sub("grp.cad_edit", &[M("cad.parallel"), M("cad.trim"), M("cad.extend"), M("cad.round"), M("cad.bevel")]),
            Sub(
                "grp.dims",
                &[M("dim.linear"), M("dim.aligned"), M("dim.angle"), M("dim.radius"), M("dim.diameter"), M("dim.chain"), M("dim.baseline"), S, M("dim.settings")],
            ),
            S,
            M("tools.snap"),
            M("snap.enabled"),
            M("glue.enabled"),
            M("snap.to_grid"),
            M("snap.to_intersections"),
            M("snap.to_extensions"),
            M("draw.ortho"),
            M("draw.polar"),
            S,
            M("tools.ruler_grid"),
            S,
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
            M("shape.add_to_group"),
            M("shape.open_group"),
            M("shape.close_group"),
            M("shape.remove_from_group"),
            S,
            M("shape.layer"),
            M("format.behavior"),
            M("format.double_click"),
            M("format.protection"),
            M("format.special"),
            S,
            Sub("grp.order", &[M("shape.front"), M("shape.back"), M("shape.forward"), M("shape.backward")]),
            Sub(
                "grp.rotate_flip",
                &[
                    M("shape.rotate_right"),
                    M("shape.rotate_left"),
                    M("shape.rotate_180"),
                    S,
                    M("shape.flip_h"),
                    M("shape.flip_v"),
                    S,
                    M("shape.rotate_angle"),
                ],
            ),
            Sub("shape.align", ALIGN_MENU),
            Sub("shape.distribute", DISTRIBUTE_MENU),
            M("shape.array"),
            S,
            M("shape.connect"),
            M("page.layout"),
            S,
            Sub(
                "grp.operations",
                &[M("ops.union"), M("ops.combine"), M("ops.fragment"), M("ops.intersect"), M("ops.subtract"), S, M("ops.join"), M("ops.trim"), M("ops.offset"), S, M("shape.close"), M("tool.edit_points")],
            ),
        ],
    ),
    (
        "menu.data",
        &[M("data.define"), M("data.window"), S, M("data.import"), M("data.export"), S, M("data.link"), M("data.refresh"), M("data.write_back"), S, M("data.report")],
    ),
    (
        "menu.page",
        &[
            M("page.size"),
            M("page.orientation"),
            M("page.rotate_left"),
            M("page.rotate_right"),
            M("page.scale"),
            M("page.units"),
            S,
            M("page.background"),
            M("page.frame"),
            M("page.layout"),
            S,
            M("page.prev"),
            M("page.next"),
        ],
    ),
    (
        "menu.window",
        &[
            M("window.stencils"),
            M("window.doc_stencil"),
            Sub("grp.dock", &[M("dock.left"), M("dock.right"), M("dock.top"), M("dock.bottom")]),
            S,
            M("window.size_position"),
            M("window.props"),
            M("window.format"),
            M("window.shape_data"),
            M("window.layers"),
            M("window.pan_zoom"),
            M("window.explorer"),
            M("window.lines"),
            S,
            M("window.float_home"),
        ],
    ),
    ("menu.help", &[M("help.manual"), M("help.commands"), M("help.formulas"), M("help.updates"), S, M("help.about")]),
];

/// Every command id in `entries`, including submenus.
pub fn menu_ids(entries: &[MenuEntry], out: &mut Vec<&'static str>) {
    for e in entries {
        match e {
            MenuEntry::Cmd(id) => out.push(*id),
            MenuEntry::Sub(_, sub) => menu_ids(sub, out),
            MenuEntry::Separator | MenuEntry::Language => {}
        }
    }
}

/// The entries of the "Ausrichten" menu (ribbon button, classic menu, context menu).
pub const ALIGN_MENU: &[MenuEntry] = &[M("align.left"), M("align.center"), M("align.right"), S, M("align.top"), M("align.middle"), M("align.bottom")];

/// The entries of the "Markieren" menu.
pub const SELECT_MENU: &[MenuEntry] = &[M("edit.select_all")];

/// The entries of the "Verteilen" menu.
pub const DISTRIBUTE_MENU: &[MenuEntry] = &[M("dist.across"), M("dist.up")];

/// The menu a command button opens instead of running a command.
pub fn submenu(id: &str) -> Option<&'static [MenuEntry]> {
    match id {
        "shape.align" => Some(ALIGN_MENU),
        "shape.distribute" => Some(DISTRIBUTE_MENU),
        "edit.select" => Some(SELECT_MENU),
        _ => None,
    }
}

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
                item.ids(false, &mut ids);
            }
        }
    }
    ids.extend(BACKSTAGE.iter().flatten().copied());
    for (_, entries) in MENUS {
        menu_ids(entries, &mut ids);
    }
    ids.extend_from_slice(STATUS_TOGGLES);
    for t in STATUS_TOGGLES {
        ids.extend_from_slice(toggle_options(t));
        ids.push(toggle_settings(t));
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
                    item.ids(false, &mut ribbon);
                }
            }
        }
        ribbon.extend(BACKSTAGE.iter().flatten().copied());
        // Reached by the Quick Access Toolbar and the help button instead.
        // The ribbon collapses with the small arrow in the header.
        let mut elsewhere =
            vec!["edit.undo", "edit.redo", "edit.delete", "edit.select_all", "help.commands", "help.formulas", "help.manual", "view.ribbon_collapse", "edit.text", "edit.paste_here"];
        // Reached through the menus of the "Ausrichten" and "Verteilen" buttons.
        for id in ["shape.align", "shape.distribute", "edit.select"] {
            menu_ids(submenu(id).unwrap_or(&[]), &mut elsewhere);
        }
        // Paging through the pages: their keys, the page tabs and the classic Page menu.
        elsewhere.extend_from_slice(&["page.prev", "page.next"]);
        // The frame: double-click on its band, Object Properties › Frame and the classic menu.
        elsewhere.push("page.frame");
        // Reached through the status bar switches' menus.
        for t in STATUS_TOGGLES {
            elsewhere.extend_from_slice(toggle_options(t));
        }
        for c in COMMANDS {
            assert!(ribbon.contains(&c.id) || elsewhere.contains(&c.id), "{} has no place in the ribbon", c.id);
        }
    }
}

#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn every_command_is_in_the_classic_menu() {
        let mut ids = Vec::new();
        for (_, entries) in MENUS {
            menu_ids(entries, &mut ids);
        }
        // Reached through the status bar switches' menus and the Datei page in the classic menu too.
        // "Ausrichten" and "Verteilen" are submenus there.
        let mut elsewhere: Vec<&str> = vec!["tools.language", "view.ribbon_collapse", "edit.paste_here", "shape.align", "shape.distribute", "edit.select", "format.fill_color", "format.line_color"];
        for t in STATUS_TOGGLES {
            elsewhere.extend_from_slice(toggle_options(t));
        }
        let missing: Vec<&str> = COMMANDS.iter().map(|c| c.id).filter(|id| !ids.contains(id) && !elsewhere.contains(id)).collect();
        assert!(missing.is_empty(), "not in the classic menu: {missing:?}");
    }

}
