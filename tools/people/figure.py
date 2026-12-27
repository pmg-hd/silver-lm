"""The shared skeleton, the nine shapes of the body and the spring chains of the wardrobe.

Everything is modelled in the design pose of the kit (arms hanging at 22 degrees from the body) in
glTF space: metres, +Y up, facing +Z, left side at +X. Every shape is a complete body with the same
topology, so its morph target is the difference of vertices and of joints."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from scipy.spatial import cKDTree

import skull
from kits import bgeo, body, brig

unit, smoothstep, lerp = bgeo.unit, bgeo.smoothstep, bgeo.lerp

BODY_SHAPES = ("male", "heavy_f", "heavy_m", "slim_f", "slim_m", "strong_f", "strong_m", "elder_f", "elder_m")
FACE_SHAPES = skull.FACE_SHAPES
EXPRESSIONS = ("blink", "smile", "focus", "pain", "mouth_open")
CORRECTIONS = {"blink+eyes_big": .20, "blink+eyes_narrow": -.22}      # more or less way for the lids

FEMALE = {
    "root": (0, 0, 0), "pelvis": (0, .915, -.030), "spine_01": (0, 1.018, -.012), "spine_02": (0, 1.118, -.004), "spine_03": (0, 1.226, -.012),
    "neck_01": (0, 1.380, -.026), "Head": (0, 1.452, -.006), "clavicle_l": (.020, 1.354, .018), "upperarm_l": (.130, 1.314, -.034),
    "lowerarm_l": (.360, 1.314, -.039), "hand_l": (.582, 1.314, -.034), "thigh_l": (.086, .925, .000), "calf_l": (.086, .505, .002),
    "foot_l": (.086, .079, -.030), "ball_l": (.086, .016, .078), "ball_leaf_l": (.086, .016, .138),
}
MALE = {
    "root": (0, 0, 0), "pelvis": (0, .975, -.032), "spine_01": (0, 1.085, -.013), "spine_02": (0, 1.194, -.002), "spine_03": (0, 1.312, -.010),
    "neck_01": (0, 1.480, -.024), "Head": (0, 1.557, -.002), "clavicle_l": (.021, 1.452, .022), "upperarm_l": (.157, 1.402, -.040),
    "lowerarm_l": (.415, 1.402, -.045), "hand_l": (.662, 1.402, -.040), "thigh_l": (.091, .985, .000), "calf_l": (.091, .538, .002),
    "foot_l": (.091, .087, -.032), "ball_l": (.091, .019, .092), "ball_leaf_l": (.091, .019, .160),
}
_ARM = ("upperarm_l", "lowerarm_l", "hand_l")
_LEG = ("thigh_l", "calf_l", "foot_l", "ball_l", "ball_leaf_l")


def _shift(groups):
    return {b: np.array(d, float) for bones, d in groups for b in (bones if isinstance(bones, tuple) else (bones,))}


_BENT = _shift([("spine_02", (0, -.006, -.004)), ("spine_03", (0, -.016, -.008)), ("neck_01", (0, -.030, .012)), ("Head", (0, -.038, .026)),
                ("clavicle_l", (0, -.028, .008)), (_ARM, (-.004, -.034, .012))])
_WIDE = lambda arm, leg: _shift([(_ARM, (arm, 0, 0)), (_LEG, (leg, 0, 0))])

_f = lambda age, look: f"macrodetails/universal-female-{age}-{look}"
_m = lambda age, look: f"macrodetails/universal-male-{age}-{look}"
_AVG = "averagemuscle-averageweight"
_F_YOUNG = [("macrodetails/caucasian-female-young", .5), ("macrodetails/asian-female-young", .5)]
_M_YOUNG = [("macrodetails/caucasian-male-young", .55), ("macrodetails/asian-male-young", .45)]
_F_IDEAL = [(f"macrodetails/proportions/female-young-{_AVG}-idealproportions", .6), (f"breast/female-young-{_AVG}-averagecup-maxfirmness", .75)]
_M_IDEAL = [(f"macrodetails/proportions/male-young-{_AVG}-idealproportions", .7)]
_F_BASE = [(_f("young", _AVG), .80), (_f("young", "averagemuscle-minweight"), .15), (_f("young", "maxmuscle-averageweight"), .05)]
_M_BASE = [(_m("young", _AVG), .30), (_m("young", "averagemuscle-minweight"), .45), (_m("young", "maxmuscle-averageweight"), .25)]

# shape -> (parent, joints that move from the parent, targets, girth of the segments)
_THIN = {"neck_01": .72, "clavicle": .90, "upperarm": .85, "lowerarm": .88, "hand": .92, "calf": .95, "foot": .93, "spine_01": .96, "spine_02": .95}
_MAN = {"neck_01": .80, "clavicle": .92, "upperarm": .93, "hand": .97, "calf": .97, "foot": .96, "lowerarm": .97}
BODIES = {
    "base": (None, {}, _F_YOUNG + _F_BASE + _F_IDEAL, _THIN),
    "male": ("base", None, _M_YOUNG + _M_BASE + _M_IDEAL, _MAN),
    "heavy_f": ("base", _WIDE(.010, .012), _F_YOUNG + _F_IDEAL + [(_f("young", "averagemuscle-maxweight"), 1.15), (_f("young", _AVG), -.15)], _THIN),
    "heavy_m": ("male", _WIDE(.012, .012), _M_YOUNG + _M_IDEAL + [(_m("young", "averagemuscle-maxweight"), 1.15), (_m("young", _AVG), -.15)], _MAN),
    "slim_f": ("base", _WIDE(-.007, -.004), _F_YOUNG + _F_IDEAL + [(_f("young", "averagemuscle-minweight"), .5), (_f("young", "minmuscle-minweight"), .5)], _THIN),
    "slim_m": ("male", _WIDE(-.011, -.005), _M_YOUNG + _M_IDEAL + [(_m("young", "averagemuscle-minweight"), .4), (_m("young", "minmuscle-minweight"), .6)], _MAN),
    "strong_f": ("base", _WIDE(.010, .002), _F_YOUNG + _F_IDEAL + [(_f("young", "maxmuscle-averageweight"), .9), (_f("young", "maxmuscle-minweight"), .1)], _THIN),
    "strong_m": ("male", _WIDE(.018, .004), _M_YOUNG + _M_IDEAL + [(_m("young", "maxmuscle-averageweight"), .85), (_m("young", "maxmuscle-minweight"), .35), ("torso/torso-vshape-incr", .5)], _MAN),
    "elder_f": ("base", _BENT, [("macrodetails/caucasian-female-old", .5), ("macrodetails/asian-female-old", .5), (_f("old", _AVG), .7),
                                (_f("old", "minmuscle-averageweight"), .3)], _THIN),
    "elder_m": ("male", _BENT, [("macrodetails/caucasian-male-old", .55), ("macrodetails/asian-male-old", .45), (_m("old", _AVG), .7),
                                (_m("old", "minmuscle-averageweight"), .3)], _MAN),
}

COAT_ANGLES = (15.0, 57.0, 106.0, 157.0)    # azimuth of the left strands, front edge to back
NECK_RADIUS, NECK_AHEAD = (.055, .056), .026    # where the neck leaves the shoulders, base body
COAT_TOP, COAT_HEM, LINKS = .945, .300, 4   # height of the hinge and of the last tail, base body


CAPE_ANGLES = (-140.0, -160.0, 180.0, 160.0, 140.0)    # behind the shoulders, right to left
CAPE_TOP, CAPE_HEM = 1.300, .620


class Body:
    """One body: design pose vertices, joints and measuring tools."""

    def __init__(self, name, rig, posed, v, w, tri):
        self.name, self.rig, self.posed, self.v, self.w, self.tri = name, rig, posed, v, w, tri
        self.base = self
        self.joints = {b.name: b.bind_pos.copy() for b in rig.bones}
        self._cache = {}

    def p(self, bone):
        """Joint in the design pose."""
        return self.posed[bone][:3, 3].copy()

    def normals(self, v=None):
        return vertex_normals(self.v if v is None else v, self.tri)

    def weight_of(self, *names):
        """Summed skin weight of the bones whose name starts with one of `names`."""
        pick = [j for j, b in enumerate(self.rig.bones[:self.w.shape[1]]) if b.name.startswith(names)]
        return self.w[:, pick].sum(1)

    def relaxed(self, rounds, strength=.55):
        """The body smoothed until its anatomy is gone."""
        key = ("relaxed", rounds)
        if key not in self._cache:
            v = self.v.copy()
            m = self._smoother()
            for _ in range(rounds):
                v = v + strength * (m @ v - v)
            self._cache[key] = v
        return self._cache[key]

    def spanned(self, v, amount=1.0, sigma=.024, cell=.004):
        """Cloth spans the chest instead of modelling it: the front becomes a blurred height field,
        which has no folds however the mesh below is made."""
        from scipy.ndimage import gaussian_filter, map_coordinates
        x0, y0 = -.26, self.p("spine_03")[1] - .25
        source, v = v, self._unfold(v)
        nx, ny = 131, 121
        trunk = self.weight_of("spine", "clavicle", "pelvis")
        tree = BVHTree.FromPolygons(source.tolist(), self.tri[(trunk[self.tri] > .5).all(1)].tolist())
        z, hit = np.zeros((ny, nx)), np.zeros((ny, nx))
        for i in range(ny):
            for j in range(nx):
                p = tree.ray_cast((x0 + j * cell, y0 + i * cell, 1.0), (0, 0, -1))[0]
                if p is not None and p[2] > 0:
                    z[i, j], hit[i, j] = p[2], 1
        s = sigma / cell
        z = gaussian_filter(z * hit, s) / np.maximum(gaussian_filter(hit, s), 1e-6)
        gy, gx = np.gradient(z, cell)
        at = [(v[:, 1] - y0) / cell, (v[:, 0] - x0) / cell]
        look = lambda a: map_coordinates(a, at, order=1, mode="nearest")
        flat = 1 / np.sqrt(1 + gx ** 2 + gy ** 2)
        mark = np.zeros(len(v))
        mark[self.patch] = 1
        y = v[:, 1] - self.p("spine_03")[1]
        k = np.exp(-(((y - .03) / .125) ** 4)) * smoothstep(.55, .80, look(flat)) * smoothstep(.45, .85, look(gaussian_filter(hit, 2)))
        k = k * smoothstep(0, .04, v[:, 2]) * trunk * np.clip(np.asarray(amount) * 1.15, 0, 1)
        k = np.maximum(k, mark * smoothstep(.45, .65, look(flat)))
        out = v.copy()
        out[:, 2] = lerp(v[:, 2], look(z) + .004, k)
        return out

    def _unfold(self, v):
        """Spreads the vertices of the chest evenly in front view, which undoes every fold there."""
        from scipy.sparse import identity
        from scipy.sparse.linalg import spsolve
        k = self.patch
        rim = np.setdiff1d(np.arange(len(v)), k)
        lap = (identity(len(v)) - self._smoother()).tocsr()[k]
        out = v.copy()
        out[k] = spsolve(lap[:, k].tocsc(), -(lap[:, rim] @ v[rim]))
        return out

    def calm(self):
        """How much the anatomy is smoothed, 0..1: almost fully under the vest and shorts."""
        y = self.v[:, 1]
        cover = self.weight_of("pelvis", "spine", "clavicle") * smoothstep(.76, .84, y) * smoothstep(1.36, 1.28, y)
        fine = self.weight_of("hand", "thumb", "index", "middle", "ring", "pinky", "ball", "foot")
        return np.clip(cover * .90 + .22 * (1 - fine), 0, .92)

    def modest(self, calm):
        """The body that is shown: calmer, with a plain vest and shorts. `calm` comes from the base."""
        if "modest" not in self._cache:
            v = lerp(self.v, self.relaxed(7), calm[:, None])
            # Relaxing shrinks: give the volume back.
            v = v + self.normals(v) * (calm * .0018)[:, None]
            self._cache["modest"] = self.spanned(v, calm)
        return self._cache["modest"]

    def clothed(self, relax):
        """The body as clothes feel it: smooth and nowhere below the skin. Needs `modest` first."""
        key = ("clothed", relax)
        if key not in self._cache:
            skin, m = self._cache["modest"], self._smoother()
            v, n = skin, self.normals(skin)
            for _ in range(relax):
                v = v + .55 * (m @ v - v)
            sink = np.maximum(((skin - v) * n).sum(1), 0)
            for _ in range(3):      # A calm lift that still covers the deepest places.
                sink = np.maximum(sink, m @ sink)
            self._cache[key] = v + n * (.3 * sink + .7 * (m @ sink))[:, None]
        return self._cache[key]

    def _smoother(self):
        if "smoother" not in self._cache:
            self._cache["smoother"] = smoother(self.tri, len(self.v))
        return self._cache["smoother"]

    def neck_top(self):
        """Where the neck ends inside the skull."""
        return self.p("Head") + [0, .034, -.004]

    def neck(self, azimuth, t=0.0, off=0.0):
        """Points on the neck: `t` = 0 on the shoulders .. 1 inside the skull, `off` metres outside.
        The neck of the base mesh is thicker and hidden, so collars start from here."""
        a, t, off = np.broadcast_arrays(np.radians(np.asarray(azimuth, float)), np.asarray(t, float), np.asarray(off, float))
        if "neck" not in self._cache:
            from scipy.ndimage import gaussian_filter1d
            tree, th = self.tree(), np.linspace(-np.pi, np.pi, 72, endpoint=False)
            k = self.p("Head")[1] / FEMALE["Head"][1]
            c, up = self.p("neck_01") + [0, -.12, NECK_AHEAD * k], Vector((0, 1, 0))

            def leaves(a):
                """Where a line going up comes out of the shoulders; a bent back or a
                thick neck asks for a smaller or a wider ring."""
                for r in sorted(np.linspace(.6, 1.6, 21), key=lambda r: abs(r - 1)):
                    q = Vector(c + r * k * np.array([np.sin(a) * NECK_RADIUS[0], 0, np.cos(a) * NECK_RADIUS[1]]))
                    while True:
                        x, n, _, _ = tree.ray_cast(q, up)
                        if x is None or x[1] > c[1] + .17:
                            break
                        if n[1] > 0:
                            return x[:]
                        q = x + up * 1e-4
                raise ValueError(f"{self.name}: no neck at {np.degrees(a):.0f}")
            ring = np.array([leaves(a) for a in th])
            ring = gaussian_filter1d(ring, 1.5, axis=0, mode="wrap")
            self._cache["neck"] = ring
        ring = self._cache["neck"]
        b = ((a + np.pi) / (2 * np.pi) * 72) % 72
        j, w = np.floor(b).astype(int) % 72, (b - np.floor(b))[..., None]
        p = loft_neck(self, (1 - w) * ring[j] + w * ring[(j + 1) % 72], t[..., None])
        out = np.stack([np.sin(a), 0 * a, np.cos(a)], -1)
        # The skin of strong and heavy necks is wider than the calm line above.
        axis = self.p("neck_01") + (self.neck_top() - self.p("neck_01")) * ((p[..., 1:2] - self.p("neck_01")[1]) / (self.neck_top()[1] - self.p("neck_01")[1])) + [0, 0, .010]
        far = np.hypot(p[..., 0] - axis[..., 0], p[..., 2] - axis[..., 2])
        p = p + out * np.clip(self._nape(p[..., 1], a) + .0008 - far, 0, .03)[..., None]
        return p + out * off[..., None]

    def _nape(self, y, a):
        """Distance of the skin from the axis of the neck, at a height and an azimuth in radians."""
        from scipy.ndimage import map_coordinates
        root, top = self.p("neck_01"), self.neck_top()
        ys = np.linspace(root[1] - .05, top[1] - .01, 24)
        if "nape" not in self._cache:
            v = self._cache.get("modest", self.v)
            b = self.base
            c = b.p("neck_01")
            d = np.hypot(b.v[:, 0] / NECK_RADIUS[0], (b.v[:, 2] - c[2] - NECK_AHEAD) / NECK_RADIUS[1])
            keep = np.maximum((d - 1) * .055, c[1] - .030 - .7 * (b.v[:, 2] - c[2] + .035) - b.v[:, 1]) > -.004
            keep &= b.weight_of("Head") < .5
            t = self.tri[keep[self.tri].all(1)]
            e = np.vstack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
            u, n = np.unique(np.sort(e, 1), axis=0, return_counts=True)
            rim = np.unique(u[n == 1])
            rim = rim[(np.abs(d[rim] - 1) < .25) & (b.v[rim, 1] > c[1] - .06)]
            rim = rim[np.argsort(np.arctan2(b.v[rim, 0], b.v[rim, 2] - c[2] - NECK_AHEAD))]
            rows = np.linspace(0, 1, 12)
            g = np.stack([loft_neck(self, v[rim], np.full((len(rim), 1), k)) for k in rows], 1)
            quads = bgeo.grid_tris(len(rim), 12, False, True) + len(v)
            tree = BVHTree.FromPolygons(np.vstack([v, g.reshape(-1, 3)]).tolist(), np.vstack([t, quads]).tolist())
            r = np.zeros((24, 72))
            for i, h in enumerate(ys):
                o = root + (top - root) * ((h - root[1]) / (top[1] - root[1])) + [0, 0, .010]
                for j, x in enumerate(np.linspace(-np.pi, np.pi, 72, endpoint=False)):
                    hit = tree.ray_cast(Vector((o[0], h, o[2])), Vector((np.sin(x), 0, np.cos(x))), .11)
                    r[i, j] = hit[3] if hit[0] is not None else 0
            r = np.maximum(r, .5 * (np.roll(r, 1, 1) + np.roll(r, -1, 1)))
            for _ in range(3):
                r = .5 * r + .25 * (np.roll(r, 1, 1) + np.roll(r, -1, 1))
            self._cache["nape"] = np.hstack([r, r[:, :1]])
        i = (np.asarray(y) - ys[0]) / (ys[1] - ys[0])
        j = ((np.asarray(a) + np.pi) / (2 * np.pi) * 72) % 72
        r = map_coordinates(self._cache["nape"], [np.atleast_1d(i), np.atleast_1d(j)], order=1, mode="nearest").reshape(np.shape(i))
        return np.where((i < 0) | (i > 23), 0, r)

    def tree(self, v=None, mask=None):
        v = self.v if v is None else v
        t = self.tri if mask is None else self.tri[mask[self.tri].all(1)]
        return BVHTree.FromPolygons(v.tolist(), t.tolist())

    def girdle(self, y, azimuth, off=0.0, pull=.012, bones=("pelvis", "spine", "thigh", "calf", "foot")):
        """Closed curve around trunk and legs as a hanging cloth sees it: the convex hull of the slice
        at height `y`. Azimuth in degrees, 0 = front, 90 = left. Returns points."""
        y, az = np.broadcast_arrays(np.asarray(y, float), np.radians(np.asarray(azimuth, float)))
        key = ("girdle", bones)
        if key not in self._cache:
            th = np.linspace(-np.pi, np.pi, 72, endpoint=False)
            d = np.column_stack([np.sin(th), np.cos(th)])
            keep = self.weight_of(*bones) > .5
            q = self.v[keep]
            ys = np.arange(.02, 1.50, .012)
            hull = np.zeros((len(ys), 72))
            for i, h in enumerate(ys):
                s = q[np.abs(q[:, 1] - h) < pull]
                hull[i] = np.max((s[:, [0, 2]] - [0, -.012]) @ d.T, axis=0) if len(s) > 3 else np.nan
            for j in range(72):
                ok = np.isfinite(hull[:, j])
                hull[:, j] = np.interp(ys, ys[ok], hull[ok, j])
            hull = bgeo._blur(hull, 1.5, 0.8)
            # Support function to radius.
            c = np.cos(th[:, None] - th[None])
            r = np.where(c > .15, hull[:, None, :] / np.maximum(c[None], .15), np.inf).min(2)
            self._cache[key] = ys, bgeo._blur(r, 0.8, 1.0)
        ys, r = self._cache[key]
        a = np.clip((y - ys[0]) / (ys[1] - ys[0]), 0, len(ys) - 1.001)
        b = ((az + np.pi) / (2 * np.pi) * 72) % 72
        i, j = a.astype(int), np.floor(b).astype(int)
        u, w = a - i, b - j
        j0, j1 = j % 72, (j + 1) % 72
        rad = (1 - u) * ((1 - w) * r[i, j0] + w * r[i, j1]) + u * ((1 - w) * r[i + 1, j0] + w * r[i + 1, j1]) + off
        return np.stack([rad * np.sin(az), y, -.012 + rad * np.cos(az)], -1)


def loft_neck(body, ring, t):
    """Moves points of the ring around the root of the neck up into the skull."""
    top = body.neck_top()
    base = body.p("neck_01") + [0, 0, NECK_AHEAD]
    d = (ring - base) * [1, 0, 1]
    r = np.linalg.norm(d, axis=-1, keepdims=True)
    end = top + d / r * (.4 * r + .038 * body.p("Head")[1] / FEMALE["Head"][1] - .012)
    h = 1 - (1 - np.clip(t, 0, 1)) ** 1.8
    return np.stack([lerp(ring[..., 0], end[..., 0], h[..., 0]), lerp(ring[..., 1], end[..., 1], t[..., 0]), lerp(ring[..., 2], end[..., 2], h[..., 0])], -1)


def _fatten(v, w, tri, rig, posed, man):
    """Rounds a body off: weight sits on belly, hips, thighs and upper arms."""
    of = lambda *names: w[:, [rig.index[n] for n in names]].sum(1)
    at = lambda b: posed[b][:3, 3]
    y0, y1 = at("pelvis")[1], at("spine_03")[1]
    t = (v[:, 1] - y0) / (y1 - y0)
    n = vertex_normals(v, tri)
    trunk = of("pelvis", "spine_01", "spine_02", "spine_03")
    belly = np.exp(-((t - (.42 if man else .30)) / .42) ** 2)
    front = smoothstep(-.4, .9, n[:, 2])
    grow = trunk * belly * ((.044 + .066 * front) if man else (.044 + .040 * front))
    grow += trunk * np.exp(-((t + .15) / .35) ** 2) * (.022 if man else .042)
    for s in "lr":
        for bone, end, amount, c in (("thigh", "calf", .022 if man else .034, .25), ("upperarm", "lowerarm", .019, .45), ("calf", "foot", .011, .3), ("lowerarm", "hand", .009, .3)):
            a, b = at(f"{bone}_{s}"), at(f"{end}_{s}")
            x = (v - a) @ (b - a) / ((b - a) @ (b - a))
            grow += of(f"{bone}_{s}") * amount * np.exp(-((x - c) / .45) ** 2)
    m = smoother(tri, len(v))
    for _ in range(12):
        grow = .4 * grow + .6 * (m @ grow)
    out = v + n * grow[:, None]
    soft = np.clip(trunk + of("thigh_l", "thigh_r", "upperarm_l", "upperarm_r"), 0, 1)[:, None] * .5
    for _ in range(6):
        out = out + soft * (m @ out - out)
    return out


def _harden(v, w, tri, rig, posed, amount):
    """Fuller shoulders, upper arms, forearms and calves."""
    grow = np.zeros(len(v))
    for s in "lr":
        for bone, end, k, c in (("upperarm", "lowerarm", 1.0, .30), ("lowerarm", "hand", .55, .25), ("calf", "foot", .5, .25), ("thigh", "calf", .6, .35), ("clavicle", "upperarm", .45, .9)):
            a, b = posed[f"{bone}_{s}"][:3, 3], posed[f"{end}_{s}"][:3, 3]
            x = (v - a) @ (b - a) / ((b - a) @ (b - a))
            grow += w[:, rig.index[f"{bone}_{s}"]] * amount * k * np.exp(-((x - c) / .35) ** 2)
    m = smoother(tri, len(v))
    for _ in range(8):
        grow = .4 * grow + .6 * (m @ grow)
    return v + vertex_normals(v, tri) * grow[:, None]


def vertex_normals(v, tri):
    n = np.zeros_like(v)
    c = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    for k in range(3):
        np.add.at(n, tri[:, k], c)
    return unit(n)


def smoother(tri, n):
    """Sparse matrix that averages the neighbours of every vertex."""
    from scipy.sparse import coo_matrix, diags
    e = np.vstack([tri[:, [0, 1]], tri[:, [1, 2]], tri[:, [2, 0]]])
    e = np.unique(np.sort(e, 1), axis=0)
    a = coo_matrix((np.ones(2 * len(e)), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), (n, n)).tocsr()
    return diags(1 / np.maximum(np.asarray(a.sum(1)).reshape(-1), 1)) @ a


class Figure:
    """The base body, its shapes and everything that has to follow them."""

    def __init__(self, library, makehuman):
        self.bodies, joints = {}, {}
        for name, (parent, move, targets, girth) in BODIES.items():
            if name == "base":
                joints[name] = {k: np.array(p, float) for k, p in FEMALE.items()}
            elif move is None:
                joints[name] = {k: np.array(p, float) for k, p in MALE.items()}
            else:
                joints[name] = {k: p + move.get(k, 0) for k, p in joints[parent].items()}
            man = name == "male" or parent == "male"
            brig.JOINTS, brig.HAND_SCALE, body.TARGETS = joints[name], (.985 if man else .90), targets
            rig = brig.Rig(library)
            posed = rig.pose(brig.design_pose_deltas())
            human = body.HumanBase(makehuman)
            v, w = body.fit_body(human, rig, posed, girth)
            f = human.faces
            tri = np.vstack([f[:, [0, 1, 2]], f[:, [0, 2, 3]]])
            if name.startswith("heavy"):
                v = _fatten(v, w, tri, rig, posed, man)
            if name.startswith("strong"):
                v = _harden(v, w, tri, rig, posed, .010 if man else .005)
            self.bodies[name] = Body(name, rig, posed, v, w, tri)
        self.base = self.bodies["base"]
        for b in self.bodies.values():
            b.base = self.base
        self._soften()
        self._chest()
        self.rig, self.posed, self.w, self.tri = self.base.rig, self.base.posed, self.base.w, self.base.tri
        self.parents = {n: b[0] for n, b in BODIES.items() if b[0]}
        calm = self.base.calm()
        for b in self.bodies.values():
            b.modest(calm)
        self._springs()
        self._matrices()

    def _soften(self, rounds=14):
        """Wider blends of the weights around the shoulders, so that raised or crossed arms do not
        fold the skin and the clothes on it."""
        b = self.base
        near = np.min([np.linalg.norm(b.v - b.p(f"upperarm_{s}") - [0, .01, 0], axis=1) for s in "lr"], 0)
        k = (.7 * smoothstep(.150, .070, near))[:, None]
        m, w = b._smoother(), b.w
        for _ in range(rounds):
            w = w + k * (m @ w - w)
        w = w / w.sum(1, keepdims=True)
        for x in self.bodies.values():
            x.w = w

    def _chest(self, radius=.066):
        """Marks the front of the chest, where the mesh is dense and folded, for `Body.spanned`."""
        b = self.base
        y = b.p("spine_03")[1]
        front = (b.weight_of("spine", "clavicle") > .9) & (np.abs(b.v[:, 1] - y - .02) < .11) & (b.v[:, 2] > .03)
        patch = np.zeros(len(b.v), bool)
        for side in (1, -1):
            i = np.flatnonzero(front & (b.v[:, 0] * side > .05))
            tip = b.v[i[np.argmax(b.v[i, 2])]]
            patch |= front & (np.linalg.norm(b.v - tip, axis=1) < radius)
        for x in self.bodies.values():
            x.patch = np.flatnonzero(patch)

    @property
    def v(self):
        return self.base.v

    def p(self, bone):
        return self.base.p(bone)

    def neck_gap(self, v, wider=0.0):
        """Metres outside the column of the neck, negative inside. Also positive below its root."""
        c = self.p("neck_01")
        r = np.hypot(v[:, 0] / (NECK_RADIUS[0] + wider), (v[:, 2] - c[2] - NECK_AHEAD) / (NECK_RADIUS[1] + wider))
        return np.maximum((r - 1) * (.055 + wider), c[1] - .030 - .7 * (v[:, 2] - c[2] + .035) - v[:, 1])

    def head(self, points):
        """Face space (see skull.py) to design space."""
        return skull.to_design(points, self.p("Head"))

    def weight_of(self, *names):
        return self.base.weight_of(*names)

    # --- shapes ------------------------------------------------------------------------------------

    def through(self, make):
        """Evaluates `make(body)`, which returns points, on every body. Returns the points on the base
        and {shape: displacement}. The number of points must not depend on the body."""
        at = {n: np.asarray(make(b), float) for n, b in self.bodies.items()}
        return at["base"], {s: at[s] - at[p] for s, p in self.parents.items()}

    def _anchor(self, points, k=24):
        """Smooth partition of the skin around every point. The support grows with the distance, so
        cloth that hangs away from the body follows a region and not a single vertex."""
        if not hasattr(self, "_tree"):
            self._live = np.flatnonzero(self.weight_of("Head") < .5)
            self._tree = cKDTree(self.v[self._live])
        d, i = self._tree.query(points, k=k)
        s = np.maximum(d[:, :1] * .7, .010)
        a = np.exp(-((d - d[:, :1]) / s) ** 2)
        return self._live[i], a / a.sum(1, keepdims=True)

    def carry(self, points):
        """{shape: displacement} of arbitrary points in design pose that ride on the skin below."""
        points = np.asarray(points, float).reshape(-1, 3)
        i, a = self._anchor(points)
        return {s: np.einsum("nk,nkc->nc", a, (self.bodies[s].v - self.bodies[p].v)[i]) for s, p in self.parents.items()}

    def head_shift(self, shape):
        """Movement of the head joint."""
        p = self.parents.get(shape)
        return self.bodies[shape].p("Head") - self.bodies[p].p("Head") if p else np.zeros(3)

    def carry_head(self, points, kind="free"):
        """The same for points on the head: every shape of body and face. `kind` as in skull.shape."""
        f = skull.to_face(points, self.p("Head"))
        return {s: skull.shape(s, f, kind) * skull.SCALE + self.head_shift(s) for s in BODY_SHAPES + FACE_SHAPES}

    def carry_hair(self, points):
        """Hair: follows the head, and further down also makes room for a wider back and chest."""
        points = np.asarray(points, float).reshape(-1, 3)
        d = self.carry_head(points, "free")
        k = smoothstep(self.p("Head")[1] - .045, self.p("neck_01")[1] - .055, points[:, 1])[:, None]
        if k.max() > 0:
            for s, e in self.carry(points).items():
                side = e * [0, 0, 1]        # Only depth: the chains keep their place across the back.
                d[s] = d[s] + k * (side - d[s] * [0, 0, 1])
        return d

    def weights(self, points, bones=None, k=12):
        """Skin weights carried over to arbitrary points: {bone: array}. `bones` keeps only these."""
        i, a = self._anchor(np.asarray(points, float).reshape(-1, 3), k)
        return self.named(np.einsum("nk,nkb->nb", a, self.w[i]), bones)

    def named(self, w, bones=None):
        names = [b.name for b in self.rig.bones[:self.w.shape[1]]]
        if bones:
            keep = np.array([n in bones for n in names])
            w = w * keep + 1e-9 * keep
        w = w / np.maximum(w.sum(1, keepdims=True), 1e-9)
        return {n: w[:, j] for j, n in enumerate(names) if w[:, j].max() > 1e-4}

    # --- springs -----------------------------------------------------------------------------------

    def _springs(self):
        """The fixed chains of docs/PEOPLE.md and how their joints follow the shapes."""
        self.chains, self.spring_shift = {}, {s: {} for s in BODY_SHAPES + FACE_SHAPES}
        for prefix, points in hair_chains(self).items():
            self._add(prefix, "Head", points, self.carry_hair(points))
        for n in range(8):
            left = n >= 4
            az = COAT_ANGLES[7 - n] if left else -COAT_ANGLES[n]
            at, d = self.through(lambda b: coat_line(b, az))
            self._add(f"spring_coat_{n}", "pelvis", at, d)
        for n, az in enumerate(CAPE_ANGLES):
            at, d = self.through(lambda b: cape_line(b, az))
            self._add(f"spring_cape_{n}", "spine_03", at, d)
        for n, x in enumerate((-.050, .050)):
            at, d = self.through(lambda b: scarf_line(b, x))
            self._add(f"spring_scarf_{n}", "spine_03", at, d)
        for b in self.rig.bones[self.rig.base_count:]:
            self.posed[b.name] = self.rig.bind_matrix(b.name)

    def _add(self, prefix, parent, points, moves):
        names = self.rig.add_chain(prefix, parent, points)
        self.chains[prefix] = names
        for s, d in moves.items():
            for name, x in zip([*names, f"{prefix}_end"], d):
                self.spring_shift[s][name] = x

    def coat_weights(self, points, hold=.055, front="open"):
        """Weights of a skirt or coat below the belt. `hold` = height of the zone below the hinge that
        still follows the pelvis; `front`: open leaves both front edges independent, closed blends
        them for a skirt."""
        points = np.asarray(points, float)
        az = np.degrees(np.arctan2(points[:, 0], points[:, 2] + .012))
        return self._strands(az, (COAT_TOP - points[:, 1]) / (COAT_TOP - COAT_HEM), hold / (COAT_TOP - COAT_HEM), front)

    def _strands(self, az, s, hold, front):
        # Strands 0..3 on the right from front to back, 4..7 on the left from back to front.
        ring = np.r_[-np.asarray(COAT_ANGLES), COAT_ANGLES[::-1]]
        turn = lambda q: (q + 360) % 360
        order = np.argsort(turn(ring))
        ang = turn(ring)[order]
        q = turn(az)
        w = np.zeros((len(q), 8))
        ext = np.r_[ang[-1] - 360, ang, ang[0] + 360]
        idx = np.r_[order[-1], order, order[0]]
        j = np.clip(np.searchsorted(ext, q, side="right") - 1, 0, 8)
        t = (q - ext[j]) / (ext[j + 1] - ext[j])
        if front == "open":
            edge = (j == 0) | (j == 8)
            t = np.where(edge, np.where(j == 0, 1.0, 0.0), t)
        np.add.at(w, (np.arange(len(q)), idx[j]), 1 - t)
        np.add.at(w, (np.arange(len(q)), idx[j + 1]), t)
        keep = 1 - smoothstep(0.0, max(hold, 1e-4), s)
        out = {"pelvis": keep}
        y = np.clip(np.clip(s, 0, 1.2) * LINKS - .5, 0, LINKS - 1)
        for strand in range(8):
            for k in range(LINKS):
                b = np.clip(1 - np.abs(y - k), 0, 1)
                x = (1 - keep) * w[:, strand] * b * b * (3 - 2 * b)
                if x.max() > 0:
                    out[self.chains[f"spring_coat_{strand}"][k]] = x
        return out

    def chain_weights(self, points, prefixes, start=0.0, parent="Head", sharp=1.0):
        """Weights of hair that hangs along the chains `prefixes`: across by the distance to every
        chain, down by the closest place along it. `start` = metres below the first joint that still
        follow the parent bone."""
        points = np.asarray(points, float)
        lines = [np.array([self.rig.pos(n) for n in self.chains[p]] + [self.rig.pos(f"{p}_end")]) for p in prefixes]
        near, along = [], []
        for c in lines:
            s0 = np.r_[0, np.cumsum(np.linalg.norm(np.diff(c, axis=0), axis=1))]
            best, where = np.full(len(points), np.inf), np.zeros(len(points))
            for k in range(len(c) - 1):
                e = c[k + 1] - c[k]
                t = np.clip((points - c[k]) @ e / (e @ e), 0, 1)
                d = np.linalg.norm(points - c[k] - t[:, None] * e, axis=1)
                where = np.where(d < best, s0[k] + t * (s0[k + 1] - s0[k]), where)
                best = np.minimum(best, d)
            near.append(best), along.append(where)
        near = np.stack(near, 1)
        share = 1 / (near + .012) ** (2 * sharp)
        share /= share.sum(1, keepdims=True)
        out = {parent: np.zeros(len(points))}
        for j, (p, c) in enumerate(zip(prefixes, lines)):
            seg = np.linalg.norm(np.diff(c, axis=0), axis=1)
            mid = np.r_[0, np.cumsum(seg)][:-1] + seg * .5
            free = smoothstep(start, start + seg[0] * .8, along[j])
            out[parent] += share[:, j] * (1 - free)
            y = np.interp(along[j], mid, np.arange(len(mid)))
            for k, name in enumerate(self.chains[p]):
                b = np.clip(1 - np.abs(y - k), 0, 1)
                out[name] = share[:, j] * free * b * b * (3 - 2 * b)
        return out

    # --- skinning ----------------------------------------------------------------------------------

    def _matrices(self):
        rig = self.rig
        bind = np.stack([rig.bind_matrix(b.name) for b in rig.bones])
        self._delta = np.stack([self.posed[b.name] for b in rig.bones]) @ np.linalg.inv(bind)
        # Movement of the joints per shape, in bind pose (written to the file) and in design pose.
        self.joint_shift, self._slide = {}, {}
        for s in BODY_SHAPES + FACE_SHAPES:
            bound, posed = np.zeros((len(rig.bones), 3)), np.zeros((len(rig.bones), 3))
            if s in self.parents:
                a, b = self.bodies[s], self.bodies[self.parents[s]]
                for j, x in enumerate(rig.bones[:rig.base_count]):
                    bound[j] = a.joints[x.name] - b.joints[x.name]
                    posed[j] = a.p(x.name) - b.p(x.name)
            for j, x in enumerate(rig.bones[rig.base_count:], rig.base_count):
                bound[j] = posed[j] = self.spring_shift[s].get(x.name, np.zeros(3))
            self.joint_shift[s] = bound
            self._slide[s] = posed - np.einsum("bij,bj->bi", self._delta[:, :3, :3], bound)

    def unpose(self, v, n, weights, morphs):
        """Design pose to bind pose. `morphs`: {name: displacement}, body shapes with the movement of
        the joints included. Returns vertices, normals, joints, weights, morphs."""
        w = np.zeros((len(v), len(self.rig.bones)))
        for b, x in weights.items():
            w[:, self.rig.index[b]] += x
        order = np.argsort(-w, axis=1, kind="stable")[:, :4]
        ww = np.take_along_axis(w, order, 1)
        ww[ww < .01 * ww[:, :1]] = 0
        ww /= ww.sum(1, keepdims=True)
        order = np.where(ww == 0, 0, order)
        m = np.einsum("vk,vkij->vij", ww, self._delta[order])
        inv = np.linalg.inv(m[:, :3, :3])
        vb = np.einsum("vij,vj->vi", inv, v - m[:, :3, 3])
        nb = unit(np.einsum("vji,vj->vi", m[:, :3, :3], n))
        out = {}
        for s, d in morphs.items():
            if s in self._slide:
                d = d - np.einsum("vk,vkc->vc", ww, self._slide[s][order])
            out[s] = np.einsum("vij,vj->vi", inv, d)
        return vb, nb, order, ww, out


def hair_chains(fig):
    """Rest line of every hair chain, in design space. Links + 1 points each."""
    f = fig.head
    out = {}
    for s, k in (("l", 1), ("r", -1)):
        # Twin tails: from above and behind the ears, outside the shoulders, down to the waist.
        head = f([(k * .078, 1.640, -.052), (k * .122, 1.560, -.070)])
        out[f"spring_hair_tail_{s}_a"] = np.vstack([head, [(k * .150, 1.340, -.078), (k * .158, 1.170, -.080), (k * .160, .985, -.078)]])
        # Side locks in front of the ears, over the collarbones.
        out[f"spring_hair_front_{s}"] = np.vstack([f([(k * .074, 1.575, .040), (k * .076, 1.500, .044)]), [(k * .082, 1.300, .075)]])
    for name, x, wide in (("a", .055, .085), ("b", 0.0, 0.0), ("c", -.055, -.085)):
        head = f([(x, 1.610, -.100 + .25 * abs(x)), (x * 1.05, 1.515, -.108 + .25 * abs(x))])
        out[f"spring_hair_back_{name}"] = np.vstack([head, [(x * 1.15, 1.330, -.122), (wide, 1.160, -.135), (wide * 1.05, .960, -.135)]])
    return out


def coat_line(body, azimuth):
    """Rest line of one strand of the coat: from the hinge on the hips to the hem, a little flared."""
    drop = body.p("pelvis")[1] / FEMALE["pelvis"][1]
    s = np.linspace(0, 1, LINKS + 1)
    y = lerp(COAT_TOP, COAT_HEM, s) * drop
    return body.girdle(np.maximum(y, .82 * drop), azimuth, .012 + .070 * s) * [1, 0, 1] + y[:, None] * [0, 1, 0]


def cape_line(body, azimuth):
    """Rest line of one strand of a cape: from the shoulder blades down the back to above the knees."""
    k = body.p("neck_01")[1] / FEMALE["neck_01"][1]
    s = np.linspace(0, 1, LINKS + 1)
    y = lerp(CAPE_TOP, CAPE_HEM, s) * k
    # It hangs from the widest place above, like cloth.
    r = np.maximum.accumulate(np.linalg.norm(body.girdle(y, azimuth, 0.0)[:, [0, 2]] + [0, .012], axis=1)) + .014 + .040 * s
    a = np.radians(azimuth)
    return np.column_stack([r * np.sin(a), y, -.012 + r * np.cos(a)])


def scarf_line(body, x):
    """Rest line of one end of a scarf or shawl on the chest: three links from the collarbones."""
    k = body.p("neck_01")[1] / FEMALE["neck_01"][1]
    y = np.linspace(1.270, .990, 4) * k
    a = np.degrees(np.arctan2(x, .13))
    r = np.maximum.accumulate(body.girdle(y, a, .012)[:, 2])
    return np.column_stack([np.full(4, x * k), y, r])
