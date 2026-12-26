"""Turns parts into exportable meshes: normals, triangles, atlas packing, baking and skinning.

Runs inside Blender: its UV packer and Cycles (ambient occlusion) are the only features used.
"""

import hashlib
import os
import time

import bpy
import numpy as np
from mathutils import Vector
from mathutils.geometry import tessellate_polygon

from . import paint
from .glb import Writer

# region family -> (material kind, outline width multiplier)
FAMILIES = {
    "stone": ("stone", 1.0), "broken": ("stone", 1.0), "groove": ("stone", 1.0), "pale": ("stone", 1.0),
    "bare": ("stone", 1.0),
    "silver": ("metal", 0.55), "dark": ("metal", 0.55), "gold": ("metal", 0.45), "steel": ("metal", 0.7),
    "copper": ("metal", 0.5), "black": ("metal", 0.7), "leather": ("metal", 0.5),
    "crystal": ("crystal", 0.0), "glow": ("emissive", 0.0),
}


def log(*text):
    print("[machines]", *text, flush=True)


def outline_width(part, family):
    """Outline width of a face, for the alpha of its vertices. Lines are at least a pixel wide on screen,
    so if every rivet and trim had its own, a distant figure would drown in ink. Stone keeps its full
    value: the environment shading of the engine reads the same alpha as baked light."""
    kind, width = FAMILIES[family]
    if kind != "metal":
        return width
    extent = np.linalg.norm(part.v.max(0) - part.v.min(0))
    return width * float(np.clip((extent - 0.10) / 0.32, 0, 1))


def corner_normals(part):
    """Area and angle weighted normals, split where faces meet at more than `part.smooth`."""
    key = np.rint(part.v * 20000).astype(np.int64)
    _, weld = np.unique(key, axis=0, return_inverse=True)
    weld = weld.reshape(-1)
    fn, area, angles = [], [], []
    around = {}
    for k, f in enumerate(part.faces):
        p = part.v[list(f)]
        n = np.zeros(3)
        for a in range(1, len(p) - 1):
            n += np.cross(p[a] - p[0], p[a + 1] - p[0])
        size = np.linalg.norm(n)
        fn.append(n / size if size > 1e-14 else np.zeros(3))
        area.append(size)
        e1 = np.roll(p, -1, 0) - p
        e2 = np.roll(p, 1, 0) - p
        c = (e1 * e2).sum(1) / np.maximum(np.linalg.norm(e1, axis=1) * np.linalg.norm(e2, axis=1), 1e-14)
        angles.append(np.arccos(np.clip(c, -1, 1)))
        for c_i, i in enumerate(f):
            around.setdefault(weld[i], []).append((k, c_i))
    fn = np.array(fn)
    limit = np.cos(np.radians(part.smooth))
    out = [np.zeros((len(f), 3)) for f in part.faces]
    for users in around.values():
        ids = np.array([k for k, _ in users])
        normals = fn[ids]
        w = np.array([area[k] * angles[k][c] for k, c in users])
        near = normals @ normals.T >= limit
        summed = near @ (normals * w[:, None])
        size = np.linalg.norm(summed, axis=1, keepdims=True)
        summed = np.where(size > 1e-14, summed / np.maximum(size, 1e-14), normals)
        for (k, c), n in zip(users, summed):
            out[k][c] = n
    return out, fn, np.array(area)


def triangulate(points):
    k = len(points)
    if k == 3:
        return [(0, 1, 2)]
    if k == 4:
        a = np.linalg.norm(points[0] - points[2])
        b = np.linalg.norm(points[1] - points[3])
        return [(0, 1, 2), (0, 2, 3)] if a <= b else [(0, 1, 3), (1, 2, 3)]
    tris = tessellate_polygon([[Vector(p) for p in points]])
    n = np.zeros(3)
    for a, b in zip(points, np.roll(points, -1, 0)):
        n += np.cross(a, b)
    out = []
    for t in tris:
        p, q, r = (points[i] for i in t)
        out.append(tuple(t) if np.cross(q - p, r - p) @ n >= 0 else tuple(reversed(t)))
    return out


