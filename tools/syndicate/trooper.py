"""Trooper of the Iron Syndicate (1.82 m): sealed helmet with a red visor, plates over a padded long
coat and an aether canister on the back."""

import numpy as np

import garments
from figure import Figure, half_bell
from kits import bgeo, geo
from model import Model

rad, smoothstep, curve, lerp, unit = np.radians, bgeo.smoothstep, bgeo.curve, bgeo.lerp, bgeo.unit

JOINTS = {
    "root": (0, 0, 0), "pelvis": (0, .960, -.035), "spine_01": (0, 1.075, -.015), "spine_02": (0, 1.185, -.004),
    "spine_03": (0, 1.305, -.010), "neck_01": (0, 1.478, -.020), "Head": (0, 1.555, .000),
    "clavicle_l": (.021, 1.448, .040), "upperarm_l": (.190, 1.425, -.045), "lowerarm_l": (.460, 1.425, -.050),
    "hand_l": (.722, 1.425, -.045), "thigh_l": (.098, .975, .000), "calf_l": (.098, .540, .002),
    "foot_l": (.098, .120, -.035), "ball_l": (.098, .022, .100), "ball_leaf_l": (.098, .022, .180),
}
TARGETS = [
    ("macrodetails/caucasian-male-young", 1.0),
    ("macrodetails/universal-male-young-maxmuscle-averageweight", 0.6),
    ("macrodetails/universal-male-young-averagemuscle-averageweight", 0.4),
    ("macrodetails/proportions/male-young-averagemuscle-averageweight-idealproportions", 0.7),
]
WAIST, HEM = .985, .425


def build(library, makehuman):
    fig = Figure(library, makehuman, JOINTS, TARGETS, 1.02)
    look = {"dust": 0.55, "folds": [(fig.p("lowerarm_l"), .13), (fig.p("hand_l"), .10), ((0, 1.06, .1), .16), ((0, 1.06, -.1), .16),
                                    ((.1, .50, .0), .16)]}
    m = Model("trooper", fig, look=look)
    skin = _coat(m, fig)
    _legs(m, fig)
    _torso(m, fig, skin)
    _arms(m, fig)
    _helmet(m)
    _canister(m, skin)
    _belt(m, fig)
    return m


# --- coat ----------------------------------------------------------------------------------------

BELL = half_bell([(1.03, .023, .170, .135, .134, 2.3), (.985, .010, .176, .135, .136, 2.3), (.90, -.006, .204, .160, .168, 2.3),
                  (.78, -.014, .234, .184, .200, 2.3), (.62, -.022, .258, .204, .228, 2.25), (.42, -.032, .282, .220, .256, 2.2)])


def _coat(m, fig):
    v = fig.relaxed(.021, 7)
    neck = fig.weight_of("neck_01", "Head")
    a, b = fig.p("lowerarm_l"), fig.p("hand_l")
    along = (v - a) @ (b - a) / ((b - a) @ (b - a)) * (fig.weight_of("lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky") > .3)
    legs = fig.weight_of("thigh", "calf", "foot", "ball")
    field = np.minimum.reduce([v[:, 1] - (WAIST - .03), .30 * (.80 - neck), .25 * (.92 - along), np.where(legs > .8, -1.0, 1.0)])
    q, t, w = garments.half(fig, v, field)
    part, w = garments.sew(fig, q, t, w, "padding:quilt", True)
    m.add(part, soft=w, mirror=True)

    bell = lambda u, down, off=0.0: BELL(u, down, off)
    fig.add_coat_chains(bell, (14, 62, 112, 162), WAIST - .01, HEM)
    front = lambda s: 5 + 17 * smoothstep(.05, 1.0, s)
    part, w = garments.tails(fig, bell, front, lambda s: np.full(np.shape(s), 180.0), WAIST + .012, HEM, "padding:quilt", "felt", rows=11, cols=22,
                             folds=.014, quilt=True, edge="leather")
    m.add(part, soft=w, mirror=True)
    torso = fig.weight_of("pelvis", "spine", "neck") + .6 * fig.weight_of("clavicle")
    return fig.surface(v, (torso > .45) & (np.abs(v[:, 0]) < .205), [(0, .92, -.01), (0, 1.10, .0), (0, 1.30, -.012), (0, 1.47, -.022)])


