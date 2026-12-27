"""Hats (extras_hats.py), bags, belts, glasses and jewellery.

What is worn around the trunk lies over a top or a vest; big things swing a little on a spring."""

import numpy as np
from mathutils import Vector

import fabric
import garments
import skull
from kits import bgeo
from piece import Piece
from pieces import bottoms_sheet as sheet
from pieces import extras_hats

smoothstep, lerp, unit, catmull = bgeo.smoothstep, bgeo.lerp, bgeo.unit, bgeo.catmull
bump, facing, block, cord, lathe = sheet.bump, sheet.facing, sheet.block, sheet.cord, sheet.lathe
TRUNK = ("pelvis", "spine_01", "spine_02", "spine_03", "clavicle_l", "clavicle_r")
OVER = .023             # metres between the skin and a strap on the chest
WAIST, BELT = 1.056, .0362  # height of a belt and its distance to the skin: tops are close there
MALE = ("male", "heavy_m", "slim_m", "strong_m", "elder_m")
OWN_BELT = ["top:tunic", "top:wrap", "top:sleeveless", "dress"]


def build(fig):
    sheet.measure(fig)
    return [*extras_hats.hats(fig), satchel(fig), belt_pouch(fig), tool_belt(fig), glasses(fig), monocle(fig), goggles(fig), earrings(fig), necklace(fig), neck_scarf(fig)]


# --- painters --------------------------------------------------------------------------------------

def leather(tone=1.0, rough=.5):
    def paint(d):
        f = fabric.cloth(d, "leather", .4)
        f["base"] = f["base"] * tone
        f["rough"][:] = rough
        return f
    return paint


def strap_paint(tone=.92):
    def paint(d):
        f = leather(tone)(d)
        fabric.stitches(f, np.minimum(d["top"], np.abs(d["down"])), d["along"], .0075, .0055, .0011)
        return fabric.tint(f, (1, 1, 1), .25 * bump(np.minimum(d["top"], np.abs(d["down"])), .004, .0012))
    return paint


def panel(size, tone=1.0, line=.005, pocket=None):
    """Leather block with stitches along its face; `size` = width and height."""
    a, b = size[0] / 2, size[1] / 2

    def paint(d):
        f = leather(tone)(d)
        edge = np.minimum(a - np.abs(d["lx"]), b - np.abs(d["ly"]))
        face = d["lz"] > 0
        fabric.stitches(f, np.where(face, edge, 1), d["lx"] + d["ly"], line, .0055, .0012)
        # Worn bright at the edges.
        return fabric.tint(f, (1, 1, 1), .22 * smoothstep(.004, .0, edge))
    return paint


def buckle(at, frame, size=(.024, .034), wire=.0021):
    a, b = size[0] / 2, size[1] / 2
    c = .28 * min(a, b)
    q = np.array([(a, -b + c, 0), (a, b - c, 0), (a - c, b, 0), (-a + c, b, 0), (-a, b - c, 0), (-a, -b + c, 0), (-a + c, -b, 0), (a - c, -b, 0)])
    return [cord(q @ frame + at, wire, 6, "metal_trim", fabric.metal, closed=True, up=frame[2], outline=.5),
            cord(np.array([(-a, 0, 0), (0, 0, .0022), (a * 1.05, 0, .0008)]) @ frame + at, wire * .7, 5, "metal_trim", fabric.metal, up=frame[2], outline=.3)]


def stud(at, frame, r=.0045):
    return lathe([(0, .0030), (r * .6, .0025), (r, .0004), (r, -.002)], at, frame, 12, "metal_trim", fabric.metal, outline=.4)


# --- around the trunk ------------------------------------------------------------------------------

def girth(fig, y, height, off=BELT, slope=0.0, thick=.0042, columns=72, mat="cloth_leather", paint=None, density=1.0):
    """Belt around the hips. `slope`: metres it hangs lower on her right."""
    az = np.linspace(-180, 180, columns + 1)
    rows = np.array([(.5, -thick), (.5, -.0006), (.42, 0), (-.42, 0), (-.5, -.0006), (-.5, -thick)])

    def make(b):
        t = sheet.trunks(fig)[b.name]
        s = slope * np.sin(np.radians(az))
        k = [t.point(sheet.level(b, y + h * height) + s, az, 0) for h in (-.5, -.25, 0, .25, .5)]
        size = lambda q: np.hypot(q[..., 0], q[..., 2] + .012)
        r = np.max([size(q) for q in k], 0)
        # A shirt falls straight from the chest: the belt does not press it all the way in.
        high = np.max([size(t.point(sheet.level(b, v) + s, az, 0)) for v in (1.09, 1.12, 1.15)], 0)
        r = np.maximum(r, lerp(r, high, .75) if b.name in MALE else r)
        for _ in range(3):
            r[:-1] = np.maximum(r[:-1], .5 * r[:-1] + .25 * (np.roll(r[:-1], 1) + np.roll(r[:-1], -1)))
        r[-1] = r[0]
        c = np.radians(az)[:, None]
        R = r[:, None] + off + rows[None, :, 1]
        return np.stack([np.sin(c) * R, (sheet.level(b, y) + s)[:, None] + rows[None, :, 0] * height, -.012 + np.cos(c) * R], -1)
    return sheet.Patch(sheet.every(fig, make), mat, paint or strap_paint(), weights=lambda p: fig.weights(p, ("pelvis", "spine_01")), attrs={"az": np.broadcast_to(az[:, None], (columns + 1, 6))},
                       outline=.7, density=density, hem=5)


