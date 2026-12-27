"""Grids of cloth shared by `bottoms` and `extras`: patches that are sewn without a visible seam, legs
as tubes of cloth, heights that follow the build of a body."""

import numpy as np
from mathutils import Vector

import fabric
from kits import bgeo
from piece import Part

unit, smoothstep, lerp, catmull = bgeo.unit, bgeo.smoothstep, bgeo.lerp, bgeo.catmull
JOINTS = ("foot_l", "calf_l", "thigh_l", "spine_01", "spine_02", "spine_03", "neck_01")


def level(body, y):
    """Height on the base body -> the same place on another body."""
    a = np.r_[0, [HEIGHTS[j] for j in JOINTS]]
    b = np.r_[0, [body.p(j)[1] for j in JOINTS]]
    y = np.asarray(y, float)
    return np.where(y > a[-1], y - a[-1] + b[-1], np.interp(y, a, b))


HEIGHTS = {}


def measure(fig):
    """Call first in every module."""
    HEIGHTS.update({j: fig.p(j)[1] for j in JOINTS})


def bump(x, at, width):
    return np.exp(-(((np.asarray(x, float) - at) / width) ** 2))


class Patch:
    """A grid (columns, rows) on every body. Seen from outside, columns run from the front to the left
    and rows run down, or both the other way; otherwise `flip`.

    dip     0..1 depth inside a fold, painted darker
    outline grid with the width of the ink line: 0 where cloth turns inside, or the line shows through
    attrs   grids for the painter; `down` = metres to the hem and `along` are always there"""

    def __init__(self, grids, mat="cloth_main", paint=None, flip=False, twin=None, density=1.0, attrs=None, dip=None, hem=None, weights=None,
                 outline=None, share=None):
        self.grids = grids
        self.mat, self.paint, self.flip, self.twin, self.density = mat, paint, flip, twin, density
        self.attrs, self.dip, self.hem, self.weights, self.outline, self.share = dict(attrs or {}), dip, hem, weights, outline, share


def outward(patch, centre):
    """Turns the patch so that it looks away from `centre`."""
    g = patch.grids["base"]
    n = bgeo.grid_normals(g)
    away = (n * (g - np.asarray(centre, float))).sum() > 0
    patch.flip = bool(away)       # Columns to the left and rows down give normals that look inwards.
    return patch


def sew(fig, patches, weights=None, soft=0):
    """Parts out of patches whose borders meet: common normals, own charts. `weights`: function of the
    points; `soft` rounds of smoothing it down the rows and across. A patch with `twin` (an index)
    uses the texels of that patch, `share` = index of a group with common normals. Patches that only
    know the base body belong to the head and follow its shapes."""
    parts = []
    v = [p.grids["base"].reshape(-1, 3) for p in patches]
    tris = [bgeo.grid_tris(*p.grids["base"].shape[:2], not p.flip) for p in patches]
    off = np.cumsum([0] + [len(x) for x in v])
    key = np.column_stack([np.round(np.vstack(v) / 2e-5), np.concatenate([np.full(len(x), p.share or 0) for x, p in zip(v, patches)])]).astype(np.int64)
    _, back = np.unique(key, axis=0, return_inverse=True)
    back = back.reshape(-1)
    n = np.zeros((back.max() + 1, 3))
    for x, t, o in zip(v, tris, off):
        c = np.cross(x[t[:, 1]] - x[t[:, 0]], x[t[:, 2]] - x[t[:, 0]])
        # Weighted by angle and not by area, or long thin quads would pull the light.
        c = unit(c) * np.sqrt(np.linalg.norm(c, axis=1, keepdims=True) + 1e-14)
        for k in range(3):
            np.add.at(n, back[t[:, k] + o], c)
    n = unit(n)[back]
    for p, x, t, o in zip(patches, v, tris, off):
        g = p.grids["base"]
        nu, nv = g.shape[:2]
        across = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g, axis=0), axis=2).mean(1))]
        down = np.r_[0, np.cumsum(np.linalg.norm(np.diff(g, axis=1), axis=2).mean(0))]
        U, D = np.meshgrid(across, down, indexing="ij")
        hem = nv - 1 if p.hem is None else p.hem
        attrs = {"down": down[hem] - D, "along": U, "top": D, "dip": np.zeros_like(U) if p.dip is None else np.broadcast_to(p.dip, U.shape), **p.attrs}
        area = np.linalg.norm(np.cross(x[t[:, 1]] - x[t[:, 0]], x[t[:, 2]] - x[t[:, 0]]), axis=1)
        q = Part(x, t[area > 1e-12], p.mat, np.stack([U if not p.flip else -U, -D], -1).reshape(-1, 2), 0, paint=p.paint, follow=None, density=p.density,
                 attrs={k: np.broadcast_to(a, U.shape).reshape(-1) for k, a in attrs.items()}, n=n[o:o + len(x)],
                 outline=None if p.outline is None else np.broadcast_to(p.outline, U.shape).reshape(-1))
        how = p.weights or weights
        w = how(x) if how else {}
        if soft:
            w = {b: _blur(a.reshape(nu, nv), soft).reshape(-1) for b, a in w.items()}
        q.w = w
        if len(p.grids) > 1:
            q.morphs = {s: (p.grids[s] - p.grids[r]).reshape(-1, 3) for s, r in fig.parents.items()}
        else:
            q.follow = "hair"
        q.twin = None if p.twin is None else parts[p.twin]
        parts.append(q)
    return parts


