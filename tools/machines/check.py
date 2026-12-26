"""Checks the exported machines against docs/CHARACTERS.md and the conventions of README.md.

python3 check.py LIBRARY.glb MODEL.glb...   (the kind of model is taken from the file name)"""

import json
import os
import struct
import sys

import numpy as np

KINDS = {5121: "u1", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTH = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
MATERIALS = ("skin_", "face_", "hair_", "cloth_", "metal_", "crystal_", "emissive_", "stone_")
# Triangle budget and range of heights in metres, wings and halo included.
FIGURES = {"guardian": (35_000, (2.25, 2.55)), "warden": (55_000, (3.3, 3.95))}
# Reach along the blade or barrel in metres.
WEAPONS = {"rifle": (.45, 1.0), "rifle_lance": (.8, 1.6), "guardian_blade": (1.1, 1.5), "warden_mace": (.8, 2.0), "warden_shield": None}
DRONE_NODES = {"body", "rotor_l", "rotor_r"}


class Glb:
    def __init__(self, path):
        data = open(path, "rb").read()
        n = struct.unpack("<I", data[12:16])[0]
        self.g, self.blob, self.size = json.loads(data[20:20 + n]), data[28 + n:], len(data)

    def read(self, index):
        a = self.g["accessors"][index]
        v = self.g["bufferViews"][a["bufferView"]]
        width = WIDTH[a["type"]]
        flat = np.frombuffer(self.blob, KINDS[a["componentType"]], a["count"] * width, v.get("byteOffset", 0) + a.get("byteOffset", 0))
        return flat.reshape(-1, width)

    def primitives(self, node):
        return self.g["meshes"][node["mesh"]]["primitives"] if "mesh" in node else []


def matrix(node):
    """Local matrix of a node, column vectors."""
    if "matrix" in node:
        return np.array(node["matrix"], float).reshape(4, 4).T
    x, y, z, w = node.get("rotation", (0, 0, 0, 1))
    m = np.eye(4)
    m[:3, :3] = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
                          [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
                          [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]]) * node.get("scale", (1, 1, 1))
    m[:3, 3] = node.get("translation", (0, 0, 0))
    return m


def skeleton(glb):
    """{joint name: (parent name, rest matrix in the space of the skeleton)}"""
    nodes = glb.g["nodes"]
    joints = glb.g["skins"][0]["joints"]
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
    out = {}

    def visit(i):
        name = nodes[i]["name"]
        if name not in out:
            up = parent.get(i)
            if up in joints:
                out[name] = (nodes[up]["name"], visit(up)[1] @ matrix(nodes[i]))
            else:
                out[name] = (None, matrix(nodes[i]))
        return out[name]

    for i in joints:
        visit(i)
    return out


def check_surface(glb, p, label):
    """Attributes every primitive needs; returns its number of triangles."""
    a = p["attributes"]
    name = glb.g["materials"][p["material"]]["name"]
    assert name.startswith(MATERIALS), f"{label}: material {name} has no shading prefix"
    normal = glb.read(a["NORMAL"])
    assert np.abs((normal ** 2).sum(1) - 1).max() < 1e-2, f"{label}: normal is not a unit vector"
    if name.startswith("stone_"):
        assert glb.read(a["COLOR_0"])[:, 3].min() == 65535, f"{label}: the engine reads the alpha of {name} as baked light"
    index = glb.read(p["indices"])[:, 0].reshape(-1, 3)
    corner = glb.read(a["POSITION"])[index].astype(float)
    face = np.cross(corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0])
    # Winding and normals agree, otherwise back face culling eats the surface.
    inward = ((face * normal[index].sum(1)).sum(1) < -1e-9).mean()
    assert inward < .01, f"{label}: {inward:.1%} of the triangles of {name} face inwards"
    return len(index)


