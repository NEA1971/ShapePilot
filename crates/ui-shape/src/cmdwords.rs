//! The command line's language (1.22.3): the names and short forms of its commands in German and
//! English, the suggestions while typing, and reading points, lengths and angles.

use crate::commands::{self, COMMANDS};
use crate::shapes::P;
use crate::{Lang, cmdhelp, tr};

/// A command with its own names in the line: names and short forms, the main one first.
pub(crate) struct Word {
    pub(crate) id: &'static str,
    pub(crate) de: &'static [&'static str],
    pub(crate) de_short: &'static [&'static str],
    pub(crate) en: &'static [&'static str],
    pub(crate) en_short: &'static [&'static str],
}

const fn w(
    id: &'static str,
    de: &'static [&'static str],
    de_short: &'static [&'static str],
    en: &'static [&'static str],
    en_short: &'static [&'static str],
) -> Word {
    Word { id, de, de_short, en, en_short }
}

/// Drawing and CAD. Ids starting with `cmd.` exist in the line only.
pub(crate) const WORDS: &[Word] = &[
    w("draw.line", &["LINIE"], &["L"], &["LINE"], &["L"]),
    w("draw.polyline", &["PLINIE", "POLYLINIE"], &["PL"], &["PLINE", "POLYLINE"], &["PL"]),
    w("draw.rectangle", &["RECHTECK"], &["RE"], &["RECTANG", "RECTANGLE"], &["REC"]),
    w("cmd.circle", &["KREIS"], &["K"], &["CIRCLE"], &["C"]),
    w("draw.arc", &["BOGEN"], &["B"], &["ARC"], &["A"]),
    w("draw.ellipse", &["ELLIPSE"], &["EL"], &["ELLIPSE"], &["EL"]),
    w("tool.text", &["TEXT", "DTEXT"], &["T", "DT"], &["TEXT", "DTEXT"], &["T", "DT"]),
    w("cmd.move", &["VERSCHIEBEN", "SCHIEBEN"], &["S"], &["MOVE"], &["M"]),
    w("cmd.copy", &["KOPIEREN"], &["KO"], &["COPY"], &["CO", "CP"]),
    w("cmd.rotate", &["DREHEN"], &["DH"], &["ROTATE"], &["RO"]),
    w("cmd.mirror", &["SPIEGELN"], &["SP"], &["MIRROR"], &["MI"]),
    w("cmd.scale", &["SKALIEREN", "VARIA"], &["V", "SK"], &["SCALE"], &["SC"]),
    w("edit.delete", &["LÖSCHEN"], &["LÖ"], &["ERASE", "DELETE"], &["E"]),
    w("cad.parallel", &["VERSETZEN", "VERSETZ"], &["VS"], &["OFFSET"], &["O"]),
    w("cad.trim", &["STUTZEN"], &["SU"], &["TRIM"], &["TR"]),
    w("cad.extend", &["DEHNEN"], &["DE"], &["EXTEND"], &["EX"]),
    w("cad.round", &["ABRUNDEN"], &["AB"], &["FILLET"], &["F"]),
    w("cad.bevel", &["FASEN", "FASE"], &["FA"], &["CHAMFER"], &["CHA"]),
    w("ops.join", &["VERBINDEN"], &["VB"], &["JOIN"], &["J"]),
    w("dim.linear", &["BEMASSUNG", "BEMLINEAR"], &["BEM", "BLI"], &["DIMLINEAR"], &["DIM", "DLI"]),
    w("dim.aligned", &["BEMAUSGERICHTET", "BEMAUSG"], &["BAU"], &["DIMALIGNED"], &["DAL"]),
    w("dim.angle", &["BEMWINKEL"], &["BWI"], &["DIMANGULAR"], &["DAN"]),
    w("dim.radius", &["BEMRADIUS"], &["BRA"], &["DIMRADIUS"], &["DRA"]),
    w("dim.diameter", &["BEMDURCHMESSER", "BEMDURCHM"], &["BDU"], &["DIMDIAMETER"], &["DDI"]),
    w("dim.chain", &["BEMWEITER", "BEMKETTE"], &["BWE"], &["DIMCONTINUE"], &["DCO"]),
    w("dim.baseline", &["BEMBASISLINIE", "BEMBASISL"], &["BBA"], &["DIMBASELINE"], &["DBA"]),
    w("cline.two_points", &["KONSTRUKTIONSLINIE", "KLINIE"], &["KL"], &["XLINE"], &["XL"]),
    w("shape.array", &["REIHE"], &["RH"], &["ARRAY"], &["AR"]),
    w("shape.group", &["GRUPPE"], &["G"], &["GROUP"], &["G"]),
    w("cmd.zoom", &["ZOOM"], &["Z"], &["ZOOM"], &["Z"]),
    w("edit.undo", &["ZURÜCK", "RÜCKGÄNGIG"], &["ZU"], &["UNDO"], &["U"]),
    w("edit.redo", &["WIEDERHOLEN"], &["WI"], &["REDO"], &[]),
];

