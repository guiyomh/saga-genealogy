#!/usr/bin/env python3
"""Write crates/saga-i18n/tests/data/gettext.tsv from the copied catalogues, as Gramps reads them.

Each copied `crates/saga-i18n/po/<lang>.po` is compiled with GNU `msgfmt`, as Gramps' `setup.py` does, and read with `GrampsTranslations` from gramps/gen/utils/grampstranslation.py (loaded by file path), which is Python's `gettext.GNUTranslations`. For each language the table records:

- `p`: the plural index Python's `gettext` gives for n (`GNUTranslations.plural`), for n from -3 to 130 and a few large values; `-` where Python gives a negative index;
- `g`: `sgettext(msgid, context)` for every entry of the copy, and for a msgid no catalogue holds;
- `n`: `ngettext(msgid, msgid_plural, n)` for every plural entry, for several n.

It also writes crates/saga-i18n/tests/data/gettext_fallback.tsv, and beside it `fallback_<name>.po`: three small catalogues with different plural rules, chained with Python's `add_fallback` in several ways, and what `gettext` (with and without a context) and `ngettext` give for messages that all, some or none of them hold.

Cells escape backslash, tab, newline, carriage return and the context separator U+0004 as `\\`, `\t`, `\n`, `\r` and `\4`.
"""

import importlib.util
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "port" / "tools"))
from po_lib import COPY_DIR, LANGUAGES, parse_entries  # noqa: E402

SOURCE = ROOT / "upstream" / "gramps" / "gen" / "utils" / "grampstranslation.py"
OUT = ROOT / "crates" / "saga-i18n" / "tests" / "data" / "gettext.tsv"

spec = importlib.util.spec_from_file_location("grampstranslation", SOURCE)
gt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gt)

FALLBACK_OUT = OUT.with_name("gettext_fallback.tsv")

HEADER = 'msgid ""\nmsgstr ""\n"Content-Type: text/plain; charset=UTF-8\\n"\n"Plural-Forms: {}\\n"\n\n'

# Polish, French and Japanese plural rules, so that a fallback that used the first catalogue's rule would show.
CHAIN = {
    "one": HEADER.format("nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);")
    + """msgid "all"
msgstr "one all"

msgctxt "ctx"
msgid "word"
msgstr "one word in ctx"

msgid "a cat"
msgid_plural "cats"
msgstr[0] "one cat 0"
msgstr[1] "one cat 1"
msgstr[2] "one cat 2"

msgid "untranslated in one"
msgstr ""
""",
    "two": HEADER.format("nplurals=2; plural=(n > 1);")
    + """msgid "all"
msgstr "two all"

msgid "two and three"
msgstr "two two and three"

msgid "word"
msgstr "two word"

msgctxt "other"
msgid "word"
msgstr "two word in other"

msgid "untranslated in one"
msgstr "two untranslated"

msgid "a dog"
msgid_plural "dogs"
msgstr[0] "two dog 0"
msgstr[1] "two dog 1"
""",
    "three": HEADER.format("nplurals=1; plural=0;")
    + """msgid "all"
msgstr "three all"

msgid "two and three"
msgstr "three two and three"

msgid "only three"
msgstr "three only three"

msgctxt "ctx"
msgid "only three"
msgstr "three only three in ctx"

msgid "a dog"
msgid_plural "dogs"
msgstr[0] "three dog 0"

msgid "a bird"
msgid_plural "birds"
msgstr[0] "three bird 0"
""",
}
CHAINS = [["one"], ["one", "two"], ["two", "one"], ["one", "two", "three"], ["three", "one", "two"]]

PLURAL_NS = list(range(-3, 131)) + [1000, 1001, 1002, 1005, 1011, 1021, 10_000, 100_001, 1_000_000, 2**40 + 2]
NGETTEXT_NS = [0, 1, 2, 3, 4, 5, 11, 12, 21, 22, 25, 101, 102, 103, 111, 1000]


def esc(text):
    return (
        text.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r").replace("\x04", "\\4")
    )