def _blur(a, rounds):
    for _ in range(rounds):
        e = np.pad(a, 1, mode="edge")
        a = .5 * a + .125 * (e[:-2, 1:-1] + e[2:, 1:-1] + e[1:-1, :-2] + e[1:-1, 2:])
    return a


def every(fig, make):
    return {n: np.asarray(make(b), float) for n, b in fig.bodies.items()}


def mirror(patches, start=0):
    """The patches of the left side for the right one, with the same texels."""
    out = []
    for i, p in enumerate(patches):
        flip = {n: g * [-1, 1, 1] for n, g in p.grids.items()}
        out.append(Patch(flip, p.mat, p.paint, not p.flip, start + i, p.density, p.attrs, p.dip, p.hem, p.weights, p.outline, p.share))
    return out


# --- legs ------------------------------------------------------------------------------------------

class Leg:
    """The left leg as a hanging cloth feels it: convex slices around its axis."""
    AZ = 48

    def __init__(self, body):
        self.body = body
        self.keys = [body.p(j) for j in ("foot_l", "calf_l", "thigh_l")]
        v = body.clothed(4)
        keep = body.weight_of("thigh_l", "calf_l", "foot_l", "ball_l", "pelvis") > .5
        tree = body.tree(v, keep & (v[:, 0] > -.002))
        th = np.linspace(-np.pi, np.pi, self.AZ, endpoint=False)
        self.ys = np.arange(.055, self.keys[2][1] + .01, .01)
        r = np.full((len(self.ys), self.AZ), np.nan)
        for i, y in enumerate(self.ys):
            o = self.axis(y)
            for j, a in enumerate(th):
                hit = tree.ray_cast(Vector(o), Vector((np.sin(a), 0, np.cos(a))), .3)
                if hit[0] is not None:
                    r[i, j] = hit[3]
        med = np.nanmedian(r, 1, keepdims=True)
        r = np.where(np.isfinite(r), np.minimum(r, 2.2 * med), med)
        c = np.cos(th[:, None] - th[None])
        hull = (r[:, None, :] * c[None]).max(2)
        r = np.where(c > .15, hull[:, None, :] / np.maximum(c[None], .15), np.inf).min(2)
        for _ in range(2):
            r = .5 * r + .25 * (np.roll(r, 1, 1) + np.roll(r, -1, 1))
        e = np.pad(r, ((1, 1), (0, 0)), mode="edge")
        self.r = .5 * r + .25 * (e[:-2] + e[2:])

    def axis(self, y):
        a, b, c = self.keys
        y = np.asarray(y, float)
        x = [np.interp(y, [a[1], b[1], c[1]], [a[k], b[k], c[k]]) for k in (0, 2)]
        # The axis of the bones runs in front of the calf.
        z = x[1] - .016 * bump(y, .68 * b[1], .20 * b[1])
        return np.stack([x[0], y, z], -1)

    def radius(self, y, azimuth):
        y, a = np.broadcast_arrays(np.asarray(y, float), np.asarray(azimuth, float) / 360 * self.AZ + self.AZ / 2)
        t = np.clip((y - self.ys[0]) / .01, 0, len(self.ys) - 1.001)
        i, j = t.astype(int), np.floor(a).astype(int)
        u, w = t - i, a - j
        j0, j1 = j % self.AZ, (j + 1) % self.AZ
        r = self.r
        return (1 - u) * ((1 - w) * r[i, j0] + w * r[i, j1]) + u * ((1 - w) * r[i + 1, j0] + w * r[i + 1, j1])

    def point(self, y, azimuth, radius):
        a = np.radians(np.asarray(azimuth, float))
        o = self.axis(y)
        return o + np.stack([np.sin(a) * radius, 0 * radius, np.cos(a) * radius], -1)


