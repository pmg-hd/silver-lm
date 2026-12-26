"""Procedural texture painting in atlas space: carved limestone, inlays, metals, wear and moss.

Everything is evaluated on the rasterised surface position, so it does not depend on the unwrap.
Colours are written in sRGB; heights in metres become the tangent space normal map.
"""

import io

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

# --- noise ---------------------------------------------------------------------------------------

_TABLE = np.random.RandomState(7).rand(1 << 16).astype("f4")


def noise(p, frequency, seed=0):
    """Value noise in 0..1 for points p[..., 3]."""
    q = p * np.float32(frequency) + np.float32(seed * 17.31 + 100.0)
    i = np.floor(q)
    f = q - i
    f = f * f * f * (f * (f * 6 - 15) + 10)
    i = i.astype("i8")
    out = 0.0
    for dx in (0, 1):
        wx = f[..., 0] if dx else 1 - f[..., 0]
        hx = (i[..., 0] + dx) * 73856093
        for dy in (0, 1):
            wy = wx * (f[..., 1] if dy else 1 - f[..., 1])
            hy = hx ^ ((i[..., 1] + dy) * 19349663)
            for dz in (0, 1):
                w = wy * (f[..., 2] if dz else 1 - f[..., 2])
                h = hy ^ ((i[..., 2] + dz) * 83492791)
                h = (h ^ (h >> 13)) * 1274126177
                out = out + w * _TABLE[(h ^ (h >> 16)) & 0xFFFF]
    return out


def fbm(p, frequency, octaves=3, seed=0, gain=0.5):
    total, amount, size = 0.0, 0.0, 1.0
    for k in range(octaves):
        total = total + size * noise(p, frequency * 2.03 ** k, seed + k * 3)
        amount += size
        size *= gain
    return total / amount


def spots(p, frequency, seed):
    """Sparse round dimples: one per lattice cell, of random size and place."""
    q = p * np.float32(frequency) + np.float32(seed * 9.7)
    cell = np.floor(q)
    f = q - cell - 0.5
    k = cell.astype("i8")
    h = (k[..., 0] * 73856093) ^ (k[..., 1] * 19349663) ^ (k[..., 2] * 83492791)
    r = [_TABLE[(h * m ^ (h >> 9)) & 0xFFFF] for m in (1, 31, 131, 719)]
    offset = (np.stack(r[:3], -1) - 0.5) * 0.45
    distance = np.linalg.norm(f - offset, axis=-1)
    radius = 0.04 + 0.22 * r[3] ** 3
    return 1 - smooth(radius * 0.7, radius, distance)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    """Blend of values or colours by a scalar or by one weight per texel."""
    if np.ndim(t) and any(np.ndim(x) == 2 or np.shape(x) == (3,) for x in (a, b)):
        t = np.asarray(t)[:, None]
    return a + (b - a) * t


# --- patterns ------------------------------------------------------------------------------------

def knot_tile(height=192):
    """Three strand Norse plait between two fillets, period 2 x 1. Returns (relief, inlay)."""
    w = height * 2
    x = (np.arange(w) + 0.5) / height
    y = ((np.arange(height) + 0.5) / height)[:, None]
    relief = np.zeros((height, w), "f4")
    inlay = np.zeros((height, w), "f4")
    phase = np.pi * x
    strands = []
    for k in range(3):
        a = phase + k * 2 * np.pi / 3
        # A sharper sine bends like a carved ribbon instead of a wave.
        s = np.sin(a)
        centre = 0.5 + 0.245 * np.sign(s) * np.abs(s) ** 0.85
        slope = np.gradient(centre, 1 / height)
        strands.append((np.abs(y - centre) / np.sqrt(1 + slope ** 2), np.sin(2 * a)))
    order = np.argsort(np.stack([z for _, z in strands]), axis=0)
    for level in range(3):
        pick = order[level]
        d = np.choose(pick[None, :], [s[0] for s in strands])
        halo, half = 0.125, 0.092
        inside = d < half
        relief = np.where(d < halo, 0.0, relief)
        inlay = np.where(d < halo, 0.0, inlay)
        relief = np.where(inside, 0.55 + 0.45 * np.sqrt(np.clip(1 - (d / half) ** 2, 0, 1)), relief)
        inlay = np.where(d < 0.030, 1.0, inlay)
    border = np.minimum(y, 1 - y) * np.ones_like(relief)
    relief = np.where(border < 0.105, 0.9, relief)
    relief = np.where((border > 0.045) & (border < 0.065), 0.5, relief)
    return relief.astype("f4"), inlay.astype("f4")


