"""What the head wears: braided buns, twin tails, ribbons, link braids and the winged ornaments.

Positions are read from the design sheet: x and y from the front figure, z from the profile. The
sheet draws each tail with the same outline in both views, so it lies on the diagonal plane that
runs outwards and backwards. Long pieces are skinned to `spring_*` chains."""

import numpy as np

from kit.geo import (
    Part,
    catmull,
    curve,
    finalize,
    gem,
    grid_tris,
    lerp,
    lin,
    place,
    resample,
    rhombus,
    smoothstep,
    sweep,
    tube_profile,
    unit,
)
from kit.ornament import blade, paint_blade

from .hair import add_chain, along_chain, chain_weights, outside, scalp, scalp_normal

BUN = np.array([0.1240, 1.6395, -0.0975])
BUN_R = 0.0565
KNOT = np.array([0.1475, 1.5640, -0.1070])

WHITE, SHADE = lin("#F7F6FB"), lin("#C6C4DA")
SKY, LILAC, TIP = lin("#B4E4F2"), lin("#E0CAEF"), lin("#D9C2EE")
GREY, GREY_TIP = lin("#C9C8DA"), lin("#D2BEE2")
INK, CONTOUR = lin("#77748C"), lin("#8E8BA6")
LINE = lin("#8F8CA6")
RIB, RIB_DARK, RIB_LIGHT = lin("#C8C9F5"), lin("#A9ACE2"), lin("#DFE1FA")
LINING = lin("#CED2D6")
IVORY = lin("#FBF5EA")


def build(ctx):
    tails = _tails(ctx)
    out = _buns() + tails + _ribbons(ctx, tails) + _braids(ctx, tails) + _ornaments(ctx)
    for p in out:
        if not p.w:
            p.rigid("Head")
    ctx.model.add(*out)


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


def across(p, w, roll=1):
    """Half width vectors of a flat piece. `roll` = 1 lies on the diagonal plane of the tail and -1 stands
    across it: both show the width `w` from the front and in profile. 0 is a sagittal lock: wide in
    profile, narrow from the front. The last two give the tail its depth."""
    t = np.gradient(p, axis=0)
    if roll == 0:
        a = unit(np.column_stack([0 * t[:, 0], t[:, 2], -t[:, 1]]))
    else:
        a = unit(np.column_stack([-t[:, 1], t[:, 0]]))
        a = np.column_stack([a[:, 0], a[:, 1], -roll * a[:, 0]])
    return a * (np.asarray(w) / 2)[:, None]


