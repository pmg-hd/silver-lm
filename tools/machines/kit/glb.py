"""Minimal glTF 2.0 binary writer.

Writing the file directly keeps the rest rotation of every joint identical to the animation
library, which a round trip through the exporter of a modelling program does not guarantee.
"""

import json
import struct

import numpy as np

FLOAT, USHORT, UINT = 5126, 5123, 5125
VERTICES, INDICES = 34962, 34963


class Writer:
    def __init__(self):
        self.g = {
            "asset": {"version": "2.0", "generator": "silver-lm tools/machines"},
            "scene": 0,
            "scenes": [{"nodes": []}],
            "nodes": [], "meshes": [], "materials": [], "accessors": [], "bufferViews": [],
        }
        self.blob = bytearray()

    def view(self, data, target=None):
        self.blob += b"\0" * (-len(self.blob) % 4)
        view = {"buffer": 0, "byteOffset": len(self.blob), "byteLength": len(data)}
        if target:
            view["target"] = target
        self.blob += data
        return self.add("bufferViews", view)

    def add(self, kind, item):
        self.g.setdefault(kind, []).append(item)
        return len(self.g[kind]) - 1

    def accessor(self, array, component, kind, target=None, bounds=False, normalized=False):
        dtype = {FLOAT: "<f4", USHORT: "<u2", UINT: "<u4"}[component]
        array = np.ascontiguousarray(array, dtype=dtype)
        item = {
            "bufferView": self.view(array.tobytes(), target),
            "componentType": component, "count": len(array), "type": kind,
        }
        if normalized:
            item["normalized"] = True
        if bounds:
            item["min"] = np.atleast_1d(array.min(0)).tolist()
            item["max"] = np.atleast_1d(array.max(0)).tolist()
        return self.add("accessors", item)

    def texture(self, name, data, mime):
        image = self.add("images", {"name": name, "mimeType": mime, "bufferView": self.view(data)})
        if "samplers" not in self.g:
            self.add("samplers", {"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497})
        return self.add("textures", {"sampler": 0, "source": image})

    def primitive(self, part, material):
        """`part` holds v, n, uv, rgba, tri and, for skinned meshes, joints and weights."""
        attributes = {
            "POSITION": self.accessor(part["v"], FLOAT, "VEC3", VERTICES, bounds=True),
            "NORMAL": self.accessor(part["n"], FLOAT, "VEC3", VERTICES),
            "TEXCOORD_0": self.accessor(part["uv"], FLOAT, "VEC2", VERTICES),
            "COLOR_0": self.accessor(
                np.rint(np.clip(part["rgba"], 0, 1) * 65535), USHORT, "VEC4", VERTICES, normalized=True),
        }
        if "joints" in part:
            attributes["JOINTS_0"] = self.accessor(part["joints"], USHORT, "VEC4", VERTICES)
            attributes["WEIGHTS_0"] = self.accessor(part["weights"], FLOAT, "VEC4", VERTICES)
        component = USHORT if len(part["v"]) < 65535 else UINT
        indices = self.accessor(part["tri"].reshape(-1), component, "SCALAR", INDICES)
        return {"attributes": attributes, "indices": indices, "material": material, "mode": 4}

    def save(self, path):
        self.blob += b"\0" * (-len(self.blob) % 4)
        self.g["buffers"] = [{"byteLength": len(self.blob)}]
        text = json.dumps({k: v for k, v in self.g.items() if v != []}, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(path, "wb") as out:
            out.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(self.blob)))
            out.write(struct.pack("<I4s", len(text), b"JSON") + text)
            out.write(struct.pack("<I4s", len(self.blob), b"BIN\0") + bytes(self.blob))
