//! Formelreferenz (1.16): every function, reference and operator of the formula language with
//! its form, what it does and examples, German and English; German search words; which function
//! the cursor of a formula is in.

use crate::i18n::Lang;
use crate::i18n::tr;
use egui::text::{CCursor, CCursorRange};
use egui::{Id, RichText, Ui};

/// Groups of the reference (text ids `fxref.g0` …).
pub(crate) const GROUPS: [&str; 5] = ["fxref.g0", "fxref.g1", "fxref.g2", "fxref.g3", "fxref.g4"];

/// One entry.
pub(crate) struct Fx {
    /// As it is typed (upper case for functions).
    pub name: &'static str,
    /// Index into [`GROUPS`].
    pub group: usize,
    /// What a click puts into the formula.
    pub insert: &'static str,
    /// The form, German and English (arguments separated by `;`).
    pub sig: [&'static str; 2],
    /// What it does, German and English.
    pub text: [&'static str; 2],
    /// Examples: formula and result, German; formula and result, English.
    pub ex: &'static [[&'static str; 4]],
    /// German words it is found by (besides its text).
    pub kw: &'static str,
}

impl Fx {
    pub fn sig(&self, lang: Lang) -> &'static str {
        self.sig[usize::from(lang == Lang::En)]
    }
    pub fn text(&self, lang: Lang) -> &'static str {
        self.text[usize::from(lang == Lang::En)]
    }
    /// Whether it is a function (written with brackets).
    pub fn is_function(&self) -> bool {
        self.insert.ends_with('(')
    }
    /// The arguments of its form.
    pub fn args(&self, lang: Lang) -> Vec<&'static str> {
        let s = self.sig(lang);
        match (s.find('('), s.rfind(')')) {
            (Some(a), Some(b)) if b > a + 1 => s[a + 1..b].split(';').map(str::trim).collect(),
            _ => Vec::new(),
        }
    }
}

