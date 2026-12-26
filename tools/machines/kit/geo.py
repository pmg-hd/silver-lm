"""Geometry kit: every piece is a stack of grids and caps with regions, unwrapped in metres.

A *region* names what a face is made of ("stone", "knot", "gold", "silver", "dark", "crystal",
"glow"...); `paint.py` turns regions into textures and `model.py` into materials.

Local axes of every form: +Y up, +Z front, +X outwards. Forms are swept along `v`, which grows
downwards (y = -v), and around `u`, an angle that is 0 at the front and grows towards +X.
"""

import numpy as np

TAU = 2 * np.pi


def rad(*degrees):
    return np.radians(degrees) if len(degrees) > 1 else np.radians(degrees[0])


def smooth_interp(x, xs, ys):
    """Monotone cubic interpolation (Fritsch-Carlson); `ys` may have several columns."""
    xs, ys = np.asarray(xs, float), np.asarray(ys, float)
    if ys.ndim == 1:
        return smooth_interp(x, xs, ys[:, None])[..., 0]
    h = np.diff(xs)[:, None]
    d = np.diff(ys, axis=0) / h
    m = np.zeros_like(ys)
    m[0], m[-1] = d[0], d[-1]
    if len(xs) > 2:
        w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
        same = d[:-1] * d[1:] > 0
        with np.errstate(divide="ignore", invalid="ignore"):
            mean = (w1 + w2) / (w1 / d[:-1] + w2 / d[1:])
        m[1:-1] = np.where(same, mean, 0.0)
    x = np.clip(np.asarray(x, float), xs[0], xs[-1])
    i = np.clip(np.searchsorted(xs, x, side="right") - 1, 0, len(xs) - 2)
    t = ((x - xs[i]) / h[i, 0])[..., None]
    a, b, k = ys[i], ys[i + 1], h[i]
    t2, t3 = t * t, t * t * t
    return ((2 * t3 - 3 * t2 + 1) * a + (t3 - 2 * t2 + t) * k * m[i]
            + (3 * t2 - 2 * t3) * b + (t3 - t2) * k * m[i + 1])


class Form:
    """Tube with a superelliptic section. Rows: (v, cx, cz, rx, r_front, r_back, exponent)."""

    def __init__(self, rows, keel=None, scale=1.0):
        rows = np.array(sorted(rows), float)
        rows[:, :6] *= scale
        self.v, self.rows = rows[:, 0], rows[:, 1:]
        self.keel = keel    # optional f(u, v) -> extra radius

    def __call__(self, u, v, off=0.0):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        cx, cz, rx, rf, rb, n = np.moveaxis(smooth_interp(v, self.v, self.rows), -1, 0)
        grow = off + (self.keel(u, v) if self.keel else 0.0)
        s, c = np.sin(u), np.cos(u)
        x = cx + np.sign(s) * np.abs(s) ** (2 / n) * np.maximum(rx + grow, 1e-4)
        z = cz + np.sign(c) * np.abs(c) ** (2 / n) * np.maximum(np.where(c > 0, rf, rb) + grow, 1e-4)
        return np.stack([x, -v, z], -1)


def circle(radius):
    return Form([(-10, 0, 0, radius, radius, radius, 2), (10, 0, 0, radius, radius, radius, 2)])