def plural_ids(text):
    """(msgid, msgid_plural) of the plural entries of a copy."""
    out = []
    for entry in parse_entries(text):
        if "\nmsgid_plural " not in "\n" + entry.text:
            continue
        lines = entry.text.split("\n")
        start = next(i for i, line in enumerate(lines) if line.startswith("msgid_plural "))
        value = gt_unquote(lines[start])
        for line in lines[start + 1 :]:
            if not line.startswith('"'):
                break
            value += gt_unquote(line)
        out.append((entry.key, value))
    return out


def gt_unquote(line):
    import ast

    return ast.literal_eval(line[line.index('"') :])


def fallbacks():
    """What each chain of `CHAINS` gives."""
    messages = ["all", "word", "two and three", "only three", "untranslated in one", "a cat", "a dog", "a bird", "none", "", " "]
    rows = ["chain\tkind\tcontext\tmsgid\tmsgid_plural\tn\texpected"]
    with tempfile.TemporaryDirectory() as tmp:
        for name, text in CHAIN.items():
            po = OUT.with_name(f"fallback_{name}.po")
            po.write_text(text, encoding="utf-8")
            subprocess.run(["msgfmt", str(po), "-o", f"{tmp}/{name}.mo"], check=True)
        for chain in CHAINS:
            read = []
            for name in chain:
                with open(Path(tmp) / f"{name}.mo", "rb") as fp:
                    read.append(gt.GrampsTranslations(fp))
            t = read[0]
            for other in read[1:]:
                t.add_fallback(other)
            key = ",".join(chain)
            for m in messages:
                for c in ("", "ctx", "other"):
                    rows.append(f"{key}\tg\t{c}\t{esc(m)}\t\t\t{esc(t.gettext(m, c))}")
            for s, p in [("a cat", "cats"), ("a dog", "dogs"), ("a bird", "birds"), ("none", "nones"), ("all", "alls")]:
                for n in (0, 1, 2, 5, 22):
                    rows.append(f"{key}\tn\t\t{s}\t{p}\t{n}\t{esc(t.ngettext(s, p, n))}")
    FALLBACK_OUT.write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"{len(rows) - 1} rows written to {FALLBACK_OUT.relative_to(ROOT)}")


def main():
    fallbacks()
    rows = ["lang\tkind\tcontext\tmsgid\tmsgid_plural\tn\texpected"]
    with tempfile.TemporaryDirectory() as tmp:
        for lang in LANGUAGES:
            po = COPY_DIR / f"{lang}.po"
            mo = Path(tmp) / f"{lang}.mo"
            subprocess.run(["msgfmt", str(po), "-o", str(mo)], check=True)
            with open(mo, "rb") as fp:
                t = gt.GrampsTranslations(fp)
            for n in PLURAL_NS:
                index = t.plural(n)
                rows.append(f"{lang}\tp\t\t\t\t{n}\t{index if index >= 0 else '-'}")
            text = po.read_text(encoding="utf-8")
            keys = [e.key for e in parse_entries(text) if not e.obsolete]
            keys.append((None, "Saga: no such msgid"))
            keys.append(("no such context", "about"))
            for ctxt, msgid in keys:
                got = t.sgettext(msgid, ctxt or "")
                rows.append(f"{lang}\tg\t{esc(ctxt or '')}\t{esc(msgid)}\t\t\t{esc(got)}")
            for (ctxt, msgid), msgid_plural in plural_ids(text):
                assert ctxt is None, "Gramps ngettext takes no context"
                for n in NGETTEXT_NS:
                    got = t.ngettext(msgid, msgid_plural, n)
                    rows.append(f"{lang}\tn\t\t{esc(msgid)}\t{esc(msgid_plural)}\t{n}\t{esc(got)}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(rows) + "\n", encoding="utf-8")
    version = subprocess.run(["msgfmt", "--version"], capture_output=True, text=True).stdout.splitlines()[0]
    print(f"{len(rows) - 1} rows written to {OUT.relative_to(ROOT)} ({version}, Python {sys.version.split()[0]})")


if __name__ == "__main__":
    main()
