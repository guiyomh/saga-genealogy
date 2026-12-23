#!/usr/bin/env python3
"""Put Saga's names in the data the oracles recorded from Gramps: `gramps_id` is `saga_id` (port/notes.md, M9). Run it after the fixtures; it changes nothing the second time."""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
# A note's link keeps its format, gramps://Person/gramps_id/I0001, or ("gramps", "Person", "gramps_id", "I0001") once read.
LINK = re.compile(rb'(gramps://\w+/|"gramps",\s*"\w+",\s*")?gramps_id')
# The report of the links only holds such names.
LINKS_ONLY = "notelinkreport.json"

for path in sorted(ROOT.glob("crates/*/tests/data/**/*.json")):
    if path.name == LINKS_ONLY:
        continue
    data = path.read_bytes()
    named = LINK.sub(lambda m: m[0] if m[1] else b"saga_id", data)
    named = named.replace(b"HasGrampsId", b"HasId")
    if named != data:
        path.write_bytes(named)
        print(path.relative_to(ROOT))