class Part:
    """Vertices, faces and per face attributes of one rigid (or two-bone) piece."""

    def __init__(self, bones=None, smooth=48.0):
        self.v = np.zeros((0, 3))
        self.faces, self.region, self.uv, self.pat, self.density = [], [], [], [], []
        self.bones = dict(bones) if bones else {}
        self.smooth = smooth
        self.charts = 0
        self.shared = None      # part whose texture space this one reuses (mirrored copies)

    # --- assembly -------------------------------------------------------------------------------

    def chart(self):
        self.charts += 1
        return self.charts * 100.0

    def add_verts(self, points):
        base = len(self.v)
        self.v = np.vstack([self.v, np.asarray(points, float).reshape(-1, 3)])
        return base

    def face(self, idx, region, uv, pat=None, density=1.0):
        self.faces.append(tuple(int(i) for i in idx))
        self.region.append(region)
        self.uv.append(np.asarray(uv, float) * 1.0)
        self.pat.append(None if pat is None else np.asarray(pat, float))
        self.density.append(density)

    def grid(self, points, region, closed=False, flip=False, density=1.0, pat=None, pieces=1):
        """`points[j][i]`: j downwards, i towards +X seen from outside. `region` is a name or a
        function (j, i) -> name or None to skip the face. `pat` is an array [j][i][2]. Long shapes
        are cut into `pieces` charts so that they pack well."""
        p = np.asarray(points, float)
        m, n = p.shape[:2]
        base = self.add_verts(p)
        ring = np.concatenate([p, p[:, :1]], 1) if closed else p
        du = np.linalg.norm(np.diff(ring, axis=1), axis=2)
        along = np.concatenate([np.zeros((m, 1)), np.cumsum(du, 1)], 1)
        along -= along[:, -1:] / 2
        dv = np.linalg.norm(np.diff(ring, axis=0), axis=2).mean(1)
        down = np.concatenate([[0.0], np.cumsum(dv)])
        charts = [self.chart() for _ in range(pieces)]
        cols = n if closed else n - 1
        for j in range(m - 1):
            off = charts[min(int(down[j] / max(down[-1], 1e-9) * pieces), pieces - 1)]
            for i in range(cols):
                name = region(j, i) if callable(region) else region
                if name is None:
                    continue
                k = (i + 1) % n
                corners = [(j, i, i), (j + 1, i, i), (j + 1, k, i + 1), (j, k, i + 1)]
                if flip:
                    corners.reverse()
                self.face([base + a * n + b for a, b, _ in corners], name,
                          [(off + along[a, c], -down[a]) for a, _, c in corners],
                          None if pat is None else [pat[a][c] for a, _, c in corners], density)
        return base

    def cap(self, loop, region, flip=False, density=1.0, pat_scale=None, axes=None, inset=None):
        """Closes a loop of vertex indices with one polygon (triangulated on export). `inset` =
        (distance towards the centre, lift along the normal) adds a chamfer ring first."""
        loop = list(loop)
        p = self.v[loop]
        c = p.mean(0)
        normal = np.zeros(3)
        for a, b in zip(p, np.roll(p, -1, 0)):
            normal += np.cross(a - c, b - c)
        normal /= max(np.linalg.norm(normal), 1e-12)
        if flip:
            loop.reverse()
            p, normal = p[::-1], -normal
        if axes is None:
            right = np.cross([0.0, 1.0, 0.0], normal)
            if np.linalg.norm(right) < 0.2:
                right = np.array([1.0, 0.0, 0.0])
            right = right - normal * (right @ normal)
            right /= np.linalg.norm(right)
            axes = (right, np.cross(normal, right))
        off = self.chart()
        flat = lambda q: np.stack([(q - c) @ axes[0], (q - c) @ axes[1]], -1)
        if inset:
            d = p - c
            r = np.linalg.norm(d, axis=1, keepdims=True)
            q = c + d * np.maximum(1 - inset[0] / np.maximum(r, 1e-9), 0.05) + normal * inset[1]
            base = self.add_verts(q)
            k = len(loop)
            fp, fq = flat(p), flat(q)
            for i in range(k):
                j = (i + 1) % k
                uv = np.array([fp[i], fp[j], fq[j], fq[i]])
                self.face([loop[i], loop[j], base + j, base + i], region, uv + [off, 0],
                          None if pat_scale is None else uv / pat_scale, density)
            loop, p = [base + i for i in range(k)], q
        uv = flat(p)
        self.face(loop, region, uv + [off, 0], None if pat_scale is None else uv / pat_scale, density)

    # --- editing --------------------------------------------------------------------------------

    def transform(self, m):
        m = np.asarray(m, float)
        if m.shape == (3, 3):
            self.v = self.v @ m.T
        else:
            self.v = self.v @ m[:3, :3].T + m[:3, 3]
        if np.linalg.det(m[:3, :3]) < 0:
            self.reverse()
        return self

    def move(self, x=0.0, y=0.0, z=0.0):
        self.v = self.v + [x, y, z]
        return self

    def reverse(self):
        self.faces = [f[::-1] for f in self.faces]
        self.uv = [u[::-1] for u in self.uv]
        self.pat = [None if p is None else p[::-1] for p in self.pat]

    def mirrored(self):
        """Copy for the other side of the body. It keeps the UVs, hence the same texels."""
        out = Part(smooth=self.smooth)
        swap = {"_l": "_r", "_r": "_l"}
        out.bones = {b[:-2] + swap[b[-2:]] if b[-2:] in swap else b: w for b, w in self.bones.items()}
        out.v = self.v * [-1, 1, 1]
        out.faces, out.uv, out.pat = list(self.faces), list(self.uv), list(self.pat)
        out.region, out.density, out.charts = list(self.region), list(self.density), self.charts
        out.reverse()
        out.shared = self
        return out

    def cut(self, point, normal, region=None, radius=None):
        """Breaks off everything beyond a plane by flattening it onto the plane."""
        n = np.asarray(normal, float)
        n = n / np.linalg.norm(n)
        point = np.asarray(point, float)
        d = (self.v - point) @ n
        hit = d > 0
        if radius is not None:
            hit &= np.linalg.norm(self.v - point, axis=1) < radius
        self.v[hit] -= d[hit, None] * n
        if region:
            for k, f in enumerate(self.faces):
                if all(hit[i] for i in f):
                    self.region[k] = region
                    self.pat[k] = None
        return self

    def weights(self, **bones):
        self.bones = bones
        return self


