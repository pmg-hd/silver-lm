"""Soren Halberg, commander of the Iron Syndicate (1.88 m): a long anthracite coat with copper clasps
over which he wears a breastplate and one pauldron, and an aether loupe at his right eye."""

import numpy as np

import face
import garments
import hair
from figure import Figure, half_bell, swap_side
from kits import bgeo, geo
from model import Model
from trooper import _look, _soft

rad, smoothstep, lerp, unit = np.radians, bgeo.smoothstep, bgeo.lerp, bgeo.unit
MORPHS = face.MORPHS

JOINTS = {
    "root": (0, 0, 0), "pelvis": (0, 1.005, -.032), "spine_01": (0, 1.115, -.013), "spine_02": (0, 1.225, -.002),
    "spine_03": (0, 1.345, -.010), "neck_01": (0, 1.522, -.024), "Head": (0, 1.603, -.002),
    "clavicle_l": (.021, 1.492, .032), "upperarm_l": (.178, 1.468, -.042), "lowerarm_l": (.458, 1.468, -.047),
    "hand_l": (.728, 1.468, -.042), "thigh_l": (.096, 1.022, .000), "calf_l": (.096, .565, .002),
    "foot_l": (.096, .122, -.032), "ball_l": (.096, .022, .105), "ball_leaf_l": (.096, .022, .185),
}
TARGETS = [
    ("macrodetails/caucasian-male-young", 1.0),
    ("macrodetails/universal-male-young-averagemuscle-averageweight", 0.5),
    ("macrodetails/universal-male-young-averagemuscle-minweight", 0.35),
    ("macrodetails/universal-male-young-maxmuscle-minweight", 0.15),
    ("macrodetails/proportions/male-young-averagemuscle-averageweight-idealproportions", 0.8),
]
WAIST, HEM = 1.040, .330
RIM = dict(rim_region="copper", panel="black", back="black", wall="steel", bevel=.0026, rim=.0062, lift=.0022, groove=.0022, thick=.007)

BELL = half_bell([(1.09, .030, .153, .117, .115, 2.3), (1.04, .008, .159, .125, .126, 2.3), (1.00, .000, .166, .124, .130, 2.3), (.96, -.006, .178, .136, .146, 2.3),
                  (.84, -.016, .204, .160, .186, 2.25), (.68, -.024, .224, .182, .212, 2.2), (.50, -.032, .242, .200, .236, 2.15), (.33, -.040, .258, .214, .258, 2.1)])


def build(library, makehuman):
    fig = Figure(library, makehuman, JOINTS, TARGETS, 1.0)
    look = {"dust": 0.18, "folds": [(fig.p("lowerarm_l"), .13), (fig.p("hand_l"), .10), ((0, 1.12, .1), .15), ((0, 1.12, -.1), .15), ((.1, .52, .0), .16)]}
    m = Model("soren", fig, {"cloth": 1024}, look)
    skin = _coat(m, fig)
    _collar(m)
    _legs(m, fig)
    _breastplate(m, fig, skin)
    _shoulders(m, fig, skin)
    _sleeves(m, fig)
    _belt(m, fig)
    for module in (face, hair):
        parts, textures, materials = module.build(fig)
        m.raw += parts
        m.extra_textures.update(textures)
        m.extra_materials.update(materials)
    _loupe(m, fig)
    return m


# --- coat ----------------------------------------------------------------------------------------

