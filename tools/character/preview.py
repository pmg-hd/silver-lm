"""Toon preview renders of the exported characters (Cycles CPU, unlit shading networks).

blender -b -P preview.py -- <model.glb> <out_prefix> [--views front,side] [--clip lib.glb:Name:0.5]
"""

import argparse
import math
import sys

import bmesh
import bpy
from mathutils import Matrix, Quaternion, Vector

VIEWS = {  # yaw in degrees (0 = front), target height, orthographic height, pitch
    "front": (0, 0.88, 1.86, 0), "q": (35, 0.88, 1.86, 0), "side": (90, 0.88, 1.86, 0),
    "back": (180, 0.88, 1.86, 0), "q2": (-35, 0.88, 1.86, 0), "qb": (145, 0.88, 1.86, 0),
    "side_r": (-90, 0.88, 1.86, 0),
    "face": (0, 1.575, 0.36, 0), "face_q": (38, 1.575, 0.36, 0), "face_side": (90, 1.575, 0.36, 0),
    "face_back": (180, 1.575, 0.40, 0), "face_up": (-20, 1.56, 0.36, -25), "face_top": (0, 1.60, 0.40, 55),
    "face_col": (14, 1.575, 0.38, 4),
    "torso": (0, 1.27, 0.50, 0), "torso_q": (40, 1.27, 0.50, 0), "torso_side": (90, 1.27, 0.50, 0),
    "torso_back": (180, 1.27, 0.55, 0),
    "hips": (0, 0.90, 0.46, 0), "hips_q": (45, 0.90, 0.50, 0), "hips_side": (90, 0.90, 0.55, 0),
    "hips_back": (180, 0.90, 0.55, 0),
    "knees": (0, 0.52, 0.50, 0), "knees_side": (90, 0.52, 0.50, 0), "feet": (0, 0.14, 0.42, 0), "feet_side": (90, 0.14, 0.42, 0),
    "feet_q": (40, 0.14, 0.42, 12),
}


def parse():
    a = argparse.ArgumentParser()
    a.add_argument("glb")
    a.add_argument("out")
    a.add_argument("--views", default="front")
    a.add_argument("--size", default="720x960")
    a.add_argument("--clip", default="")
    a.add_argument("--pose", default="design", choices=["design", "bind", "concept"])
    a.add_argument("--morph", default="", help="facial shapes as name=weight, comma separated")
    a.add_argument("--spp", type=int, default=6)
    a.add_argument("--focus", default="", help="x,y,z,height override of the framing (glTF space)")
    a.add_argument("--ao", action="store_true")
    a.add_argument("--no-outline", action="store_true")
    a.add_argument("--hide", default="")
    a.add_argument("--light", default="-0.45,0.75,0.65")
    return a.parse_args(sys.argv[sys.argv.index("--") + 1:])


