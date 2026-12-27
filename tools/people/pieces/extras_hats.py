"""Hats, in face space. They all clear the same volume, which close hair (`flat_hair`) stays inside of."""

import numpy as np
from mathutils import Vector

import fabric
from kits import bgeo
from piece import Piece
from pieces import bottoms_sheet as sheet

smoothstep, lerp, unit, catmull = bgeo.smoothstep, bgeo.lerp, bgeo.unit, bgeo.catmull
bump = sheet.bump
CENTRE = np.array([0, 1.600, 0])
WIDE, HIGH, DEEP = .1100, .1340, .1235       # half axes of the volume of close hair
FLAT = ["needs_flat_hair"]


def hats(fig):
    return [straw(fig), cap(fig), headscarf(fig), headband(fig), hood(fig), round_cap(fig)]


def dome(azimuth, elevation, lift=0.0):
    """Place on the hair by direction from the middle of the head; below 0 degrees a straight wall."""
    a, e = np.broadcast_arrays(np.radians(np.asarray(azimuth, float)), np.radians(np.asarray(elevation, float)))
    d = np.stack([np.sin(a) * np.cos(e), np.sin(e), np.cos(a) * np.cos(e)], -1)
    h = (np.abs(d[..., 0] / WIDE) ** 2.3 + np.abs(d[..., 2] / DEEP) ** 2.3) ** (1 / 2.3)
    g = np.where(d[..., 1] > 0, ((np.maximum(d[..., 1], 0) / HIGH) ** 2.4 + h ** 2.4) ** (1 / 2.4), h)
    p = d / g[..., None]
    out = unit(d * [1, .8, 1] + [0, 0, 0])
    return CENTRE + p + out * np.broadcast_to(np.asarray(lift, float), a.shape)[..., None]


def ring(azimuth, k):
    """Ellipse around the head, `k` times as large as the hair."""
    a = np.radians(np.asarray(azimuth, float))
    r = (np.abs(np.sin(a) / WIDE) ** 2.15 + np.abs(np.cos(a) / DEEP) ** 2.15) ** (-1 / 2.15)
    return np.stack([np.sin(a) * r * k, 0 * r, np.cos(a) * r * k], -1)


def tip(p, degrees, at=(0, 1.62, 0)):
    """Tilts a hat: positive = the front goes down."""
    a = np.radians(degrees)
    m = np.array([[1, 0, 0], [0, np.cos(a), -np.sin(a)], [0, np.sin(a), np.cos(a)]])
    return (np.asarray(p, float) - at) @ m.T + at


def worn(fig, points, **kw):
    return sheet.Patch({"base": fig.head(points)}, **kw)


def turned(profile, columns=64, shape=None, span=(0, 360)):
    """Grid of a turned shape: `profile` rows (times the ring of the hair, height, metres added).
    `shape(azimuth, row)` -> (metres outwards, metres up)."""
    az = np.linspace(*span, columns + 1)
    prof = np.asarray(profile, float)
    A, J = np.meshgrid(az, np.arange(len(prof)), indexing="ij")
    p = ring(A, prof[None, :, 0]) + unit(ring(A, 1.0)) * prof[None, :, 2:3]
    p[..., 1] = prof[None, :, 1]
    if shape is not None:
        out, up = shape(A, J)
        p = p + unit(ring(A, 1.0)) * np.asarray(out)[..., None]
        p[..., 1] += up
    return A, J, p


def ribbon_end(fig, points, side, widths, chains, paint, mat="cloth_accent", start=.02, normal=(0, 0, -1), curl=.004, n=16, cols=5, design=False):
    """A loose strip with two sides on hair springs. `points`: middle line in face space."""
    c = catmull(np.asarray(points, float), n)
    if not design:
        c = fig.head(c)
    w = np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(widths)), widths)
    side = unit(np.asarray(side, float))
    x = np.linspace(-.5, .5, cols)[:, None]
    s = np.linspace(0, 1, n)[None]
    nr = np.asarray(normal, float)
    g = c[None] + side * (x * w[None])[..., None] + nr * (curl * np.cos(x * np.pi * 3 + s * 3) * smoothstep(0, .3, s))[..., None]
    how = lambda p: fig.chain_weights(p, chains, start)
    top = sheet.Patch({"base": g + nr * .0009}, mat, paint, weights=how, share=11, attrs={"s": s + 0 * x, "x": x * w[None]}, outline=.6)
    back = sheet.Patch({"base": g[::-1] - nr * .0009}, mat, paint, weights=how, share=12, attrs={"s": s + 0 * x, "x": x[::-1] * w[None]}, density=.5, outline=0.0)
    centre = g.mean((0, 1))
    return [sheet.outward(top, centre - nr * .5), sheet.outward(back, centre + nr * .5)]


