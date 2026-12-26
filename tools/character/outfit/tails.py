"""What the head wears: braided buns, twin tails, ribbons, link braids and the winged ornaments.

Positions are read from the design sheet: x and y from the front figure, z from the profile. The
sheet draws each tail with the same outline in both views, so it lies on the diagonal plane that
runs outwards and backwards. Long pieces are skinned to `spring_*` chains."""

import numpy as np

from kit.geo import (
    Part,
    catmull,
    curve,
    gem,
    grid_tris,
    lerp,
    lin,
    place,
    resample,
    smoothstep,
    sweep,
    unit,
)
from kit.ornament import blade, open_link, paint_blade

from .hair import HC, add_chain, along_chain, chain_weights, scalp

BUN = np.array([0.1240, 1.6395, -0.0975])
BUN_R = 0.0565
KNOT = np.array([0.1500, 1.5660, -0.1120])

WHITE, SHADE = lin("#F7F6FB"), lin("#C6C4DA")
SKY, LILAC, TIP = lin("#B4E4F2"), lin("#E0CAEF"), lin("#D9C2EE")
INK, CONTOUR = lin("#77748C"), lin("#8E8BA6")
LINE = lin("#8F8CA6")
RIB, RIB_DARK, RIB_LIGHT = lin("#C6C7F2"), lin("#A9ACE2"), lin("#DFE1FA")


def build(ctx):
    tails = _tails(ctx)
    out = _buns() + tails + _ribbons(ctx) + _braids(ctx, tails)
    for p in out:
        if not p.w:
            p.rigid("Head")
    ctx.model.add(*out)
    ctx.model.add_mirrored(*[p.rigid("Head") for p in _ornament(ctx)])


# --- clumps --------------------------------------------------------------------------------------


def follow(keys, n):
    """Catmull-Rom through rows of numbers (xyz first), sampled more densely where it bends."""
    q = np.asarray(keys, float)
    c = catmull(q[:, :3], 240)
    # Remaining columns follow the position along the keys.
    d = np.r_[0, np.cumsum(np.linalg.norm(np.diff(q[:, :3], axis=0), axis=1))]
    x = np.linspace(0, d[-1], 240)
    rest = curve(d, q[:, 3:])(x) if q.shape[1] > 3 else np.zeros((240, 0))
    t = unit(np.gradient(c, axis=0))
    turn = np.r_[0, np.arccos(np.clip((t[1:] * t[:-1]).sum(1), -1, 1))]
    m = np.cumsum(np.r_[0, np.linalg.norm(np.diff(c, axis=0), axis=1)] + 0.055 * turn)
    at = np.interp(np.linspace(0, m[-1], n), m, np.arange(240))
    pick = lambda a: np.stack([np.interp(at, np.arange(240), x) for x in a.T], -1) if a.shape[1] else None
    return pick(c), pick(rest)


def across(p, w):
    """Half width vectors of a flat piece that shows the width `w` in the front view and lies on the
    diagonal plane of the tail."""
    t = np.gradient(p, axis=0)
    a = unit(np.column_stack([-t[:, 1], t[:, 0]]))
    return np.column_stack([a[:, 0], a[:, 1], -a[:, 0]]) * (np.asarray(w) / 2)[:, None]


def clump(keys, nseg, color, face=1, tone=0.0, thick=0.30, flat=0.5, v0=0.0, mat="hair_main", outline=1.0, uvk=2.2):
    """Tapered lens-shaped lock along (x, y, z, width) keys. `face` = 1 bulges to the outer front, -1
    to the back of the tail; `tone` paints it towards the shade colour."""
    p, w = follow(keys, nseg + 1)
    w = np.maximum(w[:, 0], 0)
    w[-1] = 0
    if keys[0][1] < 1.55:
        # Born inside the mass: no blunt end.
        w = w * smoothstep(-0.02, 0.22, np.linspace(0, 1, nseg + 1))
    side = across(p, w)
    half = np.linalg.norm(side, axis=1)
    tan = unit(np.gradient(p, axis=0))
    e = unit(np.where(half[:, None] > 1e-6, side, across(p, np.ones(len(p)))))
    n = unit(np.cross(tan, e))
    n *= np.sign(n @ np.array([0.7, 0.05, 0.7]) + 1e-9)[:, None] * face
    h = np.minimum(half * thick, lerp(0.0090, 0.0150, smoothstep(1.42, 1.22, p[:, 1])))
    sec = np.array([(-1.0, 0.0), (-0.48, 0.80), (0.48, 0.80), (1.0, 0.0), (0.0, -0.75)])
    m = len(sec)
    g = p[:, None] + side[:, None] * sec[None, :, :1] + n[:, None] * (sec[None, :, 1:] * h[:, None, None])
    ang = np.array([(-0.92, 0.38), (-flat, 1.0), (flat, 1.0), (0.92, 0.38), (0.0, -1.0)])
    nn = unit(e[:, None] * ang[None, :, :1] + n[:, None] * ang[None, :, 1:])
    part = solid(g, nn, mat)
    length = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    u = 0.5 + sec[None, :, 0] * half[:, None] * uvk + v0
    part.uv = np.stack([u, np.broadcast_to((length * 1.6 + v0 * 3)[:, None], u.shape)], -1).reshape(-1, 2)
    s = np.linspace(0, 1, nseg + 1)
    col = np.asarray(color(p, s) if callable(color) else np.broadcast_to(color, (len(p), 3)), float)
    dark = np.clip(tone + np.array([0.35, 0.0, 0.0, 0.35, 0.45]), 0, 1)
    part.rgb = (col[:, None] * lerp(np.ones(3), SHADE / WHITE, dark[None, :, None])).reshape(-1, 3)
    part.outline = np.repeat(outline * np.clip(half / 0.0040, 0.0, 1.0) ** 0.6, m)
    part.s = np.repeat(s, m)
    part.path = p
    return part