# --- pieces -------------------------------------------------------------------------------------

def wrap(form, rows, nu, region="stone", top=None, bottom=None, u0=0.0, pat=1.0, density=1.0, smooth=48.0,
         repeats=None):
    """Closed ring of a form. `rows` = [(v, offset[, region of the strip below])...]."""
    part = Part(smooth=smooth)
    u = u0 + np.arange(nu) * TAU / nu
    v = np.array([r[0] for r in rows], float)
    off = np.array([r[1] for r in rows], float)
    names = [r[2] if len(r) > 2 and r[2] else region for r in rows]
    p = form(u[None, :], v[:, None], off[:, None])
    length = np.linalg.norm(np.diff(np.concatenate([p, p[:, :1]], 1), axis=1), axis=2)
    pats = np.zeros((len(rows), nu + 1, 2))
    along = np.concatenate([np.zeros((len(rows), 1)), np.cumsum(length, 1)], 1)
    base = 0
    for j in range(len(rows)):
        pats[j, :, 0] = along[j] / along[j, -1]
    # Every strip carries its own pattern coordinates, so it is added as an independent grid when
    # it holds a pattern and as part of the long grid otherwise.
    count = len(rows)

    def strip_pattern(j):
        height = np.linalg.norm(p[j + 1] - p[j], axis=1).mean() * pat
        turns = repeats or max(1, round(along[j:j + 2, -1].mean() / height / 2) * 2)
        x = np.linspace(0, turns, nu + 1)
        return np.stack([np.stack([x, np.zeros(nu + 1)], -1), np.stack([x, np.ones(nu + 1)], -1)])

    faces_pat = {}
    for j in range(count - 1):
        faces_pat[j] = strip_pattern(j)
    start = len(part.faces)
    base = part.grid(p, lambda j, i: names[j], closed=True, density=density)
    k = start
    for j in range(count - 1):
        q = faces_pat[j]
        for i in range(nu):
            part.pat[k] = np.array([q[0, i], q[1, i], q[1, i + 1], q[0, i + 1]])
            k += 1
    if top:
        part.cap(range(base, base + nu), top, density=density)
    if bottom:
        last = base + (count - 1) * nu
        part.cap(range(last, last + nu), bottom, flip=True, density=density)
    return part


def side(value, count):
    """Outline helper: constants, arrays and functions become functions of 0..1."""
    return value if callable(value) else (lambda s, value=value: np.full_like(np.asarray(s, float), value))


