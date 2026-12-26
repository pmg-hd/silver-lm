"""Procedural texture painting: anti-aliased strokes measured in metres, baked per atlas rectangle."""

import io

import numpy as np
from PIL import Image, ImageFilter

from .geo import resample


class Canvas:
    """Local coordinates: x along u (0..w), y along v (0..h), origin at the lower left."""

    def __init__(self, rect):
        _, _, pw, ph = rect.box
        self.w, self.h = rect.w, rect.h
        self.pw, self.ph = pw, ph
        xs = (np.arange(pw) + 0.5) / pw * rect.w
        ys = (np.arange(ph)[::-1] + 0.5) / ph * rect.h
        self.X, self.Y = np.meshgrid(xs, ys)
        self.ppm = pw / rect.w
        z = lambda: np.zeros((ph, pw), np.float32)
        self.layers = {}
        self.height = z()  # metres
        self._z = z

    def layer(self, name):
        if name not in self.layers:
            self.layers[name] = self._z()
        return self.layers[name]

    # --- distance helpers ----------------------------------------------------------------------
    def _segments(self, pts, widths):
        """Yields (slices, distance / half width, half width) per segment, clipped to its box."""
        for i in range(len(pts) - 1):
            a, b = pts[i], pts[i + 1]
            wa, wb = widths[i] / 2, widths[i + 1] / 2
            m = max(wa, wb) + 2.0 / self.ppm
            x0, x1 = min(a[0], b[0]) - m, max(a[0], b[0]) + m
            y0, y1 = min(a[1], b[1]) - m, max(a[1], b[1]) + m
            sx, sy = self.pw / self.w, self.ph / self.h
            c0, c1 = int(np.floor(x0 * sx)), int(np.ceil(x1 * sx)) + 1
            r0, r1 = int(np.floor((self.h - y1) * sy)), int(np.ceil((self.h - y0) * sy)) + 1
            c0, c1, r0, r1 = max(c0, 0), min(c1, self.pw), max(r0, 0), min(r1, self.ph)
            if c0 >= c1 or r0 >= r1:
                continue
            X, Y = self.X[r0:r1, c0:c1], self.Y[r0:r1, c0:c1]
            d = b - a
            l2 = max(d @ d, 1e-14)
            t = np.clip(((X - a[0]) * d[0] + (Y - a[1]) * d[1]) / l2, 0, 1)
            dist = np.hypot(X - a[0] - t * d[0], Y - a[1] - t * d[1])
            yield (slice(r0, r1), slice(c0, c1)), dist, wa + (wb - wa) * t

    def stroke(self, pts, width, layer="gold", bead=0.0, taper=(0.0, 0.0), strength=1.0):
        """Draws a polyline. `taper` = length fractions over which each end narrows to a point."""
        pts = np.asarray(pts, float)
        n = max(len(pts), 24)
        pts = resample(pts, n)
        s = np.linspace(0, 1, n)
        w = np.full(n, float(width)) if np.ndim(width) == 0 else np.interp(s, np.linspace(0, 1, len(width)), width)
        if taper[0] > 0:
            w *= np.minimum(1, 0.12 + 0.88 * s / taper[0])
        if taper[1] > 0:
            w *= np.minimum(1, 0.12 + 0.88 * (1 - s) / taper[1])
        L = self.layer(layer) if layer else None
        for sl, d, hw in self._segments(pts, w):
            if L is not None:
                c = np.clip((hw - d) * self.ppm + 0.5, 0, 1) * strength
                L[sl] = np.maximum(L[sl], c)
            if bead:
                k = np.sqrt(np.clip(1 - (d / np.maximum(hw, 1e-9)) ** 2, 0, 1)) * bead * np.minimum(1, hw / (0.5 * np.max(w)))
                self.height[sl] = np.where(np.abs(k) > np.abs(self.height[sl]), k, self.height[sl]) if bead > 0 else self.height[sl] + 0
                if bead < 0:
                    self.height[sl] = np.minimum(self.height[sl], k)

    def gold(self, pts, width=0.0022, taper=(0.0, 0.3), bead=0.0007):
        # A thin dark contour separates the filigree from the plate like the ink of the sheets.
        self.stroke(pts, np.asarray(width) + 0.0011, "groove", 0, taper, 0.85)
        self.stroke(pts, width, "gold", bead, taper)

    def groove(self, pts, width=0.0009, taper=(0.15, 0.15), depth=0.0005):
        self.stroke(pts, width, "groove", -depth, taper)

    def dot(self, x, y, r, layer="gold", bead=0.0008):
        self.stroke([(x - 1e-5, y), (x + 1e-5, y)], 2 * r + 0.0011, "groove", 0, strength=0.85)
        self.stroke([(x - 1e-5, y), (x + 1e-5, y)], 2 * r, layer, bead)

    def polygon(self, pts, layer, strength=1.0):
        """Filled polygon with anti-aliased edges (even-odd)."""
        pts = np.asarray(pts, float)
        inside = np.zeros((self.ph, self.pw), bool)
        dist = np.full((self.ph, self.pw), 1e9, np.float32)
        for i in range(len(pts)):
            a, b = pts[i], pts[(i + 1) % len(pts)]
            cond = (a[1] > self.Y) != (b[1] > self.Y)
            with np.errstate(divide="ignore", invalid="ignore"):
                xi = (b[0] - a[0]) * (self.Y - a[1]) / (b[1] - a[1]) + a[0]
            inside ^= cond & (self.X < xi)
            d = b - a
            t = np.clip(((self.X - a[0]) * d[0] + (self.Y - a[1]) * d[1]) / max(d @ d, 1e-14), 0, 1)
            dist = np.minimum(dist, np.hypot(self.X - a[0] - t * d[0], self.Y - a[1] - t * d[1]))
        c = np.clip(np.where(inside, dist, -dist) * self.ppm + 0.5, 0, 1) * strength
        L = self.layer(layer)
        np.maximum(L, c, out=L)

    def border(self, sides, width, layer="gold", bead=0.0006, inset=0.0):
        d = {"top": self.h - self.Y, "bot": self.Y, "left": self.X, "right": self.w - self.X}
        for s in sides.split():
            c = d[s] - inset
            cov = np.clip((width - c) * self.ppm + 0.5, 0, 1) * np.clip(c * self.ppm + 0.5, 0, 1)
            L = self.layer(layer)
            np.maximum(L, cov, out=L)
            g = self.layer("groove")
            np.maximum(g, np.clip(1 - np.abs(c - width) / 0.0007, 0, 1) * 0.8, out=g)
            k = np.clip(np.minimum(c, width - c) / (0.3 * width), 0, 1) * bead
            self.height = np.maximum(self.height, k.astype(np.float32))