def line_tile(height=64):
    """A single inlay line along a border."""
    y = (np.arange(height) + 0.5) / height
    line = ((y > 0.36) & (y < 0.60)).astype("f4")
    edge = ((y > 0.28) & (y < 0.68)).astype("f4")
    wide = np.ones((1, 8), "f4")
    return (1 - edge * 0.55)[:, None] * wide, line[:, None] * wide


def spiral(cx, cy, radius, start, turns, direction=1, count=60, inner=0.12):
    t = np.linspace(0, 1, count)
    r = radius * (1 - t * (1 - inner))
    a = np.radians(start) + direction * t * turns * 2 * np.pi
    return np.stack([cx + r * np.cos(a), cy + r * np.sin(a)], -1)


def curve(points, count=40):
    points = np.asarray(points, float)
    t = np.linspace(0, 1, count)[:, None]
    n = len(points) - 1
    out, c = 0.0, 1
    for i, p in enumerate(points):
        out = out + c * t ** i * (1 - t) ** (n - i) * p
        c = c * (n - i) // (i + 1)
    return out


def line_art(strokes, size=512, over=3):
    """Strokes = [(points in -1..1 with y down, width)...]. Returns (relief, inlay)."""
    n = size * over
    solid, thin = Image.new("L", (n, n)), Image.new("L", (n, n))
    draws = ImageDraw.Draw(solid), ImageDraw.Draw(thin)
    for points, width in strokes:
        q = [((x * 0.5 + 0.5) * n, (y * 0.5 + 0.5) * n) for x, y in points]
        for draw, k in zip(draws, (1.0, 0.42)):
            w = max(1, int(width * k * n / 2))
            draw.line(q, fill=255, width=w, joint="curve")
            for x, y in (q[0], q[-1]):
                draw.ellipse([x - w / 2, y - w / 2, x + w / 2, y + w / 2], fill=255)
    solid = solid.resize((size, size), Image.BOX).filter(ImageFilter.GaussianBlur(1.2))
    thin = thin.resize((size, size), Image.BOX)
    return np.asarray(solid, "f4") / 255, np.asarray(thin, "f4") / 255


def both(strokes):
    return strokes + [(np.asarray(p) * [-1, 1], w) for p, w in strokes]


def scroll_art():
    """Symmetric volutes growing from a stem, as on Silver's plates."""
    w = 0.075
    s = [(curve([(0.0, 0.92), (0.05, 0.40), (0.62, 0.45), (0.66, 0.0)]), w),
         (spiral(0.40, 0.0, 0.27, 0, 1.55, -1), w),
         (curve([(0.03, 0.42), (0.10, 0.05), (0.02, -0.30), (0.20, -0.52)]), w * 0.9),
         (spiral(0.40, -0.52, 0.20, 180, 1.35, 1), w * 0.9),
         (curve([(0.66, 0.05), (0.72, -0.30), (0.78, -0.50), (0.62, -0.86)]), w * 0.8),
         (curve([(0.30, 0.58), (0.60, 0.72), (0.72, 0.62), (0.86, 0.34)]), w * 0.8)]
    s = both(s)
    s += [(np.array([(0, -0.95), (0.10, -0.72), (0, -0.45), (-0.10, -0.72), (0, -0.95)]), w * 0.8),
          (np.array([(0, 0.92), (0, 0.55)]), w * 0.9)]
    return line_art(s)


def feather_art():
    """Three rows of overlapping feathers; +x is the tip side."""
    s = []
    for row, (y0, length, count) in enumerate(((-0.55, 1.25, 4), (-0.05, 1.5, 4), (0.45, 1.6, 4))):
        for k in range(count):
            x0 = -0.95 + k * 0.40 + row * 0.08
            a = curve([(x0, y0 - 0.26), (x0 + 0.30, y0 - 0.36), (x0 + 0.52, y0 - 0.20), (x0 + 0.60, y0 + 0.08)])
            b = curve([(x0 + 0.60, y0 + 0.08), (x0 + 0.42, y0 + 0.24), (x0 + 0.20, y0 + 0.26), (x0, y0 + 0.24)])
            s += [(a, 0.05), (b, 0.05), (np.array([(x0 + 0.05, y0), (x0 + 0.44, y0 + 0.03)]), 0.03)]
    return line_art(s)


