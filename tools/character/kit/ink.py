"""Line work measured on the finished surface: strokes and borders keep their width in metres whatever the
texture mapping does, and may be given in the front view coordinates of the concept sheet."""

import numpy as np
from scipy.spatial import cKDTree

from .geo import catmull, resample, unit


class Ink:
    """Draws on the canvas `c` of a plate. `x_of(points)` optionally maps sheet to model front coordinates."""

    def __init__(self, c, plate, x_of=None):
        self.c, self.plate, self.x_of = c, plate, x_of
        u, v = c.X / c.w, c.Y / c.h
        self.P = _bilinear(plate.us, plate.vs, plate.p, u, v)
        self.N = unit(_bilinear(plate.us, plate.vs, plate.nrm, u, v))
        self.flat = self.P.reshape(-1, 3)
        self._trees = {}

    # --- curves --------------------------------------------------------------------------------
    def snap(self, q, face=(0, 0, 1)):
        """Points of a view (default: from the front, as x, y) carried onto the surface."""
        q = np.asarray(q, float)
        if self.x_of:
            q = self.x_of(q)
        f = unit(face)
        key = tuple(np.round(f, 4))
        ax = np.array([1.0, 0, 0]) if abs(f[2]) > 0.5 else np.array([0, 0, 1.0])
        if key not in self._trees:
            m = (self.N.reshape(-1, 3) @ f) > 0.05
            if m.sum() < 8:
                return None
            pts = self.flat[m]
            self._trees[key] = (cKDTree(np.column_stack([pts @ ax, pts[:, 1]])), pts)
        tree, pts = self._trees[key]
        return pts[tree.query(q)[1]]

    def edge(self, side, n=160):
        p = self.plate.p
        e = {"top": p[:, -1], "bot": p[:, 0], "left": p[0], "right": p[-1]}[side]
        return resample(e, n)

    def level(self, u, y, n=48):
        """Points of the plate at the columns `u` and the heights `y` (plates whose rows run upwards)."""
        u, y = np.broadcast_arrays(np.asarray(u, float), np.asarray(y, float))
        pl, v = self.plate, np.linspace(0, 1, n)
        g = _bilinear(pl.us, pl.vs, pl.p, *np.meshgrid(u, v, indexing="ij"))
        return np.array([[np.interp(h, q[:, 1], q[:, i]) for i in range(3)] for q, h in zip(g, y)])

    def dist(self, pts):
        """Distance of every pixel to a dense polyline and the index of the nearest sample."""
        d, i = cKDTree(pts).query(self.flat)
        return d.reshape(self.c.X.shape), i.reshape(self.c.X.shape)

    # --- drawing -------------------------------------------------------------------------------
    def stroke(self, q, width, layer="gold", bead=0.0, taper=(0.0, 0.0), strength=1.0, face=(0, 0, 1), smooth=True):
        """`q`: control points, (n, 2) in the front view or (n, 3) on the surface."""
        q = np.asarray(q, float)
        if smooth and len(q) > 2:
            q = catmull(q, 90)
        if q.shape[1] == 2:
            q = self.snap(resample(q, 90), face)
            if q is None:
                return
            # Snapping lands on pixel centres; a short average brings the smooth curve back.
            for _ in range(3):
                q[1:-1] = (q[:-2] + 2 * q[1:-1] + q[2:]) / 4
        n = max(24, int(np.linalg.norm(np.diff(q, axis=0), axis=1).sum() / 0.00018))
        q = resample(q, min(n, 1500))
        s = np.linspace(0, 1, len(q))
        w = np.full(len(q), float(width)) if np.ndim(width) == 0 else np.interp(s, np.linspace(0, 1, len(width)), width)
        if taper[0] > 0:
            w = w * np.minimum(1, 0.10 + 0.90 * s / taper[0])
        if taper[1] > 0:
            w = w * np.minimum(1, 0.10 + 0.90 * (1 - s) / taper[1])
        d, i = self.dist(q)
        hw = w[i] / 2
        cov = np.clip((hw - d) * self.c.ppm + 0.5, 0, 1) * np.minimum(1, hw * 2 * self.c.ppm)
        for name in ((layer, "ink") if layer == "dark" else (layer,)):
            L = self.c.layer(name)
            np.maximum(L, cov * strength, out=L)
        self._bead(np.sqrt(np.clip(1 - (d / np.maximum(hw, 1e-9)) ** 2, 0, 1)) * (hw > d), bead)

    def ink(self, q, width=0.0011, taper=(0.12, 0.12), depth=0.0004, face=(0, 0, 1), strength=1.0, smooth=True):
        """Thin dark contour, as between two plates."""
        self.stroke(q, width, "dark", -depth, taper, strength, face, smooth)

    def gold(self, q, width=0.0016, taper=(0.0, 0.35), bead=0.0004, face=(0, 0, 1), smooth=True, line=0.0007):
        """Pale filigree between two hair lines."""
        w = np.asarray(width, float)
        self.stroke(q, w + 2 * line, "dark", 0.0, taper, 0.9, face, smooth)
        self.stroke(q, w, "gold", bead, taper, 1.0, face, smooth)

    def rim(self, sides, width=0.0022, layer="silver_edge", line=0.0006, bead=0.0004, outer=0.0):
        """Flat border along the edges (names or polylines): an optional outer contour, the band and an ink line
        on its inner side."""
        e = np.vstack([self.edge(s) if isinstance(s, str) else s for s in (sides.split() if isinstance(sides, str) else sides)])
        d, _ = self.dist(_dense(e))
        ppm = self.c.ppm
        band = np.clip((width - d) * ppm + 0.5, 0, 1)
        if layer:
            L = self.c.layer(layer)
            np.maximum(L, band, out=L)
        for name in ("dark", "ink"):
            D = self.c.layer(name)
            np.maximum(D, np.clip((line / 2 - np.abs(d - width - line / 2)) * ppm + 0.5, 0, 1) * min(1, line * ppm), out=D)
            if outer:
                np.maximum(D, np.clip((outer - d) * ppm + 0.5, 0, 1), out=D)
        if outer and layer:
            L *= 1 - np.clip((outer - d) * ppm + 0.5, 0, 1)
        self._bead(np.clip(np.minimum(d + 0.0004, width - d) / (0.35 * width), 0, 1), bead)

    def shade(self, sides, width, strength=0.6):
        """Soft shadow that leaves an edge, for the part of a plate tucked under its neighbour."""
        d, _ = self.dist(_dense(np.vstack([self.edge(s) for s in sides.split()])))
        g = self.c.layer("groove")
        np.maximum(g, np.clip(1 - d / width, 0, 1) * strength, out=g)

    def _bead(self, k, bead):
        h = self.c.height
        if bead > 0:
            self.c.height = np.maximum(h, (k * bead).astype(np.float32))
        elif bead < 0:
            self.c.height = np.where(k > 0, np.minimum(h, (k * bead).astype(np.float32)), h)