def solid(g, nn, mat):
    """Closed tube from (stations, section) points and normals, facing outwards."""
    k, m = g.shape[:2]
    idx = np.arange(k * m).reshape(k, m)
    tri = []
    for j in range(m):
        a, b, c, d = idx[:-1, j], idx[1:, j], idx[:-1, (j + 1) % m], idx[1:, (j + 1) % m]
        tri += [np.column_stack([a, b, c]), np.column_stack([c, b, d])]
    tri = np.concatenate(tri)
    q = Part(g.reshape(-1, 3), tri, None, mat=mat)
    q.n = nn.reshape(-1, 3).copy()
    f = np.cross(q.v[tri[:, 1]] - q.v[tri[:, 0]], q.v[tri[:, 2]] - q.v[tri[:, 0]])
    flip = (f * q.n[tri].mean(1)).sum(1) < 0
    tri[flip] = tri[flip][:, ::-1]
    q.tri = tri[np.linalg.norm(f, axis=1) > 1e-12]
    return q


# --- buns ----------------------------------------------------------------------------------------


def _buns():
    """A plait coiled around the outward axis: every strand shows as a pointed scale whose tip lies
    over the next one, left and right strands meeting on the middle line of the plait."""
    ax = unit([1.0, 0.06, -0.30])
    up = unit(np.array([0, 1.0, 0]) - ax[1] * ax)
    sd = np.cross(ax, up)

    def at(lon, col):
        return np.sin(col)[..., None] * (np.cos(lon)[..., None] * sd + np.sin(lon)[..., None] * up) + np.cos(col)[..., None] * ax

    out = []
    nu, nv = 14, 8
    lon, col = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0.06, np.pi - 0.06, nv), indexing="ij")
    d = at(lon, col)
    core = Part((BUN + d * BUN_R * 0.90).reshape(-1, 3), grid_tris(nu, nv, False, True), None, INK, mat="hair_main", outline=0.0)
    core.n = d.reshape(-1, 3)
    core.rgb = lerp(INK, SHADE * 0.8, smoothstep(-0.35, -0.65, core.n[:, 0])[:, None])
    if (np.cross(core.v[core.tri[:, 1]] - core.v[core.tri[:, 0]], core.v[core.tri[:, 2]] - core.v[core.tri[:, 0]]) * core.n[core.tri[:, 0]]).sum() < 0:
        core.tri = core.tri[:, ::-1]
    out.append(core)

    shape = curve([0, 0.18, 0.42, 0.68, 0.86, 1.0], [0.50, 0.90, 1.0, 0.76, 0.40, 0.0])

    def scale(lon0, col0, dlon, dcol, width, lift, seg=6, v0=0.0):
        s = np.linspace(0, 1, seg + 1)
        # The strand comes from the edge of the plait and swings into its direction.
        q = at(lon0 + dlon * s, col0 + dcol * s ** 0.75)
        p = BUN + q * (BUN_R * 0.92 + 0.0020 * lift + 0.0042 * np.sin(np.pi * np.clip(s * 0.85 + 0.1, 0, 1)) + 0.0046 * s ** 1.5)[:, None]
        tan = unit(np.gradient(p, axis=0))
        side = unit(np.cross(q, tan))
        n = unit(np.cross(tan, side))
        half = np.array([float(shape(x)) for x in s]) * width / 2
        sec = np.array([(-1.0, 0.0), (-0.5, 0.86), (0.5, 0.86), (1.0, 0.0), (0.0, -0.5)])
        h = half * 0.34
        g = p[:, None] + side[:, None] * (sec[None, :, :1] * half[:, None, None]) + n[:, None] * (sec[None, :, 1:] * h[:, None, None])
        ang = np.array([(-0.93, 0.36), (-0.45, 0.90), (0.45, 0.90), (0.93, 0.36), (0.0, -1.0)])
        w = solid(g, unit(side[:, None] * ang[None, :, :1] + n[:, None] * ang[None, :, 1:]), "hair_main")
        u = 0.5 + sec[None, :, 0] * half[:, None] * 5.0 + v0
        w.uv = np.stack([u, np.broadcast_to(s[:, None] * 0.05 + v0, u.shape)], -1).reshape(-1, 2)
        # Darker where it leaves from under its neighbour.
        dark = np.clip(np.array([0.30, 0.0, 0.0, 0.30, 0.8])[None] + (0.85 * smoothstep(0.42, 0.0, s))[:, None], 0, 1)
        w.rgb = lerp(lerp(WHITE, SHADE * 0.85, dark[..., None]), CONTOUR, np.array([0.6, 0, 0, 0.6, 0.8])[None, :, None]).reshape(-1, 3)
        w.outline = np.repeat(0.85 * np.clip(half / 0.004, 0, 1) ** 0.6, 5)
        return w

    D = np.radians
    k = 0
    for col0, half_band, n in ((93, 20, 11), (53, 20, 9), (129, 17, 9)):
        pitch = 2 * np.pi / n
        r = np.sin(D(col0)) * BUN_R
        for i in range(n):
            for sg in (1, -1):
                lon0 = pitch * (i + (0.5 if sg < 0 else 0.0))
                edge = D(col0) + sg * D(half_band)
                mid = at(np.array(lon0), np.array(D(col0)))
                # Strands pressed against the head stay hidden.
                if mid[0] < -0.80:
                    continue
                out.append(scale(lon0, edge, pitch * 1.45, -sg * D(half_band * 0.98), 0.95 * min(pitch * r, 0.034), 0.2 * sg, v0=0.13 * k))
                k += 1
    # Heart of the coil.
    for i in range(5):
        out.append(scale(2 * np.pi * i / 5, D(37), 0.80, D(-31), 0.0310, 1.0, v0=0.17 * i))
    out.append(scale(0.6, D(17), 0.0, D(-38), 0.0220, 1.8, v0=0.4))
    return out + [p.mirrored() for p in out]


