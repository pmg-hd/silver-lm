"""Soren's hair: ash blond, short, combed back from the forehead, greying at the temples.

Locks are solid tapered clumps that follow the combed volume, like those of Silver; coordinates are
the face space of face.py."""

import numpy as np

import face
from kits import bgeo, bpaint

Part, catmull, curve, grid_tris, lerp = bgeo.Part, bgeo.catmull, bgeo.curve, bgeo.grid_tris, bgeo.lerp
lin, resample, smoothstep, unit = bgeo.lin, bgeo.resample, bgeo.smoothstep, bgeo.unit
hexrgb, png = bpaint.hexrgb, bpaint.png

BLOND, SHADE, GREY, ROOT = lin("#CFC6B2"), lin("#928877"), lin("#BEB9B0"), lin("#87765F")
HC = np.array([0.0, 1.600, 0.002])
RX, RY, RZ = 0.0800, 0.1090, 0.1040
ROUND = 2.12


def volume(lat, phi, off=0.0):
    """Point and normal of the combed volume. The hair flows along circles around the ear to ear
    axis: `lat` (degrees) leans towards his left, `phi` runs from the face (0) over the crown (90)
    to the nape (180 and beyond)."""
    lat, phi = np.broadcast_arrays(np.radians(np.asarray(lat, float)), np.radians(np.asarray(phi, float)))
    return _surface(np.stack([np.sin(lat), np.cos(lat) * np.sin(phi), np.cos(lat) * np.cos(phi)], -1), off)


def around(azimuth, elevation, off=0.0):
    """The same volume by azimuth (0 = face, 90 = his left ear) and elevation."""
    a, e = np.broadcast_arrays(np.radians(np.asarray(azimuth, float)), np.radians(np.asarray(elevation, float)))
    return _surface(np.stack([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)], -1), off)


def _surface(d, off):
    ry = np.where(d[..., 1] > 0, RY, 0.150)
    # The nape narrows below the widest point.
    rz = np.where((d[..., 1] < 0) & (d[..., 2] < 0), RZ * (1 - 0.18 * np.clip(-d[..., 1], 0, 1)), RZ)
    f = lambda q: (np.hypot(q[..., 0] / RX, q[..., 2] / rz) ** ROUND + np.abs(q[..., 1] / ry) ** ROUND)
    p = d / (f(d) ** (1 / ROUND))[..., None]
    h = 1e-4
    n = unit(np.stack([f(p + h * np.eye(3)[k]) - f(p - h * np.eye(3)[k]) for k in range(3)], -1))
    return HC + p + n * np.asarray(off, float)[..., None], n


def ease(p, rounds):
    """Softens a polyline, keeping its ends."""
    p = np.asarray(p, float).copy()
    for _ in range(rounds):
        p[1:-1] = 0.25 * p[:-2] + 0.5 * p[1:-1] + 0.25 * p[2:]
    return p


def path(keys, count, place=volume):
    """Curve through (angle, angle, lift) keys on the volume, evenly spaced, with its normals."""
    k = catmull(np.asarray(keys, float) * [1, 1, 1000], count * 3)
    p, n = place(k[:, 0], k[:, 1], k[:, 2] / 1000)
    p, n = ease(p, 5), ease(n, 5)
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    x = np.linspace(0, d[-1], count)
    at = lambda q: np.column_stack([np.interp(x, d, q[:, i]) for i in range(3)])
    return at(p), unit(at(n))


SECTION = np.array([(-1.0, 0.0), (-0.62, 0.62), (0.0, 1.0), (0.62, 0.62), (1.0, 0.0), (0.0, -0.55)])


