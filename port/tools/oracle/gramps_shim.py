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

    def lexgettext(self, msgid, context=""):
        # GrampsTranslations.lexgettext on an untranslated catalogue.
        variants = self.sgettext(msgid, context).split("|")
        if len(variants) > 1:
            from gramps.gen.utils.grampstranslation import Lexeme  # noqa: PLC0415

            return Lexeme([v.split("=") for v in variants])
        return variants[0]


class _Locale:
    """Stand-in for GrampsLocale: an English catalogue for any locale name, unless a translation is given."""

    translation = _EnglishTranslation()

    encoding = "utf-8"

    def __init__(self, lang="C", translation=None, **kwargs):
        self.lang = lang
        self.calendar = lang
        if translation is not None:
            self.translation = translation


_TRANSLATIONS = {}


def translation_for(code):
    """The real Gramps translation for a catalogue code such as "fr": upstream/po/<code>.po compiled with GNU msgfmt, as Gramps' setup.py does, and read with GrampsTranslations."""
    if code in _TRANSLATIONS:
        return _TRANSLATIONS[code]
    import subprocess
    import tempfile

    load_datehandler()
    translations = sys.modules["gramps.gen.utils.grampstranslation"]
    with tempfile.TemporaryDirectory() as tmp:
        mo = Path(tmp) / f"{code}.mo"
        subprocess.run(["msgfmt", str(ROOT / "upstream" / "po" / f"{code}.po"), "-o", str(mo)], check=True)
        with mo.open("rb") as fp:
            _TRANSLATIONS[code] = translations.GrampsTranslations(fp)
    return _TRANSLATIONS[code]


def load_language(code):
    """The real gramps/gen/datehandler/_date_<code>.py, which registers its classes in _datehandler."""
    load_datehandler()
    name = f"gramps.gen.datehandler._date_{code}"
    if name in sys.modules:
        return sys.modules[name]
    return _load(name, GRAMPS / "gen" / "datehandler" / f"_date_{code}.py")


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


class _OrJson(types.ModuleType):
    """Stand-in for orjson, which json_utils.py imports: compact UTF-8 JSON as bytes, as orjson writes it."""

    def __init__(self):
        super().__init__("orjson")

    @staticmethod
    def dumps(obj, default=None):
        import json

        return json.dumps(obj, default=default, ensure_ascii=False, separators=(",", ":")).encode()

    @staticmethod
    def loads(data):
        import json

        return json.loads(data)


def setup():
    """Register the stand-ins; return the in-memory config."""
    if "gramps.gen.config" in sys.modules:
        return sys.modules["gramps.gen.config"].config
    _package("gramps", GRAMPS)
    _package("gramps.gen", GRAMPS / "gen")
    _package("gramps.gen.lib", GRAMPS / "gen" / "lib")
    sys.modules.setdefault("orjson", _OrJson())
    config_module = types.ModuleType("gramps.gen.config")
    config_module.config = _Config()
    sys.modules["gramps.gen.config"] = config_module
    const_module = types.ModuleType("gramps.gen.const")
    const_module.GRAMPS_LOCALE = _Locale()
    const_module.ARABIC_COMMA = "،"  # gramps/gen/const.py, for _date_ar.py
    sys.modules["gramps.gen.const"] = const_module
    _load("gramps.gen.errors", GRAMPS / "gen" / "errors.py")
    _load("gramps.gen.lib.baseobj", GRAMPS / "gen" / "lib" / "baseobj.py")
    _load("gramps.gen.lib.gcalendar", GRAMPS / "gen" / "lib" / "gcalendar.py")
    return config_module.config


