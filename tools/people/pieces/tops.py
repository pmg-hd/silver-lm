"""Tops, dresses and what is worn over them, for a mild and breezy port.

Distances to the skin keep the layers in order: tops and dresses stay below 18 mm on the trunk and
24 mm on the arms, belts add 6, and everything of the kind `over` starts at 24."""

import numpy as np
from mathutils import Vector

import fabric
import garments
from figure import FEMALE
from kits import bgeo
from piece import Piece
from pieces import tops_kit as kit
from pieces.tops_kit import Fall, Surface, Trim, ahead, cloth, cuff, curl, disc, gem, girdle, petal, plain, ribbon, skirt, smoothstep, vee

unit, lerp = bgeo.unit, bgeo.lerp


# --- shared cuts -----------------------------------------------------------------------------------

def cut(*fields):
    return np.min(np.broadcast_arrays(*fields), axis=0)


def body_and_sleeve(z, hem, sleeve):
    """Trunk down to `hem`, arms down to `sleeve` (metres from the shoulder)."""
    return np.where(z.arm > .5, sleeve - z.reach, z.y - hem)


def armhole(z, wide=.128):
    """Positive inside of the line around the shoulder of a sleeveless cut."""
    return np.where(z.y > 1.10, wide + .016 * smoothstep(1.26, 1.34, z.y) + .055 * smoothstep(1.25, 1.12, z.y) - z.side, 1.0) - 12 * smoothstep(.4, .8, z.arm) * np.maximum(z.reach - .08, 0)


def rim(z, field, wide):
    """Positive on a band of even width along the border of `field`, whatever its slope on the cloth."""
    from scipy.spatial import cKDTree
    f = np.where(z.y > 1.10, field, 1.0)
    near = np.abs(f) < .08
    if near.sum() < 12:
        return wide - f
    v, g = z.v[near], f[near]
    _, k = cKDTree(v).query(v, 12)
    d, e = v[k] - v[k].mean(1, keepdims=True), g[k] - g[k].mean(1, keepdims=True)
    slope = np.linalg.norm(np.einsum("nij,nj->ni", np.linalg.pinv(d, rcond=.2), e), axis=1)
    out = wide - f
    out[near] = wide - g / np.clip(slope, .25, 1.5)
    return out


def loose(z, trunk=.011, waist=.004, sleeve=.012, end=.20):
    """Distance of a comfortable shirt."""
    t = trunk + waist * np.exp(-(((z.y - 1.06) / .07) ** 2)) + .004 * smoothstep(1.0, .90, z.y)
    return lerp(t, .009 + (sleeve - .009) * smoothstep(.02, end, z.reach), z.arm)


def stand(fig, rows, opening, mat="cloth_main", paint=None, columns=40, **kw):
    """The upright part of a collar. rows: (place on the neck, distance), from the top down."""
    rows = np.asarray(rows, float)
    az = np.linspace(opening, 360 - opening, columns)
    A, T = np.meshgrid(az, rows[:, 0], indexing="ij")
    O = np.broadcast_to(rows[:, 1], T.shape)
    return kit.sheet(fig, lambda b: b.neck(A, T, O), lambda p: fig.weights(p, ("neck_01", "spine_03", "clavicle_l", "clavicle_r")), .0028, rims="top bottom sides",
                     mat=mat, paint=paint or plain("cotton", 0), **kw)


def turned(z):
    """How a folded collar lies: high at the neck, flat on the shoulders."""
    return .0040 + .0150 * smoothstep(.034, .008, z.neck) ** 1.5


def border_ornament(host, choose, motif, pitch, inset, **kw):
    """Ornament along the border of `host` picked by `choose(list of borders)`, `inset` metres inside."""
    line = choose(host.lines)
    line = bgeo.resample(line, max(int(np.linalg.norm(np.diff(line, axis=0), axis=1).sum() / .008), 6))
    s = Surface(host)
    _, n = s.near(line)
    for _ in range(3):
        n[1:-1] = unit(n[:-2] + n[1:-1] + n[2:])
    side = unit(np.cross(n, unit(np.gradient(line, axis=0))))
    probe = s.near(line + side * .01)[0]
    if np.linalg.norm(probe - line - side * .01, axis=1).mean() > np.linalg.norm(s.near(line - side * .01)[0] - line + side * .01, axis=1).mean():
        side = -side
    p, _ = s.near(line + side * inset)
    return kit.ornament(s, p, side, motif, pitch, **kw)


lowest = lambda lines: min(lines, key=lambda q: q[:, 1].mean())
highest = lambda lines: max(lines, key=lambda q: q[:, 1].mean())
sleeve_end = lambda lines: max(lines, key=lambda q: q[:, 0].mean())


def hem_ornament(host, fall, s, motif, pitch, columns=180, span=(0, 360), **kw):
    """Ornament around a skirt at the fraction `s` of its length."""
    az = np.linspace(*span, columns)
    g = host.grid
    nv = g.shape[1]
    ring = np.vstack([g, g[:1]]) if host.closed else g
    u = (az - az[0]) / (az[-1] - az[0]) * (len(ring) - 1)
    row = np.array([[np.interp(x, np.arange(len(ring)), ring[:, j, c]) for c in range(3)] for j in range(nv) for x in u]).reshape(nv, -1, 3)
    j = s * (nv - 1)
    k = min(int(j), nv - 2)
    line = lerp(row[k], row[k + 1], j - k)
    return kit.ornament(Surface(host), line, row[k] - row[k + 1], motif, pitch, **kw)


def buckle(surface, at, w=.030, h=.034, bar=.005):
    """A frame with a pin, fastened to a belt in front."""
    q, n = surface.cast([at])
    f = bgeo.frame_at(q[0], n[0])
    o = np.array([(-w / 2, -h / 2), (w / 2, -h / 2), (w / 2, h / 2), (-w / 2, h / 2)])
    o = bgeo.resample(np.vstack([o, o[:1]]), 16, True) * [1, 1]
    r = np.column_stack([o, np.full(len(o), .003)])
    ring = kit.strap(r, np.tile([0, 0, 1.0], (len(r), 1)), bar, .003, "metal_trim", fabric.metal, closed=True)
    pin = kit.strap(np.array([(-w / 2, 0, .0055), (0, 0, .0065), (w / 2 + .002, 0, .0055)]), np.tile([0, 0, 1.0], (3, 1)), .0045, .002, "metal_trim", fabric.metal)
    out = []
    for p in (ring, pin):
        p.v = p.v @ f.T + q[0]
        out.append(surface.fasten(p, q[0]))
    return out


def sash_folds(depth=.0022):
    return lambda A, H: depth * np.sin(H * 2 * np.pi / .017 + 1.2 * np.sin(np.radians(A * 2 + 30)))


def tails(fig, surface, at, ends, width=.030, mat="cloth_accent", paint=None, weights=None):
    """The hanging ends of a bow. `ends`: list of (sideways, down) at the tip."""
    q, n = surface.cast([at], (0, 0, -1) if at[2] > 0 else (0, 0, 1))
    out = []
    for i, (dx, dy) in enumerate(ends):
        t = np.linspace(0, 1, 9)
        p = q[0] + n[0] * .006 + np.column_stack([dx * t ** .8 + .006 * np.sin(t * 5 + i * 2), -dy * t, 0 * t])
        r = np.hypot(p[:, 0], p[:, 2] + .012)
        # Outside of the skirt below: as far out as it flares.
        p[:, 2] = -.012 + (p[:, 2] + .012) * (1 + t * .035 / r)
        c = surface.near(p)
        inside = ((p - c[0]) * c[1]).sum(1)
        p = p + c[1] * np.maximum(.007 + .003 * i - inside, 0)[:, None]
        m = unit(np.column_stack([p[:, 0] * .4, 0 * t, p[:, 2] + .012]))
        s = kit.strap(p, m, width * (.45 + .75 * t ** .8), .0022, mat, paint or ribbon())
        s.w = (weights or (lambda v: garments.skirt_weights(fig, v, "closed")))(s.v)
        s.morphs = Surface.fasten(surface, s.copy()).morphs
        out.append(s)
    return out


