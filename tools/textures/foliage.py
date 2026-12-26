"""Vector-drawn pieces: carved friezes and the foliage card atlases (2x2 cells each)."""

import numpy as np
from PIL import Image, ImageDraw, ImageFilter
from scipy import ndimage

from tilekit import rng

CELL = 512
SCALE = 3
# Hanging strands side by side in each upper cell of the ivy atlas.
IVY_STRANDS = 4


# --- Carved friezes -------------------------------------------------------------------------

def _raised(mask, soft):
    """Rounded relief profile from a binary drawing."""
    tiled = np.concatenate([mask[:, -64:], mask, mask[:, :64]], 1)
    inside = ndimage.distance_transform_edt(tiled > 0.5)[:, 64:-64]
    return np.sqrt(np.clip(1 - (1 - np.clip(inside / soft, 0, 1)) ** 2, 0, 1))


def friezes(size):
    """Relief (0..1) for rows 1..3 of the trim sheet; row 0 is left empty."""
    s = 2
    row = size // 4 * s
    width = size * s
    out = np.zeros((size, size))

    def canvas():
        image = Image.new("L", (width, row), 0)
        return image, ImageDraw.Draw(image)

    def finish(image, index, soft):
        relief = _raised(np.asarray(image, float) / 255, soft * s)
        small = np.asarray(Image.fromarray(np.uint8(relief * 255)).resize((size, size // 4), Image.BOX), float) / 255
        out[index * size // 4 : (index + 1) * size // 4] = small

    # Greek key.
    image, draw = canvas()
    unit = width / 8
    top, bottom, line = row * 0.18, row * 0.82, int(row * 0.075)
    for i in range(-1, 9):
        x0 = i * unit
        q = unit / 6
        path = [(x0, bottom), (x0, top), (x0 + 4.6 * q, top), (x0 + 4.6 * q, row * 0.62), (x0 + 1.9 * q, row * 0.62),
                (x0 + 1.9 * q, row * 0.40), (x0 + 3.2 * q, row * 0.40)]
        draw.line(path, fill=255, width=line, joint="curve")
        draw.line([(x0, bottom), (x0 + unit, bottom)], fill=255, width=line)
    finish(image, 1, 7)

    # Running vine: a wave with a spiral tendril and a leaf in every bend.
    image, draw = canvas()
    unit = width / 8

    def stroke(points, start, end):
        for a, b, t in zip(points, points[1:], np.linspace(0, 1, len(points) - 1)):
            w = row * (start + (end - start) * t)
            draw.line([a, b], fill=255, width=int(w))
            draw.ellipse([b[0] - w / 2, b[1] - w / 2, b[0] + w / 2, b[1] + w / 2], fill=255)

    wave = [(x, row * (0.5 + 0.25 * np.cos(np.pi * x / unit))) for x in np.linspace(-unit, width + unit, 900)]
    stroke(wave, 0.060, 0.060)
    for i in range(-1, 9):
        flip = 1 if i % 2 == 0 else -1
        cx, cy = i * unit, row * (0.5 - 0.10 * flip)
        spiral = []
        for t in np.linspace(0, 1, 70):
            angle = flip * (np.pi * 0.62 - 2 * np.pi * 1.35 * t)
            radius = row * (0.235 - 0.185 * t)
            spiral.append((cx + np.cos(angle) * radius, cy + np.sin(angle) * radius))
        stroke(spiral, 0.052, 0.040)
        r = row * 0.052
        draw.ellipse([spiral[-1][0] - r, spiral[-1][1] - r, spiral[-1][0] + r, spiral[-1][1] + r], fill=255)
        lx, ly = cx + unit * 0.50, row * 0.5 + flip * row * 0.24
        draw.polygon([(lx - unit * 0.05, ly - flip * row * 0.13), (lx + unit * 0.13, ly - flip * row * 0.02),
                      (lx + unit * 0.10, ly + flip * row * 0.10), (lx - unit * 0.06, ly + flip * row * 0.04)], fill=255)
    finish(image, 2, 7)

    # Aether lozenges between four-point stars, joined by arcs.
    image, draw = canvas()
    unit = width / 4
    line = int(row * 0.045)
    for i in range(-1, 5):
        cx, cy = (i + 0.5) * unit, row * 0.5
        for k, (rx, ry) in enumerate([(0.20, 0.36), (0.13, 0.235), (0.075, 0.135)]):
            shape = [(cx, cy - ry * row), (cx + rx * unit, cy), (cx, cy + ry * row), (cx - rx * unit, cy)]
            draw.polygon(shape, fill=255 if k % 2 == 0 else 0)
        sx = cx + unit * 0.5
        star = []
        for j in range(8):
            a = j * np.pi / 4
            radius = row * (0.27 if j % 2 == 0 else 0.075)
            star.append((sx + np.cos(a) * radius, cy + np.sin(a) * radius))
        draw.polygon(star, fill=255)
        for side in (-1, 1):
            box = [cx + unit * 0.10, cy - row * 0.36, sx + unit * 0.40, cy + row * 0.36]
            draw.arc(box, *((205, 335) if side < 0 else (25, 155)), fill=255, width=line)
    finish(image, 3, 9)
    return out


# --- Foliage cards --------------------------------------------------------------------------

def _hex(value):
    return tuple(int(value[i : i + 2], 16) for i in (0, 2, 4))


def _shade(color, amount):
    return tuple(int(np.clip(c * amount, 0, 255)) for c in color)


class Card:
    """Supersampled RGBA cell; coordinates run 0..1 with y down."""

    def __init__(self, seed):
        self.size = CELL * SCALE
        self.image = Image.new("RGBA", (self.size, self.size), (0, 0, 0, 0))
        self.draw = ImageDraw.Draw(self.image)
        self.r = rng(seed, "card")

    def poly(self, points, color):
        self.draw.polygon([(x * self.size, y * self.size) for x, y in points], fill=color + (255,))

    def line(self, points, color, width):
        self.draw.line([(x * self.size, y * self.size) for x, y in points], fill=color + (255,),
                       width=max(1, int(width * self.size)), joint="curve")

    def leaf(self, x, y, angle, length, width, color, tip=1.6, rib=True, bend=0.0):
        """Pointed leaf from its stem at `(x, y)`, light on one half and darker on the other."""
        t = np.linspace(0, 1, 14)
        profile = np.sin(np.pi * t ** (1 / tip)) * width * 0.5
        along = np.array([np.cos(angle), np.sin(angle)])
        across = np.array([-along[1], along[0]])
        spine = np.array([x, y]) + np.outer(t * length, along) + np.outer(bend * t**2 * length, across)
        left, right = spine + profile[:, None] * across, spine - profile[:, None] * across
        light, dark = (right, left) if across[1] > 0 else (left, right)
        self.poly(np.concatenate([spine, dark[::-1]]), _shade(color, 0.84))
        self.poly(np.concatenate([spine, light[::-1]]), _shade(color, 1.07))
        if rib:
            self.line(spine[:-2], _shade(color, 0.72), width * 0.045)

    def finish(self):
        small = self.image.resize((CELL, CELL), Image.LANCZOS)
        data = np.asarray(small, float)
        alpha = data[..., 3]
        # Extend colours under the transparent area so mipmaps do not pull in black.
        _, (iy, ix) = ndimage.distance_transform_edt(alpha < 200, return_indices=True)
        color = data[iy, ix, :3]
        # Pull the filled area towards the average so distant mips keep the hue.
        solid = data[alpha > 200][:, :3].mean(0) if (alpha > 200).any() else np.array([128, 128, 128])
        far = ndimage.gaussian_filter((alpha > 128).astype(float), 14)[..., None]
        color = np.where((alpha > 200)[..., None], color, color * np.clip(far * 3, 0, 1) + solid * (1 - np.clip(far * 3, 0, 1)))
        return np.concatenate([color, alpha[..., None]], -1)


def _atlas(cells):
    top = np.concatenate([cells[0], cells[1]], 1)
    bottom = np.concatenate([cells[2], cells[3]], 1)
    return Image.fromarray(np.uint8(np.clip(np.concatenate([top, bottom], 0), 0, 255)), "RGBA")


def _spray(seed, leaf_count, palette, length, width, tip=1.6, reach=0.36):
    """Round tuft: leaves grow outwards, drawn from the back rim to the bright centre."""
    card = Card(seed)
    r = card.r
    for i in range(7):
        a = i / 7 * 2 * np.pi + r.uniform(-0.3, 0.3)
        end = 0.5 + np.array([np.cos(a), np.sin(a)]) * reach * r.uniform(0.7, 0.95)
        card.line([(0.5, 0.5), tuple(end)], _shade(palette[0], 0.62), 0.008)
    for i in range(leaf_count):
        t = i / leaf_count
        radius = reach * (1 - t) ** 0.75 * r.uniform(0.82, 1.08)
        a = i * 2.39996 + r.uniform(-0.25, 0.25)
        x, y = 0.5 + np.cos(a) * radius, 0.5 + np.sin(a) * radius
        # Leaves fan outwards and droop slightly.
        angle = np.arctan2(np.sin(a) + 0.28, np.cos(a)) + r.uniform(-0.45, 0.45)
        color = _hex(palette[0]) if isinstance(palette[0], str) else palette[0]
        other = palette[min(len(palette) - 1, int(t * len(palette) + r.uniform(-0.4, 0.6)))]
        color = tuple(int(c) for c in (np.array(color) * 0.25 + np.array(other) * 0.75))
        card.leaf(x, y, angle, length * r.uniform(0.8, 1.15), width * r.uniform(0.85, 1.15),
                  _shade(color, r.uniform(0.93, 1.07)), tip=tip, bend=r.uniform(-0.15, 0.15))
    return card


def leaves():
    # Light, slightly desaturated greens: vertex colours push them towards each species.
    palette = [_hex(c) for c in ("5f7f35", "6f9440", "84a94b", "9dbd5a", "b4cd6c")]
    cells = []
    for seed, (count, length, width, tip) in enumerate([(64, 0.17, 0.085, 1.5), (52, 0.19, 0.10, 1.35),
                                                        (80, 0.145, 0.070, 1.6), (44, 0.21, 0.080, 1.9)]):
        cells.append(_spray(200 + seed, count, palette, length, width, tip).finish())
    return _atlas(cells)


def _flower(card, x, y, radius, petal, heart, turn, squash=1.0):
    for k in range(5):
        a = turn + k * 2 * np.pi / 5
        tint = _shade(petal, 0.95 + 0.08 * np.sin(a * 1.7 + turn))
        pts = []
        for s in np.linspace(-1, 1, 9):
            spread = 0.52 * s
            reach = radius * (1.0 - 0.16 * np.exp(-(s * 5) ** 2)) * (1 - 0.10 * s * s)
            pts.append((x + np.cos(a + spread) * reach, y + np.sin(a + spread) * reach * squash))
        card.poly([(x, y)] + pts, tint)
        card.line([(x, y), (x + np.cos(a) * radius * 0.62, y + np.sin(a) * radius * 0.62 * squash)],
                  _shade(petal, 0.88), radius * 0.05)
    for k in range(6):
        a = turn + k * np.pi / 3
        card.line([(x, y), (x + np.cos(a) * radius * 0.34, y + np.sin(a) * radius * 0.34 * squash)], heart, radius * 0.07)


def blossom():
    pinks = [_hex(c) for c in ("e2a3bd", "eebfd0", "f6d6df", "fdeef1", "fff8f6")]
    cells = []
    for seed in range(4):
        card = Card(300 + seed)
        r = card.r
        for i in range(8):
            a = i / 8 * 2 * np.pi + r.uniform(-0.3, 0.3)
            end = 0.5 + np.array([np.cos(a), np.sin(a)]) * 0.36
            card.line([(0.5, 0.5), tuple(end)], _hex("7a5a52"), 0.007)
        for i in range(12):
            a, radius = r.uniform(0, 2 * np.pi), r.uniform(0.2, 0.40)
            card.leaf(0.5 + np.cos(a) * radius, 0.5 + np.sin(a) * radius, a + r.uniform(-0.5, 0.5), 0.09, 0.034,
                      _hex("a9b36a"), rib=False)
        count = [46, 40, 52, 34][seed]
        for i in range(count):
            t = i / count
            radius = 0.40 * (1 - t) ** 0.62 * r.uniform(0.85, 1.05)
            a = i * 2.39996 + seed
            color = pinks[min(4, int(t * 4.2 + r.uniform(-0.6, 1.0)) if t > 0.05 else 0)]
            _flower(card, 0.5 + np.cos(a) * radius, 0.5 + np.sin(a) * radius, r.uniform(0.052, 0.074), color,
                    _hex("c96f8d"), r.uniform(0, 6), r.uniform(0.7, 1.0))
        cells.append(card.finish())
    return _atlas(cells)


def _ivy_leaf(card, x, y, size, angle, color):
    """Three-lobed ivy leaf."""
    lobes = [(-2.4, 0.42), (-1.55, 0.80), (-1.05, 0.52), (-0.55, 0.88), (0.0, 0.62), (0.55, 0.88), (1.05, 0.52),
             (1.55, 0.80), (2.4, 0.42)]
    lobes[4] = (0.0, 1.12)
    lobes[3], lobes[5] = (-0.42, 0.62), (0.42, 0.62)
    pts = [(x + np.cos(angle + a) * size * r, y + np.sin(angle + a) * size * r) for a, r in lobes]
    card.poly(pts, _shade(color, 0.90))
    card.poly([(x, y)] + pts[4:], _shade(color, 1.08))
    tip = pts[4]
    card.line([(x, y), (x + (tip[0] - x) * 0.8, y + (tip[1] - y) * 0.8)], _shade(color, 1.32), size * 0.06)


def ivy():
    """Top row: hanging strands, four per cell and attached to the top border. Bottom row: wall patches."""
    palette = [_hex(c) for c in ("4f7034", "638740", "7ba04c", "95b65c")]
    cells = []
    for seed in range(2):
        card = Card(400 + seed)
        r = card.r
        for s in range(IVY_STRANDS):
            center = (s + 0.5) / IVY_STRANDS
            # Shorter side shoots first, the main shoot in front of them.
            for reach, length in ((-0.055, r.uniform(0.35, 0.60)), (0.055, r.uniform(0.45, 0.75)), (0.0, 0.93)):
                phase = r.uniform(0, 6)
                steps = int(30 * length)
                points = [(center + reach * (1 - 0.5 * t) + 0.018 * np.sin(phase + t * 6) * t, t * length)
                          for t in np.linspace(0, 1, steps + 1)]
                card.line(points, _hex("4b4a2c"), 0.005)
                for i, (x, y) in enumerate(points):
                    t = i / steps
                    for side in (-1, 1):
                        # Gaps between the leaves grow towards the tip.
                        if r.random() < 0.10 + 0.35 * t:
                            continue
                        size = 0.032 * (1.12 - 0.55 * t) * r.uniform(0.8, 1.2)
                        shade = palette[int(np.clip(r.integers(0, 3) + (reach == 0), 0, 3))]
                        _ivy_leaf(card, x + side * size * r.uniform(0.3, 0.9), y + r.uniform(-0.01, 0.02), size,
                                  np.pi / 2 + side * r.uniform(-0.8, -0.1), shade)
        cells.append(card.finish())
    for seed in range(2):
        card = Card(410 + seed)
        r = card.r
        for i in range(150):
            t = i / 150
            radius = 0.42 * (1 - t) ** 0.5 * r.uniform(0.75, 1.05)
            a = r.uniform(0, 2 * np.pi)
            _ivy_leaf(card, 0.5 + np.cos(a) * radius, 0.5 + np.sin(a) * radius * 0.96, r.uniform(0.034, 0.052),
                      np.pi / 2 + r.uniform(-0.9, 0.9), palette[min(3, int(t * 3 + r.uniform(0, 1.3)))])
        cells.append(card.finish())
    return _atlas(cells)


def plants():
    """Cells: reeds with cattails, broad fern, lily pads seen from above, lotus flower."""
    greens = [_hex(c) for c in ("5b7a35", "739442", "8daf52", "a9c566")]
    reeds = Card(500)
    r = reeds.r
    for i in range(30):
        x = r.uniform(0.22, 0.78)
        lean = (x - 0.5) * 0.7 + r.uniform(-0.12, 0.12)
        height = r.uniform(0.45, 0.93)
        reeds.leaf(x, 1.0, -np.pi / 2 + lean, height, 0.030, greens[int(r.integers(0, 4))], tip=0.75, bend=lean * 0.35,
                   rib=False)
    for x, height, lean in ((0.36, 0.80, -0.07), (0.52, 0.93, 0.02), (0.66, 0.74, 0.09)):
        top = (x + lean, 1.0 - height)
        reeds.line([(x, 1.0), top], greens[1], 0.010)
        reeds.line([(top[0], top[1] + 0.03), (top[0] - lean * 0.18, top[1] + 0.17)], _hex("6e4630"), 0.034)
        reeds.line([top, (top[0] + 0.004, top[1] - 0.05)], greens[2], 0.006)
    fern = Card(501)
    r = fern.r
    for i in range(11):
        spread = (i - 5) / 5
        order = 1 - abs(spread)
        angle = -np.pi / 2 + spread * 1.25
        length = 0.56 + 0.24 * order
        points = [np.array([0.5, 0.97])]
        for _ in range(15):
            angle += spread * 0.055
            points.append(points[-1] + length / 15 * np.array([np.cos(angle), np.sin(angle)]))
        color = greens[1 + i % 3]
        for k, p in enumerate(points[2:], 2):
            step = points[k] - points[k - 1]
            a = np.arctan2(step[1], step[0])
            size = 0.12 * np.sin(np.pi * (k / 16) ** 0.8)
            for side in (-1, 1):
                fern.leaf(p[0], p[1], a + side * 1.05, size, size * 0.36, color, rib=False)
        fern.line([tuple(p) for p in points], _shade(color, 0.7), 0.007)
    pads = Card(502)
    r = pads.r
    for cx, cy, radius in ((0.34, 0.36, 0.26), (0.72, 0.62, 0.22), (0.30, 0.78, 0.16), (0.76, 0.22, 0.13)):
        notch = r.uniform(0, 6)
        angles = np.linspace(notch + 0.22, notch + 2 * np.pi - 0.22, 40)
        color = greens[int(r.integers(0, 3))]
        rim = [(cx + np.cos(a) * radius, cy + np.sin(a) * radius) for a in angles]
        pads.poly([(cx, cy)] + rim, _shade(color, 0.80))
        inner = [(cx + np.cos(a) * radius * 0.93, cy + np.sin(a) * radius * 0.93) for a in angles]
        pads.poly([(cx, cy)] + inner, _shade(color, 1.05))
        for a in np.linspace(notch + 0.5, notch + 2 * np.pi - 0.5, 9):
            pads.line([(cx, cy), (cx + np.cos(a) * radius * 0.86, cy + np.sin(a) * radius * 0.86)], _shade(color, 1.22), 0.006)
    lotus = Card(503)
    for ring, (count, length, width, color) in enumerate([(12, 0.44, 0.20, "f3c9da"), (10, 0.35, 0.17, "f9dde6"),
                                                          (8, 0.25, 0.13, "fff1f3")]):
        for i in range(count):
            lotus.leaf(0.5, 0.5, i / count * 2 * np.pi + ring * 0.3, length, width, _hex(color), tip=0.9, rib=False)
    lotus.draw.ellipse([0.44 * lotus.size, 0.44 * lotus.size, 0.56 * lotus.size, 0.56 * lotus.size], fill=_hex("f2cf63") + (255,))
    return _atlas([reeds.finish(), fern.finish(), pads.finish(), lotus.finish()])


ATLASES = {"leaves": leaves, "blossom": blossom, "ivy": ivy, "plants": plants}
