"""Soren's face: an implicit surface meshed around the eye and mouth contours, painted features,
separate eyes, lashes and brows, and the facial morph targets.

The construction follows the head of Silver (tools/character/outfit/head.py) so that both share one
drawing style; the proportions are those of a tired man in his late thirties. Coordinates are *face
space*, the head of Silver; `to_figure` places it on the rig."""

import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from kits import bgeo, bpaint

Part, catmull, curve, grid_tris, lerp = bgeo.Part, bgeo.catmull, bgeo.curve, bgeo.grid_tris, bgeo.lerp
lin, resample, smoothstep, unit = bgeo.lin, bgeo.resample, bgeo.smoothstep, bgeo.unit
Canvas, blur, hexrgb, png = bpaint.Canvas, bpaint.blur, bpaint.hexrgb, bpaint.png

SKIN = "#F6DCCB"
CENTER = np.array([0.0, 1.556, 0.0])
FACE_W, FACE_Y0 = 0.180, 1.434      # planar uv window of the face texture (metres)
HEAD = np.array([0.0, 1.470, -0.006])
SCALE = 1.04
MORPHS = ("blink", "smile", "focus", "pain", "mouth_open")
# Opening of the mouth, the part of it that the whole jaw follows, and the axis (y, z) it turns about.
MOUTH_DROP = {"pain": 0.0042, "mouth_open": 0.0105}
JAW_SHARE = 0.5
HINGE = (1.500, 0.005)

# Profile (y, value): long face, square chin, flat cheeks.
_front = curve([1.434, 1.450, 1.457, 1.468, 1.483, 1.500, 1.518, 1.540, 1.560, 1.580, 1.600, 1.620, 1.640, 1.660, 1.680, 1.695, 1.702],
               [0.060, 0.0800, 0.0872, 0.0905, 0.0912, 0.0928, 0.0945, 0.0962, 0.0985, 0.0995, 0.0978, 0.0930, 0.0840, 0.0690, 0.0465, 0.0200, 0.0010])
_width = curve([1.434, 1.4495, 1.4530, 1.460, 1.470, 1.481, 1.493, 1.507, 1.525, 1.545, 1.570, 1.600, 1.630, 1.655, 1.680, 1.695, 1.702],
               [0.002, 0.0130, 0.0200, 0.0300, 0.0402, 0.0494, 0.0565, 0.0618, 0.0654, 0.0700, 0.0732, 0.0745, 0.0715, 0.0630, 0.0440, 0.0200, 0.0010])
_back = curve([1.434, 1.500, 1.550, 1.600, 1.640, 1.670, 1.690, 1.702], [0.052, 0.062, 0.085, 0.098, 0.090, 0.068, 0.035, 0.001])
_zc = curve([1.434, 1.466, 1.495, 1.530, 1.60], [0.050, 0.038, 0.022, 0.012, 0.008])
_pf = curve([1.434, 1.470, 1.500, 1.540, 1.580, 1.640], [1.95, 2.05, 2.15, 2.32, 2.35, 2.10])


def _bumps(x, y, detail):
    """Forward displacement of the facial features."""
    ax = np.abs(x)
    g = lambda u, s: np.exp(-0.5 * (u / s) ** 2)
    nose_v = np.where(y > 1.5165, np.clip(1 - (y - 1.5165) / 0.046, 0, 1) ** 1.15, np.clip(1 - (1.5165 - y) / 0.0100, 0, 1) ** 0.8)
    nose_w = 0.0046 + 0.0040 * smoothstep(1.540, 1.515, y)
    b = 0.0185 * nose_v * np.exp(-((ax / nose_w) ** 1.7) * 0.5) * (0.30 + 0.70 * detail)
    b = b + detail * (0.0012 * g(y - 1.4962, 0.0024) * g(x, 0.0100) - 0.0014 * g(y - 1.4918, 0.0016) * g(x, 0.014)
                      + 0.0016 * g(y - 1.4868, 0.0032) * g(x, 0.0095) - 0.0018 * g(y - 1.4775, 0.0040) * g(x, 0.012))
    b = b + 0.0030 * g(y - 1.462, 0.008) * g(x, 0.015)
    # Deep set eyes below a firm brow, cheekbones over hollow cheeks.
    b = b - detail * 0.0048 * g(ax - 0.043, 0.016) * g(y - 1.550, 0.010)
    b = b + detail * 0.0022 * g(ax - 0.036, 0.020) * g(y - 1.572, 0.006)
    b = b + 0.0024 * g(ax - 0.047, 0.012) * g(y - 1.5270, 0.008) - 0.0020 * g(ax - 0.044, 0.012) * g(y - 1.500, 0.011)
    return b