def bow(fig, surface, at, size=.052, width=.034, mat="cloth_accent", paint=None, up=.25):
    """Two loops and a knot, fastened as one."""
    back = at[2] < 0
    q, n = surface.cast([at], (0, 0, 1) if back else (0, 0, -1))
    f = bgeo.frame_at(q[0], unit(n[0] * [1, 0, 1]))
    paint = paint or ribbon()
    out = []
    for side in (1, -1):
        a = np.linspace(-.93 * np.pi, .93 * np.pi, 13)
        p = np.column_stack([side * size * (1 + np.cos(a)) * .62, size * (.36 * np.sin(a)) + size * up * (1 + np.cos(a)) * .5 - .1 * size * (1 + np.cos(a)) ** 2, .010 + .013 * (1 - np.cos(a)) * .3 + 0 * a])
        nrm = unit(np.column_stack([side * np.cos(a), np.sin(a) * 1.2, .55 + 0 * a]))
        out.append(kit.strap(p, nrm, width * (.55 + .45 * (1 + np.cos(a)) / 2), .0022, mat, paint))
    y = np.linspace(-.5, .5, 7) * width * .82
    p = np.column_stack([0 * y, y, .008 + .012 * np.cos(y / width * 2.6)])
    out.append(kit.strap(p, np.column_stack([0 * y, 1.2 * y / width, 1 + 0 * y]), width * .62, .004, mat, paint))
    for s in out:
        s.v = s.v @ f.T + q[0]
        surface.fasten(s, q[0])
    return out


def cord(surface, points, r=.0022, mat="cloth_leather", lift=.002, direction=(0, 0, -1), paint=None, n=None, at=None, bridge=False):
    """A round cord laid over the cloth, or with `bridge` stretched between two places on it."""
    if bridge:
        (a, b), m = surface.cast(points, direction)
        t = np.linspace(0, 1, n)[:, None]
        p, m = lerp(a, b, t) + np.sin(np.pi * t) * [0, 0, .003], unit(lerp(m[0], m[1], t))
    else:
        p, m = surface.cast(bgeo.catmull(points, n or 4 * len(points)), direction)
    t = kit.small(bgeo.tube(p + m * lift, r, 4), mat, paint or (lambda d: fabric.cloth(d, "leather", 0)), angle=60)
    return surface.fasten(t, at)


# --- motifs: (along, inward) in metres -------------------------------------------------------------

VINE = [petal(-.013, 0, .017, .0036, 40), petal(-.013, 0, .017, .0036, -40), gem(.012, 0, .0042, .0058)]
RHOMBS = [gem(0, 0, .0085, .0115), disc(.0145, .006, .0024, n=6), disc(.0145, -.006, .0024, n=6)]
WAVE = curl(0, .002, .0105, .0052, 1.0, 200, -1, 8) + [np.array([(-.0185, -.0085), (.0185, -.0085), (.0185, -.0125), (-.0185, -.0125)])]


# --- tops ------------------------------------------------------------------------------------------

def linen(fig):
    """Open shirt with a pointed collar and rolled sleeves."""
    hem = lambda z: .895 + .030 * np.sin(np.radians(z.az)) ** 4
    neck = lambda z: np.minimum(z.neck - .010, vee(z, 1.225, .33))
    keep = lambda z: np.minimum(body_and_sleeve(z, hem(z), .208), neck(z))
    # The collar lies on the shoulders and ends in a point on each side.
    tip = lambda z: .040 + .034 * np.exp(-(((z.az - 42) / 17) ** 2)) * z.front
    leaf = lambda z: cut(tip(z) - z.neck, neck(z) + .001)
    placket = lambda z: cut(.013 - z.side, 1.236 - z.y, z.z)
    parts = cloth(fig, keep, lambda z: loose(z, sleeve=.018) - .007 * z.arm * smoothstep(.165, .195, z.reach), 9, .5, lambda z: kit.trunk_folds(z) + kit.sleeve_folds(z, .0045, (.06, .11, .15)), triangles=5200,
                  trims=[Trim(leaf, "cloth_second", turned, plain("linen", .007, False), density=1.2),
                         Trim(placket, "cloth_main", .0016, plain("linen", .004, False))], turn=.03, paint=plain("linen"))
    s = Surface(*parts)
    roll = cuff(fig, [(.196, .018), (.193, .0225), (.200, .0245), (.216, .0250), (.230, .0240), (.234, .0215), (.229, .0150)],
                shape=lambda t, r, k: .0016 * np.sin(np.radians(r * 3)) * np.sin(np.pi * k), mat="cloth_second", paint=plain("linen", 0))
    parts += roll + [stand(fig, [(.14, .0165), (.17, .0120), (.12, .0105), (.02, .0110)], 34, "cloth_second", plain("linen", 0))]
    parts += kit.buttons(s, [(.0, y, 0) for y in (1.215, 1.150, 1.085, 1.020, .955)], mat="cloth_leather", paint=lambda d: fabric.cloth(d, "leather", 0))
    return Piece("top:linen", parts, ["belly"], ["plain"])


def tunic(fig):
    """Belted tunic down to the thighs with embroidered borders."""
    open_ = lambda z: np.minimum(z.neck - .012, vee(z, 1.270, .22))
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.024, .33), open_(z))
    band = lambda z: np.where(z.arm > .5, .030 - (.33 - z.reach), .026 - open_(z))
    off = lambda z: loose(z, .011, .003, .024, .33)
    parts = cloth(fig, keep, off, 9, .7, lambda z: kit.trunk_folds(z) + kit.gathers(z, 1.035, 26, .0035, .03, .055) + kit.sleeve_folds(z, .005, (.08, .15, .22, .27)),
                  triangles=3700, trims=[Trim(band, "cloth_second", .0018, plain("linen", .004, False), density=1.2)], turn=.03, paint=plain("linen"))
    fall = Fall(1.050, .735, folds=13, depth=.018, gather=.003, clear=kit.clear_top)
    low = skirt(fig, fall, 96, 8, paint=plain("linen", 0), lining=5, density=.45)
    edge = skirt(fig, fall, 96, 3, s0=.86, s1=1.0, lift=.0018, mat="cloth_second", paint=plain("linen", .005, False), lining=None)
    strip = [p for p in parts if p.mat == "cloth_second" and len(p.lines)]
    left = strip[0]
    deco = [hem_ornament(edge, fall, .50, VINE, .036)]
    deco += kit.both([border_ornament(left, sleeve_end, VINE, .036, .015)])
    belt = girdle(fig, [*parts, low], 1.032, [(.021, .002), (.017, .0045), (-.017, .0045), (-.021, .002)], mat="cloth_leather", paint=kit.hide)
    b = Surface(belt)
    end = kit.strap(*_drop(b, (.052, 1.030, .2), .150, .024), .026, .003, "cloth_leather", kit.hide)
    end = b.fasten(end)
    end.w = garments.skirt_weights(fig, end.v, "closed")
    return Piece("top:tunic", parts + [low, edge, belt, end] + deco + buckle(b, (.004, 1.032, .2)), ["belly", "upper_arms"], [], ["over:vest"])


def _drop(surface, at, length, out):
    """Line that leaves a belt and hangs in front of the cloth."""
    q, n = surface.cast([at])
    t = np.linspace(0, 1, 8)
    p = q[0] + n[0] * .004 + np.column_stack([.010 * t, -length * t, out * t])
    return p, np.tile(n[0], (len(p), 1))


def blouse(fig):
    """Puffed sleeves, round collar, pleats on the chest and a small bow."""
    neck = lambda z: z.neck - .010
    keep = lambda z: np.minimum(body_and_sleeve(z, .930, .165), neck(z))

    def puff(z):
        t = np.clip(z.reach / .165, 0, 1)
        k = z.arm * smoothstep(-.02, .03, z.reach)
        body = np.sin(np.pi * np.clip(t * .92 + .10, 0, 1)) ** .7
        pleat = kit.ridge(np.radians(z.roll) * 7) * (.0045 * np.exp(-((1 - t) / .30)) + .0035 * np.exp(-t / .25))
        return k * (.030 * body + pleat)
    tucks = lambda z: .0016 * np.cos(np.clip(z.side, 0, .062) * 2 * np.pi / .0135) * (z.side < .062) * smoothstep(1.13, 1.16, z.y) * smoothstep(.02, .05, z.z)
    folds = lambda z: puff(z) + kit.trunk_folds(z, amount=.6) + kit.gathers(z, 1.045, 24, .003, .04, .05) + tucks(z)
    leaf = lambda z: cut(.043 + .010 * np.cos(np.radians(2 * z.az)) - z.neck, neck(z) + .001, ahead(z, z.side - .003 - .25 * np.maximum(1.345 - z.y, 0)))
    front = lambda z: cut(.010 - z.side, 1.332 - z.y, z.z)
    parts = cloth(fig, keep, lambda z: loose(z, .010, .002, .012, .16), 9, .3, folds, triangles=5300,
                  trims=[Trim(leaf, "cloth_second", turned, plain("cotton", .006, False), density=1.3),
                         Trim(front, "cloth_main", .0016, plain("cotton", 0))], paint=plain("cotton"))
    s = Surface(*parts)
    band = cuff(fig, [(.156, .0135), (.156, .0165), (.170, .0170), (.184, .0165), (.186, .0120)], mat="cloth_second", paint=plain("cotton", 0))
    parts += band + [stand(fig, [(.12, .0160), (.15, .0120), (.10, .0105), (.0, .0110)], 8, "cloth_second")]
    parts += kit.buttons(s, [(.0, y, 0) for y in (1.250, 1.195, 1.140, 1.085, 1.030, .975)], r=.0050, mat="cloth_leather", paint=lambda d: fabric.cloth(d, "leather", 0))
    parts += bow(fig, s, (0, 1.328, .2), .036, .024) + tails(fig, s, (0, 1.322, .2), [(.022, .085), (-.024, .098)], .020, weights=lambda v: fig.weights(v, ("spine_03",)))
    return Piece("top:blouse", parts, ["belly"], ["f"], ["over:coat", "over:cape", "over:shawl"])


