"""Hair around the face: the combed cap, fringe, side locks and nape. Every clump is given by its two
borders, read from the design sheet, and its ink is painted in the same coordinates. Long pieces are
skinned to `spring_*` chains."""

import numpy as np
from mathutils.bvhtree import BVHTree

from kit.geo import Part, catmull, curve, grid_tris, lerp, lin, smoothstep, unit
from kit.paint import hexrgb, png

from .swatches import HAIR_WHITE

D = np.radians
WHITE, SHADE = HAIR_WHITE, lin("#B9B2D6")

# Volume of the combed hair, from the silhouettes of the sheet: round and deep in profile, broad from the front.
HC = np.array([0.0, 1.597, 0.0])
RX, RY, RZ_F, RZ_B = 0.1065, 0.1232, 0.1485, 0.1100


def _shape(th):
    """Exponents of the dome (upwards, around) at an azimuth: 2 is an ellipse, more is boxier."""
    c, s = np.cos(D(th)), np.abs(np.sin(D(th)))
    front = np.clip(c, 0, 1)
    return 2.00 + 0.82 * s ** 2, 2.0 - 0.45 * front ** 2 * s * 2


def scalp(th, y, off=0.0):
    """Point of the hair volume at azimuth `th` (degrees, 0 = front, 90 = her left) and height y."""
    th, y = np.broadcast_arrays(np.asarray(th, float), np.asarray(y, float))
    n = scalp_normal(th, y)
    return _surface(th, y) + n * np.asarray(off, float)[..., None]


def _surface(th, y):
    k, a, q = _reach(th, y), D(th), _shape(th)[1]
    r = k / (np.abs(np.sin(a)) ** q + np.abs(np.cos(a)) ** q) ** (1 / q)
    rz = np.where(np.cos(a) > 0, RZ_F, RZ_B)
    return np.stack([RX * r * np.sin(a), y - HC[1], rz * r * np.cos(a)], -1) + HC


# How much the volume draws in towards the nape, by the drop below the widest section / RY.
_nape_in = curve([0, 0.12, 0.25, 0.40, 0.46, 0.58, 0.68, 0.79, 0.87, 0.95, 1.01, 1.40], [0, 0.014, 0.052, 0.106, 0.118, 0.130, 0.160, 0.259, 0.361, 0.460, 0.535, 0.60])


def _reach(th, y):
    """Horizontal radius relative to the widest section."""
    up, e = (y - HC[1]) / RY, _shape(th)[0]
    dome = (1 - np.clip(up, 0, 0.9999) ** e) ** (1 / e)
    down = np.clip(-up, 0, 1.4)
    behind = smoothstep(0.55, -0.45, np.cos(D(th)))
    side = np.abs(np.sin(D(th)))
    return dome * (1 - (0.05 + 0.10 * side) * down - _nape_in(down) * behind)


def scalp_normal(th, y):
    th, y = np.broadcast_arrays(np.asarray(th, float), np.asarray(y, float))
    e, q = _shape(th)
    a = D(th)
    up = np.clip((y - HC[1]) / RY, 0, 0.9999)
    k = (1 - up ** e) ** ((e - 1) / e)
    rz = np.where(np.cos(a) > 0, RZ_F, RZ_B)
    flat = lambda c: np.sign(c) * np.abs(c) ** (q - 1)
    return unit(np.stack([flat(np.sin(a)) * k / RX, up ** (e - 1) / RY, flat(np.cos(a)) * k / rz], -1))


def outside(p, lift, exact=False):
    """Pushes points that sink into the volume out to `lift` above it; the rest stay (or, with
    `exact`, also come down to it). Radial above the widest section, level below it."""
    d = np.asarray(p, float) - HC
    rz = np.where(d[..., 2] > 0, RZ_F, RZ_B)
    sx, sz = np.abs(d[..., 0]) / RX, np.abs(d[..., 2]) / rz
    th = np.degrees(np.arctan2(sx, d[..., 2] / rz))
    e, q = _shape(th)
    h = (sx ** q + sz ** q) ** (1 / q)
    up = np.clip(d[..., 1] / RY, 0, None)
    above = d[..., 1] > 0
    g = np.where(above, (up ** e + h ** e) ** (1 / e), h / _reach(th, d[..., 1] + HC[1]))
    k = (1 + np.asarray(lift, float) / 0.12) / np.maximum(g, 1e-3)
    k = k if exact else np.maximum(1.0, k)
    return HC + d * np.stack([k, np.where(above, k, 1.0), k], -1)