def field(p, detail=1.0):
    """Implicit head: negative inside."""
    x, y, z = p[..., 0], p[..., 1], p[..., 2]
    yy = np.clip(y, 1.435, 1.7015)
    zc = _zc(yy)
    f = np.where(z > zc, _front(yy) - zc, _back(yy) + zc)
    w = _width(yy)
    zz = z - np.where(z > 0.02, _bumps(x, y, detail), 0.0)
    q = np.where(z > zc, _pf(yy), 2.2)
    s = ((np.abs(x) / w) ** q + (np.abs(zz - zc) / np.maximum(f, 1e-4)) ** q) ** (1 / q)
    side = (s - 1) * 0.06
    # Underside of the jaw, rising from the chin to the ears.
    jaw = 1.4485 + 0.27 * np.clip(0.080 - z, 0, 0.2) + 0.9 * x ** 2
    k = lerp(0.0045, 0.016, smoothstep(0.04, -0.02, z))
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


def normal(p, detail=1.0, h=0.0012):
    return unit(np.stack([field(p + h * np.eye(3)[k], detail) - field(p - h * np.eye(3)[k], detail) for k in range(3)], -1))


def shading_normal(p):
    """Cel shading wants a calmer surface than the silhouette."""
    return unit(0.40 * normal(p, 1.0, 0.0018) + 0.60 * normal(p, 0.0, 0.006))


def to_angles(p):
    d = p - CENTER
    return np.stack([np.arctan2(d[..., 0], d[..., 2]), np.arctan2(d[..., 1], np.hypot(d[..., 0], d[..., 2]))], -1)


def from_angles(a):
    c = np.cos(a[..., 1])
    return np.stack([np.sin(a[..., 0]) * c, np.sin(a[..., 1]), np.cos(a[..., 0]) * c], -1)


# --- landmarks, his left side (x > 0) -------------------------------------------------------------
EYE_UP = np.array([(0.0245, 1.5440), (0.0275, 1.5494), (0.0335, 1.5534), (0.0425, 1.5552), (0.0515, 1.5545), (0.0592, 1.5517), (0.0648, 1.5480)])
EYE_LO = np.array([(0.0245, 1.5440), (0.0285, 1.5412), (0.0350, 1.5392), (0.0435, 1.5386), (0.0525, 1.5397), (0.0598, 1.5429), (0.0648, 1.5480)])
IRIS = (0.0443, 1.5479, 0.0096, 0.0112)
MOUTH_HALF = 0.0185


def mouth_line(x):
    """Closed mouth: almost straight, corners held."""
    a = np.abs(x) / MOUTH_HALF
    return 1.4915 + 0.0006 * np.clip(a, 0, 1.3) ** 2 - 0.0005 * np.exp(-(x / 0.0035) ** 2)


_LIDS = [catmull(EYE_UP, 200), catmull(EYE_LO, 200)]


def lid(x, upper):
    d = _LIDS[0 if upper else 1]
    return np.interp(np.abs(x), d[:, 0], d[:, 1])


def swing(name, v):
    """The jaw turns rigidly about the ears: sliding along the face would fold the skin under the chin."""
    arm = np.maximum(v[:, 2] - HINGE[1], 0)
    k = MOUTH_DROP.get(name, 0.0) * JAW_SHARE / 0.085 * smoothstep(1.4912, 1.476, v[:, 1]) * smoothstep(0.0, 0.03, arm)
    return np.column_stack([0 * k, -k * arm, k * (v[:, 1] - HINGE[0])])