def _wrap_fields(cross=1.215, slope=.42, width=.030):
    """Two fronts that cross. Returns keep(z), field of the left and of the right border."""
    n = np.hypot(1, slope)
    over = lambda z: ahead(z, (z.x - (z.y - cross) * slope) / n)       # her left front, on top
    below = lambda z: ahead(z, (-z.x - (z.y - cross) * slope) / n)
    neck = lambda z: np.minimum(z.neck - .012, np.maximum(over(z), below(z)))
    e = lambda z, d: np.minimum(z.neck - .012, d)
    left = lambda z: cut(width - e(z, over(z)), e(z, over(z)) + .002, np.where(z.z > 0, 1.0, z.x + .001))
    right = lambda z: cut(width - e(z, below(z)), e(z, below(z)) + .002, np.where(z.z > 0, .012 - over(z), .001 - z.x))
    return neck, left, right


def wrap(fig):
    """Crossed fronts with a contrasting border, wide sleeves and a knotted sash."""
    neck, left, right = _wrap_fields()
    keep = lambda z: np.minimum(body_and_sleeve(z, .905, .290), neck(z))
    hang = lambda z: np.column_stack([0 * z.x, -.034 * z.arm * smoothstep(.08, .29, z.reach) ** 1.5 * smoothstep(30, -80, z.roll), 0 * z.x])
    folds = lambda z: kit.trunk_folds(z) + kit.gathers(z, 1.045, 22, .004, .05, .06) + kit.sleeve_folds(z, .005, (.08, .15, .22)) + .003 * z.arm * smoothstep(.1, .28, z.reach) * np.sin(np.radians(z.roll * 5))
    end = lambda z: np.where(z.arm > .5, .028 - (.290 - z.reach), -1)
    parts = cloth(fig, keep, lambda z: loose(z, .011, .002, .030, .29), 9, .6, folds, hang, 3900, mirror=False,
                  trims=[Trim(right, "cloth_second", .0014, plain("cotton", .005, False)), Trim(left, "cloth_second", .0040, plain("cotton", .005, False)),
                         Trim(end, "cloth_second", .0016, plain("cotton", .005, False))], turn=.045, paint=plain("cotton"))
    sash = girdle(fig, parts, 1.045, [(.036, .002), (.030, .006), (.012, .0065), (-.006, .007), (-.024, .0065), (-.034, .005), (-.040, .001)], shape=sash_folds(), mat="cloth_accent",
                  paint=plain("silk", 0))
    s, body = Surface(sash), Surface(*parts, sash)
    knot = bow(fig, s, (.075, 1.045, .2), .030, .030, up=0)[2:]
    ends = tails(fig, body, (.075, 1.035, .2), [(.018, .190), (-.012, .150)], .034)
    return Piece("top:wrap", parts + [sash] + knot + ends, ["belly", "upper_arms"], [])


def sleeveless(fig):
    """Sleeveless tunic with a straight collar, an embroidered panel and slits at the sides."""
    open_ = lambda z: np.minimum(z.neck - .008, ahead(z, np.hypot(z.side / .75, z.y - 1.318) - .020))
    keep = lambda z: cut(z.y - 1.022, armhole(z, .126), open_(z))
    hole = lambda z: rim(z, armhole(z, .126), .011)
    panel = lambda z: cut(.036 - z.side, z.z, open_(z) + .001)
    parts = cloth(fig, keep, lambda z: loose(z, .010, .003), 9, .6, lambda z: kit.trunk_folds(z, amount=.8) + kit.gathers(z, 1.03, 22, .003, .03, .05), triangles=3700,
                  trims=[Trim(hole, "cloth_second", .0018, plain("linen", 0)), Trim(panel, "cloth_second", .0018, plain("linen", .004, False), density=1.2)], turn=.02, paint=plain("linen"))
    fall = Fall(1.045, .720, folds=12, depth=.016, gather=.003, clear=kit.clear_top)
    out = []
    for a, b in ((-84, 84), (96, 264)):
        out.append(skirt(fig, fall, 48, 8, span=(a, b), front="closed", paint=plain("linen", .012), lining=4, density=.6))
    strip = skirt(fig, fall, 15, 9, span=(-15.5, 15.5), lift=.0042, mat="cloth_second", paint=plain("linen", .004, False), lining=None)
    collar = [stand(fig, [(.26, .0100), (.24, .0085), (.0, .0105)], 7, "cloth_second", plain("linen", .004, False))]
    s = Surface(*[p for p in parts if p.mat == "cloth_second"])
    y = np.linspace(1.285, 1.085, 30)
    p, _ = s.cast(np.column_stack([0 * y, y, 0 * y + .2]))
    deco = [kit.ornament(s, p, np.tile([1.0, 0, 0], (len(p), 1)), TRIDENT_SIDE, .040)]
    y = np.linspace(.965, .735, 30)
    p, _ = Surface(strip).cast(np.column_stack([0 * y, y, 0 * y + .2]))
    deco.append(kit.ornament(Surface(strip), p, np.tile([1.0, 0, 0], (len(p), 1)), TRIDENT_SIDE, .040))
    belt = girdle(fig, parts + out, 1.030, [(.019, .001), (.014, .0055), (0, .007), (-.014, .0055), (-.019, .001)], mat="cloth_accent", paint=ribbon("cotton"))
    b = Surface(belt)
    clasp = kit.button(*(x[0] for x in b.cast([(0, 1.030, .2)])), r=.017, h=.006, sides=20)
    return Piece("top:sleeveless", parts + out + [strip] + collar + deco + [belt, b.fasten(clasp, clasp.v.mean(0))], ["belly"], ["sleeveless"])


TRIDENT_SIDE = [petal(-.012, 0, .024, .0050, 0), petal(-.006, .003, .020, .0034, 48), petal(-.006, -.003, .020, .0034, -48), disc(.0165, 0, .0030, n=6)]


def scholar(fig):
    """High collar, asymmetric closing with frogs and wide turned cuffs."""
    keep = lambda z: np.minimum(body_and_sleeve(z, .885, .415), z.neck - .008)
    # The front closes on her left: from the collar out to the chest and straight down.
    edge = lambda z: np.where(z.y > 1.255, .012 + (1.375 - np.minimum(z.y, 1.375)) * .55, .078)
    piping = lambda z: cut(.005 - np.abs(edge(z) - z.x - .004), z.z - .02, z.y - .890, z.neck - .010)
    hem = lambda z: np.where(z.arm > .5, -1, .014 - (z.y - .885))
    folds = lambda z: kit.trunk_folds(z, amount=.8) + kit.sleeve_folds(z, .0045)
    parts = cloth(fig, keep, lambda z: loose(z, .011, .004, .019, .38), 10, .55, folds, triangles=4400, mirror=False,
                  trims=[Trim(piping, "cloth_accent", .0034, plain("silk", 0)), Trim(hem, "cloth_second", .0018, plain("cotton", 0))], under=True, turn=.03, paint=plain("cotton", 0))
    band = cuff(fig, [(.382, .0190), (.379, .0225), (.388, .0245), (.412, .0250), (.436, .0245), (.442, .0220), (.437, .0150)], mat="cloth_second", paint=plain("cotton", 0))
    line = cuff(fig, [(.382, .0232), (.384, .0262), (.390, .0262), (.392, .0240)], mat="cloth_accent", paint=plain("silk", 0), lining=None)
    neck = [stand(fig, [(.42, .0100), (.40, .0082), (.20, .0085), (.0, .0105)], 5, "cloth_second", plain("cotton", 0), columns=48),
            stand(fig, [(.44, .0108), (.42, .0116), (.39, .0106)], 5, "cloth_accent", plain("silk", 0), columns=48, lining=None)]
    s = Surface(*parts)
    frogs = []
    for x, y in ((.030, 1.325), (.062, 1.270), (.078, 1.195), (.078, 1.110), (.078, 1.025)):
        frogs.append(cord(s, [(x - .030, y, .2), (x - .020, y + .006, .2), (x, y + .002, .2), (x + .018, y + .006, .2), (x + .026, y, .2)], .0024, "cloth_accent", paint=plain("silk", 0)))
        frogs += kit.buttons(s, [(x, y, 0)], r=.0052)
    return Piece("top:scholar", parts + band + line + neck + frogs, ["chest", "belly", "upper_arms"], ["fine"], ["over:shawl"])