def build(ctx):
    atlas = _Atlas(_Skin(ctx))
    out = _cap(atlas) + _fringe(ctx, atlas) + _nape(atlas) + [_parting()]
    for p in out:
        if not p.w:
            p.rigid("Head")
    front = atlas.finish()
    ctx.model.add(*out)
    ctx.extra_materials = getattr(ctx, "extra_materials", [])
    ctx.extra_materials.append(("hair", {"hair_base": png(_strands()), "hair_front": png(front)}, {
        "hair_main": {"pbrMetallicRoughness": {"baseColorTexture": "hair_base", "metallicFactor": 0.0, "roughnessFactor": 0.45}},
        "hair_front": {"pbrMetallicRoughness": {"baseColorTexture": "hair_front", "metallicFactor": 0.0, "roughnessFactor": 0.45}},
        "cloth_ribbon": {"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0.0, "roughnessFactor": 0.5}},
    }))


# --- drawn textures ------------------------------------------------------------------------------

BASE, LIGHT, DUSK = "#E8E1F8", "#FFFFFF", "#B4A8DE"
INK, THIN = "#463A66", "#8478AE"


def _strands(n=512):
    """Tiled strands of the tails and buns: broad soft bands and a few thin lines."""
    rng = np.random.default_rng(3)
    u, v = np.arange(n) / n, np.arange(n) / n
    band = sum(np.sin(2 * np.pi * (f * u + rng.random())) * a for f, a in ((2, 1.0), (3, 0.8), (5, 0.6), (9, 0.35)))
    band = (band - band.min()) / (band.max() - band.min())
    line = np.zeros(n)
    for c in (0.06, 0.19, 0.33, 0.52, 0.64, 0.83):
        d = np.abs((u - c + 0.5) % 1.0 - 0.5)
        line = np.maximum(line, np.exp(-0.5 * (d / 0.0028) ** 2) * rng.uniform(0.45, 1.0))
    base = np.zeros((n, n, 3), np.float32) + hexrgb(BASE)
    for j in range(n):
        x = (u + 0.010 * np.sin(2 * np.pi * v[j]) + 0.005 * np.sin(4 * np.pi * v[j] + 1)) % 1.0
        b, k = np.interp(x, u, band, period=1), np.interp(x, u, line, period=1)
        c = base[j] + (hexrgb(DUSK) - base[j]) * (0.30 * smoothstep(0.60, 1.0, b))[:, None]
        c = c + (255.0 - c) * (0.7 * smoothstep(0.40, 0.05, b))[:, None]
        base[j] = c + (hexrgb(THIN) - c) * (0.34 * k * (0.75 + 0.25 * np.sin(2 * np.pi * (v[j] + x))))[:, None]
    return base


class _Tile:
    """Rectangle of the drawn texture. `p` is the surface it covers (rows from the root, columns across),
    so that strokes can be given in the coordinates of the author's sheet."""

    def __init__(self, p, w, h, density=1.0, ink=(None, None), lines=(), soft=(), tone=0.0, strand=0.008, strands=(), pen=0.0017, border=0.22, under=0.0, band=None):
        self.border, self.under, self.band = border, under, band
        self.p, self.w, self.h, self.density, self.ink, self.lines, self.soft, self.tone, self.strand, self.strands, self.pen = p, w, h, density, ink, lines, soft, tone, strand, strands, pen

    def paint(self, pw, ph, rng):
        p = _bilinear(self.p, (np.arange(ph) + 0.5) / ph, (np.arange(pw) + 0.5) / pw)
        s, t = ((np.arange(ph) + 0.5) / ph)[:, None], ((np.arange(pw) + 0.5) / pw)[None]
        width = np.linalg.norm(np.diff(p, axis=1), axis=2).sum(1)[:, None]
        step = [np.linalg.norm(np.gradient(p, axis=k), axis=2) for k in (0, 1)]
        px = np.clip(np.maximum(*step), 1e-5, 0.0012)
        n = np.abs(_grid_normal(p, np.ones(3)))
        # Combed volume: slow bands across, brighter ends, dusk at the roots and along the borders.
        keys = rng.random(max(3, int(self.w / self.strand)) + 2)
        band = curve(np.linspace(0, 1, len(keys)), keys)(np.linspace(0, 1, pw))[None]
        if self.band is not None:
            band = np.interp(np.linspace(0, 1, pw), np.linspace(0, 1, len(self.band)), self.band)[None]
        col = np.zeros((ph, pw, 3), np.float32) + hexrgb(BASE)
        dusk = 0.20 * smoothstep(0.55, 1.0, band) + self.tone
        dusk = dusk + self.border * np.exp(-np.minimum(t, 1 - t) * width / 0.0035) * smoothstep(0.1, 0.5, s)
        # Shade where the strands dive under the bun.
        dusk = dusk + self.under * smoothstep(0.50, 0.92, s)
        glow = 0.8 * smoothstep(0.35, 0.0, band)
        # A soft broken ring of light where the dome turns down.
        ring = np.exp(-0.5 * ((p[..., 1] - 1.6480 - 0.006 * (band - 0.5)) / 0.0075) ** 2) * smoothstep(0.30, 0.62, band)
        glow = np.maximum(glow, 0.95 * ring)
        for pts, wd, k in self.soft:
            dusk = dusk + k * np.exp(-0.5 * (self.distance(p, pts, n)[0] / wd) ** 2)
        col = col + (hexrgb(DUSK) - col) * np.clip(dusk, 0, 0.85)[..., None]
        col = col + (hexrgb(LIGHT) - col) * np.clip(glow - dusk, 0, 1)[..., None]
        for pts, wd, k in self.lines:
            d, along = self.distance(p, pts, n)
            w = wd * 0.5 * (0.15 + 0.85 * np.sin(np.pi * np.clip(along, 0.0, 1.0) ** 0.75) ** 0.8)
            a = k * np.clip((w - d) / px + 0.5, 0, 1) * np.clip(2 * w / px, 0.3, 1)
            col = col + (hexrgb(THIN if k < 0.95 else INK) - col) * a[..., None]
        for t0, s0, s1, bend, wd in self.strands:
            k = np.clip((s - s0) / (s1 - s0), 0, 1)
            d = np.abs(t - t0 - bend * np.sin(np.pi * k)) * width
            w = 0.5 * wd * np.sin(np.pi * k) ** 0.6
            col = col + (hexrgb(THIN) - col) * (0.8 * np.clip((w - d) / px + 0.5, 0, 1) * (w > 0.0001))[..., None]
        for side, start in enumerate(self.ink):
            if start is None:
                continue
            lw = np.minimum(self.pen * smoothstep(start, start + 0.14, s) ** 0.6, 0.24 * width)
            d = (t if side == 0 else 1 - t) * width
            col = col + (hexrgb(INK) - col) * np.clip((lw - d) / px + 0.5, 0, 1)[..., None] * (lw > 0.00015)[..., None]
        return col

    @staticmethod
    def distance(p, pts, n):
        """Distance to a stroke seen from the front, (x, y), or after a word: from her left, "side"
        and "nape" (z, y), or from behind, "back" (x, y)."""
        view = pts[0] if isinstance(pts[0], str) else "front"
        ax, pts = (2, 1) if view in ("side", "nape") else (0, 1), pts[view != "front":]
        c = catmull(pts, 26)
        q = p[..., ax]
        best, at = np.full(q.shape[:2], 9.0), np.zeros(q.shape[:2])
        for i in range(25):
            e = c[i + 1] - c[i]
            k = np.clip(((q - c[i]) @ e) / max(e @ e, 1e-12), 0, 1)
            d = np.hypot(q[..., 0] - c[i, 0] - k * e[0], q[..., 1] - c[i, 1] - k * e[1])
            hit = d < best
            best, at = np.where(hit, d, best), np.where(hit, (i + k) / 25, at)
        x, z = p[..., 0], p[..., 2]
        seen = {"front": (z > -0.02) & (n[..., 2] > 0.15), "side": (x > 0.035) & (n[..., 0] > 0.12),
                "nape": (x > 0.014) & (z < -0.015) & (n[..., 0] > 0.40), "back": (z < -0.02) & (n[..., 2] > 0.06)}[view]
        return np.where(seen, best, 9.0), at


def _bilinear(g, s, t):
    a, b = s * (g.shape[0] - 1), t * (g.shape[1] - 1)
    i, j = np.minimum(a.astype(int), g.shape[0] - 2), np.minimum(b.astype(int), g.shape[1] - 2)
    fa, fb = (a - i)[:, None, None], (b - j)[None, :, None]
    q = lambda di, dj: g[np.ix_(i + di, j + dj)]
    return (q(0, 0) * (1 - fb) + q(0, 1) * fb) * (1 - fa) + (q(1, 0) * (1 - fb) + q(1, 1) * fb) * fa


class _Atlas:
    """Packs the drawn tiles in shelves; parts keep local (across, along) coordinates until then."""
    W, H, PAD = 1024, 2048, 3

    def __init__(self, skin):
        self.items, self.skin = [], skin

    def add(self, tile, *parts):
        self.items.append((tile, parts))

    def finish(self):
        ppm = 6500.0
        while not (boxes := self._shelves(ppm)):
            ppm *= 0.98
        img = np.zeros((self.H, self.W, 3), np.float32) + hexrgb(BASE)
        rng = np.random.default_rng(5)
        for (tile, parts), (x, y, w, h) in zip(self.items, boxes):
            q = self.PAD
            img[y - q:y + h + q, x - q:x + w + q] = np.pad(tile.paint(w, h, rng), ((q, q), (q, q), (0, 0)), mode="edge")
            for p in parts:
                p.uv = (np.array([x, y]) + 0.5 + p.uv * [w - 1, h - 1]) / [self.W, self.H]
        return img

    def _shelves(self, ppm):
        size = [(int(np.ceil(t.w * ppm * t.density)), int(np.ceil(t.h * ppm * t.density))) for t, _ in self.items]
        boxes, x, y, tall, q = {}, 0, 0, 0, 2 * self.PAD
        for i in sorted(range(len(size)), key=lambda i: -size[i][1]):
            w, h = size[i]
            if x + w + q > self.W:
                x, y, tall = 0, y + tall, 0
            if w + q > self.W or y + h + q > self.H:
                return None
            boxes[i] = (x + self.PAD, y + self.PAD, w, h)
            x, tall = x + w + q, max(tall, h + q)
        return [boxes[i] for i in range(len(size))]


class _Skin:
    """Face and neck as built by head.py: the hair rests on them whatever their exact shape."""

    def __init__(self, ctx):
        self.tree, v, tri = None, [], []
        for p in ctx.model.parts:
            # Ears stay out: hair may touch them.
            if p.mat == "face_skin" and len(p.v) > 100 and np.abs(p.v[:, 0]).min() < 0.02:
                tri += (p.tri + sum(map(len, v))).tolist()
                v.append(p.v)
        if v:
            self.tree = BVHTree.FromPolygons(np.vstack(v).tolist(), tri)

    def clear(self, p, gap):
        """Moves points of a grid that are closer than `gap` in front of the face forwards."""
        dz = np.zeros(p.shape[:2])
        for i in np.ndindex(*dz.shape):
            x, y, z = p[i]
            if self.tree and z > 0.02:
                hit = self.tree.ray_cast((x, y, 0.3), (0, 0, -1), 0.28)[0]
                dz[i] = 0 if hit is None else max(0.0, hit.z + gap - z)
        # The neighbours follow, so the clump bends instead of folding.
        for _ in range(3):
            e = np.pad(dz, 1, mode="edge")
            dz = np.maximum(dz, 0.7 * np.max([e[:-2, 1:-1], e[2:, 1:-1], e[1:-1, :-2], e[1:-1, 2:]], 0))
        dz[-1] = dz[-1].max()
        return p + np.stack([np.zeros_like(dz), np.zeros_like(dz), dz], -1)

    def snap(self, p):
        """Nearest points on the skin, a hair's breadth inside."""
        q = np.array(p, float)
        for i in range(len(q)):
            if self.tree:
                at, n, _, d = self.tree.find_nearest(q[i].tolist())
                if d < 0.03:
                    q[i] = np.array(at) - np.array(n) * 0.0012
        return q


# --- scalp ---------------------------------------------------------------------------------------


def _facing(p, n):
    """Winds the triangles of `p` along the reference normals `n`."""
    f = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
    flip = (f * n[p.tri].mean(1)).sum(1) < 0
    p.tri[flip] = p.tri[flip][:, ::-1]
    p.tri = p.tri[np.linalg.norm(f, axis=1) > 1e-11]
    return p


def _dome_normal(p, low=0.0):
    """Outward normal of the hairstyle as a whole; toon bands follow it, not every clump.
    `low` moves its centre down, so that hanging hair still looks up a little."""
    d = (p - HC + [0, low, 0]) / [RX ** 2, RY ** 2, RZ_F ** 2]
    d[..., 2] = np.where(p[..., 2] < 0, d[..., 2] * (RZ_F / RZ_B) ** 2, d[..., 2])
    d[..., 1] = np.maximum(d[..., 1], 0)
    return unit(d)


# Hairline of her left side, from the nape under the ear to the forehead: point on the skin, and
# where the combed volume starts above it.
LINE = np.array([
    [(0.000, 1.4725, -0.0440), (0.000, 1.4805, -0.0545)], [(0.012, 1.4728, -0.0425), (0.013, 1.4810, -0.0530)],
    [(0.024, 1.4755, -0.0385), (0.026, 1.4835, -0.0490)], [(0.037, 1.4810, -0.0345), (0.039, 1.4880, -0.0455)],
    [(0.048, 1.4880, -0.0310), (0.050, 1.4945, -0.0420)], [(0.056, 1.4965, -0.0285), (0.058, 1.5030, -0.0400)],
    [(0.062, 1.5060, -0.0255), (0.064, 1.5120, -0.0370)], [(0.066, 1.5200, -0.0260), (0.068, 1.5250, -0.0370)],
    [(0.069, 1.5350, -0.0280), (0.071, 1.5400, -0.0380)], [(0.071, 1.5480, -0.0290), (0.074, 1.5540, -0.0380)],
    [(0.073, 1.5575, -0.0260), (0.078, 1.5640, -0.0330)], [(0.073, 1.5420, -0.0170), (0.079, 1.5580, -0.0210)],
    [(0.0750, 1.5410, -0.0100), (0.082, 1.5560, -0.0110)], [(0.0775, 1.5480, 0.0030), (0.092, 1.5630, 0.0010)], [(0.0780, 1.5720, 0.0085), (0.101, 1.5880, 0.0050)],
    [(0.074, 1.6000, 0.0220), (0.100, 1.6230, 0.0180)], [(0.069, 1.6200, 0.0400), (0.087, 1.6500, 0.0480)],
    [(0.057, 1.6350, 0.0600), (0.062, 1.6690, 0.0750)], [(0.036, 1.6480, 0.0740), (0.036, 1.6760, 0.1000)],
    [(0.018, 1.6520, 0.0800), (0.018, 1.6780, 0.1050)], [(0.000, 1.6530, 0.0820), (0.000, 1.6810, 0.1100)]])
POLE, TIE = np.array([0.0800, 1.6160, -0.0850]), np.array([0.1160, 1.6240, -0.0950])


def _cap(atlas):
    """The hair combed from the parting, the temples and the nape towards both buns: one smooth
    closed volume per side, only drawn apart by ink."""
    na, nb, nv = 14, 24, 18
    # Loop: along the parting from the forehead over the crown to the nape, then back by the hairline.
    a = np.linspace(np.arctan2(LINE[-1, 1, 1] - HC[1], LINE[-1, 1, 2]), np.pi, na)
    arc = HC + np.column_stack([np.zeros(na), np.sin(a), np.cos(a)]) * 0.1
    arc = _on_volume(np.vstack([arc, [(0, y, -0.10) for y in (1.575, 1.554, 1.534, 1.516, 1.501, 1.490)]]))
    na = len(arc)
    # The halves meet in a shallow groove.
    top = [arc - _dome_normal(arc) * (0.0012 + 0.0016 * smoothstep(0.0, -0.06, arc[:, 2:])), _on_volume(arc + [0.0060, 0, 0])]
    # Strands leave it slanting down, or the parting would catch the ring of light over its whole length.
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(arc, axis=0), axis=1))]
    start = d - 0.011 * smoothstep(0.03, -0.06, arc[:, 2]) * smoothstep(1.4815, 1.500, arc[:, 1])
    top[0] = np.column_stack([np.interp(start, d, top[0][:, k]) for k in range(3)])
    edge = catmull(LINE[:, 0], nb)
    low = [atlas.skin.snap(edge), catmull(LINE[:, 1], nb)]
    # The skin is open above the ear: there the hair stays down over the gap.
    over = (edge[:, 2] < 0.01) & (edge[:, 2] > -0.022) & (edge[:, 1] > 1.54)
    low[0][over] = edge[over]
    b0, b1 = np.vstack([top[0], low[0]]), np.vstack([top[1], low[1]])
    v = np.linspace(0, 1, nv)[:, None, None] ** 0.9
    neck = unit((b1 - POLE) * [0, 1, 1]) * [0, 0.024, 0.018]
    # Strands hang a little on their way: they leave the parting downwards and rise from the nape in an arc.
    y, z = b1[:, 1], b1[:, 2]
    sag = np.where(np.arange(len(b1)) < na, 0.024 * smoothstep(0.02, -0.08, z) * smoothstep(1.495, 1.610, y),
                   0.009 * smoothstep(1.560, 1.520, y) * smoothstep(1.478, 1.495, y) * (z < 0))
    g = b1[None] * (1 - v) + (POLE + neck) * v - 4 * v * (1 - v) * sag[:, None] * [0, 1, 0]
    # On the volume at once, but behind the ear the hair lifts slowly off the skin.
    tight = np.r_[np.zeros(na), smoothstep(0.012, 0.045, low[1][:, 0]) * (low[1][:, 1] < 1.60)][:, None]
    g = lerp(g, _on_volume(g), 1 - tight * (1 - smoothstep(0.0, 0.55, v)))
    # Drawn out sideways to a neck that the bun hides.
    g = g + (TIE - POLE)[None, None] * smoothstep(0.42, 1.0, v) ** 1.3
    g = np.concatenate([b0[None], g, np.broadcast_to(TIE + [0.004, 0, 0], g[:1].shape)])
    n = _dome_normal(g, 0.055)
    # The neck of the bun turns away from the dome.
    own = _grid_normal(g, np.ones(3))
    own = own * np.sign((own * n).sum(-1)[2:8].sum())
    n = unit(lerp(n, own, 0.40 * smoothstep(nv * 0.6, nv * 0.95, np.arange(len(g)))[:, None, None]))
    t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g[1], axis=0), axis=1))]
    s = np.array([0, 0.05] + list(0.05 + 0.90 * np.linspace(0, 1, nv)[1:] ** 0.9) + [1.0])
    ear = na + int(np.argmax(low[1][:, 1] > 1.560))
    lines, strands = _cap_lines(), _cap_strands(g, s, t, na)
    keys = np.random.default_rng(11).random(18)
    band = curve(np.linspace(0, t[-1], len(keys)), keys)
    out = []
    # Three slices of the loop: crown, back with the nape, temple.
    for i0, i1, density in ((0, 8, 0.45), (8, ear, 0.75), (ear, len(t) - 1, 0.40)):
        k, w = slice(i0, i1 + 1), t[i1] - t[i0]
        x = (t[k] - t[i0]) / w
        uv = np.stack(np.broadcast_arrays(x[None], s[:, None]), -1).reshape(-1, 2)
        q = Part(g[:, k].reshape(-1, 3), grid_tris(nv + 2, len(x)), uv, WHITE, mat="hair_front")
        q.n = n[:, k].reshape(-1, 3)
        # No contour along the hairline: there the skin shows between the strokes.
        q.outline = (np.where(np.arange(len(t))[k] < na, 1.0, smoothstep(0.02, 0.16, s)[:, None]) * 0.6).reshape(-1)
        f = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
        q.tri = q.tri if (f * q.n[q.tri[:, 0]]).sum() > 0 else q.tri[:, ::-1]
        r = q.mirrored()
        at = np.linspace(0, 1, 90)
        fine = np.stack([[np.interp(z, s, g[:, i, c]) for z in np.linspace(0, 1, 48)] for i in range(i0, i1 + 1) for c in range(3)], -1)
        fine = np.stack([[np.interp(at, x, row[c::3]) for c in range(3)] for row in fine]).transpose(0, 2, 1)
        atlas.add(_Tile(fine, w, 0.15, density, lines=lines, soft=CAP_SOFT, tone=0.06, border=0.0, under=0.34, band=band(np.linspace(t[i0], t[i1], 200)),
                        strands=[((a - t[i0]) / w, *b) for a, *b in strands]), q, r)
        out += [q, r]
    return out


