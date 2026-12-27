"""Shoes. The upper is one grid from the sole over the instep to the opening and up the shaft, the
sole another one. Everything is drawn on the left foot of the base body, in its own frame."""

import numpy as np
from mathutils import Vector

import fabric
from kits import bgeo
from piece import Piece
from pieces import bottoms_sheet as sheet

smoothstep, lerp, unit, catmull = bgeo.smoothstep, bgeo.lerp, bgeo.unit, bgeo.catmull
bump = sheet.bump
# Outline of the sole seen from above: metres outwards from the ankle and forwards.
OUTLINE = [(0, -.081), (.021, -.073), (.031, -.045), (.031, -.005), (.037, .035), (.0435, .065), (.041, .094), (.028, .118), (.004, .133), (-.022, .126),
           (-.040, .103), (-.0465, .072), (-.040, .036), (-.029, 0), (-.028, -.045), (-.020, -.073)]
COLUMNS = 44
SOCK = .0018


def shoes(fig):
    return [sandals(fig), low(fig), ankle(fig), tall(fig), wrapped(fig)]


class Foot:
    """Where the foot of a body is, relative to the one of the base."""

    def __init__(self, body, base=None):
        v = body._cache["modest"]
        q = v[(body.weight_of("foot_l", "ball_l") > .5)]
        self.body, self.x, self.y = body, body.p("foot_l")[0], body.p("foot_l")[1]
        self.z0, self.z1, self.wide = q[:, 2].min(), q[:, 2].max(), np.ptp(q[q[:, 1] < .05 * self.y / .082, 0])
        self.ref = base or self

    def __call__(self, side, y, z):
        """Frame of the base foot -> design space of this body."""
        r = self.ref
        k = (self.z1 - self.z0) / (r.z1 - r.z0)
        return np.stack(np.broadcast_arrays(self.x + side * self.wide / r.wide, y * self.y / r.y, self.z0 + (z - r.z0) * k), -1)


def feet(fig):
    if not hasattr(fig, "_cloth_feet"):
        base = Foot(fig.base)
        fig._cloth_feet = {n: Foot(b, base) for n, b in fig.bodies.items()}
    return fig._cloth_feet


def outline(grow=0.0, n=COLUMNS, keys=OUTLINE):
    """Closed curve from the heel over the outer side, first point repeated."""
    q = catmull(np.asarray(keys, float), n, closed=True)
    t = np.roll(q, -1, 0) - np.roll(q, 1, 0)
    q = q + unit(np.column_stack([-t[:, 1], t[:, 0]])) * -np.sign(_area(q)) * grow
    return np.vstack([q, q[:1]])


def _area(q):
    return (q[:, 0] * np.roll(q[:, 1], -1) - q[:, 1] * np.roll(q[:, 0], -1)).sum()


def _azimuth(n=COLUMNS):
    """Azimuth on the leg for every column of the outline; continuous, heel = 180 down to -180."""
    q = outline(0, n)
    a = np.unwrap(np.arctan2(q[:, 0], q[:, 1] + .032))
    a = np.degrees(a - a[0]) + 180
    return .45 * a + .55 * np.linspace(180, -180, n + 1)