def _legs(m, fig):
    part, w = garments.trousers(fig, WAIST - .03, .36, .012)
    m.add(part, soft=w, mirror=True)
    part, w = garments.boot(fig)
    m.add(part, soft=w, mirror=True)
    frame, _ = fig.limb("calf_l", "foot_l")
    shaft = geo.Form([(.05, 0, -.004, .066, .070, .076, 2.1), (.13, 0, -.012, .066, .068, .078, 2.1), (.26, 0, -.012, .054, .060, .064, 2.1),
                      (.36, 0, -.004, .048, .056, .058, 2.1), (.41, 0, .000, .050, .062, .060, 2.2)])
    leg = geo.wrap(shaft, [(.105, -.004), (.100, .006), (.112, .008), (.122, .002), (.20, .0), (.28, .0), (.35, .001), (.405, .0)], 18, "hide", smooth=70)
    m.add(leg, "calf_l", frame, True)
    for v, off in ((.225, .004), (.315, .004)):
        m.add(geo.wrap(shaft, [(v, .0), (v + .001, off), (v + .021, off), (v + .022, .0)], 18, "leather"), "calf_l", frame, True)
    # Greave and knee cop.
    shin = geo.plate(lambda u, v: shaft(u, v, .009 + .008 * np.exp(-(u / .5) ** 2)), rad(-62), rad(62), lambda s: .075 + .016 * np.abs(2 * s - 1), lambda s: .365 + .030 * (1 - np.abs(2 * s - 1)),
                     nu=8, nv=6, thick=.006, rim=.008, bevel=.0025, lift=.002, groove=.002, rim_region="copper", panel="steel", back="black", sides="tb", wall="steel")
    m.add(shin, "calf_l", frame, True)
    dome = geo.Form([(-.075, 0, .0, .062, .062, .07, 2.2), (-.03, 0, .004, .072, .078, .07, 2.3), (.02, 0, .004, .072, .078, .07, 2.3), (.07, 0, .0, .064, .066, .07, 2.2)])
    cop = geo.plate(lambda u, v: dome(u, v, .014 + .016 * np.exp(-(u / .45) ** 2) * np.exp(-((v + .004) / .05) ** 2)), rad(-72), rad(72),
                    lambda s: -.060 + .022 * np.abs(2 * s - 1) ** 1.5, lambda s: .056 - .018 * np.abs(2 * s - 1) ** 1.5, nu=8, nv=6, thick=.006, rim=.007, bevel=.0025,
                    lift=.002, groove=.002, rim_region="steel", panel="steel", back="black", sides="lrtb", wall="steel")
    m.add(cop, None, frame, True, soft=lambda p: {"thigh_l": np.full(len(p), .45), "calf_l": np.full(len(p), .55)})
    for s in (-1, 1):
        bolt = geo.rivet(.009, "copper").transform(geo.turn([1, 0, 0], 90)).transform(geo.turn([0, 1, 0], s * 62))
        bolt.v += dome(rad(s * 62), .0, .020)
        m.add(bolt, None, frame, True, soft=lambda p: {"thigh_l": np.full(len(p), .45), "calf_l": np.full(len(p), .55)})


# --- plates of the torso -------------------------------------------------------------------------

PLATE = dict(rim_region="copper", panel="steel", back="black", wall="steel", bevel=.0030, rim=.0085, lift=.0025, groove=.0025, thick=.008)