def bow(at, frame, size=.034, mat="cloth_accent", paint=None):
    """Two loops and a knot, flat against `frame[2]`."""
    parts = []
    for s in (1, -1):
        u = np.linspace(0, 1, 11)
        # A loop seen from above: out along x and back again, closed at the knot.
        a = u * 2 * np.pi
        x = s * size * (1 - np.cos(a)) / 2
        z = .0055 * np.sin(a) * (1 + .8 * np.sin(a / 2)) + .004
        half = size * (.13 + .30 * np.sin(np.pi * u) ** .7)
        v = np.linspace(-1, 1, 5)[:, None]
        g = np.stack(np.broadcast_arrays(x[None], v * half[None] - .10 * size * np.sin(np.pi * u)[None], z[None] + .0018 * np.cos(v * 4)), -1)
        parts.append((g @ np.asarray(frame) + at, u))
    knot = sheet.block((size * .34, size * .36, size * .32), np.asarray(at) + np.asarray(frame)[2] * .005, frame, r=.7, mat=mat, paint=paint)
    return parts, knot


def bow_parts(fig, at, frame, size, paint, mat="cloth_accent", **kw):
    loops, knot = bow(at, frame, size, mat, paint)
    patches = []
    for k, (g, _) in enumerate(loops):
        p = sheet.Patch({"base": g}, mat, paint, share=20 + 2 * k, outline=.5)
        b = sheet.Patch({"base": g[::-1]}, mat, paint, share=21 + 2 * k, outline=0.0, density=.5)
        patches += [sheet.outward(p, g.mean((0, 1))), b]
        b.flip = p.flip
    knot.follow = "hair"
    return sheet.sew(fig, patches), knot


def satin(d):
    f = fabric.cloth(d, "silk", .5)
    f["rough"][:] = .55
    return f


def straw(fig):
    """Wide straw hat with a ribbon whose ends fly behind."""
    crown = [(.02, 1.7575, 0), (.30, 1.7580, 0), (.58, 1.7565, 0), (.78, 1.750, 0), (.91, 1.7385, 0), (.985, 1.720, 0), (1.015, 1.695, 0), (1.025, 1.668, 0), (1.03, 1.645, 0), (1.035, 1.630, 0)]
    brim = [(1.04, 1.6235, .006), (1.04, 1.6205, .018), (1.04, 1.618, .040), (1.04, 1.6155, .064), (1.04, 1.612, .088), (1.04, 1.6075, .112), (1.04, 1.602, .134), (1.04, 1.5995, .143)]
    under = [(k, y - .0045, r - .001) for k, y, r in brim[::-1]] + [(1.0, 1.632, 0), (.99, 1.655, 0)]
    prof = crown + brim + under
    r = np.array([p[2] for p in prof])

    def shape(a, j):
        t = np.radians(a)
        s = r[j] / .143
        # The brim dips at front and back and waves a little.
        up = s ** 1.4 * (.012 * np.cos(2 * t + np.pi) - .006 * np.cos(t) + .006 * np.sin(3 * t + .8) + .003 * np.sin(5 * t))
        return .010 * s * np.cos(2 * t) * 0 + .004 * s * np.sin(4 * t + 1), up
    A, J, p = turned(prof, 72, shape)
    p = tip(p, -7)

    def paint(d):
        f = fabric.cloth(d, "canvas", .3)
        # Plaited straw sewn round and round.
        row = d["top"] / .0088
        x = row % 1
        u = d["around"] * 150 + np.where(np.floor(row) % 2 > 0, .5, 0)
        plait = .5 + .5 * np.cos(2 * np.pi * (u + (x - .5) * 1.0))
        cross = .5 + .5 * np.cos(2 * np.pi * (u - (x - .5) * 1.0))
        k = np.where(np.floor(u) % 2 > 0, plait, cross)
        f["height"] += .0008 * np.sin(np.pi * x) ** .6 + .0004 * k
        f["base"] = f["base"] * (np.float32([1.0, .985, .93]) * (.86 + .16 * k)[:, None])
        fabric.shade(f, .55 * (bump(x, 0, .10) + bump(x, 1, .10)), (.72, .64, .55))
        low = d["row"] > 17.5
        return fabric.shade(f, .28 * low, (.75, .70, .70))
    hat = worn(fig, p, paint=paint, attrs={"around": A / 360, "row": J.astype(float)}, hem=17, outline=.9 * (J < 18) + 0.0)
    band = [(1.032, 1.6605, .0006), (1.032, 1.6595, .0030), (1.036, 1.648, .0036), (1.040, 1.6345, .0034), (1.040, 1.6300, .0010)]
    B, _, q = turned(band, 48)
    ribbon = worn(fig, tip(q, -7), mat="cloth_accent", paint=lambda d: fabric.band(satin(d), d["top"], .009, .0115, (.80, .80, .88)), attrs={"az": B}, outline=.4)
    parts = sheet.sew(fig, [hat, ribbon])
    at = fig.head(tip(np.array([[0, 1.646, -.1405]]), -7))[0]
    loops, knot = bow_parts(fig, at, sheet.facing([.10, .15, -1.0]), .046, satin)
    ends = []
    for s, y in ((1, 1.375), (-1, 1.415)):
        mid = [(s * .004, 1.660, -.151), (s * .014, 1.610, -.168), (s * .026, 1.52, -.166), (s * .030, y, -.172)]
        ends += ribbon_end(fig, mid, (1, 0, 0), [.012, .020, .026, .028], ("spring_hair_back_b",), _tail)
    return Piece("hat:straw", parts + loops + [knot] + sheet.sew(fig, ends), tags=FLAT)