def upper(fig, shaft, opening=.088, toe=.046, instep=.074, bottom=.012, sole=.0, inside=.03, wrinkle=None, mat="cloth_leather", paint=None, dip_front=.0,
          rows=13, thick=.0028, puff=0.0, off0=None):
    """shaft     (height, distance to the skin) from the opening upwards; the last row is the brim
    opening   height where the instep meets the leg; `dip_front` metres higher in front
    toe, instep   height of the toe cap and of the middle of the foot
    wrinkle   function (y, azimuth) -> metres on shaft and instep"""
    q = outline(0)
    az = _azimuth()
    front = np.clip(np.cos(np.radians(az)), 0, 1)[:, None] ** .8
    s = np.linspace(0, 1, rows) ** 1.35
    side = np.interp(s, [0, .06, .2, .5, .8, 1], [0, .22, .48, .80, .94, 1])
    ahead = lambda top: np.interp(s, [0, .035, .10, .22, .42, .66, .85, 1], np.r_[[bottom, bottom + .45 * (toe - bottom), bottom + .84 * (toe - bottom), toe], [lerp(toe, instep, .55), instep, lerp(instep, top, .52), top]])
    shaft = np.asarray(shaft, float)
    up = shaft[:, 0]
    brim = up[-1]
    turned = brim - np.array([.0, inside])
    y_leg = np.r_[up, turned]
    o_leg = np.r_[shaft[:, 1], shaft[-1, 1] - thick, shaft[-1, 1] - thick - .0006]
    n = len(q)
    A = np.broadcast_to(az[:, None], (n, rows + len(y_leg)))

    def make(b):
        foot, leg = feet(fig)[b.name], sheet.legs(fig)[b.name]
        def ring(y, off):
            y = sheet.level(b, y)
            low_y = sheet.level(b, .092)
            r = leg.radius(y, A[:, :1])
            r = np.where(y < low_y, np.minimum(r, leg.radius(low_y, A[:, :1]) + .30 * (low_y - y)), r)
            return leg.point(y, A[:, :1], r + off)
        first = up[0] + dip_front * front * 1.0
        e = ring(first, shaft[0, 1])
        o = foot(q[:, :1], bottom, q[:, 1:])
        plan = lerp(o, e, s[None, :, None])
        top = first
        h_side = bottom + (top - bottom) * side[None]
        h_front = np.stack([ahead(t) for t in np.broadcast_to(top, (n, 1))[:, 0]])
        h = lerp(h_side, h_front, smoothstep(.25, .85, front))
        plan[..., 1] = foot(0, h, 0)[..., 1]
        # The last row is exactly the ring of the leg.
        plan[:, -1] = e[:, 0]
        # Sides bulge a little over the sole.
        out = unit(np.column_stack([np.gradient(o[:, 0, 2]), 0 * az, -np.gradient(o[:, 0, 0])]))
        out = out * np.sign((out * (o[:, 0] - o[:, 0].mean(0))).sum())
        plan = plan + out[:, None] * ((.0022 + puff) * np.sin(np.pi * np.clip(s / .30, 0, 1)))[None, :, None]
        legs = [ring(y + dip_front * front * (1 - smoothstep(up[0], up[0] + .05, y)), o_) for y, o_ in zip(y_leg[1:], o_leg[1:])]
        g = np.concatenate([plan] + legs, 1)
        if wrinkle is not None:
            nr = -bgeo.grid_normals(g) * 1.0
            nr = nr * np.sign((nr[:, 0] * out).sum())
            g = g + nr * W[..., None]
        return g
    base_y = np.concatenate([np.broadcast_to(bottom + (up[0] - bottom) * np.linspace(0, 1, rows), (n, rows)), np.broadcast_to(y_leg[1:], (n, len(y_leg) - 1))], 1)
    A = A[:, :base_y.shape[1]]
    step = np.concatenate([np.broadcast_to(s, (n, rows)), np.ones((n, len(y_leg) - 1))], 1)
    W = np.zeros(base_y.shape) if wrinkle is None else wrinkle(base_y, A, step)
    W[:, -2:], W[:, 0] = 0, 0
    grids = sheet.every(fig, make)
    g = grids["base"]
    attrs = {"az": A, "y": g[..., 1], "z": g[..., 2], "side": g[..., 0] - fig.p("foot_l")[0], "step": step}
    return sheet.Patch(grids, mat, paint, attrs=attrs, dip=np.clip(-W / .004, 0, 1), hem=base_y.shape[1] - 3, outline=.9 * (np.arange(base_y.shape[1]) < base_y.shape[1] - 3) + 0 * W)


