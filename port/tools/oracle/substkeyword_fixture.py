#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/substkeyword.json: what gramps/plugins/lib/libsubstkeyword.py and `CalcLines` of gramps/plugins/lib/libtreebase.py give on example.gramps (stage 8, batch 3).

- `cases`: for each report language (the interface's, C, and French, set as `Report.set_locale` sets them), each person and family of `TARGETS` and each line of `FORMATS`, `SubstKeywords(db, locale, name_display, person, family).replace_and_clean([line])`, or the class of the exception Gramps raises;
- `multi`: `replace_and_clean` of a few lists of lines (empty lines, lines that vanish, no line);
- `calc_lines`: `CalcLines(db, REPLACEMENTS, locale, name_display).calc_lines(person, family, lines)`.

The clock is fixed (gramps_cli.py), so `$T` is 2026-04-09.
"""

import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# People and the family to show with them, by Gramps ID; "F?" is the handle of a family the person is not in.
TARGETS = [
    ("I0044", None),  # alternate names, attributes, events with attributes, a photo
    ("I0044", "F0017"),
    ("I1725", None),  # two marriages
    ("I1725", "F0560"),
    ("I1725", "F0017"),  # a family the person is not in: the first one is used
    ("I0106", None),  # a Julian birth
    ("I0554", None),  # a range and a span
    ("I2111", None),  # Islamic dates, no places, no descriptions
    ("I2112", None),
    ("I1102", None),  # about, after
    ("I0478", None),  # before
    ("I1776", None),  # a birth without a place
    ("I0552", None),  # no birth, no death
    ("I0107", None),  # a married name
    ("I0623", None),  # a photo
    ("I1123", None),
    ("I0821", None),  # a Cyrillic surname
    ("I0842", None),  # a title
    ("I0001", None),
    (None, None),  # no person
]

# The languages of the French run: a subset of the targets.
FRENCH_TARGETS = ["I0044", "I0106", "I0554", "I2111", "I1102", "I0478", "I0552", "I1725", None]

FORMATS = [
    # names
    "$n", "$n(f L)", "$n(L, f)", "$n(t f c n x s l g p)", "$n(T F C N X S L G P)", "$n(x l)", "$n(f<, >l)",
    "$n[Also Known As]", "$n[Married Name](f l)", "$n[Nope](f)", "$n[Nope]", "$s", "$s(f l)", "$s(L)", "$i", "$j",
    "$n(f)$n(l)", "$n(q)", "$n(f",
    # dates
    "$b", "$b(yyyy)", "$b(y)", "$b(yy)", "$b(yyy)", "$b(yyyyy)", "$b(m/d/yyyy)", "$b(mm/dd/yyyy)", "$b(dd.mm.yyyy)",
    "$b(mmm d, yyyy)", "$b(mmmm)", "$b(mmmmm)", "$b(MMM)", "$b(MMMM yyyy)", "$b(M)", "$b(o yyyy)", "$b(O yyyy)", "$b(t)", "$b(T)",
    "$b(z-n-e)", "$b(yyyy<->zzzz)", "$b(yyyy< to >zzzz)", "$b(d<.>m<.>yyyy)", "$b(N)", "$b(nnn)",
    "$d", "$d(yyyy)", "$d(o<: >yyyy)", "$m", "$m(yyyy)", "$m(mm/yyyy)", "$v", "$v(yyyy)",
    # places
    "$B", "$B(c, n)", "$B(e l c u s p n o i t x y)", "$B(C N)", "$B(t)", "$B(x<, >y)", "$D", "$D(c<, >s<, >n)",
    "$M", "$M(c)", "$V", "$V(c)",
    # attributes
    "$a[Nickname]", "$a[Description]", "$a[Social Security Number]", "$a[None]", "$a[]", "$a", "$u[Number of Children]", "$u[x]", "$u",
    # events by name
    "$e[Birth]", "$e[Birth](n)", "$e[Birth](d)", "$e[Birth](d(yyyy))", "$e[Birth](D)", "$e[Birth](D(c))", "$e[Birth](i)",
    "$e[Birth](a[Time])", "$e[Death](a[Cause])", "$e[Death](n<: >d(yyyy)<, >D)", "$e[Burial](d)", "$e[Nope](d(yyyy) D(c) a[x])",
    "$e[Nope]", "$e", "$t[Marriage]", "$t[Marriage](d(yyyy)<, >D(c))", "$t[Marriage](i)", "$t[Nope](i)",
    # photos
    "$p", "$p(n)", "$p(i<: >d(yyyy))", "$p(d)", "$p(a[Description])", "$P(n)", "$P", "$P(i d a[x])",
    # today
    "$T", "$T(yyyy-mm-dd)", "$T(mmmm d)", "$T(o)",
    # Gramps information
    "$Gv", "$Gt", "$Gx", "$Gd", "$G",
    # groups
    "{b. $b}", "{b. $b(yyyy)}{ d. $d(yyyy)}", "$n{ ($b(yyyy)<->$d(yyyy))}", "{$b(yyyy){ in $B(c)}}", "{unclosed $d(yyyy)",
    "close} only", "{}", "{{$v}}", "{a{$v}b}", "{$b(yyyy)}<, >{$d(yyyy)}", "$b(yyyy)<, >$B<, >$d(yyyy)", "{<x>$v<y>}",
    # escapes and plain text
    "\\$n is \\{literal\\}", "a\\<b\\>", "trailing\\", "$$n", "$x$n", "price: 5$", "plain text", "<only>", "<sep>$n", "$n<sep>",
    "<a>$v<b>$i<c>", "$v<a>", "<unclosed",
    # lines that vanish
    "-$d(yyyy)", "-Died {$d}", "-$v", "-text only", "-", "-$i",
]

MULTI = [
    ["$n", "", "-$d(yyyy)", "{* $b}"],
    [],
    ["-$v"],
    ["", ""],
    ["$n(f L)", "$b(yyyy)-$d(yyyy)", "-{m. $m(yyyy)}"],
]

REPLACEMENTS = ["Garner/GARNER", "a/b/c", "e/E", "bad", "/x", "1/one"]
CALC_LINES = ["$n", "$b(yyyy) $B", "-{$d}"]


def make_locale(db, language):
    from gramps.gen.plug.report import Report  # noqa: PLC0415

    fake = types.SimpleNamespace(database=db, doc=types.SimpleNamespace(set_rtl_doc=lambda value: None))
    locale = Report.set_locale(fake, language)
    return locale, fake._name_display


def run(func):
    try:
        return func()
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def handle_of(db, gid, getter):
    if gid is None:
        return None
    return getter(gid).handle


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    from gramps.plugins.lib.libsubstkeyword import SubstKeywords  # noqa: PLC0415
    from gramps.plugins.lib.libtreebase import CalcLines  # noqa: PLC0415

    data = {"formats": FORMATS, "replacements": REPLACEMENTS, "calc_lines_lines": CALC_LINES, "multi_lines": MULTI, "languages": {}}
    for language, targets in [("default", [t for t in TARGETS]), ("fr", [t for t in TARGETS if t[0] in FRENCH_TARGETS and t[1] is None])]:
        locale, nd = make_locale(db, language)
        out = []
        for pid, fid in targets:
            phandle = handle_of(db, pid, db.get_person_from_gramps_id)
            fhandle = handle_of(db, fid, db.get_family_from_gramps_id)

            def subst():
                return SubstKeywords(db, locale, nd, phandle, fhandle)

            out.append(
                {
                    "person": pid,
                    "family": fid,
                    "lines": [run(lambda fmt=fmt: subst().replace_and_clean([fmt])) for fmt in FORMATS],
                    "multi": [run(lambda lines=lines: subst().replace_and_clean(lines)) for lines in MULTI],
                    "calc_lines": run(lambda: CalcLines(db, REPLACEMENTS, locale, nd).calc_lines(phandle, fhandle, CALC_LINES)),
                }
            )
        data["languages"][language] = out
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    path = DATA_DIR / "substkeyword.json"
    path.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {path.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