def _tail(d):
    f = satin(d)
    return fabric.stitches(f, np.abs(d["down"]), d["along"], .004, .005, .001)


def cap(fig):
    """Soft cap of eight panels with a short peak."""
    prof = [(.02, 1.7650, 0), (.22, 1.7655, 0), (.48, 1.7625, 0), (.74, 1.755, 0), (.93, 1.741, 0), (1.045, 1.722, 0), (1.100, 1.701, 0), (1.110, 1.682, 0), (1.085, 1.666, 0), (1.050, 1.657, 0),
            (1.045, 1.6535, 0), (1.045, 1.640, 0), (1.045, 1.6245, 0), (1.040, 1.6235, 0), (1.015, 1.624, 0), (1.0, 1.650, 0)]
    fat = np.array([0, .3, .6, .9, 1, 1, .9, .7, .4, .1, 0, 0, 0, 0, 0, 0])

    def shape(a, j):
        t = np.radians(a)
        seam = np.abs(np.sin(4 * t)) ** .45
        fold = np.sin(11 * t + 2 * np.sin(2 * t)) * np.where((j >= 6) & (j <= 9), .0024, 0)
        front = .5 + .5 * np.cos(t)
        return fat[j] * (.0065 * seam - .0045 + .009 * front) + fold, -fat[j] * (.010 * front - .004) - .002 * fat[j] * (1 - seam)
    A, J, p = turned(prof, 80, shape)
    p = tip(p, -5)

    def paint(d):
        f = fabric.cloth(d, "wool", .5)
        # Herringbone, faint.
        z = np.abs((d["around"] * 60) % 1 - .5)
        rib = .5 + .5 * np.cos(2 * np.pi * (d["top"] / .006 + z * 3))
        fabric.shade(f, .13 * rib)
        x = np.abs((d["around"] * 8 + .5) % 1 - .5) / 8 * .8
        fabric.seam(f, np.where(d["row"] < 9.5, x, 1), 0, .0013, .0007)
        fabric.stitches(f, np.where(d["row"] < 9.5, x, 1), d["top"], .0045, .0055, .0011)
        fabric.shade(f, .5 * fabric.line(d["row"], 10, .35))
        return fabric.stitches(f, d["row"], d["along"], 11.6, .0055, .22)
    body = worn(fig, p, paint=paint, attrs={"around": A / 360, "row": J.astype(float)}, hem=12, outline=.9 * (J < 12.5) + 0.0)
    a = np.linspace(-64, 64, 29)
    s = np.r_[0, .25, .5, .75, .93, 1.0, 1.0, .9, .5, 0]
    low = np.r_[0, 0, 0, 0, 0, .0010, .0040, .0045, .0045, .0045]
    A2, S = np.meshgrid(a, s, indexing="ij")
    reach = .064 * np.clip(1 - (np.abs(A2) / 64) ** 2.6, 0, 1) ** .62
    q = ring(A2, 1.043)
    q = q + unit(ring(A2, 1.0) * [.45, 0, 1]) * (S * reach)[..., None]
    q[..., 1] = 1.6295 - .024 * S ** 1.5 * (reach / .064) - .010 * (np.abs(A2) / 64) ** 2 - low

    def leather(d):
        f = fabric.cloth(d, "leather", .3)
        f["rough"][:] = .42
        return fabric.stitches(f, d["s"], d["along"], .86, .005, .02)
    peak = worn(fig, tip(q, -5), mat="cloth_leather", paint=leather, attrs={"s": S}, share=1, hem=5, outline=.9 * (np.arange(len(s)) < 6))
    button = sheet.lathe([(0, .0050), (.006, .0046), (.0092, .0020), (.0095, -.004)], fig.head(tip(np.array([[0, 1.7665, .004]]), -5))[0], sheet.facing([0, 1, 0], (0, 0, 1)), 14, "cloth_main",
                         lambda d: fabric.cloth(d, "wool"))
    button.follow = "hair"
    return Piece("hat:cap", sheet.sew(fig, [body, peak]) + [button], tags=FLAT)


