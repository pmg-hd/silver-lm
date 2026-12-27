"""Puts the built modules together and writes the kit.

One file per piece and per texture next to people.gltf: no file is large, and changing a hairstyle does not store all the
others in the history of the repository again."""

import json
import os

import numpy as np

import atlas
from figure import BODY_SHAPES, FACE_SHAPES
from kits import bglb, brig
from piece import SHAPES

STILL = 4e-5        # metres: smaller displacements are left out
GRID = 2.0 ** 15    # displacements are rounded to 0.03 mm, which compresses to half the size


class Writer(bglb.GlbWriter):
    def __init__(self, generator):
        super().__init__(generator)
        self.files = {}         # name: contents
        self.buffers = []       # names of those with vertices
        self.file = "skeleton.bin"

    def view(self, data, target=None):
        if self.file not in self.files:
            self.files[self.file] = bytearray()
            self.buffers.append(self.file)
        out = self.files[self.file]
        out += bytes(-len(out) % 4)
        v = {"buffer": self.buffers.index(self.file), "byteOffset": len(out), "byteLength": len(data)}
        if target:
            v["target"] = target
        out += data
        self.g["bufferViews"].append(v)
        return len(self.g["bufferViews"]) - 1

    def picture(self, data, name, mime):
        uri = f"textures/{name}.{'png' if mime.endswith('png') else 'jpg'}"
        self.files[uri] = data
        self.g.setdefault("samplers", [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}])
        self.g.setdefault("images", []).append({"name": name, "uri": uri, "mimeType": mime})
        self.g.setdefault("textures", []).append({"sampler": 0, "source": len(self.g["images"]) - 1})
        return len(self.g["textures"]) - 1

    def save(self, path):
        folder = os.path.dirname(os.path.abspath(path))
        old = set()
        if os.path.exists(path):
            with open(path) as f:
                g = json.load(f)
            old = {x["uri"] for x in g["buffers"] + g["images"]}
        self.g["buffers"] = [{"uri": n, "byteLength": len(self.files[n])} for n in self.buffers]
        # One thing per line, so that a change shows as a small difference.
        lines = [f"{json.dumps(k)}:[\n" + ",\n".join(json.dumps(x, separators=(",", ":")) for x in v) + "\n]" if isinstance(v, list)
                 else f"{json.dumps(k)}:{json.dumps(v)}" for k, v in self.g.items() if v != []]
        files = {**self.files, os.path.basename(path): ("{\n" + ",\n".join(lines) + "\n}\n").encode()}
        for name, data in files.items():
            to = os.path.join(folder, name)
            os.makedirs(os.path.dirname(to), exist_ok=True)
            with open(to + ".tmp", "wb") as f:
                f.write(data)
            os.replace(to + ".tmp", to)
        for name in old - set(files):
            os.remove(os.path.join(folder, name))
        return sum(map(len, files.values()))

    def moves(self, d):
        """Displacements, stored sparsely when most vertices do not move."""
        d = (np.round(d * GRID) / GRID).astype("<f4")
        live = np.flatnonzero(np.abs(d).max(1) > STILL)
        lo, hi = np.minimum(d[live].min(0), 0).tolist(), np.maximum(d[live].max(0), 0).tolist()
        if len(live) > .7 * len(d):
            return self.accessor(d, bglb.F32, "VEC3", 34962, True)
        wide = len(d) > 65535
        a = {"componentType": bglb.F32, "count": len(d), "type": "VEC3", "min": lo, "max": hi, "sparse": {
            "count": len(live),
            "indices": {"bufferView": self.view(live.astype("<u4" if wide else "<u2").tobytes()), "componentType": bglb.U32 if wide else bglb.U16},
            "values": {"bufferView": self.view(d[live].tobytes())}}}
        self.g["accessors"].append(a)
        return len(self.g["accessors"]) - 1