/// All entries, in the order shown.
pub(crate) const FX: &[Fx] = &[
    // --- Functions: logic -------------------------------------------------------------------
    Fx {
        name: "IF",
        group: 0,
        insert: "IF(",
        sig: ["IF(Bedingung; dann; sonst)", "IF(condition; then; else)"],
        text: [
            "Liefert „dann“, wenn die Bedingung zutrifft, sonst „sonst“. Fehlt „sonst“, ist das Ergebnis FALSE. Nur der gewählte Zweig wird berechnet.",
            "Gives “then” if the condition is true, otherwise “else”. Without “else” the result is FALSE. Only the chosen branch is worked out.",
        ],
        ex: &[[
            "IF(Width>50; \"breit\"; \"schmal\")",
            "breit (bei 60 mm Breite)",
            "IF(Width>50; \"wide\"; \"narrow\")",
            "wide (with a width of 60 mm)",
        ]],
        kw: "wenn dann sonst bedingung falls",
    },
    Fx {
        name: "AND",
        group: 0,
        insert: "AND(",
        sig: ["AND(Wert1; Wert2; …)", "AND(value1; value2; …)"],
        text: ["TRUE, wenn alle Werte zutreffen.", "TRUE if all values are true."],
        ex: &[["AND(Width>10; Height>10)", "TRUE bei 20 × 15 mm", "AND(Width>10; Height>10)", "TRUE for 20 × 15 mm"]],
        kw: "und alle",
    },
    Fx {
        name: "OR",
        group: 0,
        insert: "OR(",
        sig: ["OR(Wert1; Wert2; …)", "OR(value1; value2; …)"],
        text: ["TRUE, wenn mindestens ein Wert zutrifft.", "TRUE if at least one value is true."],
        ex: &[[
            "OR(Prop.Status=\"neu\"; Prop.Status=\"offen\")",
            "TRUE bei Status „offen“",
            "OR(Prop.Status=\"new\"; Prop.Status=\"open\")",
            "TRUE for status “open”",
        ]],
        kw: "oder einer",
    },
    Fx {
        name: "NOT",
        group: 0,
        insert: "NOT(",
        sig: ["NOT(Wert)", "NOT(value)"],
        text: ["Kehrt einen Wahrheitswert um.", "Turns a truth value round."],
        ex: &[["NOT(Width>50)", "FALSE bei 60 mm Breite", "NOT(Width>50)", "FALSE with a width of 60 mm"]],
        kw: "nicht gegenteil",
    },
    Fx {
        name: "TRUE / FALSE",
        group: 0,
        insert: "TRUE",
        sig: ["TRUE  ·  FALSE", "TRUE  ·  FALSE"],
        text: [
            "Die Wahrheitswerte wahr und falsch (auch als TRUE() und FALSE()). Als Text gelten auch „ja“, „wahr“ und „1“ als wahr.",
            "The truth values true and false (also as TRUE() and FALSE()). As text, “yes”, “true” and “1” count as true too.",
        ],
        ex: &[["IF(TRUE; 1; 2)", "1", "IF(TRUE; 1; 2)", "1"]],
        kw: "wahr falsch ja nein wahrheitswert",
    },
    // --- Functions: numbers -----------------------------------------------------------------
    Fx {
        name: "ROUND",
        group: 0,
        insert: "ROUND(",
        sig: ["ROUND(Zahl; Stellen)", "ROUND(number; places)"],
        text: [
            "Rundet auf die angegebene Zahl von Nachkommastellen (ohne Angabe auf ganze Zahlen); negative Stellen runden auf Zehner, Hunderter …",
            "Rounds to the given number of decimal places (none given: to whole numbers); negative places round to tens, hundreds …",
        ],
        ex: &[["ROUND(3.14159; 2)", "3,14", "ROUND(3.14159; 2)", "3.14"], ["ROUND(1234; -2)", "1200", "ROUND(1234; -2)", "1200"]],
        kw: "runden aufrunden abrunden nachkommastellen",
    },
    Fx {
        name: "INT",
        group: 0,
        insert: "INT(",
        sig: ["INT(Zahl)", "INT(number)"],
        text: ["Rundet auf die nächstkleinere ganze Zahl ab.", "Rounds down to the next smaller whole number."],
        ex: &[["INT(7.8)", "7", "INT(7.8)", "7"], ["INT(-7.8)", "-8", "INT(-7.8)", "-8"]],
        kw: "ganzzahl ganze zahl abrunden",
    },
    Fx {
        name: "ABS",
        group: 0,
        insert: "ABS(",
        sig: ["ABS(Zahl)", "ABS(number)"],
        text: ["Der Betrag einer Zahl (ohne Vorzeichen).", "The absolute value of a number (without its sign)."],
        ex: &[["ABS(-12.5)", "12,5", "ABS(-12.5)", "12.5"]],
        kw: "betrag absolut vorzeichen",
    },
    Fx {
        name: "MIN",
        group: 0,
        insert: "MIN(",
        sig: ["MIN(Zahl1; Zahl2; …)", "MIN(number1; number2; …)"],
        text: ["Die kleinste der Zahlen.", "The smallest of the numbers."],
        ex: &[["MIN(Width; Height)", "15 bei 20 × 15 mm", "MIN(Width; Height)", "15 for 20 × 15 mm"]],
        kw: "minimum kleinste kleinster",
    },
    Fx {
        name: "MAX",
        group: 0,
        insert: "MAX(",
        sig: ["MAX(Zahl1; Zahl2; …)", "MAX(number1; number2; …)"],
        text: ["Die größte der Zahlen.", "The largest of the numbers."],
        ex: &[["MAX(Width; Height)", "20 bei 20 × 15 mm", "MAX(Width; Height)", "20 for 20 × 15 mm"]],
        kw: "maximum größte größter",
    },
    Fx {
        name: "SUM",
        group: 0,
        insert: "SUM(",
        sig: ["SUM(Zahl1; Zahl2; …)", "SUM(number1; number2; …)"],
        text: [
            "Die Summe der Zahlen; Texte, die sich als Zahl lesen lassen, zählen mit.",
            "The sum of the numbers; texts that read as numbers count too.",
        ],
        ex: &[["SUM(Prop.Kosten; Prop.Montage)", "1500 bei 1200 und 300", "SUM(Prop.Cost; Prop.Fitting)", "1500 for 1200 and 300"]],
        kw: "summe addieren zusammenzählen",
    },
    // --- Functions: text ---------------------------------------------------------------------
    Fx {
        name: "LEN",
        group: 0,
        insert: "LEN(",
        sig: ["LEN(Text)", "LEN(text)"],
        text: ["Die Zahl der Zeichen eines Textes.", "The number of characters of a text."],
        ex: &[["LEN(\"Pumpe\")", "5", "LEN(\"Pump\")", "4"]],
        kw: "länge zeichen anzahl",
    },
    Fx {
        name: "LEFT",
        group: 0,
        insert: "LEFT(",
        sig: ["LEFT(Text; Anzahl)", "LEFT(text; count)"],
        text: ["Die ersten Zeichen eines Textes (ohne Anzahl: das erste).", "The first characters of a text (no count: the first one)."],
        ex: &[["LEFT(\"P-101\"; 1)", "P", "LEFT(\"P-101\"; 1)", "P"]],
        kw: "links anfang erste zeichen",
    },
    Fx {
        name: "RIGHT",
        group: 0,
        insert: "RIGHT(",
        sig: ["RIGHT(Text; Anzahl)", "RIGHT(text; count)"],
        text: ["Die letzten Zeichen eines Textes (ohne Anzahl: das letzte).", "The last characters of a text (no count: the last one)."],
        ex: &[["RIGHT(\"P-101\"; 3)", "101", "RIGHT(\"P-101\"; 3)", "101"]],
        kw: "rechts ende letzte zeichen",
    },
    Fx {
        name: "MID",
        group: 0,
        insert: "MID(",
        sig: ["MID(Text; Start; Anzahl)", "MID(text; start; count)"],
        text: ["Ein Teil eines Textes ab der Startposition (1 = erstes Zeichen).", "A part of a text from the start position (1 = first character)."],
        ex: &[["MID(\"P-101\"; 3; 2)", "10", "MID(\"P-101\"; 3; 2)", "10"]],
        kw: "teil teiltext mitte ausschnitt",
    },
    Fx {
        name: "UPPER",
        group: 0,
        insert: "UPPER(",
        sig: ["UPPER(Text)", "UPPER(text)"],
        text: ["Der Text in Großbuchstaben.", "The text in capitals."],
        ex: &[["UPPER(\"pumpe\")", "PUMPE", "UPPER(\"pump\")", "PUMP"]],
        kw: "groß großbuchstaben großschreibung",
    },
    Fx {
        name: "LOWER",
        group: 0,
        insert: "LOWER(",
        sig: ["LOWER(Text)", "LOWER(text)"],
        text: ["Der Text in Kleinbuchstaben.", "The text in small letters."],
        ex: &[["LOWER(\"PUMPE\")", "pumpe", "LOWER(\"PUMP\")", "pump"]],
        kw: "klein kleinbuchstaben kleinschreibung",
    },
    Fx {
        name: "TRIM",
        group: 0,
        insert: "TRIM(",
        sig: ["TRIM(Text)", "TRIM(text)"],
        text: [
            "Entfernt Leerzeichen am Anfang und Ende und mehrfache Leerzeichen dazwischen.",
            "Removes spaces at the start and end and repeated spaces in between.",
        ],
        ex: &[["TRIM(\"  Pumpe   1 \")", "Pumpe 1", "TRIM(\"  Pump   1 \")", "Pump 1"]],
        kw: "glätten leerzeichen säubern",
    },
    // --- Functions: format, date, colour, language ---------------------------------------------
    Fx {
        name: "FORMAT",
        group: 0,
        insert: "FORMAT(",
        sig: ["FORMAT(Wert; Bild)", "FORMAT(value; picture)"],
        text: [
            "Zeigt einen Wert in einem Format: Zahlen mit 0 und Nachkommastellen (\"0.00\"), Datum und Uhrzeit mit dd, MM, yyyy, HH, mm, ss, Text mit @. Fester Text steht im Bild in Anführungszeichen (in der Formel verdoppelt).",
            "Shows a value in a format: numbers with 0 and decimals (\"0.00\"), date and time with dd, MM, yyyy, HH, mm, ss, text with @. Fixed text goes in quotes in the picture (doubled inside the formula).",
        ],
        ex: &[
            ["FORMAT(Width; \"0.0\")", "60,0", "FORMAT(Width; \"0.0\")", "60.0"],
            ["FORMAT(NOW(); \"dd.MM.yyyy\")", "20.12.2026", "FORMAT(NOW(); \"yyyy-MM-dd\")", "2026-12-20"],
            ["FORMAT(Width; \"0\"\" mm\"\"\")", "60 mm", "FORMAT(Width; \"0\"\" mm\"\"\")", "60 mm"],
        ],
        kw: "format formatieren darstellung datum zahl nachkommastellen bild",
    },
    Fx {
        name: "NOW",
        group: 0,
        insert: "NOW(",
        sig: ["NOW()", "NOW()"],
        text: [
            "Datum und Uhrzeit jetzt. Mit + und - lassen sich Tage dazurechnen; zwei Daten voneinander abgezogen ergeben Tage.",
            "The date and time now. + and - add or take away days; one date taken from another gives days.",
        ],
        ex: &[["FORMAT(NOW()+7; \"dd.MM.yyyy\")", "das Datum in einer Woche", "FORMAT(NOW()+7; \"yyyy-MM-dd\")", "the date in a week"]],
        kw: "jetzt heute datum uhrzeit zeit",
    },
    Fx {
        name: "DATETIME",
        group: 0,
        insert: "DATETIME(",
        sig: ["DATETIME()", "DATETIME()"],
        text: ["Wie NOW(): Datum und Uhrzeit jetzt (ShapePilots eigener Name).", "Like NOW(): the date and time now (ShapePilot's own name)."],
        ex: &[["FORMAT(DATETIME(); \"HH:mm\")", "die Uhrzeit, z. B. 14:05", "FORMAT(DATETIME(); \"HH:mm\")", "the time, e.g. 14:05"]],
        kw: "datum uhrzeit zeit jetzt",
    },
    Fx {
        name: "RGB",
        group: 0,
        insert: "RGB(",
        sig: ["RGB(Rot; Grün; Blau)", "RGB(red; green; blue)"],
        text: [
            "Eine Farbe aus Rot, Grün und Blau (je 0–255) für die Formeln Füllfarbe und Linienfarbe.",
            "A colour from red, green and blue (0–255 each) for the formulas fill colour and line colour.",
        ],
        ex: &[[
            "IF(Prop.Status=\"Störung\"; RGB(255; 0; 0); RGB(0; 160; 0))",
            "Rot bei Störung, sonst Grün",
            "IF(Prop.Status=\"Fault\"; RGB(255; 0; 0); RGB(0; 160; 0))",
            "red on a fault, otherwise green",
        ]],
        kw: "farbe rot grün blau füllfarbe linienfarbe",
    },
    Fx {
        name: "LANG",
        group: 0,
        insert: "LANG(",
        sig: ["LANG(deutsch; englisch)", "LANG(german; english)"],
        text: [
            "Der deutsche oder der englische Text, je nach Sprache der Zeichnung (Datei › Eigenschaften).",
            "The German or the English text, by the language of the drawing (File › Properties).",
        ],
        ex: &[["LANG(\"Pumpe\"; \"Pump\")", "Pumpe in einer deutschen Zeichnung", "LANG(\"Pumpe\"; \"Pump\")", "Pump in an English drawing"]],
        kw: "sprache deutsch englisch übersetzung",
    },
    // --- This shape --------------------------------------------------------------------------
    Fx {
        name: "Width",
        group: 1,
        insert: "Width",
        sig: ["Width", "Width"],
        text: ["Die Breite des Shapes in mm (Linien: ihre Länge).", "The width of the shape in mm (lines: their length)."],
        ex: &[["Width*0.8", "48 bei 60 mm Breite", "Width*0.8", "48 with a width of 60 mm"]],
        kw: "breite länge",
    },
    Fx {
        name: "Height",
        group: 1,
        insert: "Height",
        sig: ["Height", "Height"],
        text: ["Die Höhe des Shapes in mm.", "The height of the shape in mm."],
        ex: &[["Height/2", "10 bei 20 mm Höhe", "Height/2", "10 with a height of 20 mm"]],
        kw: "höhe",
    },
    Fx {
        name: "TxtWidth / TxtHeight",
        group: 1,
        insert: "TxtWidth",
        sig: ["TxtWidth  ·  TxtHeight", "TxtWidth  ·  TxtHeight"],
        text: ["Breite und Höhe des Textblocks in mm.", "Width and height of the text block in mm."],
        ex: &[["TxtWidth-4", "der Textblock weniger 4 mm", "TxtWidth-4", "the text block less 4 mm"]],
        kw: "textblock textbreite texthöhe",
    },
    Fx {
        name: "Angle",
        group: 1,
        insert: "Angle",
        sig: ["Angle", "Angle"],
        text: ["Der Winkel des Shapes in Grad (gegen den Uhrzeigersinn).", "The angle of the shape in degrees (counterclockwise)."],
        ex: &[["IF(Angle=0; \"waagerecht\"; \"gedreht\")", "waagerecht", "IF(Angle=0; \"level\"; \"turned\")", "level"]],
        kw: "winkel drehung grad",
    },
    Fx {
        name: "PinX / PinY",
        group: 1,
        insert: "PinX",
        sig: ["PinX  ·  PinY", "PinX  ·  PinY"],
        text: [
            "Die Lage der Mitte des Shapes auf der Seite in mm, von der linken unteren Ecke.",
            "Where the centre of the shape lies on the page in mm, from the bottom left corner.",
        ],
        ex: &[["ROUND(PinX; 0)", "z. B. 105", "ROUND(PinX; 0)", "e.g. 105"]],
        kw: "position lage mitte x y koordinate",
    },
    Fx {
        name: "Data1 / Data2 / Data3",
        group: 1,
        insert: "Data1",
        sig: ["Data1  ·  Data2  ·  Data3", "Data1  ·  Data2  ·  Data3"],
        text: ["Die Felder Daten 1–3 des Shapes (Objekteigenschaften › Spezial).", "The fields Data 1–3 of the shape (Object properties › Special)."],
        ex: &[["UPPER(Data1)", "Daten 1 in Großbuchstaben", "UPPER(Data1)", "Data 1 in capitals"]],
        kw: "daten spezial",
    },
    Fx {
        name: "Prop.Name",
        group: 1,
        insert: "Prop.",
        sig: ["Prop.Feldname", "Prop.fieldname"],
        text: [
            "Ein Shape-Daten-Feld des Shapes über seinen Namen (Zahlen, Ja/Nein und Datum mit ihrem Typ).",
            "A shape data field of the shape by its name (numbers, yes/no and dates with their type).",
        ],
        ex: &[["Prop.Leistung*1.2", "120 bei Leistung 100", "Prop.Power*1.2", "120 for power 100"]],
        kw: "shape-daten daten feld eigenschaft",
    },
    Fx {
        name: "PROP",
        group: 1,
        insert: "PROP(",
        sig: ["PROP(Feld)", "PROP(field)"],
        text: [
            "Wie Prop.Name, der Feldname als Text (er darf Leerzeichen enthalten; auch die Beschriftung geht).",
            "Like Prop.Name, the field name as text (it may hold spaces; the label works too).",
        ],
        ex: &[["PROP(\"Hersteller\")", "z. B. ACME", "PROP(\"Maker\")", "e.g. ACME"]],
        kw: "shape-daten daten feld eigenschaft",
    },
    Fx {
        name: "NAME / ID / MASTERNAME / LAYERS",
        group: 1,
        insert: "NAME(",
        sig: ["NAME()  ·  ID()  ·  MASTERNAME()  ·  LAYERS()", "NAME()  ·  ID()  ·  MASTERNAME()  ·  LAYERS()"],
        text: ["Name, Nummer, Master und Ebenen des Shapes.", "Name, number, master and layers of the shape."],
        ex: &[["MASTERNAME()&\" \"&ID()", "z. B. Pumpe 12", "MASTERNAME()&\" \"&ID()", "e.g. Pump 12"]],
        kw: "name nummer master ebene ebenen",
    },
    Fx {
        name: "SHAPE",
        group: 1,
        insert: "SHAPE(",
        sig: ["SHAPE(Eigenschaft)", "SHAPE(property)"],
        text: [
            "Eine Eigenschaft des Shapes über ihren Namen: \"name\", \"id\", \"master\", \"layers\", \"width\", \"height\", \"angle\", \"kind\", \"data1\"–\"data3\".",
            "A property of the shape by its name: \"name\", \"id\", \"master\", \"layers\", \"width\", \"height\", \"angle\", \"kind\", \"data1\"–\"data3\".",
        ],
        ex: &[["SHAPE(\"kind\")", "z. B. Rechteck", "SHAPE(\"kind\")", "e.g. Rectangle"]],
        kw: "eigenschaft art typ",
    },
    Fx {
        name: "HANDLE",
        group: 1,
        insert: "HANDLE(",
        sig: ["HANDLE(Name; Achse)", "HANDLE(name; axis)"],
        text: [
            "Die Lage eines Steuerpunkts des Shapes in mm von seiner linken unteren Ecke; Achse \"x\" oder \"y\" (ohne: x).",
            "Where a control handle of the shape lies in mm from its bottom left corner; axis \"x\" or \"y\" (none: x).",
        ],
        ex: &[["HANDLE(\"Spitze\"; \"y\")/Height", "der Anteil der Höhe", "HANDLE(\"Tip\"; \"y\")/Height", "the share of the height"]],
        kw: "steuerpunkt griff ziehpunkt",
    },
    // --- Other shapes, counting ----------------------------------------------------------------
    Fx {
        name: "SHAPE (anderes Shape)",
        group: 2,
        insert: "SHAPE(",
        sig: ["SHAPE(Eigenschaft; Shape-Name)", "SHAPE(property; shape name)"],
        text: ["Eine Eigenschaft eines anderen Shapes, das über seinen Namen gefunden wird.", "A property of another shape, found by its name."],
        ex: &[["SHAPE(\"width\"; \"Schrank 1\")", "die Breite von „Schrank 1“", "SHAPE(\"width\"; \"Cabinet 1\")", "the width of “Cabinet 1”"]],
        kw: "anderes shape bezug verweis",
    },
    Fx {
        name: "PROP (anderes Shape)",
        group: 2,
        insert: "PROP(",
        sig: ["PROP(Feld; Shape-Name)", "PROP(field; shape name)"],
        text: [
            "Ein Shape-Daten-Feld eines anderen Shapes, das über seinen Namen gefunden wird.",
            "A shape data field of another shape, found by its name.",
        ],
        ex: &[["PROP(\"IP\"; \"Server 1\")", "z. B. 10.0.0.5", "PROP(\"IP\"; \"Server 1\")", "e.g. 10.0.0.5"]],
        kw: "anderes shape bezug verweis daten",
    },
    Fx {
        name: "COUNT",
        group: 2,
        insert: "COUNT(",
        sig: ["COUNT(Master; Bereich)", "COUNT(master; scope)"],
        text: [
            "Wie viele Shapes aus diesem Master es gibt; Bereich \"Seite\" zählt nur auf dieser Seite, sonst in der ganzen Zeichnung.",
            "How many shapes made from this master there are; scope \"Page\" counts only on this page, otherwise in the whole drawing.",
        ],
        ex: &[["COUNT(\"Pumpe\"; \"Seite\")", "z. B. 4", "COUNT(\"Pump\"; \"Page\")", "e.g. 4"]],
        kw: "zählen anzahl stückzahl master",
    },
    Fx {
        name: "COUNTKIND",
        group: 2,
        insert: "COUNTKIND(",
        sig: ["COUNTKIND(Art; Bereich)", "COUNTKIND(kind; scope)"],
        text: [
            "Wie viele Shapes einer Art es gibt (Rechteck, Ellipse, Linie, Text, Verbinder, Polygon, Polylinie, Bogen, Gruppe); Bereich wie bei COUNT.",
            "How many shapes of a kind there are (rectangle, ellipse, line, text, connector, polygon, polyline, arc, group); scope as for COUNT.",
        ],
        ex: &[["COUNTKIND(\"Verbinder\")", "z. B. 12", "COUNTKIND(\"connector\")", "e.g. 12"]],
        kw: "zählen anzahl art typ",
    },
    Fx {
        name: "COUNTIF",
        group: 2,
        insert: "COUNTIF(",
        sig: ["COUNTIF(Feld; Wert; Bereich)", "COUNTIF(field; value; scope)"],
        text: [
            "Wie viele Shapes im Shape-Daten-Feld diesen Wert haben; Bereich wie bei COUNT.",
            "How many shapes have this value in the shape data field; scope as for COUNT.",
        ],
        ex: &[["COUNTIF(\"Status\"; \"Störung\")", "z. B. 2", "COUNTIF(\"Status\"; \"Fault\")", "e.g. 2"]],
        kw: "zählen wenn anzahl bedingung",
    },
    Fx {
        name: "SUMPROP",
        group: 2,
        insert: "SUMPROP(",
        sig: ["SUMPROP(Feld; Bereich)", "SUMPROP(field; scope)"],
        text: [
            "Die Summe eines Shape-Daten-Felds über alle Shapes; Bereich wie bei COUNT.",
            "The sum of a shape data field over all shapes; scope as for COUNT.",
        ],
        ex: &[[
            "SUMPROP(\"Leistung\"; \"Seite\")",
            "die Leistung aller Shapes der Seite",
            "SUMPROP(\"Power\"; \"Page\")",
            "the power of all shapes on the page",
        ]],
        kw: "summe gesamt addieren",
    },
    Fx {
        name: "SUMIF",
        group: 2,
        insert: "SUMIF(",
        sig: ["SUMIF(Feld; Bedingungsfeld; Wert; Bereich)", "SUMIF(field; condition field; value; scope)"],
        text: [
            "Die Summe eines Felds über die Shapes, deren Bedingungsfeld diesen Wert hat; Bereich wie bei COUNT.",
            "The sum of a field over the shapes whose condition field has this value; scope as for COUNT.",
        ],
        ex: &[[
            "SUMIF(\"Kosten\"; \"Gewerk\"; \"SCADA\")",
            "die Kosten aller SCADA-Shapes",
            "SUMIF(\"Cost\"; \"Trade\"; \"SCADA\")",
            "the cost of all SCADA shapes",
        ]],
        kw: "summe wenn bedingung",
    },
    // --- Page and drawing ----------------------------------------------------------------------
    Fx {
        name: "PAGENAME / PAGENUMBER / PAGECOUNT",
        group: 3,
        insert: "PAGENUMBER(",
        sig: ["PAGENAME()  ·  PAGENUMBER()  ·  PAGECOUNT()", "PAGENAME()  ·  PAGENUMBER()  ·  PAGECOUNT()"],
        text: ["Name und Nummer der Seite und die Zahl der Seiten.", "Name and number of the page and the number of pages."],
        ex: &[["\"Blatt \"&PAGENUMBER()&\"/\"&PAGECOUNT()", "Blatt 2/5", "\"Sheet \"&PAGENUMBER()&\"/\"&PAGECOUNT()", "Sheet 2/5"]],
        kw: "seite seitenname seitennummer seitenzahl blatt",
    },
    Fx {
        name: "PAGEPROPERTY",
        group: 3,
        insert: "PAGEPROPERTY(",
        sig: ["PAGEPROPERTY(Eigenschaft)", "PAGEPROPERTY(property)"],
        text: [
            "Eine Angabe der Seite: \"pagename\", \"pageno\", \"pages\", \"sheet\" (z. B. 2/5).",
            "A value of the page: \"pagename\", \"pageno\", \"pages\", \"sheet\" (e.g. 2/5).",
        ],
        ex: &[["PAGEPROPERTY(\"sheet\")", "2/5", "PAGEPROPERTY(\"sheet\")", "2/5"]],
        kw: "seite eigenschaft blatt",
    },
    Fx {
        name: "DOCPROPERTY",
        group: 3,
        insert: "DOCPROPERTY(",
        sig: ["DOCPROPERTY(Eigenschaft)", "DOCPROPERTY(property)"],
        text: [
            "Eine Eigenschaft der Zeichnung (Datei › Eigenschaften): \"title\", \"subtitle\", \"number\", \"project\", \"author\", \"checker\", \"approved\", \"organisation\", \"department\", \"status\", \"revision\", \"date\", \"filename\" u. a.",
            "A property of the drawing (File › Properties): \"title\", \"subtitle\", \"number\", \"project\", \"author\", \"checker\", \"approved\", \"organisation\", \"department\", \"status\", \"revision\", \"date\", \"filename\" and more.",
        ],
        ex: &[["DOCPROPERTY(\"project\")", "z. B. Linie 5", "DOCPROPERTY(\"project\")", "e.g. Line 5"]],
        kw: "eigenschaft dokument zeichnung titel projekt autor",
    },
    Fx {
        name: "TITLE / CREATOR / SUBJECT / FILENAME",
        group: 3,
        insert: "TITLE(",
        sig: ["TITLE()  ·  CREATOR()  ·  SUBJECT()  ·  FILENAME()", "TITLE()  ·  CREATOR()  ·  SUBJECT()  ·  FILENAME()"],
        text: [
            "Titel, Autor, Untertitel und Dateiname der Zeichnung (wie in Visio).",
            "Title, author, subtitle and file name of the drawing (as in Visio).",
        ],
        ex: &[["TITLE()&\" – \"&CREATOR()", "z. B. Übersicht – D. Kiesel", "TITLE()&\" – \"&CREATOR()", "e.g. Overview – D. Kiesel"]],
        kw: "titel autor ersteller untertitel dateiname",
    },
    Fx {
        name: "FIELD",
        group: 3,
        insert: "FIELD(",
        sig: ["FIELD(Schlüssel)", "FIELD(key)"],
        text: [
            "Ein Feld wie im Schriftfeld: \"page\", \"sheet\", \"pageno\", \"pages\", \"today\", \"now\", \"scale\", \"format\", \"file\" und alle Eigenschaften der Zeichnung.",
            "A field as in the title block: \"page\", \"sheet\", \"pageno\", \"pages\", \"today\", \"now\", \"scale\", \"format\", \"file\" and all properties of the drawing.",
        ],
        ex: &[["FIELD(\"scale\")", "z. B. 1:100", "FIELD(\"scale\")", "e.g. 1:100"]],
        kw: "feld schriftfeld maßstab papierformat heute",
    },
    Fx {
        name: "REVISION",
        group: 3,
        insert: "REVISION(",
        sig: ["REVISION(Zeile; Feld; Zeilen)", "REVISION(row; field; rows)"],
        text: [
            "Ein Eintrag der Änderungsliste (Datei › Eigenschaften): Zeile 1 = oben, Feld \"version\", \"description\", \"date\" oder \"name\", Zeilen der Tabelle (ohne: 3).",
            "An entry of the revision list (File › Properties): row 1 = top, field \"version\", \"description\", \"date\" or \"name\", rows of the table (none: 3).",
        ],
        ex: &[["REVISION(1; \"version\")", "z. B. B", "REVISION(1; \"version\")", "e.g. B"]],
        kw: "änderung änderungsliste revision index",
    },
    // --- Operators and units ---------------------------------------------------------------------
    Fx {
        name: "+ - * / ^",
        group: 4,
        insert: "+",
        sig: ["+  -  *  /  ^", "+  -  *  /  ^"],
        text: [
            "Rechnen: plus, minus, mal, geteilt, hoch; Klammern wie gewohnt; Dezimalpunkt in Formeln.",
            "Arithmetic: plus, minus, times, divided by, to the power; brackets as usual; decimal point in formulas.",
        ],
        ex: &[["(Width+Height)*2", "70 bei 20 × 15 mm", "(Width+Height)*2", "70 for 20 × 15 mm"]],
        kw: "rechnen plus minus mal geteilt hoch potenz klammer",
    },
    Fx {
        name: "&",
        group: 4,
        insert: "&",
        sig: ["Text & Text", "text & text"],
        text: ["Hängt Texte (und Zahlen) aneinander.", "Joins texts (and numbers)."],
        ex: &[["Prop.Typ&\"-\"&ID()", "z. B. P-12", "Prop.Type&\"-\"&ID()", "e.g. P-12"]],
        kw: "verketten verbinden zusammenfügen text",
    },
    Fx {
        name: "= <> < > <= >=",
        group: 4,
        insert: "=",
        sig: ["=  <>  <  >  <=  >=", "=  <>  <  >  <=  >="],
        text: [
            "Vergleiche: gleich, ungleich, kleiner, größer, kleiner gleich, größer gleich; Ergebnis TRUE oder FALSE. Texte ohne Unterschied von Groß und Klein.",
            "Comparisons: equal, not equal, less, greater, less or equal, greater or equal; result TRUE or FALSE. Texts without telling capitals apart.",
        ],
        ex: &[["Prop.Status=\"neu\"", "TRUE oder FALSE", "Prop.Status=\"new\"", "TRUE or FALSE"]],
        kw: "vergleich gleich ungleich kleiner größer",
    },
    Fx {
        name: "\"Text\"  ;",
        group: 4,
        insert: "\"",
        sig: ["\"Text\"  ·  Wert1; Wert2", "\"text\"  ·  value1; value2"],
        text: [
            "Texte stehen in Anführungszeichen, ein Anführungszeichen darin wird verdoppelt (\"\"). Argumente werden mit Semikolon getrennt (Komma geht auch).",
            "Texts go in quotes; a quote inside is doubled (\"\"). Arguments are separated by semicolons (commas work too).",
        ],
        ex: &[["\"Er sagte \"\"Hallo\"\"\"", "Er sagte \"Hallo\"", "\"He said \"\"hello\"\"\"", "He said \"hello\""]],
        kw: "text anführungszeichen semikolon trennzeichen komma",
    },
    Fx {
        name: "=",
        group: 4,
        insert: "=",
        sig: ["=Formel", "=formula"],
        text: [
            "In Größe & Position macht ein „=“ am Anfang aus der Eingabe eine Formel; ohne „=“ ist sie ein Wert. In den Formelzeilen der Objekteigenschaften und in Feldern ist es nicht nötig.",
            "In Size & Position an “=” at the start makes the entry a formula; without it, it is a value. In the formula rows of the Object properties and in fields it is not needed.",
        ],
        ex: &[["=Width*0.8", "Textblock 80 % der Breite", "=Width*0.8", "text block 80 % of the width"]],
        kw: "formel gleich eingabe",
    },
    Fx {
        name: "Einheiten",
        group: 4,
        insert: "",
        sig: ["mm  cm  dm  m  in (\")  ft  pt", "mm  cm  dm  m  in (\")  ft  pt"],
        text: [
            "Formeln rechnen Längen in mm und Winkel in Grad. Beim Eintippen von Werten in Größe & Position gehen Einheiten und Rechnen: „25 mm + 1 in“, „+10“ (dazu), „*1,1“ (mal), „/2“.",
            "Formulas work lengths in mm and angles in degrees. When typing values in Size & Position, units and sums work: “25 mm + 1 in”, “+10” (add), “*1.1” (times), “/2”.",
        ],
        ex: &[["25 mm + 1 in", "50,4 mm", "25 mm + 1 in", "50.4 mm"]],
        kw: "einheit einheiten millimeter zentimeter zoll punkt maß",
    },
];