def headscarf(fig):
    """Kerchief tied at the nape, with a printed border."""
    border = lambda a: np.interp(np.abs((np.asarray(a) + 180) % 360 - 180), [0, 25, 50, 75, 95, 120, 150, 180], [22, 21.5, 17, 7, -5, -17, -29, -34])
    # The edge is pulled close at the sides.
    tuck = lambda a: .0085 * bump(np.abs((np.asarray(a) + 180) % 360 - 180), 105, 45)
    az = np.linspace(0, 360, 65)
    s = np.linspace(0, 1, 18) ** .85
    A, S = np.meshgrid(az, s, indexing="ij")
    t = np.radians(A)
    back = .5 - .5 * np.cos(t)
    el = lerp(88.5, border(A), S)
    # Folds run from the forehead to the knot.
    wave = 1 - 2 * (.5 + .5 * np.cos((el + 12 * np.cos(t)) * np.pi / 9.5 + 1.5 * np.sin(t * 2))) ** 1.7
    side = np.abs(np.sin(t)) ** .7 * smoothstep(0, .25, S)
    lift = .0062 + .0032 * wave * side * (.4 + .6 * back) + .0020 * smoothstep(.93, 1, S) - tuck(A) * smoothstep(.62, 1, S)
    p = dome(A, el, lift)
    # It narrows to the knot under the back of the head.
    pinch = back ** 3 * smoothstep(.35, 1, S)
    p[..., 0] *= 1 - .30 * pinch
    p[..., 2] += .012 * pinch
    inner = np.stack([dome(az, border(az) + .3, .0026 - tuck(az)), dome(az, border(az) + 7, .0010 - tuck(az))], 1)
    for k in range(2):
        q = back[:, -1] ** 3
        inner[:, k, 0] *= 1 - .30 * q
        inner[:, k, 2] += .012 * q
    g = np.concatenate([p, inner], 1)
    dip = np.concatenate([np.clip(-wave * side, 0, 1), np.zeros((65, 2))], 1)
    attrs = {"az": np.repeat(A[:, :1], 20, 1)}
    body = worn(fig, g, paint=_print, dip=dip, hem=17, attrs=attrs, outline=.9 * (np.arange(20) < 17.5) + 0 * g[..., 0])
    knot_at = fig.head(np.array([[0, 1.5185, -.1235]]))[0]
    parts = sheet.sew(fig, [body])
    knot = sheet.block((.024, .019, .018), knot_at, sheet.facing([0, -.1, -1]), r=.75, mat="cloth_main", paint=lambda d: sheet.woven(d, "cotton"))
    knot.follow = "hair"
    ends = ribbon_end(fig, [(0, 1.555, -.128), (0, 1.50, -.142), (0, 1.44, -.150), (0, 1.375, -.150)], (1, 0, 0), [.085, .100, .060, .004], ("spring_hair_back_b",), _print, "cloth_main", cols=9)
    for k in (1, -1):
        ends += ribbon_end(fig, [(k * .004, 1.518, -.134), (k * .024, 1.500, -.146), (k * .036, 1.462, -.158), (k * .044, 1.415, -.160)], (.8, .6 * k, 0), [.010, .020, .024, .006],
                           (f"spring_hair_back_{'a' if k > 0 else 'c'}", "spring_hair_back_b"), _print, "cloth_main", start=.10)
    return Piece("hat:headscarf", parts + [knot] + sheet.sew(fig, ends), tags=FLAT)