/// What the commands of the line itself do.
const OWN_HELP: &[(&str, &str, &str)] = &[
    ("cmd.circle", "Zeichnet einen Kreis aus Mittelpunkt und Radius oder Durchmesser.", "Draws a circle from its centre and radius or diameter."),
    (
        "cmd.move",
        "Verschiebt die markierten Shapes von einem Basispunkt zu einem Zielpunkt.",
        "Moves the selected shapes from a base point to a target point.",
    ),
    ("cmd.copy", "Kopiert die markierten Shapes, zu beliebig vielen Zielpunkten.", "Copies the selected shapes, to any number of target points."),
    (
        "cmd.rotate",
        "Dreht die markierten Shapes um einen Punkt, auf Wunsch als Kopie.",
        "Rotates the selected shapes about a point, as a copy if wanted.",
    ),
    (
        "cmd.mirror",
        "Spiegelt die markierten Shapes an einer Achse durch zwei Punkte.",
        "Mirrors the selected shapes across an axis through two points.",
    ),
    (
        "cmd.scale",
        "Vergrößert oder verkleinert die markierten Shapes von einem Basispunkt aus.",
        "Enlarges or reduces the selected shapes from a base point.",
    ),
    (
        "cmd.zoom",
        "Zeigt die ganze Seite, ihre Breite, einen Ausschnitt oder einen Prozentwert.",
        "Shows the whole page, its width, a window or a percentage.",
    ),
];

/// Lower case, without umlauts and marks, for comparing.
fn norm(s: &str) -> String {
    let mut out = String::new();
    for c in s.trim().trim_start_matches(['_', '.', '\'']).trim_end_matches(['…', '.']).trim().chars().flat_map(char::to_lowercase) {
        match c {
            'ä' => out.push_str("ae"),
            'ö' => out.push_str("oe"),
            'ü' => out.push_str("ue"),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    out
}

impl Word {
    pub(crate) fn names(&self, lang: Lang) -> &'static [&'static str] {
        if lang == Lang::De { self.de } else { self.en }
    }

    pub(crate) fn shorts(&self, lang: Lang) -> &'static [&'static str] {
        if lang == Lang::De { self.de_short } else { self.en_short }
    }
}

fn other(lang: Lang) -> Lang {
    if lang == Lang::De { Lang::En } else { Lang::De }
}

/// The name of a command to show.
pub(crate) fn name(lang: Lang, id: &str) -> String {
    match WORDS.iter().find(|w| w.id == id).and_then(|w| w.names(lang).first()) {
        Some(n) => (*n).to_string(),
        None => tr(lang, id).trim_end_matches('…').to_string(),
    }
}