/// Whether entry `f` fits search words `needle` (lower case) in `lang`.
pub(crate) fn matches(f: &Fx, lang: Lang, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let all =
        format!("{} {} {} {} {} {}", f.name, f.sig[0], f.sig[1], f.text(lang), f.kw, if lang == Lang::En { f.text[0] } else { "" }).to_lowercase();
    needle.split_whitespace().all(|w| all.contains(w))
}

/// The function whose brackets the cursor (a char index) of `text` is in: its entry, which
/// argument (0 = first), and the char index of its opening bracket.
pub(crate) fn context(text: &str, cursor: usize) -> Option<(&'static Fx, usize, usize)> {
    let chars: Vec<char> = text.chars().take(cursor).collect();
    // Open brackets: (char index of the bracket, separators seen so far at that depth).
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut quoted = false;
    for (i, c) in chars.iter().enumerate() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => stack.push((i, 0)),
            ')' => {
                stack.pop();
            }
            ';' | ',' => {
                if let Some(top) = stack.last_mut() {
                    top.1 += 1;
                }
            }
            _ => {}
        }
    }
    // The innermost bracket with a function name before it.
    for &(open, arg) in stack.iter().rev() {
        let mut a = open;
        while a > 0 && chars.get(a - 1).is_some_and(|c| c.is_alphanumeric() || *c == '_') {
            a -= 1;
        }
        let name: String = chars.get(a..open).unwrap_or(&[]).iter().collect::<String>().to_ascii_uppercase();
        if name.is_empty() {
            continue;
        }
        if let Some(f) = lookup(&name) {
            // SHAPE and PROP with a second argument: the entry for another shape.
            let f = FX.iter().filter(|g| g.insert == f.insert && g.args(Lang::De).len() > arg).min_by_key(|g| g.args(Lang::De).len()).unwrap_or(f);
            return Some((f, arg, open));
        }
        return None;
    }
    None
}

