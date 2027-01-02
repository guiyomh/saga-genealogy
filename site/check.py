#!/usr/bin/env python3
"""Check the web site that Hugo made in site/public/: links, images, languages, files to download, and nothing asked of another site."""

import json
import re
import sys
from html.parser import HTMLParser
from pathlib import Path
from urllib.parse import unquote, urlsplit

BASE = "/saga-genealogy/"
HOST = "guiyomh.github.io"
LOADS = {("script", "src"), ("img", "src"), ("img", "srcset"), ("source", "src"), ("source", "srcset"), ("iframe", "src"), ("video", "src"), ("audio", "src")}
LOADING_LINKS = {"stylesheet", "icon", "preload", "modulepreload", "preconnect", "dns-prefetch", "manifest"}


class Page(HTMLParser):
    def __init__(self, text):
        super().__init__()
        self.ids, self.links, self.loads, self.alternates, self.language = set(), [], [], {}, None
        self.feed(text)

    def handle_starttag(self, tag, attributes):
        given = dict(attributes)
        if tag == "html":
            self.language = given.get("lang")
        if given.get("id"):
            self.ids.add(given["id"])
        if tag == "a" and "href" in given:
            self.links.append(given["href"] or "")
        for name, value in attributes:
            if (tag, name) in LOADS and value:
                self.loads.append(value)
        if tag == "link":
            kinds = set((given.get("rel") or "").split())
            if kinds & LOADING_LINKS:
                self.loads.append(given.get("href") or "")
            if "alternate" in kinds and given.get("hreflang"):
                self.alternates[given["hreflang"]] = given["href"]


def check(public, release):
    """The faults of the site, as sentences."""
    faults = []
    pages = {path: Page(path.read_text("utf-8")) for path in sorted(public.rglob("*.html"))}
    # Hugo sends /fr/ to the home page with a page that has no language of its own.
    pages = {path: page for path, page in pages.items() if page.links}
    if not pages:
        return [f"no page in {public}"]

    def target(url):
        path = public / unquote(url.path).removeprefix(BASE)
        return path / "index.html" if url.path.endswith("/") else path

    for path, page in pages.items():
        name = path.relative_to(public)
        for link in page.links + page.loads + list(page.alternates.values()):
            url = urlsplit(link)
            if url.netloc and url.netloc != HOST:
                continue
            if url.scheme not in ("", "https"):
                faults.append(f"{name}: {link} is not a link for a web page")
                continue
            if url.path and not url.path.startswith(BASE):
                faults.append(f"{name}: {link} leaves the site")
                continue
            file = target(url) if url.path else path
            if not file.is_file():
                faults.append(f"{name}: {link} leads nowhere")
            elif url.fragment and file.suffix == ".html" and unquote(url.fragment) not in pages[file].ids:
                faults.append(f"{name}: {link} names a place that the page does not have")
        for load in page.loads:
            if urlsplit(load).netloc not in ("", HOST):
                faults.append(f"{name}: {load} is asked of another site")
        if name.name != "404.html":
            other = page.alternates.get({"fr": "en", "en": "fr"}.get(page.language))
            back = pages.get(target(urlsplit(other))) if other else None
            if not back or target(urlsplit(back.alternates.get(page.language, ""))) != path:
                faults.append(f"{name}: the page in the other language does not lead back to it")

    for style in public.rglob("*.css"):
        for address in re.findall(r"url\(([^)]+)\)", style.read_text("utf-8")):
            url = urlsplit(address.strip("'\""))
            if url.netloc or not target(url).is_file():
                faults.append(f"{style.relative_to(public)}: {address} is missing, or asked of another site")

    for home in (public / "index.html", public / "en/index.html"):
        text = home.read_text("utf-8")
        if release["version"] not in text:
            faults.append(f"{home.relative_to(public)}: the version {release['version']} is not named")
        offered = {link for link in pages[home].links if "/releases/download/" in link}
        expected = {file["url"] for file in release["files"] if file["name"].endswith((".dmg", ".exe", ".deb"))}
        if offered != expected:
            faults.append(f"{home.relative_to(public)}: the files offered are not those of the version: {sorted(offered ^ expected)}")
    return faults


def main():
    site = Path(__file__).resolve().parent
    faults = check(site / "public", json.loads((site / ".released/release.json").read_text("utf-8")))
    for fault in faults:
        print(fault, file=sys.stderr)
    print(f"web site: {len(faults)} fault(s)")
    return 1 if faults else 0


if __name__ == "__main__":
    sys.exit(main())
