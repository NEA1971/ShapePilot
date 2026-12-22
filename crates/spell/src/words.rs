//! Which words of a text are checked, and which of them are wrong.
//!
//! Not checked: web and mail addresses, file paths, names with `_`; on request words in capitals
//! (SCADA) and words with digits (S7). German compounds the list does not have ("Leittechnikraum")
//! count as right when they are made of listed words – unless a listed word is only one slip away,
//! which means a mistake rather than a new compound ("Vorgesetze" for "Vorgesetzte").

use crate::dict::{Dict, capital};
use crate::{Issue, Language};

/// What is left out, and the words that are always right.
pub struct Rules<'a> {
    /// Leave out words in capitals.
    pub skip_caps: bool,
    /// Leave out words with digits.
    pub skip_digits: bool,
    /// The user's and the drawing's own words.
    pub own: &'a dyn Fn(&str) -> bool,
}

/// Abbreviations written with a full stop.
const ABBR_DE: &[&str] = &[
    "Abb", "Abk", "Abm", "Abs", "Abt", "allg", "Anh", "Anl", "Anm", "Art", "Aufl", "Ausf", "Az", "Bd", "Bem", "bes", "best", "Best", "Bez", "Bhf", "bzgl", "bzw", "ca", "dgl", "Dipl", "Dr", "einschl", "elektr", "entspr", "etc",
    "evtl", "exkl", "Fa", "ff", "Fig", "geb", "gem", "gepr", "Ges", "gez", "ggf", "ggfs", "Hbf", "Hr", "Fr", "Hrsg", "inkl", "Ing", "insb", "Kap", "Kfm", "lfd", "Lfd", "lt", "max", "mech", "mind", "min", "Mio", "mod", "Mrd", "Nr", "Nrn", "OG",
    "Pkt", "Pos", "Prof", "red", "Ref", "Rev", "s", "sog", "Std", "Stk", "Str", "Tab", "tägl", "techn", "Tel", "Temp", "u", "usw", "vgl", "Vers", "Ver", "Verf", "vgl", "vorh", "vsl", "Wdh", "z", "zzgl", "Zl", "Zchn", "Zeichn", "zul",
];
const ABBR_EN: &[&str] = &[
    "Abbr", "abbr", "approx", "Appr", "appr", "Approx", "Apr", "Attn", "Aug", "Ave", "avg", "Chk", "Chkd", "chkd", "Co", "Corp", "cf", "Dec", "Dept", "dept", "Dia", "dia", "Doc", "doc", "Dr", "Drg", "Drwg", "Dwg", "dwg", "eg", "elec", "eq", "Eq", "esp", "est", "etc", "Feb",
    "Fig", "fig", "Figs", "ie", "Inc", "incl", "Jan", "Jr", "Ltd", "max", "Max", "mech", "min", "Min", "misc", "Misc", "Mr", "Mrs", "Ms", "Mt", "No", "Nos", "Nov", "Oct", "oth", "pos", "Pos", "Prof", "qty", "Qty", "ref", "Ref", "Rev", "rev", "Sec", "Sep", "Sr", "St", "std", "Std", "Tel", "temp", "Temp", "typ", "Typ", "Vers", "vers", "vol", "Vol", "vs", "yr",
];
/// Units; they are right in either language.
const UNITS: &[&str] = &[
    "mm", "cm", "dm", "km", "µm", "nm", "mg", "kg", "ms", "min", "kW", "MW", "kV", "mV", "mA", "kA", "kVA", "MVA", "kWh", "Hz", "kHz", "MHz", "GHz", "kbit", "Mbit", "Gbit", "kB", "MB", "GB", "TB", "bar", "mbar", "kN", "Nm", "ml", "dB", "lx", "lm", "rpm", "Pa", "kPa", "MPa", "Ω", "kΩ",
];

/// A word of the text: characters `a..b`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    pub a: usize,
    pub b: usize,
    pub text: String,
    /// A full stop follows at once.
    pub stop: bool,
    /// A hyphen follows (the start of a compound: "Ein-/Ausgang").
    pub hyphen: bool,
    /// A hyphen stands before it.
    pub behind: bool,
}

fn apostrophe(c: char) -> bool {
    matches!(c, '\'' | '’')
}

