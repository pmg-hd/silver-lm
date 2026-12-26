#!/usr/bin/env python3
"""Builds assets/anims/clips.glb from Quaternius' Universal Animation Library 1 and 2 (CC0).

    python3 tools/anims/build_clips.py UAL1_Standard.glb UAL2_Standard.glb \
        --out assets/anims/clips.glb

The two source files hold 43 clips each on the same 65 bone skeleton, plus a mannequin mesh. The
output keeps only what the game plays:

* the skeleton as a plain node hierarchy (rest pose), without mesh, skin or finger tip leaves;
* the clips listed in ``CLIPS``, in file order;
* rotation tracks only, plus the translation of the pelvis. Every other translation and every
  scale is constant in the sources; the script verifies that instead of assuming it;
* tracks that never leave the rest pose are dropped and constant ones keep a single key;
* the lowest key rate (30, 15 or 10 Hz) whose interpolation error stays under ``MAX_ERROR_DEG``;
* rotations as normalised signed shorts (core glTF 2.0, error below 0.005 degrees), pelvis
  translations as floats. Identical accessors are shared.

The result is a valid glTF 2.0 file that opens in any viewer that shows skeletons.
Requires Python 3.9+ and numpy. No network access, no other input.
"""

import argparse
import json
import struct
import sys
from pathlib import Path

import numpy as np

# Clips used by crates/slm-anim/src/clips.rs. The comment names the motions they serve.
CLIPS = [
    # --- Universal Animation Library 1 ---
    "Idle_Loop",
    "Walk_Loop",
    "Walk_Formal_Loop",
    "Jog_Fwd_Loop",
    "Sprint_Loop",
    "Crouch_Idle_Loop",
    "Crouch_Fwd_Loop",
    "Jump_Loop",
    "Roll",
    "Swim_Idle_Loop",
    "Swim_Fwd_Loop",
    "Sword_Idle",
    "Sword_Attack",
    "Hit_Chest",
    "Hit_Head",
    "Death01",
    "Interact",
    "Idle_Talking_Loop",
    # --- Universal Animation Library 2 ---
    "NinjaJump_Start",
    "NinjaJump_Land",
    "Slide_Start",
    "Slide_Loop",
    "Slide_Exit",
    "ClimbUp_1m",
    "Sword_Block",
    "Sword_Dash",
    "Sword_Regular_A",
    "Sword_Regular_A_Rec",
    "Sword_Regular_B",
    "Sword_Regular_B_Rec",
    "Sword_Regular_C",
    "Sword_Heavy_Combo",
    "Shield_Dash",
    "Idle_Shield_Break",
    "Melee_Hook",
    "Melee_Hook_Rec",
    "Hit_Knockback",
    "LayToIdle",
    "Idle_FoldArms_Loop",
]

SOURCE_RATE = 30
RATES = (10, 15, 30)
MAX_ERROR_DEG = 0.35
MAX_ERROR_M = 0.002

