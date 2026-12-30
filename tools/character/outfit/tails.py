"""What the head wears: smooth buns, long twin tails, big bows, small leaves and a stone on each side.

Positions come from the turnaround sheet: x and y from the front figure, z from the profile. Each tail
lies on the diagonal plane that runs outwards and backwards, so it shows the same outline in both
views. Long pieces are skinned to `spring_*` chains."""

import numpy as np

from kit.geo import (
    Part,
    catmull,
    curve,
    grid_normals,
    grid_tris,
    lerp,
    lin,
    place,
    resample,
    smoothstep,
    unit,
)
from kit.ornament import blade, diamond_mount

from .hair import add_chain, along_chain, chain_weights

BUN = np.array([0.1290, 1.6640, -0.0930])
BUN_R = 0.0540
KNOT = np.array([0.1450, 1.5920, -0.0960])

WHITE, SHADE, TIP = lin("#FFFFFF"), lin("#C6BDE8"), lin("#F0EAFC")
INK, LINE = lin("#6F6499"), lin("#8F84BC")
RIB, RIB_DARK, RIB_LIGHT = lin("#2A8AE2"), lin("#1A5FB4"), lin("#58ACF2")
LEAF, LEAF_SHADE = lin("#F2EEFC"), lin("#BDB2E0")


def build(ctx):
    tails = _tails(ctx)
    ctx.model.add(*[p if p.w else p.rigid("Head") for p in _buns() + tails + _ribbons(ctx)])
    ctx.model.add(*[p.rigid("Head") for p in _ornaments(ctx)])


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
    h = np.minimum(half * thick, lerp(0.0100, 0.0180, smoothstep(1.42, 1.22, p[:, 1])))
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
    """A smooth coil: broad strands that run from the outer pole round to the head, parted by drawn
    furrows, and two more wound across them."""
    ax = unit([1.0, 0.22, -0.22])
    up = unit(np.array([0, 1.0, 0]) - ax[1] * ax)
    sd = np.cross(ax, up)

    def at(lon, col):
        return np.sin(col)[..., None] * (np.cos(lon)[..., None] * sd + np.sin(lon)[..., None] * up) + np.cos(col)[..., None] * ax

    strands, rows = 8, 17
    # Narrow columns beside each furrow keep its line thin.
    s = np.array([0.0, 0.05, 0.12, 0.28, 0.50, 0.72, 0.88, 0.95])
    k = (np.arange(strands)[:, None] + s).reshape(-1)
    s = np.tile(s, strands)
    col = np.linspace(0.05, np.pi - 0.05, rows)
    lon, c = np.meshgrid(k * 2 * np.pi / strands, col, indexing="ij")
    d = at(lon + 0.85 * np.cos(c) + 0.25 * np.sin(2 * c), c)
    r = BUN_R * (0.91 + 0.09 * np.sin(np.pi * s) ** 0.6)
    g = BUN + d * r[:, None, None]
    n = unit(0.55 * d + 0.45 * _outwards(grid_normals(g, True), d))
    q = Part(g.reshape(-1, 3), grid_tris(len(k), rows, False, True), None, mat="hair_main")
    q.n = n.reshape(-1, 3)
    _wind(q)
    furrow = np.interp(s, [0, 0.05, 0.12, 0.28, 0.72, 0.88, 0.95, 1], [1.0, 0.45, 0.20, 0.0, 0.0, 0.20, 0.45, 1.0])
    line = np.interp(s, [0, 0.05, 0.95, 1], [1.0, 0.0, 0.0, 1.0])
    q.rgb = np.repeat(lerp(lerp(WHITE, SHADE, furrow[:, None]), INK, line[:, None]), rows, 0)
    q.uv = np.column_stack([np.repeat(0.5 + (s - 0.5) * 0.16, rows), np.tile(col * 0.05, len(k))])
    q.outline = np.full(len(q.v), 0.8)
    out = [q]
    # Strands wound across: arcs of circles round tilted axes, thickest in the middle.
    for tilt, a0, a1, width in ((unit(0.62 * up + 0.78 * sd + 0.10 * ax), -1.35, 1.35, 0.030), (unit(up - 0.45 * sd + 0.30 * ax), -1.1, 1.0, 0.022)):
        e = unit(ax - (ax @ tilt) * tilt)
        f = np.cross(tilt, e)
        a = np.linspace(a0, a1, 15)
        m = unit(np.outer(np.cos(a), e) + np.outer(np.sin(a), f))
        half = np.maximum(np.sin(np.pi * np.linspace(0, 1, 15)), 0) ** 0.7 * width / 2
        sec = np.array([(-1.0, -0.4), (-0.55, 0.72), (0.0, 1.0), (0.55, 0.72), (1.0, -0.4)])
        ang = np.array([(-0.85, 0.5), (-0.4, 0.92), (0.0, 1.0), (0.4, 0.92), (0.85, 0.5)])
        v = BUN + m[:, None] * (BUN_R * 0.985 + sec[None, :, 1:] * (half * 0.22)[:, None, None]) + tilt * (sec[None, :, :1] * half[:, None, None])
        w = Part(v.reshape(-1, 3), grid_tris(15, 5), None, mat="hair_main")
        w.n = unit(m[:, None] * ang[None, :, 1:] + tilt * ang[None, :, :1]).reshape(-1, 3)
        _wind(w)
        w.rgb = np.tile(lerp(WHITE, SHADE, np.array([0.8, 0.1, 0.0, 0.1, 0.8])[:, None]), (15, 1))
        w.uv = np.column_stack([np.tile(0.5 + sec[:, 0] * 0.06, 15), np.repeat(a * 0.05, 5)])
        w.outline = np.repeat(np.clip(half / 0.004, 0, 1) ** 0.6 * 0.8, 5)
        out.append(w)
    return out + [p.mirrored() for p in out]