/// The words of `text` that are to be checked (without the choices in [`Rules`] but digits).
pub fn words(text: &str, skip_digits: bool) -> Vec<Word> {
    let c: Vec<char> = text.chars().collect();
    let at = |i: usize| c.get(i).copied();
    let mut v = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if at(i).is_some_and(char::is_whitespace) {
            i += 1;
            continue;
        }
        let start = i;
        while i < c.len() && !at(i).is_some_and(char::is_whitespace) {
            i += 1;
        }
        let chunk: String = c.get(start..i).unwrap_or(&[]).iter().collect();
        let low = chunk.to_lowercase();
        if chunk.contains(['@', '_', '\\']) || low.contains("://") || low.contains("www.") || inner_dots(&low) {
            continue;
        }
        let mut k = start;
        while k < i {
            if !at(k).is_some_and(char::is_alphanumeric) {
                k += 1;
                continue;
            }
            let a = k;
            let mut digits = false;
            while k < i {
                match at(k) {
                    Some(x) if x.is_alphanumeric() => digits |= x.is_numeric(),
                    Some(x) if x == '\u{ad}' => {}
                    Some(x) if apostrophe(x) && at(k + 1).is_some_and(|n| k + 1 < i && n.is_alphabetic()) => {}
                    _ => break,
                }
                k += 1;
            }
            let push = |a: usize, b: usize, v: &mut Vec<Word>| {
                let text: String = c.get(a..b).unwrap_or(&[]).iter().filter(|x| **x != '\u{ad}').map(|x| if *x == '’' { '\'' } else { *x }).collect();
                v.push(Word { a, b, text, stop: at(b) == Some('.'), hyphen: at(b) == Some('-'), behind: a > 0 && at(a - 1) == Some('-') });
            };
            if !digits {
                push(a, k, &mut v);
            } else if !skip_digits {
                // Only the letters: "Schrank3" is checked as "Schrank".
                let mut p = a;
                while p < k {
                    let q = p;
                    while p < k && !at(p).is_some_and(char::is_numeric) {
                        p += 1;
                    }
                    if p - q > 2 {
                        push(q, p, &mut v);
                    }
                    p += 1;
                }
            }
        }
    }
    v
}

/// A name with dots inside, as files and hosts have ("plan.vsdx", "nas.local"): letters on both
/// sides, at least two each. "z.B." and "Ende.Neuer" (a missing space, both sides words) are not.
fn inner_dots(chunk: &str) -> bool {
    let t = chunk.trim_matches(|c: char| !c.is_alphanumeric());
    let parts: Vec<&str> = t.split('.').collect();
    let Some(last) = parts.last() else { return false };
    parts.len() > 1
        && (2..=5).contains(&last.chars().count())
        && last.chars().all(|c| c.is_ascii_alphanumeric())
        && parts.iter().all(|p| p.chars().count() >= 2)
}

/// The mistakes in `text`.
pub fn check(text: &str, lang: Language, rules: &Rules) -> Vec<Issue> {
    let Some(d) = crate::dict::get(lang) else { return Vec::new() };
    words(text, rules.skip_digits)
        .into_iter()
        .filter(|w| !right(d, w, rules))
        .map(|w| Issue { a: w.a, b: w.b, grammar: false, message: String::new(), better: Vec::new() })
        .collect()
}

fn right(d: &Dict, w: &Word, rules: &Rules) -> bool {
    let t = w.text.as_str();
    let n = t.chars().count();
    if n < 2 || n > crate::dict::MAX_WORD || (rules.own)(t) || UNITS.contains(&t) {
        return true;
    }
    // Another script (Greek, Cyrillic …) is not this language's business.
    if t.chars().any(|c| c.is_alphabetic() && !is_latin(c)) {
        return true;
    }
    let caps = t.chars().filter(|c| c.is_uppercase()).count();
    let small = t.chars().filter(|c| c.is_lowercase()).count();
    if small == 0 && caps > 0 {
        if rules.skip_caps {
            return true;
        }
        let low = t.to_lowercase();
        return known(d, &low, w) || known(d, &capital(&low), w);
    }
    let first_up = t.chars().next().is_some_and(char::is_uppercase);
    if caps > usize::from(first_up) {
        // Capitals inside: "HAus" is a slip, "WiFi", "PLCs" and "kVA" are names.
        let plain = capital(&t.to_lowercase());
        return d.has(t) || !(d.has(&plain) || d.has(&plain.to_lowercase()));
    }
    known(d, t, w)
}

