"""Stand-ins for the GTK modules a Gramps tool imports, so that its computation can run headless.

The oracle has no PyGObject. `install()` adds an import hook that answers `gi`, `gi.repository` and every `gramps.gui` module (plus `gramps.plugins.lib.libpersonview`) with a module whose every attribute is a new subclass of `Stub`: a class that accepts any arguments, and whose instances answer any attribute and any call with another `Stub`. The tools' windows then build nothing, and the fixtures call the tools' computing methods.
"""

import importlib.abc
import importlib.machinery
import sys
import types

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


class _StubModule(types.ModuleType):
    def __getattr__(self, name):
        if name.startswith("__"):
            raise AttributeError(name)
        return stub_class(name)


class _Finder(importlib.abc.MetaPathFinder, importlib.abc.Loader):
    def find_spec(self, fullname, path, target=None):
        if any(fullname == p or fullname.startswith(p + ".") for p in PREFIXES):
            return importlib.machinery.ModuleSpec(fullname, self, is_package=True)
        return None

    def create_module(self, spec):
        module = _StubModule(spec.name)
        module.__path__ = []
        return module

    def exec_module(self, module):
        pass


def install():
    for name in list(sys.modules):
        if any(name == p or name.startswith(p + ".") for p in PREFIXES):
            del sys.modules[name]
    sys.meta_path.insert(0, _Finder())