class Model:
    """A set of parts sharing one atlas per material kind."""

    def __init__(self, name, design=None, sizes=None, look=None):
        self.name = name
        self.design = design
        self.parts = []
        self.sizes = {"stone": 1024, "metal": 1024, **(sizes or {})}
        self.look = look or {}
        self.nodes = {}         # rigid models: node name -> origin
        self.node = None

    def begin(self, node, origin=(0.0, 0.0, 0.0)):
        """Rigid models: parts added from now on belong to `node`. They are placed in the space of
        the whole model and written relative to `origin`."""
        self.nodes[node] = np.array(origin, float)
        self.node = node
        return self

    def add(self, part, bones=None, frame=None, mirror=False):
        if frame is not None:
            part.transform(frame)
        if bones is not None:
            part.bones = {bones: 1.0} if isinstance(bones, str) else dict(bones)
        added = [part, part.mirrored()] if mirror else [part]
        for p in added:
            p.node = self.node
        self.parts += added
        return part

    # --- mesh -----------------------------------------------------------------------------------

    def finish(self):
        for part in self.parts:
            part.normals, part.flat, area = corner_normals(part)
            keep = [k for k in range(len(part.faces)) if area[k] > 1e-9]
            part.live = keep
            part.tris = {k: triangulate(part.v[list(part.faces[k])]) for k in keep}
            part.atlas = [None] * len(part.faces)
        self.triangles = sum(len(t) for p in self.parts for t in p.tris.values())
        log(self.name, "triangles", self.triangles)

    def kind(self, region):
        return FAMILIES[region.split(":")[0]][0]

    def faces_of(self, kind, unique):
        for part in self.parts:
            if (part.shared is None) == unique:
                for k in part.live:
                    if self.kind(part.region[k]) == kind:
                        yield part, k

    def pack(self, kind):
        """Packs the charts of one material kind with Blender's packer."""
        faces = list(self.faces_of(kind, True))
        if not faces:
            return False
        verts, polys, uvs = [], [], []
        seen = {}
        for part, k in faces:
            loop = []
            for i in part.faces[k]:
                key = (id(part), i)
                if key not in seen:
                    seen[key] = len(verts)
                    verts.append(part.v[i])
                loop.append(seen[key])
            if len(set(loop)) < 3:
                loop = loop
            polys.append(loop)
            uvs.append(part.uv[k] * part.density[k])
        mesh = bpy.data.meshes.new("pack")
        mesh.from_pydata([tuple(v) for v in verts], [], polys)
        layer = mesh.uv_layers.new(name="uv")
        layer.data.foreach_set("uv", np.concatenate(uvs).astype("f4").reshape(-1))
        ob = bpy.data.objects.new("pack", mesh)
        bpy.context.scene.collection.objects.link(ob)
        bpy.ops.object.select_all(action="DESELECT")
        bpy.context.view_layer.objects.active = ob
        ob.select_set(True)
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.select_all(action="SELECT")
        bpy.ops.uv.pack_islands(rotate=True, scale=True, margin_method="FRACTION", margin=3.0 / self.sizes[kind],
                                shape_method="CONCAVE")
        bpy.ops.object.mode_set(mode="OBJECT")
        out = np.zeros(len(mesh.loops) * 2, "f4")
        mesh.uv_layers[0].data.foreach_get("uv", out)
        out = out.reshape(-1, 2).astype(float)
        at = 0
        for part, k in faces:
            n = len(part.faces[k])
            part.atlas[k] = out[at:at + n]
            at += n
        for part, k in self.faces_of(kind, False):
            part.atlas[k] = part.shared.atlas[k][::-1]
        bpy.data.objects.remove(ob)
        bpy.data.meshes.remove(mesh)
        return True

    # --- textures -------------------------------------------------------------------------------

    def raster(self, kind, size):
        """Rasterises the atlas: position, normal, pattern coordinates, region and texel size."""
        ids = {}
        data = {
            "pos": np.zeros((size, size, 3), "f4"), "nrm": np.zeros((size, size, 3), "f4"),
            "pat": np.zeros((size, size, 2), "f4"), "region": np.full((size, size), -1, "i2"),
            "texel": np.ones((size, size), "f4"),
        }
        for part, k in self.faces_of(kind, True):
            name = part.region[k]
            rid = ids.setdefault(name, len(ids))
            f = part.faces[k]
            uv = part.atlas[k] * [size, -size] + [0, size]
            pat = part.pat[k] if part.pat[k] is not None else np.full((len(f), 2), 1e3)
            p, n = part.v[list(f)], part.normals[k]
            for t in part.tris[k]:
                t = list(t)
                a, b, c = uv[t]
                det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
                if abs(det) < 1e-9:
                    continue
                lo = np.maximum(np.floor(np.min(uv[t], 0) - 1), 0).astype(int)
                hi = np.minimum(np.ceil(np.max(uv[t], 0) + 1), size).astype(int)
                if np.any(hi <= lo):
                    continue
                x = np.arange(lo[0], hi[0]) + 0.5
                y = (np.arange(lo[1], hi[1]) + 0.5)[:, None]
                wb = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / det
                wc = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / det
                wa = 1 - wb - wc
                e = 0.02
                hit = (wa >= -e) & (wb >= -e) & (wc >= -e)
                if not hit.any():
                    continue
                w = np.stack([wa[hit], wb[hit], wc[hit]], -1)
                s = np.s_[lo[1]:hi[1], lo[0]:hi[0]]
                data["pos"][s][hit] = w @ p[t]
                data["nrm"][s][hit] = w @ n[t]
                data["pat"][s][hit] = w @ pat[t]
                data["region"][s][hit] = rid
                world = np.linalg.norm(np.cross(p[t[1]] - p[t[0]], p[t[2]] - p[t[0]]))
                data["texel"][s][hit] = np.sqrt(world / abs(det))
        data["names"] = list(ids)
        return data

    def occlusion(self, kind, size, samples, cache):
        """Cycles bake: r = wide occlusion, g = tight crevices, b = convex edges."""
        faces = list(self.faces_of(kind, True))
        others = [(p, k) for p in self.parts for k in p.live if not (p.shared is None and self.kind(p.region[k]) == kind)]
        digest = hashlib.sha1()
        for part, k in faces:
            digest.update(part.v[list(part.faces[k])].astype("f4").tobytes())
            digest.update(part.atlas[k].astype("f4").tobytes())
        digest.update(np.array([p.v[list(p.faces[k])].sum() for p, k in others]).astype("f4").tobytes())
        digest.update(f"{size} {samples}".encode())
        path = os.path.join(cache, f"ao_{self.name}_{kind}_{digest.hexdigest()[:16]}.npy")
        if os.path.exists(path):
            return np.load(path)
        started = time.time()
        height = max(p.v[:, 1].max() for p in self.parts) - min(p.v[:, 1].min() for p in self.parts)
        image = bpy.data.images.new("ao", size, size, float_buffer=True)
        material = bpy.data.materials.new("ao")
        material.use_nodes = True
        nodes, links = material.node_tree.nodes, material.node_tree.links
        nodes.clear()
        out = nodes.new("ShaderNodeOutputMaterial")
        emit = nodes.new("ShaderNodeEmission")
        rgb = nodes.new("ShaderNodeCombineColor")
        links.new(rgb.outputs[0], emit.inputs[0])
        links.new(emit.outputs[0], out.inputs[0])
        wide = self.look.get("ao", 0.10 * max(height, 0.5))
        for channel, (distance, inside) in enumerate(((wide, False), (0.016, False), (0.012, True))):
            ao = nodes.new("ShaderNodeAmbientOcclusion")
            ao.samples = 1
            ao.inside = inside
            ao.inputs["Distance"].default_value = distance
            links.new(ao.outputs["AO"], rgb.inputs[channel])
        tex = nodes.new("ShaderNodeTexImage")
        tex.image = image
        nodes.active = tex

        def mesh_object(items, name, with_uv):
            verts, polys, uvs = [], [], []
            for part, k in items:
                for t in part.tris[k]:
                    polys.append(tuple(range(len(verts), len(verts) + 3)))
                    for i in t:
                        verts.append(tuple(part.v[part.faces[k][i]]))
                        if with_uv:
                            uvs.append(part.atlas[k][i])
            mesh = bpy.data.meshes.new(name)
            mesh.from_pydata(verts, [], polys)
            if with_uv:
                mesh.uv_layers.new(name="uv").data.foreach_set("uv", np.array(uvs, "f4").reshape(-1))
            mesh.materials.append(material)
            ob = bpy.data.objects.new(name, mesh)
            bpy.context.scene.collection.objects.link(ob)
            return ob

        target = mesh_object(faces, "target", True)
        extra = mesh_object(others, "extra", False) if others else None
        scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        scene.render.threads_mode = "FIXED"
        scene.render.threads = 2
        scene.cycles.samples = samples
        scene.cycles.use_denoising = False
        bpy.ops.object.select_all(action="DESELECT")
        target.select_set(True)
        bpy.context.view_layer.objects.active = target
        bpy.ops.object.bake(type="EMIT", margin=2, use_clear=True)
        pixels = np.empty(size * size * 4, "f4")
        image.pixels.foreach_get(pixels)
        result = pixels.reshape(size, size, 4)[::-1, :, :3].copy()
        for ob in (target, extra):
            if ob:
                bpy.data.objects.remove(ob)
        bpy.data.images.remove(image)
        bpy.data.materials.remove(material)
        np.save(path, result)
        log(self.name, kind, f"occlusion baked in {time.time() - started:.0f} s")
        return result

    def textures(self, draft, cache):
        """Packs, bakes and paints. Returns {kind: {"base": array, "normal": array, "orm": array}}."""
        out = {}
        for kind in ("stone", "metal"):
            if not self.pack(kind):
                continue
            size = self.sizes[kind]
            started = time.time()
            data = self.raster(kind, size if draft else size * 2)
            covered = (data["region"] >= 0).mean()
            texel = np.median(data["texel"][data["region"] >= 0]) * (1 if draft else 2)
            log(self.name, kind, f"atlas {covered * 100:.0f}% used, {texel * 1000:.2f} mm per texel,",
                f"raster {time.time() - started:.0f} s")
            ao = self.occlusion(kind, size, 10 if draft else 48, cache)
            started = time.time()
            out[kind] = paint.synthesize(data, ao, size, self.look)
            log(self.name, kind, f"painted in {time.time() - started:.0f} s")
        return out

    # --- export ---------------------------------------------------------------------------------

    def primitives(self, joints=None, node=None):
        """Per material vertex buffers. With `joints` (name -> index) the mesh is taken from the
        design pose to the bind pose and gets skin influences."""
        groups = {}
        for part in self.parts:
            if part.node != node:
                continue
            rows = None
            if joints is not None:
                items = sorted(part.bones.items(), key=lambda x: -x[1])
                total = sum(w for _, w in items)
                blend = sum(self.design.skin[b] * (w / total) for b, w in items)
                back = np.linalg.inv(blend)
                v = part.v @ back[:3, :3].T + back[:3, 3]
                normal_matrix = blend[:3, :3].T
                j = [joints[b] for b, _ in items] + [0] * (4 - len(items))
                w = [w / total for _, w in items] + [0.0] * (4 - len(items))
                rows = (j, w)
            else:
                v, normal_matrix = part.v - self.nodes[node], np.eye(3)
            for k in part.live:
                family = part.region[k].split(":")[0]
                kind = FAMILIES[family][0]
                name = {"crystal": "crystal_core", "emissive": "emissive_aether"}.get(kind, f"{kind}_{self.name}")
                name = self.look.get(name, name)
                g = groups.setdefault(name, {"rows": {}, "tri": [], "v": [], "n": [], "uv": [], "rgba": [],
                                             "joints": [], "weights": []})
                f = part.faces[k]
                uv = part.atlas[k] if part.atlas[k] is not None else np.zeros((len(f), 2))
                outline = outline_width(part, family) if joints is not None else 1.0
                ids = []
                for c, i in enumerate(f):
                    n = normal_matrix @ part.normals[k][c]
                    n = n / max(np.linalg.norm(n), 1e-12)
                    t = (uv[c][0], 1 - uv[c][1])
                    key = (id(part), i, tuple(np.rint(n * 500).astype(int)), round(t[0], 5), round(t[1], 5))
                    index = g["rows"].get(key)
                    if index is None:
                        index = g["rows"][key] = len(g["v"])
                        g["v"].append(v[i])
                        g["n"].append(n)
                        g["uv"].append(t)
                        g["rgba"].append((1.0, 1.0, 1.0, outline))
                        if rows:
                            g["joints"].append(rows[0])
                            g["weights"].append(rows[1])
                    ids.append(index)
                g["tri"] += [[ids[a], ids[b], ids[c]] for a, b, c in part.tris[k]]
        for g in groups.values():
            del g["rows"]
            if joints is None:
                del g["joints"], g["weights"]
            for name in g:
                g[name] = np.array(g[name])
        return dict(sorted(groups.items()))