def sole(fig, height=.012, heel=0.0, grow=.0035, mat="cloth_leather", paint=None, arch=.006, rows_in=3):
    """The sole: a rand around, closed below, hollow under the arch. `heel`: extra thickness there."""
    q = outline(0)
    out = outline(grow)
    c = np.array([0.0, .025])
    ring = [(.985, height + .0010), (1.0, height + .0006), (1.0, height * .55), (.985, .0012), (.95, 0)] + [(k, 0) for k in np.linspace(.95, .12, rows_in + 1)[1:]]
    k, y = np.array(ring).T
    P = lerp(q[:, None], out[:, None], np.clip((k - .9) / .1, 0, 1)[None, :, None])
    P = c + (P - c) * np.where(k > .94, 1, k)[None, :, None]
    Y = np.broadcast_to(y, P.shape[:2]).copy()
    hollow = bump(P[..., 1], .012, .026) * arch * (Y < .006)
    Y = Y + hollow
    if heel:
        # A block below the heel; the sole rises in front of it.
        Y = np.where(Y > .006, Y, np.where(P[..., 1] < -.018, Y, Y + heel * smoothstep(.085, .02, P[..., 1])))
    grids = sheet.every(fig, lambda b: feet(fig)[b.name](P[..., 0], Y, P[..., 1]))
    return sheet.Patch(grids, mat, paint, flip=True, attrs={"y": Y, "z": P[..., 1], "k": np.broadcast_to(k, Y.shape)}, density=.7, share=2)


def rind(d):
    """Stacked leather or cork at the edge of the sole."""
    f = fabric.cloth(d, "leather", .3)
    f["base"] = f["base"] * .62
    fabric.shade(f, .5 * fabric.line(d["y"], .0065, .0014))
    fabric.stitches(f, d["y"], d["along"], .0112, .006, .0012, (1, .95, .85))
    f["rough"][:] = .8
    return f


def foot_weights(fig, p):
    w = fig.weights(p, ("calf_l", "foot_l", "ball_l", "thigh_l"))
    # The toes bend together, however wide the shoe is.
    k = smoothstep(.050, .105, p[:, 2]) * smoothstep(.14, .09, p[:, 1])
    low = np.clip(w.get("foot_l", 0) + w.get("ball_l", 0), 0, 1)
    return {**w, "foot_l": low * (1 - k), "ball_l": low * k}


def pair(fig, name, patches, extras, hides, tags=(), forbids=(), soft=1):
    parts = sheet.sew(fig, patches, lambda p: foot_weights(fig, p), soft)
    extras = extras(parts) if callable(extras) else extras
    parts = parts + list(extras)
    return Piece(name, parts + [p.mirrored() for p in parts], hides=list(hides), tags=list(tags), forbids=list(forbids))


def _toes(d, f, at=.075, wing=0.0):
    """Toe cap: a seam across the front of the foot."""
    x = d["z"] - at - wing * bump(d["side"], 0, .012) + 6 * d["side"] ** 2
    fabric.seam(f, x, 0, .0011, .0007)
    fabric.stitches(f, x, d["side"], .0040, .0045, .0010)
    return x


def _boot(kind="leather", shine=.46):
    def paint(d):
        f = fabric.cloth(d, kind, .5)
        f["rough"][:] = shine
        fabric.shade(f, .42 * smoothstep(.1, 1, d["dip"]), (.62, .60, .62))
        # Darker at the welt, polished on the toe.
        fabric.shade(f, .5 * smoothstep(.026, .013, d["y"]), (.6, .58, .6))
        fabric.tint(f, (1, 1, 1), .35 * bump(d["z"], .100, .018) * smoothstep(.030, .045, d["y"]))
        return f
    return paint


# --- the five --------------------------------------------------------------------------------------

def sock(fig, top=.150, frill=True):
    """Short stocking inside of low shoes: covers the border between foot and leg."""
    rows = [(top, SOCK + .0004), (top - .004, SOCK + .0014), (top - .020, SOCK + .0014), (top - .023, SOCK)] + [(y, SOCK) for y in np.linspace(top - .032, .066, 9)]
    rows = [(top - .02, SOCK - .002)] + rows

    def paint(d):
        f = fabric.cloth(d, "knit", .2)
        rib = .5 + .5 * np.cos(d["along"] * 2 * np.pi / .0046)
        f["height"] += .0004 * rib
        fabric.shade(f, .25 * (1 - rib) + .5 * fabric.line(d["y"], top - .0235, .002))
        return fabric.band(f, d["y"], top - .016, top - .009, (.72, .76, .86))
    return sheet.tube(fig, rows, 28, mat="cloth_second", paint=paint, density=.8, weights=lambda p: sheet.leg_weights(fig, p, True))


