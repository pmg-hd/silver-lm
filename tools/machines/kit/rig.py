"""Skeleton of the Universal Animation Library with new proportions, plus the design pose.

All coordinates are glTF space: metres, +Y up, character facing +Z, its left at +X.
Rest orientations are copied bit by bit from the library; only the offsets between bones change.
"""

import json
import struct

import numpy as np


def quat_to_mat(q):
    x, y, z, w = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def mat_to_quat(m):
    """Rotation matrix to (x, y, z, w)."""
    t = np.trace(m)
    if t > 0:
        s = np.sqrt(t + 1.0) * 2
        q = [(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, s / 4]
    else:
        i = int(np.argmax(np.diag(m)))
        j, k = (i + 1) % 3, (i + 2) % 3
        s = np.sqrt(max(1e-12, 1 + m[i, i] - m[j, j] - m[k, k])) * 2
        q = [0.0] * 4
        q[i] = s / 4
        q[j] = (m[j, i] + m[i, j]) / s
        q[k] = (m[k, i] + m[i, k]) / s
        q[3] = (m[k, j] - m[j, k]) / s
    q = np.array(q)
    return q / np.linalg.norm(q)


def axis_angle(axis, degrees):
    a = np.asarray(axis, float)
    a = a / np.linalg.norm(a)
    r = np.radians(degrees)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(r) * k + (1 - np.cos(r)) * k @ k


def frame(origin, x, y, z):
    m = np.eye(4)
    m[:3, 0], m[:3, 1], m[:3, 2], m[:3, 3] = x, y, z, origin
    return m


class Bone:
    def __init__(self, name, parent, quat, offset):
        self.name, self.parent = name, parent
        self.quat = quat            # local rest rotation (x, y, z, w)
        self.offset = offset        # local rest translation


def read_library(path):
    """Joints of the library as `Bone`s, parents first, without the finger tip leaves."""
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    g = json.loads(data[20:20 + size])
    nodes = g["nodes"]
    joints = set(g["skins"][0]["joints"])
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
    out = []

    def visit(i, parent_name):
        n = nodes[i]
        if "_leaf" in n["name"]:
            return
        q = np.array(n.get("rotation", [0, 0, 0, 1]), float)
        out.append(Bone(n["name"], parent_name, q, np.array(n.get("translation", [0, 0, 0]), float)))
        for c in n.get("children", []):
            visit(c, n["name"])

    visit(next(j for j in joints if parent.get(j) not in joints), None)
    return out


class Rig:
    """`scale` multiplies every offset; `offsets[bone]` replaces the scale of single bones and
    `shoulder` places the upper arm joints (x half width, y, z)."""

    def __init__(self, library, scale, offsets, shoulder, hip, chains=()):
        self.bones = read_library(library)
        self.index = {b.name: i for i, b in enumerate(self.bones)}
        self.bind = {}
        for b in self.bones:
            stem = b.name[:-2] if b.name[-2:] in ("_l", "_r") else b.name
            factor = offsets.get(stem, offsets.get(stem.split("_")[0], scale))
            parent = self.bind.get(b.parent, np.eye(4))
            side = -1 if b.name.endswith("_r") else 1
            if stem in ("upperarm", "thigh"):
                x, y, z = shoulder if stem == "upperarm" else hip
                b.offset = np.linalg.solve(parent, [side * x, y, z, 1.0])[:3]
            else:
                b.offset = b.offset * factor
            local = np.eye(4)
            local[:3, :3] = quat_to_mat(b.quat / np.linalg.norm(b.quat))
            local[:3, 3] = b.offset
            self.bind[b.name] = parent @ local
        self.base_count = len(self.bones)

    def pos(self, name):
        return self.bind[name][:3, 3]

    def add_chain(self, prefix, parent, points):
        """Simulated bones from `points` (model space); +Y of each bone aims at the next point. The
        last point only gives the direction of the last bone."""
        points = [np.asarray(p, float) for p in points]
        names = []
        for k, p in enumerate(points[:-1]):
            y = points[k + 1] - p
            y = y / np.linalg.norm(y)
            x = np.cross(y, [0.0, 0.0, 1.0])
            x /= np.linalg.norm(x)
            m = frame(p, x, y, np.cross(x, y))
            up = names[-1] if names else parent
            local = np.linalg.inv(self.bind[up]) @ m
            name = f"{prefix}_{k + 1}"
            self.index[name] = len(self.bones)
            self.bones.append(Bone(name, up, mat_to_quat(local[:3, :3]), local[:3, 3]))
            self.bind[name] = m
            names.append(name)
        return names

    def pose(self, turns):
        """Posed joint matrices; `turns[bone]` is a model space rotation applied at the joint."""
        out = {}
        for b in self.bones:
            if b.parent is None:
                m = self.bind[b.name].copy()
            else:
                m = out[b.parent] @ np.linalg.inv(self.bind[b.parent]) @ self.bind[b.name]
            if b.name in turns:
                m[:3, :3] = turns[b.name] @ m[:3, :3]
            out[b.name] = m
        return out


ARM_DOWN = 74.0
ELBOW = 14.0


def design_turns():
    """Standing statue: arms hanging slightly away from the body, elbows barely bent."""
    turns = {}
    for side, s in (("l", 1), ("r", -1)):
        turns[f"upperarm_{side}"] = axis_angle([0, 0, 1], -s * ARM_DOWN)
        turns[f"lowerarm_{side}"] = axis_angle([1, 0, 0], -ELBOW)
        turns[f"thigh_{side}"] = axis_angle([0, 0, 1], s * 3.0)
        turns[f"foot_{side}"] = axis_angle([0, 0, 1], -s * 3.0)
    return turns


class Design:
    """Design pose of a rig: where parts are modelled before they are taken back to the bind pose."""

    def __init__(self, rig):
        self.rig = rig
        self.pose = rig.pose(design_turns())
        self.skin = {n: self.pose[n] @ np.linalg.inv(rig.bind[n]) for n in rig.bind}

    def pos(self, name):
        return self.pose[name][:3, 3]

    def limb(self, bone, child):
        """Frame of a left limb segment: origin at the joint, -Y towards the child, +Z front,
        +X outwards (the back of the hand for an arm)."""
        a, b = self.pos(bone), self.pos(child)
        y = (a - b) / np.linalg.norm(a - b)
        front = self.skin[bone][:3, :3] @ np.array([0.0, 0.0, 1.0])
        z = front - y * (front @ y)
        z /= np.linalg.norm(z)
        return frame(a, np.cross(y, z), y, z), float(np.linalg.norm(a - b))

    def bone(self, name):
        return self.pose[name]
