"""How far a hairstyle stands off the skull, next to Silver's. Flat hair reads as a helmet.

python3 hair_volume.py                                   # every hairstyle of the kit in assets/
python3 hair_volume.py OUT/people.gltf iria,wavy         # some styles of another build
python3 hair_volume.py assets/models/iria.glb            # the hair_* parts of a character of its own

crown   metres above the bare skull
sides   metres beyond the skull at the temples, without what hangs behind the ears
fringe  lowest tip in front of the forehead, measured from the brow; negative = it overlaps the brow
frame   gap between the locks beside the cheeks and the outline of the face; negative = they overlap it

Plain Python with NumPy. It measures the average woman in the T pose, without shapes."""

import json
import os
import struct
import sys

import numpy as np

MODELS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../../assets/models")
TYPES = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
# Offsets from the Head joint: half the skull, the brow and the middle of the cheek.
HALF, BROW, CHEEK = .077, .100, .035
MINIMUM = {"crown": .015, "sides": .025}


def load(path):
    with open(path, "rb") as f:
        data = f.read()
    if data[:4] == b"glTF":
        size = struct.unpack("<I", data[12:16])[0]
        return json.loads(data[20:20 + size]), [data[28 + size:]]
    g = json.loads(data)
    return g, [open(os.path.join(os.path.dirname(path), b["uri"]), "rb").read() for b in g["buffers"]]


def rows(g, buffers, index):
    a = g["accessors"][index]
    wide, kind = WIDE[a["type"]], np.dtype(TYPES[a["componentType"]])
    view = g["bufferViews"][a["bufferView"]]
    step = (view.get("byteStride", kind.itemsize * wide), kind.itemsize)
    start = view.get("byteOffset", 0) + a.get("byteOffset", 0)
    return np.ndarray((a["count"], wide), kind, buffers[view["buffer"]], start, step).astype(float)


def styles(path):
    """{name: hair vertices relative to the Head joint}"""
    g, buffers = load(path)
    skin = g["skins"][0]
    head = [g["nodes"][j]["name"] for j in skin["joints"]].index("Head")
    bind = rows(g, buffers, skin["inverseBindMatrices"])[head].reshape(4, 4).T
    joint = np.linalg.inv(bind)[:3, 3]
    kit = any(n.get("name", "").startswith("hair:") for n in g["nodes"])
    out = {}
    for node in g["nodes"]:
        name = node.get("name", "")
        if "mesh" not in node or kit and not name.startswith("hair:"):
            continue
        for p in g["meshes"][node["mesh"]]["primitives"]:
            if g["materials"][p["material"]]["name"].startswith("hair_"):
                key = name if kit else os.path.basename(path)
                out.setdefault(key, []).append(rows(g, buffers, p["attributes"]["POSITION"]) - joint)
    return {k: np.vstack(v) for k, v in out.items()}


def measure(p, crown):
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    least = lambda v: v.min() if len(v) else np.nan
    side = x[(y > .07) & (y < .15) & (z > -.02)]
    return {
        "crown": y.max() - crown,
        "sides": (side.max() if len(side) else np.nan) - HALF,
        "fringe": least(y[(x < .035) & (z > .06) & (y > -.02)]) - BROW,
        "frame": least(x[(np.abs(y - CHEEK) < .015) & (z > .02)]) - .0675,
    }


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(MODELS, "people/people.gltf")
    only = sys.argv[2].split(",") if len(sys.argv) > 2 else []
    # Her skull is a little taller than that of the kit.
    table = {"Silver": measure(styles(os.path.join(MODELS, "silver.glb"))["silver.glb"], .232)}
    for name, p in styles(path).items():
        if not only or name.split(":")[-1] in only:
            table[name] = measure(p, .232 if name == "silver.glb" else .220)
    print(f"{'millimetres':20}" + "".join(f"{k:>9}" for k in next(iter(table.values()))))
    for name, row in table.items():
        flat = [k for k, least in MINIMUM.items() if row[k] < least]
        print(f"{name:20}" + "".join(f"{'-':>9}" if np.isnan(v) else f"{v * 1000:9.0f}" for v in row.values())
              + (f"   flat: {' '.join(flat)}" if flat else ""))


main()
