"""Clothes both characters share: coat, sleeves, coat tails, trousers, gloves, boots and belt."""

import numpy as np

from kits import bgeo, geo
from model import mesh_part

smoothstep, unit, lerp = bgeo.smoothstep, bgeo.unit, bgeo.lerp
TAU = 2 * np.pi


def half(fig, v, field):
    """Left half of a body-shaped garment where `field` > 0: vertices, triangles, weights."""
    tri = np.vstack([fig.faces[:, [0, 1, 2]], fig.faces[:, [0, 2, 3]]])
    near = (v[tri][:, :, 0] > -0.03).any(1) & (np.asarray(field)[tri] > -0.2).any(1)
    data = np.column_stack([fig.w, field])
    a, t, w = bgeo.clip_mesh(v, tri[near], v[:, 0] + 1e-9, data)
    a, t, w = bgeo.clip_mesh(a, t, w[:, -1], w)
    a[np.abs(a[:, 0]) < 1e-5, 0] = 0
    names = [b.name for b in fig.rig.bones[:fig.rig.base_count]]
    return a, t, {n: w[:, j] for j, n in enumerate(names) if w[:, j].max() > 1e-3}


def _around(p, axis_point, direction, front, radius):
    """Unrolled coordinates (metres) of triangles (n, 3, 3) around an axis."""
    d = unit(np.asarray(direction, float))
    f = unit(np.asarray(front, float) - (np.asarray(front, float) @ d) * d)
    s = np.cross(f, d)
    q = p - axis_point
    a = np.arctan2(q @ s, q @ f)
    mean = np.arctan2(np.sin(a).mean(1), np.cos(a).mean(1))[:, None]
    a = mean + (a - mean + np.pi) % TAU - np.pi
    return np.stack([a * radius, -(q @ d)], -1)


def sew(fig, v, tri, weights, region, quilt=False):
    """Cuts a coat body into torso, upper sleeve and forearm patterns."""
    arm = sum(weights.get(b, 0) for b in ("upperarm_l", "lowerarm_l", "hand_l"))
    chart = (arm[tri].mean(1) > 0.5).astype(int)
    p = v[tri]
    uv = _around(p, np.array([0, 0, -0.01]), [0, -1.0, 0], [0, 0, 1.0], 0.17)
    a, b = fig.p("upperarm_l"), fig.p("hand_l")
    # The seam of the sleeve runs along the inner side of the arm.
    uv[chart == 1] = _around(p[chart == 1], a, b - a, [1.0, 0.2, -0.2], 0.062)
    return mesh_part(v, tri, region, chart, uv, pat=uv if quilt else None), weights


def tails(fig, bell, front, back, top, hem, region, lining, rows=12, cols=22, thick=0.006, folds=0.010, count=5, quilt=False, vent=False,
          edge="piping", hem_band=0.0):
    """Left half of the skirt of a coat. `front(s)` and `back(s)` are the azimuths of its borders in
    degrees at the fraction `s` of the way down; `folds` is the depth of the hanging folds."""
    s = np.linspace(0, 1, rows + 1) ** 0.92
    if hem_band:
        s[1:-1] *= (1 - hem_band) / s[-2]
    # A narrow first column carries the edge of the facing.
    u = np.r_[0, np.linspace(0.020, 1, cols)]
    U, S = np.meshgrid(u, s)
    f, b = front(S), back(S)
    A = f + (b - f) * U
    y = lerp(top, hem, S)
    wave = np.cos(np.radians(A - 180) * 2 * count) * smoothstep(0.12, 1.0, S) * folds
    wave += 0.4 * folds * np.cos(np.radians(A) * 3.7 * count + 1.3) * smoothstep(0.35, 1.0, S) * smoothstep(178, 150, A)
    p = bell(np.radians(A), -y, wave)
    if back(1.0) >= 179.9:
        p[:, -1, 0] = np.where(b[:, -1] >= 179.9, 0.0, p[:, -1, 0])
    n = bgeo.grid_normals(np.swapaxes(p, 0, 1))
    n = -np.swapaxes(n, 0, 1) if (np.swapaxes(n, 0, 1) * (p * [1, 0, 1])).sum(-1).mean() < 0 else np.swapaxes(n, 0, 1)
    n[np.abs(p[..., 0]) < 1e-6, 0] = 0
    n = unit(n)
    part = geo.Part(smooth=85.0)
    length = (top - hem) * S
    pat = np.stack([A * 0.004, length + 0.02], -1) if quilt else None
    m = p.shape[1]
    out = part.grid(p, lambda j, i: edge if i == 0 or (hem_band and j == rows - 1) else region, pat=pat, pieces=1)
    # The lining repeats every column: a coarser one would cut through the folds.
    inn = part.grid(p - n * thick, lining, flip=True, density=0.45)

    def rim(a, c):
        off = part.chart()
        t = np.r_[0, np.cumsum(np.linalg.norm(np.diff(part.v[a], axis=0), axis=1))]
        for i in range(len(a) - 1):
            uv = np.array([(t[i], 0), (t[i + 1], 0), (t[i + 1], -thick), (t[i], -thick)]) + [off, 0]
            part.face([a[i], a[i + 1], c[i + 1], c[i]][::-1], edge, uv[::-1], None, 0.6)

    hem_loop, front_loop, back_loop = [rows * m + i for i in range(m)], [j * m for j in range(rows + 1)], [j * m + m - 1 for j in range(rows, -1, -1)]
    for loop in (hem_loop, front_loop) + ((back_loop,) if vent else ()):
        rim([out + i for i in loop], [inn + i for i in loop])
    return part, fig.coat_weights(np.r_[A.reshape(-1), A.reshape(-1)], np.r_[S.reshape(-1), S.reshape(-1)])