/// One sentence about a command.
pub(crate) fn help(lang: Lang, id: &str) -> &'static str {
    match OWN_HELP.iter().find(|h| h.0 == id) {
        Some(h) if lang == Lang::De => h.1,
        Some(h) => h.2,
        None => cmdhelp::describe(lang, id),
    }
}

/// The program's other commands: by their names in menus. One called like a command of the line
/// (Kopieren, for the clipboard) has its key and button.
fn others(lang: Lang) -> impl Iterator<Item = (&'static str, String, String)> {
    COMMANDS
        .iter()
        .filter(|c| commands::is_active(c.id) && c.id != "cmdline.focus" && !WORDS.iter().any(|w| w.id == c.id))
        .map(move |c| (c.id, norm(tr(lang, c.id)), norm(tr(other(lang), c.id))))
        .filter(move |(_, a, _)| !a.is_empty() && !WORDS.iter().any(|w| w.names(lang).iter().any(|n| norm(n) == *a)))
}

/// The command exactly called `text`: the names and short forms of `lang` win over the other
/// language's.
pub(crate) fn exact(lang: Lang, text: &str) -> Option<&'static str> {
    let t = norm(text);
    if t.is_empty() {
        return None;
    }
    let find = |list: &dyn Fn(&Word) -> &'static [&'static str]| WORDS.iter().find(|w| list(w).iter().any(|n| norm(n) == t)).map(|w| w.id);
    let o = other(lang);
    find(&|w| w.names(lang))
        .or_else(|| find(&|w| w.shorts(lang)))
        .or_else(|| find(&|w| w.names(o)))
        .or_else(|| find(&|w| w.shorts(o)))
        .or_else(|| others(lang).find(|(_, a, _)| *a == t).map(|x| x.0))
        .or_else(|| others(lang).find(|(_, _, b)| *b == t).map(|x| x.0))
}

/// A suggestion.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    pub(crate) id: &'static str,
    pub(crate) name: String,
    pub(crate) short: String,
}

/// The commands `text` may mean, the likeliest first.
pub(crate) fn hits(lang: Lang, text: &str, max: usize) -> Vec<Hit> {
    let t = norm(text);
    if t.is_empty() {
        return Vec::new();
    }
    let o = other(lang);
    let mut out: Vec<(u8, Hit)> = Vec::new();
    let first = exact(lang, text);
    for w in WORDS {
        // Shown under the name that fits what is typed.
        let begins = |l: Lang| w.names(l).iter().find(|n| norm(n).starts_with(&t)).map(|n| (*n, l));
        let short = |l: Lang| w.shorts(l).iter().any(|n| norm(n).starts_with(&t)).then(|| w.names(l).first().map(|n| (*n, l))).flatten();
        let found = begins(lang)
            .map(|n| (1, n))
            .or_else(|| short(lang).map(|n| (2, n)))
            .or_else(|| begins(o).map(|n| (3, n)))
            .or_else(|| short(o).map(|n| (3, n)));
        if let Some((rank, (n, l))) = found {
            let rank = if first == Some(w.id) { 0 } else { rank };
            out.push((rank, Hit { id: w.id, name: n.to_string(), short: w.shorts(l).first().copied().unwrap_or_default().to_string() }));
        }
    }
    for (id, a, b) in others(lang) {
        let rank = match () {
            () if first == Some(id) => 0,
            () if a.starts_with(&t) => 4,
            () if b.starts_with(&t) => 5,
            () if t.chars().count() >= 3 && (a.contains(&t) || b.contains(&t)) => 6,
            () => continue,
        };
        out.push((rank, Hit { id, name: name(lang, id), short: String::new() }));
    }
    out.sort_by_key(|h| h.0);
    out.truncate(max);
    out.into_iter().map(|h| h.1).collect()
}

/// A number as typed: `mm` of its unit when one was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Num {
    pub(crate) v: f64,
    pub(crate) mm: Option<f64>,
}