/// The entry of a function by its name (upper case); names listed together find their entry.
pub(crate) fn lookup(name: &str) -> Option<&'static Fx> {
    FX.iter().find(|f| f.is_function() && f.insert.trim_end_matches('(') == name).or_else(|| {
        FX.iter()
            .find(|f| f.is_function() && f.name.split(['/', ' ']).map(str::trim).any(|p| p.eq_ignore_ascii_case(name)) && !f.name.contains("anderes"))
    })
}

// --- Requests between the formula fields and the help window (egui memory) -------------------

const TARGET: &str = "sp_fx_target";
const PENDING: &str = "sp_fx_pending";
const HELP_REQ: &str = "sp_help_req";
const FOCUS: &str = "sp_fx_focus";
const HOVER: &str = "sp_hover_cmd";

/// Ask the help window to open: tab 0 = commands, 1 = formulas; `focus`: a command id or the
/// name of a reference entry to show ("" for none).
pub(crate) fn open_help(ctx: &egui::Context, tab: u8, focus: &str) {
    ctx.data_mut(|d| d.insert_temp(Id::new(HELP_REQ), (tab, focus.to_string())));
}

/// The open request, taken.
pub(crate) fn take_help_request(ctx: &egui::Context) -> Option<(u8, String)> {
    ctx.data_mut(|d| d.remove_temp::<(u8, String)>(Id::new(HELP_REQ)))
}