def legs(fig):
    """{body: Leg}, measured once."""
    if not hasattr(fig, "_cloth_legs"):
        fig._cloth_legs = {n: Leg(b) for n, b in fig.bodies.items()}
    return fig._cloth_legs


def leg_weights(fig, p, sock=False):
    """Weights of a trouser leg: the foot does not turn it, and the other leg does not pull it."""
    w = {b: x.copy() for b, x in fig.weights(p).items()}
    side = smoothstep(-.03, .03, p[:, 0])
    low = smoothstep(.84, .76, p[:, 1])
    out = {b: w.get(b, np.zeros(len(p))) for b in ("pelvis", "spine_01", "spine_02")}
    for bones in (("thigh",), ("calf",), ("foot", "ball")):
        l, r = (sum(w.get(f"{b}_{s}", 0) for b in bones) + np.zeros(len(p)) for s in "lr")
        name = bones[0] if bones[0] != "foot" or sock else "calf"
        for s, x, k in (("l", l, side), ("r", r, 1 - side)):
            out[f"{name}_{s}"] = out.get(f"{name}_{s}", 0) + lerp(x, (l + r) * k, low)
    s = np.maximum(sum(out.values()), 1e-9)
    return {b: x / s for b, x in out.items()}


class Trunk:
    """Waist and hips as a closed curve per height: the body itself above, its hull further down."""
    AZ = 72

    def __init__(self, body):
        self.body = body
        v = body.clothed(6)
        tree = body.tree(v, body.weight_of("pelvis", "spine", "thigh") > .5)
        self.ys = np.linspace(level(body, .80), level(body, 1.12), 44)
        th = np.linspace(-np.pi, np.pi, self.AZ, endpoint=False)
        r = np.full((len(self.ys), self.AZ), np.nan)
        for i, y in enumerate(self.ys):
            for j, a in enumerate(th):
                hit = tree.ray_cast(Vector((0, y, -.012)), Vector((np.sin(a), 0, np.cos(a))), .5)
                r[i, j] = hit[3] if hit[0] is not None else np.nan
        hull = np.linalg.norm(body.girdle(self.ys[:, None], np.degrees(th)[None])[..., [0, 2]] + [0, .012], axis=-1)
        r = np.where(np.isfinite(r), r, hull)
        for _ in range(2):
            # Spans the small of the back and the groin, but stays below a top.
            r = np.maximum(r, .25 * np.roll(r, 1, 1) + .25 * np.roll(r, -1, 1) + .5 * r)
        t = smoothstep(level(body, .925), level(body, .865), self.ys)[:, None]
        self.r = lerp(r, np.maximum(hull, r), t)

    def point(self, y, azimuth, off=0.0):
        """Place around the trunk; below the crotch the last curve goes on."""
        y, az = np.broadcast_arrays(np.asarray(y, float), np.asarray(azimuth, float))
        a = (az / 360 * self.AZ + self.AZ / 2)
        t = np.clip((y - self.ys[0]) / (self.ys[1] - self.ys[0]), 0, len(self.ys) - 1.001)
        i, j = t.astype(int), np.floor(a).astype(int)
        u, w = t - i, a - j
        j0, j1 = j % self.AZ, (j + 1) % self.AZ
        r = (1 - u) * ((1 - w) * self.r[i, j0] + w * self.r[i, j1]) + u * ((1 - w) * self.r[i + 1, j0] + w * self.r[i + 1, j1]) + off
        q = np.radians(az)
        return np.stack([r * np.sin(q), y, -.012 + r * np.cos(q)], -1)


