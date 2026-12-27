"""Hair: locks, sheets and the cap on the scalp. All of them bring weights, colours and texture places.

Points are in *face space* (skull.py: chin y = 1.455, crown 1.709, +z front) while hair lies on the
head; `design=True` takes design space, for hair that hangs along the spring chains."""

import numpy as np

import skull
from kits import bgeo, bpaint
from piece import Part

catmull, grid_tris, lerp, smoothstep, unit = bgeo.catmull, bgeo.grid_tris, bgeo.lerp, bgeo.smoothstep, bgeo.unit
WIDE = .35              # metres of hair that the texture covers across


def on_skull(points, off=0.0):
    """Path over the scalp through (azimuth, elevation) in degrees: points and normals."""
    q = np.asarray(points, float)
    return skull.around(q[:, 0], q[:, 1], off)


def comb(keys, n, off=0.0):
    """Smooth path on the scalp: `keys` are (azimuth, elevation, lift in metres)."""
    q = catmull(np.asarray(keys, float), n)
    return skull.around(q[:, 0], q[:, 1], q[:, 2] + off)


def _colour(q, s, root, tip):
    q.rgb[:] = 1
    q.rgb[:, 0] = lerp(root, tip, np.clip(s, 0, 1))


def _hair(fig, v, tri, uv, n, s, chains, start, root, tip, outline, design, **kw):
    v = v if design else fig.head(v)
    q = Part(v, tri, "hair_main", np.clip(uv, .002, .998), area=True, follow="hair", n=n, outline=outline, **kw)
    if chains:
        q.w = fig.chain_weights(v, chains, start)
    _colour(q, s, root, tip)
    return q


def lock(fig, points, width, thick=.006, out=None, taper=(.6, 1.0, .75, .03), n=14, sides=8, u=.5, chains=(), start=0.0, root=0.0, tip=1.0,
         rounding=.45, outline=.8, design=False):
    """One clump along `points` (keys of a smooth curve, root first).

    out     direction away from the head: a vector per key, one for all, or None for radial
    taper   width at root, one third, two thirds, tip, relative to `width`
    u       place across the texture; give neighbours different ones
    chains  spring chains it hangs from, for example ("spring_hair_back_b",); empty: fixed to the head
    start   metres of the chain that still follow the head
    root, tip   place in the colour gradient of the hair (COLOR_0.r)
    rounding    0..1, how much the shading follows the head instead of the clump"""
    keys = np.asarray(points, float)
    p = catmull(keys, n)
    centre = fig.head(skull.CENTER) if design else skull.CENTER
    if out is None:
        up = unit((p - centre) * [1, .55, 1])
    else:
        out = np.broadcast_to(np.asarray(out, float), keys.shape)
        up = unit(catmull(out, n))
    tan = unit(np.gradient(p, axis=0))
    side = unit(np.cross(tan, up))
    up = np.cross(side, tan)
    s = np.linspace(0, 1, n)
    k = np.interp(s, [0, .33, .67, 1], taper)
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False) + np.pi / sides
    ca, sa = np.sign(np.cos(a)) * np.abs(np.cos(a)) ** .8, np.sin(a)
    # Flat below, domed above.
    sa = np.where(sa < 0, .55 * sa, sa)
    g = p[:, None] + side[:, None] * (ca[:, None] * (width / 2 * k)[:, None, None]) + up[:, None] * (sa[:, None] * (thick * k ** .7)[:, None, None])
    nr = unit(side[:, None] * ca[:, None] * .8 + up[:, None] * sa[:, None])
    radial = unit((p - centre) * [1, .7, 1])[:, None]
    nr = unit(lerp(nr, radial, rounding * np.clip(sa, 0, 1)[:, None]))
    g, nr = np.concatenate([g, g[:, :1]], 1), np.concatenate([nr, nr[:, :1]], 1)
    m = sides + 1
    tri = grid_tris(n, m)
    v = g.reshape(-1, 3)
    f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    if (f * nr.reshape(-1, 3)[tri[:, 0]]).sum() < 0:
        tri = tri[:, ::-1]
    # Close both ends.
    caps = [[0, j, j + 1] for j in range(1, sides - 1)]
    last = (n - 1) * m
    caps += [[last, last + j + 1, last + j] for j in range(1, sides - 1)]
    c = np.array(caps)
    if (np.cross(v[c[0, 1]] - v[c[0, 0]], v[c[0, 2]] - v[c[0, 0]]) @ tan[0]) > 0:
        c = c[:, ::-1]
    tri = np.vstack([tri, c])
    # The lower half repeats the drawing of the upper one.
    across = np.r_[ca, ca[0]]
    uv = np.stack(np.broadcast_arrays(u + across[None] * (width / WIDE / 2), .02 + .96 * s[:, None]), -1).reshape(-1, 2)
    ink = np.repeat(np.clip(outline * np.minimum(1, width * k / .010), .05, 1), m)
    return _hair(fig, v, tri, uv, nr.reshape(-1, 3), np.repeat(s, m), chains, start, root, tip, ink, design)