def toon_material(mat, light, ao):
    """Rebuilds the material as an emission network that mimics the in-game shading models."""
    nt = mat.node_tree
    N, L = nt.nodes, nt.links
    bsdf = next((n for n in N if n.type == "BSDF_PRINCIPLED"), None)
    if bsdf is None:
        return

    def src(name):
        s = bsdf.inputs[name]
        if s.is_linked:
            return s.links[0].from_socket
        return tuple(s.default_value) if hasattr(s.default_value, "__len__") else s.default_value

    def feed(sock, value):
        if isinstance(value, bpy.types.NodeSocket):
            L.new(value, sock)
        else:
            sock.default_value = value

    def math_node(op, a, b=None):
        n = N.new("ShaderNodeMath")
        n.operation = op
        feed(n.inputs[0], a)
        if b is not None:
            feed(n.inputs[1], b)
        return n.outputs[0]

    def vec(op, a, b=None, out=0):
        n = N.new("ShaderNodeVectorMath")
        n.operation = op
        feed(n.inputs[0], a)
        if b is not None:
            feed(n.inputs[1], b)
        return n.outputs[out]

    def mix(a, b, f, blend="MIX"):
        n = N.new("ShaderNodeMix")
        n.data_type = "RGBA"
        n.blend_type = blend
        feed(n.inputs[0], f)
        feed(n.inputs[6], a)
        feed(n.inputs[7], b)
        return n.outputs[2]

    def ramp(f, stops, interp="LINEAR"):
        n = N.new("ShaderNodeValToRGB")
        n.color_ramp.interpolation = interp
        e = n.color_ramp.elements
        while len(e) < len(stops):
            e.new(0.5)
        for el, (p, c) in zip(e, stops):
            el.position = p
            el.color = (*c, 1)
        feed(n.inputs[0], f)
        return n.outputs[0]

    base = src("Base Color")
    if bsdf.inputs["Normal"].is_linked:
        normal = bsdf.inputs["Normal"].links[0].from_socket
    else:
        normal = N.new("ShaderNodeNewGeometry").outputs["Normal"]
    geo = N.new("ShaderNodeNewGeometry")
    ndl = vec("DOT_PRODUCT", normal, light, 1)
    half = math_node("ADD", math_node("MULTIPLY", ndl, 0.5), 0.5)
    kind = mat.name.split("_")[0]
    if kind == "metal":
        inc = geo.outputs["Incoming"]
        nv = vec("DOT_PRODUCT", normal, inc, 1)
        two = N.new("ShaderNodeVectorMath")
        two.operation = "SCALE"
        L.new(normal, two.inputs[0])
        L.new(math_node("MULTIPLY", nv, 2.0), two.inputs["Scale"])
        refl = vec("SUBTRACT", two.outputs[0], inc)
        up = vec("DOT_PRODUCT", refl, (light[0] * 0.35, light[1] * 0.35, light[2]), 1)
        env = ramp(math_node("ADD", math_node("MULTIPLY", up, 0.5), 0.5),
                   [(0.0, (0.16, 0.17, 0.21)), (0.36, (0.30, 0.32, 0.38)), (0.5, (0.52, 0.56, 0.64)),
                    (0.62, (0.95, 0.98, 1.05)), (0.75, (0.72, 0.79, 0.92)), (0.95, (1.5, 1.5, 1.5))])
        diff = ramp(half, [(0.0, (0.55, 0.57, 0.64)), (0.5, (0.72, 0.74, 0.80)), (0.56, (1, 1, 1))])
        color = mix(mix(base, env, 1.0, "MULTIPLY"), mix(base, diff, 1.0, "MULTIPLY"), 0.45)
    elif kind == "crystal":
        fr = N.new("ShaderNodeLayerWeight")
        fr.inputs[0].default_value = 0.35
        color = mix(mix(base, ramp(half, [(0.2, (0.55, 0.55, 0.6)), (0.95, (1.7, 1.7, 1.7))]), 1.0, "MULTIPLY"),
                    (0.7, 0.95, 1, 1), math_node("MULTIPLY", fr.outputs["Facing"], 0.5))
    elif kind == "emissive":
        color = base
    else:
        shade = {"skin": (0.80, 0.60, 0.56), "face": (0.86, 0.70, 0.66), "hair": (0.70, 0.69, 0.83),
                 "cloth": (0.62, 0.64, 0.76)}.get(kind, (0.7, 0.7, 0.75))
        edge = {"face": 0.40, "hair": 0.47}.get(kind, 0.5)
        if mat.name in ("face_eye", "face_line"):
            color = base
        else:
            color = mix(base, ramp(half, [(edge - 0.02, shade), (edge + 0.03, (1, 1, 1))]), 1.0, "MULTIPLY")
    if ao and kind not in ("crystal", "emissive") and mat.name not in ("face_eye", "face_line"):
        a = N.new("ShaderNodeAmbientOcclusion")
        a.samples = 2
        a.inputs["Distance"].default_value = 0.05
        color = mix(color, ramp(a.outputs["AO"], [(0.35, (0.55, 0.52, 0.60)), (0.85, (1, 1, 1))]), 0.8, "MULTIPLY")
    out = next(n for n in N if n.type == "OUTPUT_MATERIAL")
    em = N.new("ShaderNodeEmission")
    feed(em.inputs[0], color)
    L.new(em.outputs[0], out.inputs[0])


def outline_material():
    m = bpy.data.materials.new("outline")
    m.use_nodes = True
    N, L = m.node_tree.nodes, m.node_tree.links
    N.clear()
    out = N.new("ShaderNodeOutputMaterial")
    em = N.new("ShaderNodeEmission")
    em.inputs[0].default_value = (0.035, 0.03, 0.05, 1)
    tr = N.new("ShaderNodeBsdfTransparent")
    mx = N.new("ShaderNodeMixShader")
    g = N.new("ShaderNodeNewGeometry")
    L.new(g.outputs["Backfacing"], mx.inputs[0])
    L.new(tr.outputs[0], mx.inputs[1])
    L.new(em.outputs[0], mx.inputs[2])
    L.new(mx.outputs[0], out.inputs[0])
    return m


def add_outline(ob, width=0.0013):
    """Inverted hull like the engine's: vertices pushed along the normal, only back faces drawn."""
    hull = ob.copy()
    hull.data = ob.data.copy()
    bpy.context.scene.collection.objects.link(hull)
    hull.data.materials.clear()
    hull.data.materials.append(outline_material())
    ws = [1.0] * len(hull.data.vertices)
    if ob.data.color_attributes:
        col = ob.data.color_attributes[0]
        if col.domain == "POINT":
            ws = [c.color[3] for c in col.data]
        else:
            for lp, c in zip(ob.data.loops, col.data):
                ws[lp.vertex_index] = c.color[3]
    vg = hull.vertex_groups.new(name="outline_width")
    for q in range(1, 21):
        ids = [i for i, x in enumerate(ws) if round(x * 20) == q]
        if ids:
            vg.add(ids, q / 20, "REPLACE")
    if min(ws) < 0.02:
        bm = bmesh.new()
        bm.from_mesh(hull.data)
        bm.verts.ensure_lookup_table()
        gone = [f for f in bm.faces if all(ws[v.index] < 0.02 for v in f.verts)]
        bmesh.ops.delete(bm, geom=gone, context="FACES")
        bm.to_mesh(hull.data)
        bm.free()
    md = hull.modifiers.new("hull", "DISPLACE")
    md.strength = width
    md.mid_level = 0.0
    md.vertex_group = "outline_width"