def sailor(fig):
    """Striped shirt with a square collar and a neckerchief."""
    neck = lambda z: np.minimum(z.neck - .014, vee(z, 1.255, .34))
    keep = lambda z: np.minimum(body_and_sleeve(z, .905, .300), neck(z))
    back = lambda z: cut(z.y - 1.215, .108 - z.side)
    front = lambda z: cut(.060 + .022 * smoothstep(1.27, 1.36, z.y) - vee(z, 1.255, .34), z.y - 1.245)
    leaf = lambda z: cut(np.where(z.z > .0, front(z), back(z)), neck(z) + .001)

    def stripes(d):
        out = plain("cotton", .014)(d)
        p = np.where(d["arm"] > .5, .45 - d["reach"], d["pos"][:, 1])
        t = np.abs((p / .030) % 1 - .5) * .030
        inside = smoothstep(.0055 + .0008, .0055 - .0008, t) * smoothstep(.016, .018, d["edge"])
        return fabric.shade(out, .92 * inside, (.24, .32, .50))
    parts = cloth(fig, keep, lambda z: loose(z, .010, .004, .019, .30), 9, .5, lambda z: kit.trunk_folds(z) + kit.sleeve_folds(z, .0045, (.08, .15, .22, .26)), triangles=6000,
                  trims=[Trim(leaf, "cloth_second", .0050, _lined(plain("cotton", 0)), density=1.3)], turn=.03, paint=stripes)
    s = Surface(*parts)
    knot = (0, 1.232, .2)
    parts += bow(fig, s, knot, .040, .030, up=-.3) + tails(fig, s, (0, 1.225, .2), [(.036, .115), (-.040, .100)], .040, weights=lambda v: garments.scarf_weights(fig, v, int(v[:, 0].mean() > 0)))
    return Piece("top:sailor", parts, ["belly", "upper_arms"], [])


def _lined(paint, at=(.008, .013), colour=(1.0, 1.0, 1.0), ground=.80):
    """Bright lines that follow the border."""
    def run(d):
        out = paint(d)
        out["base"] = out["base"] * ground
        k = np.max([fabric.line(d["edge"], x, .0022) for x in at], 0)
        return fabric.tint(out, colour, k)
    return run


def work(fig):
    """Laced work shirt with a yoke, a pocket and buttoned sleeves."""
    neck = lambda z: np.minimum(z.neck - .010, vee(z, 1.235, .16))
    keep = lambda z: np.minimum(body_and_sleeve(z, .880 + .020 * np.sin(np.radians(z.az)) ** 4, .412), neck(z))
    yoke = lambda z: cut(z.y - lerp(1.245, 1.288, z.front), neck(z) + .001, .060 - z.reach * (z.arm > .3), ahead(z, z.side - .020))
    edge = lambda z: cut(.011 - vee(z, 1.235, .16), z.y - 1.190, z.z, z.neck - .010)
    pocket = lambda z: cut(.030 - np.abs(z.side - .068), .034 - np.abs(z.y - 1.185) - .25 * np.abs(z.side - .068) * (z.y < 1.185), z.z)
    patch = lambda z: cut(z.arm - .5, .042 - np.hypot(z.reach - .225, np.radians((z.roll - 150 + 180) % 360 - 180) * .045))
    folds = lambda z: kit.trunk_folds(z) + kit.sleeve_folds(z, .0055, (.08, .14, .20, .26, .32))
    parts = cloth(fig, keep, lambda z: loose(z, .012, .006, .020, .36), 9, .6, folds, triangles=5200,
                  trims=[Trim(yoke, "cloth_second", .0018, plain("canvas", .004)), Trim(edge, "cloth_second", .0024, plain("canvas", 0)), Trim(pocket, "cloth_main", .0022, plain("canvas", .004)),
                         Trim(patch, "cloth_leather", .0020, kit.hide)], turn=.03, paint=plain("canvas"))
    s = Surface(*parts)
    band = cuff(fig, [(.398, .0150), (.398, .0185), (.418, .0185), (.442, .0180), (.444, .0130)], mat="cloth_second", paint=plain("canvas", 0))
    parts += band + [stand(fig, [(.22, .0105), (.20, .0088), (.0, .0110)], 14, "cloth_second", plain("canvas", .004))]
    lace = []
    for y in (1.250, 1.275, 1.300, 1.325):
        w = .012 + (y - 1.235) * .16
        for k in (1, -1):
            lace.append(cord(s, [(-w * k, y, .2), (w * k, y + .024, .2)], .0019, lift=.003 if k > 0 else .005, n=6, bridge=True))
    ends = [cord(s, [(.012 * k, 1.250, .2), (.024 * k, 1.225, .2), (.020 * k, 1.190 - .01 * k, .2)], .0019, lift=.003, n=9) for k in (1, -1)]
    flap = kit.buttons(s, [(.068, 1.196, 0), (-.068, 1.196, 0)], r=.0055, mat="cloth_leather", paint=lambda d: fabric.cloth(d, "leather", 0))
    return Piece("top:work", parts + lace + ends + flap, ["belly", "upper_arms"], ["work", "plain"])


# --- dresses ---------------------------------------------------------------------------------------

def long_dress(fig):
    """Laced bodice, bell sleeves and a skirt with waves around the hem."""
    open_ = lambda z: np.minimum(z.neck - .022, ahead(z, np.maximum(z.side - .062, 1.318 - z.y + 1.2 * np.maximum(z.side - .045, 0))))
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.022, .275), open_(z))
    bodice = lambda z: cut(1.285 - .55 * np.maximum(z.side - .055, 0) - z.y - .02 * (1 - z.front), z.y - 1.022, .3 - z.arm, ahead(z, z.side - .017))
    band = lambda z: np.where(z.arm > .5, .024 - (.275 - z.reach), .012 - open_(z))
    hang = lambda z: np.column_stack([0 * z.x, -.040 * z.arm * smoothstep(.12, .275, z.reach) ** 1.4 * smoothstep(40, -80, z.roll), 0 * z.x])
    bell = lambda z: .0045 * z.arm * smoothstep(.14, .26, z.reach) * np.sin(np.radians(z.roll * 6)) + kit.sleeve_folds(z, .004, (.07, .13))
    parts = cloth(fig, keep, lambda z: loose(z, .009, .0, .033, .275), 9, .15, lambda z: bell(z) + kit.crease(z, (.13, 1.27), (.05, 1.22), .012, .004), hang, 2100,
                  trims=[Trim(bodice, "cloth_second", .0032, plain("cotton", .006, False), density=1.1), Trim(band, "cloth_accent", .0020, ribbon("cotton"))], turn=.05, paint=plain("cotton"))
    fall = Fall(1.040, .150, .012, .105, 13, .034, .005, tilt=.02)
    low = skirt(fig, fall, 84, 11, paint=plain("cotton", 0), lining=8, density=.45)
    edge = skirt(fig, fall, 84, 2, s0=.925, s1=1.0, lift=.0024, mat="cloth_second", paint=plain("cotton", .006, False), lining=None, density=.6)
    deco = [hem_ornament(edge, fall, .46, WAVE, .037, 200)]
    s = Surface(*parts)
    lace = []
    for y in (1.055, 1.090, 1.125, 1.160, 1.195, 1.230):
        for k in (1, -1):
            lace.append(cord(s, [(-.023 * k, y, .2), (0, y + .016, .2), (.023 * k, y + .032, .2)], .0021, "cloth_accent", .0035 if k > 0 else .0055, paint=plain("silk", 0), n=6))
    belt = girdle(fig, [*parts, low], 1.028, [(.016, .003), (.012, .0065), (-.012, .0065), (-.016, .003)], mat="cloth_accent", paint=ribbon("cotton"))
    knot = bow(fig, s, (0, 1.052, .2), .028, .015, paint=plain("silk", 0), up=-.2)
    return Piece("dress:long", parts + [low, edge, belt] + deco + lace + knot, ["belly", "hips", "thighs", "knees", "upper_arms"], ["f", "long"], ["over:coat", "shoes:tall"])


