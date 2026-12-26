"""Minimal glTF 2.0 binary writer: skinned mesh with morph targets, textures and a joint tree.

Writing the file directly keeps the rest rotation of every joint bit-identical to the animation
library, which a round trip through a DCC exporter does not guarantee.
"""

import json
import struct

import numpy as np

F32, U16, U32, U8 = 5126, 5123, 5125, 5121


class GlbWriter:
    def __init__(self, generator="silver-lm character tools"):
        self.g = {
            "asset": {"version": "2.0", "generator": generator},
            "scene": 0, "scenes": [{"nodes": []}], "nodes": [], "meshes": [], "materials": [],
            "accessors": [], "bufferViews": [], "buffers": [],
        }
        self.bin = bytearray()

    def view(self, data, target=None):
        while len(self.bin) % 4:
            self.bin.append(0)
        v = {"buffer": 0, "byteOffset": len(self.bin), "byteLength": len(data)}
        if target:
            v["target"] = target
        self.bin += data
        self.g["bufferViews"].append(v)
        return len(self.g["bufferViews"]) - 1

    def accessor(self, a, ctype, kind, target=None, bounds=False, normalized=False):
        a = np.ascontiguousarray(a)
        acc = {"bufferView": self.view(a.tobytes(), target), "componentType": ctype,
               "count": len(a), "type": kind}
        if normalized:
            acc["normalized"] = True
        if bounds:
            acc["min"] = np.atleast_1d(a.min(0)).tolist()
            acc["max"] = np.atleast_1d(a.max(0)).tolist()
        self.g["accessors"].append(acc)
        return len(self.g["accessors"]) - 1

    def texture(self, png_bytes, name):
        self.g.setdefault("images", []).append(
            {"name": name, "mimeType": "image/png", "bufferView": self.view(png_bytes)})
        if "samplers" not in self.g:
            self.g["samplers"] = [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]
        self.g.setdefault("textures", []).append({"sampler": 0, "source": len(self.g["images"]) - 1})
        return len(self.g["textures"]) - 1

    def material(self, m):
        self.g["materials"].append(m)
        return len(self.g["materials"]) - 1

    def node(self, n):
        self.g["nodes"].append(n)
        return len(self.g["nodes"]) - 1

    def primitive(self, part, material, morph_names=()):
        """`part`: dict with v, n, uv, rgba, tri and optionally joints/weights and morphs."""
        at = {
            "POSITION": self.accessor(part["v"].astype("<f4"), F32, "VEC3", 34962, True),
            "NORMAL": self.accessor(part["n"].astype("<f4"), F32, "VEC3", 34962),
            "TEXCOORD_0": self.accessor(part["uv"].astype("<f4"), F32, "VEC2", 34962),
            "COLOR_0": self.accessor(
                np.clip(np.rint(part["rgba"] * 65535), 0, 65535).astype("<u2"),
                U16, "VEC4", 34962, normalized=True),
        }
        if "joints" in part:
            at["JOINTS_0"] = self.accessor(part["joints"].astype("<u2"), U16, "VEC4", 34962)
            at["WEIGHTS_0"] = self.accessor(part["weights"].astype("<f4"), F32, "VEC4", 34962)
        idx = part["tri"].reshape(-1)
        small = len(part["v"]) < 65535
        p = {"attributes": at, "material": material, "mode": 4,
             "indices": self.accessor(idx.astype("<u2" if small else "<u4"), U16 if small else U32, "SCALAR", 34963)}
        if morph_names:
            zero = np.zeros_like(part["v"])
            p["targets"] = []
            for m in morph_names:
                dv, dn = part.get("morphs", {}).get(m, (zero, zero))
                p["targets"].append({
                    "POSITION": self.accessor(dv.astype("<f4"), F32, "VEC3", 34962, True),
                    "NORMAL": self.accessor(dn.astype("<f4"), F32, "VEC3", 34962)})
        return p

    def save(self, path):
        while len(self.bin) % 4:
            self.bin.append(0)
        self.g["buffers"] = [{"byteLength": len(self.bin)}]
        g = {k: v for k, v in self.g.items() if v != []}
        js = json.dumps(g, separators=(",", ":")).encode()
        js += b" " * (-len(js) % 4)
        total = 12 + 8 + len(js) + 8 + len(self.bin)
        with open(path, "wb") as f:
            f.write(struct.pack("<4sII", b"glTF", 2, total))
            f.write(struct.pack("<I4s", len(js), b"JSON") + js)
            f.write(struct.pack("<I4s", len(self.bin), b"BIN\0") + bytes(self.bin))
        return total
