#!/usr/bin/env python3
"""Makes the plain word lists (UTF-8, one word per line) that `examples/build_dict.rs` packs.

Usage:
  python3 wordlists.py german <german.dic from germandict> <out.txt>
  python3 wordlists.py hunspell <index.aff> <index.dic> <out.txt>

Sources (see ATTRIBUTION.md): Free German Dictionary, https://sourceforge.net/projects/germandict/
(public domain); English Hunspell dictionaries made from SCOWL, http://wordlist.aspell.net.
"""
import re, sys


def german(src, out):
    words = open(src, encoding="latin-1").read().split()
    write({w for w in words if any(c.isalpha() for c in w)}, out)


def hunspell(aff, dic, out):
    """All forms of a Hunspell dictionary with simple affixes (as the English ones have)."""
    rules = {}
    cross = {}
    skip = set()
    for line in open(aff, encoding="utf-8"):
        p = line.split()
        if len(p) >= 2 and p[0] in ("NOSUGGEST", "ONLYINCOMPOUND", "FORBIDDENWORD"):
            if p[0] != "NOSUGGEST":
                skip.add(p[1])
        if len(p) >= 4 and p[0] in ("PFX", "SFX"):
            if len(p) == 4:
                cross[(p[0], p[1])] = p[2] == "Y"
            else:
                strip, add = p[2].replace("0", ""), p[3].split("/")[0]
                cond = p[4] if len(p) > 4 else "."
                rx = re.compile((cond + "$") if p[0] == "SFX" else ("^" + cond))
                rules.setdefault((p[0], p[1]), []).append((strip, "" if add == "0" else add, rx))
    words = set()
    lines = open(dic, encoding="utf-8").read().splitlines()[1:]
    for line in lines:
        w, _, flags = line.split("\t")[0].strip().partition("/")
        if not w or any(f in skip for f in flags):
            continue
        forms = {w}
        pre = {w}
        for f in flags:
            for strip, add, rx in rules.get(("PFX", f), []):
                if rx.search(w) and w.startswith(strip):
                    q = add + w[len(strip):]
                    forms.add(q)
                    if cross.get(("PFX", f)):
                        pre.add(q)
        for f in flags:
            for base in (pre if cross.get(("SFX", f)) else {w}):
                for strip, add, rx in rules.get(("SFX", f), []):
                    if rx.search(base) and base.endswith(strip):
                        forms.add(base[: len(base) - len(strip)] + add)
        words |= forms
    write({w for w in words if any(c.isalpha() for c in w)}, out)


def write(words, out):
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(sorted(words)) + "\n")
    print(len(words), "words")


if __name__ == "__main__":
    {"german": german, "hunspell": hunspell}[sys.argv[1]](*sys.argv[2:])