def _print(d):
    """Small flowers with a border of two lines."""
    f = sheet.woven(d, "cotton", .5, .45)
    e = np.abs(d["down"])
    cool = (.99, .985, .96)
    f["base"] = f["base"] * .93
    size = .030
    u, v = d["along"] / size, d["top"] / size
    u = u + .5 * (np.floor(v) % 2)
    x, y = (u % 1 - .5) * size, (v % 1 - .5) * size
    r, a = np.hypot(x, y), np.arctan2(y, x)
    flower = smoothstep(.0008, -.0008, r - .0046 * (.72 + .28 * np.cos(5 * a))) * (e > .024)
    fabric.tint(f, cool, .95 * flower)
    fabric.shade(f, .8 * smoothstep(.0020, .0012, r) * (e > .024), (.7, .7, .8))
    fabric.band(f, e, .0135, .0165, cool, .0001), fabric.band(f, e, .0060, .0072, cool, .0001)
    return fabric.hem(f, e, d["along"], .0045)


def brow(azimuth, lift=0.0):
    """Path of a band over the forehead and under the back of the head. In front it lies over the
    fringe, at the sides loose hair falls over it."""
    a = np.radians(np.asarray(azimuth, float))
    return dome(azimuth, 14 + 12 * np.cos(a), lift - .0085 * smoothstep(.90, .15, np.cos(a)))


def strap(fig, rows, lift=0.0, columns=72, twist=None):
    """Grid of a flat band on that path. `rows`: (across, outwards) of the section."""
    mid = brow(np.linspace(-180, 180, columns + 1), lift)
    tan = unit(np.roll(mid[:-1], -1, 0) - np.roll(mid[:-1], 1, 0))
    tan = np.vstack([tan, tan[:1]])
    out = unit((mid - CENTRE) * [1, .45, 1])
    out = unit(out - (out * tan).sum(1, keepdims=True) * tan)
    up = np.cross(out, tan)
    up *= np.sign(up[:, 1:2])
    rows = np.broadcast_to(np.asarray(rows, float), (columns + 1, len(rows), 2)) if twist is None else twist(np.asarray(rows, float))
    return mid[:, None] + up[:, None] * rows[..., :1] + out[:, None] * rows[..., 1:]


def headband(fig):
    """A folded cloth over the forehead, tied at the back with two loose ends."""
    n = 72
    az = np.linspace(-180, 180, n + 1)
    x = np.array([.0150, .0160, .0156, .0120, .0060, 0, -.0060, -.0120, -.0156, -.0160, -.0150]) * .85
    base_out = np.array([-.0130, -.0010, .0014, .0030, .0036, .0038, .0036, .0030, .0014, -.0010, -.0130]) - .0035
    knot = smoothstep(150, 178, np.abs(az))[:, None]
    fold = (.35 + .65 * knot) * np.cos(x[None] * 2 * np.pi / .0085 + 2.2 * np.sin(np.radians(az))[:, None])

    def twist(rows):
        g = np.zeros((n + 1, len(rows), 2))
        g[..., 0] = rows[None, :, 0] * (1 - .45 * knot)
        g[..., 1] = rows[None, :, 1] + np.where(rows[None, :, 1] > -.0025, .0010 * fold, 0) + .002 * knot
        return g
    g = strap(fig, np.column_stack([x, base_out]), twist=twist)
    turn = np.broadcast_to(x[None] / .010, g.shape[:2])
    band = sheet.outward(worn(fig, g, paint=_dots, dip=np.clip(-fold, 0, 1) * (base_out > -.0025), attrs={"turn": turn}, outline=.8 * (base_out > -.006)[None] + 0 * turn), fig.head(CENTRE))
    parts = sheet.sew(fig, [band])
    at = brow(180.0, .006)
    small = [sheet.block((.020, .021, .016), fig.head(at), sheet.facing([0, 0, -1]), r=.75, mat="cloth_main", paint=_plain)]
    small[0].follow = "hair"
    ends = []
    for k, low in ((1, .135), (-1, .110)):
        p = [at + [0, 0, -.002], at + [k * .016, -.018, -.010], at + [k * .026, -.55 * low, -.014], at + [k * .030, -low, -.010]]
        ends += ribbon_end(fig, p, (1, .35 * k, 0), [.012, .024, .028, .026], (f"spring_hair_back_{'a' if k > 0 else 'c'}", "spring_hair_back_b"), _dots_end, "cloth_main", start=.04, cols=7)
    return Piece("hat:headband", parts + small + sheet.sew(fig, ends), tags=FLAT, forbids=["hair:braid", "hair:tied"])


def _dots_end(d):
    return _dots({**d, "turn": d["top"] / .010})


def _plain(d):
    return sheet.woven(d, "cotton", .5)