# --- twin tails ----------------------------------------------------------------------------------


def tail_color(shift=0.0, lilac=1.0):
    """Silver, sky from the middle and lilac at the ends."""

    def f(p, s):
        y = p[:, 1] + shift
        c = lerp(np.broadcast_to(WHITE, (len(y), 3)), SKY, smoothstep(1.270, 1.150, y)[:, None])
        c = lerp(c, LILAC, (lilac * smoothstep(1.115, 1.015, y))[:, None])
        return lerp(c, TIP, (lilac * smoothstep(0.900, 0.780, y))[:, None])

    return f


# (x, y, z, width in the front view) from the root to the tip.
MAIN = [(0.1580, 1.5720, -0.1100, 0.027), (0.1848, 1.5012, -0.1368, 0.043), (0.2272, 1.4229, -0.1772, 0.051), (0.2788, 1.3450, -0.2318, 0.057),
        (0.3424, 1.2751, -0.2904, 0.067), (0.4028, 1.2020, -0.3388, 0.075), (0.4446, 1.1238, -0.3736, 0.071), (0.4650, 1.0405, -0.3900, 0.067),
        (0.4496, 0.9697, -0.3766, 0.069), (0.4156, 0.9163, -0.3396, 0.050), (0.3950, 0.8720, -0.3080, 0.038), (0.3980, 0.8300, -0.3020, 0.026),
        (0.4180, 0.7930, -0.3170, 0.015), (0.4470, 0.7720, -0.3420, 0.009), (0.4790, 0.7780, -0.3740, 0.000)]
MAIN_INNER = [(0.1502, 1.5707, -0.1122, 0.024), (0.1669, 1.4953, -0.1289, 0.034), (0.2032, 1.4117, -0.1632, 0.040), (0.2511, 1.3275, -0.2141, 0.044),
              (0.3094, 1.2505, -0.2674, 0.050), (0.3644, 1.1785, -0.3104, 0.052), (0.4040, 1.1094, -0.3430, 0.050), (0.4240, 1.0385, -0.3590, 0.046),
              (0.4116, 0.9816, -0.3486, 0.042), (0.3900, 0.9350, -0.3060, 0.026), (0.3740, 0.9000, -0.2760, 0.017), (0.3710, 0.8680, -0.2640, 0.012),
              (0.3780, 0.8450, -0.2700, 0.008), (0.3930, 0.8300, -0.2880, 0.000)]
INNER_CURL = [(0.146, 1.572, -0.094, 0.022), (0.157, 1.500, -0.104, 0.036), (0.181, 1.420, -0.128, 0.046), (0.222, 1.350, -0.164, 0.050),
              (0.273, 1.285, -0.207, 0.046), (0.319, 1.225, -0.244, 0.032), (0.343, 1.165, -0.268, 0.021), (0.352, 1.115, -0.276, 0.016),
              (0.346, 1.080, -0.272, 0.013), (0.331, 1.058, -0.257, 0.010), (0.313, 1.047, -0.236, 0.006), (0.294, 1.046, -0.214, 0.0)]
INNER_HOOK = [(0.162, 1.572, -0.122, 0.025), (0.192, 1.470, -0.158, 0.042), (0.248, 1.370, -0.218, 0.052), (0.308, 1.285, -0.278, 0.056),
              (0.364, 1.205, -0.324, 0.056), (0.402, 1.135, -0.346, 0.048), (0.420, 1.075, -0.350, 0.037), (0.418, 1.030, -0.342, 0.029),
              (0.400, 0.997, -0.322, 0.021), (0.372, 0.975, -0.290, 0.015), (0.345, 0.967, -0.258, 0.010), (0.321, 0.980, -0.220, 0.0)]
OUTER_CURL = [(0.180, 1.510, -0.132, 0.030), (0.240, 1.417, -0.188, 0.038), (0.312, 1.332, -0.262, 0.042), (0.387, 1.266, -0.333, 0.040),
              (0.435, 1.226, -0.377, 0.036), (0.478, 1.192, -0.412, 0.031), (0.514, 1.157, -0.446, 0.028), (0.536, 1.117, -0.467, 0.025),
              (0.548, 1.075, -0.480, 0.023), (0.549, 1.035, -0.481, 0.021), (0.538, 1.008, -0.467, 0.017), (0.516, 0.994, -0.441, 0.011),
              (0.488, 0.992, -0.405, 0.000)]
OUTER_FALL = [(0.205, 1.470, -0.172, 0.030), (0.280, 1.365, -0.246, 0.040), (0.360, 1.275, -0.322, 0.046), (0.430, 1.202, -0.382, 0.046),
              (0.472, 1.132, -0.416, 0.035), (0.494, 1.062, -0.432, 0.025), (0.505, 0.998, -0.438, 0.019), (0.503, 0.948, -0.434, 0.015),
              (0.490, 0.914, -0.420, 0.011), (0.472, 0.892, -0.398, 0.007), (0.450, 0.881, -0.370, 0.0)]