def lace(host, rows, half=.012, z0=None, radius=.0014, mat="cloth_second", bow=True):
    """Laces across the instep of the upper `host` (a patch): crosses between two rows of eyelets."""
    del z0
    g = host.grids["base"]
    mid = int(np.argmin(np.abs(host.attrs["az"][:, 0])))
    n = -bgeo.grid_normals(g)
    if n[mid, 6, 1] < 0:
        n = -n
    out = []
    paint = lambda d: fabric.cloth(d, "cotton")
    def at(j, x, lift):
        """Point `x` metres outwards from the middle of row j."""
        j = float(j)
        a, t = int(np.floor(j)), j - np.floor(j)
        line = lerp(g[:, a], g[:, a + 1], t)
        nr = lerp(n[:, a], n[:, a + 1], t)
        k = np.interp(x, *_sorted(line[mid - 8:mid + 9, 0] - line[mid, 0], np.arange(mid - 8, mid + 9)))
        i = int(np.clip(np.floor(k), 0, len(line) - 2))
        return lerp(line[i], line[i + 1], k - i) + unit(lerp(nr[i], nr[i + 1], k - i)) * lift
    for j, k in zip(rows[:-1], rows[1:]):
        for s in (1, -1):
            x = np.linspace(-1, 1, 7)
            pts = [at(lerp(j, k, (t + 1) / 2), s * t * half, .0014 + .0016 * (1 - t * t) + (.0010 if s > 0 else 0)) for t in x]
            out.append(sheet.cord(pts, radius, 5, mat, paint, outline=.4))
    if bow:
        top = at(rows[-1], 0, .003)
        for s in (1, -1):
            loop = [(0, 0, 0), (.010 * s, .006, .006), (.022 * s, .003, .010), (.020 * s, -.006, .011), (.008 * s, -.002, .006), (0, 0, .001)]
            out.append(sheet.cord(catmull(np.array(loop), 12) + top, radius * 1.15, 5, mat, paint, outline=.4))
            tail = [(0, 0, .001), (.007 * s, -.006, .008), (.012 * s, -.016, .013), (.015 * s, -.026, .018)]
            out.append(sheet.cord(catmull(np.array(tail), 8) + top, radius * 1.1, 5, mat, paint, outline=.4))
        out.append(sheet.block((.007, .006, .006), top, r=.8, mat=mat, paint=paint, outline=.4))
    return out


def _sorted(x, y):
    i = np.argsort(x)
    return x[i], y[i]


def buckle(at, out, size=(.018, .015), wire=.0014, up=(0, 1, 0), prong=True):
    """Rectangular frame with a prong."""
    f = sheet.facing(out, up)
    a, b = size[0] / 2, size[1] / 2
    c = .3 * min(a, b)
    q = [(a, -b + c), (a, b - c), (a - c, b), (-a + c, b), (-a, b - c), (-a, -b + c), (-a + c, -b), (a - c, -b)]
    pts = np.array([(x, y, 0) for x, y in q]) @ f + at
    parts = [sheet.cord(pts, wire, 6, "metal_trim", fabric.metal, closed=True, up=f[2], outline=.4)]
    if prong:
        parts.append(sheet.cord(np.array([(-a, 0, 0), (0, 0, .0016), (a, 0, .0004)]) @ f + at, wire * .75, 5, "metal_trim", fabric.metal, up=f[2], outline=.3))
    return parts