def check_figure(name, glb, library):
    budget, (low, high) = FIGURES[name]
    ours, theirs = skeleton(glb), skeleton(library)
    worst = 0.0
    for bone, (parent, rest) in theirs.items():
        if "_leaf" in bone:
            continue
        assert ours[bone][0] == parent, f"{name}: parent of {bone} is {ours[bone][0]}, expected {parent}"
        turn = ours[bone][1][:3, :3].T @ rest[:3, :3]
        worst = max(worst, np.degrees(np.arccos(np.clip((np.trace(turn) - 1) / 2, -1, 1))))
    assert worst < .1, f"{name}: rest orientation off by {worst:.3f} degrees"
    joints = [glb.g["nodes"][i]["name"] for i in glb.g["skins"][0]["joints"]]
    inverse = glb.read(glb.g["skins"][0]["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1)
    drift = max(np.abs(ours[j][1] @ m - np.eye(4)).max() for j, m in zip(joints, inverse))
    assert drift < 1e-3, f"{name}: inverse bind matrices off by {drift:.4f}"
    triangles, top, bottom = 0, -9.0, 9.0
    for node in glb.g["nodes"]:
        for p in glb.primitives(node):
            triangles += check_surface(glb, p, name)
            weights = glb.read(p["attributes"]["WEIGHTS_0"]).astype(float)
            assert np.abs(weights.sum(1) - 1).max() < 1e-3, f"{name}: weights do not add up to one"
            assert glb.read(p["attributes"]["JOINTS_0"]).max() < len(joints)
            y = glb.read(p["attributes"]["POSITION"])[:, 1]
            top, bottom = max(top, y.max()), min(bottom, y.min())
    assert triangles <= budget, f"{name}: {triangles} triangles, budget {budget}"
    head = ours["Head"][1][1, 3]
    assert low < top < high and abs(bottom) < .03, f"{name}: stands on {bottom:.3f} and reaches {top:.3f}"
    springs = [j for j in joints if j.startswith("spring_")]
    return f"{triangles} triangles, {len(joints)} joints ({len(springs)} simulated), y {bottom:.3f}..{top:.3f}, head joint {head:.2f}, rest within {worst:.4f} deg"


def bounds(glb, node):
    points = np.concatenate([glb.read(p["attributes"]["POSITION"]) for p in glb.primitives(node)])
    return points.min(0), points.max(0), points


def check_drone(name, glb, _):
    nodes = {n["name"]: n for n in glb.g["nodes"]}
    assert set(nodes) == DRONE_NODES, f"{name}: nodes {sorted(nodes)}"
    triangles = sum(check_surface(glb, p, name) for n in nodes.values() for p in glb.primitives(n))
    assert triangles <= 15_000, f"{name}: {triangles} triangles"
    text = []
    for rotor in ("rotor_l", "rotor_r"):
        assert "rotation" not in nodes[rotor], f"{rotor} must spin around its own +Y"
        low, high, points = bounds(glb, nodes[rotor])
        # A rotor spins without wobbling only when its blades are balanced around the origin.
        radius = np.hypot(points[:, 0], points[:, 2])
        assert abs(low[0] + high[0]) < .15 * radius.max() and abs(low[2] + high[2]) < .15 * radius.max(), f"{rotor}: hub is off centre {low} {high}"
        text.append(f"{rotor} at {np.round(nodes[rotor]['translation'], 3).tolist()} radius {radius.max():.2f}")
    assert nodes["rotor_l"]["translation"][0] > 0 > nodes["rotor_r"]["translation"][0], "the left side of the file is +X"
    return f"{triangles} triangles, " + ", ".join(text)


def check_weapons(name, glb, _):
    nodes = {n["name"]: n for n in glb.g["nodes"]}
    assert set(nodes) == set(WEAPONS), f"{name}: nodes {sorted(nodes)}"
    text = []
    for weapon, reach in WEAPONS.items():
        node = nodes[weapon]
        assert "rotation" not in node and np.abs(node.get("scale", (1, 1, 1))).max() == 1
        triangles = sum(check_surface(glb, p, weapon) for p in glb.primitives(node))
        assert triangles <= 8_000, f"{weapon}: {triangles} triangles"
        low, high, _ = bounds(glb, node)
        if reach:
            assert reach[0] < high[2] < reach[1] and high[2] > -low[2], f"{weapon}: +Z has to be the blade or barrel, z {low[2]:.2f}..{high[2]:.2f}"
        text.append(f"\n    {weapon}: {triangles} triangles, {np.round(low.astype(float), 2).tolist()} .. {np.round(high.astype(float), 2).tolist()}")
    return "".join(text)


def main(library, *paths):
    library = Glb(library)
    for path in paths:
        name = os.path.splitext(os.path.basename(path))[0]
        glb = Glb(path)
        check = {"drone": check_drone, "enemy_weapons": check_weapons}.get(name, check_figure)
        assert glb.size < 12e6, f"{name}: {glb.size / 1e6:.1f} MB"
        print(f"{name}: {glb.size / 1e6:.2f} MB, {check(name, glb, library)}")


if __name__ == "__main__":
    main(*sys.argv[1:])
