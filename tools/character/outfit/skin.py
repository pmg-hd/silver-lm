"""The parts of the body the outfit leaves visible, plus the garments cut from the body surface."""

import numpy as np

from kit.geo import Part, boundary_loops, clip_mesh, curve, decimate, smoothstep, unit

from .swatches import SKIN

# Height of the lower edge of the sleeves.
ARM_LOW = 1.128


def _normals(v, tri):
    n = np.zeros_like(v)
    f = np.cross(v[tri[:, 1]] - v[tri[:, 0]], v[tri[:, 2]] - v[tri[:, 0]])
    for k in range(3):
        np.add.at(n, tri[:, k], f)
    return unit(n)


def bottoms_field(v):
    """Positive inside the black high-cut bottoms."""
    x, y, z = np.abs(v[:, 0]), v[:, 1], v[:, 2]
    front = 0.853 + (x - 0.021) * 1.06
    back = 0.852 + (x - 0.030) * 0.78
    k = smoothstep(-0.05, 0.035, z)
    leg = back + (front - back) * k
    return np.minimum(y - leg, 0.992 - y)


def mail_field(v):
    """Chainmail yoke between the gorget and the pauldrons."""
    x, y, z = np.abs(v[:, 0]), v[:, 1], v[:, 2]
    edge = curve([0.0, 0.045, 0.065, 0.085, 0.105, 0.16], [1.392, 1.386, 1.374, 1.354, 1.334, 1.306])(x)
    # The back stays bare below the shoulders.
    back = curve([0.0, 0.05, 0.09, 0.12, 0.16], [1.372, 1.366, 1.350, 1.326, 1.300])(x)
    return np.where(z > -0.045, y - edge, y - back)


def yoke_field(ctx, v, head):
    """The yoke ends under the gorget and under the pauldrons, square to the arm."""
    a, b = ctx.p("upperarm_l"), ctx.p("lowerarm_l")
    q = v * [1, 1, 1]
    q[:, 0] = np.abs(q[:, 0])
    along = (q - a) @ unit(b - a)
    return np.minimum(np.minimum(mail_field(v), 0.05 * (0.97 - head)), 0.048 - along)


def garment(ctx, field, off, mat, rect, uv, region=None, angle=80):
    """Cuts a garment out of the body mesh and inflates it slightly."""
    s = field(ctx.v)
    if region is not None:
        s = np.where(region, s, -1.0)
    v, tri, w = clip_mesh(ctx.v, ctx.tri, s, ctx.w)
    n = _normals(v, tri)
    p = Part(v + n * off, tri, uv(v), mat=mat, angle=angle, rect=rect)
    p.w = ctx.sparse(w)
    # Turned-in hem so the edge has thickness and casts an outline.
    hems = []
    for loop in boundary_loops(v, tri):
        a = v[loop] + n[loop] * off
        b = v[loop] - n[loop] * 0.001
        m = len(loop)
        q = Part(np.vstack([a, b]), [t for i in range(m) for t in ((i, m + i, m + (i + 1) % m), (i, m + (i + 1) % m, (i + 1) % m))],
                 np.vstack([uv(v[loop])] * 2), mat=mat, angle=angle, rect=rect)
        q.w = {b_: np.concatenate([x[loop], x[loop]]) for b_, x in p.w.items()}
        hems.append(q)
    return [p] + hems


def build(ctx):
    v = ctx.v
    x, y, z = np.abs(v[:, 0]), v[:, 1], v[:, 2]
    head = ctx.bone_weight("neck_01", "Head")
    limb = ("lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky")
    fore = ctx.bone_weight(*[b.name for b in ctx.rig.bones[:ctx.rig.base_count] if b.name.split("_")[0] in limb])
    arm = ctx.bone_weight("upperarm_l", "upperarm_r")

    # Visible skin: decolletage and upper arms, midriff, thighs. Everything else is under armour.
    from .torso import neckline
    th = np.degrees(np.arctan2(x, z + 0.005))
    line = np.where(th < 64, neckline(th) - 0.014, 1.225)
    chest = np.minimum(y - line, 1.40 - y)
    arms = np.minimum(np.minimum(0.12 * (arm + fore - 0.25), 0.1 * (0.62 - fore)), y - ARM_LOW)
    midriff = np.where(arm + fore < 0.3, np.minimum(y - 0.985, 1.180 - y), -1.0)
    legs = np.where(arm + fore < 0.2, np.minimum(0.985 - y, y - 0.672), -1.0)
    mail_edge = yoke_field(ctx, v, head)
    hidden = np.maximum(mail_edge - 0.007, bottoms_field(v) - 0.006)
    field = np.where(head > 0.9, -1.0, np.minimum(np.max([chest, arms, midriff, legs], 0), -hidden))
    sv, tri, w = clip_mesh(v, ctx.tri, field, ctx.w)
    sv, tri = decimate(_smooth_visible(ctx, sv), tri, 0.8)
    p = Part(sv, tri, color=SKIN, mat="skin_body", angle=100)
    # The neckline is framed by armour: an ink line there would only show up as stray ticks.
    deg = np.degrees(np.arctan2(np.abs(sv[:, 0]), sv[:, 2] + 0.005))
    p.outline = 1 - smoothstep(75, 60, deg) * smoothstep(1.215, 1.235, sv[:, 1]) * smoothstep(1.42, 1.40, sv[:, 1])
    p.w = ctx.nearest_weights(sv)
    ctx.model.add(p, _navel(ctx))

    planar = lambda q: np.column_stack([np.clip(np.abs(q[:, 0]) / 0.16, 0, 1), np.clip((q[:, 1] - 0.84) / 0.16, 0, 1)])
    r = ctx.cloth.rect("bottoms", 0.16, 0.16, _paint_bottoms)
    ctx.model.add(*garment(ctx, bottoms_field, 0.0022, "cloth_black", r, planar, region=None))
    mail = ctx.armor.rect("mail", 0.17, 0.17, _paint_mail)
    uv = lambda q: np.column_stack([np.clip(np.abs(q[:, 0]) / 0.17, 0, 1), np.clip((q[:, 1] - 1.25) / 0.17, 0, 1)])
    ctx.model.add(*garment(ctx, lambda q: mail_edge, 0.0038, "metal_armor", mail, uv))