def spot(patch, azimuth, row=(2, 3), out=0.0):
    """Place on a belt and its frame: right, up, out."""
    g = patch.grids["base"]
    az = patch.attrs["az"][:, 0]
    mid = g[:, row[0]:row[1] + 1].mean(1)
    p = np.array([np.interp(azimuth, az, mid[:, k]) for k in range(3)])
    q = np.array([np.interp(azimuth + 3, az, mid[:, k]) for k in range(3)])
    side = unit(q - p)
    o = unit(np.cross(side, [0, 1.0, 0]))
    o *= np.sign(o @ (p - [0, p[1], -.012]))
    up = np.cross(o, side)
    return p + o * out, np.stack([side, up, o])


def _loop(d):
    f = leather(.85)(d)
    return fabric.stitches(f, np.minimum(d["top"], np.abs(d["down"])), d["along"], .003, .005, .001)


def hang_on(part, host, at, swing=0.0, strand=5):
    """Moves with the belt; `swing` is the share that hangs on the spring of the coat."""
    part.rigid_ride(host, at)
    if swing:
        part.w = {b: x * (1 - swing) for b, x in part.w.items()}
        part.w[f"spring_coat_{strand}_1"] = np.full(len(part.v), swing * .6)
        part.w[f"spring_coat_{strand}_2"] = np.full(len(part.v), swing * .4)
    return part


def pouch(size, at, frame, tone=1.0, flap=.55, bulge=.10):
    """A small bag with a flap and a stud."""
    w, h, t = size

    def swell(v):
        q = v.copy()
        s = np.clip(v[:, 1] / h + .5, 0, 1)
        q[:, 0] *= 1 + bulge * (1 - s) * .8 - .06 * s
        q[:, 2] = np.where(v[:, 2] > 0, v[:, 2] * (1 + 2.2 * bulge * np.sin(np.pi * np.clip(1.15 - s, 0, 1)) * (1 - .6 * (2 * v[:, 0] / w) ** 2)), v[:, 2])
        return q
    body = block((w, h, t), at, frame, .45, paint=panel((w, h), .92 * tone), bend=swell)
    fh = h * flap

    def lid(v):
        q = v.copy()
        s = np.clip(.5 - v[:, 1] / fh, 0, 1)
        q[:, 0] *= 1 - .22 * s ** 3
        # Bends back over the top.
        q[:, 2] += -.55 * t * smoothstep(.20, 0, s) ** 1.5 + .35 * t * bulge * 6 * s ** 1.5
        q[:, 1] -= .10 * fh * np.cos(np.pi * v[:, 0] / w) * s
        return q
    top = block((w * 1.05, fh, .0065), at + (np.array([0, h / 2 - fh / 2 + .006, t / 2 + .0040]) @ frame), frame, .5, paint=panel((w * 1.05, fh), 1.0 * tone), bend=lid)
    pin = stud(at + np.array([0, h / 2 - fh * .93, t / 2 + .0085 + .35 * t * bulge * 5]) @ frame, frame)
    return [body, top, pin]


def belt_pouch(fig):
    """Belt with a big and a small pouch on her right hip."""
    b = girth(fig, WAIST, .030, slope=.004)
    host = sheet.sew(fig, [b])[0]
    parts = [host]
    p, f = spot(b, 4, out=.0012)
    parts += [hang_on(q, host, p) for q in buckle(p, f)]
    for az, size, tone in ((-74, (.092, .092, .036), 1.0), (-118, (.062, .070, .030), .86)):
        p, f = spot(b, az)
        at = p + np.array([0, -.026 - size[1] * .18, size[2] / 2 + .007]) @ f
        parts += [hang_on(q, host, p) for q in pouch(size, at, f, tone)]
        for x in (-.3, .3):
            parts.append(hang_on(block((.012, .040, .012), p + np.array([x * size[0], 0, .001]) @ f, f, .35, paint=leather(.80)), host, p))
    # The end of the belt falls out of the buckle.
    p, f = spot(b, -7, out=.0030)
    end = block((.024, .070, .0032), p + np.array([0, -.034, .001]) @ f, f, .4, paint=panel((.024, .070), .92, .004))
    parts.append(hang_on(end, host, p, .25, 0))
    return Piece("extra:belt_pouch", parts, forbids=["over", "extra:tool_belt", "extra:satchel", *OWN_BELT])


