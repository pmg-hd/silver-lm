"""Belt, faulds, garters and the blue skirt, from the concept sheets."""

import numpy as np
from scipy.ndimage import gaussian_filter, map_coordinates

from kit.geo import Part, catmull, curve, frame_plate, gem, grid_normals, grid_tris, lerp, place, resample, rhombus, smoothstep, sweep, unit
from kit.plate import Plate, Surf
from .tracing import FRONT_HIPS as F, SIDE_HIPS as S, Column, Ink, coons, outline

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

    out.append(cen.solid(0.0035, ctx.armor.rect("belt_center", *cen.size(), paint_centre), angle=28).rigid("pelvis"))
    at, n = np.array([0.0, 0.9745, 0.1285]), unit([0, 0.10, 1.0])
    o = rhombus(0.060, 0.073, 0.15)
    mount = [frame_plate(o, 0.80, 0.0036, thick=0.0012, rect=ctx.plain), gem(rhombus(0.046, 0.057, 0.12), 0.0080, table=0.40)]
    out += [place(p, at, n).rigid("pelvis") for p in mount]

    # Plate over the small of the back, under the ends of the band.
    W = ctx.hip
    top = lambda u: 1.0600 + 0.0020 * np.cos(2 * np.pi * (u - 0.5))
    bot = lambda u: 0.994 + 0.006 * np.abs(2 * u - 1) - 0.012 * np.clip(1 - np.abs(2 * u - 1) * 3, 0, 1)
    back = Plate(W, top, bot, D(116), D(244), lambda u, v: 0.0060 - 0.002 * v - 0.014 * np.abs(2 * u - 1) ** 3, us=np.linspace(0, 1, 19), vs=[0, 0.33, 0.67, 1])

    def paint_back(c):
        k = Ink(c, back, lambda p: np.stack([np.abs(p[..., 0]), p[..., 1]], -1))
        k.edge("top bot", 0.0040)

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
    for dy, w, rect in ((0.0062, 0.0110, ctx.dark),):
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

    # Lower plate: the shield of the profile, shortened to one band below the upper plate.
    short = lambda pts: S([(z, y if y < 480 else 480 + (y - 480) * 0.66) for z, y in pts])
    bot = outline(short([(465, 780), (508, 840), (560, 900), (650, 960), (770, 1020), (820, 975), (872, 912), (920, 832), (955, 712)]),
                  [0, 0.12, 0.25, 0.42, 0.60, 0.70, 0.80, 0.90, 1.0], False)
    left = outline(short([(465, 780), (492, 762), (505, 722), (498, 680), (478, 645), (445, 612), (444, 565), (456, 520)]), [0, 0.10, 0.27, 0.42, 0.56, 0.70, 0.85, 1.0], False)
    right = outline(short([(955, 712), (926, 682), (908, 645), (908, 600), (922, 560), (912, 520), (896, 484)]), [0, 0.17, 0.36, 0.54, 0.70, 0.85, 1.0], False)
    top = outline(short([(456, 520), (520, 480), (585, 520), (640, 575), (712, 645), (775, 565), (826, 482), (896, 484)]), [0, 0.13, 0.27, 0.40, 0.57, 0.72, 0.86, 1.0], False)
    us = [0, 0.06, 0.12, 0.19, 0.25, 0.33, 0.42, 0.51, 0.60, 0.65, 0.70, 0.75, 0.80, 0.85, 0.90, 0.95, 1.0]
    lower = plate(bot, left, right, top, 0.0, us, finer([0, 0.05, 0.10, 0.18, 0.27, 0.35, 0.42, 0.49, 0.56, 0.70, 0.85, 1.0]), 0.003)

    def paint_lower(c):
        k = Ink(c, lower, lambda p: p[..., [2, 1]])
        k.edge("bot", 0.0072)
        k.edge("left right", 0.0060)
        k.line(S([(488, 556), (530, 556), (560, 590), (560, 640), (552, 690)]), 0.0011, (0.3, 0.2))
        k.line(S([(888, 520), (850, 535), (828, 575), (838, 620), (858, 662)]), 0.0011, (0.3, 0.2))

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
        k.line(S([(608, 500), (608, 480), (604, 472)]), 0.0012)
        k.line(S([(742, 492), (742, 475), (746, 466)]), 0.0012)

        # The part that turns to the front is drawn from the front.
        k = Ink(c, upper, lambda p: p[..., :2], where=lambda u, q: u < 0.30)

    out.append(weights(upper.solid(0.0035, ctx.armor.rect("fauld_upper", *upper.size(), paint_upper), angle=35)))

    ctx.model.add_mirrored(*out)


# --- garters ---------------------------------------------------------------------------------------

def _straps(ctx):
    """Slim grey straps between the belt and the stones of the thigh bands. They lie on the skin and move with it."""
    cast = ctx.bvh(ctx.bone_weight("pelvis", "thigh_l", "spine_01") > 0.3)
    y = np.linspace(0.962, 0.818, 15)
    x = lerp(0.0800, float(ctx.p("thigh_l")[0]) + 0.0215, smoothstep(0.962, 0.840, y))
    p, n = [], []
    for a, b in zip(x, y):
        hit = cast.tree.ray_cast([a, b, 0.4], [0, 0, -1])
        p.append(np.array(hit[0])), n.append(np.array(hit[1]))
    n = np.array(n) * np.sign(np.array(n)[:, 2:])
    # Taut: it bridges the hollows of the hip.
    p = np.array(p)
    for _ in range(12):
        p[1:-1, 2] = np.maximum(p[1:-1, 2], (p[:-2, 2] + p[2:, 2]) / 2)
    strap = sweep(p + n * 0.0012, n, [(-0.0036, 0.0), (-0.0036, 0.0020), (0.0036, 0.0020), (0.0036, 0.0)], rect=ctx.plain, uv=(0.5, 0.5), outline=0.5, cap=False)
    ctx.model.add_mirrored(strap.blend(ctx.nearest_weights(strap.v, ["pelvis", "thigh_l", "thigh_r"])))


