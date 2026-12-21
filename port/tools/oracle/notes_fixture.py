#!/usr/bin/env python3
"""Write crates/saga-model/tests/data/notes_oracle.json from the real StyledTextTag, StyledText, Note and Tag of gramps/gen/lib.

For random objects built through the Gramps constructors and setters (texts with non-ASCII characters, tags of every type with custom and unlisted codes, Gramps and web links, handles, privacy), records serialize, json_utils.object_to_dict, get_text_data_list, get_referenced_handles_recursively and matches_string; for notes, get_links, has_handle_reference, remove_handle_references, replace_handle_reference and merge on pairs; for tags, is_empty and are_equal; for styled texts, split, join, replace, + and %, and the schemas and secondary fields. The seed is fixed.
"""

import copy
import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402

OUT = gramps_shim.ROOT / "crates" / "saga-model" / "tests" / "data" / "notes_oracle.json"
lib = gramps_shim.load_lib_package()
json_utils = gramps_shim.load_lib("json_utils")
StyledText, StyledTextTag, StyledTextTagType = lib.StyledText, lib.StyledTextTag, lib.StyledTextTagType
Note, NoteType, Tag = lib.Note, lib.NoteType, lib.Tag

ALPHABET = "abcXY é%ß🙂\n\t-,"
CLASSES = ["Event", "Person", "Place", "Source"]
HANDLES = ["h1", "h2", "e0000", "h/x", "a", ""]
BOOL_KINDS = {0, 1, 2, 7, 9, 10}
STR_KINDS = {3, 5, 6}


def text(rng, n=12):
    return "".join(rng.choice(ALPHABET) for _ in range(rng.randint(0, n)))


def ranges(rng, length):
    out = []
    for _ in range(rng.randint(0, 3)):
        a = rng.randint(-2, length + 2)
        out.append((a, a + rng.randint(-1, 6)))
    return out


def link_value(rng):
    if rng.random() < 0.7:
        return f"gramps://{rng.choice(CLASSES)}/{rng.choice(['handle', 'gramps_id'])}/{rng.choice(HANDLES)}"
    return rng.choice(["https://example.org/a", "www.gramps-project.org", "gramps:/nope"])


def tag_type(rng):
    r = rng.random()
    if r < 0.85:
        return StyledTextTagType(rng.randint(0, 10))
    if r < 0.95:
        return StyledTextTagType("Custom style")
    return StyledTextTagType(42)


def styled_tag(rng, length, link_ok=True):
    name = tag_type(rng)
    code = int(name)
    if code == StyledTextTagType.LINK:
        value = link_value(rng) if link_ok else "https://example.org"
    elif code in BOOL_KINDS:
        value = True
    elif code in STR_KINDS:
        value = rng.choice(["#FF0000", "Serif", "#00ff00ff0000"])
    elif code == StyledTextTagType.FONTSIZE:
        value = rng.randint(6, 30)
    elif code == StyledTextTagType.LINK:
        value = link_value(rng)
    else:
        value = None
    return StyledTextTag(name, value, ranges(rng, length))


def styled_text(rng, n=12):
    s = text(rng, n)
    return StyledText(s, [styled_tag(rng, len(s)) for _ in range(rng.randint(0, 4))])


def note(rng):
    n = Note(text(rng))
    if rng.random() < 0.8:
        n.set_styledtext(styled_text(rng, 20))
    if rng.random() < 0.7:
        n.set_handle(rng.choice(["n0001", "abcdef", ""]))
    if rng.random() < 0.7:
        n.set_gramps_id(rng.choice(["N0001", "n42", "Né"]))
    n.set_format(rng.choice([Note.FLOWED, Note.FORMATTED]))
    r = rng.random()
    if r < 0.7:
        n.set_type(rng.choice([1, 2, 3, 21, 25, 26, 27, -1]))
    elif r < 0.85:
        n.set_type("My note type")
    else:
        n.set_type(99)
    n.set_change_time(rng.choice([0, 1, 1700000000]))
    for _ in range(rng.randint(0, 3)):
        n.add_tag(rng.choice(["t1", "t2", "t3"]))
    n.set_privacy(rng.random() < 0.3)
    return n