def trousers(fig, top, hem, offset=0.010, region="felt"):
    """Loose trousers, tucked into the boots at `hem`."""
    v = fig.relaxed(offset, 5)
    legs = fig.weight_of("thigh", "calf", "pelvis")
    a, t, w = half(fig, v, np.where(legs > 0.4, np.minimum(top - v[:, 1], v[:, 1] - hem), -1.0))
    x = fig.p("thigh_l")
    d = fig.p("foot_l") - x
    uv = _around(a[t], x, d, [0, 0, 1.0], 0.075)
    return mesh_part(a, t, region, np.zeros(len(t), int), uv), w


def gloves(fig, cuff, offset=0.0022, ratio=0.42, region="hide"):
    """Gloves cut from the hands of the body; `cuff` = how far they reach up the forearm (0..1)."""
    v = fig.v + fig.normals(fig.v) * offset
    hand = fig.weight_of("hand_l", "thumb", "index", "middle", "ring", "pinky")
    a, b = fig.p("lowerarm_l"), fig.p("hand_l")
    along = (v - a) @ (b - a) / ((b - a) @ (b - a))
    fore = hand + fig.weight_of("lowerarm")
    q, t, _ = half(fig, v, np.where((fore > 0.5) & (v[:, 0] > 0.2), along - (1 - cuff), -1.0))
    q, t = bgeo.decimate(q, t, ratio, False)
    palm = fig.posed["hand_l"][:3, 0]
    side = np.cross(palm, unit(b - a))
    p = q[t]
    n = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    uv = np.stack([p @ side, p @ unit(a - b)], -1)
    return mesh_part(q, t, region, (n @ palm > 0).astype(int), uv, smooth=60), fig.nearest_weights(q, k=3)


def boot(fig, length=0.300, width=0.056, sole=0.030, region="hide", heel=0.012):
    """Shoe part of a boot: an upper that rises to the ankle over a thick sole. Left foot."""
    ankle = fig.p("foot_l")
    x0, back = ankle[0], ankle[2] - 0.078
    k = np.array([0.0, 0.03, 0.12, 0.26, 0.40, 0.52, 0.64, 0.76, 0.87, 0.95, 1.0])
    w = np.interp(k, [0, 0.03, 0.12, 0.26, 0.45, 0.70, 0.87, 0.95, 1.0], [0.55, 0.72, 0.80, 0.76, 0.84, 1.0, 0.90, 0.68, 0.42]) * width
    h = np.interp(k, [0, 0.03, 0.12, 0.26, 0.40, 0.52, 0.64, 0.76, 0.87, 0.95, 1.0], [0.085, 0.125, 0.150, 0.150, 0.138, 0.112, 0.090, 0.077, 0.070, 0.060, 0.044])
    turn = np.interp(k, [0, 0.5, 1.0], [-0.002, 0.004, -0.004])
    lift = 0.006 * smoothstep(0.80, 1.0, k)
    rings = []
    for i in range(len(k)):
        s, hh = sole, h[i] - sole
        prof = [(0.0, 0.0), (0.90, 0.0), (1.06, 0.006), (1.08, s - 0.004), (1.0, s), (0.99, s + 0.28 * hh), (0.86, s + 0.62 * hh), (0.52, s + 0.92 * hh)]
        arch = heel * smoothstep(0.30, 0.36, k[i]) * smoothstep(0.66, 0.58, k[i])
        pts = [(q * w[i], y + (arch if j < 3 else 0)) for j, (q, y) in enumerate(prof)]
        loop = pts + [(0.0, h[i])] + [(-q, y) for q, y in pts[:0:-1]]
        rings.append([(x0 + turn[i] + x, y + lift[i], back + k[i] * length) for x, y in loop])
    m = len(rings[0])
    names = ["sole"] * 4 + ["upper"] * (m - 8) + ["sole"] * 4
    part = geo.Part(smooth=42.0)
    grid = np.array(rings)
    base = part.grid(grid, lambda j, i: "black" if names[i] == "sole" else region, closed=True)
    part.cap(range(base, base + m), region)
    part.cap(range(base + (len(k) - 1) * m, base + len(k) * m), region, flip=True)
    if geo.signed_volume(part) < 0:
        part.reverse()
    toe = smoothstep(-0.035, 0.035, part.v[:, 2] - fig.p("ball_l")[2])
    return part, {"foot_l": 1 - toe, "ball_l": toe}