def _navel(ctx):
    """A short upright stroke, laid on the belly."""
    cast = ctx.bvh(ctx.bone_weight("pelvis", "spine_01", "spine_02") > 0.3).tree
    y = np.linspace(1.0715, 1.0560, 9)
    half = 0.0021 * np.sin(np.pi * np.linspace(0.06, 0.97, 9)) ** 0.7
    v = np.array([[(*cast.ray_cast([x, b, 0.4], [0, 0, -1])[0],) for x in (-h, 0, h)] for b, h in zip(y, half)]).reshape(-1, 3)
    p = Part(v + [0, 0, 0.0007], [t for i in range(8) for j in range(2) for q in (3 * i + j,) for t in ((q, q + 3, q + 1), (q + 1, q + 3, q + 4))],
             color=np.array(SKIN) * [0.62, 0.36, 0.34], mat="skin_body", angle=100, outline=0.0)
    p.w = ctx.nearest_weights(p.v)
    return p


def _smooth_visible(ctx, v):
    """Pulls the skin under the stockings and sleeves so nothing pokes through."""
    v = v.copy()
    for s in (1, -1):
        for bone, tail, y0, y1 in (("thigh", "calf", 0.748, 0.763),):
            side = "l" if s > 0 else "r"
            a, b = ctx.p(f"{bone}_{side}"), ctx.p(f"{tail}_{side}")
            d = unit(b - a)
            m = v[:, 0] * s > 0
            r = v[m] - a
            r = r - (r @ d)[:, None] * d
            k = smoothstep(y1, y0, v[m, 1])[:, None]
            v[m] -= unit(r) * 0.004 * k
    # So does the bust under the cups.
    from .torso import NECK_ANG, NECK_Y
    a = np.degrees(np.arctan2(np.abs(v[:, 0]), v[:, 2] + 0.005))
    k = smoothstep(0.004, 0.018, curve(NECK_ANG, NECK_Y)(a) - v[:, 1]) * smoothstep(1.150, 1.170, v[:, 1]) * smoothstep(68, 60, a)
    v = v - np.column_stack([v[:, 0], np.zeros(len(v)), v[:, 2] + 0.02]) * (0.012 * k / np.hypot(v[:, 0], v[:, 2] + 0.02))[:, None]
    # The midriff slides under the breastplate when the torso twists.
    y = v[:, 1]
    k = smoothstep(1.146, 1.160, y) * smoothstep(1.20, 1.182, y) * (np.abs(v[:, 0]) < 0.16)
    axis = np.column_stack([np.zeros(len(v)), y, np.full(len(v), 0.02)])
    return v - unit(v - axis) * (0.009 * k)[:, None]


def _paint_bottoms(c):
    c.stroke([(0.004, 0.0), (0.004, c.h)], 0.0012, "seam", -0.0003, strength=0.6)


def _paint_mail(c):
    """Interlocking rings of a dark steel mail."""
    c.layer("mail").fill(1.0)
    p = 0.0052
    X, Y = c.X / p, c.Y / (p * 0.5)
    row = np.floor(Y)
    for dy in (0, 1):
        fx = (X + 0.5 * ((row + dy) % 2)) % 1 - 0.5
        fy = (Y - row - dy) * 0.5
        d = np.abs(np.hypot(fx, fy) - 0.42) * p
        ring = np.clip((0.0006 - d) * c.ppm + 0.5, 0, 1)
        c.height = np.maximum(c.height, ring.astype(np.float32) * 0.0008)
        e = c.layer("silver_edge")
        np.maximum(e, ring * 0.55, out=e)
        g = c.layer("groove")
        np.maximum(g, np.clip(1 - np.abs(d - 0.0010) / 0.0005, 0, 1) * 0.8 * (1 - ring), out=g)
