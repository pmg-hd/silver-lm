"""Generates every tileable surface and foliage atlas of the prologue.

    python tools/textures/generate.py [--only STEM ...] [--out assets/textures]

Needs numpy, scipy and Pillow. The output is deterministic.

surfaces/<stem>_albedo.png   sRGB colour
surfaces/<stem>_normal.png   tangent-space normal, OpenGL convention (+Y towards the image top)
surfaces/<stem>_orm.png      r = ambient occlusion, g = roughness, b = height
foliage/<stem>.png           sRGB colour with alpha
"""

import argparse
from pathlib import Path

import numpy as np
from PIL import Image

import foliage
from tilekit import (N, Cells, Courses, blur, crags, edge_light, grid, mix, noise, normal_from_height, occlusion, rng,
                     smoothstep, strokes, unit, warped)

# Limestone palette picked from the concept art.
CREAM = np.array([0.875, 0.820, 0.705])
SAND = np.array([0.800, 0.730, 0.600])
WARM = np.array([0.835, 0.745, 0.590])
COOL = np.array([0.720, 0.710, 0.680])
SHADE = np.array([0.520, 0.480, 0.420])
JOINT = np.array([0.330, 0.290, 0.235])
MOSS = np.array([0.470, 0.530, 0.260])
MOSS_DARK = np.array([0.300, 0.365, 0.185])


class Sheet:
    def __init__(self, metres, albedo, height, roughness, normal_strength=1.0, ao_strength=1.0):
        self.metres = metres
        self.albedo = np.clip(albedo, 0, 1)
        self.height = height
        self.roughness = np.clip(roughness, 0.05, 1)
        self.normal_strength = normal_strength
        self.ao_strength = ao_strength

    def save(self, folder, stem):
        low, high = np.percentile(self.height, [0.5, 99.5])
        orm = np.stack([
            occlusion(self.height, self.metres, self.ao_strength),
            self.roughness,
            np.clip((self.height - low) / max(high - low, 1e-6), 0, 1),
        ], -1)
        normal = normal_from_height(self.height, self.metres, self.normal_strength)
        for suffix, data in (("albedo", self.albedo), ("normal", normal), ("orm", orm)):
            Image.fromarray(np.uint8(np.round(data * 255))).save(folder / f"{stem}_{suffix}.png", optimize=True)


def stone_body(seed, base, height, metres, wash=1.0):
    """Shared limestone painting: washes, bedding strokes, light edges and warm creases."""
    big = unit(noise(seed + 1, 260, octaves=2))
    mid = unit(noise(seed + 2, 90, stretch=(1.6, 1.0), octaves=2))
    color = mix(base, base * [0.93, 0.95, 1.00], smoothstep(0.45, 0.85, big) * 0.7 * wash)
    color = mix(color, color * [1.05, 1.01, 0.93], smoothstep(0.5, 0.9, mid) * 0.8 * wash)
    color = color * (1 + (mid - 0.5) * 0.10 * wash)[..., None]
    bedding = blur(strokes(seed + 3, 46, 170, 5.0, wander=0.06, direction=0.0, spread=0.10), 1.6)
    color = mix(color, color * [0.90, 0.88, 0.86], bedding * 0.45 * wash)
    light = edge_light(height, metres)
    color = mix(color, np.array([0.965, 0.930, 0.840]), np.clip(light, 0, 1) * 0.55)
    return mix(color, color * [0.72, 0.66, 0.60], np.clip(-light, 0, 1) * 0.75)