/// The formula field a click in the reference goes into.
pub(crate) fn target(ctx: &egui::Context) -> Option<Id> {
    ctx.data(|d| d.get_temp::<Id>(Id::new(TARGET)))
}

fn set_target(ctx: &egui::Context, id: Id) {
    ctx.data_mut(|d| d.insert_temp(Id::new(TARGET), id));
}

/// Put `text` into the formula field at its cursor (the field does it when it is drawn next).
pub(crate) fn insert(ctx: &egui::Context, text: &str) {
    if let Some(t) = target(ctx) {
        ctx.data_mut(|d| d.insert_temp(Id::new(PENDING), (t, text.to_string())));
        ctx.request_repaint();
    }
}

/// Remember that the pointer is over the button or menu entry of command `id` (for F1).
pub(crate) fn hover_command(ctx: &egui::Context, id: &str) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(Id::new(HOVER), (id.to_string(), pass)));
}

/// What F1 shows now: the formula reference for the formula field being typed in (and becomes
/// its target), the command under the pointer, or the command reference.
pub(crate) fn f1_request(ctx: &egui::Context) -> (u8, String) {
    let pass = ctx.cumulative_pass_nr();
    let recent = |p: u64| p + 1 >= pass;
    if let Some((id, p, name)) = ctx.data(|d| d.get_temp::<(Id, u64, String)>(Id::new(FOCUS)))
        && recent(p)
    {
        set_target(ctx, id);
        return (1, name);
    }
    if let Some((id, p)) = ctx.data(|d| d.get_temp::<(String, u64)>(Id::new(HOVER)))
        && recent(p)
    {
        return (0, id);
    }
    (0, String::new())
}