fn is_latin(c: char) -> bool {
    matches!(c as u32, 0x41..=0x5A | 0x61..=0x7A | 0xAA..=0x24F | 0x1E00..=0x1EFF)
}

/// A word in ordinary letters (at most the first a capital).
fn known(d: &Dict, t: &str, w: &Word) -> bool {
    let low = t.to_lowercase();
    if d.has(t) || (t != low && d.has(&low)) {
        return true;
    }
    if w.stop && (if d.german { ABBR_DE } else { ABBR_EN }).contains(&t) {
        return true;
    }
    if !d.german {
        // "station's": the word without its ending.
        return t.strip_suffix("'s").or_else(|| t.strip_suffix('\'')).is_some_and(|x| d.has(x) || d.has(&x.to_lowercase()));
    }
    // After a hyphen or before one, a part of a compound: "Ein-/Ausgang", "Leitungs-".
    if w.hyphen && first_part(d, &low) {
        return true;
    }
    if w.behind && (noun(d, &low) || compound(d, &low, true, 3)) {
        return true;
    }
    let up = t.chars().next().is_some_and(char::is_uppercase);
    compound(d, &low, up, 3) && !d.one_off(t)
}

/// `low` as a noun. The list leaves out nouns that are other words too, in small letters: "Plan"
/// (its genitive "Plans" tells) and "Weichen" (the plural of "Weiche").
fn noun(d: &Dict, low: &str) -> bool {
    let n = capital(low);
    d.has(&n) || (d.has(low) && (d.has(&format!("{n}s")) || d.has(&format!("{n}es")) || (low.ends_with("en") && n.strip_suffix('n').is_some_and(|x| d.has(x)))))
}

/// `low` as the first part of a compound: a noun, a noun with its s, or the stem of a verb.
fn first_part(d: &Dict, low: &str) -> bool {
    let n = low.chars().count();
    if n < 3 {
        return false;
    }
    noun(d, low)
        || capital(low).strip_suffix('s').is_some_and(|x| ["ung", "heit", "keit", "ion", "tät", "schaft", "ing"].iter().any(|e| x.ends_with(e)) && d.has(x))
        || (n >= 4 && d.has(&format!("{low}en")) && !d.has(low))
}

/// Whether `low` is made of at most `parts` listed words; `to_noun`: it ends in a noun.
fn compound(d: &Dict, low: &str, to_noun: bool, parts: u32) -> bool {
    if parts < 2 {
        return false;
    }
    let cut: Vec<usize> = low.char_indices().map(|(i, _)| i).collect();
    let n = cut.len();
    // The longest first part first; every part has at least four letters.
    (4..n.saturating_sub(3)).rev().any(|k| {
        let Some((a, b)) = cut.get(k).and_then(|i| low.split_at_checked(*i)) else { return false };
        if !first_part(d, a) {
            return false;
        }
        let end = if to_noun { noun(d, b) } else { n - k >= 6 && d.has(b) };
        end || compound(d, b, to_noun, parts - 1)
    })
}

/// Better words for `word` in `lang`, the nearest first. A compound with a slip in one part gets
/// that part corrected.
pub fn suggest(word: &str, lang: Language, n: usize) -> Vec<String> {
    let Some(d) = crate::dict::get(lang) else { return Vec::new() };
    let word = &word.replace('’', "'");
    let near = d.like(word, n);
    let one = near.iter().filter(|(x, _)| *x < 20).count();
    let mut v: Vec<String> = near.into_iter().map(|(_, x)| x).collect();
    // "HAus", "haus".
    let plain = word.to_lowercase();
    for c in [capital(&plain), plain.clone()] {
        if d.has(&c) && c != *word {
            v.retain(|x| *x != c);
            v.insert(0, c);
        }
    }
    if d.german {
        let up = word.chars().next().is_some_and(char::is_uppercase);
        let made = mended(d, &plain, up);
        // Behind the listed words one slip away, before those two slips away.
        v.splice(one..one, made.into_iter().take(3));
    }
    let mut seen = Vec::new();
    v.retain(|x| {
        let new = !seen.contains(x);
        seen.push(x.clone());
        new
    });
    v.truncate(n);
    v
}