def _dots(d):
    f = sheet.woven(d, "cotton", .5, .5)
    size = .0125
    u, v = d["along"] / size, d["turn"] * .010 / size * 1.35
    v = v + .5 * (np.floor(u) % 2)
    r = np.hypot((u % 1 - .5) * size, (v % 1 - .5) * size)
    f["base"] = f["base"] * .92
    return fabric.tint(f, (1, .995, .98), .95 * smoothstep(.0026, .0018, r))


def round_cap(fig):
    """Small round cap with an embroidered band and a tassel."""
    prof = [(.02, 1.7590, 0), (.30, 1.7585, 0), (.55, 1.7555, 0), (.74, 1.7490, 0), (.855, 1.7390, 0), (.905, 1.7290, 0), (.918, 1.7260, 0), (.945, 1.7255, 0), (.968, 1.7060, 0), (.984, 1.6880, 0),
            (.992, 1.6680, 0), (.986, 1.6665, 0), (.965, 1.6680, 0), (.94, 1.70, 0)]
    prof = [(k * 1.018, y - .003, o) for k, y, o in prof]
    A, J, p = turned(prof, 60, lambda a, j: (.0010 * np.abs(np.sin(np.radians(a) * 3)) * (j < 6), 0 * a))
    p = tip(p, -13) - [0, .013, 0]

    def paint(d):
        f = fabric.cloth(d, "wool", .35)
        cool = (.70, .71, .84)
        band = d["row"] > 6.6
        x = np.abs((d["around"] * 6 + .5) % 1 - .5) / 6 * .7
        fabric.seam(f, np.where(band, 1, x), 0, .0013, .0006)
        size = _fit(d["along"], .024)
        zone = np.where(band & (d["row"] < 10.2), 1.0, 0)
        e = np.abs(d["down"])
        fabric.embroider(f, d["along"], e - .0285, lambda u, v: zone * fabric.diamonds(size, .12)(u, v) * (np.abs(v) < size / 2), cool)
        fabric.band(f, np.where(band, e, 1), .0100, .0125, cool), fabric.band(f, np.where(band, e, 1), .0445, .0470, cool)
        # A star on the crown.
        a, r = d["around"] * 2 * np.pi, d["top"]
        star = np.abs(r - .040 - .010 * np.cos(6 * a))
        fabric.embroider(f, r, a, lambda u, v: np.where(band, 0, smoothstep(.0018, .0010, star)), cool)
        return f
    body = worn(fig, p, paint=paint, attrs={"around": A / 360, "row": J.astype(float)}, hem=11, outline=.9 * (J < 11.5) + 0.0)
    parts = sheet.sew(fig, [body])
    top = tip(np.array([[0, 1.7605, 0]]), -13)[0] - [0, .013, 0]
    small = [sheet.lathe([(0, .0048), (.0045, .0044), (.0065, .0015), (.0068, -.004)], fig.head(top), sheet.facing([0, 1, -.2], (0, 0, 1)), 12, "cloth_accent", _plain)]
    # The cord lies on the crown and falls over the left side.
    a = 118.0
    e = lambda k, y, off: tip(ring(a, k) + [0, y, 0] + unit(ring(a, 1.0)) * off, -13) - [0, .013, 0]
    path = np.array([top + [0, .003, 0], e(.45, 1.7615, 0), e(.86, 1.7455, .001), e(.99, 1.722, .001), e(1.0, 1.700, .0035)])
    small.append(sheet.cord(fig.head(catmull(path, 14)), .0014, 5, "cloth_accent", _plain, outline=.4))
    end = fig.head(path[-1])
    small.append(sheet.lathe([(0, .004), (.0036, .003), (.0042, 0), (.0030, -.004), (.0044, -.008), (.0062, -.030), (.0066, -.036), (0, -.0355)], end, sheet.facing([0, 1, 0], (0, 0, 1)), 12, "cloth_accent", _fringe))
    for q in small:
        q.follow = "hair"
    return Piece("hat:round", parts + small, tags=FLAT)


def _fringe(d):
    f = fabric.cloth(d, "silk", .3)
    k = .5 + .5 * np.cos(d["uv"][:, 0] * 2 * np.pi / .0022)
    f["height"] += .0004 * k
    return fabric.shade(f, .45 * (1 - k))


def _fit(along, size):
    wide = float(np.max(along))
    return wide / max(round(wide / size), 1)


