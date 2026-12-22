//! LanguageTool: what is sent to a server and what comes back. The network itself is the caller's
//! ([`Post`]), so this can be tested without one.
//!
//! Several texts go in one request, a blank line between them. Only the texts and the language
//! are sent – no file names, no shape data.

use serde::Deserialize;

use crate::{Issue, Language};

/// Most characters in one request (the free public service takes 20 KB).
const MAX_REQUEST: usize = 15_000;
/// Between two texts.
const GAP: &str = "\n\n";
/// Checks that only disturb in the short texts of a drawing: labels do not start with a capital
/// or end with a full stop.
const OFF_RULES: &str = "UPPERCASE_SENTENCE_START,WHITESPACE_RULE,CONSECUTIVE_SPACES,PUNCTUATION_PARAGRAPH_END,PUNCTUATION_PARAGRAPH_END2,DE_CASE_START,SENTENCE_WHITESPACE";
const OFF_CATEGORIES: &str = "TYPOGRAPHY,STYLE,REDUNDANCY,COLLOQUIALISMS";

/// How to reach a server.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Server {
    pub address: String,
    /// Only for a paid account at languagetool.org.
    pub user: String,
    pub key: String,
}

/// Sends a form to an address and gives the answer's text.
pub type Post<'a> = &'a dyn Fn(&str, &[(String, String)]) -> Result<String, String>;

impl Server {
    pub fn is_set(&self) -> bool {
        self.base().is_some()
    }

    /// The address without what belongs to the interface: "nas:8081" → "http://nas:8081".
    fn base(&self) -> Option<String> {
        let a = self.address.trim().trim_end_matches('/');
        if a.is_empty() || a.contains(char::is_whitespace) {
            return None;
        }
        let a = if a.contains("://") { a.to_string() } else { format!("http://{a}") };
        if !(a.starts_with("http://") || a.starts_with("https://")) {
            return None;
        }
        let a = ["/v2/check", "/v2/languages", "/v2"].iter().find_map(|e| a.strip_suffix(e)).unwrap_or(&a).trim_end_matches('/').to_string();
        (!a.ends_with(':') && a.split("://").nth(1).is_some_and(|h| !h.is_empty())).then_some(a)
    }

    pub fn check_url(&self) -> Option<String> {
        self.base().map(|b| format!("{b}/v2/check"))
    }

    /// The host name of the address.
    pub fn host(&self) -> Option<String> {
        let b = self.base()?;
        let h = b.split("://").nth(1)?.split('/').next()?;
        let h = h.rsplit('@').next().unwrap_or(h);
        Some(if let Some(v6) = h.strip_prefix('[') {
            v6.split(']').next().unwrap_or(v6).to_string()
        } else {
            h.split(':').next().unwrap_or(h).to_lowercase()
        })
    }

    /// The free public service: no checks while typing there (its rules), only on request.
    pub fn is_public(&self) -> bool {
        self.key.trim().is_empty()
            && self.host().is_some_and(|h| ["languagetool.org", "languagetoolplus.com"].iter().any(|d| h == *d || h.ends_with(&format!(".{d}"))))
    }

    /// In the own network (the system proxy is not asked then).
    pub fn is_near(&self) -> bool {
        let Some(h) = self.host() else { return false };
        if let Ok(ip) = h.parse::<std::net::IpAddr>() {
            return match ip {
                std::net::IpAddr::V4(v) => v.is_private() || v.is_loopback() || v.is_link_local(),
                std::net::IpAddr::V6(v) => v.is_loopback() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80,
            };
        }
        !h.contains('.') || h.ends_with(".local") || h.ends_with(".fritz.box") || h.ends_with(".lan") || h.ends_with(".home.arpa")
    }