def clump(keys, nseg, color, face=1, tone=0.0, thick=0.30, flat=0.5, v0=0.0, mat="hair_main", outline=1.0, uvk=2.2, roll=1):
    """Tapered lens-shaped lock along (x, y, z, width) keys. `face` = 1 bulges to the outer front, -1
    to the back of the tail; `tone` paints it towards the shade colour."""
    p, w = follow(keys, nseg + 1)
    w = np.maximum(w[:, 0], 0)
    w[-1] = 0
    if keys[0][1] < 1.55:
        # Born inside the mass: no blunt end.
        w = w * smoothstep(-0.02, 0.22, np.linspace(0, 1, nseg + 1))
    side = across(p, w, roll)
    half = np.linalg.norm(side, axis=1)
    tan = unit(np.gradient(p, axis=0))
    e = unit(np.where(half[:, None] > 1e-6, side, across(p, np.ones(len(p)), roll)))
    n = unit(np.cross(tan, e))
    n *= np.sign(n @ np.array([0.7 * roll, 0.05, 0.7] if roll else [1.0, 0.0, 0.2]) + 1e-9)[:, None] * face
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
    wing = unit([0.46, 0.50, 0.73])

    def at(lon, col):
        return np.sin(col)[..., None] * (np.cos(lon)[..., None] * sd + np.sin(lon)[..., None] * up) + np.cos(col)[..., None] * ax

    out = []
    nu, nv = 14, 8
    lon, col = np.meshgrid(np.linspace(0, 2 * np.pi, nu, endpoint=False), np.linspace(0.06, np.pi - 0.06, nv), indexing="ij")
    d = at(lon, col)
    core = Part((BUN + d * BUN_R * 0.89).reshape(-1, 3), grid_tris(nu, nv, False, True), None, INK, mat="hair_main", outline=0.0)
    core.n = d.reshape(-1, 3)
    if (np.cross(core.v[core.tri[:, 1]] - core.v[core.tri[:, 0]], core.v[core.tri[:, 2]] - core.v[core.tri[:, 0]]) * core.n[core.tri[:, 0]]).sum() < 0:
        core.tri = core.tri[:, ::-1]
    # The part of the core inside the head is never seen.
    core.tri = core.tri[~_in_head(core.v, 0.004)[core.tri].all(1)]
    out.append(core)

    shape = curve([0, 0.18, 0.42, 0.68, 0.86, 1.0], [0.50, 0.90, 1.0, 0.80, 0.46, 0.0])

    def scale(lon0, col0, dlon, dcol, width, lift, seg=5, v0=0.0):
        s = np.linspace(0, 1, seg + 1) ** 0.92
        # The strand comes from the edge of the plait and swings into its direction.
        q = at(lon0 + dlon * s, col0 + dcol * s ** 0.75)
        flat = 1 - 0.11 * smoothstep(0.55, 0.95, q @ wing)
        p = BUN + q * (BUN_R * 0.90 * flat + 0.0020 * lift + 0.0100 * s)[:, None]
        if _in_head(p + q * 0.004, 0.0).all():
            return []
        tan = unit(np.gradient(p, axis=0))
        side = unit(np.cross(q, tan))
        n = unit(np.cross(tan, side))
        half = np.array([float(shape(x)) for x in s]) * width / 2
        # A narrow dark lip along both borders draws the line between the strands.
        sec = np.array([(-1.0, 0.0), (-0.80, 0.50), (-0.40, 0.88), (0.40, 0.88), (0.80, 0.50), (1.0, 0.0)])
        h = half * 0.24
        g = p[:, None] + side[:, None] * (sec[None, :, :1] * half[:, None, None]) + n[:, None] * (sec[None, :, 1:] * h[:, None, None])
        ang = np.array([(-0.93, 0.36), (-0.75, 0.66), (-0.36, 0.93), (0.36, 0.93), (0.75, 0.66), (0.93, 0.36)])
        w = Part(g.reshape(-1, 3), grid_tris(seg + 1, 6), None, mat="hair_main")
        w.n = unit(side[:, None] * ang[None, :, :1] + n[:, None] * ang[None, :, 1:]).reshape(-1, 3)
        f = np.cross(w.v[w.tri[:, 1]] - w.v[w.tri[:, 0]], w.v[w.tri[:, 2]] - w.v[w.tri[:, 0]])
        flip = (f * w.n[w.tri].mean(1)).sum(1) < 0
        w.tri[flip] = w.tri[flip][:, ::-1]
        w.tri = w.tri[np.linalg.norm(f, axis=1) > 1e-12]
        u = 0.5 + sec[None, :, 0] * half[:, None] * 5.0 + v0
        w.uv = np.stack([u, np.broadcast_to(s[:, None] * 0.05 + v0, u.shape)], -1).reshape(-1, 2)
        # Darker where it leaves from under its neighbour.
        dark = np.clip(np.array([0.3, 0.1, 0.0, 0.0, 0.1, 0.3])[None] + (0.90 * smoothstep(0.50, 0.10, s))[:, None], 0, 1)
        c = lerp(WHITE, SHADE * 0.88, dark[..., None])
        lip = np.array([1.0, 0, 0, 0, 0, 1.0])
        w.rgb = lerp(c, INK * 0.35, lip[None, :, None]).reshape(-1, 3)
        w.outline = np.repeat(0.85 * np.clip(half / 0.004, 0, 1) ** 0.6, 6)
        return [w]

    D = np.radians
    k = 0
    for col0, half_band, n in ((92, 20, 10), (52, 20, 8), (131, 19, 8), (163, 13, 4)):
        pitch = 2 * np.pi / n
        r = np.sin(D(col0)) * BUN_R
        for i in range(n):
            for sg in (1, -1):
                lon0 = pitch * (i + (0.5 if sg < 0 else 0.0))
                edge = D(col0) + sg * D(half_band)
                out += scale(lon0, edge, pitch * 1.42, -sg * D(half_band * 0.98), min(0.98 * pitch * r, 0.034), 0.2 * sg, v0=0.13 * k)
                k += 1
    # Heart of the coil.
    for i in range(5):
        out += scale(2 * np.pi * i / 5, D(37), 0.80, D(-31), 0.0310, 1.0, v0=0.17 * i)
    out += scale(0.6, D(17), 0.0, D(-38), 0.0220, 1.8, v0=0.4)
    return out + [p.mirrored() for p in out]


def _in_head(p, depth):
    """True where the hair volume covers the points by more than `depth`."""
    return np.linalg.norm(outside(p, -depth) - p, axis=1) > 1e-6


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
MAIN = [(0.1580, 1.5720, -0.1100, 0.027), (0.1875, 1.5012, -0.1465, 0.045), (0.2245, 1.4229, -0.1890, 0.052), (0.2780, 1.3450, -0.2380, 0.057),
        (0.3424, 1.2751, -0.2904, 0.067), (0.4028, 1.2020, -0.3388, 0.075), (0.4446, 1.1238, -0.3736, 0.071), (0.4650, 1.0405, -0.3900, 0.067),
        (0.4440, 0.9697, -0.3700, 0.064), (0.4070, 0.9163, -0.3300, 0.046), (0.3920, 0.8720, -0.3040, 0.036), (0.3970, 0.8300, -0.3010, 0.026),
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
              (0.435, 1.226, -0.377, 0.036), (0.478, 1.192, -0.414, 0.031), (0.514, 1.157, -0.452, 0.028), (0.536, 1.117, -0.477, 0.025),
              (0.548, 1.075, -0.489, 0.023), (0.549, 1.035, -0.491, 0.021), (0.538, 1.008, -0.477, 0.017), (0.516, 0.994, -0.449, 0.011),
              (0.488, 0.992, -0.405, 0.000)]
OUTER_FALL = [(0.205, 1.470, -0.172, 0.030), (0.280, 1.365, -0.246, 0.040), (0.360, 1.275, -0.322, 0.046), (0.430, 1.202, -0.382, 0.046),
              (0.472, 1.132, -0.416, 0.035), (0.494, 1.062, -0.432, 0.025), (0.505, 0.998, -0.438, 0.019), (0.503, 0.948, -0.434, 0.015),
              (0.490, 0.914, -0.420, 0.011), (0.472, 0.892, -0.398, 0.007), (0.450, 0.881, -0.370, 0.0)]
UPPER_LOOP = [(0.176, 1.520, -0.138, 0.016), (0.214, 1.446, -0.178, 0.020), (0.262, 1.401, -0.224, 0.020), (0.322, 1.368, -0.288, 0.016),
              (0.372, 1.345, -0.346, 0.011), (0.402, 1.314, -0.380, 0.014), (0.420, 1.284, -0.402, 0.019), (0.430, 1.250, -0.417, 0.020),
              (0.430, 1.215, -0.422, 0.016), (0.418, 1.182, -0.414, 0.010), (0.392, 1.158, -0.394, 0.0)]
