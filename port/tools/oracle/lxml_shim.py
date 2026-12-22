"""A stand-in for the part of `lxml.etree` that gramps/gen/merge/test/merge_ref_test.py uses, over Python's `xml.etree.ElementTree`.

The oracle runs without lxml. The test builds its expected documents with `fromstring`, `xpath` (only paths of the form `//g:a[@k='v']/g:b`), `getparent`, `remove`, `addnext`, `SubElement`, `deepcopy` and `tostring`; this module gives those, with lxml's meaning: `remove_blank_text` drops text made of blanks, `addnext` moves the element after this one, `xpath` returns a list.
"""

import copy
import re
import types
import xml.etree.ElementTree as _ET


class _Element(_ET.Element):
    """An element that knows its parent, as lxml's do."""

    def getparent(self):
        return getattr(self, "_parent", None)

    def _adopt(self):
        for child in list(self):
            child._parent = self
            child._adopt()

    def append(self, child):
        super().append(child)
        child._parent = self

    def insert(self, index, child):
        super().insert(index, child)
        child._parent = self

    def remove(self, child):
        super().remove(child)
        child._parent = None

    def addnext(self, other):
        old = other.getparent()
        if old is not None:
            old.remove(other)
        parent = self.getparent()
        parent.insert(list(parent).index(self) + 1, other)

    def xpath(self, path, namespaces=None):
        namespaces = namespaces or {}

        def qualify(match):
            return "{%s}%s" % (namespaces[match.group(1)], match.group(2))

        assert path.startswith("//"), path
        query = ".//" + re.sub(r"(\w+):(\w+)", qualify, path[2:])
        root = self
        while root.getparent() is not None:
            root = root.getparent()
        holder = _Element("holder")
        _ET.Element.append(holder, root)
        found = holder.findall(query)
        _ET.Element.remove(holder, root)
        return found

    def __deepcopy__(self, memo):
        new = _Element(self.tag, dict(self.attrib))
        new.text, new.tail = self.text, self.tail
        for child in self:
            new.append(copy.deepcopy(child, memo))
        return new


def _strip_blanks(element):
    if element.text is not None and not element.text.strip():
        element.text = None
    if element.tail is not None and not element.tail.strip():
        element.tail = None
    for child in element:
        _strip_blanks(child)


class XMLParser:
    def __init__(self, remove_blank_text=False):
        self.remove_blank_text = remove_blank_text


def fromstring(text, parser=None):
    if isinstance(text, str):
        text = text.encode("utf-8")
    # ElementTree refuses the DOCTYPE's external identifier only when it resolves it; it does not.
    builder = _ET.TreeBuilder(element_factory=_Element)
    root = _ET.fromstring(text, parser=_ET.XMLParser(target=builder))
    root._parent = None
    root._adopt()
    if parser is not None and parser.remove_blank_text:
        _strip_blanks(root)
    return root


def SubElement(parent, tag, attrib=None, **extra):
    attrs = dict(attrib or {})
    attrs.update(extra)
    child = _Element(tag, attrs)
    parent.append(child)
    return child


def tostring(element, pretty_print=False, encoding=None):
    if element.tag.startswith("{"):
        # Serialize the document's namespace as the default one, as lxml keeps it, not as `ns0:`.
        _ET.register_namespace("", element.tag[1:].split("}")[0])
    return _ET.tostring(element, encoding="utf-8")


_Element.__module__ = __name__
_ElementType = _Element

def parse(source, parser=None):
    """`ET.parse` of the stylesheet: unused, the canonical form is computed without XSLT."""
    return None


def XSLT(doc):
    return None


etree = types.ModuleType("lxml.etree")
etree.parse = parse
etree.XSLT = XSLT
etree.XMLParser = XMLParser
etree.fromstring = fromstring
etree.SubElement = SubElement
etree.tostring = tostring
etree._Element = _Element


def install():
    """Register this module as `lxml` and `lxml.etree`."""
    import sys

    lxml = types.ModuleType("lxml")
    lxml.etree = etree
    sys.modules["lxml"] = lxml
    sys.modules["lxml.etree"] = etree