UPPER_LOOP = [(0.180, 1.520, -0.146, 0.016), (0.226, 1.443, -0.192, 0.022), (0.278, 1.401, -0.244, 0.023), (0.330, 1.370, -0.300, 0.017),
              (0.372, 1.345, -0.346, 0.011), (0.402, 1.314, -0.380, 0.014), (0.420, 1.284, -0.402, 0.019), (0.430, 1.250, -0.417, 0.020),
              (0.430, 1.215, -0.422, 0.016), (0.418, 1.182, -0.414, 0.010), (0.392, 1.158, -0.394, 0.0)]
INNER_LOOP = [(0.138, 1.560, -0.088, 0.012), (0.135, 1.490, -0.096, 0.015), (0.142, 1.425, -0.106, 0.016), (0.171, 1.360, -0.126, 0.016),
              (0.211, 1.302, -0.158, 0.016), (0.252, 1.248, -0.194, 0.016), (0.298, 1.204, -0.238, 0.016), (0.345, 1.172, -0.286, 0.015),
              (0.385, 1.140, -0.330, 0.011), (0.405, 1.105, -0.354, 0.0)]
TIP_OUT = [(0.410, 0.925, -0.324, 0.022), (0.405, 0.880, -0.306, 0.017), (0.409, 0.850, -0.308, 0.011), (0.425, 0.834, -0.326, 0.008), (0.450, 0.836, -0.358, 0.0)]
TIP_LOW = [(0.398, 0.880, -0.298, 0.020), (0.407, 0.834, -0.298, 0.014), (0.428, 0.810, -0.316, 0.009), (0.455, 0.803, -0.342, 0.006), (0.481, 0.820, -0.374, 0.0)]
# Clumps of the far side of the tail, seen from behind.
BACK_MAIN = [(0.158, 1.570, -0.132, 0.030), (0.186, 1.480, -0.170, 0.055), (0.242, 1.385, -0.234, 0.072), (0.308, 1.295, -0.306, 0.082),
             (0.374, 1.213, -0.368, 0.086), (0.418, 1.130, -0.412, 0.076), (0.436, 1.050, -0.428, 0.062), (0.425, 0.982, -0.412, 0.048),
             (0.400, 0.926, -0.376, 0.034), (0.385, 0.880, -0.350, 0.022), (0.392, 0.843, -0.348, 0.013), (0.415, 0.822, -0.368, 0.0)]
BACK_INNER = [(0.150, 1.570, -0.114, 0.025), (0.165, 1.480, -0.146, 0.045), (0.204, 1.395, -0.194, 0.056), (0.260, 1.315, -0.256, 0.060),
              (0.320, 1.238, -0.314, 0.058), (0.366, 1.160, -0.358, 0.048), (0.388, 1.085, -0.380, 0.036), (0.382, 1.030, -0.372, 0.025),
              (0.362, 0.994, -0.346, 0.015), (0.336, 0.982, -0.314, 0.0)]
BACK_OUTER = [(0.200, 1.470, -0.186, 0.035), (0.275, 1.370, -0.264, 0.045), (0.350, 1.285, -0.342, 0.050), (0.420, 1.208, -0.408, 0.046),
              (0.463, 1.132, -0.446, 0.035), (0.480, 1.062, -0.460, 0.026), (0.478, 1.005, -0.454, 0.018), (0.462, 0.968, -0.434, 0.011), (0.438, 0.952, -0.406, 0.0)]

# keys, segments, face, tone, chain, colour shift, share of lilac, push to the front
CLUMPS = [
    (MAIN, 30, 1, 0.00, 2, 0.000, 1.0, 0.000),
    (MAIN_INNER, 26, 1, 0.10, 2, 0.006, 1.0, -0.013),
    (INNER_CURL, 24, 1, 0.16, 4, 0.010, 0.0, 0.004),
    (INNER_HOOK, 24, 1, 0.45, 3, 0.020, 1.0, -0.014),
    (OUTER_CURL, 25, 1, 0.00, 1, -0.020, 0.35, 0.006),
    (OUTER_FALL, 21, 1, 0.14, 2, 0.000, 1.0, 0.000),
    (UPPER_LOOP, 18, 1, 0.35, 1, 0.100, 0.0, 0.000),
    (INNER_LOOP, 16, 1, 0.45, 4, 0.060, 0.0, 0.000),
    (TIP_OUT, 8, 1, 0.12, 2, 0.000, 1.0, 0.000),
    (TIP_LOW, 9, 1, 0.20, 2, 0.000, 1.0, 0.000),
    (BACK_MAIN, 24, -1, 0.06, 2, 0.000, 1.0, -0.018),
    (BACK_INNER, 20, -1, 0.22, 3, 0.010, 1.0, 0.002),
    (BACK_OUTER, 18, -1, 0.16, 1, 0.000, 0.8, 0.000),
]