def tool_belt(fig):
    """Broad belt with a hammer in its loop, chisels in a sleeve and a pouch."""
    b = girth(fig, WAIST + .002, .042, slope=-.004, thick=.005)
    host = sheet.sew(fig, [b])[0]
    parts = [host]
    p, f = spot(b, 0, out=.0014)
    parts += [hang_on(q, host, p) for q in buckle(p, f, (.030, .048), .0025)]
    for az in np.r_[np.arange(16, 60, 11), -np.arange(16, 60, 11)]:
        q, g = spot(b, float(az), out=.0002)
        parts.append(hang_on(stud(q, g, .0034), host, q))
    wood = lambda d: _wood(d)

    # Hammer on her left, head up, handle down through a loop.
    p, f = spot(b, 84)
    at = p + np.array([0, 0, .020]) @ f
    tilt = np.array([[np.cos(.10), np.sin(.10), 0], [-np.sin(.10), np.cos(.10), 0], [0, 0, 1]]) @ f
    # Beside the arm: the head lies along the belt.
    parts.append(hang_on(block((.054, .030, .010), p + np.array([0, 0, .0155]) @ f, f, .5, paint=leather(.82)), host, p))
    handle = np.array([(0, .050, 0), (0, .0, 0), (0, -.07, 0), (0, -.150, 0), (0, -.172, 0)]) @ tilt + at + f[2] * -.004
    parts.append(hang_on(cord(catmull(handle, 9), .0085, 8, "cloth_leather", wood, scale=[.9, .95, 1, .95, .9, .95, 1.05, 1.15, .8]), host, p, .22))
    head = [block((.036, .026, .024), at + np.array([-.012, .056, -.004]) @ tilt, tilt, .35, "metal_trim", fabric.metal),
            block((.020, .032, .030), at + np.array([-.036, .056, -.004]) @ tilt, tilt, .4, "metal_trim", fabric.metal),
            block((.050, .013, .018), at + np.array([.026, .058, -.004]) @ tilt, tilt, .5, "metal_trim", fabric.metal)]
    parts += [hang_on(q, host, p, .22) for q in head]

    # Sleeve with three tools on her right.
    p, f = spot(b, -78)
    at = p + np.array([0, -.044, .017]) @ f
    parts.append(hang_on(block((.082, .110, .022), at, f, .4, paint=panel((.082, .110), .92)), host, p))
    parts.append(hang_on(block((.086, .016, .026), at + np.array([0, .022, 0]) @ f, f, .4, paint=panel((.086, .016), .78, .003)), host, p))
    for x, h, r, mat in ((-.025, .058, .0075, "wood"), (.0, .074, .0066, "wood"), (.025, .050, .0060, "metal")):
        base = at + np.array([x, .050, 0]) @ f
        if mat == "wood":
            parts.append(hang_on(lathe([(0, h), (r * .8, h - .001), (r * 1.15, h - .008), (r * .9, h - .022), (r * 1.1, h * .45), (r * .7, .004), (r * .7, -.01)], base, np.stack([f[2], f[0], f[1]]), 12,
                                       "cloth_leather", wood), host, p))
        else:
            parts.append(hang_on(block((.007, h, .005), base + f[1] * h * .5, f, .3, "metal_trim", fabric.metal), host, p))
            parts.append(hang_on(cord(np.array([(np.cos(a) * .010, np.sin(a) * .010 + h + .006, 0) for a in np.linspace(-1.1, 4.2, 9)]) @ f + base, .0034, 6, "metal_trim", fabric.metal, up=f[2]), host, p))
    p, f = spot(b, -124)
    parts += [hang_on(q, host, p) for q in pouch((.080, .084, .036), p + np.array([0, -.030, .025]) @ f, f, .9)]
    return Piece("extra:tool_belt", parts, tags=["work"], forbids=["over", "extra:satchel", *OWN_BELT])


def _wood(d):
    """Pale wood; the leather colour of the look makes it warm."""
    f = fabric.cloth(d, "leather", .1)
    a = d["uv"][:, 0]
    grain = .5 + .5 * np.sin(a * 2 * np.pi / .0032 + 5 * np.sin(d["uv"][:, 1] * 38))
    f["base"] = np.clip(f["base"] * 1.25, 0, 1)
    f["rough"][:] = .6
    return fabric.shade(f, .30 * grain)