CAP_SOFT = [(["back", (0.0, 1.700), (0.0, 1.600), (0.0, 1.480)], 0.0050, 0.30)]


# The parting behind, combed in a zigzag: x and height of its corners.
PARTING = [(0.0, 1.7185), (0.0060, 1.7030), (-0.0055, 1.6870), (0.0055, 1.6700), (-0.0055, 1.6520), (0.0050, 1.6330), (-0.0045, 1.6130), (0.0035, 1.5930), (0.0, 1.5700), (0.0, 1.5000)]


def _parting():
    """Thin line laid over the seam of both halves of the cap, which share one mirrored drawing."""
    k = np.array(PARTING)
    p = np.vstack([np.linspace(a, b, 5)[:-1] for a, b in zip(k, k[1:])] + [k[-1:]])
    half = 0.0011 * np.clip(np.minimum(np.arange(len(p)), np.arange(len(p))[::-1]) / 5, 0.1, 1)
    # Deep enough behind to land on the back of the dome.
    z = -np.sqrt(np.clip(1 - ((p[:, 1] - HC[1]) / RY).clip(0, 1) ** 2, 0.0, 1)) * RZ_B
    g = np.stack([outside(np.column_stack([p[:, 0] + half * e, p[:, 1], z]), 0.0009, exact=True) for e in (-1, 1)], 1)
    q = Part(g.reshape(-1, 3), grid_tris(len(p), 2), np.full((len(p) * 2, 2), 0.5), lin("#8C80B8"), mat="hair_main", outline=0.0)
    q.n = _dome_normal(q.v)
    return _facing(q, q.n)