def tag(rng):
    t = Tag()
    if rng.random() < 0.8:
        t.set_name(rng.choice(["ToDo", "Done", "Vérifié", ""]))
    if rng.random() < 0.5:
        t.set_color(rng.choice(["#ffff00000000", "#000000000000"]))
    if rng.random() < 0.5:
        t.set_priority(rng.randint(0, 5))
    if rng.random() < 0.5:
        t.set_handle(rng.choice(["tag1", "tag2"]))
    t.set_change_time(rng.choice([0, 1700000000]))
    return t


def serial(obj):
    try:
        return obj.serialize()
    except TypeError:
        return {"error": "TypeError"}


def patterns(rng, obj):
    out = []
    data = [x for x in obj.get_text_data_list() if x]
    for _ in range(3):
        if data and rng.random() < 0.7:
            s = rng.choice(data)
            a = rng.randint(0, len(s))
            p = s[a : a + rng.randint(1, 3)]
            if rng.random() < 0.5:
                p = p.upper() if rng.random() < 0.5 else p.lower()
        else:
            p = rng.choice(["zz", "É", "x"])
        for cs in (False, True):
            out.append([p, cs, obj.matches_string(p, cs)])
    return out


def common(rng, obj):
    return {
        "serialize": serial(obj),
        "dict": json_utils.object_to_dict(obj),
        "text_data": obj.get_text_data_list(),
        "referenced": [list(t) for t in obj.get_referenced_handles_recursively()],
        "matches": patterns(rng, obj),
    }


def jsonable(value):
    return json.loads(json.dumps(value))


def styled_cases(rng):
    cases = []
    for _ in range(300):
        st = styled_text(rng)
        case = {"obj": json_utils.object_to_dict(st)}
        case.update(common(rng, st))
        splits = []
        for sep in [None, " ", "X", "ab", "%", ""]:
            for maxsplit in (-1, 0, 1, 2):
                try:
                    parts = [serial(p) for p in st.split(sep, maxsplit)]
                    splits.append([sep, maxsplit, parts])
                except ValueError:
                    splits.append([sep, maxsplit, {"error": "ValueError"}])
        case["split"] = splits
        joiner = styled_text(rng, 3)
        items = [rng.choice([styled_text(rng, 5), text(rng, 5)]) for _ in range(rng.randint(0, 4))]
        case["joiner"] = json_utils.object_to_dict(joiner)
        case["items"] = [json_utils.object_to_dict(i) if isinstance(i, StyledText) else i for i in items]
        case["join"] = serial(joiner.join(copy.deepcopy(items)))
        old = rng.choice(["X", "a", "é", " ", "zz", ""])
        count = rng.choice([-1, 0, 1, 2])
        case["replace_args"] = [old, count]
        try:
            case["replace"] = serial(st.replace(old, copy.deepcopy(joiner), count))
        except ValueError:
            case["replace"] = {"error": "ValueError"}
        other = styled_text(rng, 6)
        case["other"] = json_utils.object_to_dict(other)
        mine, theirs = copy.deepcopy(st), copy.deepcopy(other)
        total = mine + theirs
        case["add"] = [serial(total), serial(theirs), serial(mine)]
        plain = text(rng, 4)
        case["plain"] = plain
        case["add_str"] = serial(copy.deepcopy(st) + plain)
        case["lt"] = [st < other, st <= other, st > other, st >= other]
        twice = StyledText()
        twice.unserialize(st.serialize())
        twice.unserialize(other.serialize())
        case["unserialize_twice"] = serial(twice)
        cases.append(case)
    return cases


def arg_json(value):
    if isinstance(value, StyledText):
        return {"styled": json_utils.object_to_dict(value)}
    if isinstance(value, int):
        return {"int": value}
    return {"str": value}