/// What a formula field gave back.
pub(crate) struct FxOut {
    pub resp: egui::Response,
    /// A function was put in from the reference (the field keeps the focus).
    pub inserted: bool,
}

/// A one-line formula field with an fx button for the reference and, while typing inside the
/// brackets of a function, a small window under it with the function's form, the current
/// argument in bold. `need_eq`: only text starting with "=" is a formula.
pub(crate) fn formula_edit(ui: &mut Ui, lang: Lang, text: &mut String, id: Id, width: f32, need_eq: bool) -> FxOut {
    let ctx = ui.ctx().clone();
    let at_id = id.with("fx_at");
    let n = text.chars().count();
    let mut inserted = false;
    if let Some((t, ins)) = ctx.data(|d| d.get_temp::<(Id, String)>(Id::new(PENDING)))
        && t == id
    {
        ctx.data_mut(|d| d.remove::<(Id, String)>(Id::new(PENDING)));
        let mut at = ctx.data(|d| d.get_temp::<usize>(at_id)).unwrap_or(n).min(n);
        if need_eq && !text.trim_start().starts_with('=') {
            text.insert(0, '=');
            at += 1;
        }
        let byte = text.char_indices().nth(at).map_or(text.len(), |(b, _)| b);
        text.insert_str(byte, &ins);
        let to = at + ins.chars().count();
        let mut st = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(to))));
        st.store(&ctx, id);
        ctx.data_mut(|d| d.insert_temp(at_id, to));
        ctx.memory_mut(|m| m.request_focus(id));
        inserted = true;
    }
    let (out, fx) = ui
        .horizontal(|ui| {
            let out = egui::TextEdit::singleline(text).id(id).desired_width(width).font(egui::TextStyle::Monospace).show(ui);
            let fx = ui.add(egui::Button::new(RichText::new("fx").italics().small()).small()).on_hover_text(tr(lang, "fxref.button_tip"));
            (out, fx)
        })
        .inner;
    let resp = out.response.response.clone();
    if let Some(cr) = out.cursor_range {
        ctx.data_mut(|d| d.insert_temp(at_id, cr.primary.index.0));
    }
    let cur = ctx.data(|d| d.get_temp::<usize>(at_id)).unwrap_or(n);
    let is_formula = !need_eq || text.trim_start().starts_with('=');
    let inside = if is_formula { context(text, cur) } else { None };
    if resp.has_focus() {
        let pass = ctx.cumulative_pass_nr();
        let name = inside.map(|(f, _, _)| f.name.to_string()).unwrap_or_default();
        ctx.data_mut(|d| d.insert_temp(Id::new(FOCUS), (id, pass, name)));
    }
    if fx.clicked() {
        set_target(&ctx, id);
        open_help(&ctx, 1, inside.map_or("", |(f, _, _)| f.name));
    }
    signature_popup(ui, lang, &resp, id, inside);
    FxOut { resp, inserted }
}