# Ink strokes on the hair: (x, y) keys in the front view and width.
FRONT_STROKES = [
    ([(0.165, 1.470), (0.186, 1.410), (0.222, 1.350), (0.270, 1.290), (0.312, 1.238)], 0.0026),
    ([(0.228, 1.392), (0.256, 1.345), (0.288, 1.300), (0.318, 1.262)], 0.0020),
    ([(0.296, 1.300), (0.338, 1.248), (0.374, 1.198), (0.402, 1.142), (0.416, 1.080)], 0.0024),
    ([(0.338, 1.296), (0.376, 1.250), (0.404, 1.200), (0.420, 1.150), (0.425, 1.092)], 0.0026),
    ([(0.424, 1.208), (0.441, 1.158), (0.447, 1.104), (0.440, 1.045), (0.422, 1.000), (0.402, 0.965)], 0.0026),
    ([(0.490, 1.080), (0.4915, 1.040), (0.489, 0.998)], 0.0024),
    ([(0.450, 0.970), (0.436, 0.938), (0.424, 0.905), (0.418, 0.870)], 0.0024),
    ([(0.402, 0.955), (0.387, 0.925), (0.381, 0.890)], 0.0020),
]
BACK_STROKES = [
    ([(0.180, 1.460), (0.215, 1.395), (0.265, 1.325), (0.318, 1.262)], 0.0026),
    ([(0.235, 1.420), (0.290, 1.345), (0.345, 1.275), (0.390, 1.210), (0.420, 1.140)], 0.0026),
    ([(0.342, 1.250), (0.382, 1.190), (0.410, 1.120), (0.416, 1.045), (0.402, 0.985)], 0.0026),
    ([(0.420, 1.190), (0.440, 1.130), (0.449, 1.065), (0.442, 1.000), (0.420, 0.940)], 0.0024),
]


def _front_of(parts, p, face=1):
    """Depth of the outermost hair at the front coordinates of `p`, along the diagonal that faces the
    viewer (`face` = 1) or the opposite one."""
    N, A = unit([1.0, 0.0, 1.0]) * face, unit([1.0, 0.0, -1.0])
    v = np.concatenate([q.v[q.tri] for q in parts])
    x, y, h = v @ A - p @ A, v[..., 1] - p[1], v @ N
    k = [x[:, (i + 1) % 3] * y[:, (i + 2) % 3] - x[:, (i + 2) % 3] * y[:, (i + 1) % 3] for i in range(3)]
    area = sum(k)
    k = np.stack(k, 1) / np.where(np.abs(area) < 1e-12, np.inf, area)[:, None]
    inside = (k > 0).all(1)
    return (k * h).sum(1)[inside].max() if inside.any() else p @ N