def _outwards(n, d):
    return n * np.sign((n * d).sum(-1, keepdims=True) + 1e-12)


def _wind(q):
    """Turns every triangle towards its normals and drops the degenerate ones."""
    f = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
    flip = (f * q.n[q.tri].mean(1)).sum(1) < 0
    q.tri[flip] = q.tri[flip][:, ::-1]
    q.tri = q.tri[np.linalg.norm(f, axis=1) > 1e-12]
    return q


# --- twin tails ----------------------------------------------------------------------------------

# Borders of a tail in the front view, from the bow to the ends: position, then x and y of each one.
AT = [0.0, 0.10, 0.26, 0.44, 0.62, 0.78, 0.90, 1.0]
OUTER = [(0.166, 1.590), (0.212, 1.500), (0.300, 1.380), (0.402, 1.250), (0.476, 1.110), (0.502, 0.985), (0.484, 0.900), (0.444, 0.845)]
INNER = [(0.148, 1.590), (0.150, 1.500), (0.160, 1.370), (0.186, 1.230), (0.220, 1.085), (0.248, 0.960), (0.254, 0.880), (0.232, 0.820)]
BREADTH = [0.030, 0.056, 0.080, 0.098, 0.102, 0.082, 0.046, 0.0]
_border = curve(AT, np.hstack([OUTER, INNER]))


def guide(q, t):
    """Point of the tail in space: `q` runs from the inner border (0) to the outer one (1), `t` down."""
    b = _border(np.asarray(t, float))
    x, y = (lerp(b[..., k + 2], b[..., k], q) for k in (0, 1))
    return np.stack([x, y, 0.036 - 0.93 * x - 0.022 * (1 - q) * smoothstep(0.1, 0.5, t)], -1)


def lock(q, length=1.0, width=1.0, push=0.0, curl=0.0):
    """Keys of a lock that follows the tail at `q`; `curl` swings its end outwards (or inwards)."""
    s = np.linspace(0, 1, 9)
    p = guide(q, s * length)
    swing = 1.4 * curl * smoothstep(0.58, 1.0, s) ** 1.5
    # The locks share one long wave, each a little ahead of its neighbour.
    swing = swing + 0.027 * smoothstep(0.15, 0.55, s) * np.sin(2 * np.pi * (1.25 * s * length + 0.16 * q - 0.18))
    p = p + np.column_stack([swing + push / 2, 0.35 * np.abs(swing), -0.93 * swing + push / 2])
    w = width * np.interp(s * 1.0, AT, BREADTH) * lerp(1.0, 1.0 / max(length, 0.5), 0.2)
    w[-1] = 0
    return np.column_stack([p, w])


