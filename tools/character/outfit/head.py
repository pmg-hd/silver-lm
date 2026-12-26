"""Anime head: an implicit face surface meshed around eye and mouth contours, painted features,
separate eyes, lashes and brows, ears, neck and the facial morph targets."""

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from kit.geo import Part, catmull, curve, grid_tris, lerp, lin, place, resample, smoothstep, sweep, tube_profile, unit
from kit.ornament import diamond_mount
from kit.paint import Canvas, blur, hexrgb, png

SKIN_HEX = "#FFE7DB"
CENTER = np.array([0.0, 1.560, 0.0])
FACE_W, FACE_Y0 = 0.176, 1.440  # planar uv window of the face texture (metres)
# The face is written in its own frame and moved to this place on the body at the end.
FRAME = np.array([0.0, -0.0190, 0.0090])

# --- profile measured on the sheets (y, value) -------------------------------------------------
_front = curve([1.440, 1.4565, 1.462, 1.470, 1.478, 1.490, 1.505, 1.520, 1.540, 1.560, 1.580, 1.600, 1.624, 1.648, 1.672, 1.696, 1.713, 1.721],
               [0.058, 0.0780, 0.0845, 0.0875, 0.0905, 0.0950, 0.0985, 0.0985, 0.0985, 0.0988, 0.0988, 0.0975, 0.0930, 0.0840, 0.0690, 0.0465, 0.0200, 0.0010])
# Traced from the front view: full cheeks, then a wide V with a small rounded tip.
_width = curve([1.440, 1.4555, 1.4575, 1.4610, 1.4650, 1.4725, 1.4810, 1.4870, 1.4940, 1.5050, 1.5210, 1.5350, 1.5550, 1.580, 1.600, 1.636, 1.665, 1.695, 1.713, 1.721],
               [0.0040, 0.0080, 0.0118, 0.0168, 0.0230, 0.0348, 0.0472, 0.0540, 0.0603, 0.0668, 0.0722, 0.0746, 0.0760, 0.0770, 0.0768, 0.0730, 0.0640, 0.0440, 0.0200, 0.0010])
_back = curve([1.440, 1.500, 1.550, 1.600, 1.648, 1.683, 1.707, 1.721], [0.050, 0.060, 0.085, 0.098, 0.090, 0.068, 0.035, 0.001])
_zc = curve([1.440, 1.470, 1.495, 1.530, 1.60], [0.052, 0.040, 0.022, 0.012, 0.008])
_pf = curve([1.440, 1.475, 1.500, 1.540, 1.580, 1.640], [2.60, 2.55, 2.40, 2.35, 2.35, 2.10])


def _bumps(x, y, detail):
    """Forward displacement of the facial features."""
    ax = np.abs(x)
    g = lambda u, s: np.exp(-0.5 * (u / s) ** 2)
    nose_v = np.where(y > 1.5235, np.clip(1 - (y - 1.5235) / 0.030, 0, 1) ** 1.5, np.clip(1 - (1.5235 - y) / 0.0150, 0, 1) ** 0.9)
    nose_w = 0.0040 + 0.0035 * smoothstep(1.545, 1.520, y)
    b = 0.0180 * nose_v * np.exp(-((ax / nose_w) ** 1.6) * 0.5) * (0.30 + 0.70 * detail)
    b = b + detail * (0.0016 * g(y - 1.4990, 0.0024) * g(x, 0.0085) - 0.0008 * g(y - 1.4945, 0.0020) * g(x, 0.012)
                      + 0.0014 * g(y - 1.4900, 0.0032) * g(x, 0.0085) - 0.0012 * g(y - 1.4825, 0.0035) * g(x, 0.010))
    b = b + 0.0020 * g(y - 1.470, 0.008) * g(x, 0.012)
    b = b - detail * 0.0036 * g(ax - 0.044, 0.016) * g(y - 1.557, 0.011)
    b = b + 0.0022 * g(ax - 0.040, 0.017) * g(y - 1.520, 0.014)
    return b


def field(p, detail=1.0):
    """Implicit head: negative inside."""
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    yy = np.clip(y, 1.441, 1.7205)
    zc = _zc(yy)
    f = np.where(z > zc, _front(yy) - zc, _back(yy) + zc)
    w = _width(yy)
    zz = z - np.where(z > 0.02, _bumps(x, y, detail), 0.0)
    q = np.where(z > zc, _pf(yy), 2.2)
    s = ((np.abs(x) / w) ** q + (np.abs(zz - zc) / np.maximum(f, 1e-4)) ** q) ** (1 / q)
    side = (s - 1) * 0.06
    # Underside of the jaw, rising from the chin to the ears.
    jaw = 1.4555 + 0.33 * np.clip(0.078 - z, 0, 0.2) + 1.2 * x ** 2
    k = lerp(0.0070, 0.018, smoothstep(0.04, -0.02, z))
    h = np.clip(0.5 + 0.5 * (side - (jaw - y)) / k, 0, 1)
    return lerp(jaw - y, side, h) + k * h * (1 - h)


def cast(origin, d, detail=1.0, far=0.17):
    """Distance along rays that start inside (bisection, vectorised)."""
    lo = np.zeros(d.shape[:-1])
    hi = np.full(d.shape[:-1], far)
    for _ in range(34):
        m = (lo + hi) / 2
        inside = field(origin + d * m[..., None], detail) < 0
        lo, hi = np.where(inside, m, lo), np.where(inside, hi, m)
    return (lo + hi) / 2


