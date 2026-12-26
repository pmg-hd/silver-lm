#!/usr/bin/env python3
"""Collects the licence texts of every library compiled into the game.

Usage: tools/third_party_licences.py <target triple> > THIRD_PARTY_LICENSES.txt

Reads what Cargo resolves for the target, so the list cannot go out of date. Needs the sources
that a build has already downloaded and nothing else.
"""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

LICENCE = re.compile(r"^(LICEN[CS]E|COPYING|NOTICE|UNLICENSE)", re.IGNORECASE)
CODE = {".c", ".h", ".cmake", ".rs", ".py", ".sh", ".pl"}
MIT = """\
Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge, publish, distribute,
sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT
NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM,
DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT
OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""


def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], check=True, stdout=subprocess.PIPE, text=True).stdout


def shipped(target):
    """Packages from outside this repository that end up in the binary."""
    tree = cargo("tree", "--locked", "--target", target, "-p", "silver", "-e", "normal", "--prefix", "none", "-f", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    data = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform", target))
    # SDL itself is C code that a build script compiles and links, which the tree does not show.
    compiled = lambda p: (p["name"], f"v{p['version']}") in used or p["name"] == "sdl3-src"
    found = [p for p in data["packages"] if p["source"] and compiled(p)]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


def texts(package):
    root = Path(package["manifest_path"]).parent
    # Libraries bundle others, each with its own licence.
    for path in sorted(root.rglob("*")):
        if path.is_file() and LICENCE.match(path.name) and path.suffix.lower() not in CODE:
            text = path.read_text(encoding="utf-8", errors="replace").strip()
            if text:
                yield text


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    packages = shipped(sys.argv[1])
    users = defaultdict(list)
    silent = []
    apache = None
    for package in packages:
        name = f"{package['name']} {package['version']}"
        found = list(dict.fromkeys(texts(package)))
        for text in found:
            users[text].append(name)
            if apache is None and "Apache License" in text and "END OF TERMS AND CONDITIONS" in text:
                apache = text
        if not found:
            silent.append(package)
    for package in silent:
        name = f"{package['name']} {package['version']}"
        if "MIT" in (package["license"] or ""):
            authors = ", ".join(package["authors"]) or f"the authors of {package['name']}"
            users[f"MIT License\n\nCopyright (c) {authors}\n\n{MIT}"].append(name)
        elif apache and "Apache-2.0" in (package["license"] or ""):
            users[apache].append(name)
        else:
            sys.exit(f"no licence text for {name} ({package['license']})")

    out = ["Silver and the Last Meridian contains the following open source software.", ""]
    for package in packages:
        out.append(f"{package['name']} {package['version']}: {package['license']}  {package['repository'] or ''}".rstrip())
    out.append("Rust standard library: MIT OR Apache-2.0  https://github.com/rust-lang/rust")
    for text, names in users.items():
        out += ["", "=" * 96, "Used by " + ", ".join(names), "=" * 96, "", text]
    sys.stdout.reconfigure(encoding="utf-8")
    print("\n".join(out))


if __name__ == "__main__":
    main()
