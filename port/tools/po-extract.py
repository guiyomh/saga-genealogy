#!/usr/bin/env python3
"""Copy the date and model entries of the Gramps `.po` files from upstream/ into crates/saga-i18n/po/.

See po_lib.py for which entries are copied. Entries are copied byte for byte, in their upstream order.
"""

from __future__ import annotations

from po_lib import COPY_DIR, LANGUAGES, ROOT, date_keys_of_pot, extract


def main() -> int:
    pot_keys = date_keys_of_pot()
    COPY_DIR.mkdir(parents=True, exist_ok=True)
    for lang in LANGUAGES:
        text, kept, missing = extract(lang, pot_keys)
        (COPY_DIR / f"{lang}.po").write_text(text, encoding="utf-8")
        note = f", {len(missing)} needed msgids absent upstream" if missing else ""
        print(f"{lang}: {len(kept) - 1} entries{note}")
    print(f"{len(LANGUAGES)} files written to {COPY_DIR.relative_to(ROOT)} ({len(pot_keys)} needed msgids in gramps.pot)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