def _coat(m, fig):
    v = fig.relaxed(.0125, 5)
    neck = fig.weight_of("neck_01", "Head")
    a, b = fig.p("lowerarm_l"), fig.p("hand_l")
    along = (v - a) @ (b - a) / ((b - a) @ (b - a)) * (fig.weight_of("lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky") > .3)
    legs = fig.weight_of("thigh", "calf", "foot", "ball")
    field = np.minimum.reduce([v[:, 1] - (WAIST - .03), .30 * (.80 - neck), .25 * (.95 - along), np.where(legs > .8, -1.0, 1.0)])
    q, t, w = garments.half(fig, v, field)
    part, w = garments.sew(fig, q, t, w, "wool")
    m.add(part, soft=w, mirror=True)

    fig.add_coat_chains(BELL, (16, 60, 108, 158), WAIST - .01, HEM)
    front = lambda s: -3 + 25 * smoothstep(.10, 1.0, s) ** 1.2
    back = lambda s: 180.0 - 3.0 * smoothstep(.45, 1.0, s)
    part, w = garments.tails(fig, BELL, front, back, WAIST + .012, HEM, "wool", "lining", rows=16, cols=33, folds=.026, count=5, vent=True, hem_band=.030)
    m.add(part, soft=w, mirror=True)
    torso = fig.weight_of("pelvis", "spine", "neck") + .6 * fig.weight_of("clavicle")
    skin = fig.surface(v, (torso > .45) & (np.abs(v[:, 0]) < .19), [(0, .97, -.01), (0, 1.15, .0), (0, 1.35, -.012), (0, 1.52, -.024)])

    # Double breasted front below the breastplate: the overlap and three pairs of copper clasps.
    y = np.linspace(1.300, 1.035, 14)
    flap = lambda y: 28 - 6 * smoothstep(1.10, 1.26, y)
    p = skin(rad(flap(y)), -y, .004)
    n = unit(p - skin(rad(flap(y)), -y, -.02))
    m.add(geo.sweep(geo.rect(.010, .005, .0015), p, n, "piping", smooth=50), soft=lambda q: _soft(fig, q, ["pelvis", "spine_01", "spine_02", "spine_03"]))
    for y in (1.205, 1.150, 1.095):
        for u in (17, -20):
            _clasp(m, fig, skin, u, y)
        k = np.linspace(17, -20, 9)
        p = skin(rad(k), -y - .004 * np.cos(np.linspace(-1, 1, 9) * np.pi / 2), .007)
        n = unit(p - skin(rad(k), -y, -.03))
        m.add(geo.sweep(geo.polygon(6, .0030), p, n, "copper", smooth=70), soft=lambda q: _soft(fig, q, ["pelvis", "spine_01", "spine_02"], rigid=True))
    return skin


def _clasp(m, fig, skin, u, y):
    p, q = skin(rad(u), -y, .006), skin(rad(u), -y, -.02)
    part = geo.lathe([(-.0065, .003, "copper"), (-.0055, .0075, "copper"), (-.0030, .0092, "copper"), (-.0015, .0125, "copper"), (.002, .0125)], 10, "copper", bottom=False)
    m.add(part.transform(_look(p, unit(p - q))), soft=lambda v: _soft(fig, v, ["pelvis", "spine_01", "spine_02"], rigid=True))


def _collar(m):
    """Tall standing collar, open at the throat and turned slightly outwards."""
    neck = geo.Form([(-1.690, 0, -.030, .112, .098, .098, 2.2), (-1.640, 0, -.030, .100, .090, .090, 2.2), (-1.590, 0, -.030, .092, .086, .084, 2.2),
                     (-1.545, 0, -.030, .096, .090, .086, 2.2), (-1.500, 0, -.030, .118, .100, .100, 2.3), (-1.470, 0, -.030, .126, .104, .104, 2.3)])
    left, right = lambda t: rad(26 - 6 * t), lambda t: rad(334 + 6 * t)
    top = lambda s: -1.655 + .040 * np.abs(2 * s - 1) ** 2.2
    collar = geo.plate(lambda u, v: neck(u, v), left, right, top, lambda s: -1.482 + .004 * np.abs(2 * s - 1) ** 3, nu=30, nv=6, thick=.007, rim=.006, bevel=.002, lift=.0015, groove=.0015,
                       rim_region="piping", panel="wool", back="lining", sides="lrt", wall="piping", back_density=.6, smooth=75)
    m.add(collar, soft=lambda p: {"spine_03": 1 - .45 * smoothstep(1.52, 1.62, p[:, 1]), "neck_01": .45 * smoothstep(1.52, 1.62, p[:, 1])})
    # Black neckcloth that closes the throat.
    inner = geo.Form([(-1.585, 0, -.014, .057, .060, .058, 2.0), (-1.540, 0, -.018, .066, .066, .064, 2.0), (-1.490, 0, -.020, .092, .082, .080, 2.1)])
    m.add(geo.wrap(inner, [(-1.572, -.006), (-1.580, .000), (-1.572, .004), (-1.552, .002), (-1.530, .004), (-1.495, .0)], 24, "hide", smooth=75),
          soft=lambda p: {"spine_03": 1 - .6 * smoothstep(1.50, 1.58, p[:, 1]), "neck_01": .6 * smoothstep(1.50, 1.58, p[:, 1])})
    for s in (-1, 1):
        u = rad(s * 30)
        p = neck(u, -1.535, .004)
        m.add(geo.prism([(-.009, -.013), (.009, -.013), (.009, .013), (-.009, .013)], 0, .005, .0015, "copper").transform(geo.turn([0, 1, 0], s * 30)).move(*p), "spine_03")