INNER_LOOP = [(0.138, 1.560, -0.088, 0.012), (0.135, 1.490, -0.096, 0.015), (0.142, 1.425, -0.106, 0.016), (0.171, 1.360, -0.126, 0.016),
              (0.211, 1.302, -0.158, 0.016), (0.252, 1.248, -0.194, 0.016), (0.298, 1.204, -0.238, 0.016), (0.345, 1.172, -0.286, 0.015),
              (0.385, 1.140, -0.330, 0.011), (0.405, 1.105, -0.354, 0.0)]
TIP_OUT = [(0.410, 0.925, -0.324, 0.022), (0.405, 0.880, -0.306, 0.017), (0.409, 0.850, -0.308, 0.011), (0.425, 0.834, -0.326, 0.008), (0.450, 0.836, -0.358, 0.0)]
TIP_LOW = [(0.398, 0.880, -0.298, 0.020), (0.407, 0.834, -0.298, 0.014), (0.428, 0.810, -0.316, 0.009), (0.455, 0.803, -0.342, 0.006), (0.481, 0.820, -0.374, 0.0)]
# Clumps of the far side of the tail, seen from behind.
BACK_MAIN = [(0.158, 1.570, -0.132, 0.030), (0.186, 1.480, -0.170, 0.055), (0.242, 1.385, -0.234, 0.072), (0.308, 1.295, -0.306, 0.082),
             (0.374, 1.213, -0.368, 0.086), (0.418, 1.130, -0.412, 0.076), (0.436, 1.050, -0.428, 0.062), (0.422, 0.982, -0.392, 0.046),
             (0.394, 0.926, -0.340, 0.032), (0.383, 0.880, -0.316, 0.021), (0.391, 0.843, -0.314, 0.013), (0.415, 0.822, -0.336, 0.0)]
BACK_INNER = [(0.150, 1.570, -0.114, 0.025), (0.165, 1.480, -0.146, 0.045), (0.204, 1.395, -0.194, 0.056), (0.260, 1.315, -0.256, 0.060),
              (0.328, 1.238, -0.318, 0.056), (0.388, 1.160, -0.368, 0.046), (0.417, 1.085, -0.392, 0.036), (0.411, 1.030, -0.384, 0.026),
              (0.386, 0.990, -0.354, 0.016), (0.352, 0.972, -0.318, 0.0)]
BACK_OUTER = [(0.200, 1.470, -0.186, 0.035), (0.275, 1.370, -0.264, 0.045), (0.350, 1.285, -0.342, 0.050), (0.420, 1.208, -0.408, 0.046),
              (0.463, 1.132, -0.446, 0.035), (0.480, 1.062, -0.460, 0.026), (0.473, 1.005, -0.442, 0.018), (0.452, 0.972, -0.414, 0.011), (0.424, 0.956, -0.380, 0.0)]

# The shaded mass inside the tail. It follows the inner border of the main lock and reaches forward.
VEIL = [(0.146, 1.572, -0.100, 0.020), (0.146, 1.500, -0.108, 0.034), (0.166, 1.430, -0.126, 0.054), (0.210, 1.350, -0.154, 0.074),
        (0.266, 1.270, -0.190, 0.084), (0.330, 1.210, -0.218, 0.084), (0.386, 1.150, -0.241, 0.080), (0.417, 1.080, -0.254, 0.080),
        (0.422, 1.030, -0.248, 0.074), (0.405, 0.985, -0.230, 0.058), (0.385, 0.945, -0.208, 0.045), (0.375, 0.900, -0.197, 0.036),
        (0.376, 0.860, -0.202, 0.026), (0.388, 0.825, -0.218, 0.016), (0.410, 0.790, -0.250, 0.000)]
VEIL_TIP = [(0.412, 0.980, -0.232, 0.026), (0.394, 0.925, -0.213, 0.021), (0.388, 0.880, -0.211, 0.014), (0.395, 0.845, -0.222, 0.008), (0.410, 0.828, -0.240, 0.0)]
VEIL_FLICK = [(0.434, 1.075, -0.246, 0.020), (0.421, 1.035, -0.229, 0.025), (0.401, 1.003, -0.208, 0.020), (0.374, 0.985, -0.182, 0.013), (0.349, 0.980, -0.160, 0.008),
              (0.326, 0.989, -0.139, 0.0)]
FRONT_CURL = [(0.143, 1.500, -0.093, 0.014), (0.153, 1.420, -0.101, 0.016), (0.178, 1.350, -0.113, 0.017), (0.221, 1.285, -0.128, 0.016), (0.274, 1.225, -0.150, 0.016),
              (0.318, 1.172, -0.177, 0.016), (0.338, 1.130, -0.185, 0.015), (0.339, 1.095, -0.177, 0.012), (0.326, 1.068, -0.160, 0.008), (0.302, 1.050, -0.131, 0.0)]