def warp(name, x, y, lower_lip):
    """Displacement (dx, dy) of a facial expression in the frontal plane."""
    ax, sx = np.abs(x), np.sign(x)

    def lids(close, raise_low=0.0):
        """Closes the eye by `close`; the lids meet slightly above the lower contour."""
        inside = smoothstep(0.0180, 0.0248, ax) * smoothstep(0.0720, 0.0640, ax)
        up, lo = lid(ax, True), lid(ax, False)
        meet = lo + (up - lo) * 0.12
        above = np.where(y >= (up + lo) / 2, np.clip(1 - (y - up) / 0.013, 0, 1), 0)
        above = np.where((y > lo) & (y < up), 1.0, above)
        above = above * above * (3 - 2 * above)
        below = np.where(y < (up + lo) / 2, np.clip(1 - (lo - y) / 0.011, 0, 1), 0)
        return inside * (above * (meet - up) * close + below * ((meet - lo) * max(close, 0) + (up - lo) * raise_low))

    def brow(dy_in, dy_out, dx_=0.0):
        k = smoothstep(1.558, 1.566, y) * smoothstep(1.602, 1.584, y) * smoothstep(0.004, 0.018, ax) * smoothstep(0.082, 0.070, ax)
        t = np.clip((ax - 0.022) / 0.046, 0, 1)
        return k * (dy_in + (dy_out - dy_in) * t), k * dx_ * sx

    def corners(up, out, r=0.012):
        k = np.exp(-0.5 * (((ax - MOUTH_HALF) / r) ** 2 + ((y - 1.4925) / 0.009) ** 2))
        return k * up, k * out * sx

    def open_mouth(drop, lift=0.0):
        w = np.clip(1 - (ax / (MOUTH_HALF * 1.02)) ** 2, 0, 1) ** 0.6
        near = np.exp(-np.maximum(0, 1.4892 - y) / 0.026)
        # What the swing of the jaw does not already give.
        lip = np.maximum(w * near - JAW_SHARE * smoothstep(1.4912, 1.476, y), 0)
        return np.where(lower_lip, -drop * lip, lift * w * np.exp(-np.maximum(0, y - 1.4937) / 0.007))

    zero = np.zeros_like(x)
    if name == "blink":
        return zero, lids(1.0)
    if name == "smile":
        dy, dx = corners(0.0024, 0.0022)
        return dx, dy + lids(0.10, 0.10)
    if name == "focus":
        a, b = brow(-0.0042, 0.0000, -0.0016)
        c, d = corners(-0.0006, -0.0008)
        return b + d, a + c + lids(0.22, 0.10)
    if name == "pain":
        a, b = brow(-0.0036, -0.0020, -0.0026)
        c, d = corners(-0.0016, 0.0032)
        return b + d, a + c + lids(0.55, 0.12) + open_mouth(MOUTH_DROP[name], 0.0006)
    c, d = corners(-0.0003, -0.0014)
    return d, c + open_mouth(MOUTH_DROP[name], 0.0010)


def add_morphs(part, lower=None):
    """Moves points in the frontal plane and slides them along the face surface."""
    v = part.v
    lower = np.zeros(len(v), bool) if lower is None else lower
    y0 = np.clip(v[:, 1], 1.454, 1.66)
    base = face_point(v[:, 0], y0)
    for m in MORPHS:
        dx, dy = warp(m, v[:, 0], v[:, 1], lower)
        q = face_point(v[:, 0] + dx, np.clip(y0 + dy, 1.450, 1.66))
        # Where the skin turns away from the front, a tiny slide would become a jump in depth.
        reach = 2.5 * np.hypot(dx, dy)
        d = np.column_stack([dx, dy, np.clip(q[:, 2] - base[:, 2], -reach, reach)])
        jaw = lower | (np.abs(v[:, 0]) > MOUTH_HALF)
        d[jaw] += swing(m, v[jaw])
        part.morphs[m] = d
    return part


# --- meshes --------------------------------------------------------------------------------------