def _legs(m, fig):
    part, w = garments.trousers(fig, WAIST - .03, .42, .007)
    m.add(part, soft=w, mirror=True)
    part, w = garments.boot(fig, length=.292, width=.047, sole=.026, heel=.014)
    m.add(part, soft=w, mirror=True)
    frame, L = fig.limb("calf_l", "foot_l")
    shaft = geo.Form([(-.01, 0, .000, .062, .066, .068, 2.0), (.08, 0, -.008, .059, .062, .070, 2.0), (.16, 0, -.012, .056, .058, .068, 2.0), (.30, 0, -.008, .044, .050, .054, 2.0),
                      (.40, 0, -.002, .041, .050, .050, 2.0), (L, 0, .002, .042, .056, .054, 2.1)])
    rows = [(.022, -.004), (.018, .004), (.030, .008), (.050, .006), (.054, .001), (.12, .0), (.20, .0), (.30, .0), (.37, .001), (.385, .003), (.40, .0), (L, .0)]
    leg = geo.wrap(shaft, rows, 20, "hide", smooth=75)
    m.add(leg, "calf_l", frame, True)
    guard = geo.plate(lambda u, v: shaft(u, v, .006 + .006 * np.exp(-(u / .45) ** 2)), rad(-50), rad(50), lambda s: .030 + .018 * np.abs(2 * s - 1) ** 1.5, lambda s: .330 + .040 * (1 - np.abs(2 * s - 1)), nu=8, nv=7, sides="lrtb",
                      **{**RIM, "thick": .005})
    m.add(guard, "calf_l", frame, True)
    m.add(geo.wrap(shaft, [(.374, .001), (.375, .006), (.393, .006), (.394, .001)], 18, "leather"), "calf_l", frame, True)


# --- armour --------------------------------------------------------------------------------------

def _breastplate(m, fig, skin):
    bones = ["spine_02", "spine_03"]
    keel = lambda u, v: .011 + .016 * np.exp(-(u / .30) ** 2) * smoothstep(-1.16, -1.30, v) * smoothstep(-1.51, -1.42, v)
    S = lambda u, v: skin(u, v, keel(u, v))
    top = lambda s: -1.476 + .040 * (1 - np.abs(2 * s - 1)) ** 1.6
    bottom = lambda s: -1.262 + .052 * (1 - np.abs(2 * s - 1)) ** 1.2
    m.add(geo.plate(S, lambda t: rad(-70 + 8 * t), lambda t: rad(70 - 8 * t), top, bottom, nu=20, nv=12, sides="lrtb", **RIM), soft=lambda p: _soft(fig, p, bones))
    # Inlaid chevrons that follow the lower edge.
    for k in range(2):
        s = np.linspace(.16, .84, 21)
        u = rad(-70 + 140 * s)
        y = -(-1.300 - .034 * k + .052 * (1 - np.abs(2 * s - 1)) ** 1.2)
        p = np.stack([S(a, -b) for a, b in zip(u, y)])
        n = np.stack([unit(S(a, -b) - skin(a, -b, -.05)) for a, b in zip(u, y)])
        m.add(geo.sweep(geo.rect(.0040, .0024, .0008), p + n * .0010, n, "copper" if k == 0 else "steel", density=.6), soft=lambda q: _soft(fig, q, bones))
    B = lambda u, v: skin(u + np.pi, v, .009)
    m.add(geo.plate(B, rad(-58), rad(58), -1.470, lambda s: -1.250 + .050 * (1 - np.abs(2 * s - 1)), nu=14, nv=8, sides="lrtb", **RIM), soft=lambda p: _soft(fig, p, bones))
    # Straps over the ribs join both halves.
    for y in (1.420, 1.320):
        for s in (-1, 1):
            u = rad(np.linspace(58, 126, 9) * s)
            p = skin(u, -y, .008)
            m.add(geo.sweep(geo.rect(.024, .005, .0015), p, unit(p - skin(u, -y, -.03)), "leather", smooth=50), soft=lambda q: _soft(fig, q, bones))
    # Emblem of the Syndicate: a hexagonal nut around a red core.
    c = S(rad(24), -1.405)
    n = unit(c - skin(rad(24), -1.405, -.05))
    f = _look(c + n * .001, n)
    m.add(geo.lathe([(-.0065, .0100, "copper"), (-.0065, .0150, "copper"), (.0, .0170, "copper")], 6, "copper", top=False, bottom=False, smooth=20).transform(f), "spine_03")
    m.add(geo.lathe([(-.0050, .0030, "glow"), (-.0035, .0095, "glow"), (-.0015, .0105)], 6, "glow", bottom=False, smooth=20).transform(f), "spine_03")


