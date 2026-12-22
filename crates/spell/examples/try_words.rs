//! Tries words from the command line: `cargo run -p shapepilot-spell --example try_words -- de-DE Wort …`
use shapepilot_spell::{Language, words};
fn main() {
    let mut a = std::env::args().skip(1);
    let lang = a.next().and_then(|c| Language::from_code(&c)).unwrap_or(Language::German);
    for w in a {
        let t = std::time::Instant::now();
        let bad = !words::check(&w, lang, &words::Rules { skip_caps: true, skip_digits: true, own: &|_| false }).is_empty();
        let c = t.elapsed();
        let s = if bad { words::suggest(&w, lang, 6) } else { Vec::new() };
        println!("{w}: {} {s:?} ({c:?}, {:?})", if bad { "WRONG" } else { "ok" }, t.elapsed());
    }
}
