//! Interface texts in German and English. Every text has an id; [`tr`] returns it in the chosen
//! language. A missing id shows the id itself, so a gap is visible but never fatal.

/// Interface language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    /// Deutsch (default).
    #[default]
    De,
    /// English.
    En,
}

impl Lang {
    /// The short code stored in the settings (`de`, `en`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::De => "de",
            Lang::En => "en",
        }
    }

    /// The language for a stored code; anything unknown is German.
    pub fn from_code(code: &str) -> Lang {
        match code.trim() {
            "en" => Lang::En,
            _ => Lang::De,
        }
    }
}

/// `(id, German, English)`.
const TEXTS: &[(&str, &str, &str)] = &[
    ("tab.file", "Datei", "File"),
    ("tab.start", "Start", "Home"),
    ("tab.insert", "Einfügen", "Insert"),
    ("tab.page", "Seite", "Page"),
    ("tab.data", "Daten", "Data"),
    ("tab.view", "Ansicht", "View"),
    ("tab.tools", "Extras", "Tools"),
    ("grp.clipboard", "Zwischenablage", "Clipboard"),
    ("grp.tools", "Werkzeuge", "Tools"),
    ("grp.draw", "Zeichnen", "Draw"),
    ("grp.font", "Schriftart", "Font"),
    ("grp.paragraph", "Absatz", "Paragraph"),
    ("grp.shape_format", "Shape-Format", "Shape Format"),
    ("grp.arrange", "Anordnen", "Arrange"),
    ("grp.editing", "Bearbeiten", "Editing"),
    ("grp.pages", "Seiten", "Pages"),
    ("grp.graphics", "Grafik", "Graphics"),
    ("grp.text", "Text", "Text"),
    ("grp.links", "Verknüpfungen", "Links"),
    ("grp.page_setup", "Seite einrichten", "Page Setup"),
    ("grp.background", "Hintergrund", "Background"),
    ("grp.frame", "Rahmen", "Frame"),
    ("grp.layout", "Layout", "Layout"),
    ("grp.shape_data", "Shape-Daten", "Shape Data"),
    ("grp.exchange", "Import/Export", "Import/Export"),
    ("grp.database", "Datenbank", "Database"),
    ("grp.show", "Anzeigen", "Show"),
    ("grp.zoom", "Zoom", "Zoom"),
    ("grp.window", "Fenster", "Window"),
    ("grp.display", "Darstellung", "Display"),
    ("grp.snap", "Ausrichten", "Snap"),
    ("grp.language", "Sprache", "Language"),
    ("grp.interface", "Oberfläche", "Interface"),
    ("grp.options", "Optionen", "Options"),
    ("menu.file", "Datei", "File"),
    ("menu.edit", "Bearbeiten", "Edit"),
    ("menu.view", "Ansicht", "View"),
    ("menu.insert", "Einfügen", "Insert"),
    ("menu.format", "Format", "Format"),
    ("menu.tools", "Extras", "Tools"),
    ("menu.shape", "Shape", "Shape"),
    ("menu.data", "Daten", "Data"),
    ("menu.page", "Seite", "Page"),
    ("menu.window", "Fenster", "Window"),
    ("menu.help", "Hilfe", "Help"),
    ("file.new", "Neu", "New"),
    ("file.open", "Öffnen…", "Open…"),
    ("file.recent", "Zuletzt verwendet", "Recent"),
    ("file.save", "Speichern", "Save"),
    ("file.save_as", "Speichern unter…", "Save As…"),
    ("file.export", "Exportieren…", "Export…"),
    ("file.page_setup", "Seite einrichten…", "Page Setup…"),
    ("file.print", "Drucken…", "Print…"),
    ("file.properties", "Eigenschaften…", "Properties…"),
    ("file.exit", "Beenden", "Exit"),
    ("edit.paste", "Einfügen", "Paste"),
    ("edit.cut", "Ausschneiden", "Cut"),
    ("edit.copy", "Kopieren", "Copy"),
    ("edit.format_painter", "Format übertragen", "Format Painter"),
    ("edit.undo", "Rückgängig", "Undo"),
    ("edit.redo", "Wiederholen", "Redo"),
    ("edit.delete", "Löschen", "Delete"),
    ("edit.select_all", "Alles markieren", "Select All"),
    ("edit.select", "Markieren", "Select"),
    ("edit.find", "Suchen…", "Find…"),
    ("edit.layers", "Ebenen…", "Layers…"),
    ("tool.pointer", "Zeigertool", "Pointer Tool"),
    ("tool.connector", "Verbinder", "Connector"),
    ("tool.text", "Text", "Text"),
    ("tool.connection_point", "Verbindungspunkt", "Connection Point"),
    ("draw.rectangle", "Rechteck", "Rectangle"),
    ("draw.ellipse", "Ellipse", "Ellipse"),
    ("draw.line", "Linie", "Line"),
    ("draw.arc", "Bogen", "Arc"),
    ("draw.polyline", "Polylinie", "Polyline"),
    ("draw.freeform", "Freihand", "Freeform"),
    ("font.name", "Schriftart", "Font"),
    ("font.size", "Schriftgrad", "Font Size"),
    ("font.bold", "Fett", "Bold"),
    ("font.italic", "Kursiv", "Italic"),
    ("font.underline", "Unterstrichen", "Underline"),
    ("font.color", "Schriftfarbe", "Font Color"),
    ("para.left", "Linksbündig", "Align Left"),
    ("para.center", "Zentriert", "Center"),
    ("para.right", "Rechtsbündig", "Align Right"),
    ("format.fill", "Füllbereich…", "Fill…"),
    ("format.line", "Linie…", "Line…"),
    ("format.shadow", "Schatten…", "Shadow…"),
    ("format.style", "Formatvorlagen", "Styles"),
    ("format.text", "Text…", "Text…"),
    ("shape.front", "In den Vordergrund", "Bring to Front"),
    ("shape.back", "In den Hintergrund", "Send to Back"),
    ("shape.align", "Ausrichten", "Align"),
    ("shape.distribute", "Verteilen", "Distribute"),
    ("shape.group", "Gruppieren", "Group"),
    ("shape.ungroup", "Gruppierung aufheben", "Ungroup"),
    ("shape.connect", "Shapes verbinden", "Connect Shapes"),
    ("insert.page", "Neue Seite", "New Page"),
    ("insert.background_page", "Hintergrundseite", "Background Page"),
    ("insert.picture", "Bild…", "Picture…"),
    ("insert.cad", "CAD-Zeichnung…", "CAD Drawing…"),
    ("insert.textbox", "Textfeld", "Text Box"),
    ("insert.field", "Feld…", "Field…"),
    ("insert.hyperlink", "Hyperlink…", "Hyperlink…"),
    ("page.size", "Format", "Size"),
    ("page.orientation", "Ausrichtung", "Orientation"),
    ("page.scale", "Maßstab", "Scale"),
    ("page.units", "Einheiten", "Units"),
    ("page.background", "Hintergrund", "Background"),
    ("page.frame", "Rahmen und Schriftfeld", "Frame and Title Block"),
    ("page.layout", "Shapes anordnen", "Lay Out Shapes"),
    ("data.define", "Felder definieren", "Define Fields"),
    ("data.window", "Shape-Daten", "Shape Data"),
    ("data.import", "Importieren…", "Import…"),
    ("data.export", "Exportieren…", "Export…"),
    ("data.link", "Datenbank verknüpfen…", "Link Database…"),
    ("data.report", "Bericht…", "Report…"),
    ("view.rulers", "Lineale", "Rulers"),
    ("view.grid", "Raster", "Grid"),
    ("view.guides", "Führungslinien", "Guides"),
    ("view.connection_points", "Verbindungspunkte", "Connection Points"),
    ("view.page_breaks", "Seitenumbrüche", "Page Breaks"),
    ("view.zoom_in", "Vergrößern", "Zoom In"),
    ("view.zoom_out", "Verkleinern", "Zoom Out"),
    ("view.whole_page", "Ganze Seite", "Whole Page"),
    ("view.page_width", "Seitenbreite", "Page Width"),
    ("view.zoom_100", "100 %", "100 %"),
    ("window.stencils", "Schablonen", "Stencils"),
    ("window.size_position", "Größe und Position", "Size & Position"),
    ("window.shape_data", "Shape-Daten", "Shape Data"),
    ("window.layers", "Ebenen", "Layers"),
    ("view.ribbon_full", "Ribbon klassisch", "Classic Ribbon"),
    ("view.ribbon_simple", "Ribbon vereinfacht", "Simplified Ribbon"),
    ("view.classic_menu", "Klassisches Menü", "Classic Menu"),
    ("view.ribbon_collapse", "Ribbon einklappen", "Collapse Ribbon"),
    ("tools.snap", "Ausrichten und Kleben…", "Snap & Glue…"),
    ("tools.language", "Sprache", "Language"),
    ("tools.open_cad", "CAD-Oberfläche öffnen", "Open CAD Interface"),
    ("tools.options", "Optionen…", "Options…"),
    ("help.about", "Info über ShapePilot", "About ShapePilot"),
    ("help.commands", "Befehlsreferenz", "Command Reference"),
    ("help.button", "Hilfe", "Help"),
    ("search.hint", "Befehl suchen…", "Search commands…"),
    ("search.none", "Kein Befehl gefunden", "No command found"),
    ("qat.add", "Zur Schnellzugriffsleiste hinzufügen", "Add to Quick Access Toolbar"),
    ("qat.remove", "Aus der Schnellzugriffsleiste entfernen", "Remove from Quick Access Toolbar"),
    ("qat.customize", "Schnellzugriffsleiste anpassen", "Customize Quick Access Toolbar"),
    ("ribbon.expand", "Ribbon ausklappen", "Expand Ribbon"),
    ("backstage.back", "Zurück", "Back"),
    ("backstage.title", "Datei", "File"),
    ("backstage.recent_empty", "Zuletzt verwendete Zeichnungen erscheinen hier, sobald ShapePilot speichern und öffnen kann (ab Version 0.4).", "Recently used drawings appear here once ShapePilot can save and open (from version 0.4)."),
    ("stencils.title", "Schablonen", "Stencils"),
    ("stencils.empty", "Noch keine Schablonen geladen.\nShapes und Schablonen folgen in einer späteren Version.", "No stencils loaded yet.\nShapes and stencils follow in a later version."),
    ("page.1", "Seite-1", "Page-1"),
    ("status.ready", "Bereit", "Ready"),
    ("status.page", "Seite 1/1", "Page 1/1"),
    ("status.soon", "Diese Funktion folgt in einer späteren Version.", "This feature follows in a later version."),
    ("about.title", "Info über ShapePilot", "About ShapePilot"),
    ("about.tagline", "Zeichnen mit Shapes und CAD-Präzision.", "Drawing with shapes and CAD precision."),
    ("about.version", "Version", "Version"),
    ("about.based_on", "Basiert auf CADCraft vom ArtCraft Team und den CADCraft-Mitwirkenden.", "Based on CADCraft by the ArtCraft Team and the CADCraft contributors."),
    ("about.icons", "Symbole: Lucide (ISC-Lizenz).", "Icons: Lucide (ISC licence)."),
    ("about.license", "Lizenz: MIT oder Apache-2.0.", "License: MIT or Apache-2.0."),
    ("about.close", "Schließen", "Close"),
    ("tab.format", "Format", "Format"),
    ("tab.shape", "Shape", "Shape"),
    ("grp.quick_arrange", "Anordnen", "Arrange"),
    ("grp.styles", "Formatvorlagen", "Styles"),
    ("grp.behavior", "Verhalten", "Behavior"),
    ("grp.protection", "Schutz", "Protection"),
    ("grp.order", "Reihenfolge", "Order"),
    ("grp.group", "Gruppieren", "Group"),
    ("grp.rotate_flip", "Drehen und Kippen", "Rotate & Flip"),
    ("grp.align_distribute", "Ausrichten und Verteilen", "Align & Distribute"),
    ("grp.operations", "Operationen", "Operations"),
    ("grp.connect_layout", "Verbinden und Layout", "Connect & Layout"),
    ("grp.dock", "Schablonen andocken", "Dock Stencils"),
    ("grp.ruler_grid", "Lineal und Raster", "Ruler & Grid"),
    ("grp.layers", "Ebenen", "Layers"),
    ("tool.text_block", "Textblock", "Text Block"),
    ("tool.stamp", "Stempel", "Stamp"),
    ("tool.rotate", "Drehwerkzeug", "Rotation Tool"),
    ("draw.pencil", "Bleistift", "Pencil"),
    ("para.top", "Oben", "Top"),
    ("para.middle", "Mitte", "Middle"),
    ("para.bottom", "Unten", "Bottom"),
    ("format.corners", "Ecken…", "Corners…"),
    ("format.style_define", "Formatvorlagen definieren…", "Define Styles…"),
    ("format.behavior", "Verhalten…", "Behavior…"),
    ("format.double_click", "Doppelklick…", "Double-Click…"),
    ("format.protection", "Schutz…", "Protection…"),
    ("format.special", "Spezial…", "Special…"),
    ("shape.forward", "Eine Ebene nach vorne", "Bring Forward"),
    ("shape.backward", "Eine Ebene nach hinten", "Send Backward"),
    ("shape.rotate_right", "Um 90° nach rechts drehen", "Rotate Right 90°"),
    ("shape.rotate_left", "Um 90° nach links drehen", "Rotate Left 90°"),
    ("shape.rotate_180", "Um 180° drehen", "Rotate 180°"),
    ("shape.flip_h", "Horizontal spiegeln", "Flip Horizontal"),
    ("shape.flip_v", "Vertikal spiegeln", "Flip Vertical"),
    ("shape.rotate_angle", "Drehen um Winkel…", "Rotate by Angle…"),
    ("ops.union", "Vereinigen", "Union"),
    ("ops.combine", "Kombinieren", "Combine"),
    ("ops.fragment", "Fragmentieren", "Fragment"),
    ("ops.intersect", "Schnittmenge", "Intersect"),
    ("ops.subtract", "Subtrahieren", "Subtract"),
    ("ops.join", "Verbinden", "Join"),
    ("ops.trim", "Trimmen", "Trim"),
    ("ops.offset", "Versatz…", "Offset…"),
    ("insert.crop", "Zuschneiden", "Crop"),
    ("page.rotate", "Seite drehen", "Rotate Page"),
    ("window.pan_zoom", "Schwenken und Zoomen", "Pan & Zoom"),
    ("window.explorer", "Zeichnungs-Explorer", "Drawing Explorer"),
    ("dock.left", "Links", "Left"),
    ("dock.right", "Rechts", "Right"),
    ("dock.top", "Oben", "Top"),
    ("dock.bottom", "Unten", "Bottom"),
    ("tools.ruler_grid", "Lineal und Raster…", "Ruler & Grid…"),
    ("tools.layer_props", "Ebeneneigenschaften…", "Layer Properties…"),
    ("snap.enabled", "Fangen", "Snap"),
    ("glue.enabled", "Kleben", "Glue"),
    ("snap.to_ruler", "Linealteilungen", "Ruler Subdivisions"),
    ("snap.to_grid", "Am Raster fangen", "Snap to Grid"),
    ("snap.to_alignment_box", "Ausrichtungsrahmen", "Alignment Box"),
    ("snap.to_extensions", "Shape-Erweiterungen", "Shape Extensions"),
    ("snap.to_geometry", "Shape-Geometrie", "Shape Geometry"),
    ("snap.to_guides", "Führungslinien", "Guides"),
    ("snap.to_intersections", "Schnittpunkte", "Intersections"),
    ("snap.to_handles", "Shape-Griffe", "Shape Handles"),
    ("snap.to_vertices", "Eckpunkte", "Vertices"),
    ("snap.to_connection_points", "Verbindungspunkte", "Connection Points"),
    ("glue.to_geometry", "Kleben an Shape-Geometrie", "Glue to Shape Geometry"),
    ("glue.to_guides", "Kleben an Führungslinien", "Glue to Guides"),
    ("glue.to_handles", "Kleben an Shape-Griffe", "Glue to Shape Handles"),
    ("glue.to_vertices", "Kleben an Eckpunkte", "Glue to Vertices"),
    ("glue.to_connection_points", "Kleben an Verbindungspunkte", "Glue to Connection Points"),
    ("ext.tangent", "Tangente an Kurven", "Curve Tangent"),
    ("ext.endpoint", "Segment-Endpunkt", "Segment Endpoint"),
    ("ext.midpoint", "Segment-Mittelpunkt", "Segment Midpoint"),
    ("ext.linear", "Lineare Verlängerung", "Linear Extension"),
    ("ext.alignment_box", "Verlängerung Ausrichtungsrahmen", "Alignment Box Extension"),
    ("ext.center_axes", "Mittelachsen", "Center Axes"),
    ("ext.horz_endpoint", "Waagerechte Linie am Endpunkt", "Horizontal Line at Endpoint"),
    ("ext.vert_endpoint", "Senkrechte Linie am Endpunkt", "Vertical Line at Endpoint"),
    ("ext.ellipse_center", "Ellipsen-Mittelpunkt", "Ellipse Center Point"),
    ("ext.isometric", "Isometrische Hilfslinien", "Isometric Angle Lines"),
    ("draw.ortho", "Ortho (nur waagerecht/senkrecht)", "Ortho (horizontal/vertical only)"),
    ("draw.polar", "Winkelfang", "Polar Snap"),
    ("polar.5", "Winkelschritt 5°", "Angle Step 5°"),
    ("polar.15", "Winkelschritt 15°", "Angle Step 15°"),
    ("polar.30", "Winkelschritt 30°", "Angle Step 30°"),
    ("polar.45", "Winkelschritt 45°", "Angle Step 45°"),
    ("polar.90", "Winkelschritt 90°", "Angle Step 90°"),
    ("sb.zoom", "Zoom (Mausrad oder Regler)", "Zoom (mouse wheel or slider)"),
    ("sb.snapped_hint", "Zeigerposition; rot = auf Raster, Lineal oder Führungslinie gefangen", "Pointer position; red = snapped to grid, ruler or guide"),
    ("guide.delete", "Führungslinie löschen", "Delete Guide"),
    ("ruler.drag_guide", "Ziehen: neue Führungslinie", "Drag: new guide"),
    ("ruler.zero_hint", "Ziehen: Nullpunkt der Lineale setzen · Doppelklick: zurücksetzen", "Drag: set the ruler zero point · Double-click: reset"),
    ("page.custom", "Benutzerdefiniert", "Custom"),
    ("unit.mm", "Millimeter", "Millimetres"),
    ("unit.cm", "Zentimeter", "Centimetres"),
    ("unit.m", "Meter", "Metres"),
    ("unit.in", "Zoll", "Inches"),
    ("dlg.ok", "OK", "OK"),
    ("dlg.apply", "Übernehmen", "Apply"),
    ("dlg.cancel", "Abbrechen", "Cancel"),
    ("dlg.save_default", "Als Vorgabe speichern", "Save as Default"),
    ("dlg.save_default_hint", "Diese Einstellungen gelten dann für jede neue Zeichnung", "These settings then apply to every new drawing"),
    ("dlg.load_default", "Vorgabe laden", "Load Default"),
    ("dlg.default_saved", "Als Vorgabe gespeichert", "Saved as default"),
    ("dlg.format", "Papierformat", "Paper size"),
    ("dlg.size", "Größe", "Size"),
    ("dlg.orientation", "Ausrichtung", "Orientation"),
    ("dlg.portrait", "Hochformat", "Portrait"),
    ("dlg.landscape", "Querformat", "Landscape"),
    ("dlg.portrait_short", "hoch", "portrait"),
    ("dlg.landscape_short", "quer", "landscape"),
    ("dlg.page_is", "Seite:", "Page:"),
    ("dlg.scale", "Zeichnungsmaßstab", "Drawing scale"),
    ("dlg.free", "frei", "custom"),
    ("dlg.scale_hint", "Seite : Wirklichkeit. Lineale, Raster und Koordinaten zeigen reale Maße.", "Page : real world. Rulers, grid and coordinates show real dimensions."),
    ("dlg.units", "Maßeinheit", "Units"),
    ("dlg.grid", "Raster", "Grid"),
    ("dlg.spacing", "Abstand", "Spacing"),
    ("dlg.variable", "variabel (passt sich dem Zoom an)", "variable (follows the zoom)"),
    ("dlg.fixed", "fest", "fixed"),
    ("dlg.density", "Dichte", "Density"),
    ("dlg.fine", "fein", "fine"),
    ("dlg.normal", "normal", "normal"),
    ("dlg.coarse", "grob", "coarse"),
    ("dlg.fixed_spacing", "Fester Abstand", "Fixed spacing"),
    ("dlg.style", "Darstellung", "Style"),
    ("dlg.lines", "Linien", "Lines"),
    ("dlg.dots", "Punkte", "Dots"),
    ("dlg.line_width", "Strichstärke", "Line width"),
    ("dlg.color", "Farbe", "Colour"),
    ("dlg.opacity", "Deckkraft", "Opacity"),
    ("dlg.major_every", "Hauptlinie alle", "Major line every"),
    ("dlg.major_none", "Linien (0 = keine)", "lines (0 = none)"),
    ("dlg.major_color", "Farbe Hauptlinien", "Major line colour"),
    ("dlg.grid_origin", "Rasterursprung", "Grid origin"),
    ("dlg.rulers", "Lineale", "Rulers"),
    ("dlg.subdivision", "Unterteilung", "Subdivisions"),
    ("dlg.zero", "Nullpunkt", "Zero point"),
    ("dlg.zero_hint", "Auch mit der Maus: aus der Ecke oben links ziehen, Doppelklick dort setzt zurück.", "Also with the mouse: drag from the top-left corner, double-click there to reset."),
    ("dlg.guides", "Führungslinien", "Guides"),
    ("dlg.guide_count", "Anzahl", "Count"),
    ("dlg.guides_clear", "Alle löschen", "Delete All"),
    ("dlg.guides_hint", "Aus dem Lineal auf die Seite ziehen; zum Löschen aus der Seite ziehen oder Rechtsklick.", "Drag from a ruler onto the page; drag off the page or right-click to delete."),
    ("dlg.wheel", "Mausrad in der Zeichnung", "Mouse wheel in the drawing"),
    ("dlg.wheel_cad", "Wie CAD: Rad zoomt am Mauszeiger, mittlere Taste verschiebt", "Like CAD: wheel zooms at the pointer, middle button pans"),
    ("dlg.wheel_visio", "Wie Visio: Rad blättert, Umschalt+Rad seitwärts, Strg+Rad zoomt", "Like Visio: wheel scrolls, Shift+wheel sideways, Ctrl+wheel zooms"),
    ("dlg.wheel_hint", "Die mittlere Maustaste verschiebt in beiden Fällen.", "The middle button pans in both cases."),
    ("sb.settings", "Einstellungen…", "Settings…"),
    ("sb.customize", "Statusleiste anpassen", "Customize Status Bar"),
    ("sb.measures", "Messwerte anzeigen", "Show Measurements"),
    ("sb.width", "Breite", "Width"),
    ("sb.height", "Höhe", "Height"),
    ("sb.angle", "Winkel", "Angle"),
    ("sb.begin", "Anfang", "Begin"),
    ("sb.end", "Ende", "End"),
    ("sb.top", "Oben", "Top"),
    ("sb.bottom", "Unten", "Bottom"),
    ("sb.left", "Links", "Left"),
    ("sb.right", "Rechts", "Right"),
    ("toggle.dev_hint", "Der Schalter merkt sich seinen Zustand; er wirkt, sobald gezeichnet werden kann (ab Version 0.4).", "The switch keeps its state; it takes effect once drawing is possible (from version 0.4)."),
    ("lang.de", "Deutsch", "Deutsch"),
    ("lang.en", "English", "English"),
];