def _shoulders(m, fig, skin):
    frame, _ = fig.limb("upperarm_l", "lowerarm_l")
    form = geo.Form([(-.092, -.012, -.002, .026, .032, .032, 2.0), (-.078, -.008, -.002, .066, .072, .074, 2.3), (-.045, .000, 0, .091, .094, .096, 2.5), (.01, .004, 0, .098, .100, .100, 2.6),
                     (.08, .002, 0, .092, .092, .092, 2.5), (.16, 0, 0, .080, .080, .080, 2.4), (.24, 0, 0, .070, .070, .072, 2.4)])
    both = lambda a: (lambda p: {"clavicle_l": np.full(len(p), 1 - a), "upperarm_l": np.full(len(p), a)})
    crest = lambda u: .014 * np.exp(-((u - np.pi / 2) / .24) ** 2)
    # Only the left shoulder wears steel: a cap and three lames that end in a point.
    cap = geo.plate(lambda u, v: form(u, v, .006 + crest(u)), rad(-22), rad(202), lambda s: -.082 + .050 * np.abs(2 * s - 1) ** 2, lambda s: .030 + .034 * (1 - np.abs(2 * s - 1)), nu=18, nv=8, sides="lrtb", **RIM)
    m.add(cap, None, frame, soft=both(.50))
    for k, (v0, v1) in enumerate(((.024, .092), (.074, .140), (.120, .188))):
        lame = geo.plate(lambda u, v, k=k: form(u, v, .000 - .0025 * k + .8 * crest(u)), rad(-6 + 9 * k), rad(186 - 9 * k), v0, lambda s, v1=v1: v1 + .030 * (1 - np.abs(2 * s - 1)), nu=16, nv=3, sides="b", **{**RIM, "thick": .005})
        m.add(lame, None, frame, soft=both(.64 + .16 * k))
    for u in (18, 162):
        r = geo.rivet(.0075, "copper").transform(_look(form(rad(u), -.012, .012), [np.sin(rad(u)), 0, np.cos(rad(u))]))
        m.add(r, None, frame, soft=both(.50))
    # Flange that guards the neck.
    ridge = geo.plate(lambda u, v: form(u, -.070, .012 + crest(u)) + np.stack([np.zeros_like(u) - .10 * v, .9 * v, np.zeros_like(u)], -1), rad(28), rad(152), lambda s: .040 - .026 * np.abs(2 * s - 1) ** 2, .0, nu=12, nv=3, sides="t",
                      **{**RIM, "thick": .005})
    m.add(ridge, None, frame, soft=both(.50))

    # The right one carries the shoulder board of his rank and two cords to the breastplate.
    over = fig.drape(fig.relaxed(.0125, 5), .003)
    board = geo.plate(lambda u, v: over(-.082 - v, -.034 - u), -.027, .027, .0, lambda s: .104 + .010 * (1 - np.abs(2 * s - 1)), nu=6, nv=9, sides="lrb", **{**RIM, "panel": "wool", "back": "wool", "wall": "copper", "thick": .005})
    tip = lambda p: _soft(fig, p, ["spine_03", "clavicle_r", "upperarm_r"])
    m.add(board, soft=tip)
    for k in range(3):
        o = over(-.140 - .015 * k, -.034) + [0, .002, 0]
        slope = unit(over(-.150 - .015 * k, -.034) - over(-.130 - .015 * k, -.034))
        f = np.eye(4)
        f[:3, 0], f[:3, 1], f[:3, 2], f[:3, 3] = (0, 0, 1), slope, np.cross((0, 0, 1), slope), o
        if f[1, 2] < 0:
            f[:3, 0], f[:3, 2] = -f[:3, 0], -f[:3, 2]
        m.add(geo.prism([(-.016, -.0032), (.016, -.0032), (.016, .0032), (-.016, .0032)], 0, .003, .001, "copper").transform(f), soft=tip)
    top = over(-.170, -.006)
    for k, (u, y, drop) in enumerate(((-30, 1.418, .060), (-22, 1.392, .110))):
        end = skin(rad(u), -y, .022)
        mid = lerp(top, end, .55) + [-.012, -drop, .034]
        p = bgeo.catmull([top + [0, .004 * k, -.008 * k], lerp(top, mid, .55) + [0, -.006, .018], mid, end], 34)
        for j in range(2):
            a = np.linspace(0, 12 * np.pi, 34) + np.pi * j
            q = p + np.stack([np.cos(a), np.sin(a), 0 * a], -1) * .0020
            m.add(geo.tube(q, .0027, 5, "copper", density=.4), soft=lambda v: _cord(v, top, end))
    end = skin(rad(-26), -1.405, .020)
    m.add(geo.rivet(.011, "copper").transform(_look(end, unit(end - skin(rad(-26), -1.405, -.03)))), "spine_03")


