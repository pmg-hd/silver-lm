"""Adult athletic body fitted to the rig, used as the support surface of the outfit.

Reads the CC0 mesh, target and weight *data* of MakeHuman. Only the parts the outfit leaves visible
are ever exported.
"""

import json
import os

import numpy as np

from .rig import rotation_between

# (target path relative to data/targets, weight)
TARGETS = [
    ("macrodetails/caucasian-female-young", 0.55),
    ("macrodetails/asian-female-young", 0.45),
    ("macrodetails/universal-female-young-averagemuscle-averageweight", 0.35),
    ("macrodetails/universal-female-young-averagemuscle-minweight", 0.25),
    ("macrodetails/universal-female-young-maxmuscle-averageweight", 0.25),
    ("macrodetails/universal-female-young-maxmuscle-minweight", 0.15),
    ("macrodetails/proportions/female-young-averagemuscle-averageweight-idealproportions", 0.8),
    ("breast/female-young-averagemuscle-averageweight-maxcup-maxfirmness", 0.45),
    ("breast/female-young-averagemuscle-averageweight-averagecup-maxfirmness", 0.55),
    ("torso/torso-vshape-incr", 0.25),
    ("stomach/stomach-tone-incr", 0.35),
    ("buttocks/buttocks-volume-incr", 0.15),
]

# MakeHuman weight group -> library bone.
WEIGHT_MAP = {
    "root": "pelvis", "pelvis": "pelvis", "spine05": "pelvis", "spine04": "spine_01",
    "spine03": "spine_02", "spine02": "spine_03", "spine01": "spine_03", "breast": "spine_03",
    "clavicle": "clavicle", "shoulder01": "upperarm", "upperarm01": "upperarm",
    "upperarm02": "upperarm", "lowerarm01": "lowerarm", "lowerarm02": "lowerarm",
    "wrist": "hand", "neck01": "neck_01", "neck02": "neck_01", "neck03": "Head", "head": "Head",
    "upperleg01": "thigh", "upperleg02": "thigh", "lowerleg01": "calf", "lowerleg02": "calf",
    "foot": "foot",
    "finger1-1": "thumb_01", "finger1-2": "thumb_02", "finger1-3": "thumb_03",
}
for _n, _f in ((2, "index"), (3, "middle"), (4, "ring"), (5, "pinky")):
    WEIGHT_MAP[f"metacarpal{_n - 1}"] = "hand"
    for _k in (1, 2, 3):
        WEIGHT_MAP[f"finger{_n}-{_k}"] = f"{_f}_0{_k}"


def _library_bone(group):
    base, _, side = group.partition(".")
    side = {"L": "_l", "R": "_r"}.get(side, "")
    if base.startswith("toe"):
        return "ball" + side
    if base in WEIGHT_MAP:
        name = WEIGHT_MAP[base]
        if name in ("pelvis", "neck_01", "Head") or name.startswith("spine"):
            return name
        return name + side
    return "Head"  # facial groups


class HumanBase:
    def __init__(self, data_dir):
        self.data_dir = data_dir
        verts, faces, groups = [], [], {}
        group = None
        with open(os.path.join(data_dir, "3dobjs/base.obj")) as f:
            for line in f:
                p = line.split()
                if not p:
                    continue
                if p[0] == "v":
                    verts.append([float(x) for x in p[1:4]])
                elif p[0] == "g":
                    group = p[1]
                elif p[0] == "f":
                    idx = [int(x.split("/")[0]) - 1 for x in p[1:]]
                    groups.setdefault(group, []).append(idx)
        self.v = np.array(verts)
        for name, w in TARGETS:
            self.apply(name, w)
        self.joints = {}
        for g, fs in groups.items():
            if g.startswith("joint-"):
                self.joints[g[6:]] = self.v[sorted({i for f in fs for i in f})].mean(0)
        self.faces = np.array(groups["body"])
        self.n_body = int(self.faces.max()) + 1
        self.body_v = self.v[: self.n_body]
        d = json.load(open(os.path.join(data_dir, "rigs/default_weights.mhw")))
        self.raw_weights = d["weights"]

    def apply(self, name, w):
        with open(os.path.join(self.data_dir, "targets", name + ".target")) as f:
            for line in f:
                if line[0] == "#" or not line.strip():
                    continue
                i, x, y, z = line.split()
                self.v[int(i)] += w * np.array([float(x), float(y), float(z)])

    def weights(self, rig):
        """Dense weight matrix over the library bones."""
        w = np.zeros((self.n_body, rig.base_count))
        for g, pairs in self.raw_weights.items():
            j = rig.index[_library_bone(g)]
            a = np.array([p for p in pairs if p[0] < self.n_body])
            if len(a):
                np.add.at(w, (a[:, 0].astype(int), np.full(len(a), j)), a[:, 1])
        return w / np.maximum(w.sum(1, keepdims=True), 1e-9)


def _frame(y, ref):
    y = y / np.linalg.norm(y)
    x = np.cross(y, ref)
    x /= np.linalg.norm(x)
    return np.column_stack([x, y, np.cross(x, y)])