def _cap_lines():
    """Ink of the cap in the coordinates of the sheet: the arcs of the crown, the strands that rise
    behind the ear, the short strokes of the hairline and the parting."""
    front = [([(0.0015, 1.7045), (0.009, 1.7095), (0.021, 1.7135), (0.034, 1.7145)], 0.0011, 0.9),
             ([(0.0015, 1.7000), (0.008, 1.7060), (0.018, 1.7090), (0.032, 1.7085)], 0.0011, 0.9),
             (["side", (0.030, 1.7020), (-0.005, 1.7000), (-0.045, 1.6850), (-0.070, 1.6600)], 0.0010, 0.8)]
    short = [[(-0.0245, 1.5030), (-0.0324, 1.5047)], [(-0.0280, 1.4987), (-0.0354, 1.5013)], [(-0.0292, 1.4962), (-0.0385, 1.4982)],
             [(-0.0300, 1.4933), (-0.0396, 1.4953)], [(-0.0325, 1.4848), (-0.0395, 1.4882)], [(-0.0330, 1.4806), (-0.0400, 1.4835)],
             [(-0.0345, 1.4790), (-0.0420, 1.4812)], [(-0.0385, 1.4734), (-0.0412, 1.4778)], [(-0.0400, 1.4715), (-0.0440, 1.4765)]]
    nape = [[(x, 1.4725), (x + d, 1.4725 + h)] for x, d, h in ((0.0030, 0.0004, 0.010), (0.0072, 0.0012, 0.007), (0.0110, 0.0022, 0.012), (0.0155, 0.0024, 0.008), (0.0195, 0.0040, 0.011))]
    return (front + [(["nape", *p], 0.0011, 0.96) for p in short] + [(["back", *p], 0.0011, 0.96) for p in nape])