def face_point(x, y, detail=1.0):
    """Surface point seen from the front at (x, y)."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    o = np.stack([x, y, np.full(x.shape, 0.012)], -1)
    d = np.zeros_like(o)
    d[..., 2] = 1
    return o + d * cast(o, d, detail)[..., None]


def temple(x, y, detail=1.0):
    """Like `face_point`, but past the edge of the face it continues backwards over the temple
    instead of falling to the middle of the head."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    edge = 0.94 * _width(np.clip(y, 1.441, 1.7205))
    inner = np.clip(x, -edge, edge)
    p = face_point(inner, y, detail)
    p[..., 2] -= 1.1 * np.abs(x - inner)
    p[..., 0] = x
    return p


def normal(p, detail=1.0, h=0.0012):
    g = np.stack([field(p + h * np.eye(3)[k], detail) - field(p - h * np.eye(3)[k], detail) for k in range(3)], -1)
    return unit(g)


def shading_normal(p):
    """Cel shading wants a calmer surface than the silhouette: most detail is removed."""
    return unit(0.30 * normal(p, 1.0, 0.0015) + 0.70 * normal(p, 0.0, 0.006))


def to_angles(p):
    d = p - CENTER
    return np.stack([np.arctan2(d[..., 0], d[..., 2]), np.arctan2(d[..., 1], np.hypot(d[..., 0], d[..., 2]))], -1)


def from_angles(a):
    c = np.cos(a[..., 1])
    return np.stack([np.sin(a[..., 0]) * c, np.sin(a[..., 1]), np.cos(a[..., 0]) * c], -1)


# --- facial landmarks, her left side (x > 0) ---------------------------------------------------
EYE_UP = np.array([(0.0235, 1.5572), (0.0270, 1.5614), (0.0330, 1.5660), (0.0415, 1.5700), (0.0510, 1.5714), (0.0600, 1.5698), (0.0665, 1.5655), (0.0695, 1.5600)])
EYE_LO = np.array([(0.0235, 1.5572), (0.0268, 1.5500), (0.0338, 1.5447), (0.0435, 1.5424), (0.0535, 1.5430), (0.0625, 1.5482), (0.0678, 1.5545), (0.0695, 1.5600)])
IRIS = (0.0465, 1.5575, 0.0137, 0.0158)
MOUTH_HALF = 0.0180


def mouth_line(x):
    """Closed mouth: relaxed bow with raised corners."""
    a = np.abs(x) / MOUTH_HALF
    return 1.4940 + 0.0040 * np.clip(a, 0, 1.3) ** 2.0 - 0.0003 * np.exp(-(x / 0.003) ** 2)


def lid(x, upper, dense=[None, None]):
    k = 0 if upper else 1
    if dense[k] is None:
        dense[k] = catmull(EYE_UP if upper else EYE_LO, 200)
    d = dense[k]
    return np.interp(np.abs(x), d[:, 0], d[:, 1])


def warp(name, x, y, lower_lip):
    """Displacement (dx, dy) of a facial expression in the frontal plane."""
    ax, sx = np.abs(x), np.sign(x)
    dx, dy = np.zeros_like(x), np.zeros_like(y)

    def lids(close, raise_low=0.0):
        """Closes the eye by `close`; the lids meet slightly above the lower contour."""
        inside = smoothstep(0.0150, 0.0225, ax) * smoothstep(0.0780, 0.0690, ax)
        up, lo = lid(ax, True), lid(ax, False)
        meet = lo + (up - lo) * 0.10
        above = np.where(y >= (up + lo) / 2, np.clip(1 - (y - up) / 0.017, 0, 1), 0)
        # Strictly the upper half: a lower lid vertex that jumps down leaves a hole in the corner.
        above = np.where((y > (up + lo) / 2) & (y < up), 1.0, above)
        above = above * above * (3 - 2 * above)
        # Points between the lids belong to lash geometry and move with the lid they are closer to.
        d_up = (meet - up) * close
        d_lo = (meet - lo) * np.maximum(close, 0) + (up - lo) * raise_low
        below = np.where(y < (up + lo) / 2, np.clip(1 - (lo - y) / 0.012, 0, 1), 0)
        return inside * (above * d_up + below * d_lo)

    def brow(dy_in, dy_out, dx_=0.0):
        k = smoothstep(1.5660, 1.5760, y) * smoothstep(1.616, 1.598, y) * smoothstep(0.004, 0.013, ax) * smoothstep(0.084, 0.070, ax)
        t = np.clip((ax - 0.022) / 0.046, 0, 1)
        return k * (dy_in + (dy_out - dy_in) * t), k * dx_ * sx

    def corners(up, out, r=0.012):
        k = np.exp(-0.5 * (((ax - MOUTH_HALF) / r) ** 2 + ((y - 1.4965) / 0.009) ** 2))
        return k * up, k * out * sx

    def open_mouth(drop, lift=0.0):
        w = np.clip(1 - (ax / (MOUTH_HALF * 1.02)) ** 2, 0, 1) ** 0.6
        near = np.exp(-np.maximum(0, 1.4925 - y) / 0.026)
        jaw = 0.55 * np.exp(-0.5 * (ax / 0.030) ** 2) * smoothstep(1.4945, 1.480, y)
        lowd = -drop * np.maximum(w * near, jaw * 0.9)
        upd = lift * w * np.exp(-np.maximum(0, y - 1.497) / 0.007)
        return np.where(lower_lip, lowd, upd)

    if name == "blink":
        dy = lids(1.0)
    elif name == "smile":
        a, b = corners(0.0034, 0.0030)
        dy = a + lids(0.10, 0.14) + 0.0016 * np.exp(-0.5 * (((ax - 0.042) / 0.014) ** 2 + ((y - 1.522) / 0.009) ** 2))
        dx = b
    elif name == "focus":
        a, b = brow(-0.0055, -0.0005, -0.0018)
        dy = a + lids(0.20, 0.07)
        dx = b
        c, d = corners(-0.0010, -0.0010)
        dy, dx = dy + c, dx + d
    elif name == "pain":
        a, b = brow(0.0030, -0.0050, -0.0030)
        dy = a + lids(0.52, 0.10) + open_mouth(0.0052, 0.0008)
        c, d = corners(-0.0020, 0.0035)
        dy, dx = dy + c, b + d
    elif name == "mouth_open":
        dy = open_mouth(0.0125, 0.0012)
        c, d = corners(-0.0004, -0.0018)
        dy, dx = dy + c, d
    return dx, dy