def _torso(m, fig, skin):
    chest = lambda p: _soft(fig, p, ["spine_02", "spine_03"])
    keel = lambda u, v: .016 + .020 * np.exp(-(u / .34) ** 2) * smoothstep(-1.12, -1.22, v) * smoothstep(-1.46, -1.36, v)
    S = lambda u, v: skin(u, v, keel(u, v))
    m.add(geo.plate(S, rad(-66), rad(66), lambda s: -1.430 + .032 * np.cos(np.pi * (2 * s - 1)) , lambda s: -1.205 + .030 * (1 - np.abs(2 * s - 1)),
                    nu=16, nv=9, sides="lrtb", **PLATE), soft=chest)
    # Two lames over the stomach, sliding under the breastplate.
    for k, (y0, y1) in enumerate(((1.232, 1.140), (1.160, 1.068))):
        off = .011 - .003 * k
        S2 = lambda u, v, off=off: skin(u, v, off + .010 * np.exp(-(u / .30) ** 2))
        m.add(geo.plate(S2, rad(-54), rad(54), lambda s, y0=y0: np.full(np.shape(s), -y0), lambda s, y1=y1: -y1 + .018 * (1 - np.abs(2 * s - 1)), nu=12, nv=3,
                        sides="b", **{**PLATE, "rim_region": "steel", "rim": .006, "thick": .006}), soft=lambda p: _soft(fig, p, ["spine_01", "spine_02", "spine_03"], rigid=True))
    # Back plate, the seat of the canister.
    B = lambda u, v: skin(u + np.pi, v, .014)
    m.add(geo.plate(B, rad(-60), rad(60), -1.425, lambda s: -1.150 + .030 * (1 - np.abs(2 * s - 1)), nu=10, nv=6, sides="tb", **{**PLATE, "rim_region": "steel"}), soft=chest)
    for s in (-1, 1):
        for y in (1.385, 1.235):
            _bolt(m, S, rad(s * 55), -y, .0075, .004, "spine_03")
    # Padded collar with a steel gorget in front.
    neck = geo.Form([(-1.60, 0, -.010, .083, .096, .090, 2.2), (-1.55, 0, -.012, .086, .096, .092, 2.2), (-1.49, 0, -.018, .102, .096, .100, 2.2), (-1.445, 0, -.022, .128, .098, .112, 2.2)])
    collar = geo.wrap(neck, [(-1.535, -.016), (-1.552, -.006), (-1.556, .004), (-1.548, .012), (-1.528, .015), (-1.508, .013), (-1.498, .009), (-1.480, .015), (-1.455, .013), (-1.440, .0)], 22, "padding", smooth=70)
    m.add(collar, soft=lambda p: _collar(p))
    gorget = geo.plate(lambda u, v: neck(u, v, .022 + .010 * np.exp(-(u / .4) ** 2)), rad(-74), rad(74), lambda s: -1.532 + .012 * np.abs(2 * s - 1), lambda s: -1.436 + .030 * (1 - np.abs(2 * s - 1)),
                       nu=10, nv=4, sides="tb", **{**PLATE, "thick": .006})
    m.add(gorget, "spine_03")
    _bandolier(m, fig, skin)


def _soft(fig, p, bones, rigid=False):
    w = fig.nearest_weights(p, bones)
    return {b: np.full(len(p), x.mean()) for b, x in w.items()} if rigid else w


def _collar(p):
    k = smoothstep(1.47, 1.56, p[:, 1]) * .6
    return {"spine_03": 1 - k, "neck_01": k}


def _bolt(m, surface, u, v, radius, lift, bone, region="copper", mirror=False):
    p = surface(u, v)
    e = .01
    n = unit(np.cross(surface(u, v + e) - surface(u, v - e), surface(u + e, v) - surface(u - e, v)))
    r = geo.rivet(radius, region)
    r.transform(_look(p + n * lift, n))
    m.add(r, bone, mirror=mirror)


def _look(origin, normal, up=(0, 1, 0)):
    """Frame whose +Y axis, the head of turned pieces, points along `normal`."""
    n = unit(np.asarray(normal, float))
    x = unit(np.cross(n, np.asarray(up, float)))
    f = np.eye(4)
    f[:3, 0], f[:3, 1], f[:3, 2], f[:3, 3] = x, n, np.cross(x, n), origin
    return f


