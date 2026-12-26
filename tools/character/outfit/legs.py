"""Stockings, thigh bands and plates, knee guards, greaves and sabatons (left leg, mirrored)."""

import numpy as np

from kit.geo import Part, box, curve, frame_at, frame_plate, grid_tris, join, lerp, smoothstep, unit
from kit.ornament import diamond_mount, wing
from kit.plate import Plate, Surf
from .tracing import FRONT_LEGS, SIDE_LEGS, Column, Ink

D = np.radians
TAU = 2 * np.pi

# Silhouettes of the armoured leg on the sheet: height, inner and outer x in front, front and back z in profile.
LEG = np.array([
    (0.150, 0.1090, 0.1852, 0.0180, -0.0745), (0.180, 0.1112, 0.1838, 0.0136, -0.0700), (0.200, 0.1145, 0.1793, 0.0099, -0.0663),
    (0.240, 0.1157, 0.1768, 0.0070, -0.0662), (0.280, 0.1112, 0.1802, 0.0095, -0.0731), (0.320, 0.1029, 0.1862, 0.0148, -0.0823),
    (0.360, 0.0926, 0.1924, 0.0207, -0.0898), (0.400, 0.0855, 0.1950, 0.0287, -0.0910), (0.440, 0.0822, 0.1915, 0.0375, -0.0830),
    (0.460, 0.0800, 0.1830, 0.0415, -0.0768), (0.480, 0.0755, 0.1735, 0.0460, -0.0699), (0.520, 0.0655, 0.1650, 0.0540, -0.0530),
    (0.560, 0.0600, 0.1630, 0.0600, -0.0495), (0.600, 0.0535, 0.1650, 0.0680, -0.0500), (0.640, 0.0478, 0.1686, 0.0802, -0.0521),
    (0.660, 0.0450, 0.1712, 0.0866, -0.0535), (0.700, 0.0395, 0.1759, 0.0931, -0.0570), (0.740, 0.0340, 0.1812, 0.0955, -0.0620),
    (0.800, 0.0280, 0.1860, 0.0950, -0.0680)])


def leg_column(ctx, **kw):
    """Surface with those silhouettes, moved with the stance of the leg."""
    a, b, c = ctx.p("thigh_l"), ctx.p("calf_l"), ctx.p("foot_l")
    drawn = lambda y: 0.084 + (0.940 - y) * np.tan(D(4.5))
    shift = lambda y: np.interp(y, [c[1], b[1], a[1]], [c[0], b[0], a[0]]) - drawn(y)
    return Column(*LEG.T, shift=shift, **kw)


