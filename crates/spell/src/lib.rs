//! Spell checking for ShapePilot (1.20), without any interface code.
//!
//! - [`dict`]: the built-in word lists (German, British and American English), packed as finite
//!   state sets, with looking up and suggestions
//! - [`words`]: which words of a text are checked and which are wrong (compounds, abbreviations,
//!   capitals, the user's own words)
//! - [`lt`]: the same through a LanguageTool server, with grammar
//!
//! More languages later: a word list packed with `examples/build_dict.rs` and a [`Language`].

pub mod dict;
pub mod lt;
pub mod words;

/// A language texts are checked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Language {
    German,
    British,
    American,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::German, Language::British, Language::American];

    /// The code LanguageTool and the settings use.
    pub fn code(self) -> &'static str {
        match self {
            Language::German => "de-DE",
            Language::British => "en-GB",
            Language::American => "en-US",
        }
    }

    pub fn from_code(c: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(c.trim()))
    }

    pub fn is_german(self) -> bool {
        self == Language::German
    }
}

/// A mistake in a text: characters `a..b`, what to put there instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub a: usize,
    pub b: usize,
    /// Grammar or style (only LanguageTool finds those) rather than spelling.
    pub grammar: bool,
    /// What is wrong, from LanguageTool; empty for a word the dictionary does not know.
    pub message: String,
    /// Better words from LanguageTool; the dictionary's come from [`dict::Dict::suggest`].
    pub better: Vec<String>,
}
