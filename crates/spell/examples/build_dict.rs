//! Packs a word list (UTF-8, one word per line, see `tools/wordlists.py`) into `dict/<name>.fst`:
//! `cargo run -p shapepilot-spell --example build_dict -- crates/spell/dict/de_DE.fst de.txt crates/spell/dict/extra_de.txt`
//! Lines starting with `-` in a later list take a word out again.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(to) = args.next() else { return Err("usage: build_dict <out.fst> <words.txt> …".into()) };
    let mut words = std::collections::BTreeSet::new();
    for from in args {
        for w in std::fs::read_to_string(from)?.lines().map(str::trim).filter(|w| !w.is_empty()) {
            match w.strip_prefix('-') {
                Some(out) => words.remove(out),
                None => words.insert(w.to_string()),
            };
        }
    }
    let set = fst::Set::from_iter(words.iter())?;
    std::fs::write(&to, set.as_fst().as_bytes())?;
    println!("{to}: {} words, {} bytes", words.len(), set.as_fst().size());
    Ok(())
}