def low(fig):
    """Low shoes with a strap and a buckle, worn over short stockings."""
    def paint(d):
        f = _boot()(d)
        x = _toes(d, f, .083, .010)
        # Punched holes along the cap.
        s = (d["side"] / .0062 + .5) % 1 - .5
        hole = np.hypot(s * .0062, x + .0052)
        fabric.shade(f, .8 * smoothstep(.0014, .0008, hole) * (d["z"] > .04))
        f["height"] -= .0007 * smoothstep(.0014, .0008, hole)
        fabric.seam(f, np.where(d["z"] < .02, d["z"] + .030 - .5 * (d["y"] - .03), 1), 0, .0011, .0006)
        rim = np.abs(d["down"])
        return fabric.stitches(f, rim, d["along"], .0045, .0045, .0011)
    body = upper(fig, [(.074, .0085), (.078, .0085)], toe=.040, instep=.058, dip_front=-.004, inside=.012, paint=paint)
    parts = [body, sole(fig, heel=.0065, paint=rind), sock(fig)]

    def strap(b):
        """Over the instep, from side to side."""
        foot = feet(fig)[b.name]
        t = np.linspace(-1, 1, 21)[:, None]
        y = np.interp(np.abs(t), [0, .35, .7, 1], [.0865, .0815, .063, .040]) + .0
        side = np.sign(t) * np.interp(np.abs(t), [0, .35, .7, 1], [0, .017, .029, .0375])
        w = np.linspace(-.0075, .0075, 4)[None]
        wide = 1 + .0 * t
        z = .021 + .010 * (1 - np.abs(t) ** 2) + w * .82 * wide
        return foot(side, y - w * .62 * (1 - .5 * np.abs(t)), z)
    paint_strap = lambda d: fabric.stitches(_flat(d), np.minimum(d["top"], np.abs(d["down"])), d["along"], .0028, .0042, .001)
    band = sheet.Patch(sheet.every(fig, strap), "cloth_leather", paint_strap, flip=False, share=3)
    under = {k: g - _lift(g, .0026) for k, g in band.grids.items()}
    sides = [sheet.Patch({k: np.stack([band.grids[k][:, j], under[k][:, j]], 1) for k in under}, "cloth_leather", _flat, flip=j == 0, share=4) for j in (0, -1)]
    parts += [band, *sides]

    def more(sewn):
        at = band.grids["base"][16].mean(0)
        out = _lift(band.grids["base"], 1.0)[16].mean(0)
        along = unit(band.grids["base"][16, -1] - band.grids["base"][16, 0])
        return [p.rigid_ride(sewn[3], at) for p in buckle(at + out * .0016, out, (.015, .019), up=along)]
    return pair(fig, "shoes:low", parts, more, ["feet"], ["fine"])


def _lift(g, d):
    n = bgeo.grid_normals(g)
    c = g.mean((0, 1)) - [0, .04, 0]
    return n * np.sign((n * (g - c)).sum()) * d


def _flat(d):
    f = fabric.cloth(d, "leather", .3)
    f["rough"][:] = .5
    return f


def ankle(fig):
    """Laced ankle boots with a turned cuff."""
    def paint(d):
        f = _boot("suede", .8)(d)
        _toes(d, f, .080)
        # Tongue under the laces.
        near = np.abs(d["az"]) / 57.3 * .036
        zone = (d["step"] > .40) & (d["y"] < .152)
        edge = np.where(zone, np.abs(d["side"] + .002) - .0135, 1)
        inner = np.where(zone & (near < .05), smoothstep(.001, -.001, edge), 0)
        fabric.shade(f, .28 * inner), fabric.shade(f, .55 * fabric.line(edge, .0, .0022))
        fabric.stitches(f, edge, d["y"] + d["z"], .0055, .005, .0011)
        heel = np.where(d["z"] < .03, d["z"] + .026 - .45 * (d["y"] - .03), 1)
        fabric.seam(f, heel, 0, .0012, .0006), fabric.stitches(f, heel, d["y"], -.004, .005, .0011)
        cuff = smoothstep(.1545, .1565, d["y"])
        return fabric.tint(f, (1, .985, .95), .6 * cuff)

    def wrinkle(y, a, s):
        r = np.radians(a)
        return .0024 * bump(y, .098, .020) * (1 - 2 * (.5 + .5 * np.cos((y + .007 * np.cos(r) + .004 * np.sin(2 * r)) * 2 * np.pi / .021)) ** 1.8)
    shaft = [(.090, .0100), (.098, .0098), (.106, .0098), (.114, .0100), (.124, .0105), (.135, .0112), (.146, .0118), (.153, .0125), (.1535, .0172), (.160, .0190), (.172, .0194), (.180, .0184), (.183, .0160)]
    body = upper(fig, shaft, toe=.046, instep=.070, wrinkle=wrinkle, paint=paint, dip_front=.004)
    more = lambda sewn: [p.ride(sewn[0]) for p in lace(body, [7.6, 8.8, 10.0, 11.2, 12.6, 15.0], .0125)]
    return pair(fig, "shoes:ankle", [body, sole(fig, .013, .008, paint=rind)], more, ["feet"], ["work"])