def _cap_strands(g, s, t, na):
    """Long arcs that run with the strands into the bun: (place on the loop, start, end, bend, width)."""
    at = lambda i: float(np.interp(i, np.arange(len(t)), t))
    # From the parting, by the column where they leave it.
    out = [(at(i), a, b, 0.0, w) for i, a, b, w in (
        (2.4, 0.10, 0.62, 0.0009), (4.6, 0.20, 0.80, 0.0009), (6.3, 0.05, 0.72, 0.0011), (8.7, 0.03, 0.80, 0.0012), (10.3, 0.03, 0.95, 0.0013), (11.1, 0.35, 0.97, 0.0010),
        (12.5, 0.03, 0.97, 0.0014), (14.3, 0.03, 0.97, 0.0013), (15.2, 0.30, 0.95, 0.0010), (16.9, 0.03, 0.96, 0.0013), (na + 13.5, 0.06, 0.70, 0.0010), (na + 16.0, 0.08, 0.72, 0.0010))]
    # From the hairline behind the ear, by the points (z, y) of the profile where they start.
    for z, y, b, w in ((-0.0360, 1.5700, 0.80, 0.0010), (-0.0400, 1.5560, 0.86, 0.0011), (-0.0480, 1.5330, 0.90, 0.0012), (-0.0410, 1.5120, 0.92, 0.0013),
                       (-0.0370, 1.4895, 0.70, 0.0012), (-0.0450, 1.4790, 0.90, 0.0014), (-0.0520, 1.4790, 0.75, 0.0011)):
        d = np.hypot(g[:, na:na + 14, 2] - z, g[:, na:na + 14, 1] - y)
        j = d.min(0).argmin()
        i, k = d[:, j].argmin(), np.clip(j + np.array([-1, 1]), 0, 13)
        near = d.min(0)[k]
        side = int(near.argmin())
        out.append((at(na + j + (2 * side - 1) * 0.5 * d.min() / max(near[side], 1e-6)), float(s[i]), b, 0.0, w))
    return out


def _on_volume(p):
    return outside(p, 0.0, exact=True)


# --- clumps --------------------------------------------------------------------------------------