def _dense(e, step=0.0004):
    out = []
    for a, b in zip(e[:-1], e[1:]):
        l = np.linalg.norm(b - a)
        if l < 0.02:  # not across two different edges
            k = np.linspace(0, 1, max(1, int(l / step)), endpoint=False)[:, None]
            out.append(a + (b - a) * k)
    out.append(e[-1:])
    return np.vstack(out)


def _bilinear(us, vs, g, u, v):
    i = np.clip(np.searchsorted(us, u, side="right") - 1, 0, len(us) - 2)
    j = np.clip(np.searchsorted(vs, v, side="right") - 1, 0, len(vs) - 2)
    a = np.clip((u - us[i]) / (us[i + 1] - us[i]), 0, 1)[..., None]
    b = np.clip((v - vs[j]) / (vs[j + 1] - vs[j]), 0, 1)[..., None]
    return (g[i, j] * (1 - a) + g[i + 1, j] * a) * (1 - b) + (g[i, j + 1] * (1 - a) + g[i + 1, j + 1] * a) * b


def spiral_on(cx, cy, r, start, turns=1.2, direction=1, inner=0.15, n=36):
    """Spiral from the outside in, in front view coordinates."""
    a = np.radians(start) + direction * np.linspace(0, turns * 2 * np.pi, n)
    k = r * (1 - (1 - inner) * np.linspace(0, 1, n) ** 0.85)
    return np.column_stack([cx + k * np.cos(a), cy + k * np.sin(a)])