# --- files ---------------------------------------------------------------------------------------

EMISSIVE = {
    "crystal_core": ((0.42, 0.86, 1.0), (0.10, 0.62, 1.0), 2.2, 0.12),
    "emissive_aether": ((0.02, 0.05, 0.07), (0.16, 0.80, 1.0), 4.0, 0.5),
    "crystal_ember": ((1.0, 0.24, 0.16), (1.0, 0.08, 0.04), 2.4, 0.12),
    "emissive_ember": ((0.07, 0.02, 0.02), (1.0, 0.13, 0.06), 4.0, 0.5),
}


def add_materials(writer, model, names, maps):
    index = {}
    for name in names:
        kind = name.split("_")[0]
        if name in EMISSIVE:
            base, glow, strength, rough = EMISSIVE[name]
            index[name] = writer.add("materials", {
                "name": name,
                "pbrMetallicRoughness": {"baseColorFactor": [*base, 1.0], "metallicFactor": 0.0, "roughnessFactor": rough},
                "emissiveFactor": list(glow),
                "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": strength}},
            })
            used = writer.g.setdefault("extensionsUsed", [])
            if "KHR_materials_emissive_strength" not in used:
                used.append("KHR_materials_emissive_strength")
            continue
        textures = {key: writer.texture(f"{model.name}_{kind}_{key}", *paint.encode(image, key))
                    for key, image in maps[kind].items()}
        index[name] = writer.add("materials", {
            "name": name,
            "pbrMetallicRoughness": {
                "baseColorTexture": {"index": textures["base"]},
                "metallicRoughnessTexture": {"index": textures["orm"]},
                "metallicFactor": 1.0, "roughnessFactor": 1.0,
            },
            "normalTexture": {"index": textures["normal"]},
            "occlusionTexture": {"index": textures["orm"]},
        })
    return index