def _bandolier(m, fig, skin):
    """From the left shoulder to the right hip, with a row of copper aether cells."""
    k = np.linspace(0, 1, 30)
    y = np.interp(k, [0, .12, .45, .60, 1.0], [1.36, 1.435, 1.10, 1.07, 1.36])
    a = np.interp(k, [0, .12, .45, .60, 1.0], [150, 62, -62, -118, -210])
    lift = np.interp(k, [0, .10, .16, .40, .48, .6, 1], [.030, .034, .042, .034, .024, .022, .030])
    key = bgeo.catmull(np.column_stack([a, y * 200, lift * 1000])[::3], 40)
    a, y, lift = key[:, 0], key[:, 1] / 200, key[:, 2] / 1000
    p = skin(rad(a), -y, lift)
    for _ in range(4):
        p[1:-1] = .25 * p[:-2] + .5 * p[1:-1] + .25 * p[2:]
    n = unit(p - skin(rad(a), -y, lift - .02))
    strap = geo.sweep(geo.rect(.040, .007, .002), p, n, "leather", smooth=50)
    m.add(strap, soft=lambda q: _soft(fig, q, ["spine_01", "spine_02", "spine_03"]))
    d = unit(np.gradient(p, axis=0))
    front = [i for i in range(40) if -48 < a[i] < 46]
    for i in np.linspace(front[0], front[-1], 7).round().astype(int):
        side = np.cross(n[i], d[i])
        cell = geo.lathe([(-.034, .0085, "copper"), (-.030, .0105, "copper"), (-.016, .0105, "steel"), (.016, .0105, "copper"), (.026, .0105, "copper"), (.034, .006, "copper")], 8, "steel")
        f = np.eye(4)
        f[:3, 0], f[:3, 1], f[:3, 2], f[:3, 3] = d[i], side, unit(np.cross(d[i], side)), p[i] + n[i] * .010
        cell.transform(f)
        m.add(cell, soft=lambda q: _soft(fig, q, ["spine_01", "spine_02", "spine_03"], rigid=True))


# --- arms ----------------------------------------------------------------------------------------

def _arms(m, fig):
    part, w = garments.gloves(fig, .10)
    m.add(part, soft=w, mirror=True)
    frame, length = fig.limb("upperarm_l", "lowerarm_l")
    form = geo.Form([(-.100, -.012, -.002, .030, .036, .036, 2.0), (-.084, -.008, -.002, .072, .078, .080, 2.4), (-.045, .000, 0, .100, .102, .104, 2.7), (.01, .004, 0, .108, .110, .110, 2.8),
                     (.08, .002, 0, .102, .102, .102, 2.7), (.16, .0, 0, .092, .090, .092, 2.6), (.22, .0, 0, .082, .082, .084, 2.5)])
    both = lambda a: (lambda p: {"clavicle_l": np.full(len(p), 1 - a), "upperarm_l": np.full(len(p), a)})
    crest = lambda u: .012 * np.exp(-((u - np.pi / 2) / .30) ** 2)
    cap = geo.plate(lambda u, v: form(u, v, .004 + crest(u)), rad(-14), rad(194), lambda s: -.088 + .055 * np.abs(2 * s - 1) ** 2, lambda s: .040 + .030 * (1 - np.abs(2 * s - 1)), nu=14, nv=7, sides="lrtb", **PLATE)
    m.add(cap, None, frame, True, soft=both(.50))
    for k, (v0, v1) in enumerate(((.030, .108), (.088, .160))):
        lame = geo.plate(lambda u, v, k=k: form(u, v, -.003 - .004 * k + .7 * crest(u)), rad(0 + 6 * k), rad(180 - 6 * k), v0, lambda s, v1=v1: v1 + .022 * (1 - np.abs(2 * s - 1)), nu=12, nv=3, sides="b",
                         **{**PLATE, "rim_region": "steel" if k == 0 else "copper", "rim": .006, "thick": .006})
        m.add(lame, None, frame, True, soft=both(.68 + .17 * k))
    for u in (22, 158):
        r = geo.rivet(.0085, "copper").transform(_look(form(rad(u), -.005, .012), [np.sin(rad(u)), 0, np.cos(rad(u))]))
        m.add(r, None, frame, True, soft=both(.50))

    frame, length = fig.limb("lowerarm_l", "hand_l")
    L = length
    sleeve = geo.Form([(-.03, 0, 0, .062, .064, .064, 2.1), (.06, .002, 0, .064, .066, .062, 2.2), (.16, .002, .0, .056, .056, .054, 2.2), (L * .90, .002, 0, .046, .050, .048, 2.2), (L + .02, .002, 0, .044, .052, .048, 2.2)])
    guard = geo.plate(lambda u, v: sleeve(u, v, .012 + .008 * np.exp(-((u - np.pi / 2) / .4) ** 2)), rad(6), rad(174), lambda s: .052 - .030 * (1 - np.abs(2 * s - 1)), lambda s: L * .93 + .012 * (1 - np.abs(2 * s - 1)), nu=10, nv=6, sides="tb", **{**PLATE, "thick": .006})
    m.add(guard, "lowerarm_l", frame, True)
    for v in (.095, .185):
        m.add(geo.wrap(sleeve, [(v, .004), (v + .001, .010), (v + .017, .010), (v + .018, .004)], 16, "leather"), "lowerarm_l", frame, True)
    m.add(geo.wrap(sleeve, [(L * .86, .0), (L * .85, .008), (L * .90, .010), (L * .985, .013), (L * .99, .007), (L * .94, .001)], 18, "hide", smooth=60), "lowerarm_l", frame, True)
    elbow = geo.lathe([(-.020, .012, "copper"), (-.016, .018, "copper"), (-.012, .020, "steel"), (-.006, .040, "steel"), (.004, .044, "steel"), (.010, .042)], 12, "steel")
    elbow.transform(_look([.060, -.002, -.012], [1, .05, -.25]))
    m.add(elbow, None, frame, True, soft=lambda p: {"upperarm_l": np.full(len(p), .45), "lowerarm_l": np.full(len(p), .55)})
    hand = fig.posed["hand_l"]
    palm, y = hand[:3, 0], unit(fig.p("middle_01_l") - fig.p("hand_l"))
    f = np.eye(4)
    f[:3, 0] = np.cross(-y, -palm)
    f[:3, 1], f[:3, 2], f[:3, 3] = -y, -palm, fig.p("hand_l")
    if np.linalg.det(f[:3, :3]) < 0:
        f[:3, 0] *= -1
    back = geo.prism([(-.030, -.020), (.030, -.020), (.036, -.070), (.026, -.088), (-.026, -.088), (-.036, -.070)], .012, .022, .003, "steel")
    m.add(back, "hand_l", f, True)