def limestone_blocks():
    metres = 4.0
    c = Courses(11, [1.0, 0.92, 1.1, 0.98, 1.05, 0.9, 1.08, 0.97], (170, 330), warp=1.6, radius=12)
    dome = smoothstep(0, 15, c.edge)
    chips = smoothstep(0.35, 1.3, noise(12, 34, octaves=2)) * smoothstep(26, 2, c.edge)
    dents = np.clip(noise(13, 60, octaves=2), 0, None)
    crack = blur(strokes(14, 16, 120, 1.8, wander=0.55), 0.6)
    height = 0.030 * dome + c.random(15, -0.006, 0.006) - 0.012 * chips * dome - 0.0025 * dents
    height += 0.0035 * c.random(16, -1, 1) * c.u + 0.0035 * c.random(17, -1, 1) * c.v
    height -= 0.010 * crack * dome

    pick = c.random(18)
    base = mix(CREAM, SAND, smoothstep(0.35, 0.8, pick))
    base = mix(base, COOL * 1.08, smoothstep(0.78, 0.92, c.random(19)) * 0.55)
    base = mix(base, WARM, smoothstep(0.80, 0.95, c.random(20)) * 0.6)
    base = base * c.random(21, 0.93, 1.05)[..., None]
    # Painted light falling on each stone: brighter towards the upper left.
    base = base * (1.0 - 0.050 * c.v - 0.02 * c.u)[..., None]
    color = stone_body(22, base, height, metres)
    color = mix(color, SHADE, np.clip(crack, 0, 1) * 0.55)
    joint = smoothstep(5.5, 1.0, c.edge)
    color = mix(color, JOINT, joint * 0.85)
    creep = smoothstep(0.9, 2.3, noise(23, 90, octaves=3) * 0.8 + smoothstep(18, 0, c.edge) * 1.3)
    color = mix(color, mix(MOSS_DARK * 1.15, MOSS * 1.05, unit(noise(24, 14, octaves=2))), creep * 0.55)
    height += creep * 0.004 * unit(noise(25, 9))
    rough = 0.84 + 0.05 * noise(26, 50) * 0.5 + 0.08 * creep - 0.05 * np.clip(edge_light(height, metres), 0, 1)
    return Sheet(metres, color, height, rough)


def paving():
    metres = 4.0
    c = Courses(31, [1.25, 0.95, 1.15, 0.9, 1.05], (190, 360), warp=5.0, radius=20)
    # A few slabs are split by an old crack into two or three pieces.
    x, y = warped(32, 60, 5.0)
    pieces = Cells(33, 5, 6, jitter=1.0, x=x % N, y=y % N)
    split = np.where(c.random(34) > 0.74, pieces.edge, 1e3)
    edge = np.minimum(c.edge, split * 1.0 + 1.5)
    dome = smoothstep(0, 17, edge)
    worn = np.exp(-(c.u**2 + c.v**2) * 1.1)
    chips = smoothstep(0.45, 1.4, noise(35, 30, octaves=2)) * smoothstep(30, 3, edge)
    height = 0.032 * dome + c.random(36, -0.007, 0.007) - 0.004 * worn - 0.013 * chips * dome
    height += 0.004 * c.random(37, -1, 1) * c.u + 0.004 * c.random(38, -1, 1) * c.v
    pits = smoothstep(1.7, 2.3, noise(39, 13))
    height -= 0.003 * pits * dome

    base = mix(SAND * 1.03, CREAM * 0.96, smoothstep(0.3, 0.8, c.random(40)))
    base = mix(base, COOL * 1.02, smoothstep(0.72, 0.9, c.random(41)) * 0.6)
    base = base * c.random(42, 0.90, 1.05)[..., None]
    base = mix(base, base * 1.05, worn * 0.7)
    color = stone_body(43, base, height, metres)
    color = mix(color, color * 0.80, pits * 0.5)
    joint = smoothstep(7.5, 1.5, edge)
    grit = mix(JOINT * 1.05, np.array([0.45, 0.40, 0.30]), unit(noise(44, 7)))
    color = color + (grit - color) * (joint * 0.9)[..., None]
    growth = noise(45, 210, octaves=3) * 0.75 + smoothstep(20, 2, edge) * 1.35
    moss = smoothstep(1.25, 2.0, growth)
    tuft = unit(noise(46, 11, octaves=2))
    color = mix(color, mix(MOSS_DARK, MOSS * 1.08, tuft), moss * 0.85)
    height += moss * (0.006 + 0.006 * tuft)
    rough = 0.80 - 0.10 * worn + 0.12 * moss + 0.02 * noise(47, 60)
    return Sheet(metres, color, height, rough)


