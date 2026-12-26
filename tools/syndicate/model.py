"""Collects the parts of a figure, bakes its atlases and writes the GLB.

Extends the model of the metal kit with a second atlas for cloth, smooth skinning and hand made meshes
(face, hair) that bring their own normals and textures."""

import os

import numpy as np

import fabric
from figure import swap_side
from kits import bgeo, bglb, brig, geo, model, paint

unit = bgeo.unit
FABRIC_OUTLINE = 1.0
model.FAMILIES.update({name: ("cloth", FABRIC_OUTLINE) for name in fabric.FABRICS})
model.FAMILIES["leather"] = ("cloth", 0.8)
model.FAMILIES["steel"] = ("metal", 0.9)
# The painter of the metal kit sends everything that is not a metal here.
paint.paint_stone = fabric.paint
del paint.METALS["leather"]
# Copper of old machinery rather than jewellery.
paint.METALS["copper"] = ((0.68, 0.42, 0.29), (0.30, 0.17, 0.12), 0.40, 1.0)
# The channel between the rim and the panel of a plate.
model.FAMILIES["groove"] = ("metal", 0.9)
paint.METALS["groove"] = paint.METALS["black"]


class Model(model.Model):
    KINDS = ("metal", "cloth")

    def __init__(self, name, figure, sizes=None, look=None):
        super().__init__(name, None, {"metal": 1024, "cloth": 1024, **(sizes or {})}, look)
        self.figure = figure
        self.raw = []           # parts of the body kit
        self.extra_textures, self.extra_materials = {}, {}

    def add(self, part, bones=None, frame=None, mirror=False, soft=None):
        """`soft` gives smooth weights: {bone: array} or a function of the vertices."""
        part = super().add(part, bones, frame, False)
        if soft is not None:
            part.soft = soft(part.v) if callable(soft) else soft
        if mirror:
            other = part.mirrored()
            other.node = self.node
            other.bones = {swap_side(b): w for b, w in part.bones.items()}
            if hasattr(part, "soft"):
                other.soft = {swap_side(b): w for b, w in part.soft.items()}
            self.parts.append(other)
        return part

    def finish(self):
        super().finish()
        # Halves of one garment meet in the plane of symmetry without a crease.
        for part in self.parts:
            if part.smooth < 70:
                continue
            for k in part.live:
                seam = np.abs(part.v[list(part.faces[k]), 0]) < 1e-5
                n = part.normals[k]
                seam &= np.abs(n[:, 0]) < 0.8
                if seam.any():
                    n[seam, 0] = 0
                    part.normals[k] = unit(n)

    def textures(self, draft, cache):
        out = {}
        for kind in self.KINDS:
            if self.pack(kind):
                size = self.sizes[kind]
                data = self.raster(kind, size if draft else size * 2)
                texel = np.median(data["texel"][data["region"] >= 0]) * (1 if draft else 2)
                model.log(self.name, kind, f"atlas {(data['region'] >= 0).mean() * 100:.0f}% used, {texel * 1000:.2f} mm per texel")
                ao = self.occlusion(kind, size, 10 if draft else 48, cache)
                out[kind] = paint.synthesize(data, ao, size, self.look)
        return out

    # --- skinning -------------------------------------------------------------------------------

    def _unpose(self, v, n, weights):
        """Design pose to bind pose. Returns vertices, normals, joints, weights and the inverse
        linear parts (for morph targets)."""
        rig, posed = self.figure.rig, self.figure.posed
        if not hasattr(self, "_delta"):
            bind = np.stack([rig.bind_matrix(b.name) for b in rig.bones])
            self._delta = np.stack([posed[b.name] for b in rig.bones]) @ np.linalg.inv(bind)
        w = np.zeros((len(v), len(rig.bones)))
        for b, x in weights.items():
            w[:, rig.index[b]] += x
        order = np.argsort(-w, axis=1)[:, :4]
        ww = np.take_along_axis(w, order, 1)
        ww[ww < 0.01 * ww[:, :1]] = 0
        ww /= ww.sum(1, keepdims=True)
        order = np.where(ww == 0, 0, order)
        m = np.einsum("vk,vkij->vij", ww, self._delta[order])
        inv = np.linalg.inv(m)
        vb = np.einsum("vij,vj->vi", inv[:, :3, :3], v) + inv[:, :3, 3]
        nb = unit(np.einsum("vji,vj->vi", m[:, :3, :3], n))
        return vb, nb, order, ww, inv[:, :3, :3]

    def _chunks(self):
        """{material: [vertex buffers]} from every part."""
        out = {}
        for part in self.parts:
            n = len(part.v)
            soft = getattr(part, "soft", None) or {b: np.full(n, w) for b, w in part.bones.items()}
            assert soft, f"part without weights in {part.region[0]}"
            groups = {}
            for k in part.live:
                family = part.region[k].split(":")[0]
                kind, outline = model.FAMILIES[family]
                name = {"crystal": "crystal_ember", "emissive": "emissive_ember"}.get(kind, f"{kind}_{self.name}")
                g = groups.setdefault(name, ([], [], [], [], []))
                f = part.faces[k]
                uv = part.atlas[k] if part.atlas[k] is not None else np.zeros((len(f), 2))
                base = len(g[0])
                g[0].extend(f)
                g[1].extend(part.normals[k])
                g[2].extend((u, 1 - t) for u, t in uv)
                g[3].extend([outline * getattr(part, "outline", 1.0)] * len(f))
                g[4].extend((base + a, base + b, base + c) for a, b, c in part.tris[k])
            for name, (src, nrm, uv, outline, tri) in groups.items():
                src, nrm, uv, outline = np.array(src), unit(np.array(nrm)), np.array(uv, float), np.array(outline)
                key = np.column_stack([src, np.rint(nrm * 400), np.rint(uv * 20000)]).astype(np.int64)
                _, first, back = np.unique(key, axis=0, return_index=True, return_inverse=True)
                src = src[first]
                v, nb, j, w, _ = self._unpose(part.v[src], nrm[first], {b: x[src] for b, x in soft.items()})
                rgba = np.column_stack([np.ones((len(src), 3)), np.clip(outline[first], 0, 1)])
                out.setdefault(name, []).append({"v": v, "n": nb, "uv": uv[first], "rgba": rgba, "joints": j, "weights": w,
                                                 "tri": back.reshape(-1)[np.array(tri)], "morphs": {}})
        for part in self.raw:
            c = bgeo.finalize(part)
            v, nb, j, w, inv = self._unpose(c["v"], c["n"], c["w"])
            morphs = {k: np.einsum("vij,vj->vi", inv, d) for k, d in c["morphs"].items()}
            out.setdefault(part.mat, []).append({"v": v, "n": nb, "uv": c["uv"], "rgba": np.column_stack([c["rgb"], c["outline"]]),
                                                 "joints": j, "weights": w, "tri": c["tri"], "morphs": morphs})
        return out

    def _materials(self, writer, maps):
        table = {
            "emissive_ember": ({"pbrMetallicRoughness": {"baseColorFactor": [0.07, 0.02, 0.02, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.5},
                                "emissiveFactor": [1.0, 0.06, 0.04],
                                "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 2.6}}}),
            "crystal_ember": ({"pbrMetallicRoughness": {"baseColorFactor": [1.0, 0.24, 0.16, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.12},
                               "emissiveFactor": [1.0, 0.08, 0.04],
                               "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 1.4}}}),
        }
        for kind, images in maps.items():
            t = {}
            for key, image in images.items():
                data, mime = paint.encode(image, key)
                t[key] = {"index": writer.texture(data, f"{self.name}_{kind}_{key}")}
                writer.g["images"][-1]["mimeType"] = mime
            table[f"{kind}_{self.name}"] = {
                "pbrMetallicRoughness": {"baseColorTexture": t["base"], "metallicRoughnessTexture": t["orm"], "metallicFactor": 1.0, "roughnessFactor": 1.0},
                "normalTexture": t["normal"], "occlusionTexture": t["orm"]}
        images = {k: {"index": writer.texture(data, k)} for k, data in self.extra_textures.items()}
        for name, m in self.extra_materials.items():
            pbr = {k: images[v] if isinstance(v, str) else v for k, v in m.items()}
            table[name] = {"pbrMetallicRoughness": pbr}
        return table

    def export(self, path, draft, cache, morph_names=()):
        self.finish()
        maps = self.textures(draft, cache)
        writer = bglb.GlbWriter("silver-lm tools/syndicate")
        table = self._materials(writer, maps)
        rig = self.figure.rig
        prims, report = ([], []), []
        for name, chunks in sorted(self._chunks().items()):
            off = np.cumsum([0] + [len(c["v"]) for c in chunks])
            part = {k: np.concatenate([c[k] for c in chunks]) for k in ("v", "n", "uv", "rgba", "joints", "weights")}
            part["tri"] = np.concatenate([c["tri"] + o for c, o in zip(chunks, off)])
            names = {m for c in chunks for m in c["morphs"]}
            part["morphs"] = {}
            for m in names:
                d = np.concatenate([c["morphs"].get(m, np.zeros_like(c["v"])) for c in chunks])
                part["morphs"][m] = (d, np.zeros_like(d))
            material = {"name": name, **table[name]}
            prims[bool(names)].append(writer.primitive(part, writer.material(material), morph_names if names else ()))
            report.append((name, len(part["v"]), len(part["tri"])))
        writer.g["extensionsUsed"] = ["KHR_materials_emissive_strength"]
        self._write_nodes(writer, rig, prims, morph_names)
        os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
        size = writer.save(path + ".tmp")
        os.replace(path + ".tmp", path)
        for row in report:
            model.log("  %-18s %6d vertices %6d triangles" % row)
        model.log(self.name, sum(r[2] for r in report), "triangles,", len(rig.bones), f"joints, {size / 1e6:.2f} MB")

    def _write_nodes(self, w, rig, prims, morph_names):
        w.g["meshes"].append({"name": self.name, "primitives": prims[0]})
        if prims[1]:
            w.g["meshes"].append({"name": f"{self.name}_face", "primitives": prims[1], "weights": [0.0] * len(morph_names),
                                  "extras": {"targetNames": list(morph_names)}})
        for b in rig.bones:
            p = rig.pos(b.parent) if b.parent else np.zeros(3)
            r = rig.bind_rot[b.parent] if b.parent else np.eye(3)
            w.node({"name": b.name, "translation": (r.T @ (b.bind_pos - p)).tolist(), "rotation": brig.mat_to_quat(b.local_rot).tolist()})
        for b in rig.bones:
            if b.parent:
                w.g["nodes"][rig.index[b.parent]].setdefault("children", []).append(rig.index[b.name])
        bind = np.stack([rig.bind_matrix(b.name) for b in rig.bones])
        inverse = np.linalg.inv(bind).transpose(0, 2, 1).astype("<f4").reshape(-1, 16)
        w.g["skins"] = [{"name": self.name, "skeleton": 0, "joints": list(range(len(rig.bones))),
                         "inverseBindMatrices": w.accessor(inverse, 5126, "MAT4")}]
        meshes = [w.node({"name": m["name"], "mesh": i, "skin": 0}) for i, m in enumerate(w.g["meshes"])]
        w.g["scenes"][0]["nodes"] = [w.node({"name": "Armature", "children": [0, *meshes]})]


def mesh_part(v, tri, region, chart, uv, smooth=85.0, pat=None):
    """Part of the metal kit from a free triangle mesh. `uv` and `pat` are (triangles, 3, 2) arrays in
    metres; `chart` numbers the piece of the pattern every triangle is cut from."""
    part = geo.Part(smooth=smooth)
    part.v = np.asarray(v, float)
    offsets = [part.chart() for _ in range(int(np.max(chart)) + 1)]
    for k, t in enumerate(tri):
        part.face(t, region if isinstance(region, str) else region[k], uv[k] + [offsets[chart[k]], 0], None if pat is None else pat[k])
    return part