def sun_art():
    """The rising sun of the Order: disc, ring and alternating rays."""
    s = [(spiral(0, 0, 0.30, 0, 1.0, 1, 80, 1.0), 0.07), (spiral(0, 0, 0.18, 0, 1.0, 1, 60, 1.0), 0.05),
         (spiral(0, 0, 0.92, 0, 1.0, 1, 120, 1.0), 0.06)]
    for k in range(16):
        a = k * np.pi / 8
        d = np.array([np.cos(a), np.sin(a)])
        q = np.array([-d[1], d[0]])
        if k % 2 == 0:
            s += [(np.array([d * 0.37 + q * 0.055, d * 0.84, d * 0.37 - q * 0.055]), 0.045)]
        else:
            t = np.linspace(0, 1, 16)
            s += [(np.array([d * (0.40 + 0.34 * x) + q * 0.05 * np.sin(x * 2 * np.pi) for x in t]), 0.045)]
    return line_art(s)


def rune_art():
    """A column of angular signs for tabards and blades (y from -1 to 1)."""
    signs = [[(-.3, 1), (-.3, 0), (.3, .35), (-.3, .6)], [(-.3, 1), (.3, 0), (.3, 1), (-.3, 0)],
             [(0, 1), (0, 0), (.35, .3)], [(-.35, .3), (0, 0)], [(0, .55), (.35, .85)]]
    layout = [[0], [1], [2, 3], [0], [2, 4], [1]]
    s = []
    for k, group in enumerate(layout):
        y0 = -0.94 + k * 0.325
        for g in group:
            s.append((np.array([(x * 0.62, y0 + y * 0.24) for x, y in signs[g]]), 0.045))
    s += [(np.array([(-0.42, -0.98), (-0.42, 0.98)]), 0.04), (np.array([(0.42, -0.98), (0.42, 0.98)]), 0.04)]
    return line_art(s)


_ART = {}
_MAKERS = {"scroll": scroll_art, "feather": feather_art, "sun": sun_art, "rune": rune_art, "knot": knot_tile, "line": line_tile}
_TILES = ("knot", "line")


def pattern(name, pat):
    """Samples a pattern at raster coordinates: (relief 0..1, inlay 0..1, inside mask)."""
    if name not in _ART:
        _ART[name] = _MAKERS[name]()
    relief, inlay = _ART[name]
    h, w = relief.shape
    x, y = pat[:, 0], pat[:, 1]
    if name in _TILES:
        px, py = (x / 2 % 1.0) * w - 0.5, np.clip(y, 0, 1) * h - 0.5
        inside = np.ones(len(x), "f4")
    else:
        px, py = (x * 0.5 + 0.5) * w - 0.5, (y * 0.5 + 0.5) * h - 0.5
        inside = ((np.abs(x) < 0.995) & (np.abs(y) < 0.995)).astype("f4")
    ix, iy = np.floor(px).astype("i8"), np.floor(py).astype("i8")
    fx, fy = (px - ix).astype("f4"), (py - iy).astype("f4")

    def at(image, a, b):
        a = a % w if name in _TILES else np.clip(a, 0, w - 1)
        return image[np.clip(b, 0, h - 1), a]

    out = []
    for image in (relief, inlay):
        top = at(image, ix, iy) * (1 - fx) + at(image, ix + 1, iy) * fx
        low = at(image, ix, iy + 1) * (1 - fx) + at(image, ix + 1, iy + 1) * fx
        out.append((top * (1 - fy) + low * fy) * inside)
    return out[0], out[1], inside


# --- surfaces ------------------------------------------------------------------------------------

STONE = np.array([222, 206, 175], "f4") / 255
STONE_WARM = np.array([240, 214, 166], "f4") / 255
STONE_COOL = np.array([190, 184, 171], "f4") / 255
STONE_DEEP = np.array([146, 124, 94], "f4") / 255
STONE_FRESH = np.array([244, 236, 216], "f4") / 255
MOSS = np.array([104, 124, 52], "f4") / 255
MOSS_LIGHT = np.array([158, 168, 78], "f4") / 255
GOLD = np.array([240, 193, 104], "f4") / 255
GOLD_DEEP = np.array([146, 96, 40], "f4") / 255