/// The text for `id` in `lang`; the id itself when it is unknown.
pub fn tr(lang: Lang, id: &str) -> &str {
    match TEXTS.iter().find(|(k, _, _)| *k == id) {
        Some((_, de, en)) => match lang {
            Lang::De => de,
            Lang::En => en,
        },
        None => id,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_translated() {
        for (i, (id, de, en)) in TEXTS.iter().enumerate() {
            assert!(!de.is_empty() && !en.is_empty(), "{id}");
            assert!(TEXTS.iter().skip(i + 1).all(|(k, _, _)| k != id), "duplicate {id}");
        }
    }

    #[test]
    fn unknown_ids_show_the_id() {
        assert_eq!(tr(Lang::De, "no.such.text"), "no.such.text");
        assert_eq!(tr(Lang::En, "file.exit"), "Exit");
        assert_eq!(tr(Lang::De, "tab.start"), "Start");
        assert_eq!(tr(Lang::De, "file.exit"), "Beenden");
    }

    #[test]
    fn every_command_and_tab_has_a_text() {
        let known = |id: &str| TEXTS.iter().any(|(k, _, _)| *k == id);
        for c in crate::commands::COMMANDS {
            assert!(known(c.id), "{}", c.id);
        }
        for tab in crate::commands::TABS {
            assert!(known(tab.title), "{}", tab.title);
            for g in tab.groups {
                assert!(known(g.title), "{}", g.title);
                for item in g.items {
                    if let crate::commands::Item::Combo(id, ..) = item {
                        assert!(known(*id), "{id}");
                    }
                }
            }
        }
        for (title, _) in crate::commands::MENUS {
            assert!(known(*title), "{title}");
        }
    }

    #[test]
    fn codes_round_trip() {
        for l in [Lang::De, Lang::En] {
            assert_eq!(Lang::from_code(l.code()), l);
        }
        assert_eq!(Lang::from_code("fr"), Lang::De);
    }
}