def tall(fig):
    """Boots to below the knee with a turned top and a strap at the ankle."""
    def paint(d):
        f = _boot()(d)
        _toes(d, f, .078, .006)
        r = np.where(d["y"] > .10, 1.0, 0)
        for s in (90, -90):
            fabric.seam(f, np.where(r > 0, (d["az"] - s) / 57.3 * .05, 1), 0, .0012, .0006)
        fabric.seam(f, np.where(d["z"] < .03, d["z"] + .024 - .5 * (d["y"] - .03), 1), 0, .0012, .0006)
        top = smoothstep(.3615, .3635, d["y"])
        fabric.tint(f, (1, .97, .92), .65 * top)
        return fabric.stitches(f, d["y"], d["along"], .3690, .0065, .0013, (.8, .75, .7))

    def wrinkle(y, a, s):
        r = np.radians(a)
        k = 1 - 2 * (.5 + .5 * np.cos((y + .010 * np.cos(r) + .006 * np.sin(2 * r + 1)) * 2 * np.pi / .028)) ** 1.9
        return (.0034 * bump(y, .122, .036) + .0008 * bump(y, .24, .05)) * k
    y = np.r_[np.linspace(.090, .185, 14), np.linspace(.200, .355, 10)]
    shaft = [(v, np.interp(v, [.09, .13, .25, .355], [.0105, .0142, .0124, .0128])) for v in y]
    shaft += [(.3605, .0130), (.3608, .0168), (.370, .0184), (.385, .0190), (.400, .0194), (.408, .0186), (.411, .0165)]
    body = upper(fig, shaft, toe=.045, instep=.071, wrinkle=wrinkle, paint=paint, dip_front=.003)

    band_rows = [(.1180, .0136), (.1175, .0162), (.1115, .0172), (.1055, .0164), (.1050, .0134)]
    tilt = lambda y, a: 0 * a
    band = sheet.tube(fig, band_rows, 36, tilt, mat="cloth_leather", paint=lambda d: fabric.stitches(_dark(d), np.minimum(d["top"], np.abs(d["down"])), d["along"], .0048, .0048, .0011),
                      weights=lambda p: sheet.leg_weights(fig, p, True))
    def more(sewn):
        a = 62.0
        leg = sheet.legs(fig)["base"]
        p = leg.point(.1115, a, leg.radius(.1115, a) + .0182)
        o = np.array([np.sin(np.radians(a)), 0, np.cos(np.radians(a))])
        return [q.rigid_ride(sewn[2], p) for q in buckle(p, o, (.018, .020))]
    return pair(fig, "shoes:tall", [body, sole(fig, .013, .012, paint=rind), band], more, ["feet"], [])


def _dark(d):
    f = _flat(d)
    f["base"] = f["base"] * .72
    return f