/// What was typed for a point or a value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Entry {
    /// `100;50`, `@10;0`.
    Xy { rel: bool, x: Num, y: Num },
    /// `50<45`, `@50<45`.
    Polar { rel: bool, len: Num, angle: f64 },
    /// `<45`.
    Angle(f64),
    /// `500`, `1,2 m`.
    One(Num),
}

/// The numbers of `text` with their units, one after the other. In English a comma parts them.
pub(crate) fn numbers(text: &str, german: bool) -> Option<Vec<Num>> {
    let c: Vec<char> = text.trim().chars().collect();
    let mut out: Vec<Num> = Vec::new();
    let mut i = 0;
    // A separator needs a number behind it.
    let mut open = false;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch == ';' || (ch == ',' && !german) {
            if open || out.is_empty() {
                return None;
            }
            open = true;
            i += 1;
        } else if ch.is_ascii_digit() || matches!(ch, '+' | '-' | '−' | '.' | ',') {
            let from = i;
            i += 1;
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.' || (german && c[i] == ',')) {
                i += 1;
            }
            let t: String = c[from..i]
                .iter()
                .map(|x| {
                    if *x == ',' {
                        '.'
                    } else if *x == '−' {
                        '-'
                    } else {
                        *x
                    }
                })
                .collect();
            let v: f64 = t.parse().ok()?;
            if !v.is_finite() || v.abs() > 1e9 {
                return None;
            }
            out.push(Num { v, mm: None });
            open = false;
        } else {
            let from = i;
            while i < c.len() && (c[i].is_alphabetic() || matches!(c[i], '"' | '°' | '%')) {
                i += 1;
            }
            let t: String = c[from..i].iter().collect::<String>().to_lowercase();
            let mm = match t.as_str() {
                "°" | "%" => None,
                "mm" => Some(1.0),
                "cm" => Some(10.0),
                "m" => Some(1000.0),
                "in" | "\"" | "zoll" => Some(25.4),
                _ => return None,
            };
            let last = out.last_mut().filter(|n| n.mm.is_none() && !open)?;
            last.mm = mm;
        }
    }
    (!open && !out.is_empty()).then_some(out)
}

/// Read a point, direction or number.
pub(crate) fn entry(text: &str, german: bool) -> Option<Entry> {
    let t = text.trim();
    let (rel, t) = match t.strip_prefix('@') {
        Some(r) => (true, r),
        None => (false, t),
    };
    if let Some((len, angle)) = t.split_once('<') {
        let [Num { v: angle, mm: None }] = *numbers(angle, german)?.as_slice() else { return None };
        if len.trim().is_empty() {
            return (!rel).then_some(Entry::Angle(angle));
        }
        let [len] = *numbers(len, german)?.as_slice() else { return None };
        return Some(Entry::Polar { rel, len, angle });
    }
    match *numbers(t, german)?.as_slice() {
        [x, y] => Some(Entry::Xy { rel, x, y }),
        [one] if !rel => Some(Entry::One(one)),
        _ => None,
    }
}

