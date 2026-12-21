#!/usr/bin/env python3
"""Print the Rust table of crates/saga-date/tests/date_language_cases.rs: hand-picked texts parsed by the real Gramps handler of each language.

The random cases of date_lang_fixture.py join words with spaces and use ASCII digits; these cover non-ASCII digits (Arabic-Indic, Persian, full-width), formats without spaces and modifiers after the date. Usage: `python3 port/tools/oracle/date_lang_cases.py`, then paste its output into `CASES` of the test.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
from date_fixture import fields  # noqa: E402
from datehandler_fixture import guard  # noqa: E402

# (catalogue, locale, module, texts)
CASES = [
    ("ar", "ar", "ar", ["١٢ شباط ١٧٨٩", "١٧٨٩-٠٢-١٢", "١٢/٢/١٧٨٩", "قبل ١٧٨٩", "۱۷۸۹", "بين ١٧٨٩ و ١٧٩٠", "من ١٧٨٩ إلى ١٧٩٠", "متوقع ١٧٨٩", "١٧٨٩ قبل الميلاد", "1 محرّم 1400 (إسلامي)"]),
    ("he", "he", "he", ["ב־1789", "בין 1789 ל־1790", "מ־1789 עד 1790", "לפני 1789", "לפני1789", "5 בפברואר 1789", "מוערך 1789", "1789 לפני הספירה", "12 תשרי 5780 (עברי)"]),
    ("ja", "ja", "ja", ["１７８９年２月１２日", "1789年2月12日 以前", "1789年2月12日以前", "1789年2月から1790年まで", "1789年から1790年までの間", "1789年2月12日 (ユリウス暦)", "1789 (j)", "一月 1789", "紀元前 1789", "およそ1789年"]),
    ("zh_CN", "zh_CN", "zh_CN", ["１７８９年２月１２日", "介于1789年与1790年之间", "自1789年至1790年", "十 1789", "假閏 1789", "以前 1789年", "据估计 1789年"]),
    ("zh_TW", "zh_TW", "zh_TW", ["從1789年到1790年", "介於1789年與1790年之間", "西元1789年2月5日", "1789 (儒略曆)"]),
]


def main():
    for code, locale, module, texts in CASES:
        translation = gramps_shim.translation_for(code)
        gramps_shim.load_language(module)
        handler = sys.modules["gramps.gen.datehandler._datehandler"]
        parser = handler.LANG_TO_PARSER[locale](plocale=gramps_shim._Locale(locale, translation))
        for text in texts:
            r = guard(lambda: fields(parser.parse(text)))
            v = r["dateval"]
            dateval = ", ".join(f"({v[i]}, {v[i + 1]}, {v[i + 2]}, {json.dumps(v[i + 3])})" for i in range(0, len(v), 4))
            print(f'    ({json.dumps(code)}, {json.dumps(locale)}, {json.dumps(text, ensure_ascii=False)}, {r["calendar"]}, {r["modifier"]}, {r["quality"]}, &[{dateval}]),')


if __name__ == "__main__":
    main()