def _strokes(hair):
    """Thin strips laid on the locks: the inner lines of the drawing."""
    N = unit([1.0, 0.0, 1.0])
    out = []
    for face, lines in ((1, FRONT_STROKES), (-1, BACK_STROKES)):
        for keys, width in lines:
            k = np.asarray(keys)
            p, _ = follow(np.column_stack([k, 0.06 - k[:, 0]]), 5 * len(k) - 4)
            s = np.linspace(0, 1, len(p))
            e = unit(across(p, np.ones(len(p))))
            half = np.sin(np.pi * s ** 0.8) ** 0.7 * width / 2
            rows = [p + e * (half * x * 1.2)[:, None] for x in (-1, 1)]
            h = np.maximum(*[[_front_of(hair, q, face) for q in r] for r in rows])
            # Glide over the steps between locks.
            h = np.maximum(h, np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid"))
            rows = [r + np.outer(face * (h + 0.0012) - r @ N, N) for r in rows]
            q = Part(np.stack(rows, 1).reshape(-1, 3), grid_tris(len(p), 2), None, mat="hair_main", outline=0.0)
            q.n = np.repeat(unit(np.broadcast_to(N * face, p.shape) + 0.3 * e), 2, 0)
            f = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
            flip = (f @ N) * face < 0
            q.tri[flip] = q.tri[flip][:, ::-1]
            q.tri = q.tri[np.linalg.norm(f, axis=1) > 1e-12]
            q.uv = np.column_stack([np.full(len(q.v), 0.5), np.repeat(s, 2)])
            c = tail_color()(p, s)
            q.rgb = np.repeat(c * LINE, 2, 0)
            q.path = p
            out.append(q)
    return out


def _tails(ctx):
    out = []
    root = KNOT + [0, 0.004, 0]
    strands = {1: OUTER_CURL, 2: MAIN, 3: INNER_HOOK, 4: INNER_CURL}
    count = {1: 7, 2: 8, 3: 8, 4: 6}
    names, paths = {}, {}
    for k, keys in strands.items():
        q = np.asarray(keys, float)[:, :3]
        q = q[q[:, 1] < 1.545]
        paths[k] = catmull(np.vstack([root, q]), 120)
    for side, sg in (("l", 1), ("r", -1)):
        for k, path in paths.items():
            names[side, k] = add_chain(ctx, f"spring_hair_tail_{side}_{k}", "Head", resample(path, count[k] + 1) * [sg, 1, 1])

    def along(path, chain):
        """Chain position of every station of a clump, never running backwards."""
        d = np.linalg.norm(path[:, None] - paths[chain][None], axis=2)
        return np.maximum.accumulate(d.argmin(1) / 119)

    hair = [(clump(np.asarray(keys) + [push / 2, 0, push / 2, 0], seg, tail_color(shift, lilac), face, tone, v0=0.19 * i), chain)
            for i, (keys, seg, face, tone, chain, shift, lilac, push) in enumerate(CLUMPS)]
    hair += [(q, 2) for q in _strokes([q for q, _ in hair])]
    for q, chain in hair:
        m = len(q.v) // len(q.path)
        own, main = np.repeat(along(q.path, chain), m), np.repeat(along(q.path, 2), m)
        # Every clump starts on the main chain and gradually takes its own.
        k = smoothstep(0.12, 0.45, main) if chain != 2 else np.ones(len(q.v))
        for side, z in (("l", q), ("r", q.mirrored())):
            w = {b: x * k for b, x in chain_weights(names[side, chain], own).items()}
            for b, x in chain_weights(names[side, 2], main).items():
                w[b] = w.get(b, 0) + x * (1 - k)
            out.append(z.blend(w))
    return out


# --- ribbons -------------------------------------------------------------------------------------


def band(p, side, colors, fork=0.0, thick=0.0007, outline=0.8):
    """Thin ribbon with both faces from stations and half width vectors; `colors(s)` gives the front
    and the back colour and `fork` cuts a swallow tail into the end."""
    k = len(p)
    s = np.linspace(0, 1, k)
    tan = unit(np.gradient(p, axis=0))
    e = unit(side)
    n = unit(np.cross(tan, e))
    x = np.array([-1.0, 0.0, 1.0])
    g = p[:, None] + side[:, None] * x[None, :, None]
    if fork:
        g[-1, 1] -= tan[-1] * fork
    cols = [colors(q) for q in s]
    out = []
    for f, sg in enumerate((1, -1)):
        q = Part((g + n[:, None] * thick * sg).reshape(-1, 3), grid_tris(k, 3), None, mat="cloth_ribbon")
        # Normals lean outwards at the borders so that the ink hull shows past them.
        q.n = unit(n[:, None] * sg + e[:, None] * (0.9 * x)[None, :, None]).reshape(-1, 3)
        t = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
        flip = (t * np.repeat(n * sg, 3, 0)[q.tri[:, 0]]).sum(1) < 0
        q.tri[flip] = q.tri[flip][:, ::-1]
        q.tri = q.tri[np.linalg.norm(t, axis=1) > 1e-12]
        q.rgb = (np.stack([c[f] for c in cols])[:, None] * np.array([0.92, 1.0, 0.92])[None, :, None]).reshape(-1, 3)
        q.outline = np.full(len(q.v), outline)
        q.s = np.repeat(s, 3)
        out.append(q)
    return out


STREAMERS = [
    # Long one, with a turn in the middle; (x, y, z, width).
    ([(0.150, 1.560, -0.112, 0.010), (0.178, 1.518, -0.146, 0.012), (0.212, 1.492, -0.186, 0.014), (0.248, 1.477, -0.226, 0.010), (0.278, 1.470, -0.256, 0.007),
      (0.303, 1.457, -0.280, 0.016), (0.322, 1.438, -0.298, 0.022), (0.333, 1.416, -0.310, 0.027)], 18, (0.0, 0.62)),
    # Upper one that floats outwards.
    ([(0.152, 1.562, -0.114, 0.010), (0.178, 1.532, -0.146, 0.012), (0.206, 1.514, -0.182, 0.010), (0.238, 1.507, -0.216, 0.007), (0.270, 1.512, -0.250, 0.009),
      (0.300, 1.510, -0.282, 0.014), (0.326, 1.500, -0.308, 0.017)], 16, (0.0, 0.55)),
]


def _ribbons(ctx):
    out, names = [], {}
    path = catmull([KNOT, (0.180, 1.522, -0.148), (0.224, 1.496, -0.200), (0.268, 1.488, -0.246), (0.305, 1.474, -0.284), (0.330, 1.448, -0.310)], 60)
    for side, sg in (("l", 1), ("r", -1)):
        names[side] = add_chain(ctx, f"spring_ribbon_{side}", "Head", resample(path, 6) * [sg, 1, 1])
    for keys, seg, turn in STREAMERS:
        p, w = follow(keys, seg + 1)

        def color(s, turn=turn):
            k = float(smoothstep(turn[1] - 0.06, turn[1] + 0.06, s))
            return lerp(lerp(RIB_LIGHT, RIB, float(smoothstep(0.0, 0.3, s))), lerp(RIB_DARK, RIB, float(smoothstep(turn[1], 1, s))), k), RIB_DARK

        for q in band(p, across(p, w[:, 0]), color, fork=0.013):
            t = q.s
            for side, z in (("l", q), ("r", q.mirrored())):
                out.append(along_chain(z, names[side], t, smoothstep(0.0, 0.20, t)))
    # Bow: an outer and an inner loop towards the outside and a smaller pair behind.
    N, U = unit([1.0, 0.0, 1.0]), np.array([0, 1.0, 0])
    ring = np.array([(0.0, 0.0), (0.024, 0.0010), (0.052, -0.0060), (0.072, -0.0170), (0.0740, -0.0290), (0.060, -0.0350), (0.034, -0.0230), (0.004, -0.0060)])
    loops = [  # outward direction, size, width, tilt of the width, colours (outside, inside), push to the front
        ([0.707, 0.0, -0.707], 1.42, 0.0250, 0.75, (RIB, RIB_DARK), 0.0),
        ([0.707, 0.02, -0.707], 1.08, 0.0190, 0.75, (RIB_LIGHT, RIB), 0.0),
        ([-0.45, 0.02, -0.90], 1.05, 0.0220, 0.60, (RIB, RIB_DARK), -0.010),
    ]
    for d, size, width, tilt, cols, push in loops:
        d = unit(d)
        c = catmull(np.column_stack([ring, np.zeros(len(ring))]), 23)
        p = KNOT + N * push + np.outer(c[:, 0] * size, d) + np.outer(c[:, 1] * size * 0.86, U)
        s = np.linspace(0, 1, len(p))
        out_dir = unit(np.cross(d, U)) * -1.0
        out_dir *= np.sign(out_dir @ N) if abs(out_dir @ N) > 1e-6 else 1.0
        wd = width * (0.40 + 0.60 * np.sin(np.pi * s) ** 0.6) / 2
        for q in band(p, unit(out_dir + U * tilt) * wd[:, None], lambda x, cols=cols: cols):
            out += [q, q.mirrored()]
    # Knot at the back and the last scales of the plait over the root at the front.
    q = KNOT - N * 0.021
    k = clump([(*(q + [0, 0.014, 0.003]), 0.013), (*(q + [0, 0.002, -0.003]), 0.017), (*(q + [0, -0.012, 0.002]), 0.011)], 4, RIB_LIGHT, -1, thick=0.6, mat="cloth_ribbon", outline=0.8)
    out += [k, k.mirrored()]
    q = KNOT + N * 0.014
    for i, (x, y) in enumerate(((-0.013, -0.018), (0.014, -0.017), (0.001, -0.026))):
        t = np.array([x, 0, -x])
        k = clump([(*(q + t * 0.3 + [0, 0.018, 0]), 0.012), (*(q + t * 0.8 + [0, 0.004, 0]), 0.019), (*(q + t + [0, y * 0.6, 0]), 0.013), (*(q + t + [0, y, -0.003]), 0.0)], 5, WHITE, thick=0.5, v0=0.3 * i)
        out += [k, k.mirrored()]
    return out


# --- link braids ---------------------------------------------------------------------------------


def _braids(ctx, hair):
    """A delicate chain of open links that ends in a crystal, lying on the front of the tail."""
    N = unit([1.0, 0.0, 1.0])
    path = catmull([(0.152, 1.553, -0.110), (0.157, 1.515, -0.116), (0.167, 1.480, -0.127), (0.181, 1.448, -0.141), (0.199, 1.414, -0.157), (0.222, 1.376, -0.180)], 60)
    # Rest it on the locks: highest point nearby, then smooth.
    h = np.array([_front_of(hair, q) for q in path[::3]])
    h = np.array([h[max(0, i - 1):i + 2].max() for i in range(len(h))])
    for _ in range(3):
        h = np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid")
    path = path[::3] + np.outer(h + 0.0030 - path[::3] @ N, N)
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    at = lambda x: np.column_stack([np.interp(x, run, path[:, i]) for i in range(3)])
    m = 8
    q = at(np.linspace(0, run[-1] - 0.0460, 2 * m + 1))
    parts = []
    for i in range(m):
        c, d = q[2 * i + 1], unit(q[2 * i + 2] - q[2 * i])
        size = 1.08 * np.linalg.norm(q[2 * i + 2] - q[2 * i])
        parts += [place(e, c, N, -d) for e in open_link(0.0104, size, 0.0014, ctx.plain, stone=i in (5, 7))]
    d = unit(path[-1] - q[-1])
    c = q[-1] + d * 0.0225
    o = np.array([(0, 0.0230), (-0.0088, 0.0040), (0, -0.0250), (0.0088, 0.0040)])
    parts += [place(gem(o, 0.0045, table=0.18), c, N, -d), place(gem(o * [-1, 1], 0.0045, table=0.18), c, -N, -d)]
    out = []
    for e in parts:
        y = e.v[:, 1]
        t = np.clip((1.570 - y) / (1.570 - 0.990), 0, 1)
        free = smoothstep(1.560, 1.530, y)
        for side, z in (("l", e), ("r", e.mirrored())):
            out.append(along_chain(z, [f"spring_hair_tail_{side}_4_{i}" for i in range(1, 7)], t, free))
    return out


# --- winged ornament -----------------------------------------------------------------------------

# Feathers from the quill to the tip: (x, y, z) stations and width. x comes from the front figure.
REAR = [
    ([(0.1090, 1.6040, -0.0030), (0.1070, 1.6300, -0.0090), (0.1140, 1.6570, -0.0280), (0.1280, 1.6880, -0.0540), (0.1385, 1.7220, -0.0750), (0.1390, 1.7600, -0.0840)], 0.0350, 0.0),
    ([(0.1110, 1.6050, -0.0110), (0.1220, 1.6300, -0.0280), (0.1360, 1.6570, -0.0480), (0.1480, 1.6860, -0.0690), (0.1550, 1.7130, -0.0860)], 0.0250, 0.0010),
    ([(0.1120, 1.6000, -0.0140), (0.1230, 1.6180, -0.0270), (0.1390, 1.6420, -0.0450), (0.1550, 1.6720, -0.0620)], 0.0215, 0.0020),
    ([(0.1130, 1.5940, -0.0160), (0.1230, 1.6050, -0.0280), (0.1360, 1.6180, -0.0390), (0.1480, 1.6340, -0.0500)], 0.0180, 0.0030),
    ([(0.1130, 1.5880, -0.0180), (0.1220, 1.5930, -0.0290), (0.1300, 1.5990, -0.0370), (0.1385, 1.6080, -0.0460)], 0.0150, 0.0040),
    ([(0.1130, 1.5820, -0.0200), (0.1190, 1.5840, -0.0280), (0.1270, 1.5890, -0.0390)], 0.0125, 0.0050),
    # Short leaves around the tall gem.
    ([(0.1130, 1.6040, -0.0120), (0.1160, 1.6250, -0.0190), (0.1230, 1.6460, -0.0270), (0.1310, 1.6660, -0.0350)], 0.0165, 0.0058),
    ([(0.1140, 1.6000, -0.0180), (0.1190, 1.6150, -0.0290), (0.1250, 1.6280, -0.0370), (0.1320, 1.6410, -0.0410)], 0.0150, 0.0066),
]
# Fan of leaves over the temple: (azimuth in degrees from the front, height) of quill and tip, width, lift.
LEAVES = [
    ((99, 1.6010), (82, 1.6500), 0.0150, 0.0000),
    ((99, 1.5985), (71, 1.6535), 0.0165, 0.0012),
    ((99, 1.5955), (52, 1.6485), 0.0185, 0.0024),
    ((99, 1.5920), (58, 1.6260), 0.0170, 0.0038),
    ((99, 1.5885), (62, 1.6080), 0.0160, 0.0052),
    ((99, 1.5850), (68, 1.5915), 0.0150, 0.0066),
    ((99, 1.5815), (75, 1.5760), 0.0135, 0.0080),
]
GEM = np.array([0.1170, 1.5735, -0.0150])


def _over_hair(p, lift):
    """Moves points that sink into the combed hair out to `lift` above it."""
    d = p - HC
    q = scalp(np.degrees(np.arctan2(d[:, 0], d[:, 2])), np.minimum(p[:, 1], 1.70), lift) - HC
    r, reach = np.hypot(d[:, 0], d[:, 2]), np.hypot(q[:, 0], q[:, 2])
    k = np.maximum(reach - r, 0) * smoothstep(1.715, 1.690, p[:, 1])
    return p + np.column_stack([d[:, 0], 0 * r, d[:, 2]]) * (k / np.maximum(r, 1e-6))[:, None]


def _ornament(ctx):
    out = []
    n, ahead = unit([0.92, 0.0, 0.39]), unit([0.60, 0.28, 0.75])
    ctx.wing = ctx.armor.rect("wing_blade", 0.080, 0.024, paint_blade)

    k = np.linspace(0, 1, 9)
    for quill, tip, width, lift in LEAVES:
        # Slightly bowed, resting on the side locks and lifting towards the tip.
        th, y = lerp(quill[0], tip[0], k), lerp(quill[1], tip[1], k) + 0.0030 * np.sin(np.pi * k)
        a = np.radians(th)
        p = scalp(th, y, 0.0075 + lift * (1 - 0.6 * k) + 0.0040 * k)
        out.append(blade(p, np.column_stack([np.sin(a), 0 * a + 0.05, np.cos(a)]), width, 0.0024, ctx.wing, root=0.34, belly=0.60))
    for keys, width, lift in REAR:
        p = catmull(keys, 13 if width > 0.03 else 9)
        q = blade(p, n, width, 0.0026, ctx.wing)
        # Feathers rest on the bun instead of cutting into it.
        d = q.v - BUN
        reach = BUN_R + 0.0085 + lift
        b = d @ ahead
        gap = np.maximum(reach ** 2 - (d ** 2).sum(1), 0)
        q.v = _over_hair(q.v + np.outer(np.sqrt(b ** 2 + gap) - b, ahead) + n * lift, 0.0050 + lift)
        out.append(q)
    # Gems: a tall diamond over a small oval, both in one thin frame.
    fwd = unit(np.array([0, 0, 1.0]) - n[2] * n)
    up = np.array([0, 1.0, 0])
    face = GEM + n * 0.0140
    a = np.linspace(0, 2 * np.pi, 15)[:-1]
    oval = np.column_stack([np.sin(a) * 0.0066, np.cos(a) * 0.0088])
    out += _framed(ctx, oval, face, n, up, 0.0040, 1.55)
    tall = np.array([(0, 0.0250), (0.0040, 0.0130), (0.0060, 0.0010), (0.0042, -0.0110), (0, -0.0190), (-0.0042, -0.0110), (-0.0060, 0.0010), (-0.0040, 0.0130)])
    out += _framed(ctx, tall, face + up * 0.0340 - fwd * 0.0020, n, up, 0.0048, 1.42)
    return out


def _framed(ctx, outline, c, n, up, height, rim):
    """Crystal on a silver plate with a thin raised gold edge."""
    fwd = np.cross(up, n)
    at = lambda o, h: c + np.outer(o[:, 0], fwd) + np.outer(o[:, 1], up) + n * h
    m = len(outline)
    k = [(rim, -0.0060), (rim, 0.0004), (1.0, 0.0012)]
    g = np.stack([at(outline * s, h) for s, h in k], 1)
    plate = Part(g.reshape(-1, 3), grid_tris(m, len(k), False, True), np.full((m * len(k), 2), 0.5), rect=ctx.plain, angle=30, outline=0.8)
    f = np.cross(plate.v[plate.tri[:, 1]] - plate.v[plate.tri[:, 0]], plate.v[plate.tri[:, 2]] - plate.v[plate.tri[:, 0]])
    if (f * (plate.v[plate.tri].mean(1) - c + n * 0.004)).sum() < 0:
        plate.tri = plate.tri[:, ::-1]
    stone = place(gem(outline[::-1], height, table=0.38), c, n, up)
    edge = at(outline * (rim * 0.5 + 0.5), 0.0012)
    line = sweep(edge, np.broadcast_to(n, edge.shape), [(-0.0009, -0.0004), (0, 0.0009), (0.0009, -0.0004)], closed=True, rect=ctx.gold, uv=(0.5, 0.5), outline=0.0)
    return [plate, stone, line]
