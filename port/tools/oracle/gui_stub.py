"""Stand-ins for the GTK modules a Gramps tool imports, so that its computation can run headless.

The oracle has no PyGObject. `install()` adds an import hook that answers `gi`, `gi.repository` and every `gramps.gui` module (plus `gramps.plugins.lib.libpersonview`) with a module whose every attribute is a new subclass of `Stub`: a class that accepts any arguments, and whose instances answer any attribute and any call with another `Stub`. The tools' windows then build nothing, and the fixtures call the tools' computing methods.
"""

import importlib.abc
import importlib.machinery
import importlib.util
import sys
import types
from pathlib import Path

PREFIXES = ("gi", "gramps.gui", "gramps.plugins.lib.libpersonview")


class _StubMeta(type):
    def __getattr__(cls, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return stub_class(name)

    def __iter__(cls):
        return iter(())


def stub_class(name):
    """A new class standing for `name`: distinct classes, so that a tool can derive from two of them."""
    return _StubMeta(name, (Stub,), {})


class Stub(metaclass=_StubMeta):
    def __init__(self, *args, **kwargs):
        pass

    def __getattr__(self, name):
        return Stub()

    def __call__(self, *args, **kwargs):
        return Stub()

    def __iter__(self):
        return iter(())

    def __bool__(self):
        return False


REAL = set()


class _StubModule(types.ModuleType):
    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        if f"{self.__name__}.{name}" in REAL:
            # `from gramps.gui.plug import tool` asks the package first: load the real module.
            return importlib.import_module(f"{self.__name__}.{name}")
        return stub_class(name)


class _Finder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    def __init__(self, real=()):
        self.real = real

    def find_spec(self, fullname, path, target=None):
        if fullname in self.real:
            import gramps  # noqa: PLC0415

            source = Path(gramps.__file__).parent.joinpath(*fullname.split(".")[1:]).with_suffix(".py")
            return importlib.util.spec_from_file_location(fullname, source)
        if any(fullname == p or fullname.startswith(p + ".") for p in PREFIXES):
            return importlib.machinery.ModuleSpec(fullname, self, is_package=True)
        return None

    def create_module(self, spec):
        module = _StubModule(spec.name)
        module.__path__ = []
        return module

    def exec_module(self, module):
        pass


def install(real=()):
    """Answer the GTK modules with stubs; the modules named in `real` (under `gramps.gui`) are loaded from Gramps' sources all the same, their GTK imports answered by stubs."""
    for name in list(sys.modules):
        if any(name == p or name.startswith(p + ".") for p in PREFIXES):
            del sys.modules[name]
    REAL.update(real)
    sys.meta_path.insert(0, _Finder(real))