def midi(fig):
    """Buttoned dress with a white collar, short sleeves and a wide sash tied behind."""
    neck = lambda z: np.minimum(z.neck - .012, vee(z, 1.290, .30))
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.034, .150), neck(z))
    leaf = lambda z: cut(.044 + .012 * np.exp(-(((z.az - 35) / 25) ** 2)) * (z.z > 0) - z.neck, neck(z) + .001, ahead(z, z.side - .004 - .20 * np.maximum(1.325 - z.y, 0)))
    end = lambda z: np.where(z.arm > .5, .024 - (.150 - z.reach), -1)
    front = lambda z: cut(.011 - z.side, 1.292 - z.y, z.z)
    cap = lambda z: z.arm * .012 * np.exp(-(((z.reach - .035) / .05) ** 2)) * (1 + .5 * np.sin(np.radians(z.roll * 8)))
    white = plain("cotton", .007, False)
    parts = cloth(fig, keep, lambda z: loose(z, .010, .0, .019, .15), 9, .3, lambda z: cap(z) + kit.trunk_folds(z, amount=.7) + kit.gathers(z, 1.06, 24, .003, .03, .05), triangles=2300,
                  trims=[Trim(leaf, "cloth_second", turned, white, density=1.3), Trim(end, "cloth_second", .0024, white, density=1.2),
                         Trim(front, "cloth_main", .0016, plain("cotton", 0))], turn=.03, paint=plain("cotton"))
    fall = Fall(1.060, .400, .012, .095, 15, .030, .006)
    low = skirt(fig, fall, 84, 10, paint=plain("cotton", 0), lining=7, density=.45)
    lines = [skirt(fig, fall, 84, 2, s0=a, s1=b, lift=.0018, mat="cloth_second", paint=plain("cotton", 0), lining=None, density=.45) for a, b in ((.87, .895), (.925, .975))]
    sash = girdle(fig, [*parts, low], 1.050, [(.034, .001), (.028, .0055), (.010, .0065), (-.010, .0065), (-.028, .0055), (-.034, .001)], shape=sash_folds(.0018), paint=plain("silk", 0), mat="cloth_accent")
    s, body = Surface(*parts), Surface(sash, low)
    knot = bow(fig, Surface(sash), (0, 1.050, -.2), .070, .046) + tails(fig, body, (0, 1.040, -.2), [(.050, .260), (-.055, .230)], .046)
    dots = kit.buttons(s, [(0, y, 0) for y in (1.275, 1.225, 1.175, 1.125)], r=.0055)
    collar = stand(fig, [(.10, .0170), (.13, .0130), (.08, .0115), (.0, .0120)], 18, "cloth_second")
    return Piece("dress:midi", parts + [low, *lines, sash, collar] + knot + dots, ["belly", "hips", "thighs"], ["f"])


def robe(fig):
    """Long robe with crossed fronts, wide sleeves and a broad belt."""
    neck, left, right = _wrap_fields(1.235, .36, .034)
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.028, .385), neck(z))
    hang = lambda z: np.column_stack([0 * z.x, -.075 * z.arm * smoothstep(.15, .385, z.reach) ** 1.5 * smoothstep(50, -80, z.roll), 0 * z.x])
    folds = lambda z: kit.trunk_folds(z) + kit.gathers(z, 1.05, 20, .0035, .03, .07) + kit.sleeve_folds(z, .0055, (.08, .16, .24)) + .004 * z.arm * smoothstep(.2, .36, z.reach) * np.sin(np.radians(z.roll * 5 + 40))
    end = lambda z: np.where(z.arm > .5, .040 - (.385 - z.reach), -1)
    parts = cloth(fig, keep, lambda z: loose(z, .012, .001, .036, .385), 10, .6, folds, hang, 3100, mirror=False,
                  trims=[Trim(right, "cloth_second", .0014, plain("wool", .005, False)), Trim(left, "cloth_second", .0042, plain("wool", .005, False)),
                         Trim(end, "cloth_second", .0020, plain("wool", .005, False))], turn=(lambda p: lerp(.014, .11, smoothstep(.20, .26, np.abs(p[:, 0]))),), paint=plain("wool"))
    fall = Fall(1.050, .130, .014, .078, 11, .028, .004)
    low = skirt(fig, fall, 78, 11, paint=plain("wool", 0), lining=8, density=.45)
    # The border of the upper front goes on down to the hem, a little to her right.
    strip = skirt(fig, fall, 9, 13, span=(-25, -8), lift=.0035, mat="cloth_second", paint=plain("wool", .005, False), lining=None, density=.8)
    edge = skirt(fig, fall, 78, 2, s0=.955, s1=1.0, lift=.0022, mat="cloth_second", paint=plain("wool", 0), lining=None, density=.6)
    belt = girdle(fig, [*parts, low, strip], 1.040, [(.040, .005), (.035, .0100), (-.035, .0100), (-.040, .005)], mat="cloth_accent", paint=ribbon("wool", .007))
    line = girdle(fig, [belt], 1.040, [(.007, .0015), (.005, .0055), (-.005, .0055), (-.007, .0015)], mat="cloth_leather", paint=lambda d: fabric.cloth(d, "leather", 0))
    knot = bow(fig, Surface(line), (-.01, 1.040, .2), .022, .012, "cloth_leather", lambda d: fabric.cloth(d, "leather", 0), up=-.6)
    ends = tails(fig, Surface(line, low), (-.01, 1.034, .2), [(.016, .230), (-.014, .200)], .012, "cloth_leather", lambda d: fabric.cloth(d, "leather", 0))
    q = Surface(strip)
    deco = [kit.ornament(q, bgeo.resample(strip.grid[4][2:12], 60), np.tile([1.0, 0, 0], (60, 1)), RHOMBS, .040)]
    return Piece("dress:robe", parts + [low, strip, edge, belt, line] + knot + ends + deco, ["belly", "hips", "thighs", "knees", "upper_arms"], ["long", "elder", "fine"], ["over:coat", "over:vest"])


def pinafore(fig):
    """A pinafore with ruffled shoulders and pockets over a light blouse."""
    neck = lambda z: z.neck - .010
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.105, .330), neck(z))
    leaf = lambda z: cut(.040 + .006 * np.cos(np.radians(3 * z.az)) - z.neck, neck(z) + .001, ahead(z, z.side - .003 - .25 * np.maximum(1.345 - z.y, 0)))
    light = plain("cotton")
    folds = lambda z: kit.trunk_folds(z, amount=.6) + kit.sleeve_folds(z, .0045, (.08, .15, .22)) + z.arm * (.012 * smoothstep(.12, .29, z.reach) + .004 * smoothstep(.25, .32, z.reach) * np.sin(np.radians(z.roll * 9)))
    under = cloth(fig, keep, lambda z: loose(z, .008, .0, .013, .3), 9, .2, folds, triangles=1450, mat="cloth_second",
                  trims=[Trim(leaf, "cloth_second", turned, plain("cotton", .006, False), density=1.3)], paint=light)
    under += cuff(fig, [(.322, .0125), (.322, .0160), (.336, .0165), (.350, .0160), (.352, .0110)], mat="cloth_second", paint=plain("cotton", 0))
    strap = lambda z: np.where(z.y > 1.0, .021 - np.abs(z.side - .078 - .012 * smoothstep(1.24, 1.33, z.y)), -1)
    bib = lambda z: lerp(1.165, 1.225 + .10 * np.maximum(z.side - .05, 0), z.front) - z.y
    over = cloth(fig, lambda z: cut(np.maximum(bib(z), strap(z)), z.y - 1.036, .30 - z.arm), .0225, 11, .5,
                 lambda z: kit.gathers(z, 1.05, 18, .002, .03, .04) + kit.crease(z, (.125, 1.16), (.05, 1.12), .012, .003), triangles=1500, paint=plain("linen", .010), turn=.02)
    fall = Fall(1.060, .425, .018, .092, 13, .028, .005)
    low = skirt(fig, fall, 84, 10, paint=plain("linen", 0), lining=7, density=.45)
    edge = skirt(fig, fall, 84, 2, s0=.90, s1=.93, lift=.0018, mat="cloth_accent", paint=plain("linen", 0), lining=None, density=.6)
    pockets = [skirt(fig, fall, 10, 5, span=(a, a + 27), s0=.20, s1=.46, lift=.0040, paint=plain("linen", .007), lining=None, rims="top bottom sides") for a in (18, -45)]
    tops = [skirt(fig, fall, 10, 2, span=(a, a + 27), s0=.19, s1=.235, lift=.0062, mat="cloth_accent", paint=plain("linen", 0), lining=None, rims="top bottom sides") for a in (18, -45)]
    band = girdle(fig, [*over, low], 1.045, [(.019, .001), (.015, .004), (-.015, .004), (-.019, .001)], mat="cloth_accent", paint=ribbon("cotton"))
    s = Surface(*over)
    dots = kit.buttons(s, [(.078, 1.208, 0), (-.078, 1.208, 0)], r=.0080)
    knot = bow(fig, Surface(band), (0, 1.045, -.2), .050, .034) + tails(fig, Surface(band, low), (0, 1.036, -.2), [(.035, .190), (-.040, .170)], .034)
    return Piece("dress:pinafore", under + over + [low, edge, *pockets, *tops, band] + _ruffle(fig, s) + dots + knot, ["belly", "hips", "upper_arms"], ["f", "work"], ["over:coat", "over:vest", "over:cape", "over:shawl", "over:apron"])


