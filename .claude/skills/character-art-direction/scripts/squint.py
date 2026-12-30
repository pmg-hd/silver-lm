"""The squint test: a contact sheet as the player sees it from afar, in colour, in grey and in three values.

python3 squint.py OUT/lineup_00.png [OUT/squint.png] [--shrink 10]

With `lineup --cell 640` a shrink of 10 leaves a figure of about 115 pixels, somebody 15 m away on a
1080p screen. Colour shows the palette, grey the contrast between face, hair and clothes, and three values
the big shapes. Whoever cannot be told apart here will not be recognised in the game. Needs Pillow."""

import argparse
import os

from PIL import Image, ImageOps

ENLARGE = 3


def main():
    a = argparse.ArgumentParser()
    a.add_argument("sheet")
    a.add_argument("out", nargs="?")
    a.add_argument("--shrink", type=int, default=10)
    o = a.parse_args()
    sheet = Image.open(o.sheet).convert("RGB")
    small = sheet.resize((max(1, sheet.width // o.shrink), max(1, sheet.height // o.shrink)), Image.LANCZOS)
    grey = ImageOps.grayscale(small)
    three = grey.point(lambda v: 40 if v < 85 else 128 if v < 170 else 230)
    views = [v.convert("RGB").resize((v.width * ENLARGE, v.height * ENLARGE), Image.NEAREST) for v in (small, grey, three)]
    gap = 12
    out = Image.new("RGB", (sum(v.width + gap for v in views) - gap, views[0].height), (24, 26, 32))
    x = 0
    for v in views:
        out.paste(v, (x, 0))
        x += v.width + gap
    path = o.out or os.path.join(os.path.dirname(o.sheet), "squint.png")
    out.save(path)
    print(path)


main()