def write(path, fig, built, draft=False, log=print):
    w = Writer("silver-lm tools/people")
    materials = _materials(w, built, 2 if draft else 1)
    rig = fig.rig
    for b in rig.bones:
        p = rig.pos(b.parent) if b.parent else np.zeros(3)
        r = rig.bind_rot[b.parent] if b.parent else np.eye(3)
        w.node({"name": b.name, "translation": (r.T @ (b.bind_pos - p)).tolist(), "rotation": brig.mat_to_quat(b.local_rot).tolist()})
    for b in rig.bones:
        if b.parent:
            w.g["nodes"][rig.index[b.parent]].setdefault("children", []).append(rig.index[b.name])
    bind = np.stack([rig.bind_matrix(b.name) for b in rig.bones])
    w.g["skins"] = [{"name": "people", "skeleton": 0, "joints": list(range(len(rig.bones))),
                     "inverseBindMatrices": w.accessor(np.linalg.inv(bind).transpose(0, 2, 1).astype("<f4").reshape(-1, 16), bglb.F32, "MAT4")}]
    nodes = []
    for m in built:
        for piece in m.pieces:
            nodes.append(_piece(w, piece, materials))
    names = [n["name"] for n in w.g["nodes"]]
    assert len(set(names)) == len(names), "two pieces share a name"
    w.g["scenes"][0]["nodes"] = [w.node({"name": "Armature", "children": [0, *nodes]})]
    shift = {}
    for s in BODY_SHAPES + FACE_SHAPES:
        d = fig.joint_shift[s]
        shift[s] = {rig.bones[j].name: [round(float(x), 6) for x in d[j]] for j in np.flatnonzero(np.abs(d).max(1) > 1e-6)}
    w.g["scenes"][0]["extras"] = {"shapes": shift}
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    size = w.save(path)
    log(f"{path}: {len(nodes)} pieces, {len(rig.bones)} joints, {size / 1e6:.1f} MB")


def _piece(w, piece, materials):
    w.file = piece["name"].replace(":", "/") + ".bin"
    prims, names = [], [s for s in SHAPES if any(np.abs(p["morphs"].get(s, np.zeros(1))).max() > STILL for p in piece["prims"].values())]
    for mat, p in piece["prims"].items():
        out = w.primitive({**p, "morphs": {}}, materials[mat])
        if names:
            zero = np.zeros_like(p["v"])
            zero[0] = 1e-6      # A sparse accessor needs one entry.
            out["targets"] = [{"POSITION": w.moves(p["morphs"].get(s, zero)) if np.abs(p["morphs"].get(s, zero)).max() > STILL else _still(w, len(p["v"]))} for s in names]
        prims.append(out)
    mesh = {"name": piece["name"], "primitives": prims}
    if names:
        mesh.update(weights=[0.0] * len(names), extras={"targetNames": names})
    w.g["meshes"].append(mesh)
    return w.node({"name": piece["name"], "mesh": len(w.g["meshes"]) - 1, "skin": 0, **({"extras": piece["extras"]} if piece["extras"] else {})})


def _still(w, n):
    """All zeros: an accessor without data, one per vertex count."""
    cache = w.__dict__.setdefault("zeros", {})
    if n not in cache:
        one = np.zeros((1, 3), "<f4")
        own, w.file = w.file, "still.bin"
        w.g["accessors"].append({"componentType": bglb.F32, "count": n, "type": "VEC3", "min": [0, 0, 0], "max": [0, 0, 0], "sparse": {
            "count": 1, "indices": {"bufferView": w.view(np.zeros(1, "<u2").tobytes()), "componentType": bglb.U16}, "values": {"bufferView": w.view(one.tobytes())}}})
        w.file = own
        cache[n] = len(w.g["accessors"]) - 1
    return cache[n]


def _materials(w, built, scale):
    maps = {}
    for m in built:
        for kind, ((x, y, bw, bh), images) in m.sheets.items():
            size = atlas.SIZES[kind] // scale
            for name, a in images.items():
                fill = {"base": (255, 255, 255), "normal": (128, 128, 255), "orm": (255, 217, 255 if kind == "metal" else 0)}[name]
                full = maps.setdefault((kind, name), np.full((size, size, 3), fill, np.uint8))
                full[y:y + bh, x:x + bw] = a
    textures = {}
    for (kind, name), a in sorted(maps.items()):
        data, mime = atlas.encode(a, lossless=kind in ("face", "iris") and name == "base")
        textures[kind, name] = {"index": w.picture(data, f"people_{kind}_{name}", mime)}
    out = {}
    for m in built:
        for piece in m.pieces:
            for mat in piece["prims"]:
                if mat in out:
                    continue
                kind, metallic, rough = atlas.MATERIALS[mat]
                pbr, g = {"metallicFactor": metallic, "roughnessFactor": rough}, {"name": mat}
                if kind:
                    pbr["baseColorTexture"] = textures[kind, "base"]
                if (kind, "orm") in textures:
                    pbr["metallicRoughnessTexture"] = g["occlusionTexture"] = textures[kind, "orm"]
                    g["normalTexture"] = textures[kind, "normal"]
                out[mat] = w.material({**g, "pbrMetallicRoughness": pbr})
    return out