# --- helmet --------------------------------------------------------------------------------------

HELM = geo.Form([(-1.842, 0, .000, .026, .030, .034, 2.0), (-1.832, 0, .000, .062, .070, .076, 2.2), (-1.806, 0, .000, .088, .100, .110, 2.4),
                 (-1.765, 0, .000, .105, .120, .130, 2.6), (-1.715, 0, .000, .113, .128, .136, 2.8), (-1.660, 0, .000, .114, .128, .132, 3.0),
                 (-1.605, 0, .000, .109, .126, .120, 3.0), (-1.555, 0, .002, .096, .124, .102, 2.8), (-1.515, 0, .004, .082, .114, .090, 2.6)])


def _helmet(m):
    head = lambda part, mirror=False: m.add(part, "Head", mirror=mirror)
    # Skull: one shell from the crown to the nape, open at the face.
    prow = lambda u, v: .016 * np.exp(-(u / .30) ** 2) * smoothstep(-1.70, -1.60, v)
    skull = geo.wrap(HELM, [(-1.842, .0), (-1.832, .0), (-1.806, .0), (-1.765, .0), (-1.720, .0), (-1.655, .0), (-1.605, .0), (-1.555, -.002), (-1.520, -.004)], 28, "steel", top="steel", bottom="black", smooth=55)
    front = lambda p: (np.abs(np.arctan2(p[..., 0], p[..., 2])) < rad(88)) & (p[..., 1] < 1.735)
    for k, f in enumerate(skull.faces):
        if front(skull.v[list(f)]).all():
            skull.region[k] = "black"
    inside = front(skull.v)
    skull.v[inside] -= unit(skull.v[inside] * [1, 0, 1]) * .012
    head(skull)
    # Visor: a red slit that dips at the bridge.
    slit = lambda c: (lambda s: c + .010 * np.exp(-((2 * s - 1) / .22) ** 2))
    visor = geo.plate(lambda u, v: HELM(u, v, -.003 + prow(u, v)), rad(-74), rad(74), slit(-1.7025), slit(-1.6735), nu=18, nv=1, sides="", rim_region="glow", panel="glow", back="black", bevel=.001, thick=.004, wall="glow")
    head(visor)
    # Brow: heavy lip above the slit.
    brow = geo.plate(lambda u, v: HELM(u, v, .010 + .012 * smoothstep(-1.75, -1.712, v) + .008 * np.exp(-(u / .25) ** 2)), rad(-92), rad(92), lambda s: -1.752 - .030 * (1 - np.abs(2 * s - 1)) ** 2, slit(-1.7045),
                     nu=18, nv=4, sides="tb", **{**PLATE, "thick": .012, "rim": .006})
    head(brow)
    # Face guard with vertical breathing slots.
    face = lambda u, v: HELM(u, v, .009 + prow(u, v) + .006 * smoothstep(-1.60, -1.54, v))
    head(geo.plate(face, lambda t: rad(-84 + 14 * t), lambda t: rad(84 - 14 * t), slit(-1.6720), lambda s: -1.535 + .022 * (1 - np.abs(2 * s - 1)), nu=18, nv=7, sides="tb", **{**PLATE, "thick": .012, "rim": .006}))
    for u in (-13, -4.4, 4.4, 13):
        a = np.linspace(-1.640, -1.580, 5) + .004 * abs(u) / 13
        p = np.stack([face(rad(u), v) for v in a])
        n = unit(p * [1, 0, 1])
        head(geo.sweep(geo.rect(.0055, .004, .001), p + n * .0022, n, "black", density=.6))
    # Filter canisters at the jaw.
    for part in ([(-.030, .020, "copper"), (-.027, .026, "copper"), (-.020, .028, "steel"), (.014, .030, "steel"), (.020, .026)],):
        can = geo.lathe(part, 14, "steel", bottom=False)
        can.transform(_look(face(rad(47), -1.585) + np.array([.012, -.004, .012]), [.72, -.22, .72]))
        head(can, True)
        core = geo.lathe([(-.0315, .010, "glow"), (-.029, .019, "black"), (-.026, .0205, "black")], 12, "black", bottom=False)
        core.transform(_look(face(rad(47), -1.585) + np.array([.012, -.004, .012]), [.72, -.22, .72]))
        head(core, True)
    # Ear discs with a copper bolt.
    ear = geo.lathe([(-.026, .010, "copper"), (-.022, .015, "copper"), (-.018, .017, "steel"), (-.015, .032, "steel"), (-.004, .038, "steel"), (.006, .036)], 14, "steel", bottom=False)
    ear.transform(_look([.113, 1.672, -.014], [1, .02, -.05]))
    head(ear, True)
    # Crest: a low steel comb from the brow to the nape.
    t = np.linspace(rad(28), rad(152), 15)
    p = np.stack([0 * t, 1.700 + .145 * np.sin(t), .138 * np.cos(t)], -1)
    out = unit(np.stack([0 * t, np.sin(t), np.cos(t)], -1))
    prof = [(-.0085, -.010), (.0085, -.010), (.0085, .008), (.0045, .016), (-.0045, .016), (-.0085, .008)]
    comb = geo.sweep(prof, p + out * .004, out, "steel", scale=.5 + .9 * np.clip(np.sin((t - t[0]) / (t[-1] - t[0]) * np.pi), 0, 1) ** .6)
    head(comb)
    # Neck guard: two lames that flare over the collar.
    for k, (y0, y1, o) in enumerate(((1.600, 1.545, .006), (1.562, 1.500, .013))):
        G = lambda u, v, o=o, y0=y0: HELM(u + np.pi, v, o + .16 * np.clip(v + y0 - .005, 0, None))
        head(geo.plate(G, rad(-84), rad(84), -y0, lambda s, y1=y1: -y1 + .012 * (1 - np.abs(2 * s - 1)), nu=12, nv=2, sides="b", **{**PLATE, "rim_region": "copper" if k else "steel", "thick": .005, "rim": .005}))