def trunks(fig):
    if not hasattr(fig, "_cloth_trunks"):
        fig._cloth_trunks = {n: Trunk(b) for n, b in fig.bodies.items()}
    return fig._cloth_trunks


def tube(fig, rows, columns=36, grow=None, turned=0, **kw):
    """Patch around the left lower leg. `rows`: (height, distance to the skin) from the top down;
    `grow(y, azimuth)` adds folds."""
    rows = np.asarray(rows, float)
    az = np.linspace(-180, 180, columns + 1)
    A, Y = np.meshgrid(az, rows[:, 0], indexing="ij")
    O = np.broadcast_to(rows[:, 1], Y.shape) + (0 if grow is None else grow(Y, A))
    def make(b):
        leg, y = legs(fig)[b.name], level(b, Y)
        # Below the ankle the slices reach into the foot.
        low = level(b, .088)
        r = np.where(y < low, np.minimum(leg.radius(y, A), leg.radius(low, A) + .25 * (low - y)), leg.radius(y, A))
        return leg.point(y, A, r + O)
    return Patch(every(fig, make), attrs={"az": A, "y": Y, **kw.pop("attrs", {})}, **kw)


# --- painting --------------------------------------------------------------------------------------

def woven(d, kind="cotton", creases=.45, depth=.34):
    """Cloth with the shade of its modelled folds."""
    f = fabric.cloth(d, kind, creases)
    return fabric.shade(f, depth * smoothstep(.15, 1.0, d["dip"]), (.66, .66, .76)) if "dip" in d else f


def finish(f, d, width=.018):
    """Hem at the lower border of a patch, on both of its sides."""
    return fabric.hem(f, np.abs(d["down"]), d["along"], width)


# --- small things ----------------------------------------------------------------------------------

def rounded(size, r=.3, n=3):
    """A block with soft edges, centred: vertices, triangles. `size` = full lengths."""
    k = 2 * n + 2
    lin = np.r_[-1 + r * (1 - np.cos(np.linspace(0, np.pi / 2, n + 1))), 1 - r * (1 - np.sin(np.linspace(0, np.pi / 2, n + 1)))]
    del k
    lin = np.unique(np.round(lin, 6))
    m = len(lin)
    v, t = [], []
    for axis in range(3):
        for s in (-1, 1):
            a, b = np.meshgrid(lin, lin, indexing="ij")
            p = np.zeros((m, m, 3))
            p[..., axis], p[..., (axis + 1) % 3], p[..., (axis + 2) % 3] = s, a, b
            t.append(bgeo.grid_tris(m, m, s < 0) + sum(len(x) for x in v))
            v.append(p.reshape(-1, 3))
    v = np.vstack(v)
    # Push the corners onto a ball of radius r.
    core = np.clip(v, -(1 - r), 1 - r)
    d = v - core
    v = core + unit(d) * np.where(np.linalg.norm(d, axis=1, keepdims=True) > 1e-9, r, 0)
    return v * np.asarray(size, float) / 2, np.vstack(t)


def block(size, at=(0, 0, 0), frame=None, r=.3, mat="cloth_leather", paint=None, bend=None, **kw):
    """Rounded block as a part; `frame` = rows right, up, out. Unrolled by its six sides."""
    v, t = rounded(size, r)
    n = unit(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]))
    side = np.abs(n).argmax(1) * 2 + (np.take_along_axis(n, np.abs(n).argmax(1)[:, None], 1)[:, 0] > 0)
    corner = v[t]
    ax = np.abs(n).argmax(1)
    u = np.where((ax == 0)[:, None], corner[..., 2], corner[..., 0])
    w = np.where((ax == 1)[:, None], corner[..., 2], corner[..., 1])
    from surface import sew as split
    src, tri, uv, chart = split(t, side, np.stack([u, w], -1))
    q = v[src]
    local = q.copy()
    if bend is not None:
        q = bend(q)
    f = np.eye(3) if frame is None else np.asarray(frame, float)
    part = Part(q @ f + at, tri, mat, uv, chart, paint=paint, attrs={"lx": local[:, 0], "ly": local[:, 1], "lz": local[:, 2]}, angle=kw.pop("angle", 60), **kw)
    return part


