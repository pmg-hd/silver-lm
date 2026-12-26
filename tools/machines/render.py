"""Contact sheets of the machines (Cycles CPU).

blender -b -P render.py -- MODEL.glb OUT.png [--views front,q,side,back] [--clip Sword_Attack:0.4]
    [--library UAL1.glb,UAL2.glb] [--weapons enemy_weapons.glb --hold guardian_blade[,warden_shield]]
    [--focus spine_03:0.8]

Every view may carry its own clip: --views q --clip A:0.2,A:0.5,B:0.3 renders one cell per clip.
"""

import argparse
import math
import os
import sys
import tempfile

import bpy
from mathutils import Matrix, Quaternion, Vector
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit.clips import Library  # noqa: E402

# yaw (0 = front, 90 = its left side), pitch, height of the aim and vertical field, in body heights
VIEWS = {
    "front": (0, 4, .50, 1.14), "q": (32, 6, .50, 1.14), "q2": (-32, 6, .50, 1.14), "side": (90, 4, .50, 1.14),
    "back": (180, 4, .50, 1.14), "qb": (145, 8, .50, 1.14), "low": (25, -12, .50, 1.20),
    "head": (18, 2, .925, .22), "head_f": (0, 0, .925, .22), "head_s": (90, 0, .925, .22), "head_b": (160, 6, .925, .24),
    "chest": (12, 4, .74, .36), "chest_q": (-38, 8, .76, .36), "back_c": (168, 8, .74, .36), "hips": (20, 4, .50, .34),
    "arm": (60, 4, .60, .40), "hand": (50, 0, .43, .20), "legs": (20, 4, .24, .52), "feet": (30, 14, .06, .24),
    "flat": (90, 0, .5, 1.06), "flat_q": (118, 14, .5, .9), "three": (40, 22, .5, .85), "three_b": (215, 18, .5, .85),
    "legs_b": (150, 4, .24, .52), "top": (30, 38, .60, 1.0),
}


def parse():
    p = argparse.ArgumentParser()
    p.add_argument("model")
    p.add_argument("out")
    p.add_argument("--views", default="front,q,side,back")
    p.add_argument("--clip", default="")
    p.add_argument("--library", default="")
    p.add_argument("--weapons", default="")
    p.add_argument("--hold", default="")
    p.add_argument("--focus", default="", help="bone:metres, close-up that follows a bone")
    p.add_argument("--only", default="", help="for rigid files: show one node")
    p.add_argument("--size", default="440x620")
    p.add_argument("--spp", type=int, default=20)
    p.add_argument("--columns", type=int, default=4)
    p.add_argument("--clay", action="store_true")
    p.add_argument("--glow", type=float, default=1.0)
    p.add_argument("--pose", default="design", choices=["design", "bind"])
    p.add_argument("--height", type=float, default=0.0)
    return p.parse_args(sys.argv[sys.argv.index("--") + 1:])


def stage():
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    c = scene.cycles
    c.use_denoising = False         # not available in every build
    c.sample_clamp_indirect = 2.0
    c.max_bounces, c.diffuse_bounces, c.glossy_bounces, c.transparent_max_bounces = 4, 2, 3, 4
    scene.render.threads_mode, scene.render.threads = "FIXED", 2
    scene.view_settings.view_transform = "Filmic"
    scene.view_settings.look = "Medium High Contrast"
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    n, l = world.node_tree.nodes, world.node_tree.links
    ramp, sep, tex = n.new("ShaderNodeValToRGB"), n.new("ShaderNodeSeparateXYZ"), n.new("ShaderNodeTexCoord")
    l.new(tex.outputs["Generated"], sep.inputs[0])
    remap = n.new("ShaderNodeMapRange")
    remap.inputs[1].default_value, remap.inputs[2].default_value = -1, 1
    l.new(sep.outputs[2], remap.inputs[0])
    l.new(remap.outputs[0], ramp.inputs[0])
    e = ramp.color_ramp.elements
    e[0].position, e[0].color = 0.40, (0.28, 0.25, 0.20, 1)
    e[1].position, e[1].color = 1.0, (0.12, 0.26, 0.60, 1)
    for pos, col in ((0.495, (0.42, 0.40, 0.36, 1)), (0.52, (0.85, 0.88, 0.92, 1)), (0.66, (0.36, 0.55, 0.88, 1))):
        k = e.new(pos)
        k.color = col
    l.new(ramp.outputs[0], n["Background"].inputs[0])
    n["Background"].inputs[1].default_value = 0.85
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle, sun.color = 3.6, math.radians(2), (1.0, 0.90, 0.74)
    ob = bpy.data.objects.new("sun", sun)
    ob.rotation_euler = (math.radians(48), 0, math.radians(-38))
    scene.collection.objects.link(ob)
    return scene