METALS = {  # colour, tarnish, roughness, metallic
    "silver": ((0.86, 0.88, 0.92), (0.44, 0.46, 0.53), 0.27, 1.0),
    "gold": ((0.95, 0.76, 0.41), (0.52, 0.33, 0.13), 0.28, 1.0),
    "dark": ((0.40, 0.42, 0.48), (0.20, 0.21, 0.25), 0.42, 1.0),
    "steel": ((0.30, 0.30, 0.33), (0.15, 0.145, 0.165), 0.52, 0.85),
    "black": ((0.20, 0.20, 0.225), (0.10, 0.10, 0.12), 0.40, 0.85),
    "copper": ((0.80, 0.47, 0.30), (0.36, 0.19, 0.13), 0.34, 1.0),
    "leather": ((0.24, 0.17, 0.14), (0.12, 0.085, 0.075), 0.72, 0.0),
}


def paint_stone(name, art, d, look):
    p, n, ao, crevice, edge, pat = (d[k] for k in ("pos", "nrm", "ao", "crevice", "edge", "pat"))
    age = look.get("age", 1.0)
    low = fbm(p, 2.4, 3, 1)
    mid = fbm(p, 9.0, 3, 5)
    fine = fbm(p, 60.0, 2, 9)
    c = mix(STONE, STONE_WARM, smooth(0.50, 0.72, low) * 0.75)
    c = mix(c, STONE_COOL, smooth(0.50, 0.70, fbm(p, 3.6, 2, 21)) * 0.60)
    c = c * (0.90 + 0.20 * mid)[..., None] * (0.95 + 0.10 * fine)[..., None]
    height = (mid - 0.5) * 0.0022 + (fine - 0.5) * 0.0007
    rough = 0.80 + 0.10 * (mid - 0.5)
    metal = np.zeros(len(p), "f4")

    if name == "broken":
        c = mix(c, STONE_FRESH, 0.45) * (0.86 + 0.26 * fbm(p, 32, 3, 31))[..., None]
        height += (fbm(p, 26, 3, 33) - 0.5) * 0.012
        rough += 0.08
    if name == "groove":
        c = c * 0.62
    if name == "pale":
        c = mix(c, STONE_FRESH, 0.55)
        rough -= 0.12

    # Pits of the limestone, sparse and crisp.
    pits = spots(p, 30, 41) * smooth(0.40, 0.65, noise(p, 7, 43))
    c = mix(c, c * 0.62, pits * 0.75)
    height -= pits * 0.0016

    # A few long cracks.
    warp = p + (np.stack([noise(p, 14, 51), noise(p, 14, 52), noise(p, 14, 53)], -1) - 0.5) * 0.05
    field = lambda q: noise(q, 4.6, 55)
    centre = field(warp)
    step = 0.004
    slope = np.sqrt(sum((field(warp + np.eye(3, dtype="f4")[k] * step) - centre) ** 2 for k in range(3))) / step
    ridge = np.abs(centre - 0.5) / np.maximum(slope, 0.6)
    crack = (1 - smooth(0.0007, 0.0016, ridge)) * smooth(0.54, 0.64, noise(p, 3.1, 57)) * age
    c = mix(c, STONE_DEEP * 0.55, crack * 0.85)
    height -= crack * 0.0022

    if art:
        relief, inlay, _ = pattern(art, pat)
        depth = {"knot": 0.0042, "line": 0.0016}.get(art, 0.0030)
        height += relief * depth
        ground = 1 - smooth(0.0, 0.5, relief) if art in _TILES else smooth(0.02, 0.35, relief) * (1 - smooth(0.35, 0.8, relief))
        c = mix(c, c * np.array([0.60, 0.54, 0.47], "f4"), ground * (0.85 if art == "knot" else 0.75))
        # The inlay is worn away here and there.
        kept = smooth(0.30, 0.42, noise(p, 11, 61) + 0.28 * (1.6 - age)) * smooth(0.35, 0.6, inlay)
        gold = mix(GOLD_DEEP, GOLD, smooth(0.35, 0.65, fbm(p, 24, 2, 63)))
        c = mix(c, gold, kept)
        metal = kept.astype("f4")
        rough = mix(rough, 0.34, kept)
        height += kept * 0.0008

    # Edges: rubbed light, with chips.
    chips = smooth(0.52, 0.60, fbm(p, 30, 2, 71)) * smooth(0.10, 0.42, edge)
    wear = smooth(0.12, 0.55, edge + (mid - 0.5) * 0.5)
    c = mix(c, STONE_FRESH, wear * 0.55 * (1 - metal))
    c = mix(c, STONE_FRESH * 0.93, chips * 0.65 * age * (1 - metal))
    height -= chips * 0.0030 * age

    # Dirt in crevices and rain streaks under ledges.
    dirt = smooth(0.12, 0.60, crevice + (mid - 0.5) * 0.4)
    c = mix(c, c * np.array([0.58, 0.50, 0.41], "f4"), dirt * 0.80)
    streak = smooth(0.56, 0.78, noise(p * np.array([1, 0.07, 1], "f4"), 34, 81)) * (1 - np.abs(n[:, 1])) * age
    c = mix(c, c * np.array([0.80, 0.77, 0.71], "f4"), streak * 0.55)
    c = c * mix(np.array([0.70, 0.64, 0.60], "f4"), np.ones(3, "f4"), smooth(0.15, 0.85, ao))

    # Moss settles on ledges and in shade.
    grow = look.get("moss", 0.5)
    settle = smooth(-0.1, 0.9, n[:, 1]) * 0.75 + crevice * 0.45 + look.get("moss_low", 0.0) * smooth(0.5, 0.0, p[:, 1])
    moss = smooth(0.0, 0.16, settle * grow + (fbm(p, 6.5, 3, 91) - 0.5) * 1.15 - 0.42) * (1 - wear * 0.7) * (1 - metal * 0.6)
    tone = fbm(p, 70, 2, 95)
    c = mix(c, mix(MOSS, MOSS_LIGHT, smooth(0.35, 0.68, tone)) * (0.72 + 0.4 * ao)[..., None], moss * 0.88)
    height += moss * (0.0016 + (tone - 0.5) * 0.0030)
    rough = mix(rough, 0.95, moss)
    metal = metal * (1 - moss)
    return c, rough, metal, height