    fn form(&self, text: String, lang: Language) -> Vec<(String, String)> {
        let mut f = vec![
            ("text".to_string(), text),
            ("language".to_string(), lang.code().to_string()),
            ("disabledRules".to_string(), OFF_RULES.to_string()),
            ("disabledCategories".to_string(), OFF_CATEGORIES.to_string()),
        ];
        if !self.user.trim().is_empty() && !self.key.trim().is_empty() {
            f.push(("username".to_string(), self.user.trim().to_string()));
            f.push(("apiKey".to_string(), self.key.trim().to_string()));
        }
        f
    }
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    software: Software,
    matches: Vec<Match>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Software {
    name: String,
    version: String,
}

#[derive(Deserialize)]
struct Match {
    #[serde(default)]
    message: String,
    offset: usize,
    length: usize,
    #[serde(default)]
    replacements: Vec<Replacement>,
    #[serde(default)]
    rule: Rule,
}

#[derive(Deserialize)]
struct Replacement {
    #[serde(default)]
    value: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Rule {
    issue_type: String,
    category: Category,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Category {
    id: String,
}

fn answer(text: &str) -> Result<Answer, String> {
    serde_json::from_str(text).map_err(|_| "unreadable answer".to_string())
}

/// Ask the server for a short text; its name and version.
pub fn test(server: &Server, post: Post) -> Result<String, String> {
    let url = server.check_url().ok_or("no address")?;
    let a = answer(&post(&url, &server.form("Test".into(), Language::German))?)?;
    Ok(format!("{} {}", if a.software.name.is_empty() { "LanguageTool" } else { &a.software.name }, a.software.version).trim().to_string())
}

/// Check `texts` in `lang`; the mistakes of each text, in order.
pub fn check(server: &Server, texts: &[String], lang: Language, post: Post) -> Result<Vec<Vec<Issue>>, String> {
    let url = server.check_url().ok_or("no address")?;
    let mut out = Vec::with_capacity(texts.len());
    let mut from = 0;
    while from < texts.len() {
        // As many texts as fit; one that is too long alone is cut at the limit.
        let mut to = from;
        let mut size = 0;
        while let Some(t) = texts.get(to) {
            if to > from && size + t.len() > MAX_REQUEST {
                break;
            }
            size += t.len() + GAP.len();
            to += 1;
        }
        let part: Vec<String> = texts.get(from..to).unwrap_or(&[]).iter().map(|t| cut(t)).collect();
        let a = answer(&post(&url, &server.form(part.join(GAP), lang))?)?;
        out.extend(spread(&part, a.matches));
        from = to;
    }
    Ok(out)
}

fn cut(t: &str) -> String {
    let mut n = t.len().min(MAX_REQUEST);
    while !t.is_char_boundary(n) {
        n -= 1;
    }
    t.get(..n).unwrap_or(t).to_string()
}

/// Matches of the joined text given to its parts. LanguageTool counts UTF-16 units.
fn spread(part: &[String], matches: Vec<Match>) -> Vec<Vec<Issue>> {
    let units = |t: &str| t.chars().map(char::len_utf16).sum::<usize>();
    let mut starts = Vec::with_capacity(part.len());
    let mut at = 0;
    for t in part {
        starts.push(at);
        at += units(t) + units(GAP);
    }
    let mut out: Vec<Vec<Issue>> = vec![Vec::new(); part.len()];
    for m in matches {
        let k = starts.partition_point(|s| *s <= m.offset).saturating_sub(1);
        let (Some(t), Some(s)) = (part.get(k), starts.get(k)) else { continue };
        let char_at = |unit: usize| {
            let mut u = 0;
            t.chars()
                .take_while(|c| {
                    let more = u < unit;
                    u += c.len_utf16();
                    more
                })
                .count()
        };
        let (a, b) = (char_at(m.offset - s), char_at((m.offset - s).saturating_add(m.length)));
        // Something between two texts is no mistake of either.
        if a >= b || (m.offset - s).saturating_add(m.length) > units(t) {
            continue;
        }
        let grammar = !(m.rule.issue_type == "misspelling" || m.rule.category.id == "TYPOS");
        if let Some(v) = out.get_mut(k) {
            v.push(Issue { a, b, grammar, message: m.message, better: m.replacements.into_iter().map(|r| r.value).take(8).collect() });
        }
    }
    for v in &mut out {
        v.sort_by_key(|i| (i.a, i.b));
        // One mark for each place.
        let mut end = 0;
        v.retain(|i| {
            let free = i.a >= end;
            if free {
                end = i.b;
            }
            free
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(a: &str) -> Server {
        Server { address: a.into(), ..Default::default() }
    }

    #[test]
    fn addresses() {
        assert_eq!(at("192.168.178.250:8081").check_url().as_deref(), Some("http://192.168.178.250:8081/v2/check"));
        assert_eq!(at(" https://lt.example.com/v2/ ").check_url().as_deref(), Some("https://lt.example.com/v2/check"));
        assert_eq!(at("https://api.languagetool.org/v2/check").check_url().as_deref(), Some("https://api.languagetool.org/v2/check"));
        for bad in ["", "ftp://x", "two words", "http://"] {
            assert!(!at(bad).is_set(), "{bad}");
        }
        assert!(at("https://api.languagetool.org").is_public());
        assert!(!Server { key: "k".into(), ..at("https://api.languagetoolplus.com") }.is_public());
        assert!(!at("https://notlanguagetool.org").is_public());
        assert!(at("192.168.1.2:80").is_near() && at("nas:8010").is_near() && !at("https://lt.example.com").is_near());
    }

    #[test]
    fn answers_go_to_their_texts() {
        // "Größe 😀 Fehlre" + gap + "ein Haus Haus": offsets in UTF-16 units.
        let texts = vec!["Größe 😀 Fehlre".to_string(), "ein Haus Haus".to_string()];
        let seen = std::cell::RefCell::new(Vec::new());
        let post = |url: &str, form: &[(String, String)]| {
            seen.borrow_mut().push((url.to_string(), form.to_vec()));
            Ok(r#"{"software":{"name":"LanguageTool","version":"6.6"},"matches":[
                {"message":"Tippfehler","offset":9,"length":6,"replacements":[{"value":"Fehler"}],"rule":{"id":"X","issueType":"misspelling","category":{"id":"TYPOS"}}},
                {"message":"Doppelt","offset":21,"length":9,"replacements":[{"value":"Haus"}],"rule":{"issueType":"duplication","category":{"id":"MISC"}}},
                {"message":"Lücke","offset":14,"length":4,"replacements":[],"rule":{}}]}"#
                .to_string())
        };
        let r = check(&at("nas:8010"), &texts, Language::German, &post).expect("checked");
        assert_eq!(r[0], vec![Issue { a: 8, b: 14, grammar: false, message: "Tippfehler".into(), better: vec!["Fehler".into()] }]);
        assert_eq!((r[1][0].a, r[1][0].b, r[1][0].grammar), (4, 13, true));
        let s = seen.borrow().clone();
        assert_eq!(s[0].0, "http://nas:8010/v2/check");
        assert!(s[0].1.iter().all(|(k, _)| k != "username"), "no account, nothing about one is sent");
        assert_eq!(test(&at("nas:8010"), &post).as_deref(), Ok("LanguageTool 6.6"));
        assert!(check(&at("nas"), &texts, Language::German, &|_, _| Ok("<html>".into())).is_err());
    }

    #[test]
    fn long_drawings_go_in_parts() {
        let n = std::cell::Cell::new(0);
        let post = |_: &str, f: &[(String, String)]| {
            n.set(n.get() + 1);
            assert!(f[0].1.len() <= MAX_REQUEST + 100);
            Ok(r#"{"matches":[]}"#.to_string())
        };
        let texts = vec!["ä".repeat(3000); 9];
        assert_eq!(check(&at("nas"), &texts, Language::British, &post).map(|v| v.len()), Ok(9));
        assert_eq!(n.get(), 5);
    }
}