def plate(surface, left, right, top, bottom, nu=8, nv=6, thick=0.03, rim=0.02, bevel=0.006, lift=0.005,
          groove=0.005, rim_region="gold", panel="stone", back="stone", sides="lrtb", relief=None,
          panel_pat=None, wall=None, back_density=0.3, smooth=48.0, extra_u=(), extra_v=()):
    """Armour plate: a patch of `surface(u, v)` with chamfered edge, raised rim and thickness.

    The outline is given by functions of 0..1 in surface coordinates. `sides` lists the borders
    that carry the raised rim. `relief(s, t)` lifts the panel. `panel_pat` = (cu, cv, size) maps an
    emblem onto the panel, in fractions of the outline and metres."""
    left, right, top, bottom = side(left, nu), side(right, nu), side(top, nv), side(bottom, nv)

    def at(s, t):
        cs, ct = np.clip(s, 0, 1), np.clip(t, 0, 1)
        u = left(ct) + (right(ct) - left(ct)) * s
        v = top(cs) + (bottom(cs) - top(cs)) * t
        return surface(u, v)

    fine = np.linspace(0, 1, 25)

    def span(s, t, axis):
        return np.linalg.norm(np.diff(at(s, t), axis=axis), axis=2).sum(axis)

    mean_w = lambda t: np.interp(t, fine, span(fine[None, :], fine[:, None], 1))
    mean_h = lambda s: np.interp(s, fine, span(fine[None, :], fine[:, None], 0))

    def lines(count, has_a, has_b, extra):
        """(ring, side, metric offset or None, fraction)"""
        edge = lambda has: [(0, 0.0), (1, bevel), (2, bevel + rim), (3, bevel + rim + groove)] if has \
            else [(0, 0.0), (3, bevel)]
        out = [(r, "a", d, 0.0) for r, d in edge(has_a)]
        inner = sorted(list(np.linspace(0, 1, count + 1)[1:-1]) + list(extra))
        out += [(3, "m", None, f) for f in inner]
        out += [(r, "b", d, 0.0) for r, d in reversed(edge(has_b))]
        a_max = edge(has_a)[-1][1]
        b_max = edge(has_b)[-1][1]
        return out, a_max, b_max

    cols, la, lb = lines(nu, "l" in sides, "r" in sides, extra_u)
    rows, ta, tb = lines(nv, "t" in sides, "b" in sides, extra_v)

    def place(items, a_max, b_max, sizes):
        """Fractions of every line for every cross position: [line][cross]."""
        out = []
        for _, kind, d, f in items:
            a, b = a_max / sizes, 1 - b_max / sizes
            out.append(d / sizes if kind == "a" else 1 - d / sizes if kind == "b" else a + (b - a) * f)
        return np.array(out)

    nominal_t = np.linspace(0, 1, len(rows))
    nominal_s = np.linspace(0, 1, len(cols))
    for _ in range(3):
        s = place(cols, la, lb, mean_w(nominal_t)).T            # [row][col]
        nominal_s = s.mean(0)
        t = place(rows, ta, tb, mean_h(nominal_s))              # [row][col]
        nominal_t = t.mean(1)
    ring_u = np.array([c[0] for c in cols])
    ring_v = np.array([r[0] for r in rows])
    ring = np.minimum(ring_u[None, :], ring_v[:, None])
    p = at(s, t)
    e = 1e-3
    normal = np.cross(at(s, t + e) - at(s, t - e), at(s + e, t) - at(s - e, t))
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-12)
    height = np.choose(ring, [-bevel, lift, lift, 0.0])
    if "l" not in sides and "r" not in sides and "t" not in sides and "b" not in sides:
        height = np.where(ring == 0, -bevel, 0.0)
    if relief is not None:
        height = height + np.where(ring == 3, relief(s, t), 0.0)
    outer = p + normal * height[..., None]

    part = Part(smooth=smooth)
    m, n = s.shape
    w, h = mean_w(nominal_t), mean_h(nominal_s)

    def region(j, i):
        r = ring[j:j + 2, i:i + 2].max()
        return rim_region if r <= 2 else ("groove" if ring[j:j + 2, i:i + 2].min() == 2 else panel)

    first = len(part.faces)
    base = part.grid(outer, region)
    k = first
    for j in range(m - 1):
        for i in range(n - 1):
            name = part.region[k]
            corners = [(j, i), (j + 1, i), (j + 1, i + 1), (j, i + 1)]
            if name == rim_region:
                across = max(rim + 2 * bevel, 1e-4)
                if min(ring_u[i], ring_u[i + 1]) < min(ring_v[j], ring_v[j + 1]) and cols[i][1] != "m":
                    left_side = i < n // 2
                    q = [(t[a, b] * h[b] / across,
                          (s[a, b] if left_side else 1 - s[a, b]) * w[a] / across) for a, b in corners]
                else:
                    upper = j < m // 2
                    q = [(s[a, b] * w[a] / across,
                          (t[a, b] if upper else 1 - t[a, b]) * h[b] / across) for a, b in corners]
                part.pat[k] = np.array(q)
            elif name == panel and panel_pat:
                cu, cv, size = panel_pat
                part.pat[k] = np.array([((s[a, b] - cu) * w[a] / size, (t[a, b] - cv) * h[b] / size)
                                        for a, b in corners])
            k += 1

    # Inner surface: same outline, fewer lines.
    keep_u = [i for i in range(n) if i in (0, n - 1) or (cols[i][1] == "m" and i % 2 == 0)]
    keep_v = [j for j in range(m) if j in (0, m - 1) or (rows[j][1] == "m" and j % 2 == 0)]
    inner = p - normal * thick
    sub = inner[np.ix_(keep_v, keep_u)]
    ib = part.grid(sub, back, flip=True, density=back_density)
    iw = len(keep_u)

    def rim_wall(outer_ids, inner_ids, stops):
        """Strip between the fine outer edge and the coarse inner edge."""
        off = part.chart()
        x = 0.0
        for a in range(len(stops) - 1):
            fine_ids = outer_ids[stops[a]:stops[a + 1] + 1]
            loop = list(fine_ids) + [inner_ids[a + 1], inner_ids[a]]
            pts = part.v[loop]
            steps = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(pts[:len(fine_ids)], axis=0), axis=1))])
            uv = [(off + x + q, 0.0) for q in steps] + [(off + x + steps[-1], -thick), (off + x, -thick)]
            x += steps[-1]
            part.face(loop, wall or (back if rim_region in ("gold", "silver") else rim_region.split(":")[0]),
                      uv, None, 0.5)

    top_o = [base + i for i in range(n)]
    bot_o = [base + (m - 1) * n + i for i in range(n)]
    lef_o = [base + j * n for j in range(m)]
    rig_o = [base + j * n + n - 1 for j in range(m)]
    ik = len(keep_v)
    rim_wall(top_o[::-1], [ib + i for i in range(iw)][::-1], [n - 1 - i for i in keep_u[::-1]])
    rim_wall(bot_o, [ib + (ik - 1) * iw + i for i in range(iw)], keep_u)
    rim_wall(lef_o, [ib + j * iw for j in range(ik)], keep_v)
    rim_wall(rig_o[::-1], [ib + j * iw + iw - 1 for j in range(ik)][::-1], [m - 1 - j for j in keep_v[::-1]])
    return part