def satchel(fig):
    """Shoulder bag: the strap runs from her right shoulder to the left hip."""
    columns = 84
    phi = np.linspace(0, 2 * np.pi, columns + 1)
    wide, thick = .032, .0036
    rows = np.array([(.5, -thick), (.5, -.0005), (.4, 0), (-.4, 0), (-.5, -.0005), (-.5, -thick)])

    def make(b):
        v = b.clothed(8)
        tree = b.tree(v, b.weight_of("pelvis", "spine", "clavicle", "thigh", "upperarm") > .5)
        kx = abs(b.p("upperarm_l")[0]) / abs(fig.p("upperarm_l")[0])
        top = np.array([-.082 * kx, b.p("upperarm_l")[1] + .02, b.p("neck_01")[2] + .010])
        hip = sheet.trunks(fig)[b.name].point(sheet.level(b, .955), 100.0)
        c = lerp(top, hip, .52) * [1, 1, 0] + [0, 0, -.004]
        e1 = unit((top - hip) * [1, 1, 0])
        d = np.cos(phi)[:, None] * e1 + np.sin(phi)[:, None] * [0, 0, 1.0]
        across = np.cross(e1, [0, 0, 1.0])
        r = []
        for w in (-.012, 0, .012):
            for q in d:
                hit = tree.ray_cast(Vector(c + across * w), Vector(q), .6)
                r.append(hit[3] if hit[0] is not None else np.nan)
        r = np.nanmax(np.array(r).reshape(3, -1), 0)
        ok = np.isfinite(r)
        r = np.interp(phi, phi[ok], r[ok])
        # Hangs over hollows.
        cos = np.cos(phi[:, None] - phi[None])
        hull = (r[None] * cos).max(1)
        r = np.where(cos > .15, hull[None] / np.maximum(cos, .15), np.inf).min(1)
        for _ in range(4):
            r[:-1] = .5 * r[:-1] + .25 * (np.roll(r[:-1], 1) + np.roll(r[:-1], -1))
        r = r + .0008
        r[-1] = r[0]
                # Tops hang away from the body at the hips.
        y = (c + d * r[:, None])[:, 1] / (b.p("neck_01")[1] / fig.p("neck_01")[1])
        p = c + d * (r + OVER + .019 * smoothstep(1.16, .99, y) + .012 * smoothstep(1.27, 1.35, y))[:, None]
        tan = np.roll(p[:-1], -1, 0) - np.roll(p[:-1], 1, 0)
        tan = unit(np.vstack([tan, tan[:1]]))
        out = unit(np.cross(tan, across))
        out *= np.sign((out * d).sum(1, keepdims=True))
        return p[:, None] + across * (rows[:, 0] * wide)[None, :, None] + out[:, None] * rows[None, :, 1:2]
    strap = sheet.Patch(sheet.every(fig, make), "cloth_leather", strap_paint(), weights=lambda p: fig.weights(p, TRUNK), attrs={"az": np.broadcast_to(phi[:, None], (columns + 1, 6))}, hem=5, outline=.7)
    g = strap.grids["base"]
    sheet.outward(strap, g.mean((0, 1)))
    host = sheet.sew(fig, [strap])[0]
    parts = [host]
    # Buckle on the chest.
    i = int(columns * .135)
    mid = g[:, 2:4].mean(1)
    side = unit(mid[i + 1] - mid[i - 1])
    o = unit(np.cross(side, g[i, 2] - g[i, 3]))
    o *= np.sign(o[2])
    f = np.stack([side, np.cross(o, side), o])
    parts += [q.rigid_ride(host, mid[i]) for q in buckle(mid[i] + o * .0014, f, (.024, .038))]
    # The bag at the hip, a little behind the leg.
    t = sheet.trunks(fig)["base"]
    az = 106.0
    w, h, d = .215, .165, .058
    out = facing([np.sin(np.radians(az)), 0, np.cos(np.radians(az))])
    hip = t.point(sheet.level(fig.base, .930), az, OVER + .024)
    at = hip + np.array([0, -.052, d / 2]) @ out

    def swell(v):
        q = v.copy()
        s = np.clip(v[:, 1] / h + .5, 0, 1)
        q[:, 0] *= 1 + .035 * np.sin(np.pi * (1 - s))
        q[:, 2] *= 1 + .20 * np.sin(np.pi * np.clip(1.1 - s, 0, 1)) * (v[:, 2] > 0) * (1 - .5 * (2 * v[:, 0] / w) ** 2)
        q[:, 1] += .006 * np.cos(2 * np.pi * v[:, 0] / w) * (1 - s)
        return q
    fh = .118

    def lid(v):
        q = v.copy()
        s = np.clip(.5 - v[:, 1] / fh, 0, 1)
        q[:, 2] += -.95 * d * smoothstep(.16, 0, s) + .010 * np.sin(np.pi * np.clip(s, 0, 1)) + .002
        q[:, 1] -= .014 * np.sqrt(np.clip(np.cos(np.pi * v[:, 0] / w), 0, 1)) * s ** 2
        q[:, 0] *= 1 - .10 * s ** 4
        return q
    swing = lambda q: hang_on(q, host, hip, .55)
    parts += [swing(block((w, h, d), at, out, .4, paint=panel((w, h), .86), bend=swell)),
              swing(block((w * 1.04, fh, .009), at + np.array([0, h / 2 - fh / 2 + .007, d / 2 + .003]) @ out, out, .5, paint=_flap(w * 1.04, fh), bend=lid))]
    for x in (-.058, .058):
        c = at + np.array([x, -.018, d / 2 + .0165]) @ out
        parts.append(swing(block((.020, .098, .0050), c, out, .4, paint=panel((.020, .098), .72, .0035))))
        parts += [swing(q) for q in buckle(c + np.array([0, -.016, .0034]) @ out, out, (.026, .022), .0018)]
    # Side loops that take the strap.
    for x in (-1, 1):
        c = at + np.array([x * (w / 2 + .002), h / 2 - .022, -.004]) @ out
        parts.append(swing(block((.010, .052, .030), c, out, .4, paint=leather(.78))))
    return Piece("extra:satchel", parts, forbids=["over:coat", "over:cape", "over:shawl"])


def _flap(w, h):
    base = panel((w, h), 1.0, .006)

    def paint(d):
        f = base(d)
        face = d["lz"] > 0
        # Tooled drawing: a compass rose in a border.
        x, y = d["lx"], d["ly"] + .004
        edge = np.minimum(w / 2 - np.abs(x), h / 2 - np.abs(d["ly"]))
        r, a = np.hypot(x, y), np.arctan2(y, x)
        star = r - .023 * (.30 + .70 * np.abs(np.cos(2 * a)) ** 6)
        k = np.maximum(fabric.line(r, .027, .0014), fabric.line(star, 0, .0014)) * face
        k = np.maximum(k, fabric.line(np.where(face, edge, 1), .0105, .0012))
        f["height"] -= .0006 * k
        return fabric.shade(f, .60 * k, (.6, .52, .5))
    return paint