# keys, segments, face, tone, chain, colour shift, share of lilac, push to the front, roll
CLUMPS = [
    (MAIN, 29, 1, 0.00, 2, 0.000, 1.0, 0.000, 1),
    (MAIN_INNER, 24, 1, 0.10, 2, 0.006, 1.0, -0.013, 1),
    (INNER_CURL, 22, 1, 0.16, 4, 0.010, 0.0, 0.004, 1),
    (INNER_HOOK, 22, 1, 0.45, 3, 0.020, 1.0, 0.004, -1),
    (OUTER_CURL, 23, 1, 0.00, 1, -0.020, 0.35, 0.006, 1),
    (OUTER_FALL, 19, 1, 0.14, 2, 0.000, 1.0, 0.000, -1),
    (UPPER_LOOP, 16, 1, 0.35, 1, 0.100, 0.0, 0.000, 1),
    (INNER_LOOP, 14, 1, 0.45, 4, 0.060, 0.0, 0.000, 1),
    (TIP_OUT, 7, 1, 0.12, 2, 0.000, 1.0, 0.000, 1),
    (TIP_LOW, 8, 1, 0.20, 2, 0.000, 1.0, 0.000, 1),
    (BACK_MAIN, 22, -1, 0.06, 2, 0.000, 1.0, -0.018, 1),
    (BACK_INNER, 18, -1, 0.22, 3, 0.010, 1.0, 0.002, 1),
    (BACK_OUTER, 16, -1, 0.16, 1, 0.000, 0.8, 0.000, -1),
    (VEIL, 24, 1, None, 3, 0.0, 1.0, 0.000, 0),
    (VEIL_TIP, 7, 1, None, 3, 0.0, 1.0, 0.000, 0),
    (VEIL_FLICK, 8, 1, None, 3, 0.0, 1.0, 0.000, -1),
    (FRONT_CURL, 16, 1, None, 4, 0.0, 0.0, 0.000, -1),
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


def shade_color(lilac):
    """Grey lavender of the inner mass, violet at the ends."""
    return lambda p, s: lerp(np.broadcast_to(GREY, (len(p), 3)), GREY_TIP, (lilac * smoothstep(1.070, 0.960, p[:, 1]))[:, None])


# Outer border of the mass in both drawings, without the loose strands: height, x and z.
BORDER = np.array([
    (1.60, 0.200, -0.150), (1.55, 0.206, -0.158), (1.50, 0.222, -0.176), (1.45, 0.240, -0.206), (1.40, 0.280, -0.237), (1.35, 0.312, -0.282), (1.30, 0.364, -0.322),
    (1.25, 0.430, -0.372), (1.20, 0.455, -0.392), (1.15, 0.480, -0.420), (1.10, 0.500, -0.434), (1.05, 0.512, -0.442), (1.00, 0.522, -0.450), (0.70, 0.60, -0.60)])


def _within(v, soft=0.016):
    """Presses the hair softly inside the drawn border."""
    k = BORDER[::-1]
    v = v.copy()
    for axis, col, sg in ((0, 1, 1), (2, 2, -1)):
        edge = np.interp(v[:, 1], k[:, 0], k[:, col]) * sg - soft
        d = np.maximum(v[:, axis] * sg - edge, 0)
        v[:, axis] -= sg * (d - soft * (1 - np.exp(-d / soft)))
    return v


def _rooted(keys, push):
    """Shifts a clump along the outer front diagonal; hair of the band starts inside the bun."""
    q = np.asarray(keys, float) + [push / 2, 0, push / 2, 0]
    if q[0, 1] > 1.55:
        x, _, z, w = q[0]
        q = np.vstack([[0.1450 + (x - 0.150) * 0.7, 1.6040, -0.1050 + (z + 0.112) * 0.7, w * 0.8], q])
    return q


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

    hair, flat = [], []
    for i, (keys, seg, face, tone, chain, shift, lilac, push, roll) in enumerate(CLUMPS):
        color = shade_color(lilac) if tone is None else tail_color(shift, lilac)
        q = clump(_rooted(keys, push), seg + (keys[0][1] > 1.55), color, face, tone or 0.0, v0=0.19 * i, roll=roll)
        if keys is not OUTER_CURL and keys is not UPPER_LOOP:
            q.v = _within(q.v)
        hair.append((q, chain))
        if roll > 0:
            flat.append(q)
    hair += [(q, 2) for q in _strokes(flat)]
    for q, chain in hair:
        m = len(q.v) // len(q.path)
        own, main = np.repeat(along(q.path, chain), m), np.repeat(along(q.path, 2), m)
        # Every clump starts on the main chain and gradually takes its own.
        k = smoothstep(0.12, 0.45, main) if chain != 2 else np.ones(len(q.v))
        for side, z in (("l", q), ("r", q.mirrored())):
            w = {b: x * k for b, x in chain_weights(names[side, chain], own).items()}
            for b, x in chain_weights(names[side, 2], main).items():
                w[b] = w.get(b, 0) + x * (1 - k)
            z.flat = any(q is f for f in flat)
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
    ([(0.1490, 1.5620, -0.1090, 0.007), (0.1760, 1.5240, -0.1420, 0.015), (0.2060, 1.4980, -0.1740, 0.016), (0.2400, 1.4830, -0.2050, 0.011),
      (0.2700, 1.4755, -0.2320, 0.006), (0.3000, 1.4620, -0.2580, 0.015), (0.3270, 1.4390, -0.2830, 0.021), (0.3440, 1.4120, -0.3030, 0.026)], 18, 0.55),
    # Upper one that floats outwards.
    ([(0.1500, 1.5630, -0.1090, 0.007), (0.1780, 1.5310, -0.1440, 0.013), (0.2050, 1.5130, -0.1790, 0.012), (0.2360, 1.5040, -0.2130, 0.007),
      (0.2680, 1.5090, -0.2460, 0.006), (0.3000, 1.5130, -0.2770, 0.012), (0.3260, 1.5060, -0.3000, 0.017)], 16, 0.62),
]