# (place, length, width, push to the front, curl), face, tone, roll
LOCKS = [
    # Seen from the front and the side: broad ones first, then the locks that lie over their seams.
    ((0.90, 1.00, 1.00, 0.000, -0.050), 1, 0.00, 1),
    ((0.66, 0.97, 1.05, 0.006, 0.030), 1, 0.06, 1),
    ((0.42, 1.00, 1.05, 0.000, -0.040), 1, 0.02, 1),
    ((0.20, 0.96, 0.95, 0.006, 0.030), 1, 0.10, 1),
    ((0.03, 0.90, 0.75, 0.002, -0.030), 1, 0.16, 1),
    ((0.78, 0.90, 0.42, 0.016, 0.045), 1, 0.00, 1),
    ((0.31, 0.88, 0.40, 0.014, -0.035), 1, 0.00, 1),
    # The far side, seen from behind.
    ((0.86, 0.97, 1.05, -0.018, -0.030), -1, 0.05, 1),
    ((0.58, 1.00, 1.10, -0.022, 0.035), -1, 0.00, 1),
    ((0.32, 0.95, 1.05, -0.018, -0.030), -1, 0.08, 1),
    ((0.08, 0.92, 0.85, -0.014, 0.020), -1, 0.14, 1),
    # Depth of the mass between both.
    ((0.75, 0.94, 0.80, -0.006, 0.020), 1, 0.35, -1),
    ((0.40, 0.96, 0.85, -0.006, -0.020), 1, 0.40, -1),
    ((0.10, 0.90, 0.60, -0.004, 0.020), 1, 0.45, -1),
    # Loose strands that break the outline.
    ((1.13, 0.90, 0.17, 0.000, -0.090), 1, 0.05, 1),
    ((1.05, 0.72, 0.15, 0.010, 0.060), 1, 0.05, 1),
    ((-0.12, 0.82, 0.16, 0.004, -0.050), 1, 0.15, 1),
]
CHAINS = {1: (0.95, 7), 2: (0.62, 8), 3: (0.34, 8), 4: (0.05, 6)}


def tail_color(p, s):
    """Silver lavender that deepens a little towards the ends."""
    return lerp(np.broadcast_to(WHITE, (len(p), 3)), TIP, smoothstep(1.20, 0.86, p[:, 1])[:, None])


def _rooted(keys):
    """The tail starts inside the bun."""
    q = np.asarray(keys, float)
    x, _, z, w = q[0]
    return np.vstack([[0.1400 + (x - 0.155) * 0.7, 1.6280, -0.0980 + (z + 0.108) * 0.7, w * 0.8], q])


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


# Ink strokes along the tail: place, from, to and width.
FRONT_STROKES = [(0.80, 0.10, 0.80, 0.0026), (0.55, 0.14, 0.88, 0.0026), (0.31, 0.10, 0.80, 0.0024), (0.12, 0.16, 0.78, 0.0024), (0.68, 0.45, 0.90, 0.0020), (0.44, 0.40, 0.84, 0.0020)]
BACK_STROKES = [(0.74, 0.12, 0.84, 0.0026), (0.46, 0.12, 0.90, 0.0026), (0.20, 0.14, 0.80, 0.0024), (0.60, 0.40, 0.86, 0.0020)]


def _strokes(hair):
    """Thin strips laid on the locks: the inner lines of the drawing."""
    N = unit([1.0, 0.0, 1.0])
    out = []
    for face, lines in ((1, FRONT_STROKES), (-1, BACK_STROKES)):
        for q0, t0, t1, width in lines:
            p, _ = follow(guide(q0, np.linspace(t0, t1, 6)), 24)
            s = np.linspace(0, 1, len(p))
            e = unit(across(p, np.ones(len(p))))
            half = np.sin(np.pi * s ** 0.8) ** 0.7 * width / 2
            rows = [p + e * (half * x * 1.2)[:, None] for x in (-1, 1)]
            h = np.maximum(*[[_front_of(hair, q, face) for q in r] for r in rows])
            # Glide over the steps between locks.
            h = np.maximum(h, np.convolve(np.pad(h, 1, mode="edge"), [0.25, 0.5, 0.25], "valid"))
            rows = [r + np.outer(face * (h + 0.0018) - r @ N, N) for r in rows]
            q = Part(np.stack(rows, 1).reshape(-1, 3), grid_tris(len(p), 2), None, mat="hair_main", outline=0.0)
            q.n = np.repeat(unit(np.broadcast_to(N * face, p.shape) + 0.3 * e), 2, 0)
            f = np.cross(q.v[q.tri[:, 1]] - q.v[q.tri[:, 0]], q.v[q.tri[:, 2]] - q.v[q.tri[:, 0]])
            flip = (f @ N) * face < 0
            q.tri[flip] = q.tri[flip][:, ::-1]
            q.tri = q.tri[np.linalg.norm(f, axis=1) > 1e-12]
            q.uv = np.column_stack([np.full(len(q.v), 0.5), np.repeat(s, 2)])
            c = tail_color(p, s)
            q.rgb = np.repeat(c * LINE, 2, 0)
            q.path = p
            out.append(q)
    return out