def load_datehandler():
    """The real _datestrings, _dateparser, _datedisplay and _datehandler modules, without the package __init__ that imports every language."""
    load_date()
    if "gramps.gen.datehandler._datehandler" in sys.modules:
        return sys.modules["gramps.gen.datehandler._datehandler"]
    _package("gramps.gen.utils", GRAMPS / "gen" / "utils")
    _package("gramps.gen.datehandler", GRAMPS / "gen" / "datehandler")
    locale_module = types.ModuleType("gramps.gen.utils.grampslocale")
    locale_module.GrampsLocale = _Locale
    sys.modules["gramps.gen.utils.grampslocale"] = locale_module
    constfunc = types.ModuleType("gramps.gen.constfunc")
    constfunc.win = lambda: False
    sys.modules["gramps.gen.constfunc"] = constfunc
    # grampstranslation.py needs only the Python standard library.
    _load("gramps.gen.utils.grampstranslation", GRAMPS / "gen" / "utils" / "grampstranslation.py")
    const = sys.modules["gramps.gen.const"]
    const.GRAMPS_LOCALE = _Locale("C")
    for name in ("_datestrings", "_dateparser", "_datedisplay", "_datehandler"):
        _load(f"gramps.gen.datehandler.{name}", GRAMPS / "gen" / "datehandler" / f"{name}.py")
    return sys.modules["gramps.gen.datehandler._datehandler"]


def load_date():
    """The real gramps/gen/lib/date.py."""
    setup()
    if "gramps.gen.lib.date" in sys.modules:
        return sys.modules["gramps.gen.lib.date"]
    return _load("gramps.gen.lib.date", GRAMPS / "gen" / "lib" / "date.py")


def load_datehandler_package(lang):
    """A `gramps.gen.datehandler` package as its `__init__.py` sets it up for `lang`, limited to the English handlers: `parser`, `displayer`, `get_date_formats`, `set_format`."""
    handler = load_datehandler()
    package = sys.modules["gramps.gen.datehandler"]
    locale = _Locale(lang)
    lang_full = lang.split(".")[0]
    short = lang_full.split("_")[0]
    parser_class = handler.LANG_TO_PARSER.get(lang_full) or handler.LANG_TO_PARSER.get(short) or handler.LANG_TO_PARSER["C"]
    display_class = handler.LANG_TO_DISPLAY.get(lang_full) or handler.LANG_TO_DISPLAY.get(short) or handler.LANG_TO_DISPLAY["C"]
    package.parser = parser_class(plocale=locale)
    package.displayer = display_class(0, blocale=locale)
    package.LANG_TO_DISPLAY = handler.LANG_TO_DISPLAY
    sys.modules["gramps.gen.const"].GRAMPS_LOCALE = locale

    def get_date_formats(flocale=locale):
        cls = handler.LANG_TO_DISPLAY.get(flocale.lang) or handler.LANG_TO_DISPLAY["C"]
        return tuple(flocale.translation.sgettext(fmt) for fmt in cls(0).formats)

    def set_format(value):
        package.displayer.set_format(value)

    package.get_date_formats = get_date_formats
    package.set_format = set_format
    return package


def load_lib(name):
    """The real gramps/gen/lib/<name>.py, for a module that needs only the stand-ins and other `gramps/gen/lib` modules."""
    setup()
    full = f"gramps.gen.lib.{name}"
    if full in sys.modules:
        return sys.modules[full]
    return _load(full, GRAMPS / "gen" / "lib" / f"{name}.py")


def load_lib_package():
    """Every module of gramps/gen/lib, with its classes set on the `gramps.gen.lib` package as `gramps/gen/lib/__init__.py` does, so that `json_utils.data_to_object` finds a class by name. Returns the package."""
    import inspect

    setup()
    package = sys.modules["gramps.gen.lib"]
    if getattr(package, "_saga_loaded", False):
        return package
    for path in sorted((GRAMPS / "gen" / "lib").glob("*.py")):
        if path.name == "__init__.py":
            continue
        load_lib(path.stem)
    for name, module in list(sys.modules.items()):
        if name.startswith("gramps.gen.lib.") and module is not None:
            for key, value in vars(module).items():
                if inspect.isclass(value) and value.__module__ == name:
                    setattr(package, key, value)
    package._saga_loaded = True
    return package