def _over(p, hair, clear, edges=()):
    """Lifts a path along the front diagonal until it rests on the hair, without steps."""
    N = unit([1.0, 0.0, 1.0])
    h = np.zeros(len(p))
    for q in (p, *edges):
        h = np.maximum(h, [_front_of(hair, x) - x @ N for x in q])
    h = np.where(h > 1e-6, h + clear, 0)
    h = np.maximum(h, np.maximum(np.r_[h[1:], 0], np.r_[0, h[:-1]]))
    for _ in range(4):
        h = np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid")
    return p + np.outer(h, N)


def _ribbons(ctx, hair):
    out, names = [], {}
    path = catmull([KNOT, (0.177, 1.527, -0.143), (0.222, 1.499, -0.192), (0.268, 1.490, -0.239), (0.308, 1.478, -0.275), (0.333, 1.452, -0.300)], 60)
    for side, sg in (("l", 1), ("r", -1)):
        names[side] = add_chain(ctx, f"spring_ribbon_{side}", "Head", resample(path, 6) * [sg, 1, 1])
    flat = [q for q in hair if getattr(q, "flat", False) and q.v[0, 0] > 0]
    for keys, seg, turn in STREAMERS:
        p, w = follow(keys, seg + 1)
        e = across(p, w[:, 0])
        p = _over(p, flat, 0.0020, (p + e, p - e))

        def color(s, turn=turn):
            k = float(smoothstep(turn - 0.05, turn + 0.05, s))
            return lerp(RIB, lerp(RIB_DARK, RIB, float(smoothstep(turn + 0.08, 0.95, s))), k), RIB_DARK

        for q in band(p, e, color, fork=0.013):
            t = q.s
            for side, z in (("l", q), ("r", q.mirrored())):
                out.append(along_chain(z, names[side], t, smoothstep(0.0, 0.20, t)))
    # Bow: one long loop per side seen from slightly below, so that its pale lining shows.
    N, A, U = unit([1.0, 0.0, 1.0]), unit([1.0, 0.0, -1.0]), np.array([0, 1.0, 0])
    ring = np.array([(0.0, 0.0), (0.030, -0.0045), (0.065, -0.0085), (0.095, -0.0135), (0.112, -0.0200), (0.1155, -0.0280), (0.104, -0.0350),
                     (0.078, -0.0350), (0.040, -0.0220), (0.004, -0.0050)])
    c = catmull(np.column_stack([ring, np.zeros(len(ring))]), 27)
    p = KNOT + np.outer(c[:, 0], A) + np.outer(c[:, 1], U)
    lift = _over(p, flat, 0.0060) - p
    # Both strands of the loop rise together.
    p = p + np.maximum(lift, lift[::-1])
    s = np.linspace(0, 1, len(p))
    half = 0.0135 * curve([0, 0.2, 0.45, 0.7, 1.0], [0.26, 0.66, 1.0, 0.78, 0.24])(s)
    # The far border lies higher and further out, so the outside shows on the fold and the lining below it.
    wide = unit(0.70 * N - 0.60 * U - np.outer(0.55 * np.sin(np.pi * s) ** 2, A))
    for q in band(p, wide * half[:, None], lambda x: (LINING, RIB)):
        out += [q, q.mirrored()]
    # The ribbon wound round the root of the tail.
    y0 = 1.5580
    e = np.concatenate([q.v[q.tri[:, i]] for q in hair if q.v[0, 0] > 0 and np.ptp(q.v[:, 1]) > 0.2 for i in ([0, 1], [1, 2], [2, 0])])
    v = []
    for y in (y0 - 0.006, y0, y0 + 0.006):
        k = (y - e[:, 0, 1]) / np.where(np.abs(e[:, 1, 1] - e[:, 0, 1]) < 1e-9, np.inf, e[:, 1, 1] - e[:, 0, 1])
        v.append(lerp(e[:, 0], e[:, 1], k[:, None])[(k > 0) & (k < 1)])
    v = np.concatenate(v)
    a = np.linspace(0, 2 * np.pi, 15)
    d = np.outer(np.cos(a), A) + np.outer(np.sin(a), N)
    c = np.array([(v @ e).min() + (v @ e).max() for e in (A, N)]) / 2
    c = c[0] * A + c[1] * N + y0 * U
    r = ((v - c) @ d.T).max(0) + 0.0012
    # Corners where neighbouring tangents of the section meet.
    m = len(a) - 1
    b = np.roll(r[:m], -1)
    t = (b - r[:m] * np.cos(a[1])) / np.sin(a[1])
    w = np.outer(-np.sin(a[:m]), A) + np.outer(np.cos(a[:m]), N)
    p = c + d[:m] * r[:m, None] + w * t[:, None]
    p = np.vstack([p, p[:1]])
    p = p - np.outer((p - c) @ A * 0.10, U)
    for q in band(p, np.broadcast_to(U * 0.0045, p.shape), lambda x: (RIB, RIB)):
        out += [q, q.mirrored()]
    # Under the bun the plait ends in a small twist that hides the knot.
    q = KNOT - A * 0.0040
    flat = [z for z in hair if z.v[0, 0] > 0]
    q = q + N * (max(_front_of(flat, q + U * y) for y in (-0.012, 0.0, 0.010)) - q @ N + 0.0010)
    for a, b, lift in ((-0.0045, 0.0055, 0.0), (0.0050, -0.0040, 0.0030)):
        k = [(*(q + A * a + N * lift + [0, y, 0]), w) for a, y, w in ((a, 0.0190, 0.0090), (lerp(a, b, 0.35), 0.0050, 0.0125), (lerp(a, b, 0.75), -0.0090, 0.0100), (b, -0.0210, 0.0))]
        k = clump(k, 6, WHITE, thick=0.55, v0=0.3 + 30 * a)
        out += [k, k.mirrored()]
    return out