/// `p`, `len` further on in direction `angle` (degrees).
pub(crate) fn along(p: P, len: f64, angle: f64) -> P {
    // Exact for the directions that are exact.
    let q = angle.rem_euclid(360.0);
    let (s, c) = match q {
        q if q == 0.0 => (0.0, 1.0),
        q if q == 90.0 => (1.0, 0.0),
        q if q == 180.0 => (0.0, -1.0),
        q if q == 270.0 => (-1.0, 0.0),
        q => q.to_radians().sin_cos(),
    };
    (p.0 + len * c, p.1 + len * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_name_twice_in_a_language() {
        for lang in [Lang::De, Lang::En] {
            let mut all: Vec<String> = WORDS.iter().flat_map(|w| w.names(lang).iter().chain(w.shorts(lang))).map(|n| norm(n)).collect();
            let n = all.len();
            all.sort();
            all.dedup();
            assert_eq!(all.len(), n);
        }
        for w in WORDS {
            assert!(w.id.starts_with("cmd.") || (commands::find(w.id).is_some() && commands::is_active(w.id)), "{}", w.id);
            assert!(!help(Lang::De, w.id).is_empty() && !help(Lang::En, w.id).is_empty(), "{}", w.id);
        }
    }

    #[test]
    fn names_and_short_forms() {
        let de = |t: &str| exact(Lang::De, t);
        assert_eq!([de("linie"), de("LINE"), de("_line"), de("l")], [Some("draw.line"); 4]);
        assert_eq!([de("löschen"), de("LOESCHEN"), de("e"), de("Lö")], [Some("edit.delete"); 4]);
        // S is Schieben in German; in English nothing is called so, but the German form still counts.
        assert_eq!([de("s"), exact(Lang::En, "s"), exact(Lang::En, "m")], [Some("cmd.move"); 3]);
        // DE: German Dehnen. B: Bogen in both, C: only English.
        assert_eq!((de("de"), de("b"), de("c"), de("k")), (Some("cad.extend"), Some("draw.arc"), Some("cmd.circle"), Some("cmd.circle")));
        assert_eq!((de("Seite einrichten"), de("page setup")), (Some("file.page_setup"), Some("file.page_setup")));
        assert_eq!((de("kopieren"), de("100;50"), de("")), (Some("cmd.copy"), None, None));
    }

    #[test]
    fn suggestions() {
        let v = hits(Lang::De, "li", 8);
        assert_eq!(v[0], Hit { id: "draw.line", name: "LINIE".into(), short: "L".into() });
        assert!(v.len() <= 8);
        assert_eq!(hits(Lang::De, "ver", 8).iter().filter(|h| ["cmd.move", "cad.parallel", "ops.join"].contains(&h.id)).count(), 3);
        assert!(hits(Lang::De, "raster", 8).iter().any(|h| h.id == "view.grid"));
        // An exact short form comes first, whatever begins like it.
        assert_eq!(hits(Lang::De, "de", 8)[0].id, "cad.extend");
        assert!(hits(Lang::De, "xyzzy", 8).is_empty());
    }

    #[test]
    fn points_lengths_and_angles() {
        let n = |v: f64| Num { v, mm: None };
        let e = |t: &str| entry(t, true);
        assert_eq!(e("100;50"), Some(Entry::Xy { rel: false, x: n(100.0), y: n(50.0) }));
        assert_eq!(e("@ 10,5 ; -3"), Some(Entry::Xy { rel: true, x: n(10.5), y: n(-3.0) }));
        assert_eq!(e("@50<45"), Some(Entry::Polar { rel: true, len: n(50.0), angle: 45.0 }));
        assert_eq!(e("<-22,5°"), Some(Entry::Angle(-22.5)));
        assert_eq!(e("1,2 m"), Some(Entry::One(Num { v: 1.2, mm: Some(1000.0) })));
        assert_eq!(e("1,2m;30cm"), Some(Entry::Xy { rel: false, x: Num { v: 1.2, mm: Some(1000.0) }, y: Num { v: 30.0, mm: Some(10.0) } }));
        assert_eq!(e("100,50"), Some(Entry::One(n(100.5))), "the comma is the decimal comma");
        assert_eq!(entry("100,50", false), Some(Entry::Xy { rel: false, x: n(100.0), y: n(50.0) }));
        assert_eq!(e("150 %"), Some(Entry::One(n(150.0))));
        for bad in ["", "abc", "100;", ";5", "1;2;3", "@5", "5<", "1..2", "5 xy", "@<45", "1e400"] {
            assert_eq!(e(bad), None, "{bad}");
        }
    }

    #[test]
    fn exact_directions() {
        assert_eq!(along((10.0, 10.0), 5.0, 90.0), (10.0, 15.0));
        assert_eq!(along((10.0, 10.0), 5.0, -90.0), (10.0, 5.0));
    }
}