# --- on the face -----------------------------------------------------------------------------------

EYE = (.0462, 1.5535)


def _glass_z(x, y):
    return float(skull.face_point(x, y, 0.0)[2])


def on_head(fig, parts):
    for p in parts:
        p.follow = "head"
    return parts


def _temple(fig, side, start, radius=.0013):
    """Side piece from the rim to behind the ear."""
    x0, y0, z0 = start
    pts = [(side * x0, y0, z0), (side * (x0 + .0075), y0 + .001, z0 - .010), (side * .0850, 1.5635, .030), (side * .0850, 1.5655, -.012), (side * .0835, 1.5610, -.034), (side * .0815, 1.5450, -.044)]
    return cord(fig.head(catmull(np.array(pts), 18)), radius, 6, "metal_trim", fabric.metal, outline=.35)


def _rim(fig, x, y, r, z, wire, turn=.20, squash=1.0, n=32):
    a = np.linspace(0, 2 * np.pi, n, endpoint=False)
    # The glasses curve around the face.
    pts = np.stack([x + np.cos(a) * r, y + np.sin(a) * r * squash, z - turn * (np.abs(x + np.cos(a) * r) - .020)], -1)
    return cord(fig.head(pts), wire, 7, "metal_trim", fabric.metal, closed=True, outline=.45)


def glasses(fig):
    """Round glasses in a thin frame, a little down the nose."""
    y, r, z = 1.5480, .0268, _glass_z(.030, 1.545) + .0105
    x = .0400
    parts = [_rim(fig, s * x, y, r, z, .0015) for s in (1, -1)]
    bridge = [(-.0138, y + .006, z), (-.007, y + .0105, z + .0035), (0, y + .0115, z + .0042), (.007, y + .0105, z + .0035), (.0138, y + .006, z)]
    parts.append(cord(fig.head(catmull(np.array(bridge), 11)), .0014, 6, "metal_trim", fabric.metal, outline=.4))
    for s in (1, -1):
        edge = x + r
        parts.append(_temple(fig, s, (edge, y + .005, z - .20 * (edge - .020))))
        parts.append(lathe([(0, .0016), (.0022, .0010), (.0026, -.001)], fig.head(np.array([[s * edge, y + .005, z + .001 - .20 * (edge - .020)]]))[0], facing([s * .3, 0, 1]), 8, "metal_trim", fabric.metal, outline=.3))
        pad = [(s * .0150, y - .004, z - .001), (s * .0120, y - .006, z - .006)]
        parts.append(cord(fig.head(np.array(pad)), .0011, 5, "metal_trim", fabric.metal, outline=.3))
    return Piece("extra:glasses", on_head(fig, parts), forbids=["extra:monocle", "extra:goggles"])


def monocle(fig):
    """A glass for one eye on a fine chain."""
    y, z, r = 1.5510, _glass_z(.044, 1.548) + .0125, .0265
    parts = [_rim(fig, .0450, y, r, z, .0019, .30)]
    end = np.array([.0450 + r * .92, y - r * .38, z - .30 * (.0450 + r * .92 - .020)])
    loop = [end, end + [.006, -.016, -.010], [.0850, 1.516, .040], [.0860, 1.510, .010], [.0835, 1.523, -.016]]
    path = fig.head(catmull(np.array(loop), 34))
    parts.append(cord(path, .0010, 5, "metal_trim", _chain, scale=.8 + .55 * np.abs(np.sin(np.arange(34) * np.pi / 2)), outline=.25))
    parts.append(lathe([(0, .002), (.0026, .0014), (.0028, -.001)], fig.head(end[None])[0], facing([.4, 0, 1]), 8, "metal_trim", fabric.metal, outline=.3))
    return Piece("extra:monocle", on_head(fig, parts), tags=["fine", "rare"], forbids=["extra:goggles"])


def _chain(d):
    f = fabric.metal(d)
    k = .5 + .5 * np.cos(d["along"] * 2 * np.pi / .0042)
    f["height"] += .0005 * k
    return fabric.shade(f, .55 * (1 - k), (.45, .42, .42))


