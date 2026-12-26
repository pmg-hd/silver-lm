"""Palette and the shared flat rectangles of the metal and cloth atlases."""

from kit.geo import lin

SKIN = lin("#FFE7DB")
SILVER, GOLD = "#C8D0D8", "#E3CDA3"
HAIR_WHITE, HAIR_SKY, HAIR_LAVENDER, HAIR_TIP = lin("#F3F2F7"), lin("#9FE2F4"), lin("#DDB2F0"), lin("#93D2F4")


def add(ctx):
    a = ctx.armor
    ctx.gold = a.rect("gold", 0.02, 0.02, lambda c: c.layer("gold").fill(1.0))
    ctx.plain = a.rect("silver", 0.02, 0.02, lambda c: None)
    ctx.dark = a.rect("dark_steel", 0.02, 0.02, lambda c: c.layer("dark").fill(1.0))
    ctx.dark_chain = a.rect("chain", 0.01, 0.01, lambda c: c.layer("silver_edge").fill(0.35))
    ctx.feather = a.rect("feather", 0.09, 0.028, paint_feather)
    c = ctx.cloth
    ctx.black = c.rect("black", 0.03, 0.03, lambda c: None)
    ctx.leather = c.rect("leather", 0.12, 0.02, paint_leather)


def paint_feather(c):
    """u runs from quill to tip, v across. Dark contours stand in for ink lines between feathers."""
    m = c.h / 2
    c.layer("silver_edge").fill(0.65)
    c.groove([(0.0, m), (c.w * 0.92, m)], 0.0010, (0, 0.5), 0.0005)
    for y in (0.0, c.h):
        c.stroke([(0, y), (c.w, y)], 0.0042, "groove", 0, strength=0.8)
        c.stroke([(0, y), (c.w, y)], 0.0026, "dark", 0)
    for i in range(3):
        x = c.w * (0.28 + 0.2 * i)
        for s in (-1, 1):
            c.stroke([(x, m + s * c.h * 0.12), (x + c.w * 0.16, m + s * c.h * 0.36)], 0.0008, "groove", -0.0002, (0.2, 0.6), 0.45)


def paint_leather(c):
    for y in (0.0022, c.h - 0.0022):
        c.stroke([(0, y), (c.w, y)], 0.0010, "seam", -0.0003)
