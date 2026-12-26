"""Belt, faulds, hanging straps and the blue side cloths, traced from the concept sheet."""

import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates

from kit.geo import Part, catmull, curve, frame_plate, gem, grid_normals, grid_tris, lerp, place, resample, rhombus, smoothstep, sweep, unit
from kit.ornament import diamond_mount
from kit.plate import Plate, Surf
from .tracing import FRONT_HIPS as F, SIDE_HIPS as S, Column, Ink, coons, outline, sheet

D = np.radians


def build(ctx):
    ctx.hip = hip_column()
    ctx.clear = body_clearance(ctx)
    _belt(ctx)
    _faulds(ctx)
    _straps(ctx)
    _cloth(ctx)


def hip_column():
    """The surface the hip plates lie on: silhouettes of the faulds in both views."""
    y = [0.78, 0.80, 0.836, 0.878, 0.910, 0.955, 0.990, 1.026, 1.060]
    x = np.array([0.247, 0.243, 0.233, 0.222, 0.212, 0.196, 0.179, 0.152, 0.124])
    return Column(y, -x, x, [0.048, 0.053, 0.067, 0.083, 0.086, 0.099, 0.098, 0.092, 0.088],
                  [-0.147, -0.146, -0.144, -0.141, -0.136, -0.122, -0.105, -0.088, -0.050], p=2.3, depth=0.55)


def body_clearance(ctx, z0=-0.012):
    """Function that moves points of the left side outwards until they clear the hips and the thigh."""
    cast = ctx.bvh((ctx.bone_weight("pelvis", "spine_01", "spine_02", "thigh_l") > 0.3) & (ctx.v[:, 1] > 0.74) & (ctx.v[:, 1] < 1.14)).tree
    ys, ths = np.linspace(0.76, 1.12, 73), np.linspace(-0.1, np.pi + 0.1, 73)
    tab = np.zeros((len(ys), len(ths)))
    for i, y in enumerate(ys):
        for j, th in enumerate(ths):
            d = np.array([np.sin(th), 0, np.cos(th)])
            hit = cast.ray_cast(np.array([0, y, z0]) + d * 0.4, -d)
            tab[i, j] = 0.4 - hit[3] if hit[0] is not None else 0.0
    tab = gaussian_filter(np.maximum(tab, gaussian_filter(tab, 2.0)), 1.6)

    def clear(p, gap):
        p = np.asarray(p, float)
        x, y, z = p[..., 0], p[..., 1], p[..., 2] - z0
        r = np.hypot(x, z)
        i = (y - ys[0]) / (ys[-1] - ys[0]) * (len(ys) - 1)
        j = (np.arctan2(np.abs(x), z) - ths[0]) / (ths[-1] - ths[0]) * (len(ths) - 1)
        lim = map_coordinates(tab, [i.ravel(), j.ravel()], order=1, mode="nearest").reshape(r.shape) + gap
        # Rounded maximum: no crease where the plate starts to give way.
        d = np.clip((lim - r) / 0.006 + 0.5, 0, 1)
        goal = lerp(r, lim, d) + 0.006 * d * (1 - d) * 0.5
        k = np.where(y > ys[0], goal / np.maximum(r, 1e-6), 1.0)
        return np.stack([x * k, y, z * k + z0], -1)
    return clear


def finer(at):
    """Puts a new knot between every two."""
    at = np.asarray(at, float)
    return np.sort(np.r_[at, (at[1:] + at[:-1]) / 2])


def mirror(p):
    return np.asarray(p, float) * [-1, 1, 1]


# --- belt ------------------------------------------------------------------------------------------

# Upper and lower border of the side band from its pointed end in front to its end behind the hip.
BAND_TOP = [(0.0772, 1.0209, 0.0960), (0.0930, 1.0270, 0.0850), (0.1090, 1.0460, 0.0560), (0.1290, 1.0720, 0.0145), (0.1240, 1.0640, -0.0200), (0.0920, 1.0440, -0.0680)]
BAND_BOT = [(0.0840, 0.9755, 0.1010), (0.1010, 0.9860, 0.0850), (0.1230, 1.0060, 0.0530), (0.1560, 1.0320, 0.0060), (0.1500, 1.0240, -0.0300), (0.1090, 1.0110, -0.0830)]
BAND_AT = [0.0, 0.14, 0.38, 0.68, 0.82, 1.0]