def spiral(cx, cy, r, start, turns=1.35, direction=1, inner=0.12, n=40):
    """Spiral from the outside in. `start` in degrees."""
    a = np.radians(start) + direction * np.linspace(0, turns * 2 * np.pi, n)
    k = r * (1 - (1 - inner) * np.linspace(0, 1, n) ** 0.85)
    return np.column_stack([cx + k * np.cos(a), cy + k * np.sin(a)])


def bezier(*p, n=24):
    p = np.asarray(p, float)
    t = np.linspace(0, 1, n)[:, None]
    if len(p) == 3:
        return (1 - t) ** 2 * p[0] + 2 * t * (1 - t) * p[1] + t * t * p[2]
    return (1 - t) ** 3 * p[0] + 3 * t * (1 - t) ** 2 * p[1] + 3 * t * t * (1 - t) * p[2] + t ** 3 * p[3]


def scroll_from(p0, p1, r, side=1, bend=0.35, turns=1.2):
    """Vine: a curved stem from p0 to p1 that ends in a spiral of radius r."""
    p0, p1 = np.asarray(p0, float), np.asarray(p1, float)
    d = p1 - p0
    nrm = np.array([-d[1], d[0]]) * side
    mid = (p0 + p1) / 2 + nrm * bend
    stem = bezier(p0, mid, p1)
    tan = stem[-1] - stem[-2]
    tan /= np.linalg.norm(tan)
    c = p1 + np.array([-tan[1], tan[0]]) * (-side) * r
    a0 = np.degrees(np.arctan2(p1[1] - c[1], p1[0] - c[0]))
    return np.vstack([stem[:-1], spiral(c[0], c[1], r, a0, turns, -side)])


def value_noise(h, w, cells, rng):
    g = rng.random((cells + 1, cells + 1)).astype(np.float32)
    im = Image.fromarray(g).resize((w, h), Image.BICUBIC)
    return np.asarray(im)


def blur(a, radius):
    lo, hi = float(a.min()), float(a.max())
    if hi - lo < 1e-9:
        return a
    im = Image.fromarray(((a - lo) / (hi - lo) * 255).astype(np.uint8))
    return np.asarray(im.filter(ImageFilter.GaussianBlur(radius)), np.float32) / 255 * (hi - lo) + lo


def png(a):
    f = io.BytesIO()
    Image.fromarray(np.clip(np.rint(a), 0, 255).astype(np.uint8)).save(f, "PNG", optimize=True)
    return f.getvalue()


def normal_map(height, sx, sy, strength=1.0):
    """Tangent-space normals (glTF convention, +Y up) from a height field in metres."""
    gy, gx = np.gradient(height)
    n = np.dstack([-gx * sx * strength, gy * sy * strength, np.ones_like(height)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    return n


def hexrgb(h):
    h = h.lstrip("#")
    return np.array([int(h[i:i + 2], 16) for i in (0, 2, 4)], np.float32)