def loft(sections, region="silver", top=True, bottom=True, density=1.0, smooth=48.0, cap_region=None):
    """Solid through closed sections of equal vertex count, listed from top to bottom,
    counter-clockwise seen from below (front towards +X)."""
    part = Part(smooth=smooth)
    p = np.asarray(sections, float)
    names = region if callable(region) else (lambda j, i: region)
    base = part.grid(p, names, closed=True, density=density)
    n = p.shape[1]
    flat = cap_region or (region if isinstance(region, str) else region(0, 0))
    if top:
        part.cap(range(base, base + n), flat, density=density)
    if bottom:
        last = base + (len(p) - 1) * n
        part.cap(range(last, last + n), flat, flip=True, density=density)
    return part


def octagon(w, d, c):
    """Rectangle w x d with corners cut by c, ordered like the columns of a grid."""
    x, z = w / 2, d / 2
    return np.array([(-x + c, z), (x - c, z), (x, z - c), (x, -z + c), (x - c, -z), (-x + c, -z), (-x, -z + c), (-x, z - c)])


def box(w, h, d, bevel=0.006, region="silver", taper=1.0, shear=(0.0, 0.0), density=1.0, taper_d=None):
    """Bevelled box centred on the axis, from y = 0 down to y = -h. `taper` scales the far end."""
    bevel = min(bevel, w * 0.3, d * 0.3, h * 0.3)
    td = taper if taper_d is None else taper_d
    sections = []
    for y, inset in ((0, bevel), (bevel, 0), (h - bevel, 0), (h, bevel)):
        k = y / h
        ww, dd = w * (1 + (taper - 1) * k), d * (1 + (td - 1) * k)
        o = octagon(ww - 2 * inset, dd - 2 * inset, bevel * 0.8)
        sections.append(np.stack([o[:, 0] + shear[0] * k, np.full(8, -y), o[:, 1] + shear[1] * k], -1))
    return loft(sections, region, density=density)


