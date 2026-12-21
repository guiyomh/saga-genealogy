"""Load pure Gramps modules from upstream/ without the GTK parts of the gramps package.

`gramps/gen/const.py` imports `gi`, and `gramps/gen/config.py` reads the user's preferences. This shim registers empty `gramps`, `gramps.gen` and `gramps.gen.lib` packages, an English `GRAMPS_LOCALE` and an in-memory `config` holding the Gramps defaults, then loads the real modules asked for by file path, so that their relative imports resolve to other real modules or to these stand-ins.
"""

import importlib.util
import sys
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
GRAMPS = ROOT / "upstream" / "gramps"

# The defaults of the preferences that the shimmed modules read (gramps/gen/config.py).
CONFIG_DEFAULTS = {
    "behavior.date-about-range": 50,
    "behavior.date-after-range": 50,
    "behavior.date-before-range": 50,
    "behavior.max-age-prob-alive": 110,
    "preferences.february-29": 0,
    "preferences.age-rounded-year": True,
    "preferences.family-relation-type": 3,
}


class _Config:
    def __init__(self):
        self.values = dict(CONFIG_DEFAULTS)

    def get(self, key):
        return self.values[key]

    def set(self, key, value):
        self.values[key] = value


class _EnglishTranslation:
    """Untranslated catalogue, like gettext.NullTranslations with Gramps' sgettext."""

    def gettext(self, msgid, context=""):
        return msgid

    def sgettext(self, msgid, context=""):
        if "\x04" in msgid:
            context, msgid = msgid.split("\x04")
        return msgid

    def ngettext(self, singular, plural, n):
        return singular if n == 1 else plural


class _Locale:
    translation = _EnglishTranslation()


def _package(name, path):
    module = types.ModuleType(name)
    module.__path__ = [str(path)]
    sys.modules[name] = module
    return module


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def setup():
    """Register the stand-ins; return the in-memory config."""
    if "gramps.gen.config" in sys.modules:
        return sys.modules["gramps.gen.config"].config
    _package("gramps", GRAMPS)
    _package("gramps.gen", GRAMPS / "gen")
    _package("gramps.gen.lib", GRAMPS / "gen" / "lib")
    config_module = types.ModuleType("gramps.gen.config")
    config_module.config = _Config()
    sys.modules["gramps.gen.config"] = config_module
    const_module = types.ModuleType("gramps.gen.const")
    const_module.GRAMPS_LOCALE = _Locale()
    sys.modules["gramps.gen.const"] = const_module
    _load("gramps.gen.errors", GRAMPS / "gen" / "errors.py")
    _load("gramps.gen.lib.baseobj", GRAMPS / "gen" / "lib" / "baseobj.py")
    _load("gramps.gen.lib.gcalendar", GRAMPS / "gen" / "lib" / "gcalendar.py")
    return config_module.config


def load_date():
    """The real gramps/gen/lib/date.py."""
    setup()
    if "gramps.gen.lib.date" in sys.modules:
        return sys.modules["gramps.gen.lib.date"]
    return _load("gramps.gen.lib.date", GRAMPS / "gen" / "lib" / "date.py")


def load_lib(name):
    """The real gramps/gen/lib/<name>.py, for a module that needs only the stand-ins and other `gramps/gen/lib` modules."""
    setup()
    full = f"gramps.gen.lib.{name}"
    if full in sys.modules:
        return sys.modules[full]
    return _load(full, GRAMPS / "gen" / "lib" / f"{name}.py")
