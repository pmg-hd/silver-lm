"""Line work of the concept sheet painted on plates in real metres, and surfaces built from its outlines.

The plates are not metric in their own (u, v), so strokes and borders are measured on the surface:
every texel knows its position in space and in the flat drawing plane of the plate.
"""

import numpy as np
from scipy.ndimage import map_coordinates
from scipy.spatial import cKDTree

from kit.geo import catmull, curve, resample

SCALE = 742.0  # pixels of the sheet per metre


def sheet(px, py, axis, sign=1.0):
    """Pixels of a crop enlarged four times to drawing-plane metres. `px`, `py`: crop corner."""
    def f(pts):
        p = np.asarray(pts, float)
        return np.column_stack([sign * (px + p[:, 0] / 4 - axis), 1405.0 - py - p[:, 1] / 4]) / SCALE
    return f


# (x, y) of the front figure and (z, y) of the profile, for the crops of the hips and of the legs.
FRONT_HIPS, FRONT_LEGS = sheet(300, 560, 514), sheet(330, 900, 514)
SIDE_HIPS, SIDE_LEGS = sheet(2020, 560, 2187, -1.0), sheet(2020, 900, 2187, -1.0)


def smooth(pts, n=32):
    """Rounded line through the points (Catmull-Rom)."""
    return catmull(pts, n)


class Column:
    """Upright surface with superellipse sections given by its silhouettes: x_in, x_out, z_front and
    z_back at each height. Called like a wrap, with the height itself as first parameter."""

    def __init__(self, ys, x_in, x_out, z_front, z_back, p=2.2, shift=None, depth=0.5):
        self.xi, self.xo = curve(ys, x_in), curve(ys, x_out)
        self.zf, self.zb = curve(ys, z_front), curve(ys, z_back)
        self.p, self.shift, self.depth, self.floor = p, shift, depth, None

    def centre(self, y):
        dx = 0.0 if self.shift is None else self.shift(y)
        return (self.xi(y) + self.xo(y)) / 2 + dx, self.zb(y) + (self.zf(y) - self.zb(y)) * self.depth

    def radius(self, y, th):
        y, th = np.broadcast_arrays(np.asarray(y, float), np.asarray(th, float))
        cx, cz = self.centre(y)
        dx = 0.0 if self.shift is None else self.shift(y)
        s, c = np.sin(th), np.cos(th)
        w = (self.xo(y) - self.xi(y)) / 2
        h = np.where(c > 0, self.zf(y) - cz, cz - self.zb(y))
        r = ((np.abs(s) / w) ** self.p + (np.abs(c) / h) ** self.p) ** (-1 / self.p)
        del cx, dx
        return r if self.floor is None else np.maximum(r, self.floor(y, th))

    def __call__(self, y, th, off=0.0):
        y, th = np.broadcast_arrays(np.asarray(y, float), np.asarray(th, float))
        cx, cz = self.centre(y)
        r = self.radius(y, th) + off
        return np.stack([cx + r * np.sin(th), y, cz + r * np.cos(th)], -1)

    def keep_outside(self, wrap, y0, y1, gap):
        """Never closer than `gap(y)` to the wrap between two heights."""
        ys, ths = np.linspace(y0, y1, 40), np.linspace(-np.pi, np.pi, 73)
        fine = np.linspace(-np.pi, np.pi, 361)
        tab = []
        for y in ys:
            p = wrap(wrap.t_of(y), fine)
            cx, cz = self.centre(y)
            a = np.arctan2(p[:, 0] - cx, p[:, 2] - cz)
            o = np.argsort(a)
            tab.append(np.interp(ths, a[o], np.hypot(p[:, 0] - cx, p[:, 2] - cz)[o], period=2 * np.pi))
        tab = np.array(tab)

        def floor(y, th):
            i = np.clip((y - y0) / (y1 - y0), 0, 1) * (len(ys) - 1)
            j = ((th + np.pi) % (2 * np.pi)) / (2 * np.pi) * (len(ths) - 1)
            r = map_coordinates(tab, [i.ravel(), j.ravel()], order=1, mode="nearest").reshape(np.shape(y))
            return np.where((y >= y0) & (y <= y1), r + gap(y), 0.0)
        self.floor = floor
        return self

    def unrolled(self, radius):
        """Drawing plane of the surface: arc length from the middle of the front, and height."""
        def flat(p):
            cx, cz = self.centre(p[..., 1])
            w = (self.xo(p[..., 1]) - self.xi(p[..., 1])) / 2
            dz = p[..., 2] - cz
            h = np.where(dz > 0, self.zf(p[..., 1]) - cz, cz - self.zb(p[..., 1]))
            return np.stack([np.arctan2((p[..., 0] - cx) / w, dz / h) * radius, p[..., 1]], -1)
        return flat

    def front(self, pts, radius):
        """Unrolled position of points drawn on the front view."""
        x, y = np.asarray(pts, float).T
        w = (self.xo(y) - self.xi(y)) / 2
        return np.column_stack([np.arcsin(np.clip((x - (self.xi(y) + self.xo(y)) / 2) / w, -1, 1)) * radius, y])

    def side(self, pts, radius):
        """Unrolled position of points drawn on the profile."""
        z, y = np.asarray(pts, float).T
        _, cz = self.centre(y)
        h = np.where(z > cz, self.zf(y) - cz, cz - self.zb(y))
        return np.column_stack([np.arccos(np.clip((z - cz) / h, -1, 1)) * radius, y])