def lathe(profile, segments=16, region="silver", top=True, bottom=True, density=1.0, smooth=48.0, pat=1.0,
          repeats=None):
    """Turned piece around Y. `profile` = [(v, radius[, region of the strip below])...]."""
    form = circle(0.0)
    rows = [(p[0], p[1]) + tuple(p[2:3]) for p in profile]
    first = rows[0][2] if len(rows[0]) > 2 and rows[0][2] else region
    last = rows[-2][2] if len(rows[-2]) > 2 and rows[-2][2] else region
    return wrap(form, rows, segments, region, top=first if top and rows[0][1] > 1e-3 else None,
                bottom=last if bottom and rows[-1][1] > 1e-3 else None, density=density, smooth=smooth, pat=pat,
                repeats=repeats)


def ball(radius, segments=14, rings=8, region="silver", squash=1.0):
    a = np.linspace(0.12, np.pi - 0.12, rings)
    return lathe([(-radius * squash * np.cos(x), radius * np.sin(x)) for x in a], segments, region, smooth=80)


def rivet(radius, region="gold", segments=6):
    return lathe([(-radius * 0.55, radius * 0.45), (-radius * 0.25, radius * 0.9), (0, radius)], segments, region,
                 bottom=False, smooth=80, density=0.6)


def gem(width, height, depth, region="crystal", sides=6, waist=0.5, table=0.0):
    """Long diamond standing on Y, centred."""
    u = np.arange(sides) * TAU / sides
    ring = lambda k: np.stack([np.sin(u) * width / 2 * k, np.cos(u) * depth / 2 * k], -1)
    rows = [(height / 2, 0.02 + table), (height / 2 * (1 - 2 * waist * 0.55), 0.80), (0.0, 1.0),
            (-height / 2 * (1 - 2 * waist * 0.55), 0.80), (-height / 2, 0.02 + table)]
    sections = [np.stack([ring(k)[:, 0], np.full(sides, y), ring(k)[:, 1]], -1) for y, k in rows]
    return loft(sections, region, smooth=5)


def lozenge(width, height, depth, region="crystal", rim=0.0):
    """Four sided cut stone facing +Z, with a small table."""
    k = np.array([(0, 1), (-1, 0), (0, -1), (1, 0)], float) * [width / 2, height / 2]
    part = Part(smooth=5)
    outer = [(x, y, 0.0) for x, y in k]
    inner = [(x * 0.42, y * 0.42, depth) for x, y in k]
    base = part.add_verts(outer + inner)
    off = part.chart()
    for i in range(4):
        j = (i + 1) % 4
        ids = [i, j, 4 + j, 4 + i]
        part.face([base + a for a in ids], region, [(part.v[base + a][0] + off, part.v[base + a][1]) for a in ids])
    ids = [4, 5, 6, 7]
    part.face([base + a for a in ids], region, [(part.v[base + a][0] + off, part.v[base + a][1]) for a in ids])
    return part


def frames(path, up):
    """Tangent, side and up vectors along a polyline."""
    path = np.asarray(path, float)
    tangent = np.gradient(path, axis=0)
    tangent /= np.linalg.norm(tangent, axis=1, keepdims=True)
    up = np.broadcast_to(np.asarray(up, float), path.shape)
    s = np.cross(tangent, up)
    s /= np.maximum(np.linalg.norm(s, axis=1, keepdims=True), 1e-9)
    return tangent, s, np.cross(s, tangent)