def sheet(fig, left, right, bulge=.10, thick=.006, cols=9, n=16, u=.5, waves=2.5, relief=.0025, chains=(), start=0.0, root=0.0, tip=1.0, out=None,
          rounding=.5, outline=.8, design=False, points=0.0):
    """A broad panel between two borders (same number of keys, root first), with an inside.

    bulge    how far the middle stands out, relative to the width
    waves, relief   number and height of the strands modelled across it
    points   metres the lower border is cut into tips"""
    a, b = catmull(np.asarray(left, float), n), catmull(np.asarray(right, float), n)
    x = np.linspace(0, 1, cols)
    centre = fig.head(skull.CENTER) if design else skull.CENTER
    mid = (a + b) / 2
    up = unit((mid - centre) * [1, .45, 1]) if out is None else unit(np.broadcast_to(np.asarray(out, float), mid.shape))
    wide = np.linalg.norm(b - a, axis=1)
    s = np.linspace(0, 1, n)
    g = a[:, None] + (b - a)[:, None] * x[None, :, None]
    lift = wide[:, None] * bulge * 4 * x * (1 - x) + relief * np.abs(np.sin(np.pi * waves * x)) * smoothstep(0, .25, s)[:, None]
    g = g + up[:, None] * lift[..., None]
    tan = unit(np.gradient(g, axis=0))
    g = g + tan * (points * np.abs(np.sin(np.pi * waves * x))[None] * smoothstep(.7, 1, s)[:, None])[..., None]
    nr = bgeo.grid_normals(g)
    if (nr * up[:, None]).sum() < 0:
        nr = -nr
    edge = np.minimum(1, 5 * np.minimum(x, 1 - x))[None] * lerp(1, .25, smoothstep(.75, 1, s))[:, None]
    back = g - nr * (thick * np.maximum(edge, .06))[..., None]
    front_n = unit(lerp(nr, unit((g - centre) * [1, .7, 1]), rounding))
    v = np.vstack([g.reshape(-1, 3), back.reshape(-1, 3)])
    t = grid_tris(n, cols)
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    if (f * nr.reshape(-1, 3)[t[:, 0]]).sum() < 0:
        t = t[:, ::-1]
    N = n * cols
    rim = np.r_[np.arange(cols), np.arange(1, n) * cols + cols - 1, (n - 1) * cols + np.arange(cols - 2, -1, -1), np.arange(n - 2, 0, -1) * cols]
    r2 = np.roll(rim, -1)
    walls = np.vstack([np.column_stack([rim, r2, r2 + N]), np.column_stack([rim, r2 + N, rim + N])])
    q = v[walls]
    fw = np.cross(q[:, 1] - q[:, 0], q[:, 2] - q[:, 0])
    if (fw * (q.mean(1) - g.mean((0, 1)))).sum() < 0:
        walls = walls[:, ::-1]
    tri = np.vstack([t, t[:, ::-1] + N, walls])
    uv = np.stack(np.broadcast_arrays(u + (x[None] - .5) * wide.mean() / WIDE, .02 + .96 * s[:, None]), -1).reshape(-1, 2)
    nn = np.vstack([front_n.reshape(-1, 3), -nr.reshape(-1, 3)])
    ss = np.repeat(s, cols)
    return _hair(fig, v, tri, np.vstack([uv, uv]), nn, np.r_[ss, ss], chains, start, root, tip, outline, design)


