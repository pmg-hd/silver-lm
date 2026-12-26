"""Skeleton of the Universal Animation Library adapted to Silver's proportions.

All coordinates are glTF space: metres, +Y up, character facing +Z, her left at +X.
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


def axis_angle(axis, angle):
    a = np.asarray(axis, float)
    a = a / np.linalg.norm(a)
    k = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]])
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def rotation_between(a, b):
    a = a / np.linalg.norm(a)
    b = b / np.linalg.norm(b)
    c = np.cross(a, b)
    s = np.linalg.norm(c)
    if s < 1e-9:
        return np.eye(3)
    return axis_angle(c, np.arctan2(s, a @ b))


class Bone:
    def __init__(self, name, parent, rot):
        self.name = name
        self.parent = parent
        self.local_rot = rot
        self.bind_pos = np.zeros(3)


# Joint positions of Silver in the bind (T) pose. Everything not listed keeps the offset the
# library gives it relative to its parent, scaled by HAND_SCALE for the fingers.
HAND_SCALE = 0.90
JOINTS = {
    "root": (0, 0, 0),
    "pelvis": (0, 0.926, -0.030),
    "spine_01": (0, 1.030, -0.012),
    "spine_02": (0, 1.130, -0.004),
    "spine_03": (0, 1.240, -0.012),
    "neck_01": (0, 1.398, -0.026),
    "Head": (0, 1.470, -0.006),
    "clavicle_l": (0.020, 1.372, 0.020),
    "upperarm_l": (0.140, 1.352, -0.034),
    "lowerarm_l": (0.372, 1.352, -0.039),
    "hand_l": (0.598, 1.352, -0.034),
    "thigh_l": (0.084, 0.940, 0.000),
    "calf_l": (0.084, 0.520, 0.002),
    "foot_l": (0.084, 0.132, -0.030),
    "ball_l": (0.084, 0.022, 0.086),
    "ball_leaf_l": (0.084, 0.022, 0.150),
}


class Rig:
    """Joint list in the order written to the skin, with bind matrices and a design pose."""

    def __init__(self, ual_glb):
        data = open(ual_glb, "rb").read()
        size = struct.unpack("<I", data[12:16])[0]
        g = json.loads(data[20:20 + size])
        nodes = g["nodes"]
        parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}
        joints = g["skins"][0]["joints"]
        order = []

        def visit(i):
            if i in joints:
                order.append(i)
            for c in nodes[i].get("children", []):
                visit(c)

        for i in range(len(nodes)):
            if i not in parent:
                visit(i)
        self.bones = []
        self.index = {}
        src_offset = {}
        for i in order:
            n = nodes[i]
            p = parent.get(i)
            pname = nodes[p]["name"] if p in joints else None
            q = np.array(n.get("rotation", [0, 0, 0, 1]), float)
            self.index[n["name"]] = len(self.bones)
            self.bones.append(Bone(n["name"], pname, quat_to_mat(q / np.linalg.norm(q))))
            src_offset[n["name"]] = np.array(n.get("translation", [0, 0, 0]), float)
        self.bind_rot = {}
        for b in self.bones:
            parent_rot = self.bind_rot[b.parent] if b.parent else np.eye(3)
            self.bind_rot[b.name] = parent_rot @ b.local_rot
            key = b.name[:-2] + "_l" if b.name.endswith("_r") else b.name
            if key in JOINTS:
                pos = np.array(JOINTS[key], float)
                if b.name != key:
                    pos[0] = -pos[0]
                b.bind_pos = pos
            else:
                off = parent_rot @ src_offset[b.name] * HAND_SCALE
                b.bind_pos = self.bones[self.index[b.parent]].bind_pos + off
        self.base_count = len(self.bones)

    def add_chain(self, prefix, parent, points, up=(0, 0, 1)):
        """Appends a secondary chain whose bones point (+Y) at the next point, in design space.

        `points` has one more element than the chain has bones; the last one is only a tail and is
        exported as a childless `_end` bone so the simulation knows the length of the last link.
        """
        points = [np.asarray(p, float) for p in points]
        names = []
        # Chains hang from bones that do not move between the bind and the design pose except the
        # head and the pelvis, which are identical in both; positions can be used directly.
        for k in range(len(points)):
            d = points[k + 1] - points[k] if k + 1 < len(points) else points[k] - points[k - 1]
            y = d / np.linalg.norm(d)
            x = np.cross(y, np.asarray(up, float))
            if np.linalg.norm(x) < 1e-3:
                x = np.cross(y, [1.0, 0, 0])
            x /= np.linalg.norm(x)
            rot = np.column_stack([x, y, np.cross(x, y)])
            name = f"{prefix}_{k + 1}" if k + 1 < len(points) else f"{prefix}_end"
            pname = names[-1] if names else parent
            b = Bone(name, pname, self.bind_rot[pname].T @ rot)
            b.bind_pos = points[k]
            self.bind_rot[name] = rot
            self.index[name] = len(self.bones)
            self.bones.append(b)
            names.append(name)
        return names[:-1]

    def pos(self, name):
        return self.bones[self.index[name]].bind_pos

    def bind_matrix(self, name):
        m = np.eye(4)
        m[:3, :3] = self.bind_rot[name]
        m[:3, 3] = self.pos(name)
        return m

    def pose(self, world_deltas):
        """Posed world matrices. `world_deltas[bone]` is a rotation applied in world axes at the
        bone's joint, inherited by its children."""
        out = {}
        acc = {}
        for b in self.bones:
            pr = acc[b.parent] if b.parent else np.eye(3)
            p = b.bind_pos if not b.parent else out[b.parent][:3, 3] + pr @ (b.bind_pos - self.pos(b.parent))
            r = pr @ world_deltas[b.name] if b.name in world_deltas else pr
            acc[b.name] = r
            m = np.eye(4)
            m[:3, :3] = r @ self.bind_rot[b.name]
            m[:3, 3] = p
            out[b.name] = m
        return out


ARM_DOWN = np.radians(68)
LEG_OUT = np.radians(4.5)


def design_pose_deltas():
    """The relaxed A pose of the concept sheets, used as modelling space."""
    d = {}
    for side, s in (("l", 1), ("r", -1)):
        d[f"clavicle_{side}"] = axis_angle([0, 0, 1], -s * np.radians(4))
        d[f"upperarm_{side}"] = axis_angle([0, 0, 1], -s * (ARM_DOWN - np.radians(4)))
        # Mild elbow bend and a relaxed quarter turn of the forearm.
        d[f"lowerarm_{side}"] = axis_angle([0, 1, 0], -s * np.radians(10))
        d[f"thigh_{side}"] = axis_angle([0, 0, 1], s * LEG_OUT)
        d[f"foot_{side}"] = axis_angle([0, 0, 1], -s * LEG_OUT)
    return d
