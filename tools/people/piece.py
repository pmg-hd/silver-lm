"""Pieces of the wardrobe: parts with weights, shapes and texture charts."""

import numpy as np

import atlas
from figure import BODY_SHAPES, CORRECTIONS, EXPRESSIONS, FACE_SHAPES
from kits import bgeo

REGIONS = ("neck", "chest", "belly", "hips", "upper_arms", "lower_arms", "hands", "thighs", "knees", "calves", "feet")
KINDS = ("skin", "head", "brows", "beard", "hair", "top", "bottom", "dress", "shoes", "over", "hat", "extra")
SHAPES = BODY_SHAPES + FACE_SHAPES + EXPRESSIONS + tuple(CORRECTIONS)
OUTLINE = {"skin": .8, "face": .55, "cloth": .9, "hair": .8, "metal": .7}


class Part(bgeo.Part):
    """Triangle mesh in design pose with one material.

    v, tri      vertices and triangles (counter-clockwise from outside)
    mat         a material of docs/PEOPLE.md, for example "cloth_main"
    uv, chart   pattern in metres and the number of the chart of every vertex; the charts are packed
                into the area of the module and painted by `paint`
    area        uv is already 0..1 inside the area of the module (origin upper left), nothing is packed
    paint       function of the texels, see fabric.py; {"base", "rough", "metal", "height"}
    w           {bone: weights}; taken from the skin below when empty
    morphs      {shape: displacement in design pose}; taken from the skin below when `follow` says so
    follow      "body", "head", "hair" or None: who fills in missing weights and shapes
    outline     width of the ink line, 0..1. `angle`: crease angle of the normals. `n`: own normals
    density     texels per metre relative to the other parts of the module
    attrs       {name: per vertex values}, interpolated and handed to `paint`"""

    def __init__(self, v, tri, mat="cloth_main", uv=None, chart=None, area=False, paint=None, follow="body", outline=None, angle=70.0,
                 density=1.0, attrs=None, n=None, w=None, morphs=None, rgb=None):
        assert mat in atlas.MATERIALS, mat
        super().__init__(v, tri, uv, rgb, mat, angle, OUTLINE[mat.split("_")[0]] if outline is None else outline)
        self.chart = np.zeros(len(self.v), int) if chart is None else np.broadcast_to(np.asarray(chart, int), (len(self.v),)).copy()
        self.area, self.paint, self.follow, self.density = area, paint, follow, density
        self.attrs = {k: np.asarray(a, float) for k, a in (attrs or {}).items()}
        self.n = None if n is None else np.asarray(n, float)
        self.w, self.morphs = dict(w or {}), dict(morphs or {})
        self.twin = None            # part whose texels this one shares
        self.px, self.ppm = None, 1000.0

    def copy(self):
        q = Part(self.v.copy(), self.tri.copy(), self.mat, self.uv.copy(), self.chart, self.area, self.paint, self.follow, self.outline.copy(), self.angle,
                 self.density, {k: a.copy() for k, a in self.attrs.items()}, None if self.n is None else self.n.copy(),
                 {k: a.copy() for k, a in self.w.items()}, {k: a.copy() for k, a in self.morphs.items()}, self.rgb.copy())
        q.twin = self.twin
        return q

    def mirrored(self):
        """The same part on the other side of the body, sharing its texels."""
        q = self.copy()
        q.v[:, 0] *= -1
        q.tri = q.tri[:, ::-1]
        if q.n is not None:
            q.n[:, 0] *= -1
        q.w = {swap_side(b): x for b, x in q.w.items()}
        for d in q.morphs.values():
            d[:, 0] *= -1
        q.twin = self.twin or self
        return q

    def ride(self, host, k=6):
        """Takes weights and shapes from the closest points of another part: buttons on a shirt, a
        buckle on a belt."""
        from scipy.spatial import cKDTree
        d, i = cKDTree(host.v).query(self.v, k=min(k, len(host.v)))
        a = 1 / (d + 1e-3) ** 2
        a /= a.sum(1, keepdims=True)
        self.w = {b: (x[i] * a).sum(1) for b, x in host.w.items()}
        self.morphs = {s: (x[i] * a[..., None]).sum(1) for s, x in host.morphs.items()}
        return self

    def rigid_ride(self, host, at=None):
        """Like `ride`, but the whole part moves as one, with the place of the host next to `at`."""
        at = self.v.mean(0) if at is None else np.asarray(at, float)
        d = np.linalg.norm(host.v - at, axis=1)
        i = np.argsort(d)[:6]
        a = 1 / (d[i] + 1e-3) ** 2
        a /= a.sum()
        self.w = {b: np.full(len(self.v), x[i] @ a) for b, x in host.w.items() if x[i].max() > 0}
        self.morphs = {s: np.broadcast_to(a @ x[i], self.v.shape).copy() for s, x in host.morphs.items()}
        return self