def paint_metal(name, art, d, look):
    p, n, ao, crevice, edge, pat = (d[k] for k in ("pos", "nrm", "ao", "crevice", "edge", "pat"))
    age = look.get("tarnish", 0.6)
    colour, deep, base_rough, metallic = METALS[name]
    colour, deep = np.array(colour, "f4"), np.array(deep, "f4")
    mid = fbm(p, 12, 3, 105)
    fine = noise(p * np.array([1, 0.12, 1], "f4"), 260, 107)
    matte = name in ("steel", "black", "leather")
    c = colour * (0.93 + 0.14 * mid)[..., None] * (0.97 + 0.06 * fine)[..., None]
    rough = base_rough + (mid - 0.5) * 0.16 + (fine - 0.5) * 0.06
    height = (fine - 0.5) * 0.00012 + (mid - 0.5) * 0.0004
    metal = np.full(len(p), metallic, "f4")
    if art:
        relief, inlay, _ = pattern(art, pat)
        height += relief * (0.0022 if art == "knot" else 0.0016)
        ground = 1 - smooth(0.1, 0.5, relief) if art == "knot" else smooth(0.05, 0.4, relief) * (1 - smooth(0.4, 0.8, relief))
        c = mix(c, deep, ground * 0.8)
        if name != "gold":
            line = smooth(0.35, 0.6, inlay)
            c = mix(c, GOLD, line)
            metal = np.maximum(metal, line).astype("f4")
    dirt = smooth(0.10, 0.55, crevice + (mid - 0.5) * 0.5)
    c = mix(c, deep * 0.8, dirt * 0.85)
    rough = mix(rough, 0.62, dirt)
    stain = smooth(0.56, 0.74, fbm(p, 7, 3, 111)) * age
    c = mix(c, mix(colour, deep, 0.55), stain * 0.55)
    rough = rough + stain * 0.14
    worn = smooth(0.18, 0.62, edge + (mid - 0.5) * 0.6)
    if matte:
        bare = np.array((0.60, 0.59, 0.60) if name != "leather" else (0.42, 0.31, 0.24), "f4")
        c = mix(c, bare, worn * 0.60)
        rough = mix(rough, 0.40, worn * 0.6)
        scratch = smooth(0.80, 0.84, noise(p * np.array([1, 5, 1], "f4") + noise(p, 9, 121)[..., None] * 0.15, 38, 123))
        c = mix(c, bare, scratch * 0.35 * worn.clip(0.25))
    else:
        c = mix(c, np.minimum(colour * 1.10, 1.0), worn * 0.7)
        rough = mix(rough, base_rough * 0.75, worn * 0.6)
    c = c * mix(np.full(3, 0.62, "f4"), np.ones(3, "f4"), smooth(0.10, 0.80, ao))
    return c, rough, metal, height


