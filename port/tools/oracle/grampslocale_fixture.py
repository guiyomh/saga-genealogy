#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/grampslocale.json: what Gramps' `GrampsLocale` (gramps/gen/utils/grampslocale.py) makes of a set of environments, and how it writes and reads numbers.

- `environments`: for each set of locale variables, the first instance: `lang`, `language`, `collation`, `calendar`, `rtl_locale`, a word of its translation, a number written by `format_string`; then secondary locales made from it.
- `localeconv`: the numeric conventions of the C library for every UTF-8 locale it has, from which the table of `crates/saga-calc/src/numeric.rs` was written. This part is the one of the system that runs the script (macOS): another system may have other locales and other separators.
- `format_string` and `float`: the two methods on a set of values, in locales with different conventions.

A locale the system does not have is not among the environments: Gramps then falls back to C, where Saga cannot ask the C library and keeps the name (`port/notes.md`, M6). Gramps' environment branch is used on macOS too (`use_saga_catalogues`). Without PyICU its two classes are stood in for: with ICU, Gramps leaves the encoding out of `calendar`; no text is sorted here.
"""

import json
import locale
import os
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-calc" / "tests" / "data" / "grampslocale.json"

VARIABLES = ("LANG", "LANGUAGE", "LC_ALL", "LC_MESSAGES", "LC_NUMERIC", "LC_TIME", "LC_COLLATE", "COLLATION")

ENVIRONMENTS = [
    {},
    {"LANG": "C"},
    {"LANG": "C.UTF-8"},
    {"LANG": "en_US.UTF-8"},
    {"LANG": "en_GB.UTF-8"},
    {"LANG": "en_AU.UTF-8"},
    {"LANG": "fr_FR.UTF-8"},
    {"LANG": "de_AT.UTF-8"},
    {"LANG": "de_CH.UTF-8"},
    {"LANG": "pt_BR.UTF-8"},
    {"LANG": "sr_RS.UTF-8"},
    {"LANG": "ar_EG.UTF-8"},
    {"LANG": "he_IL.UTF-8"},
    {"LANG": "tr_TR.UTF-8"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "en"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "en:fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "en_US:fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "en_GB:fr"},
    {"LANG": "en_GB.UTF-8", "LANGUAGE": "en_GB:fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "de:fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "de:en:fr"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "xx:de"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": "xx"},
    {"LANG": "fr_FR.UTF-8", "LANGUAGE": ""},
    {"LANG": "en_US.UTF-8", "LANGUAGE": "sr_Latn"},
    {"LANG": "en_US.UTF-8", "LANGUAGE": "ar"},
    {"LANG": "en_US.UTF-8", "LC_ALL": "fr_FR.UTF-8"},
    {"LANG": "en_US.UTF-8", "LC_MESSAGES": "fr_FR.UTF-8"},
    {"LANG": "fr_FR.UTF-8", "LC_NUMERIC": "en_US.UTF-8"},
    {"LANG": "en_US.UTF-8", "LC_NUMERIC": "fr_FR.UTF-8"},
    {"LC_NUMERIC": "de_DE.UTF-8"},
    {"LC_ALL": "de_DE.UTF-8", "LC_NUMERIC": "en_US.UTF-8"},
    {"LANG": "fr_FR.UTF-8", "LC_TIME": "de_DE.UTF-8", "LC_COLLATE": "sv_SE.UTF-8"},
    {"LANG": "fr_FR.UTF-8", "COLLATION": "de_DE"},
]

SECONDARY = [
    {"lang": "de_DE"},
    {"lang": "ar_EG"},
    {"lang": "en_GB"},
    {"lang": "xx_YY"},
    {"languages": "sv"},
    {"languages": "en:fr"},
    {"lang": "fr_FR", "languages": "xx:de"},
]

NUMBER_LOCALES = ["C", "en_US", "fr_FR", "de_DE", "de_CH", "pt_PT", "ar_EG", "en_IN"]
FORMATS = ["%3.2f", "%.2f", "%.1f", "%.0f", "%f", "%12.2f", "%-12.2f|", "%012.2f", "%+.1f", "% .1f", "%.3e", "%G", "%g", "%d", "%5d", "(%.1f%%)", "100%%: %.1f."]
VALUES = [0.0, 0.05, 0.25, 1.0, 9.9999999, 50.0, 200 / 3, 100.0, 999.5, 1234.5, 1234567.891, 123456789.0, -0.04, -1234.5, -1234567.0, 1e-5, 1e16]
TEXTS = ["0", "1", "1.5", "1,5", "1 234,5", "1 234.5", "1.234,5", "1,234.5", "1\u202f234,5", "1\u00a0234,5", "1\u2019234.5", "-3,25", " 2.5 ", "1e3", "1_000", "1__0", "\u0663\u066b\u0665", "\u0663", "inf", "nan", "", " ", "x", "1.2.3", "1,2,3", "0x10", ",5", "5,"]


def describe(loc):
    return {
        "lang": loc.lang,
        "language": loc.language,
        "collation": loc.collation,
        "calendar": loc.calendar,
        "rtl": loc.rtl_locale,
        "word": loc.translation.gettext("the person"),
        "number": loc.format_string("%.1f", 1234.5, True),
    }


def main():
    gramps_cli.use_saga_catalogues()
    gramps_cli.load()
    from gramps.gen.utils import grampslocale as gl  # noqa: PLC0415

    if not gl.HAVE_ICU:

        class Locale:
            @staticmethod
            def createFromName(name):  # noqa: N802
                return name

        class Collator:
            @staticmethod
            def createInstance(name):  # noqa: N802
                return name

        gl.HAVE_ICU, gl.Locale, gl.Collator, gl.ICUError = True, Locale, Collator, ValueError
    localedir = gl.GrampsLocale().localedir

    environments = []
    for env in ENVIRONMENTS:
        for name in VARIABLES:
            os.environ.pop(name, None)
        os.environ.update(env)
        locale.setlocale(locale.LC_ALL, "C")
        gl.GrampsLocale._GrampsLocale__first_instance = None
        first = gl.GrampsLocale(localedir=localedir)
        environments.append(
            {
                "vars": env,
                "first": describe(first),
                "secondary": [{"args": args, "locale": describe(gl.GrampsLocale(**args))} for args in SECONDARY],
            }
        )
    languages = first.get_available_translations()

    names = sorted(
        {name.split(".")[0] for name in subprocess.run(["locale", "-a"], capture_output=True, text=True, check=True).stdout.split() if name.endswith(".UTF-8")}
    )
    conventions = {}
    for name in names:
        locale.setlocale(locale.LC_ALL, f"{name}.UTF-8")
        conv = locale.localeconv()
        conventions[name] = [conv["decimal_point"], conv["thousands_sep"], conv["grouping"]]

    written, read = {}, {}
    for name in NUMBER_LOCALES:
        locale.setlocale(locale.LC_ALL, name if name == "C" else f"{name}.UTF-8")
        written[name] = [[f, v, g, first.format_string(f, v, g)] for f in FORMATS for v in VALUES for g in (False, True)]
        read[name] = [[text, None if (got := first.float(text)) is None else repr(got)] for text in TEXTS]
    data = {"languages": languages, "environments": environments, "localeconv": conventions, "format_string": written, "float": read}
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=None, separators=(",", ":")).replace('],["', '],\n["').replace('},{"', '},\n{"') + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
