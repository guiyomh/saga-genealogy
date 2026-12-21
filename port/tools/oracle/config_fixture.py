#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/config_oracle.json: Gramps' preferences (gramps/gen/config.py, gramps/gen/utils/configmanager.py, cast.py).

Records:
- `registry`: every setting of `CONFIGMAN` after import, in order, with the `repr` of its value and of its default; the user home is written `$HOME` and the user data directory `$USER_DATA`;
- `save`: the `.ini` text `ConfigManager.save` writes for settings of every type, some changed, with comments, at the oracle's fixed time;
- `load`: for `.ini` texts (Gramps' own, hand-written, broken), the settings `load` leaves, as `repr`; values are literals or names, since Saga reads literals only where Gramps evaluates any expression (`port/notes.md`, M6);
- `repr`: `repr` of floats and strings, `str` of values;
- `cast`: `get_type_converter(value)(text)` for each type and text, or the exception's name.
"""

import random
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import write  # noqa: E402
import gramps_cli  # noqa: E402

gramps_cli.load()

from gramps.gen import const  # noqa: E402
from gramps.gen.config import config  # noqa: E402
from gramps.gen.utils.cast import get_type_converter  # noqa: E402
from gramps.gen.utils.configmanager import ConfigManager  # noqa: E402


def norm(text):
    return text.replace(const.USER_DATA, "$USER_DATA").replace(const.USER_HOME, "$HOME")


def registry():
    out = []
    for section, settings in config.data.items():
        for setting, value in settings.items():
            key = f"{section}.{setting}"
            out.append({"key": key, "value": norm(repr(value)), "default": norm(repr(config.get_default(key)))})
    return out


def sample_manager(path):
    cm = ConfigManager(path)
    cm.register("behavior.flag", True)
    cm.register("behavior.other-flag", False)
    cm.register("behavior.count", 3)
    cm.register("behavior.ratio", 0.5)
    cm.register("behavior.big", 1e16)
    cm.register("behavior.small", 1e-05)
    cm.register("behavior.text", "it's \"quoted\"\tand\\back")
    cm.register("behavior.unicode", "Raötröme ✝ \u00a0")
    cm.register("behavior.empty-list", [])
    cm.register("behavior.nested", [["privacy", 0], ["living", 1]])
    cm.register("behavior.tuple", (1, "a"))
    cm.register("behavior.single", ("x",))
    cm.register("behavior.dict", {"a": "apple", "b": [1, 2.5, None]})
    cm.register("a-first.zz", "last")
    cm.register("a-first.aa", "first")
    cm.set("behavior.other-flag", True)
    cm.set("behavior.count", 7)
    cm.set("behavior.ratio", 2)
    cm.set("behavior.text", "changed")
    return cm


LOAD_CASES = [
    "[behavior]\nflag=0\ncount=12\nratio=3\ntext='new'\nunknown='kept'\n",
    "[Behavior]\nFLAG=1\nCount = 4\n;;count=99\n# comment\n",
    "[behavior]\ncount='wrong type'\nflag='yes'\nratio=None\ntext=12\n",
    "[behavior]\ntext=u'old style'\nnested=[u'a', u'b']\nbig=inf\nsmall=undefined_name\n",
    "[behavior]\nnested=[\n  ['privacy', 0],\n  ['living', 1]]\ncount=5\n",
    "[DEFAULT]\ncount=9\n[behavior]\nflag=1\n[newsection]\nx=1\n",
    "count=1\n",
    "[behavior]\ncount=1\ncount=2\n",
    "[behavior]\ncount=1\n[behavior]\nflag=1\n",
    "[behavior]\ncount=1\nnot an option\n",
    "[behavior]\ncount: 8\ntext:'colon'\n",
    "[behavior]\ncount=0x1f\nratio=1_000.5\ntext='a' 'b'\n",
]


def load_cases(tmp):
    cases = []
    for ix, text in enumerate(LOAD_CASES):
        path = Path(tmp) / f"load{ix}.ini"
        path.write_text(text, encoding="utf-8")
        cm = sample_manager(str(Path(tmp) / "unused.ini"))
        cm.load(str(path))
        data = {f"{s}.{k}": repr(v) for s, settings in cm.data.items() for k, v in settings.items()}
        cases.append({"text": text, "data": data})
    # Old style: untyped values, converted to the type of the default.
    path = Path(tmp) / "keys.ini"
    path.write_text("[behavior]\nflag=True\ncount=12\nratio=2.5\ntext=plain text\nnested=x\nunknown=1\n", encoding="utf-8")
    cm = sample_manager(str(Path(tmp) / "unused.ini"))
    cm.load(str(path), oldstyle=True)
    data = {f"{s}.{k}": repr(v) for s, settings in cm.data.items() for k, v in settings.items()}
    cases.append({"text": path.read_text(encoding="utf-8"), "oldstyle": True, "data": data})
    return cases


def repr_cases():
    rng = random.Random(20261221)
    floats = [0.1, 0.2 + 0.1, 1 / 3, 2.0, 100.0, 1e15, 1e16, 1.5e16, 123456789012345.6, 1e-4, 9.99e-5, 1e-7, -0.0, 5e-324, 1.7976931348623157e308]
    floats += [rng.uniform(-1e6, 1e6) for _ in range(30)] + [rng.random() * 10 ** rng.randint(-30, 30) for _ in range(30)]
    strings = ["", "plain", "it's", 'say "hi"', "both ' and \"", "tab\there", "new\nline", "\\", "\x00\x1f\x7f\x80\x9f", "é ✝ 中文", "\u00a0\u00ad\u2028\u200b\ufeff\u3000", "\U0001F600", "\ue000"]
    values = [True, False, None, 3, -7, 2.5, "text", [1, "a", [None]], (1,), (), {"k": (1, 2)}]
    return {
        "floats": [[f.hex(), repr(f)] for f in floats],
        "strings": [[s, repr(s)] for s in strings],
        "str": [[repr(v), str(v)] for v in values],
    }


def cast_cases():
    out = []
    for value in [True, 1, 1.5, "s", [1], ()]:
        for text in ["1", "0", "True", "true", "yes", " 12 ", "1.5", "1e3", "abc", "", "1_000", "-3"]:
            try:
                result = repr(get_type_converter(value)(text))
            except Exception as err:  # noqa: BLE001
                result = {"error": type(err).__name__}
            out.append({"value": repr(value), "text": text, "result": result})
    return out


def main():
    with tempfile.TemporaryDirectory() as tmp:
        cm = sample_manager(str(Path(tmp) / "sub" / "sample.ini"))
        cm.save(comments=["first comment ;", ";; second"])
        saved = (Path(tmp) / "sub" / "sample.ini").read_text(encoding="utf-8")
        data = {
            "registry": registry(),
            "save": saved,
            "load": load_cases(tmp),
            "repr": repr_cases(),
            "cast": cast_cases(),
        }
    write("config_oracle.json", data)


if __name__ == "__main__":
    main()