def _cord(v, top, end):
    k = smoothstep(.55, .0, np.linalg.norm(v - top, axis=1) / np.linalg.norm(end - top))
    return {"clavicle_r": .8 * k, "spine_03": 1 - .8 * k}


def _sleeves(m, fig):
    part, w = garments.gloves(fig, .10, ratio=.55)
    m.add(part, soft=w, mirror=True)
    frame, L = fig.limb("lowerarm_l", "hand_l")
    arm = geo.Form([(.10, .002, 0, .052, .056, .052, 2.1), (L * .75, .002, 0, .046, .050, .048, 2.1), (L * 1.02, .002, .002, .049, .055, .052, 2.1)])
    # Deep turned back cuffs.
    cuff = geo.wrap(arm, [(L * .925, -.008, "lining"), (L * .935, .006, "piping"), (L * .915, .010, "piping"), (L * .89, .010, "wool"), (L * .70, .009, "wool"), (L * .56, .012, "piping"), (L * .535, .012, "piping"), (L * .53, .002)], 22, "wool", smooth=55)
    m.add(cuff, "lowerarm_l", frame, True)
    for k in range(3):
        v = L * (.62 + .085 * k)
        u = rad(150)
        p = arm(u, v, .010)
        b = geo.lathe([(-.0035, .003), (-.0025, .0065), (.001, .0070)], 8, "copper", bottom=False).transform(_look(p, [np.sin(u), 0, np.cos(u)]))
        m.add(b, "lowerarm_l", frame, True)
    m.add(geo.wrap(arm, [(L * .93, -.006), (L * .96, -.002), (L * 1.03, .000), (L * 1.05, -.004)], 18, "leather", smooth=60), "lowerarm_l", frame, True)