def _ruffle(fig, surface):
    """A wavy strip that stands up along the outer side of the shoulder straps."""
    t = np.linspace(0, 1, 37)
    y = np.interp(t, [0, .42, .58, 1], [1.19, 1.36, 1.36, 1.17])
    x = .101 + .012 * smoothstep(1.24, 1.33, y)
    front = t < .5
    p, n = [], []
    for a, b, f in zip(x, y, front):
        q, m = surface.cast([(a - .006, b, 0)], (0, 0, -1) if f else (0, 0, 1)) if b < 1.31 else surface.cast([(a - .006, 1.5, np.interp(t[len(p)], [.38, .62], [.03, -.07]))], (0, -1, 0))
        p.append(q[0]), n.append(m[0])
    p, n = np.array(p), np.array(n)
    for _ in range(4):
        p[1:-1], n[1:-1] = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4, unit(n[:-2] + 2 * n[1:-1] + n[2:])
    wide = .034 * np.sin(np.pi * t) ** .55
    s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]
    rows = np.linspace(0, 1, 4)
    out = unit(np.array([.85, .10, 0]) + .75 * n)
    wave = np.sin(s * 2 * np.pi / .030)
    g = np.stack([p + out * (wide * k)[:, None] + unit(np.gradient(p, axis=0)) * (wave * .003 * k)[:, None] + n * (wave * .0075 * k * np.minimum(wide / .02, 1))[:, None] for k in rows], 1)
    g[..., 1] -= .010 * rows ** 2 * np.sin(np.pi * t)[:, None]
    q = kit.sheet(fig, lambda b: g, {"spine_03": 1.0}, .0022, lining=0, rims="bottom sides", mat="cloth_main", paint=plain("linen", .005, False))
    surface.fasten(q)
    return kit.both([q])


# --- over ------------------------------------------------------------------------------------------

def vest(fig):
    """Open vest with a border, two pockets and a strap behind."""
    line = lambda z: ahead(z, z.side - .030 - .030 * smoothstep(1.10, 1.30, z.y) - .035 * smoothstep(1.02, .94, z.y))
    hem = lambda z: z.y - .965 + .022 * np.exp(-(((z.az - 34) / 16) ** 2)) + .010 * smoothstep(120, 170, z.az)
    keep = lambda z: cut(hem(z), armhole(z, .120), z.neck - lerp(.014, .040, z.front), line(z))
    border = lambda z: .013 - np.minimum(np.minimum(hem(z), line(z)), z.neck - lerp(.014, .040, z.front))
    hole = lambda z: rim(z, armhole(z, .120), .010)
    parts = cloth(fig, keep, lambda z: .031 + .007 * (1 - z.front) + .004 * np.exp(-(((z.y - 1.03) / .06) ** 2)), 11, .8, lambda z: kit.crease(z, (.135, 1.13), (.06, 1.09), .012, .003) + kit.crease(z, (.13, 1.10), (.03, 1.05), .013, .003, True), triangles=4400,
                  trims=[Trim(border, "cloth_accent", .0020, ribbon("cotton"), density=1.2), Trim(hole, "cloth_accent", .0020, ribbon("cotton"), density=1.2)],
                  thick=.0035, clear=kit.clear_over, paint=plain("wool", 0),
                  turn=(lambda p: lerp(.060, .012, smoothstep(.095, .120, np.abs(p[:, 0])) * smoothstep(1.06, 1.12, p[:, 1])),))      # shallow around the arms
    s = Surface(*parts)
    for x in (1, -1):
        p, n = s.cast([(x * a, 1.030 + .10 * (a - .098), .1) for a in np.linspace(.070, .128, 7)][::x])
        parts.append(s.fasten(kit.strap(p, n, .017, .0032, "cloth_second", plain("wool", .003))))
    strap = girdle(fig, kit.Girth(fig, parts), 1.045, [(.011, .004), (.009, .0070), (-.009, .0070), (-.011, .004)], columns=18, span=(125, 235), mat="cloth_leather", paint=kit.hide)
    dots = kit.buttons(s, [(x, y, 0) for y in (1.120, 1.075, 1.030) for x in (.046, -.046)], r=.0065)
    return Piece("over:vest", parts + [strap] + dots, [], [])


def coat(fig):
    """Long open coat with lapels, turned cuffs and tails on springs."""
    line = lambda z: ahead(z, z.side - .022 - .062 * smoothstep(1.10, 1.34, z.y))
    neck = lambda z: np.minimum(z.neck - lerp(.008, .024, z.front), line(z))
    keep = lambda z: np.minimum(body_and_sleeve(z, 1.022, .350), neck(z))
    # One leaf from the lapels, widest over the chest, to the collar behind, with a notch between them.
    wide = lambda z: .037 * smoothstep(1.105, 1.24, z.y) + .007 * np.exp(-(((z.y - 1.27) / .035) ** 2)) * z.front
    notch = lambda z: 1.6 * np.maximum(.013 - np.abs(z.y - 1.300 - .35 * (z.side - .10)), 0) * z.front
    leaf = lambda z: cut(wide(z) - neck(z) - notch(z), z.y - 1.105, neck(z) + .001, .4 - z.arm, np.maximum(.4 * (z.z - .062), 2 * (z.y - 1.295)) + 5 * np.maximum(-z.z, 0))
    border = lambda z: cut(.013 - line(z), 1.128 - z.y, z.z)
    folds = lambda z: kit.trunk_folds(z, amount=.7) + kit.sleeve_folds(z, .004, (.08, .14, .20))
    parts = cloth(fig, keep, lambda z: lerp(.034 + .008 * (1 - z.front), .046 - .010 * smoothstep(.18, .34, z.reach), z.arm * smoothstep(-.04, .06, z.reach)), 12, .7, folds, triangles=2900,
                  trims=[Trim(leaf, "cloth_second", lambda z: .0045 + .010 * smoothstep(.050, .020, z.neck), plain("wool", .006, False), density=1.2),
                         Trim(border, "cloth_second", .0022, plain("wool", 0))], thick=.0038, turn=(lambda p: lerp(.012, .055, smoothstep(1.07, 1.16, p[:, 1])),), clear=kit.clear_over, paint=plain("wool", 0))
    fall = Fall(1.045, .400, folds=10, depth=.026, gather=.002, clear=kit.clear_over)
    low = skirt(fig, fall, 56, 10, opening=9, paint=plain("wool", .016), lining=0, thick=.004, density=.45)
    edges = [skirt(fig, fall, 3, 10, span=q, lift=.0024, front="open", mat="cloth_second", paint=plain("wool", 0), lining=None, density=.8) for q in ((9, 14.5), (345.5, 351))]
    band = cuff(fig, [(.330, .0400), (.326, .0465), (.336, .0500), (.368, .0515), (.402, .0520), (.410, .0485), (.404, .0360)], mat="cloth_second", paint=plain("wool", 0))
    line2 = cuff(fig, [(.330, .0480), (.333, .0525), (.340, .0530), (.343, .0505)], mat="cloth_accent", paint=plain("silk", 0), lining=None)
    belt = girdle(fig, kit.Girth(fig, [*parts, low]), 1.030, [(.024, .008), (.019, .0135), (-.019, .0135), (-.024, .008)], columns=46, span=(16, 344), mat="cloth_second", paint=ribbon("wool"))
    s, b = Surface(*parts), Surface(belt)
    dots = kit.buttons(s, [(x, y, 0) for y in (1.105, 1.070) for x in (.042, -.042)], r=.0085, h=.0045)
    dots += kit.buttons(b, [(x, 1.030, 0) for x in (.055, -.055)], (0, 0, 1), r=.0085, h=.0045)
    flaps = [skirt(fig, fall, 9, 3, span=(a, a + 24), front="open", s0=.16, s1=.235, lift=.0050, mat="cloth_second", paint=plain("wool", .005), lining=None, rims="top bottom sides") for a in (38, 298)]
    return Piece("over:coat", parts + [low, *edges, belt, *flaps] + band + line2 + dots, [], ["long"], ["top:tunic", "top:wrap", "top:sleeveless"])


def _calm(y):
    from scipy.ndimage import gaussian_filter1d
    return gaussian_filter1d(y, 6.0, mode="wrap")


