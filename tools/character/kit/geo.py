"""Small modelling kernel: parts, wrap surfaces, plates, sweeps, gems and feathers.

Everything is authored in design space (see rig.py) and unposed into the bind pose at export time.
"""

import numpy as np

TAU = 2 * np.pi


def lin(hex_or_rgb):
    """sRGB colour (hex string or 0..1 triple) to linear."""
    if isinstance(hex_or_rgb, str):
        h = hex_or_rgb.lstrip("#")
        c = np.array([int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)])
    else:
        c = np.asarray(hex_or_rgb, float)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def unit(a):
    a = np.asarray(a, float)
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def lerp(a, b, t):
    return a + (b - a) * t


def curve(xs, ys):
    """Monotone-ish smooth interpolation through key points (cubic Hermite, clamped ends)."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    d = np.zeros_like(ys)
    h = np.diff(xs)
    s = (np.diff(ys, axis=0).T / h).T
    if len(xs) > 2:
        # Fritsch-Carlson style harmonic mean avoids overshoot.
        a, b = s[:-1], s[1:]
        same = (a * b) > 0
        w = (2 * a * b) / np.where(same, a + b, 1)
        d[1:-1] = np.where(same, w, 0)
    d[0], d[-1] = s[0], s[-1]

    def f(x):
        x = np.asarray(x, float)
        i = np.clip(np.searchsorted(xs, x, side="right") - 1, 0, len(xs) - 2)
        t = np.clip((x - xs[i]) / h[i], 0, 1)
        hh = h[i]
        if ys.ndim > 1:
            t, hh = t[..., None], hh[..., None]
        t2, t3 = t * t, t * t * t
        return ((2 * t3 - 3 * t2 + 1) * ys[i] + (t3 - 2 * t2 + t) * hh * d[i]
                + (-2 * t3 + 3 * t2) * ys[i + 1] + (t3 - t2) * hh * d[i + 1])

    return f


def catmull(points, n, closed=False):
    """Centripetal-free Catmull-Rom resampled to `n` points evenly spaced by arc length."""
    p = np.asarray(points, float)
    if closed:
        q = np.vstack([p[-1], p, p[0], p[1]])
    else:
        q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    segs = len(p) if closed else len(p) - 1
    out = []
    for i in range(segs):
        a, b, c, d = q[i:i + 4]
        t = np.linspace(0, 1, 24, endpoint=False)[:, None]
        out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t ** 2 + (3 * b - a - 3 * c + d) * t ** 3))
    out.append((p[0] if closed else p[-1])[None])
    return resample(np.vstack(out), n, closed)


def resample(poly, n, closed=False):
    s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(poly, axis=0), axis=1))])
    t = np.linspace(0, s[-1], n, endpoint=not closed)
    return np.column_stack([np.interp(t, s, poly[:, k]) for k in range(poly.shape[1])])


class Part:
    """Triangle mesh with per-vertex attributes in design space."""

    def __init__(self, v, tri, uv=None, color=None, mat="metal_armor", angle=40.0, outline=1.0, rect=None):
        self.v = np.asarray(v, float)
        self.tri = np.asarray(tri, int)
        n = len(self.v)
        self.uv = np.zeros((n, 2)) if uv is None else np.asarray(uv, float)
        self.rgb = np.ones((n, 3)) if color is None else np.broadcast_to(np.asarray(color, float), (n, 3)).copy()
        self.outline = np.broadcast_to(np.asarray(outline, float), (n,)).copy()
        self.mat = mat
        self.angle = angle
        self.rect = rect
        self.w = {}
        self.morphs = {}
        self.n = None
        self.s = None  # optional position along the part, used to weight chains

    # --- weights -------------------------------------------------------------------------------
    def rigid(self, bone):
        self.w = {bone: np.ones(len(self.v))}
        return self

    def blend(self, weights):
        """`weights`: {bone: scalar or per-vertex array}; normalised."""
        n = len(self.v)
        w = {b: np.broadcast_to(np.asarray(x, float), (n,)).copy() for b, x in weights.items()}
        s = np.maximum(sum(w.values()), 1e-9)
        self.w = {b: x / s for b, x in w.items()}
        return self

    # --- transforms ----------------------------------------------------------------------------
    def copy(self):
        q = Part(self.v.copy(), self.tri.copy(), self.uv.copy(), self.rgb.copy(), self.mat, self.angle,
                 self.outline.copy(), self.rect)
        q.w = {k: x.copy() for k, x in self.w.items()}
        q.n = None if self.n is None else self.n.copy()
        q.morphs = {k: x.copy() for k, x in self.morphs.items()}
        q.s = self.s
        return q

    def mirrored(self):
        q = self.copy()
        q.v[:, 0] *= -1
        if q.n is not None:
            q.n[:, 0] *= -1
        for m in q.morphs.values():
            m[:, 0] *= -1
        q.tri = q.tri[:, ::-1]
        q.w = {swap_side(b): x for b, x in q.w.items()}
        return q

    def moved(self, rot=None, offset=None, scale=1.0):
        q = self.copy()
        q.v = q.v * scale
        if rot is not None:
            q.v = q.v @ np.asarray(rot).T
            if q.n is not None:
                q.n = q.n @ np.asarray(rot).T
        if offset is not None:
            q.v = q.v + offset
        return q

    def tint(self, rgb):
        self.rgb = np.broadcast_to(np.asarray(rgb, float), self.rgb.shape).copy()
        return self


def swap_side(name):
    for a, b in (("_l", "_r"), ("_r", "_l")):
        if name.endswith(a):
            return name[:-2] + b
        if a + "_" in name:
            return name.replace(a + "_", b + "_", 1)
    return name


def join(parts):
    """Merges parts that share material, rect and smoothing."""
    base = parts[0]
    off, v, t, uv, rgb, ol = 0, [], [], [], [], []
    for p in parts:
        v.append(p.v), t.append(p.tri + off), uv.append(p.uv), rgb.append(p.rgb), ol.append(p.outline)
        off += len(p.v)
    q = Part(np.vstack(v), np.vstack(t), np.vstack(uv), np.vstack(rgb), base.mat, base.angle, np.concatenate(ol), base.rect)
    if base.n is not None:
        q.n = np.vstack([p.n for p in parts])
    if base.s is not None:
        q.s = np.concatenate([p.s for p in parts])
    bones = {b for p in parts for b in p.w}
    q.w = {b: np.concatenate([p.w.get(b, np.zeros(len(p.v))) for p in parts]) for b in bones}
    return q


def grid_tris(nu, nv, flip=False, closed_u=False):
    """Indices of a (nu, nv) vertex grid stored row-major as [iu * nv + iv]."""
    iu = np.arange(nu if closed_u else nu - 1)
    iv = np.arange(nv - 1)
    a, b = np.meshgrid(iu, iv, indexing="ij")
    a2 = (a + 1) % nu
    q = np.stack([a * nv + b, a2 * nv + b, a2 * nv + b + 1, a * nv + b + 1], -1).reshape(-1, 4)
    t = np.vstack([q[:, [0, 1, 2]], q[:, [0, 2, 3]]])
    return t[:, ::-1] if flip else t


def grid_normals(p, closed_u=False):
    """Area-independent vertex normals of a (nu, nv, 3) grid, du x dv."""
    if closed_u:
        du = np.roll(p, -1, 0) - np.roll(p, 1, 0)
    else:
        du = np.gradient(p, axis=0)
    dv = np.gradient(p, axis=1)
    return unit(np.cross(du, dv))


def grid_part(p, flip=False, closed_u=False, **kw):
    nu, nv = p.shape[:2]
    u, v = np.meshgrid(np.linspace(0, 1, nu), np.linspace(0, 1, nv), indexing="ij")
    return Part(p.reshape(-1, 3), grid_tris(nu, nv, flip, closed_u), np.stack([u, v], -1).reshape(-1, 2), **kw)


# ---------------------------------------------------------------------------------------------------
# Wrap surfaces


class Wrap:
    """Radial height field around an axis polyline: position = axis(t) + r(t, th) * dir(t, th).

    `th` = 0 looks along `front`, +90 degrees along the left of the character. `t` runs 0..1.
    """

    def __init__(self, axis, front, cast, nt=48, nth=72, blur=(1.5, 1.5), left=(1, 0, 0), rmax=0.3):
        axis = np.asarray(axis, float)
        self.axis = resample(axis, 65)
        self.length = np.linalg.norm(np.diff(self.axis, axis=0), axis=1).sum()
        d = unit(np.gradient(self.axis, axis=0))
        front = np.broadcast_to(np.asarray(front, float), d.shape)
        f = unit(front - (front * d).sum(1, keepdims=True) * d)
        lf = unit(np.cross(d, f))
        lf *= np.sign((lf @ np.asarray(left, float)))[:, None]
        self.f, self.l = f, lf
        self.ts = np.linspace(0, 1, nt)
        self.ths = np.linspace(-np.pi, np.pi, nth, endpoint=False)
        r = np.zeros((nt, nth))
        for i, t in enumerate(self.ts):
            o = self._ax(self.axis, t)
            fr, le = self._ax(f, t), self._ax(lf, t)
            for k, th in enumerate(self.ths):
                r[i, k] = cast(o, fr * np.cos(th) + le * np.sin(th), rmax)
        bad = ~np.isfinite(r)
        if bad.any():
            r[bad] = np.nanmedian(np.where(bad, np.nan, r))
        self.r = _blur(r, blur[0], blur[1])

    def _ax(self, a, t):
        x = np.clip(np.asarray(t, float), 0, 1) * (len(a) - 1)
        i = np.clip(x.astype(int), 0, len(a) - 2)
        k = (x - i)[..., None]
        return a[i] * (1 - k) + a[i + 1] * k

    def radius(self, t, th):
        t, th = np.broadcast_arrays(np.asarray(t, float), np.asarray(th, float))
        x = np.clip(t, 0, 1) * (len(self.ts) - 1)
        y = ((th + np.pi) % TAU) / TAU * len(self.ths)
        i = np.clip(x.astype(int), 0, len(self.ts) - 2)
        j = np.floor(y).astype(int)
        a, b = x - i, y - j
        j0, j1 = j % len(self.ths), (j + 1) % len(self.ths)
        r = self.r
        return (1 - a) * ((1 - b) * r[i, j0] + b * r[i, j1]) + a * ((1 - b) * r[i + 1, j0] + b * r[i + 1, j1])

    def __call__(self, t, th, off=0.0):
        t, th = np.broadcast_arrays(np.asarray(t, float), np.asarray(th, float))
        d = self._ax(self.f, t) * np.cos(th)[..., None] + self._ax(self.l, t) * np.sin(th)[..., None]
        # Extrapolate the axis linearly past its ends so plates may overhang.
        o = self._ax(self.axis, t)
        step = (self.axis[-1] - self.axis[-2]) * (len(self.axis) - 1)
        step0 = (self.axis[1] - self.axis[0]) * (len(self.axis) - 1)
        o = o + np.maximum(t - 1, 0)[..., None] * step + np.minimum(t, 0)[..., None] * step0
        return o + d * (self.radius(t, th) + off)[..., None]


def _blur(r, st, sth):
    def kernel(s):
        n = max(1, int(np.ceil(3 * s)))
        k = np.exp(-0.5 * (np.arange(-n, n + 1) / s) ** 2)
        return k / k.sum(), n

    if sth > 0:
        k, n = kernel(sth)
        r = sum(w * np.roll(r, s, 1) for w, s in zip(k, range(-n, n + 1)))
    if st > 0:
        k, n = kernel(st)
        p = np.pad(r, ((n, n), (0, 0)), mode="edge")
        r = sum(w * p[n + s:n + s + len(r)] for w, s in zip(k, range(-n, n + 1)))
    return r


# ---------------------------------------------------------------------------------------------------
# Plates and trims


def shell(front, normals, thick, rect=None, mat="metal_armor", angle=40.0, back=True, closed_u=False,
          uv=None, bevel=0.0, outline=1.0, flip=False):
    """Solid sheet from an outer point grid (nu, nv, 3). The rim gets the uv of the nearest border so
    painted trims wrap around the edge. `flip` when du x dv points inwards."""
    nu, nv = front.shape[:2]
    if uv is None:
        n1 = nu + 1 if closed_u else nu
        u, v = np.meshgrid(np.arange(nu) / (n1 - 1), np.linspace(0, 1, nv), indexing="ij")
        uv = np.stack([u, v], -1)
    if closed_u:  # duplicate the seam so the texture does not run backwards
        front = np.concatenate([front, front[:1]], 0)
        normals = np.concatenate([normals, normals[:1]], 0)
        uv = np.concatenate([uv, uv[:1] * [0, 1] + [1, 0]], 0)
        nu += 1
    inner = front - normals * (np.asarray(thick)[..., None] if np.ndim(thick) else thick)
    parts = [Part(front.reshape(-1, 3), grid_tris(nu, nv, flip), uv.reshape(-1, 2), mat=mat, angle=angle, rect=rect, outline=outline)]
    if back:
        parts.append(Part(inner.reshape(-1, 3), grid_tris(nu, nv, not flip), uv.reshape(-1, 2), mat=mat, angle=angle, rect=rect, outline=outline))
    # rim loop, ordered so that faces look outwards
    iu = np.arange(nu)
    iv = np.arange(nv)
    sides = [(np.stack([iu, np.zeros(nu, int)], 1)), (np.stack([np.full(nv, nu - 1), iv], 1)),
             (np.stack([iu[::-1], np.full(nu, nv - 1)], 1)), (np.stack([np.zeros(nv, int), iv[::-1]], 1))]
    if closed_u:
        sides = [sides[0], sides[2]]
    for s in sides:
        a, b = front[s[:, 0], s[:, 1]], inner[s[:, 0], s[:, 1]]
        g = np.stack([a, b], 1)
        t = uv[s[:, 0], s[:, 1]]
        parts.append(Part(g.reshape(-1, 3), grid_tris(len(s), 2, not flip), np.repeat(t, 2, 0), mat=mat, angle=angle, rect=rect, outline=outline))
    return join(parts)


def sweep(points, normals, profile, closed=False, scale=None, rect=None, mat="metal_armor", angle=50.0,
          cap=True, uv=None, outline=1.0):
    """Sweeps an open or closed 2D profile [(side, up), ...] along a curve lying on a surface."""
    p = np.asarray(points, float)
    n = unit(np.asarray(normals, float))
    if closed:
        tan = unit(np.roll(p, -1, 0) - np.roll(p, 1, 0))
    else:
        tan = unit(np.gradient(p, axis=0))
    side = unit(np.cross(n, tan))
    n = unit(np.cross(tan, side))
    prof = np.asarray(profile, float)
    k = np.ones(len(p)) if scale is None else np.asarray(scale, float)
    g = p[:, None] + side[:, None] * prof[None, :, :1] * k[:, None, None] + n[:, None] * prof[None, :, 1:] * k[:, None, None]
    m = len(prof)
    u = np.linspace(0, 1, len(p))
    v = np.linspace(0, 1, m)
    uvg = np.stack(np.meshgrid(u, v, indexing="ij"), -1).reshape(-1, 2) if uv is None else np.broadcast_to(uv, (len(p) * m, 2))
    parts = [Part(g.reshape(-1, 3), grid_tris(len(p), m, False, closed), uvg, mat=mat, angle=angle, rect=rect, outline=outline)]
    if cap and not closed and m > 2:
        fan = np.array([[0, i, i + 1] for i in range(1, m - 1)])
        for end, fl in ((0, True), (-1, False)):
            parts.append(Part(g[end], fan if fl else fan[:, ::-1], np.broadcast_to(uvg[0], (m, 2)), mat=mat, angle=angle, rect=rect, outline=outline))
    return join(parts)


def trim_profile(width, height):
    w, h = width / 2, height
    return [(-w, -h * 0.6), (-w * 0.62, h), (w * 0.62, h), (w, -h * 0.6)]


def tube_profile(r, k=6):
    a = np.linspace(0, TAU, k + 1)
    return np.column_stack([np.cos(a), -np.sin(a)]) * r


def tube(points, r, k=6, up=(0, 0, 1), scale=None, **kw):
    """Round tube along a free curve."""
    p = np.asarray(points, float)
    n = _transported(p, up)
    return sweep(p, n, tube_profile(r, k), scale=scale, **kw)


def _transported(p, up):
    """Rotation-minimising frame normals."""
    tan = unit(np.gradient(p, axis=0))
    n = np.zeros_like(p)
    u = np.asarray(up, float)
    if abs(tan[0] @ unit(u)) > 0.95:
        u = np.array([1.0, 0, 0])
    n[0] = unit(u - (u @ tan[0]) * tan[0])
    for i in range(1, len(p)):
        v = n[i - 1] - (n[i - 1] @ tan[i]) * tan[i]
        n[i] = unit(v)
    return n


def leaf(spine, normals, width, thick, nseg=8, ridge=0.35, curl=0.0, rect=None, mat="metal_armor",
         angle=45.0, back=True, side_dir=None, uv_axis=True, outline=1.0):
    """Feather or blade: a tapered sheet along `spine` with a raised midrib and sharp tip.

    `width(s)` is the full width along s in 0..1; `ridge` is the midrib height relative to `thick`.
    `curl` lowers the edges (positive) as a fraction of the local width.
    """
    p = resample(np.asarray(spine, float), nseg + 1) if len(spine) != nseg + 1 else np.asarray(spine, float)
    s = np.linspace(0, 1, nseg + 1)
    n = np.asarray(normals, float)
    if n.ndim == 1:
        n = np.broadcast_to(n, p.shape)
    elif len(n) != len(p):
        n = resample(n, nseg + 1)
    tan = unit(np.gradient(p, axis=0))
    side = unit(np.cross(n, tan)) if side_dir is None else unit(np.broadcast_to(side_dir, p.shape))
    n = unit(np.cross(tan, side))
    w = np.array([width(x) for x in s]) * 0.5
    x = np.array([-1.0, -0.55, 0.0, 0.55, 1.0])
    h = np.array([0.0, 0.62, 1.0, 0.62, 0.0])
    top = p[:, None] + side[:, None] * (x[None, :, None] * w[:, None, None]) \
        + n[:, None] * (thick * (0.35 + (1 + ridge) * h[None, :, None]) - curl * (x[None, :, None] ** 2) * w[:, None, None]) 
    bot = p[:, None] + side[:, None] * (x[None, :, None] * w[:, None, None]) - n[:, None] * (curl * (x[None, :, None] ** 2) * w[:, None, None])
    u, v = np.meshgrid(s, np.linspace(0, 1, 5), indexing="ij")
    uv = np.stack([u, v], -1).reshape(-1, 2)
    m = nseg + 1
    parts = [Part(top.reshape(-1, 3), grid_tris(m, 5, False), uv, mat=mat, angle=angle, rect=rect, outline=outline)]
    if back:
        parts.append(Part(bot.reshape(-1, 3), grid_tris(m, 5, True), uv, mat=mat, angle=angle, rect=rect, outline=outline))
    for col, fl in ((0, True), (4, False)):
        e = np.stack([top[:, col], bot[:, col]], 1)
        parts.append(Part(e.reshape(-1, 3), grid_tris(m, 2, fl), np.repeat(uv.reshape(m, 5, 2)[:, col], 2, 0), mat=mat, angle=angle, rect=rect, outline=outline))
    return join(parts)


def feather_width(w, belly=0.45, root=0.35):
    """Width profile: narrow root, full belly, pointed tip."""
    f = curve([0, belly, 0.8, 1.0], [root, 1.0, 0.55, 0.0])
    return lambda s: float(max(f(s), 0.0)) * w


def gem(outline_xy, height, table=0.45, depth=0.0, mat="crystal_blue"):
    """Faceted cabochon from a convex 2D outline, in local xy with +Z outwards."""
    o = np.asarray(outline_xy, float)
    m = len(o)
    c = o.mean(0)
    inner = c + (o - c) * table
    v = np.vstack([np.column_stack([o, np.full(m, -depth)]), np.column_stack([inner, np.full(m, height)]), [[*c, height * 1.12]]])
    t = []
    for i in range(m):
        j = (i + 1) % m
        t += [[i, j, m + j], [i, m + j, m + i], [m + i, m + j, 2 * m]]
    return Part(v, t, mat=mat, angle=5.0)


def rhombus(w, h, pinch=0.0):
    """Diamond outline, counter-clockwise; `pinch` pulls the edge midpoints in (four-point star)."""
    a = np.array([(w / 2, 0), (0, h / 2), (-w / 2, 0), (0, -h / 2)], float)
    if pinch <= 0:
        return a
    out = []
    for i in range(4):
        b = a[(i + 1) % 4]
        out += [a[i], (a[i] + b) / 2 * (1 - pinch)]
    return np.array(out)


def frame_plate(outline_xy, inner_scale, height, bevel=0.3, thick=0.004, rect=None, mat="metal_armor"):
    """Raised rim around an outline (bezel): outer slope, flat top, inner slope."""
    o = np.asarray(outline_xy, float)
    c = np.zeros(2)
    m = len(o)
    rings = [(1.0, -thick), (1.0, 0.25 * height), (1 - (1 - inner_scale) * bevel, height),
             (inner_scale + (1 - inner_scale) * bevel * 0.6, height), (inner_scale, 0.2 * height)]
    p = np.stack([np.column_stack([c + (o - c) * k, np.full(m, z)]) for k, z in rings], 1)
    return Part(p.reshape(-1, 3), grid_tris(m, len(rings), False, True), mat=mat, angle=30.0, rect=rect)


def frame_at(point, normal, up=(0, 1, 0)):
    """Rotation whose columns are (right, up, normal)."""
    z = unit(normal)
    x = unit(np.cross(np.asarray(up, float), z))
    return np.column_stack([x, np.cross(z, x), z])


def place(part, point, normal, up=(0, 1, 0)):
    return part.moved(frame_at(point, normal, up), np.asarray(point, float))


# ---------------------------------------------------------------------------------------------------
# Normals and export


def corner_normals(v, tri, angle_deg):
    """Per-corner normals, averaged over faces sharing the position within the crease angle."""
    p = v[tri]
    fn = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    area = np.linalg.norm(fn, axis=1)
    ok = area > 1e-14
    fu = np.where(ok[:, None], fn / np.maximum(area, 1e-20)[:, None], 0)
    # Angle weights make the result independent of the triangulation.
    e = [unit(p[:, (k + 1) % 3] - p[:, k]) for k in range(3)]
    ang = np.stack([np.arccos(np.clip(-(e[k] * e[(k + 2) % 3]).sum(1), -1, 1)) for k in range(3)], 1)
    _, pid = np.unique(np.round(v / 1e-5).astype(np.int64), axis=0, return_inverse=True)
    pid = pid.reshape(-1)
    cid = pid[tri].reshape(-1)
    order = np.argsort(cid, kind="stable")
    starts = np.flatnonzero(np.r_[True, np.diff(cid[order]) != 0])
    ends = np.r_[starts[1:], len(order)]
    out = np.zeros((len(tri) * 3, 3))
    cos = np.cos(np.radians(angle_deg))
    face_of = np.repeat(np.arange(len(tri)), 3)
    aw = ang.reshape(-1) * ok[face_of]
    for a, b in zip(starts, ends):
        c = order[a:b]
        f = fu[face_of[c]]
        m = (f @ f.T) > cos
        s = (m * aw[c][None]) @ f
        l = np.linalg.norm(s, axis=1, keepdims=True)
        out[c] = np.where(l > 1e-9, s / np.maximum(l, 1e-9), f)
    return out.reshape(-1, 3, 3), ok


def finalize(part):
    """Splits vertices where normals differ and drops degenerate triangles. Returns a dict."""
    v, tri = part.v, part.tri
    if part.n is None:
        cn, ok = corner_normals(v, tri, part.angle)
        tri, cn = tri[ok], cn[ok]
        idx = tri.reshape(-1)
        key = np.column_stack([idx, np.round(cn.reshape(-1, 3) * 512).astype(int)])
        _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
        src = idx[first]
        n = cn.reshape(-1, 3)[first]
        tri = inv.reshape(-1, 3)
    else:
        src = np.arange(len(v))
        n = part.n
    return {"v": v[src], "n": unit(n), "uv": part.uv[src], "rgb": part.rgb[src], "outline": part.outline[src],
            "tri": tri, "w": {b: x[src] for b, x in part.w.items()},
            "morphs": {k: x[src] for k, x in part.morphs.items()}}


def box(lower, upper):
    """Tapered block from two (min, max) corner pairs given as lower and upper rectangles (x, y, z)."""
    (a, b), (c, d) = np.asarray(lower, float), np.asarray(upper, float)
    v = np.array([[a[0], a[1], a[2]], [b[0], a[1], a[2]], [b[0], b[1], b[2]], [a[0], b[1], b[2]],
                  [c[0], c[1], c[2]], [d[0], c[1], c[2]], [d[0], d[1], d[2]], [c[0], d[1], d[2]]])
    q = [[0, 1, 2, 3], [4, 7, 6, 5], [3, 2, 6, 7], [1, 0, 4, 5], [2, 1, 5, 6], [0, 3, 7, 4]]
    t = [[x[0], x[1], x[2]] for x in q] + [[x[0], x[2], x[3]] for x in q]
    return Part(v, t, angle=10)


def decimate(v, tri, ratio, symmetry=True):
    """Quadric edge collapse with Blender, optionally keeping left/right symmetry."""
    import bpy
    me = bpy.data.meshes.new("decimate")
    me.from_pydata(np.asarray(v).tolist(), [], np.asarray(tri).tolist())
    ob = bpy.data.objects.new("decimate", me)
    bpy.context.scene.collection.objects.link(ob)
    md = ob.modifiers.new("decimate", "DECIMATE")
    md.ratio = ratio
    md.use_symmetry = symmetry
    md.symmetry_axis = "X"
    md.use_collapse_triangulate = True
    q = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    out = np.empty(len(q.vertices) * 3)
    q.vertices.foreach_get("co", out)
    t = np.array([p.vertices[:] for p in q.polygons])
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(me)
    return out.reshape(-1, 3), t


def clip_mesh(v, tri, s, w=None):
    """Keeps the region where the per-vertex field `s` > 0, cutting triangles exactly on s = 0.

    Returns (vertices, triangles, weights, source parameter) with new vertices interpolated.
    """
    s = np.asarray(s, float)
    s = np.where(np.abs(s) < 1e-7, 1e-7, s)
    pos = s > 0
    cnt = pos[tri].sum(1)
    new_v, new_w, cache, out = [], [], {}, [tri[cnt == 3]]
    base = len(v)

    def cut(a, b):
        k = (a, b) if a < b else (b, a)
        if k not in cache:
            t = s[k[0]] / (s[k[0]] - s[k[1]])
            cache[k] = base + len(new_v)
            new_v.append(v[k[0]] + (v[k[1]] - v[k[0]]) * t)
            if w is not None:
                new_w.append(w[k[0]] + (w[k[1]] - w[k[0]]) * t)
        return cache[k]

    extra = []
    for t in tri[(cnt == 1) | (cnt == 2)]:
        f = [bool(pos[i]) for i in t]
        k = f.index(True) if sum(f) == 1 else f.index(False)
        a, b, c = int(t[k]), int(t[(k + 1) % 3]), int(t[(k + 2) % 3])
        ab, ca = cut(a, b), cut(c, a)
        if sum(f) == 1:
            extra.append([a, ab, ca])
        else:
            extra += [[ab, b, c], [ab, c, ca]]
    if extra:
        out.append(np.array(extra))
    t = np.vstack(out)
    vv = np.vstack([v, new_v]) if new_v else v
    ww = None if w is None else (np.vstack([w, new_w]) if new_w else w)
    used, inv = np.unique(t, return_inverse=True)
    return vv[used], inv.reshape(-1, 3), None if ww is None else ww[used]


def boundary_loops(v, tri):
    """Ordered open edges of a mesh as lists of vertex indices."""
    e = np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    seen = {(a, b) for a, b in e.tolist()}
    nxt = {a: b for a, b in seen if (b, a) not in seen}
    loops = []
    while nxt:
        a = next(iter(nxt))
        loop = [a]
        b = nxt.pop(a)
        while b in nxt:
            loop.append(b)
            b = nxt.pop(b)
        loops.append(loop)
    return loops