def cap(fig, hairline, volume=.012, parting=None, columns=64, rows=14, root=0.0, tip=.35, relief=.0012, strands=26, crown=(180.0, 68.0)):
    """The scalp: a closed cap from the hairline to the crown, so that no skull shows between locks.

    hairline  function azimuth in degrees (0 face, 90 left ear, 180 nape) -> elevation of its border
    volume    metres above the skull: a number or a function (azimuth, elevation)
    parting   None or the azimuth where the hair is parted on the forehead: a drawn groove
    crown     azimuth and elevation of the whorl where the strands start"""
    az = np.linspace(-180, 180, columns + 1)
    s = np.linspace(0, 1, rows)
    c, _ = skull.around(*crown)
    low, _ = skull.around(az, hairline(az))
    # Great circles from the crown to the hairline.
    d0, d1 = unit(c - skull.CENTER), unit(low - skull.CENTER)
    ang = np.arccos(np.clip(d1 @ d0, -1, 1))[:, None, None]
    S = np.maximum(s, 1e-3)[None, :, None]
    d = (np.sin((1 - S) * ang) * d0 + np.sin(S * ang) * d1[:, None]) / np.maximum(np.sin(ang), 1e-4)
    d = unit(d)
    el = np.degrees(np.arcsin(np.clip(d[..., 1], -1, 1)))
    a = np.degrees(np.arctan2(d[..., 0], d[..., 2]))
    lift = volume(a, el) if callable(volume) else np.full(a.shape, float(volume))
    lift = lift * smoothstep(1.04, .80, s)[None] + .0012
    wave = np.abs(np.sin(np.radians(az)[:, None] * strands / 2 + 1.5 * s[None]))
    lift = lift + relief * wave * smoothstep(.05, .3, s)[None]
    if parting is not None:
        gap = np.abs((az - parting + 180) % 360 - 180)[:, None]
        lift = lift - .5 * lift * np.exp(-(gap / 5.0) ** 2) * smoothstep(.0, .2, s)[None]
    g, nr = skull.around(a, el, lift)
    # The border turns into the skin.
    under, _ = skull.around(a[:, -1], el[:, -1] - .5, -.003)
    g = np.concatenate([g, under[:, None]], 1)
    nr = np.concatenate([nr, nr[:, -1:]], 1)
    m = rows + 1
    t = grid_tris(columns + 1, m)
    v = g.reshape(-1, 3)
    f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    if (f * nr.reshape(-1, 3)[t[:, 0]]).sum() < 0:
        t = t[:, ::-1]
    S = np.r_[s, 1.0]
    # Strands fan out from the crown: mirrored so that the drawing meets itself behind.
    uu = np.abs(az) / 180 * .9 + .05
    uv = np.stack(np.broadcast_arrays(uu[:, None], .02 + .5 * S[None]), -1).reshape(-1, 2)
    ink = np.tile(np.r_[np.full(rows - 1, .8), .4, 0], columns + 1)
    return _hair(fig, v, t, uv, nr.reshape(-1, 3), np.tile(S, columns + 1), (), 0, root, tip, ink, False)


def images(scale=1, seed=3):
    """The drawing of the strands for a module: `images = strands.images`. Runs from the root at the
    top to the tip; nearly white, soft bands and a few sharp lines."""
    h, w = 1920, 2048
    rng = np.random.default_rng(seed)
    u, v = np.arange(w) / w, np.arange(h) / h
    tone = np.zeros((h, w), np.float32)
    bend = .006 * np.sin(2 * np.pi * v)[:, None]
    for count, sharp, amount in ((26, 1.0, .10), (70, 1.6, .08), (190, 2.0, .05)):
        phase, strength = rng.uniform(0, 1, count + 1), rng.uniform(.3, 1, count + 1)
        x = (u[None] + bend * rng.uniform(.5, 1.5)) * count
        i = np.floor(x).astype(int) % count
        band = np.abs(2 * ((x + .15 * phase[i]) % 1) - 1) ** sharp
        tone += amount * strength[i] * band
    for _ in range(90):
        x0, y0, length = rng.uniform(), rng.uniform(-.2, .7), rng.uniform(.25, .7)
        width = rng.uniform(.0006, .0016)
        t = np.clip((v - y0) / length, 0, 1)
        line = np.exp(-(((u[None] - x0 - bend) / width) ** 2)) * (np.sin(np.pi * t) ** .6)[:, None]
        tone += .22 * line.astype(np.float32)
    c = 1 - tone + .02 * bpaint.value_noise(h, w, 40, rng)
    shade = np.stack([c, c ** 1.12, c ** 1.05], -1)
    return {"hair": {"base": np.clip(shade, .3, 1).astype(np.float32)}}