# --- side cloths -----------------------------------------------------------------------------------

STRANDS = 4
SKIRT_BONES = 5

# Ribs of the left cloth from its leading edge, around the outside, to the slit behind the legs.
RIBS = [
    [(0.114, 0.965, 0.074), (0.150, 0.869, 0.050), (0.186, 0.770, 0.014), (0.246, 0.665, -0.050), (0.294, 0.575, -0.106), (0.326, 0.485, -0.148), (0.350, 0.385, -0.178), (0.366, 0.270, -0.196)],
    [(0.158, 0.965, 0.036), (0.198, 0.869, 0.006), (0.230, 0.780, -0.034), (0.284, 0.680, -0.108), (0.334, 0.595, -0.170), (0.364, 0.515, -0.214), (0.382, 0.430, -0.244), (0.392, 0.345, -0.262)],
    [(0.171, 0.970, -0.008), (0.206, 0.869, -0.040), (0.236, 0.780, -0.080), (0.292, 0.688, -0.154), (0.341, 0.612, -0.216), (0.372, 0.545, -0.256), (0.390, 0.478, -0.284), (0.396, 0.412, -0.300)],
    [(0.175, 0.976, -0.026), (0.206, 0.869, -0.058), (0.236, 0.780, -0.102), (0.292, 0.692, -0.176), (0.338, 0.622, -0.236), (0.367, 0.565, -0.274), (0.382, 0.515, -0.300), (0.386, 0.470, -0.314)],
    [(0.140, 0.996, -0.078), (0.166, 0.880, -0.114), (0.192, 0.780, -0.152), (0.238, 0.695, -0.214), (0.282, 0.625, -0.264), (0.314, 0.575, -0.298), (0.334, 0.535, -0.320), (0.344, 0.500, -0.332)],
    [(0.085, 1.006, -0.100), (0.100, 0.885, -0.140), (0.116, 0.780, -0.166), (0.150, 0.695, -0.202), (0.186, 0.620, -0.236), (0.212, 0.560, -0.258), (0.230, 0.515, -0.270), (0.242, 0.478, -0.276)],
    [(0.045, 1.006, -0.104), (0.050, 0.885, -0.138), (0.058, 0.780, -0.152), (0.088, 0.695, -0.166), (0.118, 0.615, -0.184), (0.142, 0.550, -0.196), (0.160, 0.500, -0.204), (0.172, 0.460, -0.210)],
    [(0.0015, 1.004, -0.102), (0.0015, 0.900, -0.130), (0.0015, 0.815, -0.134), (0.0230, 0.720, -0.136), (0.0480, 0.635, -0.146), (0.0700, 0.565, -0.156), (0.0870, 0.505, -0.164), (0.0980, 0.455, -0.170)],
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

    def sprig(c, u, v, size, lean=0.0):
        """Embroidered twig: a stem with three pairs of straight leaves, `size` tall, standing at (u, v)."""
        up = np.array([np.sin(lean), np.cos(lean)])
        side = np.array([up[1], -up[0]])
        # The hem is wider than the cloth on average.
        at = lambda a, b: np.array([c.w * u, c.h * v]) + (side * a + up * b) * size * [0.68, 1.0]
        c.gold([at(0, 0), at(0, 1.0)], 0.0042, (0.1, 0.3), bead=0)
        for b, reach in ((0.10, 0.46), (0.36, 0.40), (0.60, 0.30)):
            for sg in (-1, 1):
                c.gold([at(0, b), at(sg * reach, b + reach * 0.85)], 0.0040, (0.0, 0.4), bead=0)

    def paint_outer(c):
        c.layer("blue").fill(1.0)
        k = Ink(c, outer, lambda p: p[..., [2, 1]], ink="groove", where=lambda u, q: u < 0.46)
        k.edge("left bot right", 0.0125, "gold", bead=0)
        for u, v0, size, lean in ((0.085, 0.10, 0.075, 0.35), (0.430, 0.10, 0.060, 0.0), (0.905, 0.10, 0.075, 0.12)):
            sprig(c, u, v0, size, lean)
        k = Ink(c, outer, lambda p: p[..., [2, 1]], ink="groove", where=lambda u, q: u < 0.46)
        for s, wd in (([(835, 1015), (960, 1180), (1090, 1310), (1210, 1440), (1320, 1580), (1440, 1760)], 0.0014), ([(1115, 1185), (1150, 1310), (1205, 1435)], 0.0011), ([(1120, 930), (1140, 1040), (1175, 1170)], 0.0013), ([(1235, 1165), (1270, 1250), (1315, 1340)], 0.0013)):
            k.line(S(s), wd, (0.15, 0.3), 0.8)
        for q, y0, y1 in ((0.56, 0.12, 0.80), (0.70, 0.10, 0.62), (0.84, 0.14, 0.78)):
            c.stroke([(c.w * q, c.h * y1), (c.w * (q + 0.012), c.h * (y0 + y1) / 2), (c.w * (q - 0.004), c.h * y0)], 0.0018, "groove", 0, (0.3, 0.3), 0.6)

    def paint_inner(c):
        c.layer("blue_deep").fill(1.0)
        c.stroke([(0, 0), (0, c.h)], 0.0110, "gold", 0)
        c.stroke([(0, 0), (c.w, 0)], 0.0110, "gold", 0)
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