def ground():
    bpy.ops.mesh.primitive_plane_add(size=60)
    plane = bpy.context.object
    m = bpy.data.materials.new("floor")
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.40, 0.35, 0.26, 1)
    m.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.95
    plane.data.materials.append(m)
    return plane


def design_pose(arm):
    for side, k in (("l", 1), ("r", -1)):
        for bone, axis, angle in (("upperarm", (0, -1, 0), -k * 74), ("lowerarm", (1, 0, 0), -14),
                                  ("thigh", (0, -1, 0), k * 3), ("foot", (0, -1, 0), -k * 3)):
            turn = Matrix.Rotation(math.radians(angle), 3, Vector(axis))
            pb = arm.pose.bones[f"{bone}_{side}"]
            r = pb.bone.matrix_local.to_3x3()
            pb.rotation_quaternion = (r.inverted() @ turn @ r).to_quaternion()


def clip_pose(arm, library, name, fraction):
    rotations, pelvis = library.sample(name, fraction)
    for pb in arm.pose.bones:
        pb.rotation_mode = "QUATERNION"
        pb.matrix_basis = Matrix()
        bone = pb.bone
        local = bone.parent.matrix_local.inverted() @ bone.matrix_local if bone.parent else bone.matrix_local
        if pb.name in rotations and pb.parent:
            x, y, z, w = rotations[pb.name]
            pb.rotation_quaternion = local.to_quaternion().inverted() @ Quaternion((w, x, y, z))
        if pb.name == "pelvis":
            leg = (arm.data.bones["thigh_l"].head_local - arm.data.bones["calf_l"].head_local).length \
                + (arm.data.bones["calf_l"].head_local - arm.data.bones["foot_l"].head_local).length
            scale = leg / 0.8283
            pb.location = local.to_quaternion().inverted() @ (Vector(pelvis) * scale - local.translation)


def hold(arm, weapons, names):
    """Same attachment frames as crates/slm-anim/src/sockets.rs. File +Z (Blender -Y) points along
    the blade or barrel, file +Y (Blender +Z) is the upper side."""
    bpy.context.view_layer.update()
    rest = arm.data.bones

    def frame(origin, forward, up):
        m = Matrix.Identity(4)
        m.col[0][:3], m.col[1][:3], m.col[2][:3] = (-forward).cross(up), -forward, up
        m.translation = origin
        return m

    for name in names:
        ob = weapons[name].copy()
        bpy.context.scene.collection.objects.link(ob)
        ob.hide_render = False
        ob["held"] = True
        if name == "warden_shield":
            fore, wrist = rest["lowerarm_l"].matrix_local, rest["hand_l"].matrix_local
            turn = wrist.to_3x3()
            local = fore.inverted() @ frame(fore.translation.lerp(wrist.translation, .55), turn @ Vector((-1, 0, 0)), turn @ Vector((0, 0, 1)))
            ob.matrix_world = arm.matrix_world @ arm.pose.bones["lowerarm_l"].matrix @ local
        else:
            palm = (rest["hand_r"].head_local - rest["middle_01_r"].head_local).length
            along, thumb = Vector((0, 1, 0)), Vector((0, 0, 1))
            grip = Vector((-.33 * palm, .93 * palm, 0))
            local = frame(grip, along, thumb) if name.startswith("rifle") else frame(grip, thumb, along)
            ob.matrix_world = arm.matrix_world @ arm.pose.bones["hand_r"].matrix @ local