def lock(p, soft, width, thick, colour, v0, outline=0.8):
    """Clump with a lens section along `p`; `soft` are the normals of the volume it belongs to, so
    that the shading follows the hairstyle and not every strand."""
    m, k = len(p), len(SECTION)
    s = np.linspace(0, 1, m)
    tan = unit(np.gradient(p, axis=0))
    side = unit(np.cross(soft, tan))
    up = unit(np.cross(tan, side))
    w = np.maximum(width(s), 0) / 2
    t = thick * np.minimum(1, w / w.max() * 1.6)
    g = p[:, None] + side[:, None] * (SECTION[None, :, :1] * w[:, None, None]) + up[:, None] * (SECTION[None, :, 1:] * t[:, None, None])
    ang = np.arctan2(SECTION[:, 1], SECTION[:, 0])
    ref = side[:, None] * np.cos(ang)[None, :, None] + up[:, None] * np.sin(ang)[None, :, None]
    idx = np.arange(m * k).reshape(m, k)
    a, b, c, d = idx[:-1], idx[1:], np.roll(idx, -1, 1)[:-1], np.roll(idx, -1, 1)[1:]
    tri = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([c, b, d], -1).reshape(-1, 3)])
    q = Part(g.reshape(-1, 3), tri, mat="hair_main")
    q.n = unit(ref * 0.42 + soft[:, None] * np.where(SECTION[:, 1] >= 0, 0.75, -0.1)[None, :, None]).reshape(-1, 3)
    f = np.cross(q.v[tri[:, 1]] - q.v[tri[:, 0]], q.v[tri[:, 2]] - q.v[tri[:, 0]])
    flip = (f * ref.reshape(-1, 3)[tri].mean(1)).sum(1) < 0
    tri[flip] = tri[flip][:, ::-1]
    q.tri = tri[np.linalg.norm(f, axis=1) > 1e-12]
    length = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    u = 0.5 + SECTION[None, :, 0] * w[:, None] * 9 + v0
    q.uv = np.stack([u, np.broadcast_to((length * 1.6 + v0 * 3)[:, None], u.shape)], -1).reshape(-1, 2)
    # Roots and undersides are darker: overlapping clumps separate even in flat light.
    col = lerp(colour, ROOT, (0.35 * smoothstep(0.22, 0.05, s))[:, None])
    under = np.where(SECTION[:, 1] < 0, 0.8, 0.0) + np.where(np.abs(SECTION[:, 0]) > 0.99, 0.35, 0.0)
    q.rgb = lerp(col[:, None], col[:, None] * SHADE / BLOND, under[None, :, None]).reshape(-1, 3)
    q.outline = np.repeat(outline * np.clip(w / 0.0055, 0, 1) ** 0.7, k)
    return q


def hairline(azimuth):
    """Elevation (degrees above HC) where the hair begins: a high forehead with receding temples."""
    return curve([0, 10, 26, 40, 54, 66, 78, 92, 104, 118, 140, 180], [21, 23, 30, 31, 24, 8, -12, -14, -14, -32, -46, -50])(np.abs(azimuth))


def _cap():
    """Closed scalp below the locks, so no skin shows between them."""
    nu, nv = 44, 9
    az = np.linspace(-180, 180, nu, endpoint=False)[:, None]
    k = np.linspace(0, 1, nv)[None]
    e0 = hairline(az)
    e = np.radians(e0 + (89.5 - e0) * k)
    a = np.radians(np.broadcast_to(az, e.shape))
    p, n = around(np.degrees(a), np.degrees(e), -0.0035)
    # The border dives under the skin.
    p = p - n * (0.0170 * smoothstep(0.16, 0.0, k))[..., None]
    q = Part(p.reshape(-1, 3), grid_tris(nu, nv, False, True), np.stack(np.broadcast_arrays(az / 60, k * 0.5), -1).reshape(-1, 2), mat="hair_main", outline=0.0)
    f = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
    if (f * n.reshape(-1, 3)[q.tri[:, 0]]).sum() < 0:
        q.tri = q.tri[:, ::-1]
    q.n = n.reshape(-1, 3)
    q.rgb = np.broadcast_to(lerp(BLOND, SHADE, 0.55), q.v.shape).copy()
    return q