def band_surface(ctx):
    # The chevron on the side keeps its corner, the rest is rounded.
    k = BAND_AT.index(0.68)

    def border(p):
        a, b = curve(BAND_AT[:k + 1], p[:k + 1]), curve(BAND_AT[k:], p[k:])
        return lambda u: np.where((u <= BAND_AT[k])[..., None], a(np.minimum(u, BAND_AT[k])), b(np.maximum(u, BAND_AT[k])))
    top, bot = border(BAND_TOP), border(BAND_BOT)

    def f(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        p = lerp(bot(u), top(u), v[..., None])
        # Pointed end in front.
        tip = np.clip(1 - np.abs(v - 0.42) / np.where(v > 0.42, 0.58, 0.42), 0, 1) * np.clip(1 - u / 0.06, 0, 1)
        return ctx.clear(p + tip[..., None] * [-0.0150, 0.0, 0.0060], 0.0110 - 0.002 * v)
    return f


def _belt(ctx):
    out = []
    f = band_surface(ctx)
    us = [0, 0.03, 0.06, 0.10, 0.14, 0.18, 0.22, 0.26, 0.30, 0.34, 0.38, 0.42, 0.46, 0.50, 0.54, 0.575, 0.61, 0.645, 0.68, 0.715, 0.75, 0.785, 0.82, 0.865, 0.91, 0.955, 1.0]
    band = Surf(f, us=us, vs=[0, 0.42, 0.72, 1.0])

    def paint_band(c):
        k = Ink(c, band, lambda p: p[..., [2, 1]])
        k.edge("top bot left right", 0.0046)
        for s in ([(430, 385), (440, 405), (415, 412), (408, 398)], [(398, 398), (392, 412), (404, 418)], [(815, 310), (835, 312), (835, 328), (820, 326)]):
            k.line(S(s), 0.0012)

    side = band.solid(0.0035, ctx.armor.rect("belt_band", *band.size(), paint_band), angle=30)
    parts = [side.rigid("pelvis")]

    # Flat pointed plate that rises behind the end of the band.
    peak = F([(1100, 278), (1160, 350), (1150, 420), (1066, 420), (1048, 380)])
    size = np.ptp(peak, 0)

    def paint_spike(c):
        o = np.vstack([peak, peak[:1]]) - peak.min(0)
        c.stroke(o, 0.0076, "gold", 0)
        inner = np.array([(1100, 296), (1144, 350), (1136, 420), (1080, 420), (1064, 380)], float)
        for name in ("dark", "ink"):
            c.stroke(F(inner[[4, 0, 1]]) - peak.min(0), 0.0012, name, 0, strength=0.9)

    v = np.column_stack([peak, 0.0910 + 0.12 * (peak[:, 1] - 1.045) - 0.15 * (peak[:, 0] - 0.082)])
    uv = (peak - peak.min(0)) / size
    n = len(peak)
    spike = Part(np.vstack([v, v - [0, 0, 0.0028]]), [[0, i + 1, i] for i in range(1, n - 1)] + [t for i in range(n) for t in ([i, (i + 1) % n, n + i], [(i + 1) % n, n + (i + 1) % n, n + i])],
                 np.vstack([uv, uv]), rect=ctx.armor.rect("belt_spike", *size, paint_spike), angle=12)
    parts.append(spike.rigid("pelvis"))
    ctx.model.add_mirrored(*parts)

    # Winged centre piece: one plate behind, the diamond frame in front of it.
    half = F([(856, 640), (912, 548), (965, 602), (1005, 560), (1060, 515), (1112, 478)])
    upper = F([(856, 415), (900, 455), (950, 440), (1000, 412), (1050, 385), (1112, 362)])
    x = np.unique(np.r_[half[:, 0], 0.045, 0.060])
    x = np.r_[-x[::-1], x[1:]]
    depth = lambda a: curve([0, 0.02, 0.05, 0.09], [0.1240, 0.1200, 0.1100, 0.0900])(np.abs(a))

    def centre(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        a = (2 * u - 1) * half[-1, 0]
        y = lerp(np.interp(np.abs(a), half[:, 0], half[:, 1]), np.interp(np.abs(a), upper[:, 0], upper[:, 1]), v)
        return np.stack([a, y, depth(a) - 0.10 * (y - 0.965)], -1)

    cen = Surf(centre, us=(x / half[-1, 0] + 1) / 2, vs=[0, 0.5, 1])

    def paint_centre(c):
        k = Ink(c, cen, lambda p: np.stack([np.abs(p[..., 0]), p[..., 1]], -1))
        k.edge("top bot", 0.0036)
        for s in ([(985, 440), (1030, 452), (1078, 442)], [(965, 470), (1010, 482), (1062, 476)], [(945, 500), (985, 515), (1035, 512)], [(925, 520), (945, 545), (962, 575)]):
            k.line(F(s), 0.0013, (0.1, 0.5))
        k.gold(F([(1005, 470), (1022, 446), (1042, 430), (1060, 440), (1048, 455)]), 0.0018)
        k.gold(F([(960, 520), (985, 498), (1010, 505)]), 0.0016)

    out.append(cen.solid(0.0035, ctx.armor.rect("belt_center", *cen.size(), paint_centre), angle=28).rigid("pelvis"))
    at, n = np.array([0.0, 0.9745, 0.1285]), unit([0, 0.10, 1.0])
    o = rhombus(0.060, 0.073, 0.15)
    mount = [frame_plate(o, 0.80, 0.0036, thick=0.0012, rect=ctx.gold), frame_plate(o * 0.80, 0.70, 0.0030, thick=0.0012, rect=ctx.plain),
             frame_plate(o * 0.56, 0.84, 0.0042, rect=ctx.gold), gem(rhombus(0.029, 0.036, 0.12), 0.0075, table=0.40)]
    out += [place(p, at, n).rigid("pelvis") for p in mount]

    # Plate over the small of the back, under the ends of the band.
    W = ctx.hip
    top = lambda u: 1.0600 + 0.0020 * np.cos(2 * np.pi * (u - 0.5))
    bot = lambda u: 0.994 + 0.006 * np.abs(2 * u - 1) - 0.012 * np.clip(1 - np.abs(2 * u - 1) * 3, 0, 1)
    back = Plate(W, top, bot, D(116), D(244), lambda u, v: 0.0060 - 0.002 * v - 0.014 * np.abs(2 * u - 1) ** 3, us=np.linspace(0, 1, 19), vs=[0, 0.33, 0.67, 1])

    def paint_back(c):
        k = Ink(c, back, lambda p: np.stack([np.abs(p[..., 0]), p[..., 1]], -1))
        k.edge("top bot", 0.0040)
        k.gold([(0.004, 1.004), (0.016, 1.010), (0.022, 1.024), (0.012, 1.031), (0.008, 1.023)], 0.0020)
        k.gold([(0.024, 1.012), (0.042, 1.016), (0.054, 1.030), (0.046, 1.037), (0.041, 1.030)], 0.0018)

    out.append(back.solid(0.0035, ctx.armor.rect("belt_back", *back.size(), paint_back)).rigid("pelvis"))
    ctx.model.add(*out)

    # Dark strap with a light edge that crosses the hips above the bottoms.
    cast = ctx.bvh(ctx.bone_weight("pelvis", "thigh_l", "spine_01") > 0.3)
    ends = F([(960, 548), (1060, 598), (1165, 646), (1260, 694)])
    line = resample(np.column_stack([ends, 0 * ends[:, 0]]), 9)
    p, n = [], []
    for q in line:
        hit = cast.tree.ray_cast([q[0], q[1], 0.4], [0, 0, -1])
        p.append(np.array(hit[0])), n.append(np.array(hit[1]))
    n = np.array(n) * np.sign(np.array(n)[:, 2:])
    cords = []
    for dy, w, rect in ((0.0062, 0.0110, ctx.dark), (0.0, 0.0026, ctx.gold), (0.0125, 0.0016, ctx.gold)):
        c = sweep(np.array(p) + [0, dy, 0] + n * 0.0015, n, [(-w / 2, 0.0), (-w / 2, 0.0022), (w / 2, 0.0022), (w / 2, 0.0)], rect=rect, uv=(0.5, 0.5), outline=0.4, cap=False)
        cords.append(c.blend(ctx.nearest_weights(c.v, ["pelvis", "thigh_l", "thigh_r"])))
    ctx.model.add_mirrored(*cords)


# --- hip plates ------------------------------------------------------------------------------------

def fauld_weights(v, side):
    """The hip plates give way to the thighs towards their lower edge."""
    k = 0.42 * smoothstep(0.985, 0.82, v[:, 1]) * smoothstep(0.01, 0.10, np.abs(v[:, 0]))
    return {"pelvis": 1 - k, f"thigh_{side}": k}


def _faulds(ctx):
    W = ctx.hip
    out = []
    weights = lambda p: p.blend(fauld_weights(p.v, "l"))

    def lay(q, off):
        """Points of the profile laid on the hip surface."""
        z, y = q[..., 0], q[..., 1]
        _, cz = W.centre(y)
        h = np.where(z > cz, W.zf(y) - cz, cz - W.zb(y))
        k = np.clip(1 - np.clip(np.abs(z - cz) / h, 0, 0.995) ** W.p, 0, 1) ** (1 / W.p)
        n = unit(np.stack([k ** (W.p - 1) / W.xo(y), 0 * y + 1.0, np.sign(z - cz) * np.clip(np.abs(z - cz) / h, 0, 1) ** (W.p - 1) / h], -1))
        return np.stack([W.xo(y) * k, y, z], -1) + n * [1, 0, 1] * np.asarray(off, float)[..., None]

    def plate(bottom, left, right, top, off, us, vs, bow=0.0):
        flat = coons(bottom, top, left, right)

        def f(u, v):
            q = flat(u, v)
            u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
            return ctx.clear(lay(q, off + bow * (1 - v) * np.clip(1 - np.abs(2 * u - 1), 0, 1)), 0.0120 + off)
        return Surf(f, us=finer(us), vs=vs)

    # Shield-shaped lower plate.
    bot = outline(S([(465, 780), (508, 840), (560, 900), (650, 960), (770, 1020), (820, 975), (872, 912), (920, 832), (955, 712)]),
                  [0, 0.12, 0.25, 0.42, 0.60, 0.70, 0.80, 0.90, 1.0], False)
    left = outline(S([(465, 780), (492, 762), (505, 722), (498, 680), (478, 645), (445, 612), (444, 565), (456, 520)]), [0, 0.10, 0.27, 0.42, 0.56, 0.70, 0.85, 1.0], False)
    right = outline(S([(955, 712), (926, 682), (908, 645), (908, 600), (922, 560), (912, 520), (896, 484)]), [0, 0.17, 0.36, 0.54, 0.70, 0.85, 1.0], False)
    top = outline(S([(456, 520), (520, 480), (585, 520), (640, 575), (712, 645), (775, 565), (826, 482), (896, 484)]), [0, 0.13, 0.27, 0.40, 0.57, 0.72, 0.86, 1.0], False)
    us = [0, 0.06, 0.12, 0.19, 0.25, 0.33, 0.42, 0.51, 0.60, 0.65, 0.70, 0.75, 0.80, 0.85, 0.90, 0.95, 1.0]
    lower = plate(bot, left, right, top, 0.0, us, finer([0, 0.05, 0.10, 0.18, 0.27, 0.35, 0.42, 0.49, 0.56, 0.70, 0.85, 1.0]), 0.003)

    def paint_lower(c):
        k = Ink(c, lower, lambda p: p[..., [2, 1]])
        k.edge("bot", 0.0072)
        k.edge("left right", 0.0060)
        k.gold(S([(545, 640), (560, 670), (552, 712), (536, 752), (545, 795), (578, 815), (606, 798), (606, 765), (585, 746), (566, 752)]), [0.0006, 0.0014, 0.0024, 0.0032, 0.0034, 0.0036, 0.0032, 0.0028, 0.0022], (0.1, 0.1))
        k.line(S([(488, 556), (530, 556), (560, 590), (560, 640), (552, 690)]), 0.0011, (0.3, 0.2))
        k.gold(S([(838, 620), (858, 662), (884, 700), (884, 745), (862, 772), (840, 752), (846, 722), (866, 716)]), [0.0008, 0.0016, 0.0026, 0.0032, 0.0032, 0.0028, 0.0022], (0.1, 0.1))
        k.line(S([(888, 520), (850, 535), (828, 575), (838, 620), (858, 662)]), 0.0011, (0.3, 0.2))
        # Pointed vine that follows the tip.
        k.gold(S([(755, 932), (738, 905), (712, 884), (688, 878), (655, 888), (625, 880)]), 0.0024, (0.05, 0.3))
        k.gold(S([(755, 932), (775, 905), (800, 880), (830, 868), (862, 870)]), 0.0024, (0.05, 0.3))
        k.gold(S([(690, 880), (678, 852), (655, 842), (632, 822)]), 0.0024, (0.0, 0.5))
        k.gold(S([(802, 880), (812, 850), (826, 826), (836, 795)]), 0.0024, (0.0, 0.5))
        k.gold(S([(655, 888), (648, 908), (668, 918)]), 0.0018, (0.0, 0.4))
        k.gold(S([(830, 868), (846, 850), (852, 832)]), 0.0018, (0.0, 0.4))

    out.append(weights(lower.solid(0.0035, ctx.armor.rect("fauld_lower", *lower.size(), paint_lower), angle=35)))

    # Smaller plate above it; its upper border slides under the belt.
    bot = outline(S([(395, 560), (445, 583), (468, 535), (510, 515), (552, 525), (590, 580), (625, 613), (712, 694), (788, 606), (800, 552), (825, 512), (862, 495), (902, 512), (940, 512)]),
                  [0, 0.09, 0.14, 0.21, 0.28, 0.36, 0.43, 0.58, 0.71, 0.77, 0.83, 0.89, 0.95, 1.0])
    left = outline(S([(395, 560), (420, 500), (456, 425)]), [0, 0.5, 1.0])
    right = outline(S([(940, 512), (915, 440), (884, 352)]), [0, 0.5, 1.0])
    top = outline(S([(456, 425), (560, 345), (655, 298), (760, 318), (884, 352)]), [0, 0.28, 0.52, 0.76, 1.0])
    us = [0, 0.045, 0.09, 0.14, 0.175, 0.21, 0.245, 0.28, 0.32, 0.36, 0.43, 0.505, 0.58, 0.645, 0.71, 0.77, 0.80, 0.83, 0.86, 0.89, 0.92, 0.95, 1.0]
    raw = plate(bot, left, right, top, 0.0085, us, [0, 1], 0.003)
    band, uu = band_surface(ctx), np.linspace(0, 1, 161)
    edge = band(uu, 0.0)
    order = np.argsort(edge[:, 2])
    reach = lambda p: np.hypot(p[..., 0], p[..., 2] + 0.012)
    level, limit = (gaussian_filter(a[order], 8.0, mode="nearest") for a in (edge[:, 1], reach(edge) - 0.0055))

    def tucked(u, v):
        """The upper end passes behind the lower border of the belt."""
        p = raw.f(u, v)
        goal, r = np.interp(p[..., 2], edge[order, 2], limit), reach(p)
        below = np.interp(p[..., 2], edge[order, 2], level) - p[..., 1]
        goal = goal - 0.7 * np.clip(-below, 0, None)  # the belt leans inwards
        k = lerp(1.0, np.minimum(1.0, goal / r), smoothstep(0.034, 0.0, below))
        return np.stack([p[..., 0] * k, p[..., 1], (p[..., 2] + 0.012) * k - 0.012], -1)

    upper = Surf(tucked, us=finer(us), vs=[0, 0.07, 0.15, 0.24, 0.34, 0.44, 0.54, 0.64, 0.74, 0.87, 1.0])

    def paint_upper(c):
        k = Ink(c, upper, lambda p: p[..., [2, 1]])
        k.edge("bot", 0.0062)
        k.edge("left right", 0.0050)
        k.gold(S([(612, 575), (590, 530), (572, 490), (572, 445), (592, 415), (622, 420), (636, 448), (626, 462)]), [0.0008, 0.0016, 0.0028, 0.0038, 0.0040, 0.0036, 0.0024], (0.1, 0.15))
        k.gold(S([(768, 568), (776, 520), (765, 478), (758, 440), (738, 412), (708, 418), (698, 446), (706, 462)]), [0.0008, 0.0016, 0.0028, 0.0038, 0.0040, 0.0036, 0.0024], (0.1, 0.15))
        k.line(S([(608, 500), (608, 480), (604, 472)]), 0.0012)
        k.line(S([(742, 492), (742, 475), (746, 466)]), 0.0012)
        k.gold(S([(878, 478), (860, 465), (862, 442), (850, 432)]), 0.0020)
        k.dot(S([(832, 430)]), 0.0022)

        # The part that turns to the front is drawn from the front.
        k = Ink(c, upper, lambda p: p[..., :2], where=lambda u, q: u < 0.30)
        k.dot(F([(1280, 462)]), 0.0024)
        k.gold(F([(1262, 512), (1276, 498), (1296, 494), (1310, 502)]), 0.0020)
        k.gold(F([(1226, 474), (1236, 492), (1228, 510), (1214, 520)]), 0.0018)

    out.append(weights(upper.solid(0.0035, ctx.armor.rect("fauld_upper", *upper.size(), paint_upper), angle=35)))

    # Pointed plate behind, under the back of the belt.
    bot = lambda u: np.interp(u, [0, 0.30, 0.52, 0.70, 0.85, 1.0], [0.9430, 0.9140, 0.8960, 0.9170, 0.9200, 0.9080])
    rear = Plate(W, lambda u: 1.012 - 0.004 * u, bot, D(127), D(180.5), lambda u, v: 0.0015 + 0.002 * (1 - v) - 0.011 * smoothstep(0.50, 0.95, v), us=[0, 0.15, 0.30, 0.41, 0.52, 0.61, 0.70, 0.85, 1.0], vs=[0, 0.12, 0.3, 0.55, 0.8, 1.0])

    def paint_rear(c):
        k = Ink(c, rear, lambda p: np.stack([p[..., 0], p[..., 1]], -1))
        k.edge("bot", 0.0056)
        k.edge("left", 0.0044)
        x = lambda q: np.asarray(q, float) / 1000
        k.gold(x([(66, 926), (62, 940), (70, 956), (84, 960), (88, 948), (79, 943)]), 0.0024)
        k.gold(x([(54, 926), (44, 944), (30, 952), (20, 942), (27, 934)]), 0.0024)
        k.gold(x([(4, 930), (12, 944), (10, 962), (4, 972)]), 0.0020)
        k.dot(x([(48, 966)]), 0.0022)

    out.append(weights(rear.solid(0.0035, ctx.armor.rect("fauld_back", *rear.size(), paint_rear), angle=30)))
    ctx.model.add_mirrored(*out)


# --- hanging straps --------------------------------------------------------------------------------

def _straps(ctx):
    """Two slim blue ribbons with a crystal and a pointed end hanging from the belt."""
    rig = ctx.rig
    top, lo = np.array([0.0850, 0.9740, 0.0995]), np.array([0.1010, 0.8635, 0.1190])
    k = np.linspace(0, 1, 9)
    path = lerp(top, lo, k[:, None]) + np.array([0, 0, 0.003]) * np.sin(np.pi * k)[:, None]
    n = unit([0.50, 0.05, 1.0])
    # The chain ends at the point of the tip, so that the whole tip stays clear of the thigh.
    chain = [path[1], path[4], path[8] + unit(path[8] - path[7]) * 0.0265]
    names = rig.add_chain("spring_strap_l", "pelvis", chain)
    rig.add_chain("spring_strap_r", "pelvis", [mirror(p) for p in chain])
    ctx.posed.update({b.name: rig.bind_matrix(b.name) for b in rig.bones[rig.base_count:]})

    def weights(p):
        s = (top[1] - p.v[:, 1]) / (top[1] - lo[1])
        a, b = smoothstep(0.0, 0.18, s), smoothstep(0.35, 0.70, s)
        return p.blend({"pelvis": 1 - a, names[0]: a * (1 - b), names[1]: a * b})

    def paint(c):
        c.layer("blue").fill(1.0)
        for y in (0.0, c.h):
            c.stroke([(0, y), (c.w, y)], 0.0030, "groove", 0, strength=0.75)
        c.stroke([(c.w * 0.10, c.h * 0.15), (c.w * 0.22, c.h * 0.85), (c.w * 0.27, c.h * 0.2)], 0.0011, "groove", 0)
        c.stroke([(c.w * 0.22, c.h * 0.85), (c.w * 0.40, c.h * 0.25)], 0.0009, "groove", 0, strength=0.7)

    width = lerp(0.0072, 0.0092, k)
    out = [sweep(path[1:], np.broadcast_to(n, path[1:].shape), [(-1, -0.12), (-1, 0.12), (1, 0.12), (1, -0.12), (-1, -0.12)], scale=width[1:],
                 mat="cloth_blue", rect=ctx.cloth.rect("strap", 0.11, 0.018, paint), angle=30)]
    # Ring and clasp.
    ring = rhombus(0.013, 0.020, 0.0)
    out.append(place(frame_plate(ring, 0.55, 0.0028, thick=0.002, rect=ctx.plain), path[0] + [0, -0.004, 0.002], n))
    clasp = rhombus(0.0165, 0.0080)
    clasp = np.array([(-0.0084, -0.0030), (0.0084, -0.0030), (0.0084, 0.0030), (-0.0084, 0.0030)])
    out.append(place(_slab(clasp, 0.0030, ctx.gold), path[1] + n * 0.001, n))
    # Chevron tip and crystal.
    tip = np.array([(-0.0100, 0.0040), (0.0, -0.0080), (0.0100, 0.0040), (0.0100, -0.0080), (0.0, -0.0265), (-0.0100, -0.0080)])
    down = unit(path[-1] - path[-2])
    up = -down
    out.append(place(_slab(tip, 0.0030, ctx.gold, fan=[[0, 5, 1], [5, 4, 1], [1, 4, 3], [1, 3, 2]]), path[-1] + n * 0.0008, n, up))
    for d in diamond_mount(0.0135, 0.0270, 0.0032, rim=0.80, gold=ctx.gold, inner_ring=False):
        out.append(place(d, path[-1] + n * 0.0016 + up * 0.005, n, up))
    ctx.model.add_mirrored(*[weights(p) for p in out])


def _slab(xy, height, rect, fan=None):
    """Flat extruded outline, counter-clockwise, facing +Z."""
    m = len(xy)
    fan = fan or [[0, i, i + 1] for i in range(1, m - 1)]
    v = np.vstack([np.column_stack([xy, np.full(m, height)]), np.column_stack([xy, np.full(m, -0.001)])])
    t = [list(f) for f in fan] + [q for i in range(m) for q in ([i, m + i, m + (i + 1) % m], [i, m + (i + 1) % m, (i + 1) % m])]
    return Part(v, t, rect=rect, angle=20)


# --- side cloths -----------------------------------------------------------------------------------

STRANDS = 4
SKIRT_BONES = 5

# Ribs of the left cloth from its leading edge, around the outside, to the slit behind the legs.
RIBS = [
    [(0.114, 0.965, 0.074), (0.146, 0.869, 0.054), (0.178, 0.770, 0.022), (0.237, 0.670, -0.046), (0.282, 0.591, -0.104), (0.307, 0.515, -0.145), (0.320, 0.430, -0.170), (0.314, 0.338, -0.176)],
    [(0.158, 0.965, 0.036), (0.196, 0.869, 0.008), (0.226, 0.780, -0.030), (0.276, 0.680, -0.105), (0.324, 0.600, -0.165), (0.352, 0.525, -0.206), (0.360, 0.455, -0.232), (0.352, 0.388, -0.246)],
    [(0.171, 0.965, -0.008), (0.205, 0.869, -0.040), (0.234, 0.780, -0.078), (0.288, 0.688, -0.152), (0.337, 0.615, -0.212), (0.367, 0.555, -0.250), (0.380, 0.490, -0.276), (0.376, 0.432, -0.291)],
    [(0.175, 0.965, -0.026), (0.206, 0.869, -0.056), (0.236, 0.780, -0.098), (0.293, 0.692, -0.172), (0.341, 0.624, -0.232), (0.371, 0.572, -0.270), (0.386, 0.526, -0.294), (0.388, 0.487, -0.305)],
    [(0.140, 0.965, -0.078), (0.165, 0.869, -0.112), (0.194, 0.780, -0.150), (0.246, 0.700, -0.216), (0.296, 0.638, -0.270), (0.334, 0.596, -0.308), (0.360, 0.567, -0.334), (0.374, 0.540, -0.350)],
    [(0.085, 0.965, -0.104), (0.098, 0.869, -0.138), (0.112, 0.780, -0.160), (0.146, 0.700, -0.192), (0.180, 0.625, -0.226), (0.208, 0.570, -0.248), (0.226, 0.525, -0.260), (0.238, 0.488, -0.266)],
    [(0.045, 0.965, -0.108), (0.050, 0.869, -0.134), (0.056, 0.780, -0.140), (0.074, 0.700, -0.148), (0.094, 0.620, -0.164), (0.110, 0.560, -0.172), (0.124, 0.510, -0.178), (0.132, 0.468, -0.182)],
    [(0.0015, 0.965, -0.106), (0.0015, 0.869, -0.122), (0.0015, 0.780, -0.104), (0.011, 0.700, -0.084), (0.021, 0.620, -0.080), (0.029, 0.550, -0.092), (0.034, 0.490, -0.104), (0.037, 0.440, -0.113)],
]
RIB_AT = [0.0, 0.14, 0.265, 0.315, 0.43, 0.62, 0.80, 1.0]


def _cloth(ctx):
    """One side cloth, mirrored for the other hip: swept outwards and back from the hip, so that the
    legs stay visible from the front and the back."""
    rig = ctx.rig
    # More columns around the outer corner and in the folds of the hem.
    a = np.r_[np.linspace(0, 0.265, 8)[:-1], np.linspace(0.265, 0.37, 6)[:-1], np.linspace(0.37, 0.50, 8)[:-1], np.linspace(0.50, 1.0, 20)]
    nv = 16
    v = np.linspace(0, 1, nv)
    dense = np.stack([catmull(r, 121) for r in RIBS])

    def smooth(u, k):
        """(u, v) with v = 0 at the belt; cardinal spline across the ribs."""
        u, k = np.broadcast_arrays(np.asarray(u, float), np.asarray(k, float))
        x = np.clip(k, 0, 1) * 120
        j = np.clip(x.astype(int), 0, 119)
        fr = (x - j)[..., None]
        col = dense[:, j] * (1 - fr) + dense[:, j + 1] * fr  # (rib, ..., 3)
        t = np.asarray(RIB_AT)
        m = np.empty_like(col)
        for i in range(len(t)):
            lo, hi = max(i - 1, 0), min(i + 1, len(t) - 1)
            m[i] = (col[hi] - col[lo]) / (t[hi] - t[lo]) * (1.0 if 0 < i < len(t) - 1 else 0.8)
        i = np.clip(np.searchsorted(t, u, side="right") - 1, 0, len(t) - 2)
        h = (t[i + 1] - t[i])[..., None]
        s = ((u - t[i]) / (t[i + 1] - t[i]))[..., None]
        pick = lambda q, i: np.take_along_axis(q, np.broadcast_to(i[None, ..., None], (1, *i.shape, 3)), 0)[0]
        p0, p1, m0, m1 = pick(col, i), pick(col, i + 1), pick(m, i), pick(m, i + 1)
        return (2 * s ** 3 - 3 * s ** 2 + 1) * p0 + (s ** 3 - 2 * s ** 2 + s) * h * m0 + (3 * s ** 2 - 2 * s ** 3) * p1 + (s ** 3 - s ** 2) * h * m1

    hip = ctx.hip

    def surface(u, k):
        g = smooth(u, k)
        e = 0.004
        n = unit(np.cross(smooth(np.minimum(u + e, 1), k) - smooth(np.maximum(u - e, 0), k), smooth(u, np.minimum(k + e, 1)) - smooth(u, np.maximum(k - e, 0))))
        n = n * np.sign((n * [1, 0, -0.4]).sum(-1, keepdims=True).mean())
        # Soft folds that deepen towards the hem; one of them folds back near the outer corner.
        hem = np.clip(np.asarray(k, float), 0, 1) ** 1.6
        rim = np.clip(np.minimum(u, 1 - u) * 12, 0, 1)
        behind = smoothstep(0.42, 0.60, u)
        calm = smoothstep(1.0, 0.78, u)  # straight towards the slit
        fold = (0.0075 + 0.0040 * behind) * np.sin(2 * np.pi * (4.0 * u + 1.6 * behind * (u - 0.42) + 0.35 * k) + 0.8) + 0.009 * np.exp(-((u - 0.330) / 0.028) ** 2) - 0.007 * np.exp(-((u - 0.262) / 0.028) ** 2)
        fold = fold * calm
        g = g + n * (fold * hem * rim)[..., None]
        # The hem hangs lower where a fold comes forward.
        g = g - (0.30 * fold * behind * rim * np.clip(np.asarray(k, float), 0, 1) ** 6)[..., None] * [0, 1, 0]
        # Whatever the hip plates cover stays inside them.
        y = g[..., 1]
        cx, cz = hip.centre(y)
        d = g - np.stack([0 * y, y, cz + 0 * y], -1)
        r = np.linalg.norm(d, axis=-1)
        room = hip.radius(np.clip(y, 0.78, 1.06), np.arctan2(d[..., 0], d[..., 2])) - 0.009
        inside = smoothstep(0.790, 0.840, y)
        return ctx.clear(g + d * (lerp(1.0, np.minimum(1.0, room / r), inside) - 1)[..., None], 0.0055)

    U, K = np.meshgrid(a, v, indexing="ij")
    g = surface(U, K)
    n = grid_normals(g)
    sign = np.sign((n * [1, 0, -0.4]).sum(-1).mean())
    n = n * sign

    # Chains run inside the cloth and start near the lower edge of the faulds: a pivot further up would
    # let the part that hangs under the plates swing out through them.
    names, pts = [], []
    cols = [int(np.argmin(np.abs(a - q))) for q in (0.05, 0.32, 0.62, 0.93)]
    joints = np.linspace(0.21, 1.0, SKIRT_BONES + 1)
    for s, c in enumerate(cols):
        chain = list(surface(np.full(len(joints), a[c]), joints))
        names.append(rig.add_chain(f"spring_skirt_l_{s + 1}", "pelvis", chain, up=(1, 0, 0)))
        rig.add_chain(f"spring_skirt_r_{s + 1}", "pelvis", [mirror(p) for p in chain], up=(1, 0, 0))
        pts.append(chain)
    ctx.posed.update({b.name: rig.bind_matrix(b.name) for b in rig.bones[rig.base_count:]})

    ca = np.interp(np.arange(len(a)), cols, np.arange(STRANDS))
    rv = np.interp(v, joints, np.arange(SKIRT_BONES + 1))
    A, R = np.meshgrid(ca, rv, indexing="ij")
    A, R = A.reshape(-1), R.reshape(-1)
    fixed = smoothstep(0.34, 0.21, K.reshape(-1))
    w = {bone: fixed * k for bone, k in fauld_weights(g.reshape(-1, 3), "l").items()}
    for s in range(STRANDS):
        ks = np.clip(1 - np.abs(A - s), 0, 1)
        ks = ks * ks * (3 - 2 * ks)
        for b in range(SKIRT_BONES):
            # Bone b covers rows b..b+1; blend over the joints.
            kb = np.clip(1 - np.abs(np.clip(R, 0.5, SKIRT_BONES - 0.5) - (b + 0.5)), 0, 1)
            w[names[s][b]] = (1 - fixed) * ks * kb
    tot = sum(w.values())
    w = {k: x / tot for k, x in w.items()}

    # Canvas: u from the leading edge to the slit, v from the hem up to the belt.
    outer = Surf(lambda u, q: surface(u, 1 - np.asarray(q, float)), us=a, vs=v)
    lx, ly = outer.size()
    C = lambda pts: np.column_stack([(-43 - (np.asarray(pts, float)[:, 0] - 940) / 2.926), 645 - np.asarray(pts, float)[:, 1] / 2.927]) / 742

    def paint_outer(c):
        c.layer("blue").fill(1.0)
        k = Ink(c, outer, lambda p: p[..., [2, 1]], ink="groove", where=lambda u, q: u < 0.46)
        gu, gv = np.meshgrid(np.linspace(0, 1, k.nu), np.linspace(0, 1, k.nv), indexing="ij")
        k.edge("left", 0.0075 + 0.0060 * smoothstep(0.75, 0.15, gv), bead=0)
        k.edge("bot", 0.0135 - 0.0065 * smoothstep(0.42, 0.62, gu), bead=0)
        k.edge("right", 0.0, line=0.0016, bead=0)
        # Embroidery of the leading corner, drawn as in the profile.
        k.gold(C([(1292, 745), (1270, 726), (1240, 728), (1222, 765), (1225, 820), (1252, 880), (1290, 935), (1325, 975), (1345, 990)]), [0.0030, 0.0048, 0.0052, 0.0048, 0.0052, 0.0056, 0.0050, 0.0040], (0.1, 0.1))
        k.gold(C([(1336, 748), (1338, 728), (1362, 735), (1388, 775), (1398, 820), (1390, 856)]), [0.0026, 0.0044, 0.0048, 0.0044, 0.0036], (0.1, 0.15))
        k.dot(C([(1303, 804)]), 0.0050)
        k.gold(C([(1192, 848), (1225, 868), (1248, 905), (1244, 960), (1212, 1008)]), 0.0044, (0.0, 0.1))
        k.gold(C([(1262, 900), (1290, 950), (1300, 1010), (1280, 1060), (1240, 1090)]), 0.0044, (0.0, 0.1))
        k.gold(C([(1330, 978), (1296, 935), (1295, 900), (1325, 878), (1332, 898), (1316, 902)]), 0.0032, (0.0, 0.15))
        k.gold(C([(1294, 905), (1290, 878), (1306, 856), (1316, 866)]), 0.0028, (0.0, 0.2))
        k.gold(C([(1258, 1010), (1270, 1022), (1262, 1036), (1250, 1032)]), 0.0026, (0.2, 0.2))
        # Second motif at the outer corner.
        k = Ink(c, outer, lambda p: p[..., [2, 1]], ink="groove", where=lambda u, q: u < 0.425)
        k.gold(C([(1482, 668), (1466, 654), (1476, 632), (1504, 634), (1516, 668), (1510, 710), (1488, 752), (1450, 796)]), [0.0028, 0.0040, 0.0042, 0.0040, 0.0038, 0.0034, 0.0030], (0.1, 0.1))
        k.gold(C([(1514, 672), (1524, 646), (1545, 636)]), 0.0032, (0.0, 0.3))
        # Small motif at the corner of the slit.
        k = Ink(c, outer, lambda p: p[..., :2], ink="groove", where=lambda u, q: u > 0.60)
        x = lambda q: np.asarray(q, float) / 1000
        k.gold(x([(41, 474), (56, 480), (70, 470), (72, 452), (66, 440)]), 0.0032, (0.0, 0.1))
        k.gold(x([(44, 494), (50, 520), (66, 530), (80, 518), (75, 502), (64, 506)]), 0.0032)
        k.gold(x([(72, 456), (92, 452), (108, 462), (106, 478), (92, 480), (90, 468)]), 0.0032)
        k.dot(x([(84, 498)]), 0.0032)
        k = Ink(c, outer, lambda p: p[..., [2, 1]], ink="groove", where=lambda u, q: u < 0.46)
        for s, wd in (([(835, 1015), (960, 1180), (1090, 1310), (1210, 1440), (1320, 1580), (1440, 1760)], 0.0014), ([(1115, 1185), (1150, 1310), (1205, 1435)], 0.0011), ([(1120, 930), (1140, 1040), (1175, 1170)], 0.0013), ([(1235, 1165), (1270, 1250), (1315, 1340)], 0.0013)):
            k.line(S(s), wd, (0.15, 0.3), 0.8)
        for q, y0, y1 in ((0.56, 0.12, 0.80), (0.70, 0.10, 0.62), (0.84, 0.14, 0.78)):
            c.stroke([(c.w * q, c.h * y1), (c.w * (q + 0.012), c.h * (y0 + y1) / 2), (c.w * (q - 0.004), c.h * y0)], 0.0018, "groove", 0, (0.3, 0.3), 0.6)

    def paint_inner(c):
        c.layer("blue_deep").fill(1.0)
        c.stroke([(0, 0), (0, c.h)], 0.0040, "gold", 0)
        for q, y0, y1 in ((0.10, 0.30, 0.75), (0.24, 0.10, 0.60), (0.52, 0.06, 0.66), (0.66, 0.10, 0.80), (0.82, 0.06, 0.62)):
            c.stroke([(c.w * q, c.h * y1), (c.w * (q + 0.014), c.h * (y0 + y1) / 2), (c.w * (q - 0.006), c.h * y0)], 0.0022, "groove", 0, (0.3, 0.3), 0.6)

    uv = np.stack(np.meshgrid(a, 1 - v, indexing="ij"), -1).reshape(-1, 2)
    outward = grid_tris(len(a), nv, sign < 0)
    t = 0.0014
    rect = ctx.cloth.rect("skirt_outer", lx, ly, paint_outer)
    front = Part((g + n * t).reshape(-1, 3), outward, uv, mat="cloth_blue", angle=80, rect=rect)
    back = Part((g - n * t).reshape(-1, 3), outward[:, ::-1], uv, mat="cloth_blue", angle=80, rect=ctx.cloth.rect("skirt_inner", lx, ly, paint_inner, res=0.45))
    front.w = w
    back.w = {k: x.copy() for k, x in w.items()}
    # Narrow rim that closes the free borders with the colour of the outer face.
    na = len(a)
    loop = np.r_[np.arange(nv), nv - 1 + nv * np.arange(1, na), (na - 1) * nv + np.arange(nv - 1)[::-1]]
    fv, bv = front.v[loop], back.v[loop]
    rim = Part(np.vstack([fv, bv]), grid_tris(2, len(loop), sign > 0), np.vstack([uv[loop]] * 2), mat="cloth_blue", angle=80, rect=rect)
    rim.w = {k: np.r_[x[loop], x[loop]] for k, x in w.items()}
    ctx.model.add_mirrored(front, back, rim)