MORPH_NAMES = ("blink", "smile", "focus", "pain", "mouth_open")


def add_morphs(part, lower=None):
    """Moves points in the frontal plane and slides them along the face surface."""
    v = part.v
    lower = np.zeros(len(v), bool) if lower is None else lower
    # Below this height the frontal projection grazes the underside of the chin.
    floor = 1.4640
    y0 = np.clip(v[:, 1], floor, 1.66)
    base = temple(v[:, 0], y0)
    # The jaw drops as one piece; only skin above the chin slides along the surface.
    slide = smoothstep(1.4720, 1.4880, v[:, 1])
    # The lips are too finely modelled to slide over each other without creasing.
    slide = slide * (1 - 0.85 * np.exp(-(((v[:, 1] - 1.4980) / 0.0055) ** 2 + (v[:, 0] / 0.020) ** 2)))
    for m in MORPH_NAMES:
        dx, dy = warp(m, v[:, 0], v[:, 1], lower)
        q = temple(v[:, 0] + dx, np.clip(y0 + dy, floor, 1.66))
        d = np.column_stack([dx, dy, (q[:, 2] - base[:, 2]) * slide])
        d[(np.abs(dx) + np.abs(dy)) < 1e-6] = 0
        part.morphs[m] = d
    return part


# ---------------------------------------------------------------------------------------------------