def _locks():
    rng = np.random.default_rng(41)
    full = curve([0, 0.10, 0.42, 0.80, 1.0], [0.10, 0.70, 1.0, 0.72, 0.0])
    out = []

    def add(keys, width, thick, count=13, grey=0.0, place=volume, outline=0.75):
        p, m = path(keys, count, place)
        w = width * rng.uniform(0.9, 1.1)
        c = lerp(lerp(BLOND, GREY, grey), SHADE, rng.uniform(0, 0.14))
        out.append(lock(p, m, lambda s: w * full(s), thick, c, rng.random(), outline))

    def comb(lat, start, end, width, lift, layer, tip=0.006, sweep=0.80):
        """From the hairline over the crown. `lift` is the height of the wave above the brow, which
        dies out towards the temples; everything leans a little towards his right."""
        j = rng.uniform(-1, 1, 3)
        lift = lift * (1 - 0.65 * (abs(lat) / 50) ** 2)
        t = np.array([0.0, 0.10, 0.28, 0.55, 0.82, 1.0])
        rise = np.array([-0.017, 0.30 * lift, lift, 0.55 * lift, 0.25 * lift + 0.001, tip]) + 0.0015 * layer
        lean = lerp(lat, lat * sweep - 7, smoothstep(0, 1, t)) + np.array([0, 0.3, 1.0, 1.2, 0.6, 0]) * 2.2 * j[0]
        phi = start + 2.5 * j[2] + (end + 6 * j[1] - start) * t
        add(np.column_stack([lean, phi, rise]), width, 0.0062 + 0.0010 * layer, 13 if end - start > 90 else 9)

    line = lambda lat: float(hairline(1.15 * lat))
    # Top: staggered rows, the front one lifted into a low wave.
    for lat in (-47, -37, -27, -17, -7, 3, 13, 23, 33, 43):
        comb(lat, line(lat) - 3.5, 168, 0.032, 0.0130, 0)
    for lat in (-42, -31, -20.5, -10, 0.5, 11, 21, 31, 40):
        comb(lat, line(lat) - 1, 194, 0.029, 0.0155, 1)
    for lat in (-32, -18, -4, 9, 24):
        comb(lat, line(lat) + 16, 140, 0.025, 0.0150, 2, 0.011)
    # Sides: combed back over the ears.
    for s in (-1, 1):
        for a0, e0, e1, e2, w, grey in ((38, 36, 46, 16, 0.036, 0.0), (43, 33, 35, 6, 0.036, 0.0), (47, 30, 24, -3, 0.034, 0.0), (52, 25, 13, -13, 0.034, 0.15), (58, 18, 2, -24, 0.032, 0.35), (64, 10, -9, -33, 0.028, 0.55), (69, 1, -17, -40, 0.020, 0.6)):
            add([(s * a0, e0, -0.014), (s * (a0 + 12), lerp(e0, e1, 0.45), 0.0025), (s * 96, e1, 0.004), (s * 134, lerp(e1, e2, 0.55), 0.003), (s * 166, e2, 0.004)], w, 0.0058, 13, grey, around)
        for a0, e0, a1, e1, w in ((104, -16, 150, -46, 0.026), (112, -26, 146, -52, 0.022)):
            add([(s * a0, e0, 0.0), (s * lerp(a0, a1, 0.5), lerp(e0, e1, 0.45), 0.003), (s * a1, e1, 0.002)], w, 0.0052, 8, 0.3, around)
        # Sideburn.
        add([(s * 70, 2, -0.001), (s * 76, -16, 0.001), (s * 78, -37, 0.0)], 0.014, 0.0030, 7, 0.6, around)
    # Back of the head and nape.
    for lat in (-52, -39, -26, -13, 0, 13, 26, 39, 52):
        comb(lat, 128, 208, 0.036, 0.004, 0, 0.006)
    for lat in (-50, -38, -25, -12, 1, 14, 27, 40, 51):
        comb(lat, 170, 230, 0.032, 0.003, 0, 0.004, 0.72)
    # Strands that escaped the comb and fall over the brow.
    for keys, w in (([(-9, 48, 0.012), (-12, 30, 0.020), (-16, 14, 0.020), (-19, 0, 0.011), (-18, -11, 0.004)], 0.0105),
                    ([(-5, 46, 0.012), (-6, 29, 0.017), (-9, 15, 0.016), (-13, 5, 0.008)], 0.0080),
                    ([(12, 48, 0.012), (15, 31, 0.017), (21, 18, 0.015), (27, 9, 0.007)], 0.0070)):
        add(keys, w, 0.0032, 11, 0.0, volume, 0.7)
    return out


def _paint(n=512):
    """Fine strands, tileable across u."""
    rng = np.random.default_rng(3)
    u = np.arange(n) / n
    line = sum(np.sin(2 * np.pi * (f * u + rng.random())) * rng.uniform(0.4, 1.0) / f ** 0.35 for f in (4, 7, 11, 17, 29))
    line = (line - line.min()) / (line.max() - line.min())
    v = np.arange(n)[:, None] / n
    img = np.interp((u + 0.010 * np.sin(2 * np.pi * v) + 0.006 * np.sin(4 * np.pi * v + 1)) % 1.0, u, line, period=1)
    base = np.zeros((n, n, 3), np.float32) + hexrgb("#F4F2EE")
    base = base + (hexrgb("#C9B79C") - base) * (0.50 * smoothstep(0.62, 0.98, img))[..., None]
    return base + (255.0 - base) * (0.8 * smoothstep(0.35, 0.05, img))[..., None]


def build(figure):
    parts = [face.to_figure(p, figure).rigid("Head") for p in [_cap()] + _locks()]
    return parts, {"soren_hair": png(_paint())}, {"hair_main": {"baseColorTexture": "soren_hair", "metallicFactor": 0.0, "roughnessFactor": 0.45}}