def goggles(fig):
    """Work goggles pushed up over the hair."""
    dome, C = extras_hats.dome, extras_hats.CENTRE
    g = extras_hats.strap(fig, [(.0125, -.0150), (.0125, .0010), (.0110, .0018), (-.0110, .0018), (-.0125, .0010), (-.0125, -.0150)], .002)
    strap = sheet.outward(extras_hats.worn(fig, g, mat="cloth_leather", paint=strap_paint(.80), hem=5, outline=.6), fig.head(C))
    parts = sheet.sew(fig, [strap])
    for s in (1, -1):
        a = s * 17.5
        c, n = dome(a, 28.0, .0035), unit(dome(a, 28.0, .03) - dome(a, 28.0, 0))
        n = unit(n * [.75, .75, 1])
        f = facing(n)
        at = fig.head(c)
        k = skull.SCALE
        parts.append(lathe(np.array([(.0270, -.010), (.0285, -.004), (.0268, .006), (.0262, .0085)]) * k, at, f, 28, "cloth_leather", leather(.72), outline=.7))
        parts.append(lathe(np.array([(.0262, .0070), (.0282, .0085), (.0284, .0125), (.0268, .0142), (.0238, .0142), (.0230, .0120)]) * k, at, f, 28, "metal_trim", fabric.metal, outline=.5))
        parts.append(lathe(np.array([(0, .0146), (.010, .0140), (.018, .0128), (.0236, .0112)]) * k, at, f, 28, "cloth_accent", _lens, angle=80, outline=0.0))
        for q in range(4):
            t = np.pi / 4 + q * np.pi / 2
            parts.append(lathe([(0, .0014), (.0014, .0008), (.0016, -.001)], at + (np.array([np.cos(t) * .0258, np.sin(t) * .0258, .0140]) * k) @ f, f, 6, "metal_trim", fabric.metal, outline=.2))
    b = fig.head(np.array([dome(-7, 28, .012), dome(0, 28.5, .013), dome(7, 28, .012)]))
    parts.append(cord(catmull(b, 7), .0032, 7, "metal_trim", fabric.metal, outline=.4))
    for p in parts:
        p.follow = "hair"
    return Piece("extra:goggles", parts, tags=["work", "rare", "needs_flat_hair"], forbids=["hat", "hair:braid", "hair:tied"])


def _lens(d):
    """Glass: a light gradient with two drawn reflections."""
    u, v = d["uv"].T
    r, a = np.abs(v) / max(np.ptp(v), 1e-6), (u - u.min()) / max(np.ptp(u), 1e-6) * 2 * np.pi
    x, y = r * np.cos(a), r * np.sin(a)
    n = len(u)
    c = lerp(np.float32([.52, .60, .72]), np.float32([.92, .96, 1.0]), smoothstep(-.9, .9, y + .3 * x)[:, None])
    k = np.maximum(smoothstep(.13, .10, np.abs(x + y * .55 + .12)), smoothstep(.055, .035, np.abs(x + y * .55 - .22)))
    c = lerp(c, np.float32([1, 1, 1]), (.85 * k * (np.hypot(x, y) < .9))[:, None])
    return {"base": c.astype(np.float32), "rough": np.full(n, .18, np.float32), "metal": np.zeros(n, np.float32), "height": np.zeros(n, np.float32)}


def earrings(fig):
    """A stud with a drop below it."""
    parts = []
    for s in (1, -1):
        at = fig.head(np.array([[s * .0835, 1.5185, -.0185]]))[0]
        f = facing([s, .0, .35])
        ring = [(np.cos(a) * .0042, np.sin(a) * .0042 - .0050, .0008) for a in np.linspace(0, 2 * np.pi, 12, endpoint=False)]
        parts += [lathe([(0, .0026), (.0020, .0020), (.0031, .0004), (.0031, -.002)], at, f, 12, "metal_trim", fabric.metal, outline=.3),
                  cord(np.array(ring) @ f + at, .0009, 5, "metal_trim", fabric.metal, closed=True, outline=.3)]
        down = np.stack([f[2], f[0], [0, 1.0, 0]])
        drop = at + np.array([0, -.0098, .0008]) @ f
        parts.append(lathe([(0, .0012), (.0016, .0004), (.0024, -.003), (.0045, -.0095), (.0052, -.0130), (.0044, -.0168), (.0022, -.0190), (0, -.0196)], drop, down, 14, "cloth_accent", _gem, outline=.4))
        parts.append(lathe([(.0010, .0022), (.0024, .0008), (.0030, -.0030), (.0024, -.0028)], drop, down, 10, "metal_trim", fabric.metal, outline=.2))
    return Piece("extra:earrings", on_head(fig, parts), tags=["f"], forbids=["hat:hood"])


def _gem(d):
    p, n = d["pos"], d["nrm"]
    k = smoothstep(.2, .9, n[:, 1] * .5 + n[:, 2] * .6)
    c = lerp(np.float32([.74, .72, .78]), np.float32([1, 1, 1]), k[:, None])
    m = len(p)
    return {"base": c.astype(np.float32), "rough": np.full(m, .16, np.float32), "metal": np.zeros(m, np.float32), "height": np.zeros(m, np.float32)}


# --- around the neck -------------------------------------------------------------------------------

def _drape(fig, b, x, y, off):
    """Point on the front of the clothes at (x, y), `off` metres in front."""
    key = "_cloth_front"
    if key not in b._cache:
        b._cache[key] = b.tree(b.clothed(8), b.weight_of("Head", "upperarm") < .5)
    hit = b._cache[key].ray_cast(Vector((x, y, .6)), Vector((0, 0, -1)))
    return np.array([x, y, (hit[0][2] if hit[0] is not None else .06) + off])