def panel(atlas, left, right, pen=0.0017, nseg=13, cols=5, bulge=0.13, lift=0.001, surf=None, free=0.40, ink=(0.12, 0.12), lines=(), soft=(), tone=0.0, density=1.0):
    """Clump drawn by its two borders (same number of keys, root to tip). It swells between them,
    rests on the volume near the crown and has an underside where it hangs free."""
    ab = np.concatenate([np.asarray(left, float), np.asarray(right, float)], 1)
    fine = catmull(ab, 160)
    mid = (fine[:, :3] + fine[:, 3:]) / 2
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(mid, axis=0), axis=1))]
    at = np.linspace(0, d[-1], nseg + 1)
    ab = np.column_stack([np.interp(at, d, fine[:, k]) for k in range(6)])
    if surf is not None:
        ab[:, 2], ab[:, 5] = surf(ab[:, 0], ab[:, 1]), surf(ab[:, 3], ab[:, 4])
    a, b = ab[:, None, :3], ab[:, None, 3:]
    t = np.sin(np.linspace(-1, 1, cols) * 1.15) / np.sin(1.15)
    p = a + (b - a) * ((t + 1) / 2)[None, :, None]
    w = np.linalg.norm(b - a, axis=2)
    across = unit(np.where(w[..., None] > 1e-6, b - a, [1.0, 0, 0]))
    tan = unit(np.gradient((a + b)[:, 0], axis=0))[:, None]
    out = unit(np.cross(tan, across))
    axis = np.array([0, 0, 0.01])
    ref = (p[:, cols // 2] - [0, 1.0, 0]) * [1, 0, 1] - axis + [0, 0.02, 0]
    out = out * np.sign((out[:, 0] * ref).sum(1))[:, None, None]
    if surf is not None:
        p[..., 2] = surf(p[..., 0], p[..., 1])
        p = p + _dome_normal(p) * lift
    p = p + out * (bulge * w)[..., None] * (1 - t ** 2)[None, :, None]
    hold = smoothstep(1.640, 1.668, p[..., 1])[..., None]
    # Roots start flush with the hair below, so the parting shows no steps.
    rise = max(lift, 0.0006) * smoothstep(0.0, 0.16, at / d[-1])[:, None] + 0.0003
    p = p * (1 - hold) + outside(p, rise + 0.05 * w * (1 - t ** 2)[None]) * hold
    for _ in range(2):
        p[1:-1] = 0.25 * p[:-2] + 0.5 * p[1:-1] + 0.25 * p[2:]
    p = atlas.skin.clear(p, 0.0030 + 0.4 * max(lift, 0.0))
    n = unit(0.22 * _grid_normal(p, out) + 0.78 * _dome_normal(p, 0.055))
    s = at / d[-1]
    uv = np.stack(np.broadcast_arrays(((t + 1) / 2)[None], s[:, None]), -1).reshape(-1, 2)
    q = Part(p.reshape(-1, 3), grid_tris(nseg + 1, cols), uv, WHITE, mat="hair_front")
    q.n = n.reshape(-1, 3)
    _facing(q, np.broadcast_to(out, p.shape).reshape(-1, 3))
    q.outline = np.repeat(smoothstep(0.02, 0.25, s) * np.clip(w[:, 0] / 0.006, 0, 1) ** 0.7, cols)
    q.s = np.repeat(s, cols)
    i0 = int(np.searchsorted(s, free))
    under = Part(p[i0:, [0, -1]].reshape(-1, 3), grid_tris(nseg + 1 - i0, 2), uv.reshape(nseg + 1, cols, 2)[i0:, [0, -1]].reshape(-1, 2) * [0.2, 0.05] + [0.4, 0.0], lerp(WHITE, SHADE, 0.8), mat="hair_front")
    under.n = np.repeat(-out[i0:, 0], 2, 0)
    _facing(under, under.n)
    under.outline = np.repeat(np.clip(w[i0:, 0] / 0.006, 0, 1) ** 0.7, 2)
    under.s = np.repeat(s[i0:], 2)
    whole = _merge(q, under)
    even = _bilinear(p, np.linspace(0, 1, 100), np.interp(np.linspace(0, 1, 33), (t + 1) / 2, np.linspace(0, 1, cols)))
    atlas.add(_Tile(even, w.max(), d[-1], density, ink, lines, soft, tone, pen=pen), whole)
    return whole


def _merge(a, b):
    q = Part(np.vstack([a.v, b.v]), np.vstack([a.tri, b.tri + len(a.v)]), np.vstack([a.uv, b.uv]), np.vstack([a.rgb, b.rgb]), mat=a.mat,
             outline=np.r_[a.outline, b.outline])
    q.n, q.s = np.vstack([a.n, b.n]), np.r_[a.s, b.s]
    return q


def _grid_normal(p, ref):
    n = unit(np.cross(np.gradient(p, axis=0), np.gradient(p, axis=1)) + 1e-12)
    return n * np.sign((n * ref).sum(-1, keepdims=True) + 1e-9)


# --- fringe and side locks -----------------------------------------------------------------------

_mid = curve([1.530, 1.5355, 1.550, 1.570, 1.585, 1.600, 1.610, 1.635, 1.655, 1.670, 1.682, 1.691, 1.697, 1.7045, 1.711],
             [0.1300, 0.1325, 0.1395, 0.1455, 0.1480, 0.1480, 0.1465, 0.1370, 0.1255, 0.1145, 0.1050, 0.0965, 0.0870, 0.0680, 0.0480])
_rim = curve([1.530, 1.550, 1.570, 1.590, 1.615, 1.640, 1.665, 1.680, 1.690, 1.700], [0.1050, 0.1040, 0.1015, 0.0990, 0.0970, 0.0970, 0.0920, 0.0800, 0.0710, 0.0550])


def bangs(x, y):
    """Depth of the central fringe: the profile of the sheet at the middle, back on the brow at its sides."""
    k = np.clip(np.abs(x) / 0.038, 0, 1.25) ** 1.8
    return _mid(y) * (1 - k) + _rim(y) * k


def _front(x, y, lift=0.0):
    """Depth of the volume seen from the front."""
    up = np.clip((y - HC[1]) / RY, 0, 0.9999)
    z = 0.0
    for _ in range(12):
        th = np.degrees(np.arctan2(abs(x) / RX, z / RZ_F))
        e, q = _shape(th)
        k = (1 - up ** e) ** (1 / e)
        z = RZ_F * max(k ** q - (abs(x) / RX) ** q, 0.0) ** (1 / q)
    return z + lift


def _keys(rows):
    """(x, y) rests on the volume, (x, y, z) is free."""
    return [r if len(r) == 3 else (r[0], r[1], float(_front(*r))) for r in rows]


# The two arcs that open the parting, as drawn from the front.
ARC_L = [(0.0045, 1.6905), (0.0120, 1.6938), (0.0230, 1.6912), (0.0360, 1.6795), (0.0500, 1.6585), (0.0610, 1.6400), (0.0700, 1.6180)]
ARC_R = [(-0.0065, 1.6900), (-0.0140, 1.6955), (-0.0280, 1.6925), (-0.0440, 1.6805), (-0.0600, 1.6595), (-0.0710, 1.6360), (-0.0785, 1.6080)]


def _fringe(ctx, atlas):
    out = []
    chains = {}
    for name, keys in (
        ("spring_hair_front_1", [(0.000, 1.640, 0.128), (-0.008, 1.592, 0.136), (-0.0195, 1.537, 0.122)]),
        ("spring_hair_front_2", [(0.056, 1.632, 0.082), (0.068, 1.594, 0.070), (0.079, 1.555, 0.053)]),
        ("spring_hair_front_3", [(-0.056, 1.632, 0.082), (-0.066, 1.594, 0.070), (-0.072, 1.553, 0.056)]),
        ("spring_hair_front_4", [(0.088, 1.590, 0.024), (0.090, 1.540, 0.018), (0.085, 1.480, 0.018), (0.062, 1.408, 0.030)]),
        ("spring_hair_front_5", [(-0.094, 1.590, 0.024), (-0.096, 1.540, 0.018), (-0.088, 1.480, 0.022), (-0.060, 1.410, 0.044)]),
    ):
        chains[name[-1]] = add_chain(ctx, name, "Head", np.array(keys))

    def hang(q, chain, y_free, y_tip):
        """Head at the root, then along the chain by height."""
        y = q.v[:, 1]
        k = smoothstep(y_free, lerp(y_free, y_tip, 0.45), y)
        out.append(along_chain(q, chains[chain], np.clip((y_free - y) / (y_free - y_tip), 0, 1), k))

    dark = lambda pts, wd=0.0045, k=0.40: (pts, wd, k)
    thin = lambda *pts, wd=0.0011, k=0.9: (list(pts), wd, k)

    # Central fringe: three broad clumps on one surface, the middle one ends between the brows.
    F = {"nseg": 15, "bulge": 0.035}
    curl = lambda k: lambda x, y: bangs(x, y) - k * smoothstep(1.605, 1.545, y)
    shade = [dark(ARC_L), dark(ARC_R)]
    crescent = [thin((-0.0135, 1.6880), (-0.0230, 1.6750), (-0.0265, 1.6560), (-0.0225, 1.6330), (-0.0100, 1.6130)),
                thin((-0.0150, 1.6730), (-0.0190, 1.6560), (-0.0165, 1.6350), (-0.0095, 1.6165), (-0.0095, 1.6060), wd=0.0009)]
    hang(panel(atlas, [(0.0000, 1.700, 0), (0.0080, 1.682, 0), (0.0140, 1.655, 0), (0.0170, 1.620, 0), (0.0160, 1.587, 0), (0.0105, 1.5655, 0), (0.0022, 1.5442, 0)],
               [(0.0050, 1.700, 0), (0.0180, 1.686, 0), (0.0260, 1.663, 0), (0.0330, 1.637, 0), (0.0355, 1.612, 0), (0.0305, 1.586, 0), (0.0022, 1.5442, 0)],
               lift=-0.0012, ink=(0.50, 0.57), surf=curl(0.018), soft=shade, lines=[thin((0.0235, 1.6120), (0.0205, 1.5920), (0.0125, 1.5720), (0.0060, 1.5560))], **F), "1", 1.640, 1.545)
    hang(panel(atlas, [(-0.0050, 1.700, 0), (-0.0190, 1.686, 0), (-0.0300, 1.663, 0), (-0.0390, 1.637, 0), (-0.0425, 1.612, 0), (-0.0365, 1.582, 0), (-0.0160, 1.5560, 0)],
               [(0.0000, 1.700, 0), (-0.0060, 1.682, 0), (-0.0110, 1.655, 0), (-0.0140, 1.620, 0), (-0.0155, 1.592, 0), (-0.0165, 1.573, 0), (-0.0160, 1.5560, 0)],
               lift=-0.0004, ink=(0.57, 0.50), surf=curl(0.026), soft=shade, lines=crescent + [thin((-0.0310, 1.6630), (-0.0385, 1.6420), (-0.0405, 1.6250)), thin((-0.0315, 1.6150), (-0.0300, 1.5930), (-0.0255, 1.5770), (-0.0185, 1.5620))], **F), "1", 1.640, 1.555)
    hang(panel(atlas, [(-0.0045, 1.701, 0), (-0.0150, 1.684, 0), (-0.0205, 1.655, 0), (-0.0215, 1.620, 0), (-0.0190, 1.590, 0), (-0.0160, 1.560, 0), (-0.0213, 1.5352, 0)],
               [(0.0045, 1.701, 0), (0.0150, 1.684, 0), (0.0210, 1.655, 0), (0.0235, 1.620, 0), (0.0205, 1.592, 0), (0.0080, 1.5610, 0), (-0.0213, 1.5352, 0)],
               lift=0.0020, surf=bangs, pen=0.0012, ink=(0.42, 0.42), soft=shade, lines=crescent + [
                   thin((0.0230, 1.6690), (0.0290, 1.6520), (0.0340, 1.6260)), thin((-0.0090, 1.5950), (-0.0110, 1.5800), (-0.0150, 1.5620)),
                   thin((0.0120, 1.6680), (0.0150, 1.6500), (0.0115, 1.6290), (0.0000, 1.6070))], **F), "1", 1.640, 1.537)
    # The lock that crosses it and springs off the forehead.
    hang(panel(atlas, [(0.0105, 1.6680, 0.1215), (0.0090, 1.6480, 0.1350), (0.0040, 1.6260, 0.1450), (-0.0070, 1.6060, 0.1530), (-0.0240, 1.5805, 0.1645)],
               [(0.0120, 1.6680, 0.1215), (0.0150, 1.6480, 0.1340), (0.0120, 1.6260, 0.1440), (0.0000, 1.6035, 0.1520), (-0.0240, 1.5805, 0.1645)],
               nseg=9, cols=3, lift=0.0030, free=0.5, pen=0.0011, ink=(0.30, 0.10)), "1", 1.640, 1.555)

    # Temples: her left, then two clumps on her right.
    hang(panel(atlas, _keys([(0.0060, 1.6950), (0.0170, 1.6830), (0.0270, 1.6620), (0.0355, 1.6130, 0.1010), (0.0455, 1.5930, 0.0925), (0.0580, 1.5740, 0.0790), (0.0788, 1.5532, 0.0550)]),
               _keys([(0.0120, 1.6970), (0.0370, 1.6830), (0.0540, 1.6560), (0.0690, 1.6240, 0.0500), (0.0775, 1.5930, 0.0430), (0.0812, 1.5720, 0.0430), (0.0788, 1.5532, 0.0550)]),
               lift=0.0022, nseg=14, bulge=0.10, soft=[dark(ARC_L)], ink=(0.10, 0.45),
               lines=[thin((0.0500, 1.6180), (0.0570, 1.5960), (0.0655, 1.5740), (0.0740, 1.5590)), thin((0.0540, 1.6080), (0.0615, 1.5860), (0.0690, 1.5700))]), "2", 1.632, 1.555)
    hang(panel(atlas, _keys([(-0.0060, 1.6950), (-0.0200, 1.6840), (-0.0310, 1.6630), (-0.0432, 1.6120, 0.0985), (-0.0508, 1.5920, 0.0900), (-0.0572, 1.5740, 0.0815), (-0.0612, 1.5565, 0.0755)]),
               _keys([(-0.0120, 1.6970), (-0.0360, 1.6840), (-0.0520, 1.6580), (-0.0640, 1.6200, 0.0770), (-0.0665, 1.5970, 0.0710), (-0.0650, 1.5760, 0.0730), (-0.0612, 1.5565, 0.0755)]),
               lift=0.0018, nseg=13, bulge=0.10, soft=[dark(ARC_R)], ink=(0.10, 0.45), lines=[thin((-0.0570, 1.6170), (-0.0620, 1.5980), (-0.0630, 1.5790))]), "3", 1.632, 1.555)
    hang(panel(atlas, _keys([(-0.0180, 1.6960), (-0.0400, 1.6780), (-0.0530, 1.6500), (-0.0605, 1.6180, 0.0860), (-0.0640, 1.5920, 0.0780), (-0.0685, 1.5710, 0.0690), (-0.0772, 1.5500, 0.0560)]),
               _keys([(-0.0240, 1.6975), (-0.0490, 1.6800), (-0.0650, 1.6520), (-0.0760, 1.6200, 0.0480), (-0.0820, 1.5920, 0.0430), (-0.0838, 1.5700, 0.0410), (-0.0772, 1.5500, 0.0560)]),
               lift=0.0030, nseg=14, bulge=0.10, soft=[dark(ARC_R)], pen=0.0014, ink=(0.42, 0.45), lines=[thin((-0.0670, 1.6150), (-0.0700, 1.5900), (-0.0745, 1.5660))]), "3", 1.632, 1.552)

    # Shorter side locks: they leave the parting as the two arcs, cover the temple and hook back
    # to the cheek at the height of the mouth.
    hang(panel(atlas, _keys(ARC_L[:6]) + [(0.0735, 1.6080, 0.0560), (0.0785, 1.5700, 0.0400), (0.0790, 1.5380, 0.0370), (0.0740, 1.5110, 0.0415), (0.0572, 1.4900, 0.0535)],
               _keys([(0.0040, 1.7000), (0.0170, 1.7045), (0.0400, 1.7020), (0.0620, 1.6920), (0.0820, 1.6720), (0.0940, 1.6470)]) + [(0.1095, 1.6080, 0.0000), (0.1085, 1.5700, 0.0060), (0.1000, 1.5330, 0.0140), (0.0850, 1.5060, 0.0270), (0.0572, 1.4900, 0.0535)],
               lift=0.0034, nseg=22, bulge=0.12, free=0.50, ink=(0.02, 0.05), lines=[
                   thin((0.0040, 1.7005), (0.0200, 1.7030), (0.0430, 1.6970), (0.0620, 1.6830)), thin((0.0880, 1.6480), (0.0900, 1.6200), (0.0890, 1.5950)),
                   thin((0.0870, 1.5450), (0.0850, 1.5250), (0.0790, 1.5080), (0.0690, 1.4970))]), "4", 1.600, 1.440)
    hang(panel(atlas, _keys(ARC_R[:6]) + [(-0.0800, 1.6060, 0.0560), (-0.0840, 1.5720, 0.0420), (-0.0820, 1.5450, 0.0380), (-0.0755, 1.5160, 0.0415), (-0.0585, 1.4950, 0.0530)],
               _keys([(-0.0040, 1.7000), (-0.0190, 1.7065), (-0.0430, 1.7030), (-0.0650, 1.6930), (-0.0850, 1.6740), (-0.0990, 1.6480)]) + [(-0.1140, 1.6100, 0.0060), (-0.1165, 1.5760, 0.0090), (-0.1100, 1.5420, 0.0150), (-0.0900, 1.5095, 0.0290), (-0.0585, 1.4950, 0.0530)],
               lift=0.0034, nseg=22, bulge=0.12, free=0.50, ink=(0.02, 0.05), lines=[
                   thin((-0.0040, 1.7010), (-0.0200, 1.7045), (-0.0430, 1.6980), (-0.0650, 1.6830)), thin((-0.1040, 1.6350), (-0.1035, 1.6080), (-0.1015, 1.5800)),
                   thin((-0.1020, 1.5510), (-0.0960, 1.5310), (-0.0860, 1.5130), (-0.0740, 1.5020))]), "5", 1.600, 1.440)

    # Her right: the outer sweep and the second hook below.
    hang(panel(atlas, _keys([(-0.0600, 1.6900), (-0.0840, 1.6680)]) + [(-0.1000, 1.6300, 0.0040), (-0.1070, 1.5900, 0.0060), (-0.1120, 1.5500, 0.0120), (-0.1140, 1.5150, 0.0190), (-0.1105, 1.4840, 0.0190)],
               _keys([(-0.0640, 1.6990), (-0.0900, 1.6780)]) + [(-0.1130, 1.6400, -0.0050), (-0.1255, 1.6050, -0.0100), (-0.1262, 1.5650, -0.0060), (-0.1220, 1.5220, 0.0020), (-0.1105, 1.4840, 0.0190)],
               lift=0.0024, nseg=16, cols=4, bulge=0.16, free=0.40, ink=(0.60, 0.10), lines=[thin((-0.1130, 1.6150), (-0.1185, 1.5900), (-0.1200, 1.5550))]), "5", 1.600, 1.440)
    hang(panel(atlas, [(-0.0870, 1.6000, 0.0360), (-0.0900, 1.5550, 0.0330), (-0.0890, 1.5200, 0.0320), (-0.0830, 1.4940, 0.0370), (-0.0735, 1.4725, 0.0460)],
               [(-0.1130, 1.6000, 0.0040), (-0.1155, 1.5550, 0.0040), (-0.1110, 1.5180, 0.0080), (-0.0990, 1.4890, 0.0210), (-0.0735, 1.4725, 0.0460)],
               nseg=11, cols=4, free=0.2, tone=0.05, lines=[thin((-0.1050, 1.5400), (-0.1000, 1.5080), (-0.0890, 1.4850))]), "5", 1.600, 1.440)

    # Long locks that pass the chin and reach the collar.
    hang(panel(atlas, [(0.0800, 1.6000, 0.0300), (0.0805, 1.5500, 0.0260), (0.0785, 1.5100, 0.0270), (0.0755, 1.4800, 0.0300), (0.0690, 1.4440, 0.0340), (0.0565, 1.4060, 0.0350)],
               [(0.1020, 1.6000, -0.0080), (0.1045, 1.5500, -0.0085), (0.1010, 1.5080, -0.0030), (0.0955, 1.4760, 0.0030), (0.0840, 1.4420, 0.0130), (0.0565, 1.4060, 0.0350)],
               nseg=14, free=0.2, lines=[thin((0.0920, 1.5250), (0.0890, 1.4900), (0.0820, 1.4600), (0.0720, 1.4300))]), "4", 1.600, 1.405)
    hang(panel(atlas, [(-0.0800, 1.6000, 0.0300), (-0.0800, 1.5500, 0.0280), (-0.0765, 1.5080, 0.0320), (-0.0735, 1.4750, 0.0390), (-0.0680, 1.4420, 0.0470), (-0.0548, 1.4060, 0.0560)],
               [(-0.1060, 1.6000, -0.0060), (-0.1085, 1.5500, -0.0060), (-0.1050, 1.5060, 0.0020), (-0.0965, 1.4740, 0.0120), (-0.0830, 1.4430, 0.0270), (-0.0548, 1.4060, 0.0560)],
               nseg=14, free=0.2, lines=[thin((-0.0930, 1.5000), (-0.0880, 1.4750), (-0.0800, 1.4500), (-0.0690, 1.4270))]), "5", 1.600, 1.405)
    # Short inner tips under them, and the thin outer ones that end over the shoulder.
    for sg, c in ((1, "4"), (-1, "5")):
        m = np.array([sg, 1, 1])
        hang(panel(atlas, np.array([(0.0815, 1.5450, 0.0280), (0.0755, 1.5030, 0.0350), (0.0690, 1.4720, 0.0420), (0.0515, 1.4372, 0.0520)]) * m,
                   np.array([(0.0930, 1.5450, 0.0120), (0.0870, 1.5000, 0.0220), (0.0775, 1.4670, 0.0310), (0.0515, 1.4372, 0.0520)]) * m,
                   nseg=8, cols=3, free=0.0, pen=0.0012, tone=0.22), c, 1.600, 1.405)
        x0 = 0.002 if sg < 0 else 0.0
        hang(panel(atlas, np.array([(0.0930 + x0, 1.5600, 0.0060), (0.0995 + x0, 1.5050, 0.0030), (0.1000 + x0, 1.4700, 0.0030), (0.0953 + x0, 1.4372, 0.0040)]) * m,
                   np.array([(0.1000 + x0, 1.5600, -0.0085), (0.1060 + x0, 1.5050, -0.0090), (0.1050 + x0, 1.4680, -0.0050), (0.0953 + x0, 1.4372, 0.0040)]) * m,
                   nseg=8, cols=3, free=0.0, pen=0.0012, tone=0.05), c, 1.600, 1.405)
    return out


def _nape(atlas):
    """The one loose lock at the nape: it leaves the hairline backwards and curls down."""
    return [panel(atlas, [(0.0030, 1.4850, -0.0530), (0.0030, 1.4785, -0.0530), (0.0040, 1.4755, -0.0572), (0.0055, 1.4700, -0.0615), (0.0075, 1.4605, -0.0632)],
                  [(0.0080, 1.4820, -0.0490), (0.0080, 1.4745, -0.0495), (0.0080, 1.4722, -0.0548), (0.0082, 1.4676, -0.0594), (0.0075, 1.4605, -0.0632)],
                  nseg=9, cols=3, free=0.0, pen=0.0011)]


# --- spring chains --------------------------------------------------------------------------------


def add_chain(ctx, prefix, parent, points, up=(0, 0, 1)):
    names = ctx.rig.add_chain(prefix, parent, points, up)
    ctx.posed.update({b.name: ctx.rig.bind_matrix(b.name) for b in ctx.rig.bones[ctx.rig.base_count:]})
    return names


def along_chain(p, names, t, free=None):
    """Smooth weights along a chain; t in 0..1 over its length, `free` = 0 stays on the head."""
    free = np.ones(len(p.v)) if free is None else np.asarray(free, float)
    w = {k: x * free for k, x in chain_weights(names, t).items()}
    w["Head"] = 1 - free
    return p.blend(w)


def chain_weights(names, t):
    m = len(names)
    x = np.clip(np.asarray(t, float), 0, 1) * m - 0.5
    w = {}
    for i, nme in enumerate(names):
        k = np.clip(1 - np.abs(x - i), 0, 1)
        if i == 0:
            k = np.where(x < 0, 1.0, k)
        if i == m - 1:
            k = np.where(x > i, 1.0, k)
        w[nme] = k
    return w