# --- link braids ---------------------------------------------------------------------------------

CHAIN = [(0.1470, 1.5500, -0.1030), (0.1550, 1.5210, -0.1120), (0.1630, 1.4970, -0.1220), (0.1735, 1.4750, -0.1330), (0.1860, 1.4530, -0.1440), (0.2030, 1.4270, -0.1570), (0.2290, 1.3790, -0.1820)]


def _braids(ctx, hair):
    """A delicate chain that ends in a crystal, lying on the front of the tail: two wires wound round
    each other open in rounded eyes from every side."""
    N = unit([1.0, 0.0, 1.0])
    path = catmull(CHAIN, 61)
    # Rest it on the locks: highest point nearby, then smooth.
    flat = [q for q in hair if getattr(q, "flat", False)]
    h = np.array([_front_of(flat, q) for q in path[::3]])
    h = np.array([h[max(0, i - 1):i + 2].max() for i in range(len(h))])
    for _ in range(3):
        h = np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid")
    path = path[::3] + np.outer(h + 0.0030 - path[::3] @ N, N)
    run = np.r_[0, np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))]
    at = lambda x: np.column_stack([np.interp(x, run, path[:, i]) for i in range(3)])
    eyes, end = 8, run[-1] - 0.0400
    k = np.linspace(0, eyes, 5 * eyes + 1)
    grow = 0.70 + 0.075 * k
    d = np.cumsum(np.r_[0, (grow[1:] + grow[:-1]) / 2])
    p = at(d / d[-1] * end)
    tan = unit(np.gradient(p, axis=0))
    e = unit(np.cross(N, tan))
    parts = []
    for sg in (1, -1):
        turn = np.pi * k
        swing = e * np.sin(turn)[:, None] + np.cross(tan, e) * 0.5 * np.cos(turn)[:, None]
        wire = p + sg * swing * (0.0047 * grow)[:, None]
        parts.append(sweep(wire, np.broadcast_to(N, wire.shape), tube_profile(1.0, 3), scale=0.00125 * grow, rect=ctx.plain, uv=(0.5, 0.5), angle=100, outline=0.55, cap=False))
    # A crystal in the last eye and the long one that hangs from it.
    i = 5 * eyes - 2
    parts.append(place(gem(rhombus(0.0085, 0.0130), 0.0030, table=0.35), (p[i] + p[i - 1]) / 2, N, -tan[i]))
    d = unit(path[-1] - p[-1])
    c = p[-1] + d * 0.0190
    o = np.array([(0, 0.0195), (-0.0082, 0.0050), (0, -0.0205), (0.0082, 0.0050)])
    parts += [place(gem(o, 0.0045, table=0.18), c, N, -d), place(gem(o * [-1, 1], 0.0045, table=0.18), c, -N, -d)]
    out = []
    for q in parts:
        y = q.v[:, 1]
        t = np.clip((1.570 - y) / (1.570 - 0.990), 0, 1)
        free = smoothstep(1.560, 1.530, y)
        for side, z in (("l", q), ("r", q.mirrored())):
            out.append(along_chain(z, [f"spring_hair_tail_{side}_4_{i}" for i in range(1, 7)], t, free))
    return out


# --- winged ornaments ----------------------------------------------------------------------------