def necklace(fig):
    """Beads on a cord with a pendant, over the top."""
    n = 72
    t = np.linspace(-np.pi, np.pi, n, endpoint=False)

    def make(b):
        k = b.p("neck_01")[1] / fig.p("neck_01")[1]
        out = []
        for a in t:
            deg = np.degrees(a)
            back = b.neck(deg, .10, .0215)
            f = smoothstep(105, 62, abs(deg))
            y = b.p("neck_01")[1] + (.010 - .112 * np.cos(np.clip(a, -np.pi / 2, np.pi / 2)) ** .9) * k
            front = _drape(fig, b, .074 * np.sin(a) * k, y, .0265)
            out.append(lerp(back, front, f))
        q = np.array(out)
        for _ in range(4):
            q = .5 * q + .25 * (np.roll(q, 1, 0) + np.roll(q, -1, 0))
        return q
    at = {name: make(b) for name, b in fig.bodies.items()}
    base = at["base"]
    line = cord(base, .0011, 5, "cloth_leather", leather(.7), closed=True, up=(0, 0, 1), outline=.25)
    line.w = fig.weights(line.v, TRUNK + ("neck_01",))
    ids = np.minimum(np.arange(len(line.v)) // 6, n) % n
    line.morphs = {s: (at[s] - at[p])[ids] for s, p in fig.parents.items()}
    parts = [line]
    front = n // 2

    def ride(q, i):
        q.w = {b: np.full(len(q.v), x[0]) for b, x in fig.weights(base[i][None], TRUNK + ("neck_01",)).items()}
        q.morphs = {s: np.broadcast_to((at[s] - at[p])[i], q.v.shape).copy() for s, p in fig.parents.items()}
        return q
    first = {}
    for i in range(n):
        d = abs(i - front)
        if d > 22 or d < 2:
            continue
        big = d % 4 == 2
        r = .0046 if big else .0030
        tan = unit(base[(i + 1) % n] - base[i - 1])
        a = np.linspace(-1, 1, 7)
        prof = np.column_stack([r * np.sqrt(np.clip(1 - a ** 2, 0, 1)), a * r * .9])
        q = ride(lathe(prof[::-1], base[i], facing(tan, (0, 0, 1)), 8, "cloth_accent" if big else "metal_trim", _gem if big else fabric.metal, angle=80, outline=.3), i)
        q.twin = first.get(big)
        first.setdefault(big, q)
        parts.append(q)
    p = base[front] + [0, -.018, .003]
    f = facing([0, .12, 1])
    parts += [ride(q, front) for q in (
        lathe([(0, .0020), (.0105, .0020), (.0118, .0034), (.0140, .0034), (.0152, .0012), (.0150, -.0022), (0, -.0026)], p, f, 28, "metal_trim", _medal(p, f), outline=.5),
        lathe([(0, .0062), (.0030, .0056), (.0052, .0034), (.0056, .0010)], p, f, 16, "cloth_accent", _gem, angle=80, outline=.3),
        cord(np.array([(np.cos(a) * .0042, np.sin(a) * .0042 + .0178, 0) for a in np.linspace(0, 2 * np.pi, 10, endpoint=False)]) @ f + p, .0011, 5, "metal_trim", fabric.metal, closed=True, outline=.3))]
    return Piece("extra:necklace", parts, tags=["f"], forbids=["extra:neck_scarf", "hat:hood", "over:cape", "over:shawl", "top:blouse", "top:sailor"])


def _medal(at, frame):
    def paint(d):
        f = fabric.metal(d)
        q = (d["pos"] - at) @ frame.T
        a = np.arctan2(q[:, 1], q[:, 0])
        k = .5 + .5 * np.cos(12 * a)
        zone = smoothstep(.0055, .0065, np.hypot(q[:, 0], q[:, 1])) * (q[:, 2] > 0)
        f["height"] += .0004 * k * zone
        return fabric.shade(f, .35 * (1 - k) * zone, (.5, .45, .42))
    return paint


def _scarf_end(d):
    """Knitted, with stripes across the end."""
    f = sheet.woven(d, "knit", .8, .55)
    e = np.abs(d["down"])
    cool = (.78, .80, .90)
    for lo, hi in ((.012, .024), (.032, .036), (.044, .048)):
        fabric.band(f, e, lo, hi, cool, .0002)
    return f


def neck_scarf(fig):
    """A soft scarf: a thick roll around the neck and two ends that swing on the chest."""
    az = np.linspace(-180, 180, 65)
    # Section of the roll from the skin over the top down to the shoulders.
    sect = np.array([(.44, .006), (.50, .012), (.52, .020), (.48, .028), (.40, .034), (.29, .0375), (.17, .0385), (.05, .036), (-.06, .031), (-.12, .024), (-.10, .016)])
    A, T = np.meshgrid(az, sect[:, 0], indexing="ij")
    O = np.broadcast_to(sect[:, 1], T.shape)
    j = np.linspace(0, 1, len(sect))[None]
    r = np.radians(A)
    # Folds run around and dive under each other towards the knot.
    wave = 1 - 2 * (.5 + .5 * np.cos(2 * np.pi * (2.2 * j + .35 * np.sin(r + .8) + .12 * np.sin(3 * r)))) ** 1.8
    body_ = np.sin(np.pi * np.clip(j, 0, 1)) ** .6
    fat = O + (.0052 * wave + .0045 * np.cos(r - .3)) * body_

    def make(b):
        g = b.neck(A, np.maximum(T, 0), fat)
        k = b.p("neck_01")[1] / fig.p("neck_01")[1]
        g[..., 1] += (np.minimum(T, 0) * .16 - .010 * smoothstep(.3, 1, np.cos(r)) * 1.0) * k
        # Lies on the collarbones.
        g[..., 2] += .006 * smoothstep(.2, 1, np.cos(r)) * smoothstep(.3, .9, j)
        return g

    def paint(d):
        f = sheet.woven(d, "knit", .8, .55)
        size = d["along"].max() / 26
        stripe = smoothstep(.10, .06, np.abs((d["along"] / size) % 1 - .5))
        return fabric.tint(f, (.78, .80, .90), .55 * stripe)
    ring = sheet.Patch(sheet.every(fig, make), "cloth_main", paint, dip=np.clip(-wave, 0, 1) * body_, weights=lambda p: fig.weights(p, ("neck_01", "spine_03", "Head", "clavicle_l", "clavicle_r")), outline=.8)
    sheet.outward(ring, ring.grids["base"].mean((0, 1)) + [0, 0, 0])
    patches = [ring]
    n, cols = 18, 9
    s = np.linspace(0, 1, n)[None]
    x = np.linspace(-.5, .5, cols)[:, None]
    for side, top, low, wide in ((1, (.012, 1.362), (.046, 1.045), .074), (0, (-.004, 1.358), (-.050, 1.100), .070)):
        lie = .004 if side else .0

        def strip(b, turn=1):
            k = b.p("neck_01")[1] / fig.p("neck_01")[1]
            y = lerp(top[1], low[1], s) * k
            cx = lerp(top[0], low[0], smoothstep(0, .8, s)) * k
            w = wide * k * lerp(.42, 1.0, smoothstep(0, .45, s))
            X = cx + x * w
            z = np.array([_drape(fig, b, cx[0, i], y[0, i], .024 + lie)[2] for i in range(n)])
            start = float(b.neck(0.0, .12, .040)[2])
            z = np.maximum(np.maximum.accumulate(z), start + .004 * np.minimum(1, 6 * s[0]))
            z = np.convolve(np.pad(z, 2, mode="edge"), [.1, .2, .4, .2, .1], "valid")
            fold = (.0050 * np.cos(x * 2 * np.pi * 1.6 + 1.2 + 1.5 * s) - .010 * (2 * x) ** 2 * lerp(1, .4, s)) * lerp(.8, 1, s)
            g = np.stack(np.broadcast_arrays(X, y - .006 * np.cos(x * 9), z[None] + fold), -1)
            nr = bgeo.grid_normals(g)
            nr = nr * np.sign(nr[..., 2].sum())
            g = g + nr * .0016 * turn
            return g if turn > 0 else g[::-1]
        fold = np.cos(x * 2 * np.pi * 1.6 + 1.2 + 1.5 * s)
        how = lambda p, side=side: garments.scarf_weights(fig, p, side, .02)
        p = sheet.Patch(sheet.every(fig, strip), "cloth_main", _scarf_end, dip=np.clip(-fold, 0, 1) * .8, weights=how, share=2 + 2 * side, outline=.8)
        q = sheet.Patch(sheet.every(fig, lambda b: strip(b, -1)), "cloth_main", _scarf_end, weights=how, share=3 + 2 * side, outline=0.0, density=.45)
        c = p.grids["base"].mean((0, 1))
        patches += [sheet.outward(p, c - [0, 0, .5]), sheet.outward(q, c + [0, 0, .5])]
        # Edges close both sides, tassels hang from the lower one.
        g0, g1 = p.grids, {k: g[::-1] for k, g in q.grids.items()}
        rim = lambda g: np.concatenate([g[0, :], g[1:, -1], g[-1, -2::-1]])
        edge = sheet.Patch({k: np.stack([rim(g0[k]), rim(g1[k])], 1) for k in g0}, "cloth_main", lambda d: fabric.cloth(d, "knit"), weights=how, share=6 + side, outline=0.0, density=.5)
        patches.append(sheet.outward(edge, c))
    parts = sheet.sew(fig, patches)
    for host, back in ((parts[1], -1), (parts[4], -1)):
        g = host.v.reshape(cols, n, 3)
        low = bgeo.resample(g[:, -1], 13)
        for i, p in enumerate(low):
            q = cord(np.array([p + [0, .004, -.0015], p + [0, -.012, -.001], p + [.0015 * (-1) ** i, -.030, -.001 + .002 * (i % 2)]]), .0021, 5, "cloth_main", lambda d: fabric.cloth(d, "knit"),
                     scale=[1, .9, 1.25], outline=.4).ride(host)
            q.twin = None if i == 0 else parts[-i]
            parts.append(q)
    knot = parts[0]
    at = np.array([.006, fig.p("neck_01")[1] - .012, float(fig.base.neck(0.0, .12, .044)[2])])
    b = block((.046, .044, .030), at, facing([.1, .1, 1]), .75, "cloth_main", lambda d: sheet.woven(d, "knit", .8)).rigid_ride(knot, at)
    return Piece("extra:neck_scarf", parts + [b], forbids=["hat:hood", "over:cape", "over:shawl"])