def wrapped(fig):
    """Soft shoes with strips of cloth wound up the shin."""
    def paint(d):
        f = sheet.woven(d, "canvas", .6, .4)
        _toes(d, f, .070, .012)
        mid = np.where(d["step"] < .7, d["side"] + .002, 1)
        return fabric.seam(f, np.where(d["z"] > .07, mid, 1), 0, .0012, .0008)
    body = upper(fig, [(.090, .0075), (.100, .0070), (.110, .0060)], toe=.040, instep=.066, puff=.001, inside=.01, mat="cloth_main", paint=paint)
    turns, pitch, wide = 7.4, .0262, .037
    t = np.linspace(0, turns, int(turns * 19))[:, None]
    s = np.linspace(0, 1, 5)[None]
    lead = np.minimum(t / turns, 1)
    # Upper edge under the next turn, lower edge on top of the last one: it sheds the rain.
    y = .082 + t * pitch + wide * (1 - s) + .0028 * np.sin(t * 5.1) - .5 * pitch
    off = .0066 + .0062 * s * smoothstep(0, .12, s) + .0010 * np.sin(np.pi * s) + .0006 * np.sin(t * 9 + 5 * s)
    off = off + .0012 * smoothstep(.03, .0, lead)
    az = 100 - 360 * t

    def make(b):
        leg = sheet.legs(fig)[b.name]
        Y = sheet.level(b, y)
        lo = sheet.level(b, .092)
        r = np.where(Y < lo, np.minimum(leg.radius(Y, az), leg.radius(lo, az) + .4 * (lo - Y)), leg.radius(Y, az))
        g = leg.point(Y, np.broadcast_to(az, Y.shape), r + off)
        under = leg.point(Y[:, -1:], az, (r + off)[:, -1:] - .0032)
        return np.concatenate([g, under], 1)

    def strip(d):
        f = sheet.woven(d, "linen", .9, .3)
        fabric.shade(f, .60 * smoothstep(.016, .0, d["top"]))
        line = .5 + .5 * np.sin(d["along"] * 2 * np.pi / .052 + 3 * np.sin(d["along"] * 31) + d["top"] * 60)
        fabric.shade(f, .16 * line ** 3)
        return fabric.stitches(f, np.abs(d["down"]), d["along"], .0045, .006, .0011)
    n = len(t)
    cuts = np.linspace(0, n - 1, 5).astype(int)
    g = sheet.every(fig, make)
    wound = [sheet.Patch({k: q[a:b + 1] for k, q in g.items()}, "cloth_second", strip, flip=True, share=5, weights=lambda p: sheet.leg_weights(fig, p, True))
             for a, b in zip(cuts, cuts[1:])]
    sock_ = sheet.tube(fig, [(v, .0052) for v in np.linspace(.285, .09, 9)], 24, mat="cloth_main", paint=lambda d: fabric.shade(fabric.cloth(d, "canvas"), np.full(len(d["pos"]), .5)), density=.35,
                       weights=lambda p: sheet.leg_weights(fig, p, True))
    leather = sole(fig, .0085, 0, .0020, paint=rind)

    def more(sewn):
        # The end of the strip is tucked in and tied.
        leg = sheet.legs(fig)["base"]
        out = []
        paint_ = lambda d: fabric.cloth(d, "linen")
        tie = np.linspace(-180, 180, 36, endpoint=False)
        q = leg.point(np.full(36, .262), tie, leg.radius(.262, tie) + .0135)
        out.append(sheet.cord(q, .0022, 6, "cloth_accent", paint_, closed=True, up=(0, 1, 0)).ride(sewn[2]))
        k = leg.point(.262, 70, leg.radius(.262, 70) + .015)
        out.append(sheet.block((.010, .009, .008), k, sheet.facing([.94, 0, .34]), r=.8, mat="cloth_accent", paint=paint_).rigid_ride(sewn[2], k))
        for s in (1, -1):
            tail = np.array([(0, 0, 0), (.006 * s, -.014, .003), (.004 * s, -.030, .002), (.010 * s, -.046, .003)])
            out.append(sheet.cord(catmull(tail, 9) @ sheet.facing([.94, 0, .34]) + k, .0020, 5, "cloth_accent", paint_, scale=np.linspace(1, 1.5, 9)).ride(sewn[2]))
        return out
    return pair(fig, "shoes:wrapped", [body, leather, *wound, sock_], more, ["feet"], ["plain"])


