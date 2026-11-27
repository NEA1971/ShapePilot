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
    // Menu titles
    ("menu.file", "Datei", "File"),
    ("menu.edit", "Bearbeiten", "Edit"),
    ("menu.view", "Ansicht", "View"),
    ("menu.insert", "Einfügen", "Insert"),
    ("menu.format", "Format", "Format"),
    ("menu.tools", "Extras", "Tools"),
    ("menu.shape", "Shape", "Shape"),
    ("menu.window", "Fenster", "Window"),
    ("menu.help", "Hilfe", "Help"),
    // File
    ("file.new", "Neu", "New"),
    ("file.open", "Öffnen…", "Open…"),
    ("file.save", "Speichern", "Save"),
    ("file.save_as", "Speichern unter…", "Save As…"),
    ("file.page_setup", "Seite einrichten…", "Page Setup…"),
    ("file.print", "Drucken…", "Print…"),
    ("file.exit", "Beenden", "Exit"),
    // Edit
    ("edit.undo", "Rückgängig", "Undo"),
    ("edit.redo", "Wiederholen", "Redo"),
    ("edit.cut", "Ausschneiden", "Cut"),
    ("edit.copy", "Kopieren", "Copy"),
    ("edit.paste", "Einfügen", "Paste"),
    ("edit.delete", "Löschen", "Delete"),
    ("edit.select_all", "Alles markieren", "Select All"),
    // View
    ("view.rulers", "Lineale", "Rulers"),
    ("view.grid", "Raster", "Grid"),
    ("view.guides", "Führungslinien", "Guides"),
    ("view.connection_points", "Verbindungspunkte", "Connection Points"),
    ("view.zoom", "Zoom", "Zoom"),
    ("view.whole_page", "Ganze Seite", "Whole Page"),
    // Insert
    ("insert.page", "Seite", "Page"),
    ("insert.picture", "Bild…", "Picture…"),
    ("insert.text", "Text", "Text"),
    ("insert.cad", "CAD-Zeichnung…", "CAD Drawing…"),
    // Format
    ("format.text", "Text…", "Text…"),
    ("format.line", "Linie…", "Line…"),
    ("format.fill", "Füllbereich…", "Fill…"),
    ("format.style", "Formatvorlage…", "Style…"),
    // Tools
    ("tools.snap", "Ausrichten und Kleben…", "Snap & Glue…"),
    ("tools.language", "Sprache", "Language"),
    ("tools.open_cad", "CAD-Oberfläche öffnen", "Open CAD Interface"),
    ("tools.options", "Optionen…", "Options…"),
    // Shape
    ("shape.group", "Gruppieren", "Group"),
    ("shape.ungroup", "Gruppierung aufheben", "Ungroup"),
    ("shape.front", "In den Vordergrund", "Bring to Front"),
    ("shape.back", "In den Hintergrund", "Send to Back"),
    ("shape.rotate", "Drehen", "Rotate"),
    ("shape.connect", "Shapes verbinden", "Connect Shapes"),
    // Window
    ("window.stencils", "Schablonen", "Stencils"),
    ("window.size_position", "Größe und Position", "Size & Position"),
    ("window.shape_data", "Shape-Daten", "Shape Data"),
    // Help
    ("help.about", "Info über ShapePilot", "About ShapePilot"),
    // Toolbar (hover texts)
    ("tb.new", "Neu", "New"),
    ("tb.open", "Öffnen", "Open"),
    ("tb.save", "Speichern", "Save"),
    ("tb.print", "Drucken", "Print"),
    ("tb.pointer", "Zeigertool", "Pointer Tool"),
    ("tb.connector", "Verbinder", "Connector"),
    ("tb.text", "Text", "Text"),
    ("tb.rectangle", "Rechteck", "Rectangle"),
    ("tb.ellipse", "Ellipse", "Ellipse"),
    ("tb.line", "Linie", "Line"),
    ("tb.zoom", "Zoom", "Zoom"),
    // Panels and status
    ("stencils.title", "Schablonen", "Stencils"),
    ("stencils.empty", "Noch keine Schablonen geladen.\nShapes und Schablonen folgen in Version 0.3.", "No stencils loaded yet.\nShapes and stencils follow in version 0.3."),
    ("page.1", "Seite-1", "Page-1"),
    ("status.ready", "Bereit", "Ready"),
    ("status.page", "Seite 1/1", "Page 1/1"),
    ("status.paper", "A4 quer · Millimeter", "A4 landscape · millimetres"),
    ("status.soon", "Diese Funktion folgt in einer späteren Version.", "This feature follows in a later version."),
    // About
    ("about.title", "Info über ShapePilot", "About ShapePilot"),
    ("about.tagline", "Zeichnen mit Shapes und CAD-Präzision.", "Drawing with shapes and CAD precision."),
    ("about.version", "Version", "Version"),
    ("about.based_on", "Basiert auf CADCraft vom ArtCraft Team und den CADCraft-Mitwirkenden.", "Based on CADCraft by the ArtCraft Team and the CADCraft contributors."),
    ("about.license", "Lizenz: MIT oder Apache-2.0.", "License: MIT or Apache-2.0."),
    ("about.close", "Schließen", "Close"),
    // Languages (each in its own language)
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
        assert_eq!(tr(Lang::De, "file.exit"), "Beenden");
    }

    #[test]
    fn codes_round_trip() {
        for l in [Lang::De, Lang::En] {
            assert_eq!(Lang::from_code(l.code()), l);
        }
        assert_eq!(Lang::from_code("fr"), Lang::De);
    }
}