/// The small window with the form of the function the cursor is in.
fn signature_popup(ui: &Ui, lang: Lang, resp: &egui::Response, id: Id, inside: Option<(&'static Fx, usize, usize)>) {
    let ctx = ui.ctx().clone();
    let pid = id.with("fx_sig");
    let x_id = pid.with("x");
    let rect_id = pid.with("rect");
    let Some((f, arg, open)) = inside else {
        ctx.data_mut(|d| d.remove_temp::<usize>(x_id));
        return;
    };
    let dismissed = ctx.data(|d| d.get_temp::<usize>(x_id));
    if dismissed.is_some_and(|x| x != open) {
        ctx.data_mut(|d| d.remove_temp::<usize>(x_id));
    } else if dismissed == Some(open) {
        return;
    }
    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        ctx.data_mut(|d| d.insert_temp(x_id, open));
        return;
    }
    let last: Option<egui::Rect> = ctx.data(|d| d.get_temp(rect_id));
    let over = last.is_some_and(|r| ctx.pointer_latest_pos().is_some_and(|p| r.expand(4.0).contains(p)));
    if !resp.has_focus() && !over {
        ctx.data_mut(|d| d.remove::<egui::Rect>(rect_id));
        return;
    }
    let (mut close, mut more) = (false, false);
    let shown = egui::Area::new(pid).order(egui::Order::Foreground).fixed_pos(resp.rect.left_bottom() + egui::vec2(0.0, 2.0)).show(&ctx, |ui| {
        egui::Frame::popup(ui.style()).show(ui, |ui| {
            ui.set_max_width(420.0);
            ui.horizontal(|ui| {
                signature(ui, lang, f, arg);
                ui.add_space(8.0);
                close = ui.small_button("×").on_hover_text(tr(lang, "fxref.close_tip")).clicked();
            });
            let t = f.text(lang);
            let first = t.find(". ").map_or(t, |i| &t[..=i]);
            ui.label(RichText::new(first).small());
            more = ui.link(RichText::new(tr(lang, "fxref.more")).small()).clicked();
        });
    });
    ctx.data_mut(|d| d.insert_temp(rect_id, shown.response.rect));
    if close {
        ctx.data_mut(|d| d.insert_temp(x_id, open));
        ctx.memory_mut(|m| m.request_focus(id));
    }
    if more {
        set_target(&ctx, id);
        open_help(&ctx, 1, f.name);
    }
}