/// Compounds from `low` with one slip in one of its two parts put right.
fn mended(d: &Dict, low: &str, up: bool) -> Vec<String> {
    let cut: Vec<usize> = low.char_indices().map(|(i, _)| i).collect();
    let mut v: Vec<(u32, String)> = Vec::new();
    let whole = |a: &str, b: &str| {
        let j = format!("{}{}", a.to_lowercase(), b.to_lowercase());
        if up { capital(&j) } else { j }
    };
    for k in (4..cut.len().saturating_sub(3)).rev() {
        let Some((a, b)) = cut.get(k).and_then(|i| low.split_at_checked(*i)) else { continue };
        if if up { noun(d, b) } else { d.has(b) } {
            for (x, c) in d.like(&capital(a), 4) {
                // "Heizngs" is near "Heizung"; the compound keeps its s.
                let c = c.to_lowercase();
                let with_s = format!("{c}s");
                let c = if a.ends_with('s') && !c.ends_with('s') && first_part(d, &with_s) { with_s } else { c };
                if x < 20 && first_part(d, &c) {
                    v.push((x, whole(&c, b)));
                }
            }
        } else if first_part(d, a) {
            v.extend(d.like(&capital(b), 3).into_iter().filter(|(x, c)| *x < 20 && noun(d, &c.to_lowercase())).map(|(x, c)| (x, whole(a, &c))));
        }
    }
    v.sort();
    v.into_iter().map(|(_, x)| x).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wrong(t: &str, l: Language) -> Vec<String> {
        let own = |w: &str| w == "Siemens";
        let c: Vec<char> = t.chars().collect();
        check(t, l, &Rules { skip_caps: true, skip_digits: true, own: &own }).into_iter().map(|i| c[i.a..i.b].iter().collect()).collect()
    }

    #[test]
    fn german_texts() {
        let ok = "Der Schaltschrank steht im Leittechnikraum. Übersichtsplan SCADA S7-1500, z.B. für die Signalanlage bzw. das Stellwerk usw.\nEin-/Ausgang, E-Mail an a.b@c.de, plan_neu.vsdx, Leitungs- und Kabelplan, 5 kV, WiFi, PLCs, Siemens";
        assert_eq!(wrong(ok, Language::German), Vec::<String>::new());
        assert_eq!(wrong("Der Schaltschrnak im leittechnikraum, HAus und schrank, Vorgesetze", Language::German), ["Schaltschrnak", "leittechnikraum", "HAus", "schrank", "Vorgesetze"]);
    }

    #[test]
    fn english_texts() {
        assert_eq!(wrong("The station's control centre (approx. 5 m) isn't organised, don’t", Language::British), Vec::<String>::new());
        assert_eq!(wrong("control centre colour recieve", Language::American), ["centre", "colour", "recieve"]);
        assert_eq!(wrong("control center color", Language::British), ["center", "color"]);
    }

    #[test]
    fn suggestions() {
        let s = |w: &str, l| suggest(w, l, 5);
        assert_eq!(s("Schaltschrnak", Language::German).first().map(String::as_str), Some("Schaltschrank"));
        assert_eq!(s("haus", Language::German).first().map(String::as_str), Some("Haus"));
        assert!(s("Strasse", Language::German).contains(&"Straße".to_string()));
        assert!(s("Uebersicht", Language::German).contains(&"Übersicht".to_string()));
        assert!(s("Leitechnikraum", Language::German).contains(&"Leittechnikraum".to_string()), "{:?}", s("Leitechnikraum", Language::German));
        assert_eq!(s("recieve", Language::British).first().map(String::as_str), Some("receive"));
        assert!(s("", Language::German).is_empty());
    }

    #[test]
    fn positions_are_characters() {
        let i = check("Größe öö Fehlre", Language::German, &Rules { skip_caps: true, skip_digits: true, own: &|_| false });
        assert_eq!(i.last().map(|i| (i.a, i.b)), Some((9, 15)));
    }
}