def build(figure):
    """Every piece of the head in design space, plus textures and materials."""
    neck, others = _neck(figure), _face() + [_front_facing(q) for q in _eyes() + _lines() + _mouth_inside()] + _ears()
    for p in others:
        to_figure(p, figure)
        p.rigid("Head")
    materials = {
        "face_skin": {"baseColorTexture": "soren_face", "metallicFactor": 0.0, "roughnessFactor": 0.6},
        "face_eye": {"baseColorTexture": "soren_eyes", "metallicFactor": 0.0, "roughnessFactor": 0.35},
        "face_line": {"baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.9},
    }
    return [neck] + others, {"soren_face": png(_paint_face(2048)), "soren_eyes": png(_paint_eyes(512, 256))}, materials


def place(points, figure):
    """Face space to design space."""
    return (np.asarray(points, float) - HEAD) * SCALE + figure.p("Head")


def to_figure(part, figure):
    part.v = place(part.v, figure)
    part.morphs = {k: d * SCALE for k, d in part.morphs.items()}
    return part


def _front_facing(p):
    """Makes the triangles agree with the authored normals."""
    f = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
    flip = (f * p.n[p.tri[:, 0]]).sum(1) < 0
    p.tri = np.where(flip[:, None], p.tri[:, ::-1], p.tri)
    return p


def _uv(x, y):
    return np.column_stack([np.clip(x / FACE_W + 0.5, 0.002, 0.998), np.clip(1 - (y - FACE_Y0) / FACE_W, 0.002, 0.998)])


def _loops():
    n = 26
    up, lo = catmull(EYE_UP, n), catmull(EYE_LO, n)
    eye = np.vstack([up, lo[-2:0:-1]])
    x = np.linspace(-MOUTH_HALF, MOUTH_HALF, 17)
    y = mouth_line(x)
    mouth = np.vstack([np.column_stack([x, y + 0.00004]), np.column_stack([x, y - 0.00004])[-2:0:-1]])
    return [eye, (eye * [-1, 1])[::-1], mouth]


def _inside(poly, q):
    x, y = q[:, 0], q[:, 1]
    r = np.zeros(len(q), bool)
    for (x0, y0), (x1, y1) in zip(poly, np.roll(poly, -1, 0)):
        c = (y0 > y) != (y1 > y)
        with np.errstate(divide="ignore", invalid="ignore"):
            r ^= c & (x < (x1 - x0) * (y - y0) / (y1 - y0) + x0)
    return r


def _area(lp):
    return 0.5 * np.sum(lp[:, 0] * np.roll(lp[:, 1], -1) - np.roll(lp[:, 0], -1) * lp[:, 1])


def _spacing(p):
    """Target edge length: fine around the eyes, nose and mouth."""
    x, y = np.abs(p[:, 0]), p[:, 1]
    d = np.minimum.reduce([np.hypot((x - 0.045) / 1.5, y - 1.549) - 0.015, np.hypot(x / 1.7, y - 1.491) - 0.011, np.hypot(x, (y - 1.522) / 1.8) - 0.008])
    return np.where(p[:, 2] > 0.03, np.clip(0.0026 + 0.16 * np.maximum(d, 0), 0.0026, 0.0095), 0.0095)


def _face():
    from scipy.spatial import cKDTree
    loops = _loops()
    pts, edges, rings = [], [], []
    for lp in loops:
        s = sum(len(q) for q in pts)
        pts.append(lp)
        edges += [(s + i, s + (i + 1) % len(lp)) for i in range(len(lp))]
        t = unit(np.roll(lp, -1, 0) - np.roll(lp, 1, 0))
        out = np.column_stack([t[:, 1], -t[:, 0]]) * np.sign(_area(lp))
        for d in (0.0016, 0.0036, 0.0062):
            rings.append(resample(np.vstack([lp + out * d, (lp + out * d)[:1]]), max(12, int(len(lp) * (1 - d * 40))), True))
    fixed = np.vstack(pts)
    p3 = [face_point(fixed[:, 0], fixed[:, 1])]
    free = [face_point(q[:, 0], q[:, 1]) for q in rings]
    # Free points on a hexagonal lattice in angle space, coarse to fine.
    lim, lo_f, hi_f = 2.70, -1.24, 0.80
    for step in (0.10, 0.05, 0.026):
        a, b = np.meshgrid(np.arange(-lim + step, lim - step / 2, step), np.arange(lo_f + step, hi_f - step / 2, step * 0.87))
        a = a + (np.arange(a.shape[0]) % 2)[:, None] * step * 0.5
        d = np.stack([a, b], -1).reshape(-1, 2)
        ray = from_angles(d[np.abs(d[:, 0]) < lim - step * 0.4])
        free.append(CENTER + ray * cast(CENTER, ray)[:, None])
    bt, bf = np.linspace(-lim, lim, 45), np.linspace(lo_f, hi_f, 25)
    border = np.vstack([np.column_stack([bt, np.full(45, lo_f)]), np.column_stack([np.full(23, lim), bf[1:-1]]),
                        np.column_stack([bt[::-1], np.full(45, hi_f)]), np.column_stack([np.full(23, -lim), bf[1:-1][::-1]])])
    ray = from_angles(border)
    p3.append(CENTER + ray * cast(CENTER, ray)[:, None])
    s = len(fixed)
    edges += [(s + i, s + (i + 1) % len(border)) for i in range(len(border))]
    acc = np.vstack(p3)
    for group in free:
        h = _spacing(group)
        keep = np.ones(len(group), bool)
        for lp in loops[:2]:
            keep &= ~((group[:, 2] > 0.02) & _inside(lp, group[:, :2]))
        keep &= cKDTree(acc).query(group)[0] > 0.62 * h
        chosen = []
        for i in np.flatnonzero(keep):
            if chosen and np.min(np.linalg.norm(group[chosen] - group[i], axis=1)) < 0.80 * h[i]:
                continue
            chosen.append(i)
        acc = np.vstack([acc, group[chosen]])
    ang = to_angles(acc)
    ang[s:s + len(border)] = border
    res = delaunay_2d_cdt([Vector(q) for q in ang.tolist()], edges, [], 0, 1e-7)
    tri = np.array(res[2])
    src = np.array([o[0] for o in res[3]])
    v = acc[src]
    c = v[tri].mean(1)
    drop = np.zeros(len(tri), bool)
    for lp in loops[:2]:
        drop |= (c[:, 2] > 0.02) & _inside(lp, c[:, :2])
    m0 = len(loops[0]) * 2
    is_mouth = (src >= m0) & (src < m0 + len(loops[2]))
    drop |= is_mouth[tri].all(1)
    # Covered by the hair.
    az = np.degrees(np.arctan2(np.abs(c[:, 0]), c[:, 2] - 0.004))
    drop |= c[:, 1] > np.interp(az, [0, 60, 80, 100, 120, 160], [1.675, 1.665, 1.640, 1.600, 1.560, 1.540])
    tri = tri[~drop]
    f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    flip = (f * (v[tri].mean(1) - CENTER)).sum(1) < 0
    tri[flip] = tri[flip][:, ::-1]
    p = Part(v, tri, _uv(v[:, 0], v[:, 1]), mat="face_skin")
    p.n = shading_normal(v)
    lower = np.where(is_mouth, src - m0 >= 17, v[:, 1] < mouth_line(v[:, 0]))
    p.v[is_mouth, 1] = mouth_line(p.v[is_mouth, 0])
    p.outline = np.where(v[:, 2] > 0.06, 0.55, 0.8)
    parts = [add_morphs(p, lower)]
    # Lid rims: short walls from the eye contour back to the eyeball.
    for lp in loops[:2]:
        a = face_point(lp[:, 0], lp[:, 1])
        o = lp + unit(lp - lp.mean(0)) * 0.0012
        g = np.stack([a, np.column_stack([o, a[:, 2] - 0.0075])], 1)
        q = Part(g.reshape(-1, 3), grid_tris(len(lp), 2, _area(lp) < 0, True), np.full((len(lp) * 2, 2), 0.01), lin("#9C6B66"), mat="face_skin", outline=0.0)
        q.n = np.repeat(shading_normal(a), 2, 0)
        parts.append(_follow(q, np.repeat(a, 2, 0)))
    return parts


def _follow(part, anchors):
    """Gives `part` the morph displacement of the surface points it hangs from."""
    part.morphs = add_morphs(Part(anchors, np.zeros((0, 3), int))).morphs
    return part


EYE_WIN = (0.0190, 1.5320, 0.0480, 0.0310)      # x, y, width, height of the painted eye


def _eyes():
    out = []
    nx, ny = 13, 9
    for side, u0 in ((1, 0.5), (-1, 0.0)):
        X, Y = np.meshgrid(np.linspace(EYE_WIN[0], EYE_WIN[0] + EYE_WIN[2], nx), np.linspace(EYE_WIN[1], EYE_WIN[1] + EYE_WIN[3], ny), indexing="ij")
        p = face_point(X, Y, 0.0)
        # Shallow bowl: deepest at the iris.
        p[..., 2] -= 0.0062 + 0.0012 * np.clip(1 - ((X - IRIS[0]) / 0.030) ** 2 - ((Y - IRIS[1]) / 0.022) ** 2, 0, 1)
        n = normal(p, 0.0, 0.006)
        p[..., 0] *= side
        n[..., 0] *= side
        u = (X - EYE_WIN[0]) / EYE_WIN[2]
        uv = np.stack([u0 + 0.5 * (u if side > 0 else 1 - u), 1 - (Y - EYE_WIN[1]) / EYE_WIN[3]], -1)
        q = Part(p.reshape(-1, 3), grid_tris(nx, ny, side < 0), uv.reshape(-1, 2), mat="face_eye", outline=0.0)
        q.n = n.reshape(-1, 3)
        out.append(q)
    return out


def _strip(low, high, lift_low, lift_high, color):
    """Flat ribbon between two frontal curves, floating just above the face."""
    a, b = face_point(low[:, 0], low[:, 1]), face_point(high[:, 0], high[:, 1])
    na, nb = shading_normal(a), shading_normal(b)
    g = np.stack([a + na * lift_low, b + nb * lift_high], 1)
    q = Part(g.reshape(-1, 3), grid_tris(len(low), 2), None, color, mat="face_line", outline=0.0)
    q.n = np.stack([na, nb], 1).reshape(-1, 3)
    return _follow(q, np.column_stack([np.stack([low, high], 1).reshape(-1, 2), np.zeros(2 * len(low))]))


def _ribbon(points, count, half):
    """Both borders of a stroke of varying half width."""
    c = catmull(points, count)
    t = unit(np.gradient(c, axis=0))
    n = np.column_stack([-t[:, 1], t[:, 0]]) * half[:, None]
    return c - n, c + n


def _lines():
    out = []
    lash, lash_low, brow = lin("#33272A"), lin("#8A6660"), lin("#7B6549")
    up, lo = catmull(EYE_UP, 25), catmull(EYE_LO, 25)
    low = np.vstack([up, catmull([up[-1], (0.0672, 1.5470), (0.0692, 1.5467)], 5)[1:]])
    s = np.linspace(0, 1, len(low))
    t = unit(np.gradient(low, axis=0))
    nrm = np.column_stack([-t[:, 1], t[:, 0]])
    high = low + nrm * curve([0, 0.10, 0.35, 0.65, 0.85, 1.0], [0.0006, 0.0014, 0.0023, 0.0027, 0.0020, 0.0])(s)[:, None]
    inner = low - nrm * 0.0007 * np.clip(1 - s, 0.1, 1)[:, None]
    k = lo[8:]
    sk = np.linspace(0, 1, len(k))
    tl = unit(np.gradient(k, axis=0))
    under = k + np.column_stack([tl[:, 1], -tl[:, 0]]) * (0.0008 * np.sin(np.pi * np.clip(sk * 0.8 + 0.02, 0, 1)) ** 0.8)[:, None]
    # Straight, heavy brows, low over the inner corner.
    x = np.linspace(0, 1, 17)
    b0, b1 = _ribbon([(0.0190, 1.5640), (0.0300, 1.5690), (0.0440, 1.5736), (0.0570, 1.5745), (0.0705, 1.5700)], 17, curve([0, 0.05, 0.25, 0.6, 1], [0.0014, 0.0027, 0.0031, 0.0022, 0.0])(x))
    for side in (1, -1):
        m = np.array([side, 1.0])
        out.append(_strip(inner * m, high * m, 0.0006, 0.0018, lash))
        out.append(_strip(under * m, k * m, 0.0005, 0.0005, lash_low))
        out.append(_strip(b0 * m, b1 * m, 0.0012, 0.0014, brow))
    return out


def _mouth_inside():
    X, Y = np.meshgrid(np.linspace(-1, 1, 9), np.linspace(0, 1, 6), indexing="ij")
    p = face_point(X * MOUTH_HALF * (1.02 - 0.35 * (1 - Y)), lerp(1.4745, 1.4950, Y), 0.0)
    p[..., 2] -= 0.0055 + 0.004 * (1 - X ** 2)
    c = np.where((Y < 0.45)[..., None], lin("#B15F60"), lin("#4F1E29"))
    a = Part(p.reshape(-1, 3), grid_tris(9, 6), None, c.reshape(-1, 3), mat="face_line", outline=0.0)
    a.n = normal(p, 0.0, 0.006).reshape(-1, 3)
    x = np.linspace(-0.0120, 0.0120, 9)
    q = face_point(np.stack([x] * 2, 1), np.stack([np.full(9, 1.4888), mouth_line(x) + 0.0010], 1), 0.0)
    q[..., 2] -= 0.0030
    b = Part(q.reshape(-1, 3), grid_tris(9, 2), None, lin("#F4EEEA"), mat="face_line", outline=0.0)
    b.n = normal(q, 0.0, 0.006).reshape(-1, 3)
    for r in (a, b):
        r.morphs = {m: np.zeros((len(r.v), 3)) for m in MORPHS}
    return [a, b]


def _ears():
    n = 22
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    r = 0.0128 + 0.0030 * np.cos(a - 1.0) + 0.0008 * np.cos(2 * a)
    ox, oy = r * np.cos(a), 0.0240 * np.sin(a) * (1 + 0.04 * np.cos(a))
    rings = [(0.96, -0.0090), (1.04, 0.0025), (1.0, 0.0052), (0.86, 0.0048), (0.74, 0.0016), (0.45, -0.0004), (0.05, -0.0008)]
    tone = np.array([1.0, 1.0, 1.0, 1.0, 0.86, 0.80, 0.80])
    cool = np.array([1.0, 1.0, 1.0, 1.0, 0.90, 0.88, 0.88])
    out = []
    for side in (1, -1):
        base = np.array([side * 0.0705, 1.5400, -0.024])
        back = unit([side * 0.26, -0.10, -1.0])
        up = unit(np.array([side * 0.08, 1.0, -0.16]))
        up = unit(up - (up @ back) * back)
        nrm = np.cross(up, back)
        nrm *= np.sign(nrm[0]) * side
        g = np.stack([base + np.outer(ox * k, back) + np.outer(oy * k, up) + nrm * h for k, h in rings], 1)
        p = Part(g.reshape(-1, 3), grid_tris(n, len(rings), False, True), np.full((n * len(rings), 2), 0.01), mat="face_skin", outline=0.6, angle=80)
        p.rgb = np.stack([np.tile(tone, n), np.tile(tone * cool, n), np.tile(tone * cool, n)], -1)
        f = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
        if (f @ nrm).sum() < 0:
            p.tri = p.tri[:, ::-1]
        out.append(p)
    return out


def _neck(figure):
    """In design space, from inside the collar to inside the skull."""
    base, top = figure.p("neck_01"), figure.p("Head")
    k = np.array([-0.35, 0.0, 0.3, 0.6, 0.9, 1.2, 1.6])
    y, z = lerp(base[1], top[1], k), lerp(base[2], top[2], k) + 0.002
    rx = np.array([0.064, 0.056, 0.0520, 0.0500, 0.0495, 0.0500, 0.052])
    rz = np.array([0.060, 0.054, 0.0515, 0.0495, 0.0480, 0.0470, 0.048])
    a = np.linspace(0, 2 * np.pi, 28, endpoint=False)
    # Two tendons that meet at the collarbones.
    ridge = lambda t: 0.0030 * np.exp(-((np.abs(np.arctan2(np.sin(t), np.cos(t))) - lerp(0.35, 1.1, np.clip(k, 0, 1))) / 0.22) ** 2)
    g = np.stack([np.column_stack([(rx + ridge(t)) * np.sin(t), y, z + (rz + ridge(t)) * np.cos(t)]) for t in a])
    p = Part(g.reshape(-1, 3), grid_tris(28, len(y), False, True), np.full((28 * len(y), 2), 0.01), mat="face_skin", angle=180)
    s = np.tile(k, 28)
    shade = smoothstep(0.35, 0.95, s) * smoothstep(-0.05, 0.0, p.v[:, 2])
    p.rgb = lerp(np.ones(3), lin("#DDB09F") / lin(SKIN), shade[:, None])
    w = smoothstep(0.1, 0.95, s)
    return p.blend({"neck_01": 1 - w, "Head": w})


# --- painted textures ----------------------------------------------------------------------------

class _Window:
    """Stand-in for an atlas rectangle covering a whole texture."""

    def __init__(self, w, h, pw, ph):
        self.w, self.h, self.box = w, h, (0, 0, pw, ph)


def _over(base, color, a):
    return base + (hexrgb(color) - base) * np.clip(a, 0, 1)[..., None]


def _paint_face(n):
    c = Canvas(_Window(FACE_W, FACE_W, n, n))
    X, Y = c.X - FACE_W / 2, c.Y + FACE_Y0
    ax = np.abs(X)
    q = n / 1024
    to = lambda pts: np.asarray(pts, float) + [FACE_W / 2, -FACE_Y0]
    spot = lambda x, y, a, b: np.exp(-0.5 * (((ax - x) / a) ** 2 + ((Y - y) / b) ** 2))
    img = np.zeros((n, n, 3), np.float32) + hexrgb(SKIN)
    img = _over(img, "#DDB49F", 0.75 * smoothstep(1.622, 1.645, Y))
    # Hollow cheeks and a trace of beard shadow along the jaw.
    img = _over(img, "#D3A590", 0.62 * spot(0.053, 1.5060, 0.0080, 0.0140))
    img = _over(img, "#CDAF9F", 0.62 * smoothstep(1.492, 1.472, Y) + 0.30 * spot(0.0, 1.503, 0.014, 0.0035))
    img = _over(img, "#EBB3A0", 0.32 * spot(0.047, 1.5270, 0.012, 0.0050))
    # Sockets, darker towards the nose, and the marks of too many nights.
    img = _over(img, "#C9958A", 0.62 * spot(0.0300, 1.5545, 0.0085, 0.0075))
    img = _over(img, "#C79A96", 0.55 * spot(0.0400, 1.5345, 0.0120, 0.0034))
    for s in (1, -1):
        flip = np.array([s, 1.0])
        crease = catmull([(0.0275, 1.5555), (0.0345, 1.5595), (0.0440, 1.5615), (0.0545, 1.5605), (0.0635, 1.5570)], 24)
        c.stroke(to(crease * flip), 0.0011, "crease", 0, (0.35, 0.35))
        c.stroke(to(crease * flip - [0, 0.0020]), 0.0040, "lid", 0, (0.3, 0.3))
        bag = catmull([(0.0275, 1.5370), (0.0340, 1.5335), (0.0430, 1.5318), (0.0520, 1.5330)], 24)
        c.stroke(to(bag * flip), 0.0014, "tired", 0, (0.4, 0.6))
        c.stroke(to(catmull([(0.0135, 1.5155), (0.0200, 1.5085), (0.0238, 1.4990)], 16) * flip), 0.0012, "tired", 0, (0.5, 0.6), 0.62)
        c.stroke(to(catmull([(0.0085, 1.5690), (0.0075, 1.5640), (0.0088, 1.5595)], 12) * flip), 0.0011, "tired", 0, (0.5, 0.5), 0.8)
        # Outer corners and forehead: the first lines that stay.
        for x1, y1 in ((0.0745, 1.5505), (0.0740, 1.5455)):
            c.stroke(to([(s * 0.0690, 1.5480), (s * x1, y1)]), 0.0009, "tired", 0, (0.3, 0.6), 0.6)
    img = _over(img, "#CF9C8C", 0.55 * blur(c.layers["lid"], 5 * q))
    img = _over(img, "#8E5A50", 0.85 * c.layers["crease"])
    for y in (1.5985, 1.6050):
        c.stroke(to(catmull([(-0.0260, y - 0.0010), (0.0, y + 0.0008), (0.0240, y - 0.0012)], 20)), 0.0010, "tired", 0, (0.5, 0.5), 0.45)
    img = _over(img, "#965F53", 0.78 * blur(c.layers["tired"], 0.7 * q))
    # Nose: one drawn side, a shadow under the tip.
    c.stroke(to(catmull([(0.0052, 1.5520), (0.0056, 1.5380), (0.0068, 1.5240)], 20)), 0.0042, "bridge", 0, (0.6, 0.3))
    img = _over(img, "#D2A18D", 0.70 * blur(c.layers["bridge"], 3 * q))
    c.stroke(to(catmull([(-0.0052, 1.5122), (0.0, 1.5108), (0.0060, 1.5128), (0.0078, 1.5160)], 16)), 0.0012, "nose", 0, (0.5, 0.4))
    img = _over(img, "#9E6455", 0.80 * c.layers["nose"])
    c.stroke(to([(-0.0008, 1.5215), (-0.0006, 1.5400)]), 0.0020, "gleam", 0, (0.4, 0.5))
    img = _over(img, "#FFF3E8", 0.60 * blur(c.layers["gleam"], 1.6 * q))
    # Thin mouth.
    xs = np.linspace(-MOUTH_HALF, MOUTH_HALF, 40)
    c.stroke(to(np.column_stack([xs * 0.62, mouth_line(xs * 0.62) - 0.0034])), 0.0034, "lip", 0, (0.5, 0.5))
    img = _over(img, "#D99A8C", 0.55 * blur(c.layers["lip"], 3 * q))
    c.stroke(to(np.column_stack([xs, mouth_line(xs)])), [0.0008, 0.0013, 0.0010, 0.0008, 0.0010, 0.0013, 0.0008], "mouth", 0, (0.12, 0.12))
    img = _over(img, "#7A3F3A", 0.92 * c.layers["mouth"])
    c.stroke(to([(-0.0060, 1.4795), (0.0060, 1.4795)]), 0.0014, "chin", 0, (0.5, 0.5))
    img = _over(img, "#C9917F", 0.50 * blur(c.layers["chin"], 2 * q))
    # A thin scar across his left cheek, pale in the middle.
    scar = catmull([(0.0315, 1.5305), (0.0395, 1.5215), (0.0478, 1.5145), (0.0560, 1.5035)], 30)
    c.stroke(to(scar), 0.0026, "scar", 0, (0.35, 0.45))
    c.stroke(to(scar + [0.0002, 0.0003]), 0.0012, "pale", 0, (0.35, 0.5))
    img = _over(img, "#B87466", 0.80 * c.layers["scar"])
    img = _over(img, "#FBEAE0", 0.85 * c.layers["pale"])
    # Swatch used by neck, ears and lid rims.
    m = int(24 * q)
    img[-m:, :m] = img[:m, :m] = hexrgb(SKIN)
    return img


def _paint_eyes(n, h):
    sheet = np.zeros((h, 2 * n, 3), np.float32)
    x0, y0, w, wh = EYE_WIN
    for side, col in ((1, n), (-1, 0)):
        c = Canvas(_Window(w, wh, n, h))
        X = c.X + x0 if side > 0 else -(x0 + w) + c.X
        Y = c.Y + y0
        cx, cy, rx, ry = IRIS[0] * side, *IRIS[1:]
        up = lid(np.abs(X), True)
        img = np.zeros((h, n, 3), np.float32) + hexrgb("#F6F2EE")
        img = _over(img, "#A39BA6", 0.85 * smoothstep(0.0062, 0.0005, up - Y))
        img = _over(img, "#DCCFCB", 0.8 * smoothstep(0.010, 0.017, np.abs(X - cx)))
        dx, dy = (X - cx) / rx, (Y - cy) / ry
        e = np.hypot(dx, dy)
        px = 1.6 / (rx * c.ppm)
        iris = np.zeros_like(img) + hexrgb("#3E5C70")
        iris = _over(iris, "#6C90A3", smoothstep(0.40, -0.25, dy))
        iris = _over(iris, "#A9C6CE", smoothstep(-0.05, -0.75, dy))
        ang = np.arctan2(dy, dx)
        rays = 0.5 + 0.5 * np.cos(ang * 21 + 2.0 * np.sin(ang * 5))
        iris = _over(iris, "#D9EAEA", 0.28 * rays * smoothstep(0.42, 0.58, e) * smoothstep(0.88, 0.70, e) * smoothstep(0.35, -0.5, dy))
        iris = _over(iris, "#1C2B38", smoothstep(0.78, 0.95, e) * 0.92)
        iris = _over(iris, "#141B24", np.clip((0.36 - np.hypot(dx, dy - 0.02)) / px + 0.5, 0, 1))
        iris = _over(iris, "#18222D", 0.78 * smoothstep(0.0066, 0.0012, up - Y))
        img = img + (iris - img) * np.clip((1.0 - e) / px + 0.5, 0, 1)[..., None]
        k = np.hypot((X - cx + 0.0032) / 0.0021, (Y - cy - 0.0036) / 0.0021)
        img = _over(img, "#FFFFFF", np.clip((1 - k) * 0.0021 * c.ppm + 0.5, 0, 1))
        sheet[:, col:col + n] = img
    return sheet
