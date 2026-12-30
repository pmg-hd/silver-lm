"""Checks the kit against docs/PEOPLE.md. python3 check.py [people.gltf] [--draft]

Prints every piece with its triangles and stops with an error code when something breaks the contract.
Plain Python with NumPy."""

import json
import os
import re
import struct
import sys

import numpy as np

REGIONS = "neck chest belly hips upper_arms lower_arms hands thighs knees calves feet".split()
BODY = "male heavy_f heavy_m slim_f slim_m strong_f strong_m elder_f elder_m".split()
FACE = "face_round face_long face_square face_sharp cheeks jaw eyes_big eyes_narrow eyes_up eyes_down eyes_apart nose_big nose_long lips_full mouth_wide brow_low".split()
EXPRESSIONS = "blink smile focus pain mouth_open".split()
MATERIALS = ("skin_body face_head face_eye_white face_eye_shine face_iris face_lash face_mouth hair_main "
             "cloth_main cloth_second cloth_accent cloth_leather metal_trim").split()
KINDS = "skin brows beard hair top bottom dress shoes over hat extra".split()
TAGS = "f m elder work fine plain sleeveless long flat_hair rare signature".split()
BUDGET = {"head": 12000, "hair": 14000, "beard": 14000, "brows": 2000}
SPRINGS = [f"spring_hair_tail_{s}_a_{n}" for s in "lr" for n in range(1, 5)] + [f"spring_hair_back_{s}_{n}" for s in "abc" for n in range(1, 5)] \
    + [f"spring_hair_front_{s}_{n}" for s in "lr" for n in (1, 2)] + [f"spring_coat_{s}_{n}" for s in range(8) for n in range(1, 5)] \
    + [f"spring_cape_{s}_{n}" for s in range(5) for n in range(1, 5)] + [f"spring_scarf_{s}_{n}" for s in range(2) for n in range(1, 4)]
