//! The built-in word lists: finite state sets (`fst`), read in place from the program.

use std::sync::OnceLock;

use fst::raw::{CompiledAddr, Fst};

use crate::Language;

/// A packed word list.
pub struct Dict {
    fst: Fst<&'static [u8]>,
    /// German builds compounds.
    pub german: bool,
}

/// Longest word looked up or corrected (characters).
pub const MAX_WORD: usize = 80;

/// The list of `lang`; `None` only when the packed list is damaged.
pub fn get(lang: Language) -> Option<&'static Dict> {
    static DE: OnceLock<Option<Dict>> = OnceLock::new();
    static GB: OnceLock<Option<Dict>> = OnceLock::new();
    static US: OnceLock<Option<Dict>> = OnceLock::new();
    let (cell, bytes): (_, &'static [u8]) = match lang {
        Language::German => (&DE, include_bytes!("../dict/de_DE.fst")),
        Language::British => (&GB, include_bytes!("../dict/en_GB.fst")),
        Language::American => (&US, include_bytes!("../dict/en_US.fst")),
    };
    cell.get_or_init(|| Fst::new(bytes).ok().map(|fst| Dict { fst, german: lang.is_german() })).as_ref()
}

/// `w` with a capital first letter.
pub fn capital(w: &str) -> String {
    let mut c = w.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

impl Dict {
    /// Whether the list has exactly this word.
    pub fn has(&self, w: &str) -> bool {
        self.fst.contains_key(w)
    }

    /// Words like `w`, the nearest first, at most `n`.
    pub fn suggest(&self, w: &str, n: usize) -> Vec<String> {
        self.like(w, n).into_iter().map(|(_, x)| x).collect()
    }

    /// Words like `w` with how far they are (10 for each slip and a little more), at most `n`.
    pub fn like(&self, w: &str, n: usize) -> Vec<(u32, String)> {
        let word: Vec<char> = w.chars().collect();
        if word.is_empty() || word.len() > MAX_WORD {
            return Vec::new();
        }
        let upper = word.first().is_some_and(|c| c.is_uppercase());
        let all_caps = word.len() > 1 && word.iter().all(|c| !c.is_lowercase());
        let mut found: Vec<(u32, String)> = Vec::new();
        // Umlauts written out, ß and ss: hardly a mistake, so these come first.
        if self.german {
            for (x, y) in [("ae", "ä"), ("oe", "ö"), ("ue", "ü"), ("ss", "ß"), ("ß", "ss"), ("Ae", "Ä"), ("Oe", "Ö"), ("Ue", "Ü")] {
                if w.contains(x) {
                    let v = w.replace(x, y);
                    if self.has(&v) || (upper && self.has(&v.to_lowercase())) {
                        found.push((1, v));
                    }
                }
            }
        }
        let far = if word.len() <= 4 { 1 } else { 2 };
        let low: Vec<char> = word.iter().map(|c| lower(*c)).collect();
        let mut walk = Walk { fst: &self.fst, word: &low, far, out: Vec::new(), key: Vec::new(), steps: 0 };
        let first: Vec<u8> = (0..=low.len()).map(|i| i.min(200) as u8).collect();
        walk.go(self.fst.root().addr(), &mut Vec::new(), &[], &first, None);
        for (d, cand) in walk.out {
            let mut c: String = cand.iter().collect();
            if cand == word {
                continue;
            }
            // The same letter at the start and the same length are likelier.
            let start = u32::from(cand.first().map(|c| lower(*c)) != low.first().copied());
            let len = u32::from(cand.len() != word.len());
            let ends = u32::from(cand.last().map(|c| lower(*c)) != low.last().copied());
            if all_caps {
                c = c.to_uppercase();
            } else if upper {
                c = capital(&c);
            }
            found.push((u32::from(d) * 10 + start * 4 + ends * 2 + len, c));
        }
        found.sort();
        let mut v: Vec<(u32, String)> = Vec::new();
        for (d, c) in found {
            if c != w && !v.iter().any(|(_, x)| *x == c) {
                v.push((d, c));
                if v.len() >= n {
                    break;
                }
            }
        }
        v
    }

    /// Whether a listed word is one slip away from `w`: a letter missing, too many or two swapped
    /// (capitals do not count). A word that only goes on or ends sooner does not count:
    /// "Kabelplan" is no slip for "Kabelplane".
    pub fn one_off(&self, w: &str) -> bool {
        let low: Vec<char> = w.chars().map(lower).collect();
        let mut walk = Walk { fst: &self.fst, word: &low, far: 1, out: Vec::new(), key: Vec::new(), steps: 0 };
        let first: Vec<u8> = (0..=low.len()).map(|i| i.min(200) as u8).collect();
        walk.go(self.fst.root().addr(), &mut Vec::new(), &[], &first, None);
        walk.out.iter().any(|(d, k)| {
            let k: Vec<char> = k.iter().map(|c| lower(*c)).collect();
            // Another letter in the same place makes too many real compounds suspicious
            // ("Kabelhaus" for "Kabeljaus"); swapped letters stay slips.
            let swapped = || {
                let (mut x, mut y) = (k.clone(), low.clone());
                x.sort_unstable();
                y.sort_unstable();
                x == y
            };
            *d > 0 && !k.starts_with(&low) && !low.starts_with(&k) && (k.len() != low.len() || swapped())
        })
    }
}

fn lower(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Walking the list for words within `far` slips of `word` (optimal string alignment).
struct Walk<'a> {
    fst: &'a Fst<&'static [u8]>,
    word: &'a [char],
    far: u8,
    out: Vec<(u8, Vec<char>)>,
    key: Vec<char>,
    steps: u32,
}

impl Walk<'_> {
    /// At node `addr` after the letters in `key`; `part` holds the bytes of a letter begun.
    /// `row`: the distances of `key` to each start of the word; `before`: the row one letter back.
    fn go(&mut self, addr: CompiledAddr, part: &mut Vec<u8>, before: &[u8], row: &[u8], prev: Option<char>) {
        // Far more than any real word needs; a stop for odd input.
        self.steps += 1;
        if self.steps > 3_000_000 || self.out.len() > 400 || self.key.len() > crate::dict::MAX_WORD + 4 {
            return;
        }
        let node = self.fst.node(addr);
        if part.is_empty()
            && node.is_final()
            && let Some(d) = row.last()
            && *d <= self.far
        {
            self.out.push((*d, self.key.clone()));
        }
        for t in node.transitions() {
            part.push(t.inp);
            match std::str::from_utf8(part).ok().and_then(|s| s.chars().next()) {
                None => {
                    if part.len() < 4 {
                        self.go(t.addr, part, before, row, prev);
                    }
                }
                Some(c) => {
                    let l = lower(c);
                    let mut next = Vec::with_capacity(row.len());
                    next.push(row.first().map_or(1, |v| v.saturating_add(1)));
                    for (i, w) in self.word.iter().enumerate() {
                        let up = row.get(i + 1).copied().unwrap_or(200);
                        let diag = row.get(i).copied().unwrap_or(200);
                        let left = next.get(i).copied().unwrap_or(200);
                        let mut v = (diag + u8::from(*w != l)).min(up + 1).min(left + 1);
                        if i > 0 && prev == Some(*w) && self.word.get(i - 1) == Some(&l) {
                            v = v.min(before.get(i - 1).copied().unwrap_or(200).saturating_add(1));
                        }
                        next.push(v);
                    }
                    if next.iter().any(|v| *v <= self.far) {
                        let held = std::mem::take(part);
                        self.key.push(c);
                        self.go(t.addr, part, row, &next, Some(l));
                        self.key.pop();
                        *part = held;
                    }
                }
            }
            part.pop();
        }
    }
}