# Feathers from the quill to the tip, lower ones on top: (x, y, z) stations, width, lift, belly.
# x comes from the front figure, z from the profile.
WING = [
    ([(0.1080, 1.6400, -0.0040), (0.1120, 1.6650, -0.0180), (0.1170, 1.6850, -0.0310), (0.1220, 1.7010, -0.0425)], 0.0160, -0.0010, 0.55),
    ([(0.1085, 1.6000, -0.0030), (0.1070, 1.6280, -0.0040), (0.1130, 1.6550, -0.0160), (0.1265, 1.6820, -0.0400), (0.1370, 1.7070, -0.0610), (0.1425, 1.7350, -0.0765),
      (0.1400, 1.7620, -0.0820)], 0.0320, 0.0000, 0.60),
    ([(0.1100, 1.6070, -0.0080), (0.1160, 1.6280, -0.0220), (0.1300, 1.6500, -0.0430), (0.1460, 1.6720, -0.0660), (0.1540, 1.6930, -0.0830), (0.1555, 1.7160, -0.0960)], 0.0250, 0.0012, 0.55),
    ([(0.1110, 1.6060, -0.0120), (0.1220, 1.6280, -0.0300), (0.1370, 1.6430, -0.0500), (0.1510, 1.6560, -0.0710), (0.1570, 1.6730, -0.0880)], 0.0200, 0.0024, 0.52),
    ([(0.1120, 1.6020, -0.0160), (0.1220, 1.6140, -0.0300), (0.1360, 1.6230, -0.0500), (0.1500, 1.6370, -0.0770)], 0.0180, 0.0036, 0.50),
    ([(0.1120, 1.5970, -0.0170), (0.1220, 1.5990, -0.0320), (0.1320, 1.6000, -0.0460), (0.1410, 1.6085, -0.0610)], 0.0150, 0.0046, 0.50),
    ([(0.1120, 1.5910, -0.0190), (0.1190, 1.5880, -0.0300), (0.1290, 1.5885, -0.0470)], 0.0125, 0.0056, 0.50),
    # Short ones round the tall gem.
    ([(0.1120, 1.6250, -0.0120), (0.1150, 1.6460, -0.0220), (0.1200, 1.6670, -0.0360)], 0.0150, 0.0040, 0.50),
    ([(0.1130, 1.6070, -0.0170), (0.1180, 1.6230, -0.0290), (0.1240, 1.6450, -0.0460)], 0.0130, 0.0056, 0.50),
]
# On her right only the long feather and a few short ones rise between the bun and the crown.
WING_RIGHT = [
    ([(0.1120, 1.6050, -0.0060), (0.1140, 1.6300, -0.0080), (0.1135, 1.6550, -0.0190), (0.1110, 1.6800, -0.0380), (0.1045, 1.7050, -0.0590), (0.1000, 1.7330, -0.0750),
      (0.1025, 1.7590, -0.0815)], 0.0290, 0.0000, 0.55),
    ([(0.1090, 1.6350, -0.0040), (0.1040, 1.6600, -0.0150), (0.0965, 1.6870, -0.0310), (0.0890, 1.7140, -0.0460)], 0.0150, 0.0010, 0.55),
    ([(0.1130, 1.6100, -0.0120), (0.1190, 1.6320, -0.0240), (0.1260, 1.6560, -0.0400), (0.1290, 1.6780, -0.0560)], 0.0170, 0.0016, 0.55),
    ([(0.1130, 1.6040, -0.0140), (0.1210, 1.6190, -0.0270), (0.1300, 1.6330, -0.0450), (0.1340, 1.6500, -0.0630)], 0.0150, 0.0028, 0.52),
    ([(0.1130, 1.5980, -0.0150), (0.1210, 1.6050, -0.0290), (0.1310, 1.6130, -0.0470)], 0.0125, 0.0040, 0.50),
]
# Laurel over the temple: leaves in pairs along a curved stem, each from base to tip, and width.
STEM = [(0.1080, 1.5740, 0.0010), (0.1040, 1.5860, 0.0050), (0.0980, 1.6000, 0.0120), (0.0890, 1.6120, 0.0220), (0.0800, 1.6200, 0.0310)]
LAUREL = [
    ((0.0840, 1.6155, 0.0260), (0.0505, 1.6490, 0.0640), 0.0135),
    ((0.0900, 1.6110, 0.0200), (0.0730, 1.6515, 0.0340), 0.0115),
    ((0.0900, 1.6100, 0.0190), (0.0665, 1.6200, 0.0480), 0.0145),
    ((0.0985, 1.5990, 0.0120), (0.0880, 1.6290, 0.0215), 0.0095),
    ((0.0990, 1.5970, 0.0110), (0.0715, 1.6020, 0.0410), 0.0145),
    ((0.1050, 1.5830, 0.0050), (0.0780, 1.5860, 0.0310), 0.0135),
]
GEM_Y, GEM_Z = 1.5735, -0.0145


def _rest(p, lift):
    """Carries a feather over the bun and the combed hair without cutting into them. Returns points and
    normals; the shape seen from the front and in profile changes as little as possible."""
    ahead, face = unit([0.78, 0.10, 0.62]), unit([0.85, 0.0, 0.52])
    reach = BUN_R + 0.0075 + lift
    d = p - BUN
    b = d @ ahead
    q = outside(p + np.outer(np.sqrt(b ** 2 + np.maximum(reach ** 2 - (d ** 2).sum(1), 0)) - b, ahead), 0.0030 + max(lift, 0))
    # A smooth bow instead of the exact contact, moved out until nothing sinks in.
    s = np.linspace(-1, 1, len(p))
    q = p + np.column_stack([np.polyval(np.polyfit(s, x, 2), s) for x in (q - p).T])
    for _ in range(3):
        sunk = max((reach - 0.0015 - np.linalg.norm(q - BUN, axis=1)).max(), 0)
        q = q + face * sunk
    r = unit((q - BUN).mean(0))
    return q, np.broadcast_to(unit(0.72 * face + 0.28 * r), q.shape)


def _sheen(q, face, tan):
    """Bends the shading normals of a flat feather towards its tip and the sky, so that it reflects a soft
    gradient instead of a single spot."""
    c = finalize(q)
    r = Part(c["v"], c["tri"], c["uv"], c["rgb"], q.mat, q.angle, c["outline"], q.rect)
    k = (c["n"] @ face > 0.2)[:, None]
    r.n = unit(c["n"] + k * (unit(tan) * (0.75 * c["uv"][:, :1] - 0.10) + [0, 0.30, 0]))
    return r


class _Hair:
    """Outer surface of the hair modelled so far, seen from outside the head."""

    def __init__(self, ctx):
        from mathutils.bvhtree import BVHTree

        v, t, n = [], [], 0
        for q in ctx.model.parts:
            if q.mat in ("hair_main", "hair_front"):
                v.append(q.v), t.append(q.tri + n)
                n += len(q.v)
        self.tree = BVHTree.FromPolygons(np.vstack(v).tolist(), np.vstack(t).tolist())

    def height(self, p, n):
        """Distance along `n` from every point to the outermost hair."""
        out = np.zeros(len(p))
        for i, (a, b) in enumerate(zip(p, n)):
            hit = self.tree.ray_cast((a + b * 0.045).tolist(), (-b).tolist(), 0.060)
            out[i] = 0.045 - hit[3] if hit[0] is not None else 0.0
        return out


def _on_scalp(q):
    """Azimuth on the combed hair that comes closest to a point read from both drawings."""
    q = np.atleast_2d(np.asarray(q, float))
    th = np.arange(-20.0, 140.0, 0.5)
    out = []
    for x, y, z in q:
        p = scalp(th, y)
        out.append(th[np.hypot(p[:, 0] - x, p[:, 2] - z).argmin()])
    return np.array(out), q[:, 1]


