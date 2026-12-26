"""Reads poses straight from the animation library, without a round trip through Blender actions."""

import json
import struct

import numpy as np


class Library:
    def __init__(self, *paths):
        self.files = []
        for path in paths:
            data = open(path, "rb").read()
            size = struct.unpack("<I", data[12:16])[0]
            self.files.append((json.loads(data[20:20 + size]), data[20 + size + 8:]))

    def names(self):
        return [a["name"] for g, _ in self.files for a in g.get("animations", [])]

    def sample(self, name, fraction):
        """({bone: local rotation xyzw}, pelvis translation) at a fraction of the clip."""
        for g, blob in self.files:
            for a in g.get("animations", []):
                if a["name"] == name:
                    return self._sample(g, blob, a, fraction)
        raise SystemExit(f"no clip {name!r}; available: {', '.join(self.names())}")

    @staticmethod
    def _sample(g, blob, animation, fraction):
        def read(index):
            a = g["accessors"][index]
            v = g["bufferViews"][a["bufferView"]]
            width = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
            offset = v.get("byteOffset", 0) + a.get("byteOffset", 0)
            return np.frombuffer(blob, "<f4", a["count"] * width, offset).reshape(a["count"], width)

        end = max(read(s["input"])[-1, 0] for s in animation["samplers"])
        rotations, pelvis = {}, None
        for c in animation["channels"]:
            s = animation["samplers"][c["sampler"]]
            times, values = read(s["input"])[:, 0], read(s["output"])
            t = end * fraction
            i = int(np.clip(np.searchsorted(times, t, side="right") - 1, 0, max(len(times) - 2, 0)))
            j = min(i + 1, len(times) - 1)
            f = 0.0 if i == j else float(np.clip((t - times[i]) / (times[j] - times[i]), 0, 1))
            a, b = values[i].astype(float), values[j].astype(float)
            bone, path = g["nodes"][c["target"]["node"]]["name"], c["target"]["path"]
            if path == "rotation":
                b = -b if a @ b < 0 else b
                q = a + (b - a) * f
                rotations[bone] = q / np.linalg.norm(q)
            elif path == "translation" and bone == "pelvis":
                pelvis = a + (b - a) * f
        return rotations, pelvis
