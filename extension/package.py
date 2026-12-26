#!/usr/bin/env python3
"""Make the folder and the zip of the Geneanet extension for each browser, in target/extension/: `just extension-package`."""

import json
import shutil
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SOURCE = ROOT / "extension/geneanet"
OUT = ROOT / "target/extension"

version = json.loads((SOURCE / "manifest.json").read_text())["version"]
shutil.rmtree(OUT, ignore_errors=True)
for browser in ("firefox", "chrome"):
    folder = OUT / f"saga-geneanet-{browser}"
    shutil.copytree(SOURCE, folder, ignore=shutil.ignore_patterns("test", "chrome", ".DS_Store"))
    if browser == "chrome":
        shutil.copytree(SOURCE / "chrome", folder, dirs_exist_ok=True)
    print(shutil.make_archive(str(OUT / f"saga-geneanet-{browser}-{version}"), "zip", folder))