def _tails(ctx):
    out = []
    root = KNOT + [0, 0.004, 0]
    names, paths = {}, {}
    for k, (q, _) in CHAINS.items():
        paths[k] = catmull(np.vstack([root, guide(q, np.linspace(0.10, 1.0, 9))]), 120)
    for side, sg in (("l", 1), ("r", -1)):
        for k, path in paths.items():
            names[side, k] = add_chain(ctx, f"spring_hair_tail_{side}_{k}", "Head", resample(path, CHAINS[k][1] + 1) * [sg, 1, 1])

    def along(path, chain):
        """Chain position of every station of a clump, never running backwards."""
        d = np.linalg.norm(path[:, None] - paths[chain][None], axis=2)
        return np.maximum.accumulate(d.argmin(1) / 119)

    hair, flat = [], []
    for i, (shape, face, tone, roll) in enumerate(LOCKS):
        q = clump(_rooted(lock(*shape)), 26 if shape[2] > 0.5 else 20, tail_color, face, tone, v0=0.19 * i, roll=roll, outline=0.65)
        hair.append((q, min(CHAINS, key=lambda k: abs(CHAINS[k][0] - shape[0]))))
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


# --- bows ----------------------------------------------------------------------------------------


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


# Tails of the bow: (x, y, z, width) from the knot to the forked end, and the reach along the spring chain.
STREAMERS = [
    [(0.1520, 1.5890, -0.0880, 0.012), (0.1900, 1.5680, -0.1020, 0.020), (0.2280, 1.5320, -0.1260, 0.025), (0.2540, 1.4920, -0.1500, 0.027), (0.2920, 1.4600, -0.1800, 0.031)],
    [(0.1480, 1.5880, -0.0850, 0.012), (0.1660, 1.5540, -0.0780, 0.020), (0.1780, 1.5120, -0.0820, 0.025), (0.1860, 1.4700, -0.0950, 0.027), (0.2060, 1.4300, -0.1120, 0.031)],
]