def coons(bottom, top, left, right):
    """Surface function (u, v) -> points spanned by four border functions."""
    corner = {(i, j): (bottom if j == 0 else top)(np.array(float(i))) for i in (0, 1) for j in (0, 1)}

    def f(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        a, b = u[..., None], v[..., None]
        return ((1 - b) * bottom(u) + b * top(u) + (1 - a) * left(v) + a * right(v)
                - (1 - a) * (1 - b) * corner[0, 0] - a * (1 - b) * corner[1, 0] - (1 - a) * b * corner[0, 1] - a * b * corner[1, 1])
    return f


def outline(points, stops, sharp=True):
    """Border function through `points` reached at the parameters `stops`; straight or rounded."""
    p, s = np.asarray(points, float), np.asarray(stops, float)
    if not sharp:
        return curve(s, p)
    return lambda x: np.stack([np.interp(x, s, p[:, k]) for k in range(p.shape[1])], -1)


class Ink:
    """Paints on the canvas of a plate with distances measured on the surface."""

    def __init__(self, canvas, plate, flat=None, ink="dark ink", where=None):
        self.c, self.plate, self.ink = canvas, plate, ink
        self.nu, self.nv = 129, 97
        u, v = np.meshgrid(np.linspace(0, 1, self.nu), np.linspace(0, 1, self.nv), indexing="ij")
        self.grid = plate.at(u, v)
        rows, cols = np.mgrid[0:canvas.ph, 0:canvas.pw]
        self.iu = (cols + 0.5) / canvas.pw * (self.nu - 1)
        self.iv = (1 - (rows + 0.5) / canvas.ph) * (self.nv - 1)
        g = self.grid
        du = np.linalg.norm(np.gradient(g, axis=0), axis=-1) * (self.nu - 1) / canvas.pw
        dv = np.linalg.norm(np.gradient(g, axis=1), axis=-1) * (self.nv - 1) / canvas.ph
        # Texels per metre, limited by the coarser direction.
        self.ppm = self.up(1 / np.maximum(np.maximum(du, dv), 1e-6))
        if flat is not None:
            q = flat(g)
            if getattr(plate, "closed", False):  # both sides of the seam behind keep their own sign
                q[0, :, 0], q[-1, :, 0] = -np.abs(q[0, :, 0]), np.abs(q[-1, :, 0])
            self.A, self.B = self.up(q[..., 0]), self.up(q[..., 1])
            if where is not None:  # leaves out surfaces that hide behind others in the drawing
                self.A = np.where(where(self.iu / (self.nu - 1), self.iv / (self.nv - 1)), self.A, 1e6)

    def up(self, a):
        return map_coordinates(a, [self.iu, self.iv], order=1, mode="nearest")

    # --- borders -------------------------------------------------------------------------------
    def distance(self, side):
        k = np.linspace(0, 1, 600)
        on = {"top": (k, 0 * k + 1), "bot": (k, 0 * k), "left": (0 * k, k), "right": (0 * k + 1, k)}[side]
        d = cKDTree(self.plate.at(*on)).query(self.grid.reshape(-1, 3))[0]
        return self.up(d.reshape(self.nu, self.nv))

    def edge(self, sides, width, layer="silver_edge", line=0.0013, bead=0.0004, inset=0.0, strength=1.0):
        """Flat band of constant width along the borders, closed by an ink line on the inner side."""
        d = np.min([self.distance(s) for s in sides.split()], 0) - inset
        w = width if np.ndim(width) == 0 else self.up(width)

        def put(names, a):
            for name in names.split():
                np.maximum(self.c.layer(name), a.astype(np.float32), out=self.c.layer(name))
        put(layer, np.clip((w - d) * self.ppm + 0.5, 0, 1) * np.clip(d * self.ppm + 0.5, 0, 1) * strength)
        if line:
            put(self.ink, np.clip((line / 2 - np.abs(d - w - line / 2)) * self.ppm + 0.5, 0, 1) * 0.9)
            if inset:
                put(self.ink, np.clip((line / 2 - np.abs(d + line / 2)) * self.ppm + 0.5, 0, 1) * 0.9)
        k = np.clip(np.minimum(d, w - d) / 0.0012, 0, 1) * bead
        self.c.height = np.maximum(self.c.height, k.astype(np.float32))

    # --- strokes -------------------------------------------------------------------------------
    def stroke(self, pts, width, layer="gold", taper=(0.0, 0.0), strength=1.0, bead=0.0, n=0):
        pts = np.asarray(pts, float)
        n = n or max(len(pts), 28)
        pts = resample(pts, n)
        s = np.linspace(0, 1, n)
        w = np.full(n, float(width)) if np.ndim(width) == 0 else np.interp(s, np.linspace(0, 1, len(width)), width)
        if taper[0] > 0:
            w = w * np.minimum(1, 0.15 + 0.85 * s / taper[0])
        if taper[1] > 0:
            w = w * np.minimum(1, 0.15 + 0.85 * (1 - s) / taper[1])
        m = w.max() + 0.003
        a0, b0 = pts.min(0) - m
        a1, b1 = pts.max(0) + m
        r, q = np.nonzero((self.A > a0) & (self.A < a1) & (self.B > b0) & (self.B < b1))
        if not len(r):
            return
        A, B, ppm = self.A[r, q], self.B[r, q], self.ppm[r, q]
        best = np.full(len(r), -1.0)
        high = np.zeros(len(r))
        for i in range(n - 1):
            d = pts[i + 1] - pts[i]
            t = np.clip(((A - pts[i, 0]) * d[0] + (B - pts[i, 1]) * d[1]) / max(d @ d, 1e-14), 0, 1)
            dist = np.hypot(A - pts[i, 0] - t * d[0], B - pts[i, 1] - t * d[1])
            hw = (w[i] + (w[i + 1] - w[i]) * t) / 2
            best = np.maximum(best, hw - dist)
            if bead:
                high = np.maximum(high, np.clip((hw - dist) / np.maximum(hw, 1e-6), 0, 1) ** 0.5 * bead)
        cov = np.clip(best * ppm + 0.5, 0, 1) * strength
        for name in layer.split():
            L = self.c.layer(name)
            L[r, q] = np.maximum(L[r, q], cov)
        if bead:
            self.c.height[r, q] = np.maximum(self.c.height[r, q], high)

    def line(self, pts, width=0.0012, taper=(0.25, 0.25), strength=0.85, layer=None):
        self.stroke(smooth(pts, 40) if len(pts) > 2 else pts, width, layer or self.ink, taper, strength)

    def gold(self, pts, width=0.0022, taper=(0.15, 0.3), ink=0.0011):
        """Rounded gold vine with an ink contour."""
        pts = smooth(pts, 40) if len(pts) > 2 else pts
        self.stroke(pts, np.asarray(width) + ink, self.ink, taper, 0.8)
        self.stroke(pts, width, "gold", taper, bead=0.0004)

    def dot(self, p, r, layer="gold"):
        p = np.asarray(p, float).reshape(-1)
        q = np.array([p - [1e-5, 0], p + [1e-5, 0]])
        self.stroke(q, 2 * r + 0.0011, self.ink, strength=0.8, n=2)
        self.stroke(q, 2 * r, layer, n=2, bead=0.0005)