C = Matrix(((1, 0, 0), (0, 0, -1), (0, 1, 0)))  # glTF to Blender axes


def design_pose(arm):
    s = math.radians
    rz, ry = Vector((0, 0, 1)), Vector((0, 1, 0))
    for side, k in (("l", 1), ("r", -1)):
        for bone, ax, ang in ((f"clavicle_{side}", rz, -k * s(4)), (f"upperarm_{side}", rz, -k * s(64)),
                              (f"lowerarm_{side}", ry, -k * s(10)), (f"thigh_{side}", rz, k * s(3.2)),
                              (f"foot_{side}", rz, -k * s(3.2))):
            pb = arm.pose.bones.get(bone)
            if not pb:
                continue
            q = Matrix.Rotation(ang, 3, C @ ax)
            r = pb.bone.matrix_local.to_3x3()
            pb.rotation_mode = "QUATERNION"
            pb.rotation_quaternion = (r.inverted() @ q @ r).to_quaternion()


def main():
    o = parse()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=o.glb)
    arm = next((x for x in bpy.data.objects if x.type == "ARMATURE"), None)
    meshes = [x for x in bpy.data.objects if x.type == "MESH" and (arm is None or x.parent == arm)]
    for x in list(bpy.data.objects):
        if x.type == "MESH" and x not in meshes:
            bpy.data.objects.remove(x)
    scene = bpy.context.scene
    if arm:
        if o.clip:
            lib, name, t = o.clip.rsplit(":", 2)
            before = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=lib)
            act = bpy.data.actions.get(name) or next(a for a in bpy.data.actions if a.name.startswith(name))
            for x in set(bpy.data.objects) - before:
                bpy.data.objects.remove(x)
            # Bone lengths belong to the character: only the hips keep their translation.
            for fc in [f for f in act.fcurves if f.data_path.endswith("location") and '"pelvis"' not in f.data_path]:
                act.fcurves.remove(fc)
            arm.animation_data_create()
            for tr in list(arm.animation_data.nla_tracks):
                arm.animation_data.nla_tracks.remove(tr)
            arm.animation_data.action = act
            a, b = act.frame_range
            scene.frame_set(int(a + (b - a) * float(t)))
        elif o.pose == "design":
            design_pose(arm)
    light = Vector([float(x) for x in o.light.split(",")]).normalized()
    lb = C @ light
    for ob in meshes:
        for kv in filter(None, o.morph.split(",")) if ob.data.shape_keys else ():
            k, v = kv.split("=")
            ob.data.shape_keys.key_blocks[k].value = float(v)
        for slot in ob.material_slots:
            toon_material(slot.material, tuple(lb), o.ao)
            if slot.material.name in o.hide.split(","):
                slot.material.node_tree.links.clear()
        if not o.no_outline:
            add_outline(ob)
    w, h = (int(x) for x in o.size.split("x"))
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = o.spp
    scene.cycles.use_denoising = False
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.max_bounces = 0
    scene.cycles.transparent_max_bounces = 16
    scene.render.threads_mode = "FIXED"
    scene.render.threads = 3
    scene.render.resolution_x, scene.render.resolution_y = w, h
    scene.view_settings.view_transform = "Standard"
    scene.world = bpy.data.worlds.new("w")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (1, 1, 1, 1)
    scene.render.use_persistent_data = True
    cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
    scene.collection.objects.link(cam)
    scene.camera = cam
    cam.data.type = "ORTHO"
    for v in o.views.split(","):
        yaw, ty, hgt, pitch = VIEWS[v]
        tx, tz = 0.0, 0.0
        if o.focus:
            tx, ty, tz, hgt = (float(x) for x in o.focus.split(","))
        cam.data.ortho_scale = hgt * max(1.0, w / h)
        cam.data.sensor_fit = "AUTO"
        target = C @ Vector((tx, ty, tz))
        d = Quaternion((0, 0, 1), math.radians(yaw)) @ (Quaternion((1, 0, 0), math.radians(-pitch)) @ Vector((0, -1, 0)))
        cam.location = target + d * 6
        cam.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"{o.out}_{v}.png"
        bpy.ops.render.render(write_still=True)


main()
