#!/usr/bin/env python3
"""Builds the font subsets shipped in assets/fonts.

Inputs (all SIL Open Font License 1.1):
  * @fontsource/cinzel and @fontsource/figtree npm packages, extracted under --fontsource/<name>;
  * the Noto Serif/Sans CJK collections of the Debian/Ubuntu package `fonts-noto-cjk`.

Japanese keeps JIS X 0208 level 1 plus kana, punctuation and full width forms, so new lines can be
written without touching the fonts. Every character already used by assets/locales is added too.

Requires: fontTools, brotli (woff2 input), skia-pathops (overlap removal: overlapping contours
would show up as seams inside distance field glyphs).
"""

import argparse
import json
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTCollection, TTFont
from fontTools.ttLib.removeOverlaps import removeOverlaps

ROOT = Path(__file__).resolve().parents[3]
OUT = ROOT / "assets/fonts"

LATIN = [
    ("cinzel", "cinzel-latin-500-normal.woff2", "Cinzel-Medium.ttf"),
    ("figtree", "figtree-latin-500-normal.woff2", "Figtree-Medium.ttf"),
    ("figtree", "figtree-latin-600-normal.woff2", "Figtree-SemiBold.ttf"),
]
JAPANESE = [
    ("NotoSerifCJK-Regular.ttc", "Noto Serif CJK JP", "NotoSerifJP-Regular.otf"),
    ("NotoSansCJK-Regular.ttc", "Noto Sans CJK JP", "NotoSansJP-Regular.otf"),
]


def jis_level_1():
    """JIS X 0208 rows 1-8 (symbols, kana, letters) and 16-47 (level 1 kanji)."""
    chars = set()
    for row in [*range(1, 9), *range(16, 48)]:
        for cell in range(1, 95):
            try:
                chars.update(bytes([0xA0 + row, 0xA0 + cell]).decode("euc_jp"))
            except UnicodeDecodeError:
                pass
    return chars


def locale_chars():
    chars = set()
    for file in (ROOT / "assets/locales").glob("*/*.json"):
        for text in json.loads(file.read_text(encoding="utf-8")).values():
            chars.update(text)
    return chars


def options(features):
    opts = subset.Options()
    opts.layout_features = features
    opts.hinting = False
    opts.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
    opts.notdef_outline = True
    opts.glyph_names = False
    return opts


def write(font, chars, features, name):
    tool = subset.Subsetter(options(features))
    tool.populate(unicodes=[ord(c) for c in chars])
    tool.subset(font)
    font.flavor = None
    path = OUT / name
    font.save(path)
    print(f"{name}: {len(font.getBestCmap())} characters, {path.stat().st_size / 1024:.0f} KiB")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fontsource", type=Path, required=True)
    parser.add_argument("--noto", type=Path, default=Path("/usr/share/fonts/opentype/noto"))
    args = parser.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)

    for package, source, name in LATIN:
        font = TTFont(args.fontsource / package / "package/files" / source)
        removeOverlaps(font)
        write(font, [chr(c) for c in font.getBestCmap()], ["kern"], name)

    chars = jis_level_1() | locale_chars() | set("‥…―—–“”‘’・‼⁉")
    for collection, family, name in JAPANESE:
        fonts = TTCollection(args.noto / collection, lazy=True).fonts
        font = next(f for f in fonts if f["name"].getDebugName(1) == family)
        write(font, chars, [], name)


if __name__ == "__main__":
    main()