def build(ctx):
    for p in _face() + [_face_front(q) for q in _eyes() + _lines() + _mouth_inside()] + _ears(ctx) + _neck():
        if not p.w:
            p.rigid("Head")
            p.v = p.v + FRAME
        ctx.model.add(p)
    ctx.extra_materials = getattr(ctx, "extra_materials", [])
    ctx.extra_materials.append(("head", _textures(), {
        "face_skin": {"pbrMetallicRoughness": {"baseColorTexture": "face_base", "metallicFactor": 0.0, "roughnessFactor": 0.6}},
        "face_eye": {"pbrMetallicRoughness": {"baseColorTexture": "eye_base", "metallicFactor": 0.0, "roughnessFactor": 0.35}},
        "face_line": {"pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "metallicFactor": 0.0, "roughnessFactor": 0.9}},
    }))


def _face_front(p):
    """Makes the triangles agree with the authored normals."""
    f = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
    flip = (f * p.n[p.tri[:, 0]]).sum(1) < 0
    p.tri = np.where(flip[:, None], p.tri[:, ::-1], p.tri)
    return p


def _uv(x, y):
    return np.column_stack([np.clip(x / FACE_W + 0.5, 0.002, 0.998), np.clip(1 - (y - FACE_Y0) / FACE_W, 0.002, 0.998)])


def _eye_loop(n=26):
    up, lo = catmull(EYE_UP, n), catmull(EYE_LO, n)
    return np.vstack([up, lo[-2:0:-1]])


def _mouth_loop(n=17):
    x = np.linspace(-MOUTH_HALF, MOUTH_HALF, n)
    y = mouth_line(x)
    up = np.column_stack([x, y + 0.00004])
    lo = np.column_stack([x, y - 0.00004])
    return np.vstack([up, lo[-2:0:-1]])


def _inside(poly, q):
    x, y = q[:, 0], q[:, 1]
    r = np.zeros(len(q), bool)
    a, b = poly, np.roll(poly, -1, 0)
    for (x0, y0), (x1, y1) in zip(a, b):
        c = (y0 > y) != (y1 > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            r ^= c & (x < (x1 - x0) * (y - y0) / (y1 - y0) + x0)
    return r


def _spacing(p):
    """Target edge length: fine around the eyes, nose and mouth."""
    x, y = np.abs(p[:, 0]), p[:, 1]
    front = p[:, 2] > 0.03
    d = np.minimum.reduce([
        np.hypot((x - 0.045) / 1.5, y - 1.555) - 0.018,
        np.hypot(x / 1.6, y - 1.495) - 0.011,
        np.hypot(x, (y - 1.522) / 1.4) - 0.007,
    ])
    return np.where(front, np.clip(0.0026 + 0.16 * np.maximum(d, 0), 0.0026, 0.0095), 0.0095)


def _jaw_crest():
    """Rows of points along the rounded edge of the jaw, where the lattice alone would leave the
    outline of the chin faceted."""
    az, el = np.meshgrid(np.linspace(-1.3, 1.3, 65), np.linspace(-1.22, -0.55, 150), indexing="ij")
    ray = from_angles(np.stack([az, el], -1))
    p = CENTER + ray * cast(CENTER, ray)[..., None]
    down = np.arcsin(np.clip(-normal(p, 0.0)[..., 1], -1, 1))
    rows = [p[np.arange(len(p)), np.argmin(np.abs(down - tilt), axis=1)] for tilt in (0.75, 0.40, 1.10)]
    return np.vstack(rows)


def _face():
    eye = _eye_loop()
    loops = [eye, (eye * [-1, 1])[::-1], _mouth_loop()]
    n_mouth_up = 17
    pts, edges, ring_pts = [], [], []
    for lp in loops:
        s = sum(len(q) for q in pts)
        pts.append(lp)
        edges += [(s + i, s + (i + 1) % len(lp)) for i in range(len(lp))]
        area = 0.5 * np.sum(lp[:, 0] * np.roll(lp[:, 1], -1) - np.roll(lp[:, 0], -1) * lp[:, 1])
        t = unit(np.roll(lp, -1, 0) - np.roll(lp, 1, 0))
        out = np.column_stack([t[:, 1], -t[:, 0]]) * np.sign(area)
        for d in (0.0016, 0.0036, 0.0062):
            q = resample(np.vstack([lp + out * d, (lp + out * d)[:1]]), max(12, int(len(lp) * (1 - d * 40))), True)
            ring_pts.append(q)
    fixed = np.vstack(pts)
    p3 = [face_point(fixed[:, 0], fixed[:, 1])]
    free = [face_point(q[:, 0], q[:, 1]) for q in ring_pts]

    crest = len(free)
    free.append(_jaw_crest())
    # Free points on a hexagonal lattice in angle space, coarse to fine.
    lim_t, lo_f, hi_f = 2.30, -1.24, 0.80
    for step in (0.10, 0.05, 0.026):
        a, b = np.meshgrid(np.arange(-lim_t + step, lim_t - step / 2, step), np.arange(lo_f + step, hi_f - step / 2, step * 0.87))
        a = a + (np.arange(a.shape[0]) % 2)[:, None] * step * 0.5
        d = np.stack([a, b], -1).reshape(-1, 2)
        d = d[np.abs(d[:, 0]) < lim_t - step * 0.4]
        ray = from_angles(d)
        free.append(CENTER + ray * cast(CENTER, ray)[:, None])
    # Symmetric border of the patch.
    bt = np.linspace(-lim_t, lim_t, 45)
    bf = np.linspace(lo_f, hi_f, 25)
    border = np.vstack([np.column_stack([bt, np.full(45, lo_f)]), np.column_stack([np.full(23, lim_t), bf[1:-1]]),
                        np.column_stack([bt[::-1], np.full(45, hi_f)]), np.column_stack([np.full(23, -lim_t), bf[1:-1][::-1]])])
    ray = from_angles(border)
    p3.append(CENTER + ray * cast(CENTER, ray)[:, None])
    s = len(fixed)
    edges += [(s + i, s + (i + 1) % len(border)) for i in range(len(border))]
    acc = np.vstack(p3)
    polys = [lp for lp in loops[:2]]
    from scipy.spatial import cKDTree
    for k, group in enumerate(free):
        h = np.full(len(group), 0.0042) if k == crest else _spacing(group)
        keep = np.ones(len(group), bool)
        front = group[:, 2] > 0.02
        for lp in polys:
            keep &= ~(front & _inside(lp, group[:, :2]))
        d, _ = cKDTree(acc).query(group)
        keep &= d > 0.62 * h
        cand = np.flatnonzero(keep)
        chosen = []
        # Greedy thinning inside the group.
        for i in cand:
            if chosen and np.min(np.linalg.norm(group[chosen] - group[i], axis=1)) < 0.80 * h[i]:
                continue
            chosen.append(i)
        acc = np.vstack([acc, group[chosen]])
    ang = to_angles(acc)
    ang[len(fixed):len(fixed) + len(border)] = border
    res = delaunay_2d_cdt([Vector(q) for q in ang.tolist()], edges, [], 0, 1e-7)
    verts = np.array([tuple(q) for q in res[0]])
    tri = np.array(res[2])
    # Map every output vertex to an input point (duplicates merge).
    src = np.array([o[0] for o in res[3]])
    v = acc[src]
    del verts
    c = v[tri].mean(1)
    drop = np.zeros(len(tri), bool)
    for lp in loops[:2]:
        drop |= (c[:, 2] > 0.02) & _inside(lp, c[:, :2])
    m0 = len(loops[0]) * 2
    is_mouth = (src >= m0) & (src < m0 + len(loops[2]))
    drop |= is_mouth[tri].all(1)
    # Covered by the hair.
    az = np.degrees(np.arctan2(np.abs(c[:, 0]), c[:, 2] - 0.004))
    drop |= (c[:, 1] > np.interp(az, [0, 60, 80, 100, 120, 140], [1.68, 1.655, 1.605, 1.585, 1.545, 1.525]))
    tri = tri[~drop]
    f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    flip = (f * (v[tri].mean(1) - CENTER)).sum(1) < 0
    tri[flip] = tri[flip][:, ::-1]
    p = Part(v, tri, _uv(v[:, 0], v[:, 1]), mat="face_skin")
    p.n = shading_normal(v)
    lower = v[:, 1] < mouth_line(v[:, 0])
    k = src - m0
    lower = np.where(is_mouth, k >= n_mouth_up, lower)
    # The closed lips meet exactly.
    p.v[is_mouth, 1] = mouth_line(p.v[is_mouth, 0])
    # Thinner outline on the front so the face stays delicate.
    p.outline = np.where(v[:, 2] > 0.06, 0.55, 0.8)
    # None on the lips: opening the mouth would turn it into stray marks.
    p.outline[(np.abs(v[:, 0]) < 0.022) & (np.abs(v[:, 1] - 1.4955) < 0.0085)] = 0.0
    # Nor around the eyes, where closed lids fold the skin.
    p.outline[(np.abs(v[:, 0]) < 0.071) & (np.abs(v[:, 1] - 1.571) < 0.038) & (v[:, 2] > 0.02)] = 0.0
    parts = [add_morphs(p, lower)]

    # Lid rims: short walls from the eye contour back to the eyeball.
    for lp in loops[:2]:
        a = face_point(lp[:, 0], lp[:, 1])
        c2 = lp.mean(0)
        o = lp + unit(lp - c2) * 0.0012
        b = np.column_stack([o, a[:, 2] - 0.0075])
        g = np.stack([a, b], 1)
        area = 0.5 * np.sum(lp[:, 0] * np.roll(lp[:, 1], -1) - np.roll(lp[:, 0], -1) * lp[:, 1])
        q = Part(g.reshape(-1, 3), grid_tris(len(lp), 2, area < 0, True), np.full((len(lp) * 2, 2), 0.01), lin("#E2B4AC"), mat="face_skin", outline=0.0)
        q.n = np.repeat(shading_normal(a), 2, 0)
        parts.append(_follow(q, np.repeat(a, 2, 0)))
    return parts


def _follow(part, anchors, lower=None):
    """Gives `part` the morph displacement of the surface points it hangs from."""
    ref = Part(anchors, np.zeros((0, 3), int))
    add_morphs(ref, lower)
    part.morphs = ref.morphs
    return part


EYE_WIN = (0.0185, 1.5375, 0.0540, 0.0375)  # x, y, width, height of the painted eye


def _eyes():
    out = []
    nx, ny = 13, 9
    for side, u0 in ((1, 0.5), (-1, 0.0)):
        x = np.linspace(EYE_WIN[0], EYE_WIN[0] + EYE_WIN[2], nx)
        y = np.linspace(EYE_WIN[1], EYE_WIN[1] + EYE_WIN[3], ny)
        X, Y = np.meshgrid(x, y, indexing="ij")
        # The eyeball never reaches past the edge of the face.
        p = face_point(np.minimum(X, 0.985 * _width(Y)), Y, 0.0)
        # Shallow bowl: deepest at the iris.
        e = np.clip(1 - ((X - IRIS[0]) / 0.032) ** 2 - ((Y - IRIS[1]) / 0.024) ** 2, 0, 1)
        p[..., 2] -= 0.0048 + 0.0014 * e
        n = normal(p, 0.0, 0.006)
        p[..., 0] *= side
        n[..., 0] *= side
        u = (X - EYE_WIN[0]) / EYE_WIN[2]
        u = u if side > 0 else 1 - u
        uv = np.stack([u0 + 0.5 * u, 1 - (Y - EYE_WIN[1]) / EYE_WIN[3]], -1)
        q = Part(p.reshape(-1, 3), grid_tris(nx, ny, side < 0), uv.reshape(-1, 2), mat="face_eye", outline=0.0)
        q.n = n.reshape(-1, 3)
        out.append(q)
    return out


def _strip(low, high, lift_low, lift_high, color, anchors=None):
    """Flat ribbon between two frontal curves, floating just above the face.

    Both edges follow the expressions of `anchors` when given, so the ribbon moves without
    stretching; otherwise every edge follows the skin right below it."""
    a, b = temple(low[:, 0], low[:, 1]), temple(high[:, 0], high[:, 1])
    na, nb = shading_normal(a), shading_normal(b)
    g = np.stack([a + na * lift_low, b + nb * np.asarray(lift_high)[..., None] if np.ndim(lift_high) else b + nb * lift_high], 1)
    m = len(low)
    d = high.mean(0) - low.mean(0)
    t = low[-1] - low[0]
    flip = t[0] * d[1] - t[1] * d[0] < 0
    q = Part(g.reshape(-1, 3), grid_tris(m, 2, flip), None, color, mat="face_line", outline=0.0)
    q.n = np.stack([na, nb], 1).reshape(-1, 3)
    anc = np.stack([low, high] if anchors is None else [anchors, anchors], 1).reshape(-1, 2)
    return _follow(q, np.column_stack([anc, np.zeros(len(anc))]))


def _lines():
    out = []
    lash, lash_low, brow = lin("#1F1724"), lin("#4A3440"), lin("#514C63")
    up = catmull(EYE_UP, 25)
    # Upper lash: its lower edge is the lid, its upper edge the traced contour, heavy at the outside.
    low = up
    s = np.linspace(0, 1, len(low))
    tip = (0.0815, 1.5665)
    high = catmull([(0.0228, 1.5578), (0.0268, 1.5640), (0.0335, 1.5706), (0.0403, 1.5742), (0.0470, 1.5762), (0.0540, 1.5777), (0.0605, 1.5770),
                    (0.0672, 1.5742), (0.0740, 1.5692), tip], 25)
    low_in = low - [0, 0.0010] * np.clip(np.sin(np.pi * s), 0, 1)[:, None]
    # The outer corner: a wedge from the tip of the wing down to the lower lid.
    wedge_in = catmull([(0.0695, 1.5600), (0.0684, 1.5570), (0.0672, 1.5540)], 7)
    wedge_out = catmull([tip, (0.0765, 1.5615), (0.0725, 1.5572), (0.0676, 1.5534)], 7)
    # Lower lash: a thin line that leaves the wedge and fades before the iris.
    k = catmull([(0.0676, 1.5540), (0.0640, 1.5490), (0.0595, 1.5452), (0.0555, 1.5428)], 9)
    sk = np.linspace(0, 1, len(k))
    tl = unit(np.gradient(k, axis=0))
    nl = np.column_stack([-tl[:, 1], tl[:, 0]])
    low2 = k + nl * (0.0013 * (1 - sk) ** 0.6)[:, None]
    # Confident brows that dive towards the nose.
    b = catmull([(0.0120, 1.5762), (0.0200, 1.5822), (0.0300, 1.5872), (0.0420, 1.5908), (0.0550, 1.5932), (0.0660, 1.5936), (0.0750, 1.5905)], 17)
    sb = np.linspace(0, 1, 17)
    tb = unit(np.gradient(b, axis=0))
    nb = np.column_stack([-tb[:, 1], tb[:, 0]])
    wb = curve([0, 0.06, 0.3, 0.7, 1], [0.0005, 0.0010, 0.0010, 0.0007, 0.0])(sb)[:, None]
    for side in (1, -1):
        m = np.array([side, 1.0])
        # The outer corner warms up, as in the colour illustration.
        warm = lerp(lash, lin("#33192B"), smoothstep(0.70, 1.0, s)[:, None])
        out.append(_strip(low_in * m, high * m, 0.0006, 0.0020, np.repeat(warm, 2, 0), low * m))
        corner = np.broadcast_to(low[-1] * m, wedge_in.shape)
        out.append(_strip(wedge_in * m, wedge_out * m, 0.0006, 0.0020, lin("#33192B"), corner))
        out.append(_strip(low2 * m, k * m, 0.0008, 0.0008, lash_low))
        out.append(_strip((b - nb * wb) * m, (b + nb * wb) * m, 0.0010, 0.0012, brow))
    return out


def _mouth_inside():
    x = np.linspace(-1, 1, 9)
    y = np.linspace(0, 1, 6)
    X, Y = np.meshgrid(x, y, indexing="ij")
    px = X * MOUTH_HALF * (1.02 - 0.35 * (1 - Y))
    py = lerp(1.4775, 1.4985, Y)
    p = face_point(px, py, 0.0)
    p[..., 2] -= 0.0055 + 0.004 * (1 - X ** 2)
    c = np.where((Y < 0.45)[..., None], lin("#C4666B"), lin("#5E2230"))
    a = Part(p.reshape(-1, 3), grid_tris(9, 6), None, c.reshape(-1, 3), mat="face_line", outline=0.0)
    a.n = normal(p, 0.0, 0.006).reshape(-1, 3)
    # Hint of the upper teeth.
    ty = np.stack([np.full(9, 1.4925), mouth_line(x * 0.0125) + 0.0010], 1)
    tx = np.stack([x * 0.0125] * 2, 1)
    q = face_point(tx, ty, 0.0)
    q[..., 2] -= 0.0030
    b = Part(q.reshape(-1, 3), grid_tris(9, 2), None, lin("#FBF6F6"), mat="face_line", outline=0.0)
    b.n = normal(q, 0.0, 0.006).reshape(-1, 3)
    out = []
    for r in (a, b):
        r.morphs = {m: np.zeros((len(r.v), 3)) for m in MORPH_NAMES}
        out.append(r)
    return out


def _ears(ctx):
    """Stylised ear: helix rim, bowl and lobe, plus the drop earrings."""
    n = 22
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    # Outline in the (back, up) plane: wide above, narrow lobe.
    r = 0.0118 + 0.0030 * np.cos(a - 1.0) + 0.0008 * np.cos(2 * a)
    ox, oy = r * np.cos(a), 0.0225 * np.sin(a) * (1 + 0.04 * np.cos(a))
    rings = [(0.96, -0.0090), (1.04, 0.0025), (1.0, 0.0052), (0.86, 0.0048), (0.74, 0.0016), (0.45, -0.0004), (0.05, -0.0008)]
    out = []
    for side in (1, -1):
        base = np.array([side * 0.0735, 1.5495, -0.034])
        back = unit([side * 0.30, -0.10, -1.0])
        up = unit(np.array([side * 0.08, 1.0, -0.16]))
        up = unit(up - (up @ back) * back)
        nrm = np.cross(up, back) * 1.0
        nrm *= np.sign(nrm[0]) * side
        g = np.stack([base + np.outer(ox * k, back) + np.outer(oy * k, up) + nrm * h for k, h in rings], 1)
        p = Part(g.reshape(-1, 3), grid_tris(n, len(rings), False, True), np.full((n * len(rings), 2), 0.01), mat="face_skin", outline=0.6, angle=80)
        c = np.broadcast_to(np.array([1.0, 1.0, 1.0, 1.0, 0.86, 0.80, 0.80])[None, :, None], (n, len(rings), 3)).reshape(-1, 3).copy()
        c[:, 1:] *= np.repeat(np.array([1, 1, 1, 1, 0.90, 0.88, 0.88])[None], n, 0).reshape(-1)[:, None]
        p.rgb = c
        f = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
        if (f @ nrm).sum() < 0:
            p.tri = p.tri[:, ::-1]
        out.append(p)
        lobe = base + up * -0.0225 + back * 0.001 + nrm * 0.0055
        ring = np.array([lobe + [0, -0.0022 + 0.0030 * np.cos(q), 0.0030 * np.sin(q)] for q in np.linspace(0, 2 * np.pi, 9)[:-1]])
        out.append(sweep(ring, np.broadcast_to([side * 1.0, 0, 0], ring.shape), tube_profile(0.0007, 5), closed=True, rect=ctx.plain, uv=(0.5, 0.5), outline=0.3))
        for d in diamond_mount(0.0056, 0.0115, 0.0022, rim=0.74, gold=ctx.plain, inner_ring=False):
            out.append(place(d, lobe + [side * 0.0005, -0.0105, 0], unit([side * 1.0, 0, 0.55])))
    return out


def _neck():
    y = np.array([1.388, 1.398, 1.415, 1.435, 1.455, 1.475, 1.505])
    rx = np.array([0.043, 0.0385, 0.0365, 0.0355, 0.0355, 0.0365, 0.039])
    rz = np.array([0.0385, 0.0385, 0.0375, 0.0360, 0.0355, 0.0360, 0.038])
    z = np.array([-0.022, -0.019, -0.016, -0.012, -0.007, -0.002, 0.004])
    a = np.linspace(0, 2 * np.pi, 24, endpoint=False)
    g = np.stack([np.column_stack([rx * np.sin(t), y, z + rz * np.cos(t)]) for t in a])
    p = Part(g.reshape(-1, 3), grid_tris(24, len(y), False, True), np.full((24 * len(y), 2), 0.01), mat="face_skin", angle=180)
    # Shadow of the head painted on the upper neck.
    k = smoothstep(1.400, 1.432, p.v[:, 1]) * smoothstep(-0.05, 0.0, p.v[:, 2])
    p.rgb = lerp(np.ones(3), lin("#E9BDB2") / lin(SKIN_HEX), k[:, None])
    w = smoothstep(1.405, 1.470, p.v[:, 1])
    return [p.blend({"neck_01": 1 - w, "Head": w})]


# --- painted textures ----------------------------------------------------------------------------


class _Window:
    """Stand-in for an atlas rectangle covering a whole texture."""

    def __init__(self, w, h, pw, ph):
        self.w, self.h, self.box = w, h, (0, 0, pw, ph)


def _over(base, color, a):
    return base + (hexrgb(color) - base) * np.clip(a, 0, 1)[..., None]


def _textures():
    return {"face_base": png(_paint_face(1024)), "eye_base": png(_paint_eyes(1024, 768))}


def _paint_face(n):
    c = Canvas(_Window(FACE_W, FACE_W, n, n))
    X, Y = c.X - FACE_W / 2, c.Y + FACE_Y0
    to = lambda pts: np.asarray(pts, float) + [FACE_W / 2, -FACE_Y0]
    img = np.zeros((n, n, 3), np.float32) + hexrgb(SKIN_HEX)
    ax = np.abs(X)
    # Warm tint where the fringe shades the forehead.
    img = _over(img, "#EFC2B4", 0.75 * smoothstep(1.602, 1.634, Y))
    img = _over(img, "#F6A79C", 0.32 * np.exp(-0.5 * (((ax - 0.0480) / 0.0125) ** 2 + ((Y - 1.5300) / 0.0062) ** 2)))
    img = _over(img, "#F2B3A4", 0.22 * np.exp(-0.5 * ((X / 0.006) ** 2 + ((Y - 1.5165) / 0.0035) ** 2)))
    for s in (1, -1):
        for i in range(5):
            x0 = 0.0390 + 0.0044 * i
            c.stroke(to([(s * x0 - 0.0012, 1.5272), (s * x0 + 0.0014, 1.5330)]), 0.0006, "blush", 0, (0.4, 0.4))
        # Upper lid crease and a soft shadow below it.
        cr = catmull([(0.0232, 1.5650), (0.0270, 1.5710), (0.0335, 1.5762), (0.0405, 1.5792), (0.0480, 1.5806)], 24)
        c.stroke(to(cr * [s, 1]), 0.0009, "crease", 0, (0.35, 0.6))
        c.stroke(to(cr * [s, 1] - [0, 0.0022]), 0.0050, "lid", 0, (0.3, 0.3))
    img = _over(img, "#EE8F86", 0.42 * c.layers["blush"])
    img = _over(img, "#E8B1A8", 0.55 * blur(c.layers["lid"], 5))
    img = _over(img, "#A9675F", 0.85 * c.layers["crease"])
    # Nose: a small shadow under the tip and a highlight above it.
    c.stroke(to([(0.0004, 1.5226), (0.0014, 1.5172)]), 0.0012, "nose", 0, (0.4, 0.4))
    img = _over(img, "#7A4A45", 0.85 * c.layers["nose"])
    c.stroke(to([(-0.0016, 1.5232), (-0.0008, 1.5262)]), 0.0016, "gleam", 0, (0.4, 0.4))
    img = _over(img, "#FFFAF6", 0.8 * blur(c.layers["gleam"], 1.2))
    # Lips.
    xs = np.linspace(-MOUTH_HALF, MOUTH_HALF, 40)
    c.stroke(to(np.column_stack([xs * 0.66, mouth_line(xs * 0.30) - 0.0034])), 0.0032, "lip", 0, (0.5, 0.5))
    c.stroke(to(np.column_stack([xs * 0.70, mouth_line(xs * 0.70) + 0.0011])), 0.0020, "lip", 0, (0.5, 0.5))
    img = _over(img, "#F09E97", 0.40 * blur(c.layers["lip"], 6))
    c.stroke(to(np.column_stack([xs, mouth_line(xs)])), [0.0007, 0.0013, 0.0009, 0.0003, 0.0009, 0.0013, 0.0007], "mouth", 0, (0.12, 0.12))
    img = _over(img, "#5E3035", 0.92 * c.layers["mouth"])
    c.stroke(to([(-0.0050, 1.4838), (0.0050, 1.4838)]), 0.0012, "chin", 0, (0.5, 0.5))
    img = _over(img, "#E2A394", 0.45 * blur(c.layers["chin"], 2))
    # Swatch used by neck, ears and lid rims.
    img[-24:, :24] = hexrgb(SKIN_HEX)
    img[:24, :24] = hexrgb(SKIN_HEX)
    return img


def _paint_eyes(n, h):
    sheet = np.zeros((h, 2 * n, 3), np.float32)
    x0, y0, w, wh = EYE_WIN
    for side, col in ((1, n), (-1, 0)):
        c = Canvas(_Window(w, wh, n, h))
        X = c.X + x0 if side > 0 else -(x0 + w) + c.X
        Y = c.Y + y0
        ax = np.abs(X)
        cx, cy, rx, ry = IRIS[0] * side, *IRIS[1:]
        img = np.zeros((h, n, 3), np.float32) + hexrgb("#FCFAFE")
        up = lid(ax, True)
        img = _over(img, "#B9A9CF", 0.80 * smoothstep(0.0085, 0.0010, up - Y))
        img = _over(img, "#E7DDF0", 0.7 * smoothstep(0.013, 0.021, np.abs(X - cx)))
        dx, dy = (X - cx) / rx, (Y - cy) / ry
        e = np.hypot(dx, dy)
        px = rx / c.ppm * 0 + 1.6 / (rx * c.ppm)
        disk = lambda r: np.clip((r - e) / px + 0.5, 0, 1)
        iris = np.zeros_like(img) + hexrgb("#4E1F98")
        iris = _over(iris, "#7A35C4", smoothstep(0.60, -0.10, dy))
        iris = _over(iris, "#AE62E6", smoothstep(0.18, -0.55, dy))
        iris = _over(iris, "#EBC4FF", smoothstep(-0.30, -0.95, dy) * 0.95)
        ang = np.arctan2(dy, dx)
        rays = 0.5 + 0.5 * np.cos(ang * 23 + 2.0 * np.sin(ang * 5))
        iris = _over(iris, "#F3CFFF", 0.14 * rays * smoothstep(0.46, 0.60, e) * smoothstep(0.86, 0.72, e) * smoothstep(0.35, -0.5, dy))
        iris = _over(iris, "#3B127C", 0.25 * rays * smoothstep(0.40, 0.55, e) * smoothstep(0.95, 0.7, e) * smoothstep(-0.3, 0.5, dy))
        # Limbal ring, pupil and the shadow cast by the lashes.
        iris = _over(iris, "#2F0F63", smoothstep(0.80, 0.95, e) * lerp(0.95, 0.55, smoothstep(0.2, -0.8, dy)))
        pe = np.hypot(dx * 1.25, (dy - 0.02) * 0.92)
        iris = _over(iris, "#250A4A", np.clip((0.40 - pe) / px + 0.5, 0, 1))
        iris = _over(iris, "#8B47D8", 0.6 * np.clip((0.40 - pe) / px, 0, 1) * smoothstep(-0.05, -0.36, dy))
        iris = _over(iris, "#260B52", 0.72 * smoothstep(0.0092, 0.0025, up - Y))
        img = img + (iris - img) * disk(1.0)[..., None]
        for hx, hy, a, b, s_ in ((-0.0052, 0.0066, 0.0032, 0.0034, 1.0), (0.0060, 0.0010, 0.0017, 0.0010, 0.80)):
            q = np.hypot((X - cx - hx) / a, (Y - cy - hy) / b)
            img = _over(img, "#FFFFFF", s_ * np.clip((1 - q) * a * c.ppm + 0.5, 0, 1))
        glow = np.exp(-0.5 * (((X - cx) / 0.0072) ** 2 + ((Y - cy + 0.0112) / 0.0030) ** 2))
        img = _over(img, "#F8DCFF", 0.55 * glow * disk(0.97))
        sheet[:, col:col + n] = img
    return sheet