# --- back and belt -------------------------------------------------------------------------------

def _canister(m, skin):
    """Red aether under pressure: glass between two steel caps, inside a cage."""
    c = skin(np.pi, -1.30, .014) + [0, 0, -.074]
    add = lambda part: m.add(part, "spine_03")
    at = lambda part, x=0, y=0, z=0: part.move(c[0] + x, c[1] + y, c[2] + z)
    add(at(geo.lathe([(-.205, .018, "copper"), (-.196, .026, "copper"), (-.186, .026, "steel"), (-.176, .056, "steel"), (-.158, .068, "copper"), (-.146, .068, "steel"), (-.104, .068, "black"), (-.100, .054)], 18, "steel", bottom=False)))
    add(at(geo.lathe([(-.104, .054, "glow"), (-.05, .056, "glow"), (.05, .056, "glow"), (.090, .054)], 16, "glow", top=False, bottom=False, smooth=80)))
    add(at(geo.lathe([(.086, .054, "black"), (.090, .068, "steel"), (.132, .068, "copper"), (.144, .068, "steel"), (.160, .056, "steel"), (.172, .030)], 18, "steel", top=False)))
    for k in range(6):
        a = rad(30 + 60 * k)
        bar = geo.box(.013, .206, .010, .002, "steel")
        bar.transform(geo.turn([0, 1, 0], np.degrees(a))).move(c[0] + .066 * np.sin(a), c[1] + .110, c[2] + .066 * np.cos(a))
        add(bar)
    for y in (.045, -.045):
        add(at(geo.lathe([(-.007, .062, "copper"), (-.006, .072, "copper"), (.006, .072, "copper"), (.007, .062)], 18, "copper", top=False, bottom=False), y=y))
    # Yoke that bolts the cage to the back plate.
    for y in (.118, -.110):
        add(geo.box(.150, .030, .050, .006, "steel").move(c[0], c[1] + y + .015, c[2] + .052))
        for s in (-1, 1):
            add(geo.rivet(.007, "copper").transform(geo.turn([1, 0, 0], -90)).move(c[0] + s * .062, c[1] + y, c[2] + .026))
    # Hose over the right shoulder to the regulator on the chest.
    valve = skin(rad(-34), -1.345, .050)
    path = bgeo.catmull([c + [0, .196, 0], c + [-.030, .236, .010], c + [-.082, .232, .060], [-.118, 1.515, -.040], [-.118, 1.488, .050], [-.106, 1.425, .128], valve + [-.004, .020, .006], valve], 26)
    rib = 1 + .10 * np.tile([1, -1], 13)
    add(geo.sweep(geo.polygon(8, .0125), path, (0, 0, 1), "hide", smooth=30, scale=rib))
    reg = geo.lathe([(-.022, .010, "glow"), (-.020, .016, "copper"), (-.014, .024, "copper"), (-.006, .026, "steel"), (.020, .028)], 12, "steel", bottom=False)
    n = unit(valve - skin(rad(-34), -1.345, .0))
    add(reg.transform(_look(valve, n)))


