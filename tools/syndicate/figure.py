"""One member of the Syndicate: skeleton, fitted body, support surfaces and coat chains.

Everything is modelled in the design pose of the kit (arms hanging at 22 degrees from the body) in
glTF space: metres, +Y up, facing +Z, left side at +X."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from kits import bgeo, body, brig, geo

unit, smoothstep = bgeo.unit, bgeo.smoothstep

STRANDS, LINKS = 8, 4


class Figure:
    def __init__(self, library, makehuman, joints, targets, hand_scale=1.0, girth=None):
        brig.JOINTS, brig.HAND_SCALE, body.TARGETS = joints, hand_scale, targets
        self.rig = brig.Rig(library)
        self.posed = self.rig.pose(brig.design_pose_deltas())
        human = body.HumanBase(makehuman)
        self.v, self.w = body.fit_body(human, self.rig, self.posed, girth or {})
        self.faces = human.faces
        self.coat = []

    def p(self, bone):
        return self.posed[bone][:3, 3].copy()

    def weight_of(self, *names):
        """Summed body weight of the bones whose name starts with one of `names`."""
        pick = [j for j, b in enumerate(self.rig.bones[:self.rig.base_count]) if b.name.startswith(names)]
        return self.w[:, pick].sum(1)

    def limb(self, bone, child):
        """Frame of a left limb segment: origin at the joint, -Y towards the child, +Z front, +X
        outwards. Returns the matrix and the length."""
        a, b = self.p(bone), self.p(child)
        y = unit(a - b)
        front = self.posed[bone][:3, :3] @ self.rig.bind_rot[bone].T @ np.array([0.0, 0.0, 1.0])
        z = unit(front - y * (front @ y))
        m = np.eye(4)
        m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = np.cross(y, z), y, z, a
        return m, float(np.linalg.norm(a - b))

    def relaxed(self, offset, rounds):
        """The body turned into a garment: smoothed until the anatomy is gone, then inflated."""
        from scipy.sparse import coo_matrix, diags
        f = self.faces
        e = np.vstack([f[:, [k, (k + 1) % 4]] for k in range(4)])
        e = np.unique(np.sort(e, 1), axis=0)
        n = len(self.v)
        a = coo_matrix((np.ones(2 * len(e)), (np.r_[e[:, 0], e[:, 1]], np.r_[e[:, 1], e[:, 0]])), (n, n)).tocsr()
        m = diags(1 / np.maximum(np.asarray(a.sum(1)).reshape(-1), 1)) @ a
        v = self.v.copy()
        for _ in range(rounds):
            v = v + 0.55 * (m @ v - v)
        return v + self.normals(v) * (np.asarray(offset)[:, None] if np.ndim(offset) else offset)

    def normals(self, v):
        f = self.faces
        c = np.cross(v[f[:, 2]] - v[f[:, 0]], v[f[:, 3]] - v[f[:, 1]])
        out = np.zeros_like(v)
        for k in range(4):
            np.add.at(out, f[:, k], c)
        return unit(out)

    def surface(self, v, mask, axis, rmax=0.35, blur=1.2, nt=70, nth=72):
        """Height field around `axis` over the part of a mesh selected by `mask`, as a function of the
        angle (0 = front, towards +X) and -y, which is what the plates of the metal kit expect."""
        tree = BVHTree.FromPolygons(v.tolist(), self.faces[mask[self.faces].all(1)].tolist())

        def cast(o, d, far):
            hit = tree.ray_cast(Vector(o), Vector(d), far)
            return hit[3] if hit[0] is not None else np.nan

        w = bgeo.Wrap(axis, (0, 0, 1), cast, nt=nt, nth=nth, blur=(blur, blur), rmax=rmax)
        ts, ys = np.linspace(0, 1, len(w.axis)), w.axis[:, 1]

        def at(u, down, off=0.0):
            return w(np.interp(-np.asarray(down, float), ys, ts), u, off)

        return at

    def drape(self, v, lift=0.0):
        """The shoulders of a garment mesh `v` seen from above: a function (x, z) -> points."""
        body = self.weight_of("neck", "Head") < 0.6
        tree = BVHTree.FromPolygons(v.tolist(), self.faces[body[self.faces].all(1)].tolist())

        def at(x, z):
            x, z = np.broadcast_arrays(np.asarray(x, float), np.asarray(z, float))
            y = [tree.ray_cast(Vector((a, 2.5, b)), Vector((0, -1, 0)))[0][1] for a, b in zip(x.reshape(-1), z.reshape(-1))]
            return np.stack([x, np.reshape(y, x.shape) + lift, z], -1)

        return at

    def nearest_weights(self, points, bones=None, k=6):
        """Body weights carried over to arbitrary points."""
        from scipy.spatial import cKDTree
        if not hasattr(self, "_tree"):
            self._tree = cKDTree(self.v)
        d, i = self._tree.query(points, k=k)
        a = 1 / (d + 2e-3)
        a /= a.sum(1, keepdims=True)
        w = np.einsum("nk,nkb->nb", a, self.w[i])
        names = [b.name for b in self.rig.bones[:self.rig.base_count]]
        if bones:
            keep = np.array([n in bones for n in names])
            w = w * keep + 1e-9 * keep
        w /= w.sum(1, keepdims=True)
        return {n: w[:, j] for j, n in enumerate(names) if w[:, j].max() > 1e-4}

    # --- coat tails -----------------------------------------------------------------------------

    def add_coat_chains(self, surface, angles, top, hem):
        """`angles`: azimuths of the left strands in degrees, from the front edge to the back. Strands
        are numbered around the back from the right front edge to the left one, so that the simulation
        links neighbours and leaves the front open."""
        self.coat_angles = np.asarray(angles, float)
        half = [(a, s) for s, order in ((-1, 1), (1, -1)) for a in list(angles)[::order]]
        for n, (a, s) in enumerate(half):
            y = np.linspace(top, hem, LINKS + 1)
            pts = [surface(np.radians(s * a), -q, -0.004) for q in y]
            self.coat.append(self.rig.add_chain(f"spring_coat_{n}", "pelvis", pts))
        for b in self.rig.bones[self.rig.base_count:]:
            self.posed[b.name] = self.rig.bind_matrix(b.name)

    def coat_weights(self, azimuth, s):
        """Weights of the left half of the coat: `azimuth` in degrees, `s` = 0 at the belt, 1 at the
        hem. The seam at the back follows both halves equally."""
        azimuth, s = np.broadcast_arrays(np.asarray(azimuth, float), np.asarray(s, float))
        a = self.coat_angles
        n = len(a)
        # Strand coordinate: 0 = front edge ... n - 1 = back, continuing on the other half.
        x = np.interp(azimuth, np.r_[a, 360 - a[-1]], np.arange(n + 1))
        across = [(STRANDS - 1 - int(k), np.clip(1 - np.abs(x - k), 0, 1)) for k in range(n + 1)]
        y = np.clip(np.clip(s, 0, 1) * LINKS - 0.5, 0, LINKS - 1)
        hold = 1 - smoothstep(0.0, 0.16, s)
        out = {"pelvis": hold}
        for strand, wa in across:
            for k in range(LINKS):
                wl = np.clip(1 - np.abs(y - k), 0, 1)
                wl = wl * wl * (3 - 2 * wl)
                x_ = (1 - hold) * wa * wl
                if x_.max() > 0:
                    out[self.coat[strand][k]] = x_
        return out


def swap_side(name):
    """Bone of the other half of the body."""
    if name.startswith("spring_coat_"):
        head, strand, link = name.rsplit("_", 2)
        return f"{head}_{STRANDS - 1 - int(strand)}_{link}"
    return bgeo.swap_side(name)


def half_bell(rows):
    """Bell of a coat below the belt. Rows: (y, cz, rx, front, back, exponent)."""
    return geo.Form([(-y, 0.0, cz, rx, f, b, n) for y, cz, rx, f, b, n in rows])