# --- atlas ---------------------------------------------------------------------------------------

def fill(image, mask):
    """Push-pull: every empty texel gets the colour of the nearest islands at all mip levels."""
    levels = [(image * mask[..., None], mask.astype("f4"))]
    while levels[-1][0].shape[0] > 1:
        a, m = levels[-1]
        s = a.shape[0] // 2
        levels.append((a.reshape(s, 2, s, 2, -1).sum((1, 3)), m.reshape(s, 2, s, 2).sum((1, 3))))
        a, m = levels[-1]
        k = np.maximum(m, 1.0)
        levels[-1] = (a / k[..., None], np.minimum(m, 1.0))
    a, m = levels[-1]
    out = a / np.maximum(m, 1e-6)[..., None]
    for a, m in reversed(levels[:-1]):
        up = out.repeat(2, 0).repeat(2, 1)
        out = a + up * (1 - m)[..., None]
    return out


def resize(image, size):
    n = image.shape[0]
    if n == size:
        return image
    if n > size:
        k = n // size
        return image.reshape(size, k, size, k, -1).mean((1, 3))
    k = size // n
    big = image.repeat(k, 0).repeat(k, 1)
    # Bilinear feel for occlusion baked at half resolution.
    for axis in (0, 1):
        big = (np.roll(big, 1, axis) + 2 * big + np.roll(big, -1, axis)) / 4
    return big


def synthesize(data, ao, size, look):
    n = data["region"].shape[0]
    mask = data["region"] >= 0
    covered = resize(mask[..., None].astype("f4"), size)[..., 0] > 0
    ao = resize(fill(ao, ao.sum(-1) > 1e-4), n)
    colour = np.zeros((n, n, 3), "f4")
    orm = np.zeros((n, n, 3), "f4")
    height = np.zeros((n, n), "f4")
    for rid, region in enumerate(data["names"]):
        pick = data["region"] == rid
        if not pick.any():
            continue
        name, _, art = region.partition(":")
        # Points inside a small dilation band are extrapolated positions; that is fine for noise.
        d = {"pos": data["pos"][pick], "nrm": data["nrm"][pick], "pat": data["pat"][pick],
             "ao": ao[pick][:, 0], "crevice": 1 - ao[pick][:, 1], "edge": 1 - ao[pick][:, 2]}
        if name == "bare":
            # Covered in the design pose only: the full bake would show as a stain when the plates swing away.
            d["ao"], d["crevice"] = 0.55 + 0.45 * d["ao"], 0.35 * d["crevice"]
        paint = paint_metal if name in METALS else paint_stone
        c, rough, metal, h = paint(name, art or None, d, look)
        colour[pick] = np.clip(c, 0, 1)
        orm[pick] = np.stack([1 - (1 - smooth(0.0, 0.85, d["ao"])) * look.get("shade", 0.65), np.clip(rough, 0.08, 1), np.clip(metal, 0, 1)], -1)
        height[pick] = h
    height = fill(height[..., None], mask)[..., 0]
    texel = np.maximum(fill(data["texel"][..., None], mask)[..., 0], 1e-5)
    gx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * texel)
    gy = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) / (2 * texel)
    # Steps between islands are not relief.
    inner = mask & np.roll(mask, 1, 0) & np.roll(mask, -1, 0) & np.roll(mask, 1, 1) & np.roll(mask, -1, 1)
    gx, gy = np.where(inner, gx, 0), np.where(inner, gy, 0)
    limit = 1.6
    normal = np.stack([np.clip(-gx, -limit, limit), np.clip(gy, -limit, limit), np.ones_like(gx)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)

    def reduce(image):
        filled = fill(image, mask)
        return resize(filled, size)

    colour = reduce(colour)
    orm = reduce(orm)
    normal = resize(np.where(mask[..., None], normal, [0, 0, 1]).astype("f4"), size)
    normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-6)
    normal = np.where(covered[..., None], normal, [0.0, 0.0, 1.0])
    return {"base": colour, "orm": orm, "normal": normal * 0.5 + 0.5}


def encode(image, key):
    picture = Image.fromarray((np.clip(image, 0, 1) * 255 + 0.5).astype("u1"), "RGB")
    out = io.BytesIO()
    if key == "normal":
        picture.save(out, "PNG", optimize=True)
        return out.getvalue(), "image/png"
    picture.save(out, "JPEG", quality=93, subsampling=0)
    return out.getvalue(), "image/jpeg"
