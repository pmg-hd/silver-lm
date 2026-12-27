"""Tools on skin-shaped meshes: anchors, decimation, cuts along a field, patterns."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from figure import vertex_normals
from kits import bgeo

unit = bgeo.unit


class Anchors:
    """Points tied to the triangles of a mesh, so that they follow every variant of it."""

    def __init__(self, points, v, tri, keep=None):
        ids = np.arange(len(tri)) if keep is None else np.flatnonzero(keep)
        tree = BVHTree.FromPolygons(v.tolist(), tri[ids].tolist())
        hits = [tree.find_nearest(Vector(p)) for p in np.asarray(points, float)]
        self.t = tri[ids[np.array([h[2] for h in hits])]]
        q = np.array([h[0][:] for h in hits])
        a, b, c = (v[self.t[:, k]] for k in range(3))
        e0, e1, e2 = b - a, c - a, q - a
        d00, d01, d11 = (e0 * e0).sum(1), (e0 * e1).sum(1), (e1 * e1).sum(1)
        d20, d21 = (e2 * e0).sum(1), (e2 * e1).sum(1)
        den = np.maximum(d00 * d11 - d01 * d01, 1e-18)
        y, z = (d11 * d20 - d01 * d21) / den, (d00 * d21 - d01 * d20) / den
        self.b = np.clip(np.column_stack([1 - y - z, y, z]), 0, 1)
        self.b /= self.b.sum(1, keepdims=True)
        n = self.mix(vertex_normals(v, tri))
        self.off = ((np.asarray(points, float) - self.mix(v)) * unit(n)).sum(1)

    def mix(self, values):
        return np.einsum("nk,nk...->n...", self.b, values[self.t])

    def __call__(self, v, tri):
        """The points on another variant `v` of the same mesh."""
        return self.mix(v) + unit(self.mix(vertex_normals(v, tri))) * self.off[:, None]


def decimate(v, tri, ratio, weight=None):
    """Quadric edge collapse, symmetric in x. Vertices with a small `weight` keep more detail."""
    import bpy
    me = bpy.data.meshes.new("decimate")
    me.from_pydata(np.asarray(v).tolist(), [], np.asarray(tri).tolist())
    ob = bpy.data.objects.new("decimate", me)
    bpy.context.scene.collection.objects.link(ob)
    md = ob.modifiers.new("decimate", "DECIMATE")
    md.ratio, md.use_symmetry, md.symmetry_axis, md.use_collapse_triangulate = ratio, True, "X", True
    if weight is not None:
        g = ob.vertex_groups.new(name="w")
        q = np.clip(np.rint(np.asarray(weight) * 20), 0, 20).astype(int)
        for k in range(1, 21):
            ids = np.flatnonzero(q == k)
            if len(ids):
                g.add(ids.tolist(), k / 20, "REPLACE")
        md.vertex_group, md.vertex_group_factor = "w", 100.0
    q = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    out = np.empty(len(q.vertices) * 3)
    q.vertices.foreach_get("co", out)
    t = np.array([p.vertices[:] for p in q.polygons])
    bpy.data.objects.remove(ob)
    bpy.data.meshes.remove(me)
    return out.reshape(-1, 3), t


class Cutter:
    """A triangle mesh with a label per triangle that can be cut exactly along scalar fields.
    `data` holds any per vertex columns; new vertices interpolate them."""

    def __init__(self, v, tri, data=None):
        self.v, self.tri = np.asarray(v, float).copy(), np.asarray(tri, int).copy()
        self.data = np.zeros((len(self.v), 0)) if data is None else np.asarray(data, float).copy()
        self.label = np.zeros(len(self.tri), int)

    def cut(self, field, label, new, snap=.18):
        """Triangles with `label` where field(v, data) > 0 get the label `new`."""
        s = np.asarray(field(self.v, self.data), float)
        mine = np.flatnonzero(self.label == label)
        # Vertices close to the line are moved onto it, which avoids slivers.
        t = self.tri[mine]
        e = np.unique(np.sort(np.vstack([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
        e = e[(s[e[:, 0]] > 0) != (s[e[:, 1]] > 0)]
        best = {}
        for a, b in e.tolist():
            x = s[a] / (s[a] - s[b])
            for i, j, y in ((a, b, x), (b, a, 1 - x)):
                if y < snap and y < best.get(i, (snap,))[0]:
                    best[i] = (y, j)
        for i, (y, j) in best.items():
            if j in best:
                continue
            self.v[i] += (self.v[j] - self.v[i]) * y
            self.data[i] += (self.data[j] - self.data[i]) * y
            s[i] = 0.0
        self.on = [i for i in best if best[i][1] not in best]
        sign = np.where(np.abs(s) < 1e-12, 0, np.sign(s)).astype(int)
        cache, vs, ds, tris, labels = {}, [], [], [], []

        def mid(a, b):
            k = (a, b) if a < b else (b, a)
            if k not in cache:
                x = s[k[0]] / (s[k[0]] - s[k[1]])
                cache[k] = len(self.v) + len(vs)
                vs.append(self.v[k[0]] + (self.v[k[1]] - self.v[k[0]]) * x)
                ds.append(self.data[k[0]] + (self.data[k[1]] - self.data[k[0]]) * x)
            return cache[k]

        gone = np.zeros(len(self.tri), bool)
        for ti in mine:
            t = self.tri[ti].tolist()
            g = [sign[i] for i in t]
            if max(g) <= 0:
                continue
            if min(g) >= 0:
                self.label[ti] = new
                continue
            gone[ti] = True
            poly = {1: [], -1: []}
            for k in range(3):
                a, b = t[k], t[(k + 1) % 3]
                if sign[a] >= 0:
                    poly[1].append(a)
                if sign[a] <= 0:
                    poly[-1].append(a)
                if sign[a] * sign[b] < 0:
                    m = mid(a, b)
                    poly[1].append(m), poly[-1].append(m)
            for side, p in poly.items():
                for k in range(1, len(p) - 1):
                    tris.append([p[0], p[k], p[k + 1]]), labels.append(new if side > 0 else label)
        if vs:
            self.v, self.data = np.vstack([self.v, vs]), np.vstack([self.data, ds])
        self.tri = np.vstack([self.tri[~gone], np.array(tris, int).reshape(-1, 3)])
        self.label = np.r_[self.label[~gone], np.array(labels, int)]

    def part(self, *labels):
        """Triangles with these labels: vertex indices, triangles over them."""
        t = self.tri[np.isin(self.label, labels)]
        used, inv = np.unique(t, return_inverse=True)
        return used, inv.reshape(-1, 3)


def around(p, origin, direction, front, radius):
    """Unrolled pattern coordinates (metres) of triangles (n, 3, 3) around an axis; the seam lies
    opposite to `front`. `direction` points down the pattern."""
    d = unit(np.asarray(direction, float))
    f = unit(np.asarray(front, float) - (np.asarray(front, float) @ d) * d)
    s = np.cross(f, d)
    q = p - np.asarray(origin, float)
    a = np.arctan2(q @ s, q @ f)
    mean = np.arctan2(np.sin(a).mean(1), np.cos(a).mean(1))[:, None]
    a = mean + (a - mean + np.pi) % (2 * np.pi) - np.pi
    return np.stack([a * radius, -(q @ d)], -1)


def flat(p, right, up):
    """Pattern coordinates of a planar projection."""
    return np.stack([p @ unit(np.asarray(right, float)), p @ unit(np.asarray(up, float))], -1)


def sew(tri, chart, uv):
    """Duplicates vertices along the seams of a pattern. `chart` per triangle, `uv` per corner
    (n, 3, 2). Returns (source vertex, triangles, uv, chart per vertex)."""
    key = np.column_stack([tri.reshape(-1), np.repeat(chart, 3), np.rint(uv.reshape(-1, 2) * 1e4)]).astype(np.int64)
    _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return tri.reshape(-1)[first], back.reshape(-1, 3), uv.reshape(-1, 2)[first], np.repeat(chart, 3)[first]


def loops(tri):
    """Ordered open edges of a mesh, each a list of vertex indices with the surface on their left."""
    e = {(a, b) for t in tri.tolist() for a, b in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))}
    nxt = {a: b for a, b in e if (b, a) not in e}
    out = []
    while nxt:
        a = next(iter(nxt))
        loop, b = [a], nxt.pop(a)
        while b in nxt:
            loop.append(b)
            b = nxt.pop(b)
        out.append(loop)
    return out