def sweep(profile, path, up, region="gold", closed=False, scale=None, density=1.0, smooth=48.0, caps=True,
          pat=None):
    """Carries a closed 2D profile (side, up) along a path. `region` may depend on the profile
    edge index: region(edge)."""
    profile = np.asarray(profile, float)
    path = np.asarray(path, float)
    _, s, n = frames(np.vstack([path[-1], path, path[0]]) if closed else path, up if np.ndim(up) == 1 or not closed
                     else np.vstack([up[-1], up, up[0]]))
    if closed:
        s, n = s[1:-1], n[1:-1]
    k = np.ones(len(path)) if scale is None else np.asarray(scale, float)
    p = path[:, None] + (profile[None, :, :1] * s[:, None] + profile[None, :, 1:] * n[:, None]) * k[:, None, None]
    if closed:
        p = np.concatenate([p, p[:1]])
    part = Part(smooth=smooth)
    name = region if isinstance(region, str) else None
    pats = None
    if pat:
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([path, path[:1]]) if closed else path,
                                                                    axis=0), axis=1))]) / pat
        if closed:
            run *= max(1, round(run[-1] / 2) * 2) / run[-1]
        pats = np.zeros((len(p), len(profile) + 1, 2))
        pats[:, :, 0] = run[:, None]
        pats[:, :, 1] = np.arange(len(profile) + 1) % 2
    base = part.grid(p, (lambda j, i: name) if name else (lambda j, i: region(i)), closed=True, density=density,
                     pat=pats)
    size = len(profile)
    if caps and not closed:
        end = name or "stone"
        part.cap(range(base, base + size), end, density=density)
        last = base + (len(p) - 1) * size
        part.cap(range(last, last + size), end, flip=True, density=density)
    if signed_volume(part) < 0:
        part.reverse()
    return part


def signed_volume(part):
    total = 0.0
    for f in part.faces:
        a = part.v[f[0]]
        for i in range(1, len(f) - 1):
            total += a @ np.cross(part.v[f[i]], part.v[f[i + 1]])
    return total


def polygon(count, radius, squash=1.0, phase=0.5):
    a = (np.arange(count) + phase) * TAU / count
    return np.stack([np.cos(a) * radius, np.sin(a) * radius * squash], -1)


def rect(w, h, c):
    x, y = w / 2, h / 2
    c = min(c, x * 0.8, y * 0.8)
    return np.array([(-x + c, -y), (x - c, -y), (x, -y + c), (x, y - c), (x - c, y), (-x + c, y), (-x, y - c), (-x, -y + c)])


def tube(path, radius, segments=6, region="silver", up=(0, 0, 1), closed=False, scale=None, density=0.7, caps=True):
    return sweep(polygon(segments, radius), path, up, region, closed, scale, density, smooth=80, caps=caps)


def bezier(points, count):
    points = np.asarray(points, float)
    t = np.linspace(0, 1, count)[:, None]
    n = len(points) - 1
    out = np.zeros((count, points.shape[1]))
    c = 1
    for i, p in enumerate(points):
        out += c * t ** i * (1 - t) ** (n - i) * p
        c = c * (n - i) // (i + 1)
    return out


def blade(path, width, thick, up, region="stone", edge_region=None, flat=0.0, smooth=30.0, density=1.0, lean=0.0):
    """Feather, horn or sword: a lens section along a path. `up` points out of the flat side.
    `width` and `thick` are arrays along the path; `flat` is the relative width of the fuller;
    `lean` shifts the ridge sideways."""
    path = np.asarray(path, float)
    width = np.broadcast_to(width, len(path)) / 2
    thick = np.broadcast_to(thick, len(path)) / 2
    _, s, n = frames(path, up)
    f = max(flat, 1e-3)
    if flat > 0:
        prof = [(-1, 0), (-f + lean, 1), (f + lean, 1), (1, 0), (f + lean, -1), (-f + lean, -1)]
    else:
        prof = [(-1, 0), (lean, 1), (1, 0), (lean, -1)]
    prof = np.array(prof)
    p = path[:, None] + prof[None, :, :1] * s[:, None] * width[:, None, None] \
        + prof[None, :, 1:] * n[:, None] * thick[:, None, None]
    part = Part(smooth=smooth)
    names = [region] * len(prof)
    if edge_region and flat > 0:
        names = [edge_region, region, edge_region, edge_region, region, edge_region]
    base = part.grid(p, lambda j, i: names[i], closed=True, density=density)
    k = len(prof)
    part.cap(range(base, base + k), region, density=density)
    last = base + (len(p) - 1) * k
    part.cap(range(last, last + k), region, flip=True, density=density)
    if signed_volume(part) < 0:
        part.reverse()
    return part


