"""Shared state of the build: rig, fitted body, wrap surfaces and the output model."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from .body import HumanBase, fit_body
from .geo import Wrap, curve, lerp, smoothstep
from .model import Atlas, Model
from .rig import Rig, design_pose_deltas


class Context:
    def __init__(self, ual, makehuman):
        self.rig = Rig(ual)
        self.posed = self.rig.pose(design_pose_deltas())
        self.human = HumanBase(makehuman)
        v, w = fit_body(self.human, self.rig, self.posed)
        self.w = w
        self.v = self._shape(v)
        self.faces = self.human.faces
        self.tri = np.vstack([self.faces[:, [0, 1, 2]], self.faces[:, [0, 2, 3]]])
        self.armor = Atlas(2048)
        self.cloth = Atlas(2048)
        self.model = Model(self.rig, self.posed)
        self._wraps()

    def p(self, bone):
        return self.posed[bone][:3, 3].copy()

    def bone_weight(self, *names):
        return sum(self.w[:, self.rig.index[n]] for n in names)

    def _shape(self, v):
        """Pushes the realistic body towards the proportions of the sheets."""
        v = v.copy()
        torso = self.bone_weight("pelvis", "spine_01", "spine_02", "spine_03")
        y = v[:, 1]
        sx = curve([0.80, 0.90, 0.97, 1.03, 1.10, 1.17, 1.25, 1.32], [1.0, 0.99, 0.94, 0.88, 0.845, 0.90, 0.98, 1.0])
        sz = curve([0.80, 0.90, 0.97, 1.03, 1.10, 1.17, 1.25, 1.32], [0.92, 0.88, 0.89, 0.90, 0.88, 0.92, 0.98, 1.0])
        k = torso
        v[:, 0] *= lerp(1, sx(y), k)
        v[:, 2] = lerp(v[:, 2], (v[:, 2] - 0.005) * sz(y) + 0.005, k)
        for s in "lr":
            a, b, c = self.p(f"thigh_{s}"), self.p(f"calf_{s}"), self.p(f"foot_{s}")
            for p0, p1, bone, f in ((a, b, "thigh", curve([0, 0.25, 0.7, 1], [1.03, 1.11, 1.09, 1.04])),
                                    (b, c, "calf", curve([0, 0.3, 1], [1.04, 1.06, 0.98]))):
                d = p1 - p0
                t = (v - p0) @ d / (d @ d)
                r = v - p0 - np.clip(t, 0, 1)[:, None] * d
                # Fuller seen from the front, flatter in profile.
                k = f(np.clip(t, 0, 1))[:, None] * np.array([1.05, 1.0, 0.92])
                v += r * self.bone_weight(f"{bone}_{s}")[:, None] * (k - 1)
        return v

    def bvh(self, mask, smooth=0):
        """Ray caster over the faces whose vertices are all selected."""
        keep = mask[self.faces].all(1)
        tree = BVHTree.FromPolygons(self.v.tolist(), self.faces[keep].tolist())

        def cast(o, d, rmax):
            hit = tree.ray_cast(Vector(o), Vector(d), rmax)
            return hit[3] if hit[0] is not None else np.nan

        cast.tree = tree
        return cast

    def _wraps(self):
        w = self.bone_weight
        torso = w("pelvis", "spine_01", "spine_02", "spine_03", "neck_01") + 0.6 * w("clavicle_l", "clavicle_r")
        cast = self.bvh((torso > 0.35) & (np.abs(self.v[:, 0]) < 0.17))
        axis = [(0, 0.84, -0.015), (0, 0.95, -0.010), (0, 1.06, 0.004), (0, 1.18, 0.0), (0, 1.30, -0.012), (0, 1.42, -0.030)]
        self.torso = Wrap(axis, (0, 0, 1), cast, nt=90, nth=96, blur=(1.0, 1.0), rmax=0.35)
        arm = w("upperarm_l", "lowerarm_l", "hand_l")
        cast = self.bvh(arm > 0.45)
        self.arm = Wrap([self.p("hand_l"), self.p("lowerarm_l"), self.p("upperarm_l")], (0, 0, 1), cast, nt=70, nth=48, blur=(2.0, 2.0), rmax=0.14)
        leg = w("thigh_l", "calf_l", "foot_l", "pelvis") * (self.v[:, 0] > -0.004)
        cast = self.bvh(leg > 0.4)
        self.leg = Wrap([self.p("foot_l"), self.p("calf_l"), self.p("thigh_l")], (0, 0, 1), cast, nt=100, nth=48, blur=(2.0, 2.0), rmax=0.2)
        for wr in (self.torso, self.arm, self.leg):
            wr.t_of = _height_lookup(wr)
        self._sculpt_chest()

    def _sculpt_chest(self):
        """Replaces the scanned chest by smooth forms at the height drawn in the sheets, so that the
        breastplate and the skin next to it share one clean surface."""
        W = self.torso
        y = np.interp(W.ts, np.linspace(0, 1, len(W.axis)), W.axis[:, 1])
        lo, hi = 1.165, 1.338
        i0, i1 = np.searchsorted(y, lo), np.searchsorted(y, hi)
        fine = np.radians(np.linspace(-120, 120, 241))
        front = smoothstep(np.radians(100), np.radians(78), np.abs(W.ths))
        r = W.r.copy()
        for i in range(i0, i1 + 1):
            k = (y[i] - y[i0]) / (y[i1] - y[i0])
            base = lerp(W.radius(W.ts[i0], fine), W.radius(W.ts[i1], fine), k)
            x, z = base * np.sin(fine), base * np.cos(fine)
            dy = y[i] - 1.236
            rho = ((np.abs(x) - 0.063) / 0.064) ** 2 + (dy / (0.090 if dy > 0 else 0.050)) ** 2
            bump = 0.044 * np.clip(1 - rho, 0, 1) ** 0.75
            q = np.column_stack([x + 0.22 * np.sign(x) * bump, z + bump])
            th = np.arctan2(q[:, 0], q[:, 1])
            r[i] = lerp(W.r[i], np.interp(W.ths, th, np.hypot(q[:, 0], q[:, 1])), front)
        before = W.r
        W.r = r
        from .geo import _blur
        W.r = lerp(before, _blur(r, 0.8, 0.8), front[None] * smoothstep(1.13, 1.165, y)[:, None] * smoothstep(1.37, 1.338, y)[:, None])
        # The same change for the vertices.
        v = self.v
        arm = self.bone_weight("upperarm_l", "upperarm_r", "lowerarm_l", "lowerarm_r")
        o = np.column_stack([np.interp(v[:, 1], W.axis[:, 1], W.axis[:, k]) for k in (0, 2)])
        th = np.arctan2(v[:, 0] - o[:, 0], v[:, 2] - o[:, 1])
        m = smoothstep(np.radians(92), np.radians(76), np.abs(th)) * smoothstep(1.13, 1.16, v[:, 1]) * smoothstep(1.375, 1.345, v[:, 1])
        m = m * smoothstep(0.30, 0.10, arm) * (np.abs(v[:, 0]) < 0.16)
        goal = W(W.t_of(v[:, 1]), th)
        self.v = lerp(v, goal, m[:, None])

    def sparse(self, w):
        return {b.name: w[:, j] for j, b in enumerate(self.rig.bones[: self.rig.base_count]) if w[:, j].max() > 1e-4}

    def nearest_weights(self, pts, bones=None, k=6):
        """Body weights carried over to arbitrary points (inverse distance over the k nearest)."""
        from scipy.spatial import cKDTree
        if not hasattr(self, "_kd"):
            self._kd = cKDTree(self.v)
        d, i = self._kd.query(pts, k=k)
        a = 1 / (d + 1e-4)
        a /= a.sum(1, keepdims=True)
        w = np.einsum("nk,nkb->nb", a, self.w[i])
        if bones:
            keep = np.zeros(w.shape[1], bool)
            keep[[self.rig.index[b] for b in bones]] = True
            w = w * keep + 1e-9 * keep
        w /= w.sum(1, keepdims=True)
        return self.sparse(w)


def _height_lookup(wr):
    ts = np.linspace(0, 1, len(wr.axis))
    ys = wr.axis[:, 1]
    lo = (ys[1] - ys[0]) / (ts[1] - ts[0])
    hi = (ys[-1] - ys[-2]) / (ts[-1] - ts[-2])

    def f(y):
        y = np.asarray(y, float)
        t = np.interp(y, ys, ts)
        t = np.where(y < ys[0], (y - ys[0]) / lo, t)
        return np.where(y > ys[-1], 1 + (y - ys[-1]) / hi, t)

    return f