def _ornaments(ctx):
    ctx.wing = ctx.armor.rect("wing_blade", 0.080, 0.024, paint_blade)
    hair = _Hair(ctx)
    left, right = [], []
    for keys, out in ((WING, left), (WING_RIGHT, right)):
        for q, width, lift, belly in keys:
            p, n = _rest(catmull(q, 13 if width > 0.028 else 9), lift)
            out.append(_sheen(blade(p, n, width * 1.14, 0.0022, ctx.wing, root=0.30, belly=belly), n[0], p[-1] - p[0]))
    left += _laurel(ctx, hair) + _setting(ctx, hair)
    return left + [q.mirrored() for q in right]


def _laurel(ctx, hair):
    """Leaves wrapped round the temple, resting on the side locks."""
    out = []

    def lay(th, y, lift, width):
        n = scalp_normal(th, y)
        p = scalp(th, y, 0.0)
        tan = unit(np.gradient(p, axis=0))
        side = np.cross(n, tan) * width / 2
        h = np.max([hair.height(p + side * k, n) for k in (-0.8, 0.0, 0.8)], axis=0)
        for _ in range(2):
            h = np.maximum(h, np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid"))
        return p + n * (np.clip(h, 0, 0.02) + lift)[:, None], n

    k = np.linspace(0, 1, 8)
    for i, (a, b, width) in enumerate(LAUREL):
        (ta, ya), (tb, yb) = _on_scalp(a), _on_scalp(b)
        # Bowed towards the crown.
        p, n = lay(lerp(ta, tb, k), lerp(ya, yb, k) - 0.0022 * np.sin(np.pi * k), 0.0012 + 0.0006 * (i % 3) + 0.0010 * k, width)
        out.append(_ivory(blade(p, n, width, 0.0020, None, "cloth_ribbon", root=0.22, belly=0.50)))
    th, y = _on_scalp(catmull(STEM, 9))
    p, n = lay(th, y, 0.0022, 0.003)
    out.append(sweep(p, n, tube_profile(1.0, 4), scale=np.linspace(0.0014, 0.0007, 9), mat="cloth_ribbon", angle=80, outline=0.7).tint(IVORY))
    return out


def _ivory(q):
    """Enamelled leaf: warm grey at the base and on the lower facet."""
    u, v = q.uv[:, 0], q.uv[:, 1]
    k = np.clip(0.60 * smoothstep(0.30, 0.0, u) + 0.30 * (v < 0.25), 0, 1)
    q.rgb = lerp(IVORY, lin("#BDB4AC"), k[:, None])
    return q


def _setting(ctx, hair):
    """Two gems held by a thin band wound in a figure of eight: a tall one over a small oval."""
    n, up = unit([0.86, 0.0, 0.51]), np.array([0, 1.0, 0])
    fwd = np.cross(up, n)
    th, _ = _on_scalp((0.1130, GEM_Y, GEM_Z))
    c = scalp(th, GEM_Y)[0]
    grid = np.array([c + fwd * a + up * b for a in (-0.010, 0.0, 0.010) for b in (-0.012, 0.0, 0.015, 0.035, 0.055)])
    c = c + n * (np.sort(hair.height(grid, np.broadcast_to(n, grid.shape)))[-3] + 0.0015)
    at = lambda o, h: c + np.outer(o[:, 0], fwd) + np.outer(o[:, 1], up) + n * np.asarray(h)[..., None]
    # One strand from the upper tip to the lower end; the other is its mirror image.
    half = catmull([(0.0, 0.0720, 0), (0.0046, 0.0620, 0), (0.0082, 0.0490, 0), (0.0066, 0.0360, 0), (0.0, 0.0245, 0), (-0.0078, 0.0140, 0), (-0.0108, 0.0010, 0),
                    (-0.0078, -0.0120, 0), (0.0, -0.0190, 0)], 25)[:, :2]
    out = []
    for sg in (1, -1):
        o = half * [sg, 1]
        cross = np.exp(-((half[:, 1] - 0.0245) / 0.006) ** 2)
        p = at(o, 0.0014 + 0.0011 * cross * sg)
        w = 0.0017 * np.clip(np.linspace(0, 1, 25) * 8 + 0.35, 0, 1)
        prof = [(-1.0, -0.9), (-0.72, 0.62), (0.72, 0.62), (1.0, -0.9)]
        out.append(sweep(p, np.broadcast_to(n, p.shape), prof, scale=w, mat="cloth_ribbon", angle=35, outline=0.8, cap=False).tint(IVORY))
    a = np.linspace(0, 2 * np.pi, 13)[:-1]
    oval = np.column_stack([np.sin(a) * 0.0090, np.cos(a) * 0.0130 + 0.0010])
    tall = np.array([(0, 0.0665), (0.0038, 0.0600), (0.0070, 0.0485), (0.0052, 0.0355), (0, 0.0275), (-0.0052, 0.0355), (-0.0070, 0.0485), (-0.0038, 0.0600)])
    for o in (oval, tall):
        m = o.mean(0)
        # Dark bed that closes the ring behind the stone.
        bed = m + (o - m) * 1.10
        v = np.vstack([at(bed, 0.0004), at(m[None], 0.0004)])
        t = np.array([[i, (i + 1) % len(o), len(o)] for i in range(len(o))])
        if np.cross(v[t[0, 1]] - v[t[0, 0]], v[t[0, 2]] - v[t[0, 0]]) @ n < 0:
            t = t[:, ::-1]
        out.append(Part(v, t, np.full((len(v), 2), 0.5), rect=ctx.dark, outline=0.0))
        out.append(place(gem((o - m)[::-1], 0.0030, table=0.42), at(m[None], 0.0008)[0], n, up))
    return out