def _belt(m, fig):
    m.add(geo.wrap(BELL, [(-WAIST - .032, .002), (-WAIST - .030, .012), (-WAIST + .024, .014), (-WAIST + .026, .003)], 26, "leather", smooth=60), "pelvis")
    at = lambda u, y, off: BELL(rad(u), -y, off)
    buckle = geo.prism([(-.030, -.026), (.030, -.026), (.038, 0), (.030, .026), (-.030, .026), (-.038, 0)], -.004, .010, .003, "steel")
    m.add(buckle.move(*at(0, WAIST + .003, .018)), "pelvis")
    m.add(geo.prism([(-.014, -.010), (.014, -.010), (.014, .010), (-.014, .010)], .0, .016, .003, "copper").move(*at(0, WAIST + .003, .018)), "pelvis")
    for u, w in ((34, .056), (62, .050), (-36, .060)):
        p = at(u, WAIST + .010, .012)
        pouch = geo.box(w, .078, .036, .006, "leather", taper=.94)
        flap = geo.box(w * 1.06, .034, .042, .005, "hide").move(0, .004, 0)
        for part in (pouch, flap, geo.rivet(.006, "copper").transform(geo.turn([1, 0, 0], 90)).move(0, -.022, .022)):
            part.transform(geo.turn([0, 1, 0], u)).move(*(p + unit(p * [1, 0, 1]) * .016))
            m.add(part, "pelvis")
    # Tassets ride on the first links of the coat tails.
    side = lambda p: fig.coat_weights(np.full(len(p), 62.0), np.full(len(p), .26))
    T = lambda u, v: BELL(u, v, .020 + .014 * np.exp(-((u - rad(66)) / .22) ** 2))
    m.add(geo.plate(T, lambda t: rad(34 + 3 * t), lambda t: rad(100 - 5 * t), -.948, lambda s: -.775 + .030 * (1 - np.abs(2 * s - 1)), nu=9, nv=6, sides="lrtb", **PLATE), soft=side, mirror=True)
    T2 = lambda u, v: BELL(u, v, .012 + .012 * np.exp(-((u - rad(66)) / .22) ** 2))
    m.add(geo.plate(T2, rad(40), rad(94), -.795, lambda s: -.690 + .030 * (1 - np.abs(2 * s - 1)), nu=8, nv=4, sides="b", **{**PLATE, "thick": .006}),
          soft=lambda p: fig.coat_weights(np.full(len(p), 62.0), np.full(len(p), .42)), mirror=True)