/// The form of a function, argument `arg` in bold.
pub(crate) fn signature(ui: &mut Ui, lang: Lang, f: &Fx, arg: usize) {
    let args = f.args(lang);
    let sig = f.sig(lang);
    ui.spacing_mut().item_spacing.x = 0.0;
    let Some(open) = sig.find('(') else {
        ui.label(RichText::new(sig).monospace());
        return;
    };
    if args.is_empty() {
        ui.label(RichText::new(sig).monospace());
        return;
    }
    let bold = if args.last() == Some(&"…") { arg.min(args.len() - 1) } else { arg };
    ui.label(RichText::new(&sig[..=open]).monospace());
    for (i, a) in args.iter().enumerate() {
        if i > 0 {
            ui.label(RichText::new("; ").monospace());
        }
        let t = RichText::new(*a).monospace();
        ui.label(if i == bold { t.strong().color(ui.visuals().strong_text_color()) } else { t.weak() });
    }
    ui.label(RichText::new(")").monospace());
}

/// One entry of the formula reference; `can_insert`: a formula field waits for it.
pub(crate) fn entry_ui(ui: &mut Ui, lang: Lang, f: &Fx, can_insert: bool) -> bool {
    let mut put = false;
    ui.horizontal(|ui| {
        ui.label(RichText::new(f.name).strong());
        ui.add_space(8.0);
        ui.label(RichText::new(f.sig(lang)).monospace());
        if can_insert && !f.insert.is_empty() {
            ui.add_space(8.0);
            put = ui.small_button(tr(lang, "fxref.insert")).on_hover_text(tr(lang, "fxref.insert_tip")).clicked();
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(24.0);
        ui.vertical(|ui| {
            ui.label(f.text(lang));
            let en = lang == Lang::En;
            for e in f.ex {
                let (fx, res) = if en { (e[2], e[3]) } else { (e[0], e[1]) };
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("={fx}")).monospace().weak());
                    ui.label(RichText::new(format!("› {res}")).weak());
                });
            }
        });
    });
    ui.add_space(4.0);
    put
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_finds_its_function() {
        let t = "IF(Width>50; ROUND(Height; ";
        let (f, arg, _) = context(t, t.chars().count()).unwrap_or_else(|| panic!("found"));
        assert_eq!((f.name, arg), ("ROUND", 1));
        let (f, arg, _) = context(t, 12).unwrap_or_else(|| panic!("found"));
        assert_eq!((f.name, arg), ("IF", 1));
        assert!(context("ROUND(1; 2)", 11).is_none(), "closed");
        assert!(context("\"(\"", 2).is_none(), "in quotes");
        assert_eq!(lookup("PAGECOUNT").map(|f| f.group), Some(3));
        assert_eq!(lookup("MASTERNAME").map(|f| f.group), Some(1));
        assert_eq!(FX.iter().find(|f| f.name == "ROUND").map(|f| f.args(Lang::De)), Some(vec!["Zahl", "Stellen"]));
    }

    #[test]
    fn german_words_find_english_functions() {
        let hits: Vec<&str> = FX.iter().filter(|f| matches(f, Lang::De, "runden")).map(|f| f.name).collect();
        assert!(hits.contains(&"ROUND"), "{hits:?}");
        assert!(FX.iter().any(|f| f.name == "IF" && matches(f, Lang::De, "wenn")));
        assert!(FX.iter().any(|f| f.name == "MID" && matches(f, Lang::De, "teil")));
        // Every entry has both languages and examples.
        for f in FX {
            assert!(!f.text[0].is_empty() && !f.text[1].is_empty() && !f.ex.is_empty() && f.group < GROUPS.len(), "{}", f.name);
        }
    }
}
