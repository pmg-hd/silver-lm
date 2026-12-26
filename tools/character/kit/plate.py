"""Armour plates described by their border curves on a wrap surface."""

import numpy as np

from .geo import curve, grid_normals, frame_at, join, shell, sweep, trim_profile, unit


def _fn(x):
    return x if callable(x) else (lambda s, c=x: np.full(np.shape(s), c, float))


def key(*pairs):
    """Piecewise smooth border from (position, value) pairs."""
    xs, ys = zip(*pairs)
    return curve(xs, ys)


def poly(*pairs):
    """Piecewise linear border: keeps sharp points."""
    xs, ys = zip(*pairs)
    return lambda s: np.interp(s, xs, ys)


class Plate:
    """`top(u)` / `bot(u)` are t values, `left(v)` / `right(v)` angles, `off(u, v)` the standoff."""

    def __init__(self, wrap, top, bot, left=-np.pi, right=np.pi, off=0.004, nu=24, nv=8, us=None, vs=None):
        self.wrap, self.top, self.bot = wrap, _fn(top), _fn(bot)
        self.left, self.right = _fn(left), _fn(right)
        self.off = off if callable(off) else (lambda u, v, c=off: np.full(np.shape(u), c, float))
        self.us = np.linspace(0, 1, nu + 1) if us is None else np.asarray(us, float)
        self.vs = np.linspace(0, 1, nv + 1) if vs is None else np.asarray(vs, float)
        self.closed = callable(self.left) and abs(float(self.right(np.array(0.5)) - self.left(np.array(0.5))) - 2 * np.pi) < 1e-6
        u, v = np.meshgrid(self.us, self.vs, indexing="ij")
        self.uv = np.stack([u, v], -1)
        self.p = self.at(u, v)
        # Signed so that normals leave the axis; du x dv already does for t upwards.
        self.nrm = grid_normals(self.p[:-1], True) if self.closed else grid_normals(self.p)
        if self.closed:
            self.nrm = np.concatenate([self.nrm, self.nrm[:1]], 0)

    def at(self, u, v, extra=0.0):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        th = self.left(v) + (self.right(v) - self.left(v)) * u
        t = self.bot(u) + (self.top(u) - self.bot(u)) * v
        return self.wrap(t, th, self.off(u, v) + extra)

    def normal(self, u, v, h=0.01):
        a = self.at(np.asarray(u) + h, v) - self.at(np.asarray(u) - h, v)
        b = self.at(u, np.asarray(v) + h) - self.at(u, np.asarray(v) - h)
        return unit(np.cross(a, b))

    def size(self):
        d = lambda a: np.linalg.norm(np.diff(a, axis=0), axis=-1).sum(0)
        return float(np.mean(d(self.p))), float(np.mean(d(np.swapaxes(self.p, 0, 1))))

    def solid(self, thick=0.003, rect=None, back=True, angle=32.0, mat="metal_armor", outline=1.0):
        return shell(self.p, self.nrm, thick, rect=rect, back=back, angle=angle, uv=self.uv, mat=mat, outline=outline)

    def path(self, us, vs, extra=0.0):
        us, vs = np.asarray(us, float), np.asarray(vs, float)
        return self.at(us, vs, extra), self.normal(us, vs)

    def edge(self, side, inset=0.0):
        if side in ("top", "bot"):
            v = 1 - inset if side == "top" else inset
            return self.path(self.us, np.full(len(self.us), v))
        u = 1 - inset if side == "right" else inset
        return self.path(np.full(len(self.vs), u), self.vs)

    def trim(self, sides, width=0.005, height=0.0022, rect=None, mat="metal_armor", angle=60.0, inset=0.0, scale=None, outline=1.0):
        out = []
        for s in sides.split():
            p, n = self.edge(s, inset)
            closed = self.closed and s in ("top", "bot")
            if closed:
                p, n = p[:-1], n[:-1]
            out.append(sweep(p, n, trim_profile(width, height), closed=closed, rect=rect, mat=mat, angle=angle, uv=(0.5, 0.5), scale=scale, outline=outline))
        return join(out)

    def frame(self, u, v, up_v=0.02):
        """(position, rotation) with local +Y towards increasing v and +Z outwards."""
        n = self.normal(np.array(u), np.array(v))
        up = self.at(u, v + up_v) - self.at(u, v - up_v)
        return self.at(u, v), frame_at(None, n, up)

    def stud(self, part, u, v, lift=0.0, spin=0.0):
        p, r = self.frame(u, v)
        c, s = np.cos(spin), np.sin(spin)
        r = r @ np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
        return part.moved(r, p + r[:, 2] * lift)


class Surf(Plate):
    """Plate over an explicit surface `f(u, v) -> points`; u to the right and v up seen from outside."""

    def __init__(self, f, nu=16, nv=8, us=None, vs=None, closed=False):
        self.f = f
        self.us = np.linspace(0, 1, nu + 1) if us is None else np.asarray(us, float)
        self.vs = np.linspace(0, 1, nv + 1) if vs is None else np.asarray(vs, float)
        self.closed = closed
        u, v = np.meshgrid(self.us, self.vs, indexing="ij")
        self.uv = np.stack([u, v], -1)
        self.p = f(u, v)
        self.nrm = grid_normals(self.p[:-1], True) if closed else grid_normals(self.p)
        if closed:
            self.nrm = np.concatenate([self.nrm, self.nrm[:1]], 0)

    def at(self, u, v, extra=0.0):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        p = self.f(u, v)
        if np.any(extra):
            p = p + self.normal(u, v) * np.asarray(extra)[..., None]
        return p

    def normal(self, u, v, h=0.004):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        if self.closed:
            a = self.f((u + h) % 1, v) - self.f((u - h) % 1, v)
        else:
            a = self.f(np.minimum(u + h, 1), v) - self.f(np.maximum(u - h, 0), v)
        b = self.f(u, np.minimum(v + h, 1)) - self.f(u, np.maximum(v - h, 0))
        return unit(np.cross(a, b))