def _belt(m, fig):
    # Pocket flaps with one button.
    P = lambda u, v: BELL(u, v, .012)
    for s in (-1, 1):
        ride = lambda v, s=s: {(b if s > 0 else swap_side(b)): w for b, w in fig.coat_weights(np.full(len(v), 72.0), np.clip((WAIST - .01 - v[:, 1]) / (WAIST - .01 - HEM), 0, 1)).items()}
        c = rad(s * 72)
        m.add(geo.plate(P, c - .30, c + .30, -.905, lambda q: -.842 + .014 * (1 - np.abs(2 * q - 1)), nu=8, nv=3, sides="lrb",
                        **{**RIM, "rim_region": "piping", "panel": "wool", "back": "wool", "wall": "piping", "thick": .005, "rim": .004}), soft=ride)
        o = P(c, -.846)
        m.add(geo.lathe([(-.0050, .003), (-.0035, .0080), (.001, .0090)], 10, "copper", bottom=False).transform(_look(o, unit(o * [1, 0, 1]))), soft=ride)
    m.add(geo.wrap(BELL, [(-WAIST - .032, .002), (-WAIST - .030, .009), (-WAIST + .018, .010), (-WAIST + .020, .002)], 30, "hide", smooth=60), "pelvis")
    at = lambda u, y, off: BELL(rad(u), -y, off)
    c = at(0, WAIST + .006, .012)
    m.add(geo.prism([(-.026, -.021), (.026, -.021), (.034, 0), (.026, .021), (-.026, .021), (-.034, 0)], -.004, .008, .0028, "copper").move(*c), "pelvis")
    m.add(geo.prism([(-.014, -.010), (.014, -.010), (.019, 0), (.014, .010), (-.014, .010), (-.019, 0)], .0, .0115, .0022, "black").move(*c), "pelvis")
    # A second belt slants to the instrument case on his right hip.
    a = np.linspace(-178, 178, 45)
    y = WAIST - .046 - .036 * (1 + np.cos(np.radians(a + 78))) * .5
    p = np.stack([at(u, h, .012) for u, h in zip(a, y)])
    n = unit(p * [1, 0, 1])
    m.add(geo.sweep(geo.rect(.022, .005, .0015), p, n, "leather", closed=True, smooth=50), "pelvis")
    o = at(-78, WAIST - .092, .030)
    turn = geo.turn([0, 1, 0], -78)
    case = geo.box(.086, .105, .034, .007, "black", taper=.95)
    lid = geo.box(.092, .030, .040, .005, "steel").move(0, .004, 0)
    core = geo.lathe([(-.004, .004, "glow"), (-.003, .009, "glow"), (.0, .010)], 10, "glow", bottom=False).transform(geo.turn([1, 0, 0], 90)).move(.024, -.052, .0165)
    ringlet = geo.lathe([(-.003, .0095, "copper"), (-.003, .013, "copper"), (.002, .014)], 12, "copper", top=False, bottom=False).transform(geo.turn([1, 0, 0], 90)).move(.024, -.052, .0165)
    bars = [geo.box(.030, .005, .004, .001, "copper").move(-.018, -.044 - .013 * k, .018) for k in range(3)]
    for part in (case, lid, core, ringlet, *bars):
        m.add(part.transform(turn).move(*(o + [0, .050, 0])), "pelvis")
    # Half belt and buttons that gather the back of the coat.
    u = rad(np.linspace(140, 220, 15))
    p = BELL(u, -(WAIST - .050), .010)
    m.add(geo.sweep(geo.rect(.034, .006, .002), p, unit(p * [1, 0, 1]), "wool", smooth=55), "pelvis")
    for a in (146, 214):
        p = at(a, WAIST - .050, .013)
        m.add(geo.lathe([(-.0050, .004), (-.0035, .0095), (.001, .0105)], 10, "copper", bottom=False).transform(_look(p, unit(p * [1, 0, 1]))), "pelvis")


def _loupe(m, fig):
    """Copper ring in front of the right eye; the red aether lens sits on its outer side."""
    P = lambda *q: face.place(q, fig)
    head = lambda part: m.add(part, "Head")
    eye = P(-.0440, 1.5475, .0860)
    n = unit(np.array([-.34, -.02, 1.0]))
    x = unit(np.cross([0, 1.0, 0], n))
    y = np.cross(n, x)
    a = np.linspace(0, 2 * np.pi, 28, endpoint=False)
    loop = eye + (np.cos(a)[:, None] * x + np.sin(a)[:, None] * y) * .0190
    head(geo.sweep(geo.rect(.0026, .0034, .0007), loop, np.broadcast_to(n, loop.shape), "copper", closed=True, smooth=40))
    c = eye - x * .0228 + y * .0060 + n * .001
    lens = _look(c, n)
    head(geo.lathe([(-.0065, .0062, "copper"), (-.0065, .0082, "copper"), (.0, .0088, "steel"), (.010, .0070, "steel")], 12, "steel", top=False).transform(lens))
    head(geo.lathe([(-.0068, .0015, "glow"), (-.0058, .0050, "glow"), (-.0040, .0064)], 12, "glow", bottom=False, smooth=80).transform(_look(c, n)))
    ear = P(-.0770, 1.5560, -.020)
    path = bgeo.catmull([c - n * .008, P(-.0790, 1.5570, .055), P(-.0800, 1.5570, .020), ear], 10)
    head(geo.sweep(geo.rect(.0040, .0022, .0006), path, unit(np.array([-1.0, 0, .15])), "copper", smooth=50))
    head(geo.lathe([(-.006, .003), (-.0045, .008), (.0, .0095)], 10, "steel", bottom=False).transform(_look(ear, [-1, 0, -.05])))