def sandals(fig):
    """Flat sandals: two straps over the foot, one around the ankle. The foot stays visible."""
    trees = {n: b.tree(b._cache["modest"], b.weight_of("foot_l", "ball_l", "calf_l") > .5) for n, b in fig.bodies.items()}

    def strap(z0, lean, wide, off=.0016, span=(-8, 188), n=25):
        """Band across the foot in the plane z = z0 + lean * height."""
        a = np.radians(np.linspace(*span, n))

        def make(b):
            foot, out = feet(fig)[b.name], []
            for w in np.linspace(-wide / 2, wide / 2, 4):
                row = []
                for t in a:
                    o = foot(-.004, .012, z0 + w)
                    d = unit(np.array([np.cos(t), np.sin(t), lean * np.sin(t)]))
                    hit = trees[b.name].ray_cast(Vector(o), Vector(d), .12)
                    row.append(o + d * ((hit[3] if hit[0] is not None else .04) + off + .0016))
                row = np.array(row)
                for _ in range(3):
                    row[1:-1] = .5 * row[1:-1] + .25 * (row[:-2] + row[2:])
                out.append(row)
            return np.stack(out, 1)
        g = sheet.every(fig, make)
        # The straps lie on the skin again after smoothing.
        under = {k: q - _lift(q, .0034) for k, q in g.items()}
        paint = lambda d: fabric.stitches(_flat(d), np.minimum(d["top"], np.abs(d["down"])), d["along"], .0028, .0042, .001)
        top = sheet.Patch(g, "cloth_leather", paint, share=3)
        edges = [sheet.Patch({k: np.stack([g[k][:, j], under[k][:, j]], 1) for k in g}, "cloth_leather", _flat, flip=j == 0, share=4) for j in (0, -1)]
        c = g["base"].mean((0, 1)) - [0, .03, 0]
        return [sheet.outward(q, c) for q in (top, *edges)]
    straps = strap(.066, -.10, .017) + strap(.034, -.30, .014)
    ring = sheet.tube(fig, [(.106, .0004), (.1058, .0036), (.100, .0040), (.0942, .0036), (.094, .0004)], 32, mat="cloth_leather",
                      paint=lambda d: fabric.stitches(_flat(d), np.minimum(d["top"], np.abs(d["down"])), d["along"], .0052, .0042, .001), weights=lambda p: sheet.leg_weights(fig, p, True))
    # A strip from the heel to the ankle holds it.
    def heel(b):
        leg, foot = sheet.legs(fig)[b.name], feet(fig)[b.name]
        y = np.linspace(.100, .010, 8)
        out = []
        for a in (166, 172, 188, 194):
            y_ = sheet.level(b, y)
            t = [trees[b.name].ray_cast(Vector((foot.x, v, foot(0, 0, -.03)[2])), Vector((np.sin(np.radians(a)), 0, np.cos(np.radians(a)))), .12) for v in y_]
            r = np.array([h[3] if h[0] is not None else np.nan for h in t])
            r = np.where(np.isfinite(r), r, np.nanmean(r)) + (.0030 if a in (172, 188) else .0006)
            out.append(np.stack([foot.x + np.sin(np.radians(a)) * r, y_, foot(0, 0, -.03)[2] + np.cos(np.radians(a)) * r], -1))
        del leg
        return np.stack(out)
    back = sheet.Patch(sheet.every(fig, heel), "cloth_leather", _flat, share=6)
    sheet.outward(back, back.grids["base"].mean((0, 1)) + [0, 0, .05])
    patches = [sole(fig, .0085, 0, .004, paint=rind, arch=.003), _bed(fig), *straps, ring, back]

    def more(sewn):
        a = 70.0
        leg = sheet.legs(fig)["base"]
        p = leg.point(.100, a, leg.radius(.100, a) + .0052)
        o = np.array([np.sin(np.radians(a)), 0, np.cos(np.radians(a))])
        return [q.rigid_ride(sewn[-2], p) for q in buckle(p, o, (.012, .015), .0011)]
    return pair(fig, "shoes:sandals", patches, more, [], ["plain"], soft=0)


def _bed(fig):
    """Upper side of a sandal, a little lower than its rim."""
    q = outline(.0030)
    k = np.array([1.0, .96, .90, .6, .25, .02])
    c = np.array([0.0, .025])
    P = c + (q[:, None] - c) * k[None, :, None]
    Y = np.broadcast_to(np.array([.0090, .0092, .0078, .0072, .0070, .0070]), P.shape[:2])
    paint = lambda d: fabric.shade(fabric.stitches(_flat(d), d["k"], d["along"], .93, .005, .012), .25 * smoothstep(.95, .5, d["k"]))
    return sheet.Patch(sheet.every(fig, lambda b: feet(fig)[b.name](P[..., 0], Y, P[..., 1])), "cloth_leather", paint, flip=False, attrs={"k": np.broadcast_to(k, Y.shape), "y": Y}, density=.7, share=7)