def limestone_fine():
    metres = 2.5
    soft = noise(61, 200, octaves=3)
    dents = np.clip(noise(62, 46, octaves=2) - 0.6, 0, None)
    crack = blur(strokes(63, 7, 210, 1.7, wander=0.5), 0.6)
    pits = smoothstep(1.95, 2.5, noise(64, 9))
    tool = blur(strokes(65, 150, 70, 3.0, wander=0.04, direction=np.pi * 0.32, spread=0.12), 1.2)
    height = 0.004 * soft - 0.0035 * dents - 0.006 * crack - 0.0025 * pits - 0.0009 * tool
    base = mix(CREAM, WARM * 1.03, smoothstep(0.5, 0.9, unit(noise(66, 300))) * 0.6)
    color = stone_body(67, base, height, metres, wash=0.9)
    color = mix(color, SHADE * 1.08, crack * 0.55)
    color = mix(color, color * 0.86, pits * 0.6)
    rough = 0.74 + 0.025 * noise(68, 70) + 0.08 * pits
    return Sheet(metres, color, height, rough)


def carved_trim():
    """Four 0.5 m high friezes stacked in a 2 m tile: plait, meander, scrolls, diamonds."""
    metres = 2.0
    x, y = grid()
    row_px = N // 4
    v = (y % row_px) / row_px
    relief = np.zeros((N, N))

    # Plait of three strands, over and under.
    period = N / 4
    yc = (y - row_px / 2) / row_px
    layers = []
    for k in range(3):
        phase = 2 * np.pi * (x / period + k / 3)
        centre = 0.235 * np.sin(phase)
        slope = 0.235 * np.cos(phase) * 2 * np.pi / period * row_px
        d = np.abs(yc - centre) / np.sqrt(1 + slope**2)
        layers.append((np.sin(2 * phase), d))
    depth = np.stack([z for z, _ in layers])
    distance = np.stack([d for _, d in layers])
    order = np.argsort(depth, 0)
    plait = np.zeros((N, N))
    for level in range(3):
        d = np.take_along_axis(distance, order[level : level + 1], 0)[0]
        body = np.sqrt(np.clip(1 - (d / 0.072) ** 2, 0, 1)) - 0.35 * smoothstep(0.020, 0.006, d)
        plait = np.where(d < 0.092, np.clip(body, 0, 1), plait)

    drawn = foliage.friezes(N)  # meander, scrolls, diamonds: raised line work
    band = (y // row_px).astype(int)
    relief = np.where(band == 0, plait, relief)
    relief = np.where(band > 0, drawn, relief)
    fillet = np.maximum(smoothstep(0.085, 0.060, v), smoothstep(0.915, 0.940, v))
    groove = smoothstep(0.020, 0.0, np.abs(v - 0.105)) + smoothstep(0.020, 0.0, np.abs(v - 0.895))
    seam = smoothstep(0.012, 0.0, np.minimum(v, 1 - v))
    wear = unit(noise(71, 60, octaves=2))
    worn_relief = np.clip(relief - 0.45 * smoothstep(0.62, 0.95, wear), 0, 1)
    height = 0.016 * worn_relief + 0.018 * fillet - 0.008 * np.clip(groove, 0, 1) - 0.014 * seam
    crack = blur(strokes(72, 5, 150, 1.6, wander=0.5), 0.6)
    height = blur(height, 0.8) - 0.005 * crack + 0.0008 * noise(73, 26, octaves=2)
    recess = 1 - np.clip(blur(np.maximum(relief, fillet), 2.0) * 1.6, 0, 1)
    base = mix(CREAM * 1.01, SAND * 0.80, recess * 0.75)
    color = stone_body(74, base, height, metres, wash=0.7)
    color = mix(color, SHADE, crack * 0.5)
    moss = smoothstep(1.2, 2.6, noise(75, 90, octaves=3) + recess * 0.8)
    color = mix(color, MOSS * 0.95, moss * 0.40)
    return Sheet(metres, color, height, 0.76 + 0.08 * recess + 0.02 * noise(76, 60))


def cliff():
    metres = 6.0
    px = metres / N
    x, y = warped(81, 190, 9.0)
    big, big_face = crags(82, 4, 3, 0.85, squash=0.62, x=x, y=y)
    x2, y2 = warped(83, 80, 4.0)
    small, small_face = crags(84, 11, 7, 0.55, squash=0.62, x=x2, y=y2)
    height = blur(big, 1.4) * px + blur(small, 1.0) * px * 0.55
    r = rng(85, "faces")
    big_tone = r.uniform(-1, 1, 5 * 12)[big_face]
    small_tone = r.uniform(-1, 1, 5 * 77)[small_face]
    strata = blur(strokes(92, 34, 300, 6.0, wander=0.09, direction=0.05, spread=0.12), 1.6)
    crack = blur(strokes(93, 12, 260, 3.2, wander=0.35, direction=np.pi / 2, spread=0.7), 0.8)
    height -= strata * 0.016 + crack * 0.040
    height += 0.004 * noise(91, 26, octaves=2)

    warm, cool = np.array([0.700, 0.630, 0.525]), np.array([0.555, 0.550, 0.545])
    wash = unit(noise(94, 300, octaves=2))
    base = mix(warm, cool, smoothstep(0.30, 0.80, wash * 0.75 + 0.25 * (0.5 + 0.5 * big_tone)))
    base = base * (1 + 0.055 * big_tone + 0.045 * small_tone)[..., None]
    soft = blur(height, 5)
    # Sky light on faces looking up, warm bounce below.
    up = np.clip((np.roll(soft, -6, 0) - np.roll(soft, 6, 0)) / (12 * px), -1, 1)
    base = mix(base, base * [1.10, 1.10, 1.12], np.clip(up, 0, 1) * 0.9)
    base = mix(base, base * [0.80, 0.76, 0.74], np.clip(-up, 0, 1) * 0.9)
    light = edge_light(height, metres, 3.0)
    wide = np.clip((height - blur(height, 22)) / (22 * px) * 2.0, -1, 1)
    color = mix(base, np.array([0.900, 0.840, 0.720]), np.clip(light, 0, 1) * 0.55)
    color = mix(color, np.array([0.330, 0.290, 0.280]), np.clip(np.clip(-light, 0, 1) * 0.65 + np.clip(-wide, 0, 1) * 0.45, 0, 0.8))
    color = mix(color, color * 0.84, strata * 0.6)
    color = mix(color, np.array([0.300, 0.265, 0.250]), crack * 0.6)
    lichen = smoothstep(1.5, 2.3, noise(97, 120, octaves=3) + up * 0.9)
    color = mix(color, mix(MOSS_DARK * 1.1, MOSS, unit(noise(98, 12))), lichen * 0.45)
    return Sheet(metres, color, height, 0.90 - 0.05 * np.clip(light, 0, 1), normal_strength=0.75)


def meadow():
    metres = 5.0
    big, mid = unit(noise(101, 300, octaves=2)), unit(noise(102, 80, octaves=2))
    tufts = [blur(strokes(103 + k, 900, 30, 9.0, wander=0.10, direction=-np.pi / 2, spread=0.8), 1.4) for k in range(3)]
    height = 0.016 * unit(noise(106, 44, octaves=2)) + 0.007 * tufts[1] + 0.009 * tufts[2]
    deep, fresh, warm = np.array([0.330, 0.445, 0.165]), np.array([0.475, 0.605, 0.225]), np.array([0.590, 0.655, 0.290])
    color = mix(deep, fresh, smoothstep(0.15, 0.85, mid * 0.5 + big * 0.5))
    color = mix(color, color * 0.86, tufts[0] * 0.7)
    color = mix(color, fresh * 1.04, tufts[1] * 0.45)
    color = mix(color, warm, tufts[2] * 0.42 * (0.4 + 0.6 * big))
    return Sheet(metres, color, height, 0.93 + 0.02 * noise(107, 60), normal_strength=0.8)


def pebbles(seed, columns, x, y, low, high, keep):
    """Rounded stones on a jittered grid: `(dome 0..1, distance ratio, cells)`."""
    cells = Cells(seed, columns, columns, jitter=0.75, x=x % N, y=y % N)
    spacing = N / columns
    turn = cells.random(seed + 1, 0, np.pi)
    a = np.cos(turn) * cells.dx + np.sin(turn) * cells.dy
    b = (-np.sin(turn) * cells.dx + np.cos(turn) * cells.dy) * cells.random(seed + 2, 1.05, 1.5)
    radius = cells.random(seed + 3, low, high) * spacing
    ratio = (np.abs(a) ** 2.6 + np.abs(b) ** 2.6) ** (1 / 2.6) / radius
    ratio = np.where(cells.random(seed + 4) < keep, ratio, 9.0)
    ratio = np.maximum(ratio, 1 - np.clip(cells.edge / (0.22 * spacing), 0, 1))
    return np.sqrt(np.clip(1 - np.clip(ratio, 0, 1) ** 2.2, 0, 1)), ratio, cells


def dirt():
    metres = 4.0
    swell = noise(111, 210, octaves=2)
    x, y = warped(112, 30, 2.5)
    dome, ratio, cells = pebbles(113, 26, x, y, 0.16, 0.40, 0.34)
    fine, _, _ = pebbles(114, 64, x, y, 0.15, 0.34, 0.30)
    rake = blur(strokes(115, 70, 150, 5.0, wander=0.08, direction=np.pi / 2, spread=0.25), 3.0)
    height = 0.008 * swell + 0.017 * dome + 0.005 * fine - 0.004 * rake + 0.0012 * noise(117, 16)
    base = mix(np.array([0.590, 0.490, 0.350]), np.array([0.690, 0.595, 0.445]), smoothstep(-1.6, 1.6, swell))
    base = base * (1 + 0.025 * noise(119, 80, octaves=2))[..., None]
    color = mix(base, base * 0.90, rake * 0.7)
    color = mix(color, base * 1.10, fine * 0.55)
    ring = smoothstep(1.35, 0.95, ratio) * (dome <= 0)
    color = mix(color, color * 0.76, ring * 0.75)
    stone = mix(COOL * 0.92, SAND, cells.random(120)) * cells.random(121, 0.90, 1.05)[..., None]
    color = np.where((dome > 0)[..., None], mix(stone * 0.80, stone, smoothstep(0.1, 0.75, dome)), color)
    green = smoothstep(1.6, 2.4, noise(122, 150, octaves=3))
    color = mix(color, MOSS * 0.98, green * 0.30)
    return Sheet(metres, color, height, 0.92 - 0.12 * (dome > 0), normal_strength=0.9)


def bark():
    metres = 1.5
    x, y = grid()
    bend = noise(131, 220, stretch=(0.6, 1.8)) * 15 + noise(132, 60, stretch=(0.7, 1.6)) * 4
    ridges = Cells(133, 11, 4, jitter=0.95, x=(x + bend) % N, y=y, squash=0.20)
    plates = smoothstep(0, 20, ridges.edge)
    fibre = noise(135, 14, stretch=(0.55, 5.0), octaves=2)
    height = 0.022 * plates + ridges.random(136, -0.004, 0.004) + 0.0014 * fibre * plates
    knots = blur(strokes(137, 9, 70, 8, wander=0.12, direction=0.0, spread=0.2), 2.0)
    height -= 0.007 * knots
    base = mix(np.array([0.470, 0.380, 0.305]), np.array([0.600, 0.510, 0.420]), ridges.random(138))
    base = base * (1 + 0.045 * fibre)[..., None]
    light = edge_light(height, metres, 3.0)
    color = mix(base, np.array([0.770, 0.690, 0.570]), np.clip(light, 0, 1) * 0.5)
    color = mix(color, np.array([0.255, 0.195, 0.165]), smoothstep(12, 1, ridges.edge) * 0.75)
    color = mix(color, color * 0.75, knots * 0.8)
    moss = smoothstep(1.3, 2.2, noise(139, 170, octaves=3))
    color = mix(color, MOSS * 0.9, moss * 0.4)
    return Sheet(metres, color, height, 0.90 + 0.02 * fibre)


def syndicate_plate():
    metres = 2.0
    x, y = grid()
    # Panel layout: hand-placed splits, periodic by construction.
    panels = [(0, 0, 640, 384), (640, 0, 384, 640), (0, 384, 320, 640), (320, 384, 320, 256),
              (320, 640, 704, 384)]
    edge = np.full((N, N), 1e9)
    tone = np.zeros((N, N))
    rivet = np.zeros((N, N))
    r = rng(151, "panels")
    for px, py, w, h in panels:
        inside = (x >= px) & (x < px + w) & (y >= py) & (y < py + h)
        d = np.minimum(np.minimum(x - px, px + w - x), np.minimum(y - py, py + h - y))
        # Cut corners read as heavy industry.
        corner = (np.minimum(x - px, px + w - x) + np.minimum(y - py, py + h - y) - 26) / np.sqrt(2)
        edge = np.where(inside, np.minimum(d, corner), edge)
        tone = np.where(inside, r.uniform(-1, 1), tone)
        for i in range(max(2, w // 96)):
            for ry in (py + 24, py + h - 24):
                rx = px + 40 + i * (w - 80) / max(1, w // 96 - 1)
                rivet = np.maximum(rivet, np.clip(1 - np.hypot(x - rx, y - ry) / 9.0, 0, 1))
    plate = smoothstep(1, 9, edge)
    lip = smoothstep(16, 13, edge) * smoothstep(9, 12, edge)
    dome = np.sqrt(np.clip(1 - (1 - rivet) ** 2, 0, 1)) * (rivet > 0)
    dents = np.clip(noise(152, 120, octaves=2) - 0.9, 0, None)
    scratch = blur(strokes(153, 60, 90, 1.4, wander=0.05, direction=0.4, spread=0.5), 0.5)
    height = 0.012 * plate - 0.004 * lip + 0.006 * dome - 0.003 * dents - 0.0008 * scratch
    vents = (np.abs(x - 480) < 100) & (np.abs(y - 512) < 78)
    slot = 0.5 + 0.5 * np.cos((y - 512) / 26 * 2 * np.pi)
    height = np.where(vents, height - 0.012 * smoothstep(0.35, 0.65, slot), height)
    steel = np.array([0.250, 0.255, 0.275])
    color = steel * (1 + 0.10 * tone + 0.05 * noise(154, 240, octaves=2))[..., None]
    light = edge_light(height, metres)
    color = mix(color, np.array([0.500, 0.505, 0.525]), np.clip(light, 0, 1) * 0.6)
    copper = np.array([0.560, 0.330, 0.200])
    color = mix(color, copper, dome * 0.75)
    color = mix(color, np.array([0.470, 0.475, 0.495]), scratch * 0.55)
    # One painted oxide stripe per tile, worn at the edges.
    stripe = smoothstep(26, 22, np.abs(y - 830)) * smoothstep(-0.9, 0.2, noise(155, 40, octaves=2) + 0.9)
    color = mix(color, np.array([0.520, 0.115, 0.090]), stripe * 0.85 * plate)
    rust = smoothstep(1.1, 2.2, noise(156, 90, octaves=3) + smoothstep(22, 0, edge) * 0.9)
    color = mix(color, np.array([0.360, 0.215, 0.140]), rust * 0.45)
    color = mix(color, np.array([0.075, 0.075, 0.085]), smoothstep(5, 0, edge) * 0.9)
    color = np.where(vents[..., None], mix(color, np.array([0.06, 0.06, 0.07]), smoothstep(0.35, 0.65, slot) * 0.85), color)
    rough = 0.56 + 0.05 * tone + 0.25 * rust - 0.10 * scratch + 0.03 * noise(157, 70)
    return Sheet(metres, color, height, rough)


def lake_bed():
    metres = 4.0
    x, y = warped(161, 60, 5.0)
    big, big_ratio, big_cells = pebbles(162, 9, x, y, 0.34, 0.56, 0.75)
    small, small_ratio, small_cells = pebbles(170, 22, x, y, 0.32, 0.56, 0.9)
    silt = unit(noise(166, 260, octaves=2))
    bury = smoothstep(0.42, 0.72, silt)
    height = np.maximum(0.075 * big, 0.030 * small) - 0.035 * bury
    ripple = np.sin((y + noise(167, 130) * 20) / N * 2 * np.pi * 18)
    floor = 0.012 + 0.004 * ripple * bury
    exposed = smoothstep(-0.004, 0.006, height - floor)
    height = np.maximum(height, floor)
    silt_color = mix(np.array([0.520, 0.510, 0.395]), np.array([0.610, 0.590, 0.450]), 0.5 + 0.5 * ripple * bury)
    big_color = mix(np.array([0.440, 0.475, 0.465]), np.array([0.660, 0.630, 0.535]), big_cells.random(168))
    small_color = mix(np.array([0.400, 0.445, 0.440]), np.array([0.670, 0.630, 0.530]), small_cells.random(169))
    stone = np.where((0.075 * big > 0.030 * small)[..., None], big_color * (0.80 + 0.26 * big)[..., None],
                     small_color * (0.76 + 0.28 * small)[..., None])
    color = mix(silt_color, stone, exposed)
    crease = np.clip(-edge_light(height, metres, 4.0), 0, 1)
    color = mix(color, np.array([0.260, 0.290, 0.250]), crease * 0.7)
    algae = smoothstep(1.0, 2.0, noise(175, 120, octaves=3))
    color = mix(color, np.array([0.350, 0.450, 0.260]), algae * 0.4)
    return Sheet(metres, color, blur(height, 1.0), 0.80 - 0.22 * exposed)


SURFACES = {
    "limestone_blocks": limestone_blocks,
    "paving": paving,
    "limestone_fine": limestone_fine,
    "carved_trim": carved_trim,
    "cliff": cliff,
    "meadow": meadow,
    "dirt": dirt,
    "bark": bark,
    "syndicate_plate": syndicate_plate,
    "lake_bed": lake_bed,
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", nargs="*", help="stems to regenerate (surfaces or foliage)")
    parser.add_argument("--out", type=Path, default=Path(__file__).resolve().parents[2] / "assets" / "textures")
    args = parser.parse_args()
    surfaces, leaves = args.out / "surfaces", args.out / "foliage"
    surfaces.mkdir(parents=True, exist_ok=True)
    leaves.mkdir(parents=True, exist_ok=True)
    for stem, build in SURFACES.items():
        if not args.only or stem in args.only:
            build().save(surfaces, stem)
            print("surface", stem)
    for stem, build in foliage.ATLASES.items():
        if not args.only or stem in args.only:
            build().save(leaves / f"{stem}.png", optimize=True)
            print("foliage", stem)


if __name__ == "__main__":
    main()