def swap_side(name):
    if name.startswith("spring_coat_"):
        head, strand, link = name.rsplit("_", 2)
        return f"{head}_{7 - int(strand)}_{link}"
    if name.startswith("spring_hair_back_"):
        return name.replace("_a_", "_#_").replace("_c_", "_a_").replace("_#_", "_c_")
    return bgeo.swap_side(name)


def join(parts):
    """One part out of several with the same material, painter and conventions."""
    a = parts[0]
    off, chart, tri, charts = 0, 0, [], []
    for p in parts:
        assert p.mat == a.mat and p.area == a.area
        tri.append(p.tri + off), charts.append(p.chart + chart)
        off, chart = off + len(p.v), chart + int(p.chart.max()) + 1
    cat = lambda f: np.concatenate([f(p) for p in parts])
    fill = lambda name, k, p, shape: getattr(p, name).get(k, np.zeros(shape))
    q = Part(cat(lambda p: p.v), np.vstack(tri), a.mat, cat(lambda p: p.uv), np.concatenate(charts), a.area, a.paint, a.follow, cat(lambda p: p.outline),
             a.angle, a.density, rgb=cat(lambda p: p.rgb), n=cat(lambda p: p.n) if all(p.n is not None for p in parts) else None)
    q.attrs = {k: cat(lambda p: p.attrs.get(k, np.zeros(len(p.v)))) for k in {k for p in parts for k in p.attrs}}
    q.w = {b: cat(lambda p: fill("w", b, p, len(p.v))) for b in {b for p in parts for b in p.w}}
    q.morphs = {s: cat(lambda p: fill("morphs", s, p, (len(p.v), 3))) for s in {s for p in parts for s in p.morphs}}
    return q


class Piece:
    """A named node of the file. `name`: "top:tunic". `hides`: skin regions it covers completely."""

    def __init__(self, name, parts, hides=(), tags=(), forbids=()):
        kind = name.split(":")[0]
        assert kind in KINDS and (":" in name) == (kind != "head"), name
        assert set(hides) <= set(REGIONS), hides
        self.name, self.parts, self.hides, self.tags, self.forbids = name, list(parts), list(hides), list(tags), list(forbids)

    def extras(self):
        return {k: v for k, v in (("hides", self.hides), ("tags", self.tags), ("forbids", self.forbids)) if v}


def complete(fig, part):
    """Fills in the weights and shapes a part did not bring."""
    if part.follow in ("head", "hair"):
        moves = fig.carry_head(part.v) if part.follow == "head" else fig.carry_hair(part.v)
        if not part.w:
            part.rigid("Head")
        part.morphs = {**moves, **part.morphs}
    elif part.follow == "body":
        if not part.w:
            part.w = fig.weights(part.v)
        if not any(s in part.morphs for s in BODY_SHAPES):
            part.morphs = {**fig.carry(part.v), **part.morphs}