def cord(points, radius=.0025, sides=6, mat="cloth_leather", paint=None, up=(0, 0, 1), closed=False, scale=None, **kw):
    """Round string along a path."""
    p = np.asarray(points, float)
    if closed:
        p = np.vstack([p, p[:1]])
    tan = np.gradient(p, axis=0)
    if closed:
        tan[0] = tan[-1] = p[1] - p[-2]
    tan = unit(tan)
    n = np.zeros_like(p)
    u = np.asarray(up, float)
    if abs(tan[0] @ unit(u)) > .95:
        u = np.array([1.0, 0, 0])
    n[0] = unit(u - (u @ tan[0]) * tan[0])
    for i in range(1, len(p)):
        n[i] = unit(n[i - 1] - (n[i - 1] @ tan[i]) * tan[i])
    b = np.cross(tan, n)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    k = (np.ones(len(p)) if scale is None else np.asarray(scale, float))[:, None, None] * radius
    ring = n[:, None] * np.cos(a)[None, :, None] + b[:, None] * np.sin(a)[None, :, None]
    if closed:      # Take the twist out.
        turn = np.arctan2(n[-1] @ b[0], n[-1] @ n[0])
        th = a[None] - turn * np.linspace(0, 1, len(p))[:, None]
        ring = n[:, None] * np.cos(th)[..., None] + b[:, None] * np.sin(th)[..., None]
    g = p[:, None] + ring * k
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    S, C = np.meshgrid(s, a * radius, indexing="ij")
    t = bgeo.grid_tris(len(p), sides + 1, False)
    v, m = g.reshape(-1, 3), sides + 1
    nr = ring.reshape(-1, 3)
    if (np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]) * nr[t[:, 0]]).sum() < 0:
        t = t[:, ::-1]
    if not closed:
        e = (len(p) - 1) * m
        caps = [[0, j, j + 1] for j in range(1, sides - 1)] + [[e, e + j + 1, e + j] for j in range(1, sides - 1)]
        c = np.array(caps)
        if np.cross(v[c[0, 1]] - v[c[0, 0]], v[c[0, 2]] - v[c[0, 0]]) @ tan[0] > 0:
            c = c[:, ::-1]
        t = np.vstack([t, c])
    return Part(v, t, mat, np.stack([C, -S], -1).reshape(-1, 2), 0, paint=paint, n=nr, attrs={"along": S.reshape(-1), "round": (C / radius).reshape(-1)}, **kw)


def lathe(profile, at=(0, 0, 0), frame=None, sides=16, mat="metal_trim", paint=None, angle=40.0, **kw):
    """Turned body: `profile` = (radius, height) along `frame[2]`."""
    prof = np.asarray(profile, float)
    a = np.linspace(0, 2 * np.pi, sides + 1)
    g = np.stack([np.cos(a)[:, None] * prof[None, :, 0], np.sin(a)[:, None] * prof[None, :, 0], np.broadcast_to(prof[:, 1], (sides + 1, len(prof)))], -1)
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(prof, axis=0), axis=1))]
    r = max(prof[:, 0].max(), 1e-4)
    U, S = np.meshgrid(a * r, s, indexing="ij")
    t = bgeo.grid_tris(sides + 1, len(prof), False)
    v = g.reshape(-1, 3)
    area = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
    t = t[area > 1e-13]
    c = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    mid = v[t].mean(1) - [0, 0, prof[:, 1].mean()]
    if (c * mid).sum() < 0:
        t = t[:, ::-1]
    f = np.eye(3) if frame is None else np.asarray(frame, float)
    return Part(v @ f + at, t, mat, np.stack([U, -S], -1).reshape(-1, 2), 0, paint=paint, angle=angle, **kw)


def facing(out, up=(0, 1, 0)):
    """Frame (right, up, out) that looks along `out`."""
    o = unit(np.asarray(out, float))
    r = unit(np.cross(up, o))
    return np.stack([r, np.cross(o, r), o])