class Mantle:
    """Cloth over the shoulders: from the neck over the arms and straight down.

    hem       azimuth in degrees (0 front, 180 back) -> height of the border on the base body
    start     metres from the neck where it begins"""

    def __init__(self, hem, off=.026, flare=.030, folds=16, depth=.016, start=.012, rows=(6, 9), phase=.6):
        self.hem, self.off, self.flare, self.folds, self.depth, self.start, self.rows, self.phase = hem, off, flare, folds, depth, start, rows, phase

    def valley(self, az, s):
        t = np.radians(az)
        p = self.folds * t + 1.0 * np.sin(2 * t + .5) + .5 * np.sin(3 * t) + self.phase
        return (.5 + .5 * np.cos(p)) ** 1.4 * (.75 + .25 * np.sin(2 * t + 1.6))

    def profile(self, body):
        """Radius over the shoulders and the widest circle, per direction."""
        key = "mantle"
        if key not in body._cache:
            v = body.clothed(9)
            own = body.weight_of("spine", "clavicle", "upperarm", "neck", "pelvis", "lowerarm") > .5
            tree = body.tree(v, own)
            th = np.linspace(0, 2 * np.pi, 72, endpoint=False)
            top, c = body.p("Head")[1], body.p("neck_01") + [0, 0, .026]
            rs = np.linspace(.03, .40, 60)
            h = np.full((72, 60), np.nan)
            for i, a in enumerate(th):
                for j, r in enumerate(rs):
                    x = tree.ray_cast(Vector((c[0] + r * np.sin(a), top, c[2] + r * np.cos(a))), Vector((0, -1, 0)), 1.0)
                    if x[0] is not None:
                        h[i, j] = x[0][1]
            body._cache[key] = th, rs, h, c
        return body._cache[key]

    def __call__(self, body, A, extra=0.0, s0=0.0, s1=1.0):
        """Grid for the azimuths `A` (1d). `s0`, `s1`: part of the way down."""
        k = body.p("neck_01")[1] / FEMALE["neck_01"][1]
        th, rs, h, c = self.profile(body)
        lines = []
        border = _calm(body.neck(np.degrees(th), 0.0, self.start)[:, 1])
        for i, a in enumerate(th):
            # The nape must not lift the cloth above its own border.
            y = np.minimum(np.where(np.isnan(h[i]), -9, h[i]), border[i] + .010)
            low = self.hem(min(np.degrees(a), 360 - np.degrees(a))) * k
            pts = [(r, q) for r, q in zip(rs, y) if q > low + .012]
            hull = []           # upper concave outline: cloth does not follow hollows
            for p in pts:
                while len(hull) > 1 and (hull[-1][0] - hull[-2][0]) * (p[1] - hull[-2][1]) - (hull[-1][1] - hull[-2][1]) * (p[0] - hull[-2][0]) >= 0:
                    hull.pop()
                hull.append(p)
            hull = np.array(hull)
            q = bgeo.resample(hull, 24) if len(hull) > 1 else np.repeat(hull, 24, 0)
            lines.append(q)
        lines = np.array(lines)
        for _ in range(14):
            lines = .5 * lines + .25 * (np.roll(lines, 1, 0) + np.roll(lines, -1, 0))
        a = (np.asarray(A) % 360) / 5.0
        i, w = np.floor(a).astype(int) % 72, (a - np.floor(a))[:, None, None]
        q = lines[i] * (1 - w) + lines[(i + 1) % 72] * w
        n1, n2 = self.rows
        out = np.zeros((len(A), n1 + n2, 3))
        azi = np.radians(A)
        for j, x in enumerate(A):
            r0 = body.neck(x, 0.0, self.start)
            r0 = np.hypot(r0[0] - c[0], r0[2] - c[2])
            p = q[j]
            p = np.vstack([[r0, np.interp(r0, p[:, 0], p[:, 1])], p[p[:, 0] > min(r0 + .006, p[-2, 0])]])
            d = np.gradient(p, axis=0)
            m = unit(np.column_stack([-d[:, 1], d[:, 0]]))
            p = p + m * (self.off * (.55 + .45 * np.linspace(0, 1, len(p)) ** .5))[:, None]
            low = self.hem(min(x % 360, 360 - x % 360)) * k
            end = p[-1]
            t = np.linspace(0, 1, 14)[1:]
            drop = np.maximum(end[1] - low, .004)
            fall = np.column_stack([end[0] + .012 * np.minimum(t * 4, 1) + self.flare * t * drop / .25, end[1] - drop * t])
            line = np.vstack([p, fall])
            s = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            f = lerp(s0, s1, np.linspace(0, 1, n1 + n2)) * s[-1]
            line = np.column_stack([np.interp(f, s, line[:, 0]), np.interp(f, s, line[:, 1])])
            if s0 == 0:
                line[1:-1] = (line[:-2] + 2 * line[1:-1] + line[2:]) / 4
            g = f / s[-1]
            line[:, 0] += extra + (.8 - self.valley(x, g)) * self.depth * smoothstep(.22, 1, g)
            if extra:
                line[:, 1] += extra * (1 - g) * .8
            out[j] = np.column_stack([c[0] + line[:, 0] * np.sin(azi[j]), line[:, 1], c[2] + line[:, 0] * np.cos(azi[j])])
        return self.free(body, out, .031 + extra, s0)

    def free(self, body, g, least, s0):
        """Pushes the cloth out where a top below would show."""
        if "mantle tree" not in body._cache:
            own = body.weight_of("spine", "clavicle", "upperarm", "pelvis", "lowerarm") > .5
            body._cache["mantle tree"] = [body.tree(garments._dense(body, 9, k, np.zeros(len(body.v))), own) for k in (0, .8)]
        out = np.gradient(g, axis=1)
        out = unit(np.cross(np.gradient(g, axis=0), out))
        out *= np.sign((out * (g - g.mean((0, 1)))).sum())
        for _ in range(10):         # No folds in it: pushing along them would make knots.
            out[1:-1] = unit(out[:-2] + out[1:-1] + out[2:])
        push = np.zeros(g.shape[:2])
        for tree in body._cache["mantle tree"]:
            for ij in np.ndindex(g.shape[:2]):
                q, n, _, d = tree.find_nearest(Vector(g[ij]), .08)
                if q is not None:
                    n = np.array(n)
                    k = least - (g[ij] - np.array(q)) @ n
                    push[ij] = max(push[ij], min(k / max(n @ out[ij], .5), .035))
        for _ in range(3):          # A calm lift that covers the highest places.
            push[1:-1] = np.maximum(push[1:-1], .92 * np.maximum(push[:-2], push[2:]))
        for _ in range(6):
            push[1:-1] = .5 * push[1:-1] + .25 * (push[:-2] + push[2:])
            push[:, 1:-1] = .6 * push[:, 1:-1] + .2 * (push[:, :-2] + push[:, 2:])
        if s0 == 0:
            push[:, 0] = .6 * push[:, 1]
        return g + out * push[..., None] * 1.05


def mantle_weights(fig, front=None):
    """Arms and shoulders carry the cloth, the back hangs from the springs of the cape."""
    def run(p):
        az = np.abs(np.degrees(np.arctan2(p[:, 0], p[:, 2] + .012)))
        # An arm that comes down swings the cloth below it inwards: it takes hold slowly, or the back would crease.
        body = fig.weights(p, ("spine_02", "spine_03", "clavicle_l", "clavicle_r"), 60)
        arm = smoothstep(.06, .27, np.abs(p[:, 0]))
        body = {b: x * (1 - arm) for b, x in body.items()}
        for side, on in (("l", p[:, 0] > 0), ("r", p[:, 0] <= 0)):
            body[f"upperarm_{side}"] = arm * on
        k = smoothstep(80, 170, az) * (1 - .6 * arm)
        out = {}
        for w, a in ((body, 1 - k), (garments.cape_weights(fig, p, bones=("spine_02", "spine_03", "clavicle_l", "clavicle_r")), k)):
            for b, x in w.items():
                out[b] = out.get(b, 0) + x * a
        if front:
            f = front(p, az)
            s = np.where(p[:, 0] > 0, 1, 0)
            out = {b: x * (1 - f) for b, x in out.items()}
            for side in (0, 1):
                for b, x in garments.scarf_weights(fig, p, side).items():
                    out[b] = out.get(b, 0) + x * f * (s == side)
        return out
    return run