def build(ctx):
    out = []
    leg = ctx.leg
    T = leg.t_of
    col = leg_column(ctx)
    # The plate gives way where the thigh is fuller than drawn.
    col.keep_outside(leg, 0.60, 0.82, lambda y: lerp(-0.020, 0.0060, smoothstep(0.595, 0.640, y)))

    # Soft pieces above the knee copy the skin below them, which also follows the hip.
    soft_bones = ["pelvis", "thigh_l", "calf_l"]

    def worn(part):
        return part.blend(ctx.nearest_weights(part.v, soft_bones))

    def pinned(part, at):
        """Rigid jewellery that rides on one point of the skin."""
        return part.blend({b: float(x[0]) for b, x in ctx.nearest_weights(np.asarray(at, float)[None], soft_bones).items()})

    # --- stocking ------------------------------------------------------------------------------
    inner = leg_column(ctx).keep_outside(leg, 0.60, 0.82, lambda y: np.full(np.shape(y), 0.0016))

    def hose(y, th, off=0.0):
        """Skin-tight at the thigh, under the plates further down."""
        y, th = np.broadcast_arrays(np.asarray(y, float), np.asarray(th, float))
        cx, cz = inner.centre(y)
        k = smoothstep(0.638, 0.672, y)
        r = lerp(Column.radius(inner_plain, y, th) - 0.0035, inner.floor(np.maximum(y, 0.60), th), k) + off
        return np.stack([cx + r * np.sin(th), y, cz + r * np.cos(th)], -1)

    inner_plain = leg_column(ctx)
    ang = lambda u: (np.asarray(u, float) - 0.5) * TAU
    lace = lambda u: 0.7205 + 0.020 * np.cos(ang(u) - D(10)) + 0.007 * np.sin(ang(u)) + 0.0085 * np.abs(np.sin(6 * ang(u))) ** 0.8
    vs = [0.0, 0.18, 0.38, 0.58, 0.74, 0.86, 0.95, 1.0]
    st = Plate(hose, lace, 0.445, off=lambda u, v: 0.0002 + 0.0014 * smoothstep(0.90, 0.97, v), us=np.linspace(0, 1, 12 * 5 + 1), vs=vs)
    out.append(worn(st.solid(0.0015, ctx.black, back=False, angle=80, mat="cloth_black")))

    # --- thigh band ----------------------------------------------------------------------------
    y0 = lambda u: 0.7820 + 0.0056 * np.sin(ang(u))
    strap = Plate(leg, lambda u: T(y0(u) + 0.0122), lambda u: T(y0(u) - 0.0122), off=0.0042, nu=30, nv=1)
    out.append(worn(strap.solid(0.003, ctx.leather, back=False, mat="cloth_black")))
    c = 0.5 + D(5) / TAU
    big = diamond_mount(0.0400, 0.0660, 0.0045, rim=0.74, gold=ctx.gold, silver=ctx.plain)
    small = [frame_plate(np.array([(0.0085, 0), (0, 0.0165), (-0.0085, 0), (0, -0.0165)]), 0.50, 0.0030, thick=0.003, rect=ctx.gold)]
    for d in big:
        out.append(pinned(strap.stud(d, c, 0.5, 0.0042), strap.at(c, 0.5)))
    for s in (-1, 1):
        for d in small:
            out.append(pinned(strap.stud(d, c + s * 0.047, 0.5, 0.0012), strap.at(c + s * 0.047, 0.5)))
    drop = Part(np.array([[-0.0085, 0.004, 0.0015], [0.0085, 0.004, 0.0015], [0, -0.0165, 0.0015], [0, 0.0, 0.0050]]),
                [[0, 3, 1][::-1], [0, 2, 3], [3, 2, 1]], rect=ctx.gold, angle=10)
    drop.v[:, 1] -= 0.0275
    out.append(pinned(strap.stud(drop, c, 0.5, 0.0005), strap.at(c, 0.5)))

    # --- thigh plate ---------------------------------------------------------------------------
    R = 0.060
    flat = col.unrolled(R)
    G = lambda p: col.front(FRONT_LEGS(p), R)
    P = lambda p: np.column_stack([D(np.asarray(p, float)[:, 0]) * R, np.asarray(p, float)[:, 1]])

    thigh_top = lambda u: 0.7090 + 0.0580 * np.sin(ang(u)) - 0.0110 * np.cos(ang(u)) + 0.0090 * np.clip(-np.sin(2 * ang(u)), 0, 1) * (np.cos(ang(u)) > 0)
    th = Plate(col, thigh_top, 0.548, off=lambda u, v: 0.0015 * smoothstep(0.8, 1.0, v), nu=32, vs=[0, 0.3, 0.55, 0.8, 1.0])

    def paint_thigh(c):
        k = Ink(c, th, flat)
        k.edge("top", 0.0056)
        # Lines as (angle around the leg, height): two arches that meet in a point in front.
        k.gold(P([(172, 0.7110), (130, 0.7135), (100, 0.7125), (78, 0.7085), (58, 0.7010), (42, 0.6890), (30, 0.6755), (19, 0.6590), (10, 0.6430), (4, 0.6270)]), [0.0044] * 5 + [0.0048, 0.0050, 0.0038, 0.0012], (0.05, 0.1))
        k.gold(P([(8, 0.6380), (2, 0.6530), (-5, 0.6665), (-14, 0.6750), (-27, 0.6765), (-43, 0.6685), (-60, 0.6550), (-76, 0.6430), (-90, 0.6380), (-120, 0.6400), (-172, 0.6560)]), 0.0042, (0.06, 0.05))
        for q in ([(82, 0.7160), (76, 0.7320), (64, 0.7385), (55, 0.7300), (58, 0.7185), (66, 0.7215)], [(40, 0.6930), (38, 0.7080), (29, 0.7130), (20, 0.7030), (23, 0.6910), (31, 0.6935)],
                  [(120, 0.7200), (114, 0.7350), (102, 0.7410), (93, 0.7330), (97, 0.7225), (105, 0.7255)], [(158, 0.7180), (152, 0.7310), (140, 0.7350), (132, 0.7275), (136, 0.7190)]):
            k.gold(P(q), 0.0026)
        for q in ([(50, 0.7060), (47, 0.7200), (50, 0.7330)], [(88, 0.7180), (87, 0.7320), (92, 0.7470)], [(14, 0.6700), (11, 0.6830), (15, 0.6960)], [(-62, 0.6440), (-46, 0.6480), (-32, 0.6590)]):
            k.gold(P(q), 0.0022, (0.1, 0.4))
        k.dot(P([(-31, 0.6600)]), 0.0022)

    out.append(th.solid(0.0040, ctx.armor.rect("thigh", *th.size(), paint_thigh), back=False).rigid("thigh_l"))

    # --- knee ----------------------------------------------------------------------------------
    def vee(mid, inner_y, outer_y, half, power=1.0):
        """Border that is a straight chevron seen from the front."""
        def f(u):
            a = D((np.asarray(u, float) - 0.5) * 2 * half)
            k = (np.abs(np.sin(a)) / np.sin(D(half))) ** power
            return mid + (np.where(a > 0, outer_y, inner_y) - mid) * k
        return f

    corner = lambda u: np.abs(2 * np.asarray(u, float) - 1) ** 7
    peak = lambda u, p=1.0: 1 - np.abs(2 * np.asarray(u, float) - 1) ** p
    us = 0.5 + 0.5 * np.array([-1, -0.9, -0.8, -0.7, -0.6, -0.5, -0.4, -0.3, -0.2, -0.1, 0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1])

    def paint_chevron(c, plate, sides, layer="silver_edge", width=0.0034):
        k = Ink(c, plate, flat)
        k.edge(sides, width, layer)
        k.line([(0, 0.40), (0, 0.65)], 0.0011, (0, 0))

    upper = Plate(col, vee(0.6273, 0.5643, 0.5829, 82), vee(0.588, 0.536, 0.549, 82), D(-82), D(82), lambda u, v: 0.0035 + 0.0085 * peak(u) + 0.0050 * peak(u) * v + 0.0010 * v + 0.0055 * corner(u) * v, us=us, nv=2)
    out.append(upper.solid(0.003, ctx.armor.rect("knee_upper", *upper.size(), lambda c: paint_chevron(c, upper, "top left right")), angle=25).blend({"thigh_l": 0.72, "calf_l": 0.28}))

    y_top, y_bot = vee(0.5997, 0.5390, 0.5458, 86, 1.25), vee(0.4633, 0.4953, 0.5021, 86)
    y_mid = vee(0.5155, 0.5285, 0.5290, 86, 1.6)
    MID = 0.42

    def guard_surface(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        lo, hi = np.clip(v / MID, 0, 1), np.clip((v - MID) / (1 - MID), 0, 1)
        y = np.where(v < MID, lerp(y_bot(u), y_mid(u), lo), lerp(y_mid(u), y_top(u), hi))
        ridge = 0.0045 + 0.0340 * peak(u, 1.25) + 0.0050 * corner(u)
        off = np.where(v < MID, lerp(0.0045 + 0.0060 * peak(u), ridge, lo), lerp(ridge, 0.0055 + 0.0105 * peak(u, 1.6), hi))
        return col(y, D((u - 0.5) * 2 * 86), off)

    guard = Surf(guard_surface, us=us, vs=[0, 0.21, MID, 0.56, 0.72, 0.87, 1.0])

    def paint_guard(c):
        k = Ink(c, guard, flat)
        k.edge("top", 0.0036)
        k.edge("bot", 0.0032, "silver_edge")
        k.line(G([(912, 446), (1000, 476), (1080, 489), (1160, 476), (1250, 444)]), 0.0011, (0.05, 0.05))
        k.line(G([(1082, 500), (1092, 612)]), 0.0011, (0.0, 0.4))
        for s in ([(1022, 298), (1056, 326), (1070, 356), (1076, 398)], [(1138, 294), (1100, 324), (1084, 356), (1076, 398)]):
            k.gold(G(s), [0.0022, 0.0036, 0.0038, 0.0014], (0.0, 0.1))
        k.gold(G([(1072, 262), (1072, 300), (1076, 335)]), 0.0018, (0.1, 0.5))
        k.gold(G([(968, 366), (992, 376), (1000, 396), (988, 414)]), [0.0024, 0.0036, 0.0030, 0.0012], (0.1, 0.2))
        k.gold(G([(1178, 352), (1156, 364), (1150, 386), (1162, 406)]), [0.0024, 0.0036, 0.0030, 0.0012], (0.1, 0.2))
        k.gold(G([(950, 500), (980, 492), (1010, 516), (1018, 548), (1000, 560), (984, 540)]), 0.0028)
        k.gold(G([(1232, 482), (1200, 486), (1176, 512), (1178, 546), (1200, 548), (1212, 524)]), 0.0028)

    half = {"thigh_l": 0.5, "calf_l": 0.5}
    out.append(guard.solid(0.003, ctx.armor.rect("knee_guard", *guard.size(), paint_guard), angle=30).blend(half))

    lower = Plate(col, vee(0.4680, 0.4960, 0.5060, 100), vee(0.4220, 0.4690, 0.4790, 100), lambda v: D(-104 + 9 * v), lambda v: D(110 - 14 * v),
                  lambda u, v: 0.0035 + 0.0070 * (1 - v) + 0.0025 * peak(u) + 0.0040 * corner(u) * (1 - v), us=us, nv=2)
    out.append(lower.solid(0.003, ctx.armor.rect("knee_lower", *lower.size(), lambda c: paint_chevron(c, lower, "bot left right")), angle=25).blend({"thigh_l": 0.22, "calf_l": 0.78}))

    # Strap behind the knee and the wing on its outer side.
    kb = Plate(col, 0.532, 0.516, D(82), D(278), 0.0005, 12, 1)
    out.append(kb.solid(0.002, ctx.leather, back=False, mat="cloth_black").blend(half))
    feather = ctx.armor.rect("leg_feather", 0.11, 0.036, _paint_feather)
    pivot = col(0.5290, D(84), 0.0085)
    n = unit([1.0, 0.0, 0.10])
    fan = [(6, 0.060, 0.030, 0.02), (34, 0.082, 0.036, -0.06), (62, 0.120, 0.046, -0.13)]
    away = np.array([0.34, 0, -1.0])
    out += [f.blend(half) for f in wing(fan, pivot, away, (0.16, 1, 0), (1, 0, 0.40), rect=feather, nseg=7, curl=0.06)]
    out += [f.blend(half) for f in wing([(-46, 0.092, 0.038, 0.18)], pivot + n * 0.0050, away, (-0.20, 1, 0), (1, 0, 0.40), rect=feather, nseg=7, curl=0.06)]
    out.append(_disc(pivot + n * 0.0085, n, 0.0062, 0.0030, ctx.gold, 8).blend(half))

    # --- greave --------------------------------------------------------------------------------
    around = lambda *ys: (lambda u: curve(np.radians([-180, -120, -90, -45, 0, 45, 90, 120, 180]), ys)(ang(u)))
    g_top = around(0.462, 0.468, 0.468, 0.458, 0.450, 0.460, 0.474, 0.474, 0.462)
    g_bot = around(0.166, 0.146, 0.150, 0.1645, 0.1870, 0.1645, 0.150, 0.146, 0.166)
    ga = np.r_[np.linspace(-180, -45, 8)[:-1], np.linspace(-45, 45, 11), np.linspace(45, 180, 8)[1:]]
    greave = Plate(col, g_top, g_bot, off=lambda u, v: 0.0018 * np.clip(1 - np.abs(ang(u)) / 0.5, 0, 1) + 0.0015 * smoothstep(0.05, 0.0, v),
                   us=ga / 360 + 0.5, vs=[0, 0.05, 0.13, 0.22, 0.32, 0.42, 0.52, 0.62, 0.72, 0.82, 0.91, 1.0])

    def paint_greave(c):
        k = Ink(c, greave, flat)
        k.edge("bot", 0.0036, "silver_edge")
        k.line(G([(1160, 1112), (1166, 1250), (1175, 1440)]), 0.0011, (0, 0))
        k.gold(P([(178, 0.4040), (150, 0.4130), (122, 0.4250), (100, 0.4275), (82, 0.4235), (64, 0.4165), (50, 0.4040), (36, 0.3840), (25, 0.3640), (14, 0.3400), (6, 0.3200), (0, 0.3030)]), [0.0056, 0.0062, 0.0064, 0.0062, 0.0058, 0.0050, 0.0040, 0.0014], (0.02, 0.04))
        k.gold(P([(-178, 0.4040), (-150, 0.4100), (-122, 0.4180), (-98, 0.4180), (-78, 0.4130), (-60, 0.4030), (-44, 0.3880), (-31, 0.3680), (-20, 0.3460), (-9, 0.3230), (0, 0.3030)]), [0.0056, 0.0060, 0.0062, 0.0060, 0.0056, 0.0050, 0.0040, 0.0014], (0.02, 0.04))
        # Stepped point under the knee.
        k.gold(G([(1026, 668), (1052, 680), (1063, 702), (1058, 732), (1045, 758)]), 0.0030, (0, 0))
        k.gold(G([(1230, 652), (1200, 676), (1186, 702), (1190, 728), (1204, 750)]), 0.0030, (0, 0))
        k.gold(G([(1045, 756), (1146, 892)]), 0.0032, (0, 0.1))
        k.gold(G([(1204, 748), (1146, 892)]), 0.0032, (0, 0.1))
        k.gold(G([(1143, 760), (1146, 884)]), 0.0018, (0.2, 0.0))
        for q in ([(56, 0.4560), (66, 0.4640), (80, 0.4650), (90, 0.4570), (92, 0.4460)], [(93, 0.4370), (98, 0.4320), (108, 0.4330)], [(-84, 0.4580), (-76, 0.4500), (-79, 0.4400), (-74, 0.4320), (-80, 0.4240)]):
            k.gold(P(q), 0.0032, (0.12, 0.2))
        k.dot(P([(92, 0.4415)]), 0.0044)

    out.append(greave.solid(0.003, ctx.armor.rect("greave", *greave.size(), paint_greave), back=False, angle=30).rigid("calf_l"))

    out += _foot(ctx, feather)
    ctx.model.add_mirrored(*out)


def _paint_feather(c):
    """Clean feather: ink along the borders and a fine quill."""
    m = c.h / 2
    c.layer("silver_edge").fill(0.45)
    for y in (0.0, c.h):
        for layer in ("dark", "ink"):
            c.stroke([(0, y), (c.w, y)], 0.0030, layer, 0, strength=0.85)
    for layer in ("dark", "ink"):
        c.stroke([(0.0, m), (c.w * 0.72, m)], 0.0011, layer, 0, (0.0, 0.6), 0.7)
        for x, s in ((0.22, 1), (0.40, -1)):
            c.stroke([(c.w * x, m + s * c.h * 0.12), (c.w * (x + 0.24), m + s * c.h * 0.34)], 0.0009, layer, 0, (0.3, 0.5), 0.6)


def _disc(center, normal, r, h, rect, k=12):
    a = np.linspace(0, TAU, k, endpoint=False)
    o = np.column_stack([np.cos(a), np.sin(a)]) * r
    p = join([frame_plate(o, 0.62, h, thick=0.002, rect=rect), _cap(o * 0.64, h * 0.6, rect)])
    return p.moved(frame_at(None, normal), np.asarray(center))


def _cap(o, z, rect):
    m = len(o)
    v = np.vstack([np.column_stack([o, np.full(m, z)]), [[0, 0, z * 1.5]]])
    return Part(v, [[i, (i + 1) % m, m] for i in range(m)], rect=rect, angle=60)


# Sabaton from heel to toe: z, top, bottom, height of the widest line and half width.
SHOE = np.array([
    (-0.090, 0.090, 0.070, 0.080, 0.0080), (-0.086, 0.107, 0.068, 0.085, 0.0180), (-0.070, 0.126, 0.0645, 0.088, 0.0285), (-0.040, 0.134, 0.0600, 0.085, 0.0325),
    (-0.005, 0.130, 0.0440, 0.072, 0.0345), (0.030, 0.110, 0.0080, 0.045, 0.0395), (0.058, 0.0815, 0.0050, 0.033, 0.0460), (0.082, 0.0625, 0.0045, 0.029, 0.0500),
    (0.106, 0.0480, 0.0045, 0.024, 0.0440), (0.127, 0.0335, 0.0050, 0.018, 0.0290), (0.140, 0.0225, 0.0060, 0.014, 0.0145), (0.147, 0.0130, 0.0070, 0.010, 0.0012)])


class Shoe:
    """Lofted shoe: `t` runs from heel to toe, `th` around the foot with zero upwards."""

    def __init__(self, x0):
        z = SHOE[:, 0]
        self.x0, self.z0, self.z1 = x0, z[0], z[-1]
        self.top, self.bot, self.mid, self.half = (curve(z, SHOE[:, k]) for k in (1, 2, 3, 4))

    def t(self, z):
        return (np.asarray(z, float) - self.z0) / (self.z1 - self.z0)

    def __call__(self, t, th, off=0.0):
        t, th = np.broadcast_arrays(np.clip(np.asarray(t, float), 0, 1), np.asarray(th, float))
        z = self.z0 + (self.z1 - self.z0) * t
        c, s = np.cos(th), np.sin(th)
        m = self.mid(z)
        h = np.where(c > 0, self.top(z) - m, m - self.bot(z))
        p = np.where(c > 0, 1.38, 2.8)
        r = ((np.abs(s) / self.half(z)) ** p + (np.abs(c) / h) ** p) ** (-1 / p) + off
        return np.stack([self.x0 + r * s, m + r * c, z], -1)


def _foot(ctx, feather):
    """Heeled sabaton: overlapping lames with a central ridge, a block heel and a winged ankle cuff."""
    out = []
    x0 = ctx.p("foot_l")[0]
    shoe = Shoe(x0)
    zt = shoe.t

    def foot_weights(p):
        k = smoothstep(0.045, 0.085, p.v[:, 2])
        return p.blend({"foot_l": 1 - k, "ball_l": k})

    profile = lambda p: p[..., [2, 1]]
    base = Plate(shoe, zt(0.082), 0.0, D(180), D(-180), 0.0, nu=20, vs=zt(np.array([-0.090, -0.086, -0.074, -0.056, -0.036, -0.012, 0.012, 0.030, 0.045, 0.060, 0.082])) / zt(0.082))

    def paint_shoe(c):
        k = Ink(c, base, profile)
        for s in ([(778, 1700), (778, 1790), (770, 1850)], [(655, 1800), (668, 1850), (682, 1890)], [(585, 1870), (625, 1845), (665, 1828)]):
            k.line(SIDE_LEGS(s), 0.0013, (0, 0))

    out.append(foot_weights(base.solid(0.001, ctx.armor.rect("shoe", *base.size(), paint_shoe, res=0.5), back=False, angle=50)))

    ridge = lambda u: np.clip(1 - np.abs(2 * u - 1) * 1.7, 0, 1)
    half = np.array([0, 0.10, 0.22, 0.36, 0.50, 0.64, 90 / 114, 0.90, 1])  # one knot on the welt
    us = 0.5 + 0.5 * np.r_[-half[:0:-1], half]
    back = lambda z, by, e=1.05: (lambda u: zt(z - by * np.abs(2 * np.asarray(u, float) - 1) ** e))

    def paint_lame(c, plate):
        k = Ink(c, plate, lambda p: np.stack([p[..., 0] - x0, p[..., 2]], -1))
        k.edge("bot", 0.0022, "silver_edge", line=0.0010)
        k.line([(0, 0.0), (0, 0.16)], 0.0011, (0, 0))

    lame = Plate(shoe, back(0.096, 0.046), back(0.0582, 0.052), D(114), D(-114), lambda u, v: 0.0022 + 0.0022 * ridge(u) * (1 - v), us=us, nv=2)
    out.append(foot_weights(lame.solid(0.0022, ctx.armor.rect("lame", *lame.size(), lambda c: paint_lame(c, lame)), back=False, angle=80)))
    toe = Plate(shoe, 1.0, back(0.0825, 0.050), D(114), D(-114), lambda u, v: 0.0046 * (1 - 0.85 * v) + 0.0030 * ridge(u) * (1 - v) ** 0.6, us=us, vs=[0, 0.2, 0.4, 0.58, 0.74, 0.88, 1.0])
    out.append(foot_weights(toe.solid(0.0024, ctx.armor.rect("toe", *toe.size(), lambda c: paint_lame(c, toe)), back=False, angle=80)))

    # Sole following the shoe up to the heel.
    cz = np.array([-0.034, -0.012, 0.006, 0.022, 0.040, 0.062, 0.084, 0.106, 0.127, 0.140, 0.1485])
    zz = np.minimum(cz, 0.147)
    flat = smoothstep(0.0, 0.03, cz)
    hi = lerp(shoe.bot(zz) + 0.0040, 0.0115, flat)
    lo = np.maximum(lerp(shoe.bot(zz) - 0.0040, 0.0, flat), 0.0065 * smoothstep(0.095, 0.150, cz))
    wd = lerp(shoe.half(zz) * 0.86, shoe.half(zz) * 0.93 + 0.0016, flat)
    ring = np.stack([np.column_stack([x0 + sx * wd, y, cz]) for sx, y in ((-1, hi), (1, hi), (1, lo), (-1, lo), (-1, hi))], 1)
    out.append(foot_weights(Part(ring.reshape(-1, 3), grid_tris(len(cz), 5, False), rect=ctx.plain, angle=30)))
    heel = box([[x0 - 0.0150, 0, -0.0705], [x0 + 0.0150, 0, -0.0320]], [[x0 - 0.0270, 0.0745, -0.0900], [x0 + 0.0270, 0.0585, -0.0290]])
    heel.rect = ctx.plain
    out.append(heel.rigid("foot_l"))

    # Black sleeve between the greave and the shoe.
    dx = leg_column(ctx).shift(0.15)
    y = np.array([0.095, 0.120, 0.150, 0.180, 0.215])
    tube = Column(y, 0.1474 - np.array([0.031, 0.031, 0.031, 0.031, 0.029]) + dx, 0.1474 + np.array([0.031, 0.031, 0.031, 0.031, 0.029]) + dx, [0.032, 0.027, 0.014, 0.0075, 0.0040], [-0.076, -0.072, -0.068, -0.064, -0.061])
    p = Plate(tube, 0.215, 0.095, off=0.0, nu=18, nv=4).solid(0.001, ctx.black, back=False, mat="cloth_black", angle=80)
    k = smoothstep(0.115, 0.155, p.v[:, 1])
    out.append(p.blend({"calf_l": k, "foot_l": 1 - k}))

    # Chevron cuff leaning over the instep: half sections (side, height, depth) of both borders.
    at = [0, 0.30, 0.60, 0.82, 1.0]
    upper = curve(at, [(0.0, 0.1720, 0.0285), (0.022, 0.1605, 0.0195), (0.0400, 0.1465, 0.0010), (0.0435, 0.1355, -0.0150), (0.0370, 0.1215, -0.0360)])
    lower = curve(at, [(0.0, 0.1170, 0.0510), (0.022, 0.1065, 0.0440), (0.0405, 0.0930, 0.0230), (0.0445, 0.0840, 0.0070), (0.0410, 0.0725, -0.0095)])
    cx = x0 + 0.0015

    def cuff_surface(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        s = 2 * u - 1
        q = lerp(lower(np.abs(s)), upper(np.abs(s)), v[..., None])
        bow = 0.0022 * (2 * v - 1) ** 2
        return np.stack([cx + np.sign(s) * (q[..., 0] + bow * np.abs(s)), q[..., 1], q[..., 2] + bow * (1 - np.abs(s))], -1)

    cuff = Surf(cuff_surface, us=0.5 + 0.5 * np.array([-1, -0.82, -0.6, -0.3, 0, 0.3, 0.6, 0.82, 1]), vs=[0, 0.12, 0.5, 0.88, 1.0])

    def paint_cuff(c):
        k = Ink(c, cuff, profile)
        k.edge("top bot left right", 0.0034, "silver_edge")
        a = np.linspace(0, TAU, 25)
        o = SIDE_LEGS([(672, 1682)])[0]
        k.stroke(o + np.column_stack([np.cos(a), np.sin(a)]) * 0.0050, 0.0013, "dark ink")
        k.line(SIDE_LEGS([(692, 1735), (684, 1762), (668, 1770)]), 0.0011)
        k = Ink(c, cuff, lambda p: p[..., :2])
        k.line([(cx, 0.09), (cx, 0.18)], 0.0011, (0, 0))

    out.append(cuff.solid(0.003, ctx.armor.rect("ankle_cuff", *cuff.size(), paint_cuff), angle=24).rigid("foot_l"))

    for sgn in (1, -1):
        root = np.array([cx + sgn * 0.0400, 0.1110, -0.0410])
        nrm = unit([sgn * 1.0, 0.0, 0.42])
        fan = [(14, 0.057, 0.022, 0.05), (29, 0.079, 0.024, 0.06), (40, 0.103, 0.026, 0.07), (49, 0.137, 0.032, 0.06)]
        out += [f.rigid("foot_l") for f in wing(fan, root, (sgn * 0.26, 0.0, -1.0), (sgn * 0.08, 1, 0), nrm, rect=feather, curl=0.06, nseg=7)]
        out.append(_disc(root + nrm * 0.0062, unit([sgn * 1.0, 0.0, 0.15]), 0.0165, 0.0036, ctx.plain, 14).rigid("foot_l"))
    return out