def hood(fig):
    """A hood that is up, with a short cowl over the shoulders."""
    rows_up, rows_down = 17, 13
    face = lambda y: 60 * np.sqrt(np.clip(1 - np.abs((y - 1.560) / .123) ** 2.3, 0, 1))

    # Head: from the crown down to the neck, open around the face.
    u = np.linspace(0, 1, 49)
    el = np.r_[np.linspace(88, 30, 8), np.linspace(22, -8, 5)]
    low = np.array([1.555, 1.525, 1.495, 1.468])

    def head_rows():
        out = []
        for e in el:
            y = float(dome(180, e, .010)[1])
            y_front = float(dome(0, e, .010)[1])
            o = face(y_front) if y_front < 1.683 else 0.0
            az = o + (360 - 2 * o) * u
            back = .5 - .5 * np.cos(np.radians(az))
            # A soft point at the back, room around the face.
            q = dome(az, e, .0085 + .016 * back ** 4 * bump(e, 38, 30) + .006 * (1 - back) * bump(e, 20, 40))
            out.append(q)
        for k, y in enumerate(low):
            o = face(y)
            az = o + (360 - 2 * o) * u
            t = np.radians(az)
            f = (k + 1) / len(low)
            rx, rz, cz = lerp(.128, .100, f ** 1.3), lerp(.136, .100, f ** 1.2), lerp(0, -.004, f)
            out.append(np.stack([np.sin(t) * rx, 0 * t + y, cz + np.cos(t) * rz], -1))
        return np.stack(out, 1)
    H = head_rows()
    n = H.shape[1]
    t = u * 2 * np.pi
    # Folds around the neck and from the crown to the shoulders.
    down = np.linspace(0, 1, n)
    wave = np.sin(down[None] * 26 + 2.6 * np.cos(t)[:, None]) * smoothstep(.60, .85, down)[None] * .0036
    H = H + unit((H - CENTRE) * [1, .2, 1]) * wave[..., None]
    head = fig.head(H)

    # Cowl: over the shoulders of every body.
    s = np.linspace(0, 1, rows_down)
    opening = 6.0 + 9.0 * s
    az = opening[None] + (360 - 2 * opening[None]) * u[:, None]

    def cowl(b):
        tree = b.tree(b.clothed(8), b.weight_of("Head", "lowerarm", "hand") < .5)
        k = b.p("neck_01")[1] / fig.p("neck_01")[1]
        a = np.radians(az)
        # Seen from a point between the shoulders; lower in front and behind than over the arms.
        middle = b.p("neck_01") + [0, -.055 * k, .006]
        fall = lerp(97, 122, np.abs(np.cos(a)) ** 1.4)
        phi = np.radians(lerp(40, fall, s ** .92))
        d = np.stack([np.sin(a) * np.sin(phi), np.cos(phi), np.cos(a) * np.sin(phi)], -1)
        far = np.zeros(phi.shape)
        for i in np.ndindex(phi.shape):
            hit = tree.ray_cast(Vector(middle + d[i] * .5), Vector(-d[i]), .5)
            far[i] = .5 - hit[3] if hit[0] is not None else .05
        # Cloth spans hollows.
        for _ in range(5):
            far[1:-1, 1:-1] = np.maximum(far[1:-1, 1:-1], .25 * (far[:-2, 1:-1] + far[2:, 1:-1] + far[1:-1, :-2] + far[1:-1, 2:]))
        for _ in range(2):
            far[1:-1, 1:-1] = .5 * far[1:-1, 1:-1] + .125 * (far[:-2, 1:-1] + far[2:, 1:-1] + far[1:-1, :-2] + far[1:-1, 2:])
        nr = d
        fold = 1 - 2 * (.5 + .5 * np.cos(9 * a + 1.2 * np.sin(2 * a))) ** 1.7
        out = middle + d * (far + .025 + .010 * s + .010 * (1 - s) ** 2 + .0055 * fold * smoothstep(.15, .9, s))[..., None]
        inner = out[:, -1:] - nr[:, -1:] * .006
        inner2 = out[:, -3:-2] - nr[:, -3:-2] * .009
        return np.concatenate([out, inner, inner2], 1)
    cowls = sheet.every(fig, cowl)
    # The head part moves with the head, on every body.
    moves = fig.carry_hair(head.reshape(-1, 3))
    heads = {"base": head}
    for shape, parent in fig.parents.items():
        heads[shape] = heads[parent] + moves[shape].reshape(head.shape)
    full = {}
    for name in fig.bodies:
        h, c = heads[name], cowls[name]
        # Two rows in between make a soft turn at the neck.
        a, b_ = h[:, -1], c[:, 0]
        mid = [lerp(a, b_, .5) - unit((lerp(a, b_, .5) - lerp(a, b_, .5).mean(0)) * [1, 0, 1]) * .004]
        full[name] = np.concatenate([h, np.stack(mid, 1), c], 1)
    rows = full["base"].shape[1]
    m = n + 1 + rows_down

    def weights(p):
        body = fig.weights(p, ("neck_01", "spine_03", "spine_02", "clavicle_l", "clavicle_r", "upperarm_l", "upperarm_r"))
        k = smoothstep(fig.p("neck_01")[1] + .012, fig.p("Head")[1] + .004, p[:, 1])
        out = {b: x * (1 - k) for b, x in body.items()}
        out["Head"] = out.get("Head", 0) + k
        return out

    def paint(d):
        f = sheet.woven(d, "wool", .5, .4)
        r = d["row"]
        edge = np.minimum(d["u"], 1 - d["u"])
        fabric.seam(f, np.where(r < n + 1, (d["u"] - .5) * .6, 1), 0, .0014, .0007)
        e = np.abs(d["down"])
        cool = (.72, .74, .86)
        fabric.band(f, np.where(r > n, e, 1), .012, .020, cool), fabric.band(f, np.where(r > n, e, 1), .024, .0265, cool)
        fabric.stitches(f, edge * .7, d["top"], .016, .006, .0014)
        return fabric.shade(f, .4 * smoothstep(m - .6, m, r))
    U, R = np.meshgrid(u, np.arange(rows), indexing="ij")
    main = sheet.Patch(full, "cloth_main", paint, attrs={"u": U, "row": R.astype(float)}, hem=m - 1, weights=weights, outline=.9 * (R < m - .5) + 0.0)
    # Inside, seen around the face.
    c = {k: g[:, :n + 1].mean((0, 1)) for k, g in full.items()}
    inside = {k: (c[k] + (g[:, :n + 3] - c[k]) * [.955, .975, .955])[::-1] for k, g in full.items()}
    lining = sheet.Patch(inside, "cloth_second", lambda d: fabric.cloth(d, "cotton", .4), weights=weights, share=1, density=.4, outline=0.0)
    lining.flip = False
    # A rolled border from one side of the throat over the forehead to the other.
    start = int(np.argmax([face(float(H[0, j, 1])) > 0 for j in range(n)]))

    def rim(name):
        g, q = full[name], inside[name][::-1]
        a = lerp(g[0, :n + 3], q[0], .4)[start:]
        b = lerp(g[-1, :n + 3], q[-1], .4)[start:]
        # Over the forehead it follows the row where the hood closes.
        path = np.vstack([a[::-1], lerp(g[:1, start - 1], q[:1, start - 1], .4), b])
        path = bgeo.resample(catmull(path, 60), 61)
        tan = unit(np.gradient(path, axis=0))
        ahead = unit(np.array([0, 0, 1.0]) - tan * tan[:, 2:3])
        side = np.cross(tan, ahead)
        th = np.linspace(0, 2 * np.pi, 9)
        return path[:, None] + (ahead[:, None] * np.cos(th)[None, :, None] + side[:, None] * np.sin(th)[None, :, None]) * .0052
    rolled = {k: rim(k) for k in full}
    trim = sheet.Patch(rolled, "cloth_accent", lambda d: fabric.stitches(fabric.cloth(d, "cotton", .4), d["top"], d["along"], .012, .006, .0014), weights=weights, share=2, outline=.7)
    g = rolled["base"]
    probe = bgeo.grid_normals(g)
    trim.flip = bool((probe * (g - g.mean(1, keepdims=True))).sum() > 0)
    parts = sheet.sew(fig, [main, lining, trim], soft=1)
    # Clasp at the throat.
    j = n + 3
    at = (full["base"][0, j] + full["base"][-1, j]) / 2 + [0, 0, .006]
    f = sheet.facing([0, .35, 1])
    clasp = [sheet.lathe([(0, .005), (.006, .0045), (.0095, .0030), (.0110, .0032), (.0125, .0018), (.0128, -.003)], at + f[0] * x, f, 18, "metal_trim", fabric.metal) for x in (.0125, -.0125)]
    clasp.append(sheet.block((.012, .005, .004), at, f, r=.5, mat="metal_trim", paint=fabric.metal))
    return Piece("hat:hood", parts + [q.rigid_ride(parts[0], at) for q in clasp], tags=FLAT,
                 forbids=["hair:long", "hair:bob", "hair:braid", "hair:twin_braids", "hair:layered", "hair:tight_braids", "over:cape", "over:shawl"])