def main():
    o = parse()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = stage()
    bpy.ops.import_scene.gltf(filepath=o.model)
    arm = next((x for x in bpy.data.objects if x.type == "ARMATURE"), None)
    for x in list(bpy.data.objects):
        if x.type == "MESH" and x.name.startswith("Icosphere"):
            bpy.data.objects.remove(x)
    if arm:
        for pb in arm.pose.bones:
            pb.custom_shape = None
            pb.rotation_mode = "QUATERNION"
    if o.only:
        for x in bpy.data.objects:
            if x.type == "MESH":
                x.hide_render = x.name not in o.only.split(",")
    shown = [x for x in bpy.data.objects if x.type == "MESH" and not x.hide_render]
    weapons = {}
    if o.weapons:
        before = set(bpy.data.objects)
        bpy.ops.import_scene.gltf(filepath=o.weapons)
        for x in set(bpy.data.objects) - before:
            weapons[x.name] = x
            x.hide_render = True
    for m in bpy.data.materials:
        if m.use_nodes:
            for n in m.node_tree.nodes:
                if n.type == "BSDF_PRINCIPLED" and n.inputs["Emission Strength"].default_value:
                    n.inputs["Emission Strength"].default_value *= o.glow
    if o.clay:
        clay = bpy.data.materials.new("clay")
        clay.use_nodes = True
        clay.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1)
        for x in shown:
            for s in x.material_slots:
                s.material = clay
    bpy.context.view_layer.update()
    lo, hi = Vector((1e9,) * 3), Vector((-1e9,) * 3)
    for x in shown:
        for corner in x.bound_box:
            p = x.matrix_world @ Vector(corner)
            lo, hi = Vector(map(min, lo, p)), Vector(map(max, hi, p))
    size = o.height or (hi.z if arm else max(hi.z - lo.z, hi.y - lo.y, hi.x - lo.x))
    if arm:
        ground()
    centre = Vector((0, 0, 0)) if arm else (lo + hi) / 2 - Vector((0, 0, size * .5))
    camera = bpy.data.cameras.new("camera")
    camera.lens_unit, camera.sensor_fit = "FOV", "VERTICAL"
    eye = bpy.data.objects.new("camera", camera)
    scene.collection.objects.link(eye)
    scene.camera = eye
    w, h = (int(v) for v in o.size.split("x"))
    scene.render.resolution_x, scene.render.resolution_y = w, h
    scene.cycles.samples = o.spp
    views = o.views.split(",")
    clips = [c for c in o.clip.split(",") if c]
    library = Library(*o.library.split(",")) if clips else None
    cells = [(v, c) for c in (clips or [""]) for v in views]
    images = []
    for index, (view, clip) in enumerate(cells):
        if arm:
            if clip:
                name, fraction = clip.rsplit(":", 1)
                clip_pose(arm, library, name, float(fraction))
            elif o.pose == "design":
                design_pose(arm)
            for x in [x for x in bpy.data.objects if x.get("held")]:
                bpy.data.objects.remove(x)
            if o.hold:
                hold(arm, weapons, o.hold.split(","))
        yaw, pitch, aim, field = VIEWS[view]
        focus = centre + Vector((0, 0, aim * size))
        if clip:
            focus = Vector((*(arm.matrix_world @ arm.pose.bones["pelvis"].head).xy, .46 * size))
            field *= 1.12
        if o.focus:
            bone, metres = o.focus.split(":")
            focus = arm.matrix_world @ arm.pose.bones[bone].head
            field = float(metres) / size
        fov = math.radians(24)
        distance = field * size / 2 / math.tan(fov / 2)
        camera.angle = fov
        a, b = math.radians(yaw), math.radians(pitch)
        d = Vector((math.sin(a) * math.cos(b), -math.cos(a) * math.cos(b), math.sin(b)))
        eye.location = focus + d * distance
        eye.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
        path = os.path.join(tempfile.gettempdir(), f"machines_{os.getpid()}_{index}.png")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        images.append(Image.open(path).convert("RGB"))
        os.remove(path)
    columns = min(o.columns, len(images))
    rows = math.ceil(len(images) / columns)
    sheet = Image.new("RGB", (w * columns, h * rows), (40, 40, 44))
    for i, im in enumerate(images):
        sheet.paste(im, (i % columns * w, i // columns * h))
    sheet.save(o.out)
    print("[machines] sheet", o.out, sheet.size, flush=True)


main()