def write_character(path, model, draft, cache):
    model.finish()
    maps = model.textures(draft, cache)
    writer = Writer()
    rig = model.design.rig
    joints = {b.name: i for i, b in enumerate(rig.bones)}
    for b in rig.bones:
        q = b.quat / np.linalg.norm(b.quat)
        writer.add("nodes", {"name": b.name, "translation": [float(x) for x in b.offset],
                             "rotation": [float(x) for x in q]})
    for i, b in enumerate(rig.bones):
        if b.parent is not None:
            writer.g["nodes"][joints[b.parent]].setdefault("children", []).append(i)
    inverse = np.array([np.linalg.inv(rig.bind[b.name]).T.reshape(-1) for b in rig.bones])
    writer.add("skins", {"name": model.name, "joints": list(range(len(rig.bones))), "skeleton": 0,
                         "inverseBindMatrices": writer.accessor(inverse, 5126, "MAT4")})
    groups = model.primitives(joints)
    materials = add_materials(writer, model, groups, maps)
    writer.add("meshes", {"name": model.name, "primitives": [writer.primitive(g, materials[n]) for n, g in groups.items()]})
    mesh_node = writer.add("nodes", {"name": f"{model.name}_mesh", "mesh": 0, "skin": 0})
    writer.g["scenes"][0]["nodes"] = [0, mesh_node]
    save(writer, path)


def write_rigid(path, models, draft, cache):
    """One top level node per `begin()` of every model."""
    writer = Writer()
    for model in models:
        model.finish()
        maps = model.textures(draft, cache)
        groups = {node: model.primitives(node=node) for node in model.nodes}
        materials = add_materials(writer, model, sorted({n for g in groups.values() for n in g}), maps)
        for node, origin in model.nodes.items():
            primitives = [writer.primitive(g, materials[n]) for n, g in groups[node].items()]
            item = {"name": node, "mesh": writer.add("meshes", {"name": node, "primitives": primitives})}
            if np.any(origin):
                item["translation"] = [float(x) for x in origin]
            writer.g["scenes"][0]["nodes"].append(writer.add("nodes", item))
    save(writer, path)


def save(writer, path):
    os.makedirs(os.path.dirname(os.path.abspath(path)), exist_ok=True)
    temporary = f"{path}.tmp"
    writer.save(temporary)
    os.replace(temporary, path)
    log("wrote", path, f"{os.path.getsize(path) / 1e6:.2f} MB")