def prism(outline, z0, z1, bevel=0.004, region="stone", face=None, back=None, pat=None, density=1.0):
    """Extruded polygon in XY (counter-clockwise seen from +Z) with chamfered front and back."""
    o = np.asarray(outline, float)
    if np.sum(o[:, 0] * np.roll(o[:, 1], -1) - np.roll(o[:, 0], -1) * o[:, 1]) < 0:
        o = o[::-1]
    a, b = np.roll(o, 1, 0), np.roll(o, -1, 0)
    e1 = (o - a) / np.maximum(np.linalg.norm(o - a, axis=1, keepdims=True), 1e-9)
    e2 = (b - o) / np.maximum(np.linalg.norm(b - o, axis=1, keepdims=True), 1e-9)
    n1, n2 = np.stack([-e1[:, 1], e1[:, 0]], -1), np.stack([-e2[:, 1], e2[:, 0]], -1)
    miter = n1 + n2
    miter /= np.maximum((miter * miter).sum(1, keepdims=True) / 2, 0.35)
    inner = o + miter * bevel
    ring = lambda q, z: np.concatenate([q, np.full((len(q), 1), z)], 1)
    sections = np.array([ring(inner, z1), ring(o, z1 - bevel), ring(o, z0 + bevel), ring(inner, z0)])
    part = Part(smooth=40)
    base = part.grid(sections, region, closed=True, density=density)
    n = len(o)
    ax = (np.array([1.0, 0, 0]), np.array([0, 1.0, 0]))
    part.cap(range(base, base + n), face or region, axes=ax, pat_scale=pat, density=density)
    part.cap(range(base + 3 * n, base + 4 * n), back or region, flip=True, density=density,
             axes=(-ax[0], ax[1]))
    if signed_volume(part) < 0:
        part.reverse()
    return part


def turn(axis, degrees):
    from .rig import axis_angle
    return axis_angle(axis, degrees)


def edged(path, up, half_width, half_thick, profile, smooth=30.0, density=1.0, pat=None, pieces=1):
    """Blade with a free section: `profile` = [(x, y, region of the segment that follows)...] for the
    upper face from the left edge (-1, 0) to the right edge (1, 0); the lower face is its mirror.
    `pat` = (centre of the run, scale) maps an emblem on the faces: x across, y along the path."""
    path = np.asarray(path, float)
    w = np.broadcast_to(half_width, len(path))[:, None]
    h = np.broadcast_to(half_thick, len(path))[:, None]
    _, s, n = frames(path, up)
    upper = [(x, y) for x, y, _ in profile]
    names = [r for _, _, r in profile[:-1]]
    ring = np.array(upper + [(x, -y) for x, y in reversed(upper[1:-1])])
    regions = names + names[::-1]
    p = path[:, None] + s[:, None] * ring[None, :, :1] * w[..., None] + n[:, None] * ring[None, :, 1:] * h[..., None]
    part = Part(smooth=smooth)
    pats = None
    if pat:
        run = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        loop = np.concatenate([ring, ring[:1]])
        pats = np.stack([loop[None, :, 0] * w / pat[1], np.repeat(-(run - pat[0])[:, None], len(loop), 1) / pat[1]], -1)
    base = part.grid(p, lambda j, i: regions[i], closed=True, density=density, pat=pats, pieces=pieces)
    k = len(ring)
    part.cap(range(base, base + k), regions[0], density=density)
    last = base + (len(p) - 1) * k
    part.cap(range(last, last + k), regions[0], flip=True, density=density)
    if signed_volume(part) < 0:
        part.reverse()
    return part


# Side view drawings (z, y) extruded across x, and turned pieces along +Z.
SIDE = np.array([[0, 0, -1], [0, 1, 0], [1, 0, 0]], float)
FORWARD = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)


def profile(points, width, bevel=.003, region="steel", x=0.0, face=None, pat=None):
    """Prism from a side drawing in (z, y), `width` across x."""
    return prism(points, -width / 2, width / 2, bevel, region, face=face, back=face, pat=pat).transform(SIDE).move(x)


def clone(part):
    """Copy that shares the texels of the original."""
    return part.mirrored().transform(np.diag([-1.0, 1.0, 1.0]))


def turned(points, segments=14, region="steel", **options):
    """Lathe along +Z: points = [(z, radius[, region])...]."""
    return lathe(points, segments, region, **options).transform(FORWARD)