FLOAT, SHORT = 5126, 5122
DTYPES = {5120: "<i1", 5121: "<u1", 5122: "<i2", 5123: "<u2", 5125: "<u4", 5126: "<f4"}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Source:
    """Minimal reader for the binary glTF files of the library."""

    def __init__(self, path):
        data = Path(path).read_bytes()
        magic, version, _ = struct.unpack_from("<4sII", data)
        if magic != b"glTF" or version != 2:
            sys.exit(f"{path}: not a binary glTF 2.0 file")
        json_length = struct.unpack_from("<I", data, 12)[0]
        self.path = path
        self.gltf = json.loads(data[20 : 20 + json_length])
        self.binary = data[20 + json_length + 8 :]
        self.nodes = self.gltf["nodes"]
        self.parent = {c: i for i, n in enumerate(self.nodes) for c in n.get("children", [])}
        self.joints = set(self.gltf["skins"][0]["joints"])

    def accessor(self, index):
        a = self.gltf["accessors"][index]
        view = self.gltf["bufferViews"][a["bufferView"]]
        width = WIDTHS[a["type"]]
        offset = view.get("byteOffset", 0) + a.get("byteOffset", 0)
        values = np.frombuffer(self.binary, DTYPES[a["componentType"]], width * a["count"], offset)
        return values.reshape(a["count"], width).astype(np.float64)

    def skeleton(self):
        """Joints as (name, parent name, translation, rotation), parents first, without leaves."""
        root = next(j for j in self.joints if self.parent.get(j) not in self.joints)
        out = []

        def visit(index, parent):
            node = self.nodes[index]
            if "_leaf" in node["name"]:
                return
            out.append(
                (node["name"], parent, node.get("translation", [0, 0, 0]), node.get("rotation", [0, 0, 0, 1]))
            )
            for child in sorted(node.get("children", []), key=lambda c: self.nodes[c]["name"]):
                visit(child, node["name"])

        visit(root, None)
        return out

    def clip(self, animation):
        """Returns (duration, {bone: rotations}, pelvis translations) resampled at SOURCE_RATE."""
        samplers = animation["samplers"]
        duration = max(self.accessor(s["input"])[-1, 0] for s in samplers)
        frames = int(round(duration * SOURCE_RATE)) + 1
        times = np.linspace(0.0, duration, frames)
        rotations, pelvis = {}, None
        for channel in animation["channels"]:
            node = self.nodes[channel["target"]["node"]]
            name, path = node["name"], channel["target"]["path"]
            sampler = samplers[channel["sampler"]]
            if sampler.get("interpolation", "LINEAR") != "LINEAR":
                sys.exit(f"{animation['name']}: only linear samplers are supported")
            keys, values = self.accessor(sampler["input"])[:, 0], self.accessor(sampler["output"])
            if path == "scale":
                self.expect_constant(animation, name, path, values, np.ones(3))
            elif path == "translation" and name != "pelvis":
                self.expect_constant(animation, name, path, values, np.array(node.get("translation", [0, 0, 0])))
            elif path == "translation":
                pelvis = np.stack([np.interp(times, keys, values[:, i]) for i in range(3)], axis=1)
            elif "_leaf" not in name:
                rotations[name] = resample_rotations(keys, values, times)
        return duration, rotations, pelvis

    def expect_constant(self, animation, bone, path, values, rest):
        if np.abs(values - rest).max() > 0.002:
            sys.exit(f"{self.path}: {animation['name']} animates {path} of {bone}, which the game would lose")


def resample_rotations(keys, values, times):
    """Spherical interpolation onto `times`, with neighbouring keys in the same hemisphere."""
    values = values / np.linalg.norm(values, axis=1, keepdims=True)
    values = values.copy()
    for i in range(1, len(values)):
        if np.dot(values[i], values[i - 1]) < 0:
            values[i] = -values[i]
    index = np.clip(np.searchsorted(keys, times, side="right") - 1, 0, max(len(keys) - 2, 0))
    if len(keys) == 1:
        return np.repeat(values, len(times), axis=0)
    a, b = values[index], values[index + 1]
    t = np.clip((times - keys[index]) / (keys[index + 1] - keys[index]), 0, 1)[:, None]
    angle = np.arccos(np.clip((a * b).sum(axis=1), -1, 1))[:, None]
    small = angle < 1e-4
    safe = np.where(small, 1.0, np.sin(angle))
    wa = np.where(small, 1 - t, np.sin((1 - t) * angle) / safe)
    wb = np.where(small, t, np.sin(t * angle) / safe)
    out = wa * a + wb * b
    return out / np.linalg.norm(out, axis=1, keepdims=True)


def angle_between(a, b):
    return np.degrees(2 * np.arccos(np.clip(np.abs((a * b).sum(axis=-1)), -1, 1)))


def choose_rate(duration, rotations, pelvis):
    """Lowest key rate that reproduces the 30 Hz source within tolerance."""
    source = np.linspace(0.0, duration, len(pelvis))
    for rate in RATES:
        keys = np.linspace(0.0, duration, max(int(round(duration * rate)), 1) + 1)
        reduced = {n: resample_rotations(source, r, keys) for n, r in rotations.items()}
        reduced_pelvis = np.stack([np.interp(keys, source, pelvis[:, i]) for i in range(3)], axis=1)
        rotation_error = max(
            angle_between(resample_rotations(keys, reduced[n], source), rotations[n]).max() for n in rotations
        )
        pelvis_error = max(
            np.abs(np.interp(source, keys, reduced_pelvis[:, i]) - pelvis[:, i]).max() for i in range(3)
        )
        if rate == RATES[-1] or (rotation_error < MAX_ERROR_DEG and pelvis_error < MAX_ERROR_M):
            return rate, keys, reduced, reduced_pelvis


