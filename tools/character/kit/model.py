"""Collects parts, packs their texture rectangles, unposes them and writes the GLB."""

import numpy as np

from .geo import finalize, unit
from .glb import GlbWriter
from .rig import mat_to_quat


class Rect:
    """A patch of the texture atlas measured in metres; `paint(canvas)` is called when baking."""

    def __init__(self, name, w, h, paint=None, res=1.0):
        self.name, self.w, self.h, self.paint, self.res = name, w, h, paint, res
        self.box = None  # x, y, w, h in pixels, padding excluded


class Atlas:
    def __init__(self, size=2048, pad=4):
        self.size, self.pad, self.rects = size, pad, []
        self.ppm = None

    def rect(self, name, w, h, paint=None, res=1.0):
        r = Rect(name, w, h, paint, res)
        self.rects.append(r)
        return r

    def pack(self):
        """Shelf packing at the highest texel density that fits."""
        lo, hi = 200.0, 60000.0
        for _ in range(40):
            mid = np.sqrt(lo * hi)
            if self._try(mid):
                lo = mid
            else:
                hi = mid
        assert self._try(lo)
        self.ppm = lo

    def _try(self, ppm):
        items = sorted(self.rects, key=lambda r: -r.h * r.res)
        x = y = shelf = 0
        out = []
        for r in items:
            w = max(8, int(round(r.w * r.res * ppm))) + 2 * self.pad
            h = max(8, int(round(r.h * r.res * ppm))) + 2 * self.pad
            if w > self.size:
                return False
            if x + w > self.size:
                y += shelf
                x = shelf = 0
            shelf = max(shelf, h)
            if y + shelf > self.size:
                return False
            out.append((r, x, y, w, h))
            x += w
        for r, x, y, w, h in out:
            r.box = (x + self.pad, y + self.pad, w - 2 * self.pad, h - 2 * self.pad)
        return True

    def map(self, rect, uv):
        """Local uv (v up) to atlas uv (v down)."""
        x, y, w, h = rect.box
        u = np.clip(uv[:, 0], 0, 1) * (w - 1) + x + 0.5
        v = (1 - np.clip(uv[:, 1], 0, 1)) * (h - 1) + y + 0.5
        return np.column_stack([u, v]) / self.size


class Model:
    def __init__(self, rig, posed):
        self.rig, self.posed = rig, posed
        self.parts = []
        self.materials = {}

    def add(self, *parts):
        for p in parts:
            assert p.w, f"unweighted part ({p.mat})"
            self.parts.append(p)

    def add_mirrored(self, *parts):
        self.add(*parts)
        self.add(*[p.mirrored() for p in parts])

    def stats(self):
        s = {}
        for p in self.parts:
            s[p.mat] = s.get(p.mat, 0) + len(p.tri)
        return s, sum(s.values())

    def export(self, path, materials, textures, morph_names, name="Silver"):
        """`materials`: ordered {name: glTF material dict with texture names in place of indices}."""
        rig = self.rig
        w = GlbWriter()
        tex = {k: w.texture(data, k) for k, data in textures.items()}
        nb = len(rig.bones)
        bind = np.stack([rig.bind_matrix(b.name) for b in rig.bones])
        posed = np.stack([self.posed[b.name] for b in rig.bones])
        delta = posed @ np.linalg.inv(bind)

        prims, report = ([], []), []
        for mname, mat in materials.items():
            parts = [p for p in self.parts if p.mat == mname]
            if not parts:
                continue
            chunks = [finalize(p) for p in parts]
            v = np.vstack([c["v"] for c in chunks])
            n = np.vstack([c["n"] for c in chunks])
            wd = np.zeros((len(v), nb))
            off, tris = 0, []
            for c in chunks:
                m = len(c["v"])
                for b, x in c["w"].items():
                    wd[off:off + m, rig.index[b]] += x
                tris.append(c["tri"] + off)
                off += m
            # Keep the four strongest influences.
            order = np.argsort(-wd, axis=1)[:, :4]
            ww = np.take_along_axis(wd, order, 1)
            ww[ww < 0.004] = 0
            ww /= ww.sum(1, keepdims=True)
            order[ww == 0] = 0
            m = np.einsum("vk,vkij->vij", ww, delta[order])
            inv = np.linalg.inv(m)
            vb = np.einsum("vij,vj->vi", inv, np.column_stack([v, np.ones(len(v))]))[:, :3]
            nbind = unit(np.einsum("vji,vj->vi", m[:, :3, :3], n))
            morphs = {}
            names = {k for c in chunks for k in c["morphs"]}
            for k in names:
                d = np.vstack([c["morphs"].get(k, np.zeros((len(c["v"]), 3))) for c in chunks])
                morphs[k] = (np.einsum("vij,vj->vi", inv[:, :3, :3], d), np.zeros_like(d))
            part = {
                "v": vb, "n": nbind, "uv": np.vstack([c["uv"] for c in chunks]),
                "rgba": np.column_stack([np.vstack([c["rgb"] for c in chunks]), np.concatenate([c["outline"] for c in chunks])]),
                "tri": np.vstack(tris), "joints": order, "weights": ww, "morphs": morphs,
            }
            md = _bind_textures(mat, tex)
            md["name"] = mname
            # Only the face carries morph targets, in a mesh of its own.
            face = bool(morphs)
            prims[face].append(w.primitive(part, w.material(md), morph_names if face else ()))
            report.append((mname, len(v), len(part["tri"])))
        w.g["meshes"].append({"name": name, "primitives": prims[0]})
        if prims[1]:
            w.g["meshes"].append({"name": f"{name}_Face", "primitives": prims[1], "weights": [0.0] * len(morph_names),
                                  "extras": {"targetNames": list(morph_names)}})

        first = len(w.g["nodes"])
        for b in rig.bones:
            p = rig.pos(b.parent) if b.parent else np.zeros(3)
            r = rig.bind_rot[b.parent] if b.parent else np.eye(3)
            w.node({"name": b.name, "translation": (r.T @ (b.bind_pos - p)).tolist(),
                    "rotation": mat_to_quat(b.local_rot).tolist()})
        for b in rig.bones:
            if b.parent:
                w.g["nodes"][first + rig.index[b.parent]].setdefault("children", []).append(first + rig.index[b.name])
        ibm = np.linalg.inv(bind).transpose(0, 2, 1).astype("<f4")
        w.g["skins"] = [{"name": name, "skeleton": first, "joints": [first + i for i in range(nb)],
                         "inverseBindMatrices": w.accessor(ibm.reshape(nb, 16), 5126, "MAT4")}]
        meshes = [w.node({"name": m["name"], "mesh": i, "skin": 0}) for i, m in enumerate(w.g["meshes"])]
        arm = w.node({"name": "Armature", "children": [first, *meshes]})
        w.g["scenes"][0]["nodes"] = [arm]
        size = w.save(path)
        return report, size


def _bind_textures(mat, tex):
    def walk(x):
        if isinstance(x, dict):
            return {k: ({"index": tex[v]} if k.endswith("Texture") and isinstance(v, str) else walk(v)) for k, v in x.items()}
        return x
    return walk(mat)
