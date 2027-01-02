#!/usr/bin/env python3
"""Spoil a copy of the site just built, one way at a time: check.py must see each of them."""

import json
import shutil
import tempfile
import unittest
from pathlib import Path

from check import check

SITE = Path(__file__).resolve().parent
RELEASE = json.loads((SITE / ".released/release.json").read_text("utf-8"))


class Spoiled(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.public = Path(folder.name) / "public"
        shutil.copytree(SITE / "public", self.public)

    def append(self, file, text):
        path = next(self.public.glob(file))
        path.write_text(path.read_text("utf-8") + text, "utf-8")

    def assert_seen(self, words):
        faults = check(self.public, RELEASE)
        self.assertTrue(any(words in fault for fault in faults), faults)

    def test_the_site_as_built_has_no_fault(self):
        self.assertEqual(check(self.public, RELEASE), [])

    def test_a_missing_page(self):
        (self.public / "guide/doublons/index.html").unlink()
        self.assert_seen("leads nowhere")

    def test_a_missing_place_in_a_page(self):
        self.append("index.html", '<a href="/saga-genealogy/guide/doublons/#nowhere">x</a>')
        self.assert_seen("names a place")

    def test_a_missing_picture_for_sharing(self):
        (self.public / "captures/fr/partage.png").unlink()
        self.assert_seen("partage.png leads nowhere")

    def test_a_missing_font(self):
        next(self.public.glob("fonts/*.woff2")).unlink()
        self.assert_seen("is missing")

    def test_what_is_asked_of_another_site(self):
        for file, text in (
            ("index.html", '<script src="https://example.org/x.js"></script>'),
            ("index.html", '<img src="//example.org/x.png">'),
            ("index.html", '<p style="background:url(https://example.org/x.png)">x</p>'),
            ("index.html", '<style>@import "https://example.org/x.css";</style>'),
            ("css/*.css", '@import "https://example.org/x.css";'),
            ("js/*.js", 'fetch("https://example.org/x")'),
        ):
            with self.subTest(text):
                path = next(self.public.glob(file))
                before = path.read_text("utf-8")
                self.append(file, text)
                self.assert_seen("asked of another site")
                path.write_text(before, "utf-8")

    def test_another_version(self):
        self.append("index.html", "<p>Saga 0.0.1</p>")
        self.assert_seen("0.0.1")

    def test_a_file_that_is_not_of_the_version(self):
        self.append("en/index.html", '<a href="https://github.com/guiyomh/saga-genealogy/releases/download/v0.0.1/Saga.dmg">x</a>')
        self.assert_seen("the files offered")

    def test_a_page_without_its_translation(self):
        (self.public / "en/guide/duplicates/index.html").unlink()
        self.assert_seen("in the other language")


if __name__ == "__main__":
    unittest.main()