class Writer:
    """Packs accessors into three buffer views and shares identical ones."""

    def __init__(self):
        self.streams = {"time": b"", "rotation": b"", "translation": b""}
        self.accessors = []
        self.seen = {}

    def add(self, stream, array, type_name, component, normalised=False):
        data = array.tobytes()
        key = (stream, data)
        if key in self.seen:
            return self.seen[key]
        accessor = {
            "bufferView": list(self.streams).index(stream),
            "byteOffset": len(self.streams[stream]),
            "componentType": component,
            "count": len(array),
            "type": type_name,
        }
        if normalised:
            accessor["normalized"] = True
        if stream == "time":
            accessor["min"], accessor["max"] = [float(array.min())], [float(array.max())]
        self.streams[stream] += data
        self.accessors.append(accessor)
        self.seen[key] = len(self.accessors) - 1
        return self.seen[key]

    def times(self, keys):
        return self.add("time", keys.astype("<f4"), "SCALAR", FLOAT)

    def rotations(self, values):
        return self.add("rotation", np.round(values * 32767).astype("<i2"), "VEC4", SHORT, True)

    def translations(self, values):
        return self.add("translation", values.astype("<f4"), "VEC3", FLOAT)


def build(sources, names):
    skeleton = sources[0].skeleton()
    for other in sources[1:]:
        for (name, parent, t, r), (name2, parent2, t2, r2) in zip(skeleton, other.skeleton(), strict=True):
            same = np.abs(np.subtract(t, t2)).max() < 0.002 and angle_between(np.array(r), np.array(r2)) < 0.1
            if name != name2 or parent != parent2 or not same:
                sys.exit(f"skeletons differ at {name} / {name2}")

    index = {bone[0]: i for i, bone in enumerate(skeleton)}
    nodes = []
    for name, _, translation, rotation in skeleton:
        nodes.append(
            {
                "name": name,
                "translation": [round(float(v), 6) for v in translation],
                "rotation": [round(float(v), 7) for v in rotation],
            }
        )
    for i, (_, parent, _, _) in enumerate(skeleton):
        if parent is not None:
            nodes[index[parent]].setdefault("children", []).append(i)

    available = {a["name"]: (s, a) for s in reversed(sources) for a in s.gltf["animations"]}
    missing = [n for n in names if n not in available]
    if missing:
        sys.exit(f"clips not found in the sources: {', '.join(missing)}")

    writer, animations = Writer(), []
    for name in names:
        source, animation = available[name]
        duration, rotations, pelvis = source.clip(animation)
        rate, keys, rotations, pelvis = choose_rate(duration, rotations, pelvis)
        times, single = writer.times(keys), writer.times(np.zeros(1))
        samplers, channels = [], []

        def add(bone, path, input_accessor, output_accessor):
            channels.append({"sampler": len(samplers), "target": {"node": index[bone], "path": path}})
            samplers.append({"input": input_accessor, "output": output_accessor})

        for bone, _, _, rest in skeleton:
            values = rotations.get(bone)
            if values is None:
                continue
            if angle_between(values, values[:1]).max() < 0.05:
                if angle_between(values[:1], np.array([rest])).max() > 0.05:
                    add(bone, "rotation", single, writer.rotations(values[:1]))
            else:
                add(bone, "rotation", times, writer.rotations(values))
        add("pelvis", "translation", times, writer.translations(pelvis))
        animations.append({"name": name, "samplers": samplers, "channels": channels})
        print(f"{name:26} {duration:5.2f} s  {rate:2} Hz  {len(channels):2} tracks")

    views, blob = [], b""
    for data in writer.streams.values():
        views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(data)})
        blob += data + b"\0" * (-len(data) % 4)
    gltf = {
        "asset": {
            "version": "2.0",
            "generator": "tools/anims/build_clips.py",
            "copyright": "Universal Animation Library 1 and 2 by Quaternius, CC0 1.0",
        },
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "animations": animations,
        "accessors": writer.accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": len(blob)}],
    }
    text = json.dumps(gltf, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    total = 12 + 8 + len(text) + 8 + len(blob)
    return (
        struct.pack("<4sII", b"glTF", 2, total)
        + struct.pack("<I4s", len(text), b"JSON")
        + text
        + struct.pack("<I4s", len(blob), b"BIN\0")
        + blob
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("ual1", help="UAL1_Standard.glb")
    parser.add_argument("ual2", help="Unreal-Godot/UAL2_Standard.glb (the in-place version, not _RM)")
    default = Path(__file__).resolve().parents[2] / "assets/anims/clips.glb"
    parser.add_argument("--out", type=Path, default=default)
    parser.add_argument("--all", action="store_true", help="export every clip, to audition new ones")
    args = parser.parse_args()

    sources = [Source(args.ual1), Source(args.ual2)]
    names = CLIPS
    if args.all:
        names = list(dict.fromkeys(a["name"] for s in sources for a in s.gltf["animations"]))
    data = build(sources, names)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_bytes(data)
    print(f"{args.out}: {len(names)} clips, {len(data) / 1024:.0f} KiB")


if __name__ == "__main__":
    main()
