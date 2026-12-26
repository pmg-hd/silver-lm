"""Checks an exported figure against the contract of docs/CHARACTERS.md.

python3 check.py FIGURE.glb LIBRARY.glb MAX_TRIANGLES"""

import json
import math
import struct
import sys

KINDS = {5121: "B", 5123: "H", 5125: "I", 5126: "f"}
SIZE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def load(path):
    data = open(path, "rb").read()
    n = struct.unpack("<I", data[12:16])[0]
    return json.loads(data[20:20 + n]), data[28 + n:], len(data)


def rows(g, blob, index):
    a = g["accessors"][index]
    v = g["bufferViews"][a["bufferView"]]
    code = KINDS[a["componentType"]]
    n = SIZE[a["type"]]
    start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    flat = struct.unpack_from(f"<{a['count'] * n}{code}", blob, start)
    return [flat[i:i + n] for i in range(0, len(flat), n)]


def world_rotations(g):
    """Rest orientation of every joint in the space of the skeleton, and its parent."""
    nodes = g["nodes"]
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
    joints = set(g["skins"][0]["joints"])

    def mul(a, b):
        ax, ay, az, aw = a
        bx, by, bz, bw = b
        return (aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
                aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz)

    def world(i):
        q = nodes[i].get("rotation", (0, 0, 0, 1))
        return mul(world(parent[i]), q) if parent.get(i) in joints else tuple(q)

    return {nodes[i]["name"]: (world(i), nodes[parent[i]]["name"] if parent.get(i) in joints else None) for i in joints}


def main(path, library, limit):
    g, blob, size = load(path)
    ours, theirs = world_rotations(g), world_rotations(load(library)[0])
    worst = 0.0
    for name, (q, parent) in theirs.items():
        p, own = ours[name]
        assert own == parent, f"{name}: parent {own}, expected {parent}"
        worst = max(worst, 2 * math.degrees(math.acos(min(1.0, abs(sum(a * b for a, b in zip(p, q))) / math.sqrt(sum(a * a for a in p) * sum(b * b for b in q))))))
    assert worst < 0.1, f"rest orientation off by {worst:.3f} degrees"
    triangles, low, high = 0, 1e9, -1e9
    for mesh in g["meshes"]:
        for p in mesh["primitives"]:
            triangles += g["accessors"][p["indices"]]["count"] // 3
            a = p["attributes"]
            low = min(low, g["accessors"][a["POSITION"]]["min"][1])
            high = max(high, g["accessors"][a["POSITION"]]["max"][1])
            for w in rows(g, blob, a["WEIGHTS_0"]):
                assert abs(sum(w) - 1) < 1e-3, "weights do not add up to one"
            for n in rows(g, blob, a["NORMAL"]):
                assert abs(sum(x * x for x in n) - 1) < 1e-2, "normal is not a unit vector"
    assert triangles <= limit, f"{triangles} triangles, limit {limit}"
    assert len(g["skins"]) == 1 and size < 12e6
    chains = [n for n in ours if n.startswith("spring_") and not (ours[n][1] or "").startswith("spring_")]
    morphs = [m for mesh in g["meshes"] for m in mesh.get("extras", {}).get("targetNames", [])]
    print(f"{path}: {triangles} triangles, {len(g['skins'][0]['joints'])} joints, {len(chains)} chains, morphs {morphs}, "
          f"y {low:.3f}..{high:.3f}, {size / 1e6:.2f} MB, rest orientation within {worst:.4f} degrees")


main(sys.argv[1], sys.argv[2], int(sys.argv[3]))