def cape(fig):
    """Short cape with a standing collar and a clasp, longer behind."""
    hem = lambda a: 1.095 - .16 * float(smoothstep(80, 160, a)) + .02 * float(smoothstep(40, 0, a))
    m = Mantle(hem, .046, .050, 14, .020)
    A = np.linspace(11, 349, 104)
    w = mantle_weights(fig)
    main = kit.sheet(fig, lambda b: m(b, A), w, .0035, lining=5, rims="top bottom sides", paint=plain("wool", 0), low=np.stack([m.valley(x, 1) * np.linspace(0, 1, 15) for x in A]) * .0035, density=.55)
    edge = _mantle_band(fig, m, A, w, .895, .985, .0026, "cloth_accent", ribbon("wool", .004))
    fronts = [kit.sheet(fig, lambda b, q=q: m(b, q, .0026), w, .0025, lining=None, mat="cloth_accent", paint=ribbon("wool", .004)) for q in (np.linspace(11, 16, 3), np.linspace(344, 349, 3))]
    collar = stand(fig, [(.30, .0290), (.285, .0275), (.12, .0220), (.0, .0260), (-.05, .032)], 16, "cloth_second", plain("wool", .007), columns=44)
    s = Surface(main)
    q, n = s.cast([(.034, 1.335, .2), (-.034, 1.335, .2)])
    clasps = [s.fasten(kit.button(a, b, r=.0135, h=.006, sides=18), a) for a, b in zip(q, n)]
    chain = kit.small(bgeo.tube(bgeo.catmull([q[0] + n[0] * .005, (0, q[0][1] - .012, q[0][2] + .012), q[1] + n[1] * .005], 12), .0026, 6), "metal_trim", fabric.metal, angle=60)
    return Piece("over:cape", [main, edge, *fronts, collar, *clasps, s.fasten(chain)], [], [])


def _mantle_band(fig, m, A, w, s0, s1, lift, mat, paint):
    n = Mantle(m.hem, m.off, m.flare, m.folds, m.depth, m.start, (1, 2), m.phase)
    return kit.sheet(fig, lambda b: n(b, A, lift, s0, s1), w, .002, lining=None, rims="top bottom sides", mat=mat, paint=paint)


def shawl(fig):
    """Three-cornered shawl with a woven border and fringes."""
    def hem(a):
        back = 1.225 - .235 * np.clip((a - 95) / 85, 0, 1) ** 1.05
        front = 1.225 - .165 * np.clip((62 - a) / 48, 0, 1) ** 1.2
        return float(min(back, front))
    m = Mantle(hem, .050, .030, 13, .014, .022)
    A = np.linspace(13, 347, 100)
    loose_ = lambda p, az: smoothstep(60, 40, az) * smoothstep(1.27, 1.20, p[:, 1])
    w = mantle_weights(fig, loose_)
    main = kit.sheet(fig, lambda b: m(b, A), w, .0035, lining=4, rims="top bottom sides", paint=plain("knit", 0), low=np.stack([m.valley(x, 1) * np.linspace(0, 1, 15) for x in A]) * .003, density=.55)
    bands = [_mantle_band(fig, m, A, w, a, b, .0024, c, plain("knit", 0)) for a, b, c in ((.80, .835, "cloth_accent"), (.865, .955, "cloth_second"))]
    s = Surface(main)
    line = main.grid[:, -1]
    v, t = [], []
    q = bgeo.resample(line, 96)
    side = unit(np.gradient(q, axis=0))
    for i, (p, d) in enumerate(zip(q, side)):
        o = unit(np.cross(d, [0, 1.0, 0]))
        tip = p + [0, -.040 - .006 * np.sin(i * 2.7), 0] + d * .004 * np.sin(i * 1.9)
        k = 6 * i
        for c in (p + [0, .004, 0], p + [0, -.012, 0]):
            r = .0034 if c is not p and c[1] > p[1] else .0044
            v += [c - d * r, c + d * r, c + o * r]
        v.append(tip)
    v = np.array(v)
    for i in range(len(q)):
        k = 7 * i
        t += [[k, k + 3, k + 1], [k + 1, k + 3, k + 4], [k + 1, k + 4, k + 2], [k + 2, k + 4, k + 5], [k + 2, k + 5, k], [k, k + 5, k + 3],
              [k + 3, k + 6, k + 4], [k + 4, k + 6, k + 5], [k + 5, k + 6, k + 3]]
    t = np.array(t)
    c = np.cross(v[t[0, 1]] - v[t[0, 0]], v[t[0, 2]] - v[t[0, 0]])
    if c @ (v[t[0]].mean(0) - v[:7].mean(0)) < 0:
        t = t[:, ::-1]
    fringe = s.fasten(kit.small(bgeo.Part(v, t), "cloth_second", plain("knit", 0), .6, 60, .5))
    fringe.w = w(fringe.v)
    return Piece("over:shawl", [main, *bands, fringe], [], ["f"])


def apron(fig):
    """Apron with a bib, straps crossed behind, a wide pocket and a bow."""
    bib = lambda z: np.where(z.z > .0, cut(1.222 - z.y, .083 + .10 * np.maximum(1.10 - z.y, 0) - z.side), -1)
    keep = lambda z: cut(bib(z), z.y - 1.032, .4 - z.arm)
    off = lambda z: .033 + .009 * smoothstep(1.18, 1.26, z.y)
    top = lambda z: cut(z.y - 1.202, bib(z) + .001, z.z)
    parts = cloth(fig, keep, off, 12, .7, lambda z: kit.crease(z, (.09, 1.14), (.02, 1.10), .012, .003), triangles=1500,
                  trims=[Trim(top, "cloth_accent", .0020, ribbon("cotton"))], thick=.003, turn=.025, clear=kit.clear_over, paint=plain("canvas", .009))
    braces = _braces(fig, lambda z: off(z) - .017 * smoothstep(1.21, 1.31, z.y))
    fall = Fall(1.050, .500, folds=12, depth=.016, gather=.002, clear=kit.clear_over)
    low = skirt(fig, fall, 64, 12, span=(-78, 78), paint=plain("canvas", .012), lining=3, density=.45)
    pocket = skirt(fig, fall, 26, 5, span=(-32, 32), s0=.24, s1=.50, lift=.0045, paint=plain("canvas", .008), lining=None, rims="top bottom sides")
    rim = skirt(fig, fall, 26, 2, span=(-32, 32), s0=.23, s1=.262, lift=.0068, mat="cloth_accent", paint=plain("cotton", 0), lining=None, rims="top bottom sides")
    line = skirt(fig, fall, 64, 2, span=(-78, 78), s0=.90, s1=.93, lift=.0018, mat="cloth_accent", paint=plain("cotton", 0), lining=None)
    band = girdle(fig, [*parts, *_reach(fig)], 1.040, [(.017, .001), (.013, .0040), (-.013, .0040), (-.017, .001)], paint=plain("canvas", 0))
    b = Surface(band)
    knot = bow(fig, b, (0, 1.040, -.2), .052, .026, "cloth_main", plain("canvas", 0)) + tails(fig, b, (0, 1.032, -.2), [(.035, .240), (-.040, .215)], .026, "cloth_main", plain("canvas", 0))
    dots = kit.buttons(Surface(*parts), [(.072, 1.212, 0), (-.072, 1.212, 0)], r=.0070)
    return Piece("over:apron", parts + [*braces, low, pocket, rim, line, band] + knot + dots, [], ["work"], ["top:sailor"])


def _braces(fig, off):
    """Straps from the bib over the shoulders that cross behind, laid on a cloth nobody sees."""
    s = Surface(*cloth(fig, lambda z: cut(z.y - 1.03, .5 - z.arm, z.neck - .010), off, 8, .2, triangles=2600, thick=0, clear=kit.clear_over))
    out = []
    for x, up in ((1, 0), (-1, .0032)):
        p = bgeo.resample(bgeo.catmull([(.074, 1.200, .16), (.080, 1.300, .13), (.084, 1.390, .02), (.076, 1.330, -.12), (.022, 1.170, -.12), (-.040, 1.045, -.13)], 60) * [x, 1, 1], 44)
        for _ in range(4):
            p, n = s.near(p)
            p[1:-1] = (p[:-2] + 2 * p[1:-1] + p[2:]) / 4
        for _ in range(4):
            n[1:-1] = unit(n[:-2] + 2 * n[1:-1] + n[2:])
        out.append(s.fasten(kit.strap(p, n, .023, .0030, "cloth_main", plain("canvas", .004, False), raise_=.0015 + up * smoothstep(1.24, 1.18, p[:, 1])[:, None] * (p[:, 2] < 0)[:, None])))
    return out


def _reach(fig):
    """An invisible waist that keeps the band of the apron outside of any top."""
    return [skirt(fig, Fall(1.075, .98, .026, 0, 1, 0, 0), 72, 3, lining=None, rims="")]


PIECES = (linen, tunic, blouse, wrap, sleeveless, scholar, sailor, work, long_dress, midi, robe, pinafore, vest, coat, cape, shawl, apron)


def build(fig, only=PIECES):
    out = []
    for make in only:
        out.append(make(fig))
        print(f"  {out[-1].name}: {sum(len(p.tri) for p in out[-1].parts)} triangles", flush=True)
    return out