def fit_body(human, rig, posed, girth=None):
    """Moves the human mesh onto the posed rig bone by bone; returns posed vertices and weights.

    `girth[bone]` scales the cross section relative to the global height scale.
    """
    girth = girth or {}
    j = human.joints
    w = human.weights(rig)
    unit = 0.1  # MakeHuman works in decimetres.
    p = lambda n: posed[n][:3, 3]
    v = human.body_v
    out = np.zeros_like(v)
    segs = {}

    def seg(bone, a, b, target_a, target_b, ref_src=None, ref_dst=None, sa=None):
        g = girth.get(bone, girth.get(bone[:-2], 1.0)) * unit
        ta, tb = np.asarray(target_a), np.asarray(target_b)
        ls, lt = np.linalg.norm(b - a), np.linalg.norm(tb - ta)
        axial = lt / ls if sa is None else sa
        if ref_src is None:
            rs = _frame(b - a, np.array([0, 0, 1.0]))
            rt = rotation_between(b - a, tb - ta) @ rs
            # Re-orthogonalised against the target axis by construction.
        else:
            rs, rt = _frame(b - a, ref_src), _frame(tb - ta, ref_dst)
        segs[bone] = (rt @ np.diag([g, axial, g]) @ rs.T, a, ta)

    seg("pelvis", j["pelvis"], j["spine-4"], p("pelvis") + [0, 0.0, 0], p("spine_01"),
        [0, 0, 1.0], [0, 0, 1.0])
    seg("spine_01", j["spine-4"], j["spine-3"], p("spine_01"), p("spine_02"), [0, 0, 1.0], [0, 0, 1.0])
    seg("spine_02", j["spine-3"], j["spine-2"], p("spine_02"), p("spine_03"), [0, 0, 1.0], [0, 0, 1.0])
    seg("spine_03", j["spine-2"], j["neck"], p("spine_03"), p("neck_01"), [0, 0, 1.0], [0, 0, 1.0])
    seg("neck_01", j["neck"], j["head"], p("neck_01"), p("Head"), [0, 0, 1.0], [0, 0, 1.0])
    seg("Head", j["head"], j["head-2"], p("Head"), p("Head") + [0, 0.2, 0.0], [0, 0, 1.0], [0, 0, 1.0])
    for s, sx in (("l", 1), ("r", -1)):
        a = lambda n: j[f"{s}-{n}"]
        seg(f"clavicle_{s}", a("clavicle"), a("shoulder"), p(f"clavicle_{s}"), p(f"upperarm_{s}"),
            [0, 1.0, 0], [0, 1.0, 0])
        # The elbow plane fixes the roll of the arm.
        el_s = np.cross(a("elbow") - a("shoulder"), a("hand") - a("elbow"))
        el_d = np.cross(p(f"lowerarm_{s}") - p(f"upperarm_{s}"), p(f"hand_{s}") - p(f"lowerarm_{s}"))
        seg(f"upperarm_{s}", a("shoulder"), a("elbow"), p(f"upperarm_{s}"), p(f"lowerarm_{s}"), el_s, el_d)
        palm_s = -np.cross(a("finger-2-1") - a("hand"), a("finger-5-1") - a("hand")) * sx
        rot = posed[f"hand_{s}"][:3, :3]
        palm_d = rot[:, 0] * sx  # hand X points to the palm in the library
        seg(f"lowerarm_{s}", a("elbow"), a("hand"), p(f"lowerarm_{s}"), p(f"hand_{s}"),
            palm_s, palm_d)
        kn_s = 0.5 * (a("finger-3-1") + a("finger-4-1"))
        kn_d = 0.5 * (p(f"middle_01_{s}") + p(f"ring_01_{s}"))
        seg(f"hand_{s}", a("hand"), kn_s, p(f"hand_{s}"), kn_d, palm_s, palm_d)
        for k, f in enumerate(("thumb", "index", "middle", "ring", "pinky"), 1):
            for i in (1, 2, 3):
                nxt = f"{f}_0{i + 1}_{s}" if i < 3 else f"{f}_04_leaf_{s}"
                src_a, src_b = a(f"finger-{k}-{i}"), a(f"finger-{k}-{i + 1}")
                seg(f"{f}_0{i}_{s}", src_a, src_b, p(f"{f}_0{i}_{s}"), p(nxt), palm_s, palm_d)
        seg(f"thigh_{s}", a("upper-leg"), a("knee"), p(f"thigh_{s}"), p(f"calf_{s}"), [0, 0, 1.0], [0, 0, 1.0])
        seg(f"calf_{s}", a("knee"), a("ankle"), p(f"calf_{s}"), p(f"foot_{s}"), [0, 0, 1.0], [0, 0, 1.0])
        toe = a("toe-3-1")
        seg(f"foot_{s}", a("ankle"), toe, p(f"foot_{s}"), p(f"ball_{s}"), [0, 1.0, 0], [0, 1.0, 0])
        seg(f"ball_{s}", toe, a("toe-3-4"), p(f"ball_{s}"), p(f"ball_leaf_{s}"), [0, 1.0, 0], [0, 1.0, 0], sa=unit)
    for bone, (m, a, t) in segs.items():
        i = rig.index[bone]
        k = w[:, i] > 0
        out[k] += w[k, i:i + 1] * ((v[k] - a) @ m.T + t)
    return out, w