def occlusion(parts, reach=.10, rays=24, seed=5):
    """Ambient occlusion of every vertex of a piece by the piece itself."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree
    off, v, t = 0, [], []
    for p in parts:
        v.append(p.v), t.append(p.tri + off)
        off += len(p.v)
    tree = BVHTree.FromPolygons(np.vstack(v).tolist(), np.vstack(t).tolist())
    rng = np.random.default_rng(seed)
    d = bgeo.unit(rng.normal(size=(rays, 3)))
    out = []
    for p in parts:
        n = part_normals(p)
        ao = np.zeros(len(p.v))
        for i, (o, m) in enumerate(zip(p.v, n)):
            dirs = bgeo.unit(d + m * 1.05)
            start = Vector(o + m * .0012)
            hit = 0.0
            for q in dirs:
                h = tree.ray_cast(start, Vector(q), reach)
                if h[0] is not None:
                    hit += 1 - .6 * h[3] / reach
            ao[i] = min(max(1 - hit / rays, 0), 1)
        out.append(ao)
    return out


def part_normals(p):
    """Smooth normals, shared by vertices at the same place (chart seams)."""
    if p.n is not None:
        return p.n
    _, back = np.unique(np.round(p.v / 1e-5).astype(np.int64), axis=0, return_inverse=True)
    back = back.reshape(-1)
    c = np.cross(p.v[p.tri[:, 1]] - p.v[p.tri[:, 0]], p.v[p.tri[:, 2]] - p.v[p.tri[:, 0]])
    n = np.zeros((back.max() + 1, 3))
    for k in range(3):
        np.add.at(n, back[p.tri[:, k]], c)
    return bgeo.unit(n)[back]


class Built:
    """What a module leaves behind for the export: buffers per node and its texture rectangles."""

    def __init__(self, module, pieces, sheets):
        self.module, self.pieces, self.sheets = module, pieces, sheets


def compile_module(fig, module, pieces, images=None, draft=False, log=print):
    """Weights, shapes, texture charts, painting and unposing of all pieces of a module.

    `images`: {atlas: {map: float array 0..1}} for parts with `area` = True."""
    scale = 2 if draft else 1
    parts = [p for q in pieces for p in q.parts]
    for p in parts:
        complete(fig, p)
    sheets = {}
    for kind in {atlas.MATERIALS[p.mat][0] for p in parts} - {None}:
        sheet = sheets[kind] = atlas.Sheet(kind, module, scale)
        mine = [p for p in parts if atlas.MATERIALS[p.mat][0] == kind]
        own = [p for p in mine if not p.area and p.twin is None]
        if own:
            ppm = sheet.layout(own)
            log(f"  {module} {kind}: {ppm / 1000:.2f} texels per mm")
        for p in mine:
            if p.area:
                p.atlas_uv = sheet.to_atlas(p.uv)
            else:
                p.atlas_uv = sheet.to_atlas((p.twin or p).px / [sheet.w, sheet.h])
        for name, image in (images or {}).get(kind, {}).items():
            a = np.asarray(image, np.float32)[::scale, ::scale]
            sheet.maps[name][:a.shape[0], :a.shape[1]] = a
            sheet.mask[:a.shape[0], :a.shape[1]] = True
    for q in pieces:
        own = [p for p in q.parts if p.paint and not p.area and p.twin is None]
        if not own:
            continue
        ao = occlusion(q.parts, rays=8 if draft else 32)
        for p, a in zip(q.parts, ao):
            if any(p is o for o in own):
                sheets[atlas.MATERIALS[p.mat][0]].paint(p, {"pos": p.v, "nrm": part_normals(p), "uv": p.uv, "ao": a, **p.attrs})
    out = []
    for q in pieces:
        chunks = {}
        for p in q.parts:
            chunks.setdefault(p.mat, []).append(_buffers(fig, p))
        out.append({"name": q.name, "extras": q.extras(), "prims": {m: _merge(c) for m, c in chunks.items()}})
        log(f"  {q.name}: {sum(len(c['tri']) for c in out[-1]['prims'].values())} triangles")
    return Built(module, out, {k: ((s.x, s.y, s.w, s.h), s.finish()) for k, s in sheets.items()})


def _buffers(fig, p):
    uv = getattr(p, "atlas_uv", None)
    q = p.copy()
    q.uv = np.zeros((len(p.v), 2)) if uv is None else uv
    c = bgeo.finalize(q)
    v, n, joints, weights, morphs = fig.unpose(c["v"], c["n"], c["w"], {s: d for s, d in c["morphs"].items()})
    return {"v": v, "n": n, "uv": c["uv"], "rgba": np.column_stack([c["rgb"], np.clip(c["outline"], 0, 1)]), "joints": joints, "weights": weights,
            "tri": c["tri"], "morphs": morphs}


def _merge(chunks):
    off = np.cumsum([0] + [len(c["v"]) for c in chunks])
    out = {k: np.concatenate([c[k] for c in chunks]) for k in ("v", "n", "uv", "rgba", "joints", "weights")}
    out["tri"] = np.concatenate([c["tri"] + o for c, o in zip(chunks, off)])
    names = [s for s in SHAPES if any(s in c["morphs"] for c in chunks)]
    out["morphs"] = {s: np.concatenate([c["morphs"].get(s, np.zeros_like(c["v"])) for c in chunks]) for s in names}
    return out