def mod_cases(rng):
    def st(s, *tags):
        return StyledText(s, [StyledTextTag(StyledTextTagType(code), True, [tuple(r)]) for code, r in tags])

    fixed = [
        ("%s and %s", ("a", "b")),
        ("%s and %s", (st("Jean", (0, (0, 4))), st("Marie", (1, (1, 3))))),
        ("%(father)s and %(mother)s", {"father": st("Jean", (0, (0, 4))), "mother": "Marie"}),
        ("%(a)s - %(b)s, %(a)s", {"a": st("xy", (0, (0, 2))), "b": 7}),
        ("%5s|%-4d|%03d|", ("ab", 3, -4)),
        ("[%x %X %o %#x %#o %+d % d]", (255, 3054, 8, 255, 8, 3, 3)),
        ("%.2s|%5.3x|%#5.3x|%-05d|%05s", ("abcdef", 10, 10, 3, "ab")),
        ("%c%c", (65, "z")),
        ("%ld %i %u", (5, 6, 7)),
        ("100%% %s", ("x",)),
        ("100%% %s", (st("y", (0, (0, 1))), "x")),
        ("%s", "single"),
        ("%s!", st("solo", (2, (1, 3)))),
        ("%d", "x"),
        ("%(a)s", ("x",)),
        ("%s %s", ("x",)),
        ("%s", ("x", "y")),
        ("no format", ()),
        ("no format", ("x",)),
        ("%(missing)s", {"a": "x"}),
        ("%s!%s", (st("ab%d"), "x")),
        ("%s %s", (st("5%"), "x")),
        ("%y", (1,)),
        ("trailing %", ()),
        ("%(a", {"a": 1}),
        ("é%sé%sé", (st("🙂🙂", (1, (0, 2))), st("ß", (0, (0, 1))))),
    ]
    cases = []
    for template, args in fixed:
        base = StyledText(template, [StyledTextTag(StyledTextTagType(5), "#FF0000", [(0, 2)])])
        if isinstance(args, dict):
            enc = {"map": [[k, arg_json(v)] for k, v in args.items()]}
            params = list(args.values())
        elif isinstance(args, tuple):
            enc = {"tuple": [arg_json(v) for v in args]}
            params = list(args)
        else:
            enc = {"single": arg_json(args)}
            params = [args]
        try:
            result = serial(base % args)
        except (TypeError, ValueError, KeyError, IndexError) as err:
            result = {"error": type(err).__name__}
        after = [serial(p) if isinstance(p, StyledText) else None for p in params]
        cases.append({"template": json_utils.object_to_dict(base), "args": enc, "result": result, "params_after": after})
    return cases


def note_cases(rng):
    cases = []
    for _ in range(300):
        n = note(rng)
        case = {"obj": json_utils.object_to_dict(n)}
        case.update(common(rng, n))
        case["links"] = [list(link) for link in n.get_links()]
        has = []
        for _ in range(4):
            c, h = rng.choice(CLASSES + ["Tag"]), rng.choice(HANDLES + ["t1"])
            has.append([c, h, n.has_handle_reference(c, h)])
        case["has"] = has
        c = rng.choice(CLASSES)
        hl = rng.sample(HANDLES, rng.randint(0, 3))
        removed = copy.deepcopy(n)
        removed.remove_handle_references(c, hl)
        case["remove"] = [c, hl, serial(removed)]
        c, old, new = rng.choice(CLASSES), rng.choice(HANDLES), rng.choice(["new", "h1", ""])
        replaced = copy.deepcopy(n)
        replaced.replace_handle_reference(c, old, new)
        case["replace"] = [c, old, new, serial(replaced)]
        other = note(rng)
        merged = copy.deepcopy(n)
        merged.merge(other)
        case["other"] = json_utils.object_to_dict(other)
        case["merge"] = serial(merged)
        case["get"] = n.get()
        cases.append(case)
    return cases


def tag_cases(rng):
    cases = []
    tags = [tag(rng) for _ in range(120)]
    for t in tags:
        case = {"obj": json_utils.object_to_dict(t)}
        case.update(common(rng, t))
        other = rng.choice(tags)
        case["other"] = json_utils.object_to_dict(other)
        case["is_empty"] = t.is_empty()
        case["are_equal"] = [t.are_equal(other), t.are_equal(None)]
        cases.append(case)
    return cases


def main():
    rng = random.Random(20261221)
    out = {
        "styled": styled_cases(rng),
        "mod": mod_cases(rng),
        "notes": note_cases(rng),
        "tags": tag_cases(rng),
        "schemas": {cls.__name__: cls.get_schema() for cls in (StyledTextTag, StyledText, Note, Tag)},
        "secondary_fields": {cls.__name__: [list(f) for f in cls.get_secondary_fields()] for cls in (Note, Tag)},
    }
    OUT.write_text(json.dumps(jsonable(out), ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"{sum(len(v) for k, v in out.items() if isinstance(v, list))} cases written to {OUT.relative_to(gramps_shim.ROOT)}")


if __name__ == "__main__":
    main()