TYPES = {5120: "i1", 5121: "u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}


class Kit:
    def __init__(self, path):
        def read(uri):
            with open(os.path.join(os.path.dirname(path), uri), "rb") as f:
                return f.read()
        self.g = json.loads(read(os.path.basename(path)))
        self.files = {x["uri"]: read(x["uri"]) for x in self.g["buffers"] + self.g["images"]}
        self.sizes = {**{n: len(b) for n, b in self.files.items()}, os.path.basename(path): os.path.getsize(path)}

    def _raw(self, view, offset, count, kind, wide):
        v = self.g["bufferViews"][view]
        data = self.files[self.g["buffers"][v["buffer"]]["uri"]]
        d = np.dtype(TYPES[kind])
        step = v.get("byteStride", d.itemsize * wide)
        start = v.get("byteOffset", 0) + offset
        if step == d.itemsize * wide:
            return np.frombuffer(data, d, count * wide, start).reshape(count, wide)
        return np.lib.stride_tricks.as_strided(np.frombuffer(data, d, 1, start), (count, wide), (step, d.itemsize))

    def rows(self, i):
        a = self.g["accessors"][i]
        wide = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[a["type"]]
        k = a["componentType"]
        x = self._raw(a["bufferView"], a.get("byteOffset", 0), a["count"], k, wide).astype(float) if "bufferView" in a else np.zeros((a["count"], wide))
        if "sparse" in a:
            s = a["sparse"]
            at = self._raw(s["indices"]["bufferView"], s["indices"].get("byteOffset", 0), s["count"], s["indices"]["componentType"], 1)[:, 0]
            x[at] = self._raw(s["values"]["bufferView"], s["values"].get("byteOffset", 0), s["count"], k, wide)
        return x / {5121: 255, 5123: 65535}[k] if a.get("normalized") else x


def picture_size(data):
    if data[:4] == b"\x89PNG":
        return struct.unpack(">II", data[16:24])
    i = 2
    while i < len(data):
        if 0xC0 <= data[i + 1] <= 0xC3:
            h, w = struct.unpack(">HH", data[i + 5:i + 9])
            return w, h
        i += 2 + struct.unpack(">H", data[i + 2:i + 4])[0]
    return 0, 0


def main():
    args = [a for a in sys.argv[1:] if a != "--draft"]
    draft = "--draft" in sys.argv
    path = args[0] if args else os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../assets/models/people/people.gltf")
    f = Kit(path)
    g, bad, notes = f.g, [], []

    def need(ok, text):
        if not ok:
            bad.append(text)
    joints = [g["nodes"][j]["name"] for j in g["skins"][0]["joints"]]
    need(len(set(joints)) == len(joints), "joint names repeat")
    for s in SPRINGS:
        need(s in joints, f"bone {s} is missing")
    need(len(g["skins"]) == 1, "more than one skin")
    shapes = g["scenes"][0].get("extras", {}).get("shapes", {})
    for s in BODY + FACE:
        need(s in shapes, f"scene extras.shapes lacks {s}")
    for s, d in shapes.items():
        need(s in BODY + FACE and all(b in joints and len(x) == 3 for b, x in d.items()), f"extras.shapes.{s} is wrong")
    pieces = {n["name"]: n for n in g["nodes"] if "mesh" in n}
    for r in REGIONS:
        need(f"skin:{r}" in pieces, f"skin:{r} is missing")
    need("head" in pieces, "head is missing")
    need(sum(n.startswith("brows:") for n in pieces) >= 4, "fewer than 4 brows")
    skin, borders = 0, {}
    names = BODY + FACE + EXPRESSIONS
    for name, node in pieces.items():
        kind, _, own = name.partition(":")
        need(name == "head" or (kind in KINDS and re.fullmatch(r"[a-z0-9_]+", own)), f"{name}: not a name of the contract")
        extras = node.get("extras", {})
        need(set(extras) <= {"hides", "tags", "forbids"}, f"{name}: unknown extras")
        need(set(extras.get("hides", [])) <= set(REGIONS), f"{name}: hides an unknown region")
        need(all(t in TAGS or t.startswith("needs_") for t in extras.get("tags", [])), f"{name}: unknown tag in {extras.get('tags')}")
        need(all(x in KINDS or x in pieces for x in extras.get("forbids", [])), f"{name}: forbids something unknown")
        need(node.get("skin") == 0, f"{name}: not skinned")
        mesh = g["meshes"][node["mesh"]]
        targets = mesh.get("extras", {}).get("targetNames", [])
        for t in targets:
            a, _, b = t.partition("+")
            need(a in names and (not b or (a in EXPRESSIONS and b in BODY + FACE)), f"{name}: unknown shape {t}")
        count = 0
        for p in mesh["primitives"]:
            mat = g["materials"][p["material"]]["name"]
            need(mat in MATERIALS, f"{name}: material {mat}")
            at = p["attributes"]
            v, w, j, c = f.rows(at["POSITION"]), f.rows(at["WEIGHTS_0"]), f.rows(at["JOINTS_0"]).astype(int), f.rows(at["COLOR_0"])
            tri = f.rows(p["indices"]).astype(int).reshape(-1, 3)
            count += len(tri)
            need(np.isfinite(v).all() and np.isfinite(f.rows(at["NORMAL"])).all(), f"{name}: numbers that are none")
            need(np.abs(w.sum(1) - 1).max() < .01, f"{name}: weights sum to {w.sum(1).min():.3f}..{w.sum(1).max():.3f}")
            need(j.max() < len(joints) and tri.max() < len(v), f"{name}: index out of range")
            need(np.abs(np.linalg.norm(f.rows(at["NORMAL"]), axis=1) - 1).max() < .02, f"{name}: normals without unit length")
            uv = f.rows(at["TEXCOORD_0"])
            need(uv.min() > -.001 and uv.max() < 1.001, f"{name}: uv outside of the atlas")
            if not mat.startswith("hair"):
                need(c[:, :3].min() > .99, f"{name}: vertex colour is not white")
            need(len(p.get("targets", [])) == len(targets), f"{name}: shapes and names differ in number")
            moves = {t: f.rows(x["POSITION"]) for t, x in zip(targets, p.get("targets", []))}
            for t, d in moves.items():
                need(np.isfinite(d).all() and np.abs(d).max() < .5, f"{name}: shape {t} moves too far")
            used = [joints[k] for k in np.unique(j[w > .02])]
            if kind in ("skin", "head", "brows", "beard"):
                need(not any(b.startswith("spring_") for b in used), f"{name}: hangs from springs")
            if kind == "skin":
                skin += len(tri)
                everything = np.column_stack([v] + [moves.get(s, np.zeros_like(v)) for s in BODY])
                for key, row in zip(map(tuple, np.round(v, 5).tolist()), everything):
                    borders.setdefault(key, []).append((name, row))
        limit = BUDGET.get(kind, 10000)
        if kind != "skin" and count > limit:
            bad.append(f"{name}: {count} triangles, the limit is {limit}")
        # A piece that hides nothing usually lets the skin through.
        if kind in ("top", "bottom", "dress", "shoes") and not extras.get("hides"):
            notes.append(f"{name} hides no skin")
        print(f"{name:26}{count:7} triangles  {len(targets):2} shapes  {', '.join(extras.get('hides', []))}")
    need(skin <= 10000, f"skin has {skin} triangles")
    # Rings that two regions share must stay together in every shape.
    gap = max((np.abs(a[1] - b[1]).max() for q in borders.values() for a in q[:1] for b in q[1:] if a[0] != b[0]), default=0)
    need(gap < 2e-4, f"skin regions part by {gap * 1000:.2f} mm")
    for i in g["images"]:
        w, h = picture_size(f.files[i["uri"]])
        most = 4096 if "cloth" in i["name"] else 2048
        need(0 < w <= most and 0 < h <= most, f"{i['name']} is {w} x {h}")
        print(f"{i['name']:26}{w:5} x {h:<5} {f.sizes[i['uri']] / 1e6:5.1f} MB")
    size, largest = sum(f.sizes.values()), max(f.sizes, key=f.sizes.get)
    need(size < 90e6, f"{size / 1e6:.0f} MB")
    need(f.sizes[largest] < 8e6, f"{largest} is too large for the repository: {f.sizes[largest] / 1e6:.1f} MB")
    print(f"skin {skin} triangles, {len(pieces)} pieces, {len(joints)} joints, {size / 1e6:.1f} MB in {len(f.sizes)} files, "
          f"the largest {largest} with {f.sizes[largest] / 1e6:.1f} MB{' (draft)' if draft else ''}")
    for n in notes:
        print("note:", n)
    for b in bad:
        print("WRONG:", b)
    sys.exit(bool(bad))


if __name__ == '__main__':
    main()