def _ribbons(ctx):
    out, names = [], {}
    path = catmull([KNOT, (0.178, 1.561, -0.092), (0.203, 1.522, -0.106), (0.220, 1.481, -0.124), (0.248, 1.446, -0.146)], 60)
    for side, sg in (("l", 1), ("r", -1)):
        names[side] = add_chain(ctx, f"spring_ribbon_{side}", "Head", resample(path, 6) * [sg, 1, 1])
    # The bow faces outwards and a little to the front: both loops show in profile, the outer one from
    # the front and from behind.
    N = unit([0.74, 0.0, 0.67])
    A = np.cross([0, 1.0, 0], N)
    c = KNOT + N * 0.024 - [0, 0.004, 0]
    for keys in STREAMERS:
        p, w = follow(keys, 15)
        p = p + N * 0.016
        t = unit(np.gradient(p, axis=0))
        e = unit(np.cross(N, t)) * (w / 2)
        s = np.linspace(0, 1, len(p))
        # A soft wave turns the ribbon on its way down.
        p = p + np.outer(0.0035 * np.sin(2.2 * np.pi * s) * s, N)
        for q in band(p, e, lambda x: (lerp(RIB_DARK, RIB, float(smoothstep(0.0, 0.30, x))), RIB_DARK), fork=0.012):
            for side, z in (("l", q), ("r", q.mirrored())):
                out.append(along_chain(z, names[side], q.s, 0.55 * smoothstep(0.0, 0.25, q.s)))
    # Two loops, each a ribbon that leaves the knot in front, opens and comes back behind.
    ring = np.array([(0.000, 0.0050), (0.018, 0.0125), (0.040, 0.0150), (0.056, 0.0110), (0.0615, 0.0010), (0.055, -0.0080), (0.038, -0.0095), (0.018, -0.0060), (0.000, -0.0030)])
    ring = catmull(np.column_stack([ring, np.zeros(len(ring))]), 25) * [1.22, 1.15, 1]
    s = np.linspace(0, 1, 25)
    half = curve([0, 0.18, 0.42, 0.55, 0.80, 1.0], [0.0075, 0.0200, 0.0300, 0.0300, 0.0200, 0.0070])(s)
    for sg, rise, size in ((1, 0.34, 1.0), (-1, 0.10, 0.92)):
        a = unit(sg * A + rise * np.array([0, 1.0, 0]))
        u = np.cross(N, a) * sg
        p = c + np.outer(ring[:, 0] * size, a) + np.outer(ring[:, 1], N)

        def color(x):
            # Folds gather at the knot; the lining behind lies in the shade.
            near = float(smoothstep(0.26, 0.02, min(x, 1 - x)))
            face = lerp(RIB, RIB_LIGHT, float(np.exp(-((x - 0.34) / 0.09) ** 2)) * 0.6)
            return lerp(face, RIB_DARK, 0.75 * near + (0.5 if x > 0.55 else 0.0) * (1 - near)), RIB_DARK

        for q in band(p, u * (half * size)[:, None], color, outline=0.9):
            out += [q, q.mirrored()]
    # Knot: a small cushion over the crossing.
    lon, lat = np.meshgrid(np.linspace(0, 2 * np.pi, 10, endpoint=False), np.linspace(-1.4, 1.4, 7), indexing="ij")
    d = np.stack([np.cos(lon) * np.cos(lat), np.sin(lat), np.sin(lon) * np.cos(lat)], -1)
    box = np.sign(d) * np.abs(d) ** 0.75 * [0.0100, 0.0135, 0.0095]
    q = Part((c + N * 0.0050 + box[..., :1] * A + box[..., 1:2] * [0, 1.0, 0] + box[..., 2:] * N).reshape(-1, 3), grid_tris(10, 7, False, True), None, mat="cloth_ribbon")
    q.n = unit(d[..., :1] * A + d[..., 1:2] * np.array([0, 1.0, 0]) + d[..., 2:] * N).reshape(-1, 3)
    q.rgb = np.broadcast_to(RIB, q.v.shape).copy()
    q.outline = np.full(len(q.v), 0.8)
    _wind(q)
    return out + [q, q.mirrored()]


# --- leaves and stones -----------------------------------------------------------------------------

# Leaves that stand up in front of each bun: spine from base to tip, width.
LEAVES = [
    ([(0.1000, 1.6560, -0.0380), (0.0985, 1.6900, -0.0420), (0.0975, 1.7250, -0.0500), (0.0990, 1.7560, -0.0600)], 0.0235),
    ([(0.1120, 1.6560, -0.0420), (0.1150, 1.6820, -0.0420), (0.1190, 1.7060, -0.0450), (0.1240, 1.7280, -0.0500)], 0.0165),
]


def _ornaments(ctx):
    out = []
    n = unit([0.62, 0.0, 0.78])
    for keys, width in LEAVES:
        p = catmull(keys, 10)
        q = blade(p, np.broadcast_to(n, p.shape), width, 0.0032, None, "cloth_ribbon", root=0.35, belly=0.42, outline=0.8)
        q.rgb = lerp(LEAF, LEAF_SHADE, np.clip(0.8 * smoothstep(0.35, 0.0, q.uv[:, 0]) + 0.35 * (q.uv[:, 1] < 0.25), 0, 1)[:, None])
        out.append(q)
    # Stone in a silver bezel where the bun meets the combed hair.
    n = unit([0.80, 0.05, 0.60])
    at = np.array([0.1130, 1.6430, -0.0420])
    out += [place(q, at + n * 0.006, n) for q in diamond_mount(0.0235, 0.0370, 0.0045, rim=0.70, gold=ctx.plain, inner_ring=False)]
    return out + [q.mirrored() for q in out]
