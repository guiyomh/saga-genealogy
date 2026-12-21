#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/handlebase_oracle.json from the real CitationBase, NoteBase and TagBase of gramps/gen/lib.

For random lists of handles (with repeats and empty handles) and a child object, records what each method gives and leaves: add, remove (references), replace, merge, has (reference), get_all_citation_lists, the referenced handles, and PrivacyBase._merge_privacy. The seed is fixed.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "handlebase_oracle.json"
CitationBase = gramps_shim.load_lib("citationbase").CitationBase
NoteBase = gramps_shim.load_lib("notebase").NoteBase
TagBase = gramps_shim.load_lib("tagbase").TagBase
PrivacyBase = gramps_shim.load_lib("privacybase").PrivacyBase


class Child(CitationBase, NoteBase):
    def __init__(self, citations, notes):
        CitationBase.__init__(self)
        NoteBase.__init__(self)
        self.citation_list = list(citations)
        self.note_list = list(notes)


class Obj(CitationBase, NoteBase, TagBase):
    def __init__(self, citations, notes, tags, child):
        CitationBase.__init__(self)
        NoteBase.__init__(self)
        TagBase.__init__(self)
        self.citation_list = list(citations)
        self.note_list = list(notes)
        self.tag_list = list(tags)
        self.child = child

    def get_citation_child_list(self):
        return [self.child]

    def get_note_child_list(self):
        return [self.child]


def handles(rng):
    return [rng.choice(["a", "b", "c", "d", ""]) for _ in range(rng.randint(0, 6))]


def snapshot(obj):
    return {
        "citations": list(obj.citation_list),
        "notes": list(obj.note_list),
        "tags": list(obj.tag_list),
        "child_citations": list(obj.child.citation_list),
        "child_notes": list(obj.child.note_list),
    }


def main():
    rng = random.Random(20261223)
    cases = []
    for _ in range(400):
        start = {"citations": handles(rng), "notes": handles(rng), "tags": handles(rng), "child_citations": handles(rng), "child_notes": handles(rng)}
        obj = Obj(start["citations"], start["notes"], start["tags"], Child(start["child_citations"], start["child_notes"]))
        op = rng.choice(["add", "remove", "replace", "merge", "has", "all", "referenced", "remove_note", "remove_tag"])
        kind = rng.choice(["citation", "note", "tag"])
        h1, h2 = rng.choice(["a", "b", "c", "d", ""]), rng.choice(["a", "b", "c", "d", ""])
        lst = handles(rng)
        result = None
        if op == "add":
            result = {"citation": obj.add_citation, "note": obj.add_note, "tag": lambda h: obj.add_tag(h)}[kind](h1)
        elif op == "remove":
            {"citation": obj.remove_citation_references, "note": obj.remove_note_references, "tag": lambda l: [obj.remove_tag(h) for h in l]}[kind](lst)
        elif op == "replace":
            {"citation": obj.replace_citation_references, "note": obj.replace_note_references, "tag": obj.replace_tag_references}[kind](h1, h2)
        elif op == "merge":
            other = Obj(lst, lst, lst, Child([], []))
            {"citation": obj._merge_citation_list, "note": obj._merge_note_list, "tag": obj._merge_tag_list}[kind](other)
        elif op == "has":
            result = {"citation": obj.has_citation_reference, "note": obj.has_note_reference, "tag": lambda h: h in obj.tag_list}[kind](h1)
        elif op == "all":
            result = list(obj.get_all_citation_lists())
        elif op == "referenced":
            result = [list(t) for t in {"citation": obj.get_referenced_citation_handles, "note": obj.get_referenced_note_handles, "tag": obj.get_referenced_tag_handles}[kind]()]
        elif op == "remove_note":
            obj.remove_note(h1)
        elif op == "remove_tag":
            result = obj.remove_tag(h1)
        cases.append({"start": start, "op": op, "kind": kind, "h1": h1, "h2": h2, "list": lst, "result": result, "end": snapshot(obj)})
    privacy = []
    for a in (False, True):
        for b in (False, True):
            x, y = PrivacyBase(), PrivacyBase()
            x.private, y.private = a, b
            x._merge_privacy(y)
            privacy.append([a, b, x.private])
    OUT.write_text(json.dumps({"cases": cases, "privacy": privacy}, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{len(cases)} cases written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
