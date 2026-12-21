#!/usr/bin/env python3
"""Check the copies in crates/saga-i18n/po/ against upstream/po/.

Fails if a copied entry differs from its upstream entry, if a needed entry is missing from a copy, if a copy holds an entry that is not needed, or if a copy is missing or not expected. See po_lib.py for which entries are needed. Fix with `just po-extract`.
"""

from __future__ import annotations

import sys

from po_lib import COPY_DIR, LANGUAGES, date_keys_of_pot, extract, parse_entries


def main() -> int:
    pot_keys = date_keys_of_pot()
    errors = []
    expected_files = {f"{lang}.po" for lang in LANGUAGES}
    actual_files = {p.name for p in COPY_DIR.glob("*.po")}
    errors += [f"{name}: not a copied language" for name in sorted(actual_files - expected_files)]
    for lang in LANGUAGES:
        path = COPY_DIR / f"{lang}.po"
        if not path.exists():
            errors.append(f"{lang}.po: missing")
            continue
        want_text, want, _ = extract(lang, pot_keys)
        have_text = path.read_text(encoding="utf-8")
        if have_text == want_text:
            continue
        have = {e.key: e.text for e in parse_entries(have_text)}
        wanted = {e.key: e.text for e in want}
        for key, text in wanted.items():
            if key not in have:
                errors.append(f"{lang}.po: needed entry missing: {key!r}")
            elif have[key] != text:
                errors.append(f"{lang}.po: entry differs from upstream: {key!r}")
        errors += [f"{lang}.po: entry not needed or not upstream: {key!r}" for key in have.keys() - wanted.keys()]
        if not any(e.startswith(f"{lang}.po") for e in errors):
            errors.append(f"{lang}.po: entries out of upstream order or separated differently")
    for error in errors:
        print(f"error: {error}", file=sys.stderr)
    print(f"{len(LANGUAGES)} catalogues checked against upstream/po, {len(errors)} errors")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main())
