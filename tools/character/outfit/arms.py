"""Pauldrons, arm bands, elbow cops, vambraces and articulated gauntlets (left arm, mirrored).

Outlines come from the front sheet in metres. The arm of the skeleton hangs a little further out than the drawn one,
so the pieces that follow the arm keep the heights of the sheet and are placed around the bone."""

import numpy as np

from kit.geo import Part, catmull, clip_mesh, curve, decimate, lerp, smoothstep, unit
from kit.ink import Ink, spiral_on
from kit.ornament import diamond_mount
from kit.paint import spiral
from kit.plate import Plate, Surf, key, poly

from . import skin
from .skin import _normals
from .torso import closed_solid, rows

D = np.radians


def build(ctx):
    out = _pauldron(ctx) + _upper_arm(ctx) + _forearm(ctx) + _hand(ctx)
    ctx.model.add_mirrored(*out)


# Pauldron: meridians from the lower rim to the crease of the raised collar, front to outside, then back.
Z0 = -0.036
STATIONS = [0.0, 0.055, 0.10, 0.145, 0.205, 0.285, 0.385, 0.5]
HEIGHTS = [0.0, 0.12, 0.38, 0.65, 0.87, 1.0]
FRONT = np.array([
    [(0.0985, 1.3410, 0.070), (0.1000, 1.3430, 0.0695), (0.1025, 1.3460, 0.068), (0.1050, 1.3490, 0.0665), (0.1070, 1.3510, 0.065), (0.1080, 1.3520, 0.064)],
    [(0.1170, 1.3205, 0.0605), (0.1170, 1.3260, 0.0605), (0.1170, 1.3390, 0.059), (0.1175, 1.3530, 0.054), (0.1180, 1.3655, 0.0455), (0.1180, 1.3720, 0.040)],
    [(0.1270, 1.3235, 0.052), (0.1270, 1.3300, 0.052), (0.1275, 1.3450, 0.050), (0.1270, 1.3610, 0.044), (0.1245, 1.3755, 0.035), (0.1225, 1.3825, 0.029)],
    [(0.1405, 1.3140, 0.038), (0.1405, 1.3210, 0.039), (0.1405, 1.3390, 0.040), (0.1380, 1.3600, 0.036), (0.1320, 1.3810, 0.026), (0.1265, 1.3910, 0.018)],
    [(0.1425, 1.2885, 0.034), (0.1445, 1.3030, 0.0305), (0.1475, 1.3320, 0.034), (0.1445, 1.3630, 0.030), (0.1365, 1.3880, 0.018), (0.1300, 1.3980, 0.008)],
    [(0.1720, 1.2875, 0.030), (0.1710, 1.3030, 0.0235), (0.1700, 1.3320, 0.0255), (0.1640, 1.3650, 0.019), (0.1500, 1.3910, 0.006), (0.1335, 1.4040, -0.005)],
    [(0.2060, 1.2855, 0.010), (0.1950, 1.3030, 0.005), (0.1945, 1.3320, 0.006), (0.1865, 1.3660, 0.002), (0.1655, 1.3930, -0.008), (0.1355, 1.4075, -0.017)],
    [(0.2260, 1.2860, Z0), (0.2095, 1.3035, Z0), (0.2095, 1.3320, Z0), (0.2005, 1.3700, Z0), (0.1730, 1.3980, Z0), (0.1365, 1.4100, -0.034)],
])
# Free edge of the raised collar at the same stations; the tip is a sharp corner.
COLLAR = np.array([(0.0970, 1.3470, 0.070), (0.1040, 1.3720, 0.046), (0.1080, 1.3860, 0.034), (0.1110, 1.3975, 0.024), (0.1138, 1.4080, 0.014),
                   (0.1172, 1.4215, 0.000), (0.1197, 1.4325, -0.014), (0.1218, 1.4410, -0.030)])
COLLAR_BACK = np.array([(0.1218, 1.4410, -0.030), (0.1165, 1.4350, -0.046), (0.1090, 1.4245, -0.060), (0.1035, 1.4130, -0.069), (0.0990, 1.4010, -0.077),
                        (0.0975, 1.3880, -0.085), (0.0955, 1.3720, -0.093), (0.0960, 1.3470, -0.100)])


def _dome():
    back = FRONT[:-1][::-1].copy()
    back[..., 2] = 2 * Z0 - back[..., 2]
    # The back of the shoulder is flatter than its front.
    back[..., 2] = np.maximum(back[..., 2], np.interp(back[..., 0], [0.10, 0.14, 0.17], [-0.100, -0.104, -0.099])[...])
    net = np.concatenate([FRONT, back])
    us = np.r_[STATIONS, 1 - np.array(STATIONS[:-1])[::-1]]
    n = len(us)
    fine = curve(HEIGHTS, np.swapaxes(net, 0, 1).reshape(len(HEIGHTS), -1))(np.linspace(0, 1, 41)).reshape(41, n, 3)
    grid = curve(us, np.swapaxes(fine, 0, 1).reshape(n, -1))(np.linspace(0, 1, 241)).reshape(241, 41, 3)
    return grid, us


def _sampler(grid):
    nu, nv = grid.shape[:2]

    def f(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        x, y = np.clip(u, 0, 1) * (nu - 1), np.clip(v, 0, 1) * (nv - 1)
        i, j = np.clip(x.astype(int), 0, nu - 2), np.clip(y.astype(int), 0, nv - 2)
        a, b = (x - i)[..., None], (y - j)[..., None]
        return (grid[i, j] * (1 - a) + grid[i + 1, j] * a) * (1 - b) + (grid[i, j + 1] * (1 - a) + grid[i + 1, j + 1] * a) * b

    return f


def _pauldron(ctx):
    out = []
    grid, stations = _dome()
    dome = _sampler(grid)
    w = lambda p: p.blend({"clavicle_l": 0.55, "upperarm_l": 0.45})
    half = np.r_[0, 0.012, 0.035, 0.055, 0.078, 0.10, 0.122, 0.145, 0.160, 0.190, 0.205, 0.215, 0.245, 0.285, 0.320, 0.355, 0.390, 0.420, 0.450, 0.476, 0.5]
    us = np.r_[half, 1 - half[:-1][::-1]]
    pl = Surf(dome, us=us, vs=[0, 0.02, 0.06, 0.105, 0.135, 0.26, 0.38, 0.50, 0.62, 0.74, 0.86, 1.0])

    def paint(c):
        k = Ink(c, pl)
        k.rim("bot", 0.0026, line=0.0010)
        k.rim("left right", 0.0026, line=0.0010)
        k.shade("top", 0.004, 0.6)
        for F in ((0, 0, 1), (0, 0, -1)):
            # Rolled band above the lower rim.
            k.ink([(0.1480, 1.3035), (0.1750, 1.3045), (0.2060, 1.3050)], 0.0011, (0.1, 0), face=F)
            # The long scroll that follows the dome and curls in at the shoulder.
            k.gold(np.vstack([catmull([(0.1120, 1.3565), (0.1180, 1.3665), (0.1290, 1.3790), (0.1430, 1.3855), (0.1590, 1.3840), (0.1735, 1.3760), (0.1810, 1.3660)], 40),
                              spiral_on(0.1755, 1.3655, 0.0055, 0, 0.95, -1)]), 0.0022, (0.15, 0.12), face=F, smooth=False)
            k.gold([(0.1810, 1.3660), (0.1805, 1.3570), (0.1755, 1.3500), (0.1700, 1.3440)], 0.0020, (0.1, 0.1), face=F)
            # Two arches that end in drops.
            k.gold([(0.1330, 1.3370), (0.1400, 1.3455), (0.1500, 1.3490), (0.1610, 1.3465), (0.1690, 1.3385), (0.1720, 1.3270), (0.1712, 1.3130)], [0.0014, 0.0022, 0.0024, 0.0024, 0.0024, 0.0022, 0.0006], face=F)
            k.gold([(0.1405, 1.3300), (0.1470, 1.3370), (0.1560, 1.3370), (0.1630, 1.3300), (0.1660, 1.3200)], 0.0013, (0.2, 0.5), face=F)
            k.gold([(0.1700, 1.3440), (0.1790, 1.3515), (0.1885, 1.3530), (0.1960, 1.3470), (0.1985, 1.3360), (0.1965, 1.3140)], [0.0018, 0.0022, 0.0024, 0.0024, 0.0022, 0.0006], face=F)
            # Small curl over the arm hole.
            k.gold(np.vstack([catmull([(0.1330, 1.3370), (0.1385, 1.3445), (0.1390, 1.3515)], 14), spiral_on(0.1335, 1.3525, 0.0056, 0, 1.05, 1)]), 0.0018, (0.1, 0.1), face=F, smooth=False)

    out.append(w(pl.solid(0.0036, ctx.armor.rect("pauldron", *pl.size(), paint, 1.15), angle=100)))

    # Raised collar on the neck side: a flat strip that climbs from both corners to a pointed crest.
    st = np.array(STATIONS)
    fr, bk = curve(st, COLLAR), curve(1 - st[::-1], COLLAR_BACK)

    def flange(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        a = dome(u, np.ones_like(u))
        b = np.where((u <= 0.5)[..., None], fr(np.minimum(u, 0.5)), bk(np.maximum(u, 0.5)))
        v = v[..., None]
        return a + (b - a) * v + np.array([0.0035, 0.002, 0]) * np.sin(np.pi * u)[..., None] * np.sin(np.pi * v)

    def paint_flange(c):
        k = Ink(c, fl)
        k.rim("top", 0.0030, line=0.0010)
        k.rim("bot", 0.0008, "dark", 0.0)
        for F in ((0, 0, 1), (0, 0, -1)):
            k.ink([(0.1085, 1.3640), (0.1150, 1.3850), (0.1230, 1.4080)], 0.0008, face=F)

    uf = np.r_[0, 0.03, 0.055, 0.10, 0.145, 0.205, 0.285, 0.36, 0.43, 0.48, 0.5]
    fl = Surf(flange, us=np.r_[uf, 1 - uf[:-1][::-1]], vs=[0, 0.5, 0.93, 1.0])
    out.append(w(fl.solid(0.0030, ctx.armor.rect("flange", *fl.size(), paint_flange), angle=100)))

    # Aether stone on the outside of the shoulder.
    for d in diamond_mount(0.030, 0.042, 0.0030, rim=0.76, pinch=0.16, gold=ctx.gold, inner_ring=False):
        if d.mat == "metal_armor":
            d.angle = 100.0
        out.append(w(pl.stud(d, 0.5, 0.70, -0.0012)))

    # Three lames. Seen from the front their lower edges are level and end in a point outside.
    A, T = ctx.arm, ctx.arm.t_of

    def paint_lame(c):
        k = Ink(c, first)
        k.rim("bot left right", 0.0030, "silver_edge", 0.0010)
        k.shade("top", 0.010, 0.8)

    level = lambda y, th: T(y - 0.0185 * np.sin(th))
    first = rect = None
    for i, (y0, a, o, lip) in enumerate(((1.2620, 4, 0.0080, 0.0085), (1.2355, 7, 0.0066, 0.0080), (1.2095, 10, 0.0052, 0.0070))):
        l, r = (lambda v, a=a: D(a - 9 * np.asarray(v, float))), (lambda v, a=a: D(184 - a + 9 * np.asarray(v, float)))
        th = lambda u, a=a: D(a + (184 - 2 * a) * np.asarray(u, float))
        lm = Plate(A, lambda u, y0=y0: level(y0 + 0.036, th(u)), lambda u, y0=y0: level(y0, th(u)), l, r,
                   lambda u, v, o=o, lip=lip: o + 0.0030 * (1 - v) + lip * np.clip(1 - v / 0.34, 0, 1) ** 1.6 * (0.25 + 0.75 * np.sin(np.pi * np.clip(u, 0, 1)) ** 2), us=rows(15, 0.025, 0.025), vs=[0, 0.05, 0.18, 0.34, 0.66, 1.0])
        if first is None:
            first, rect = lm, ctx.armor.rect("arm_lame", *lm.size(), paint_lame)
        k = 0.12 * (2 - i) / 2
        out.append(lm.solid(0.0026, rect, angle=100).blend({"upperarm_l": 1 - k, "clavicle_l": k}))
    return out


def _upper_arm(ctx):
    A, T = ctx.arm, ctx.arm.t_of
    out = []

    def paint_lace(c):
        """Openwork of curls between two cords over a scalloped border."""
        n = 18
        for i in range(n):
            x, q = c.w * (i + 0.5) / n, c.w / n
            c.stroke(spiral(x, c.h * 0.52, c.h * 0.21, 200, 1.4, 1, 0.2), 0.0010, "lace", 0.0004)
            c.stroke(spiral(x + q / 2, c.h * 0.64, c.h * 0.10, 20, 1.1, -1, 0.3), 0.0008, "lace", 0.0003)
            c.stroke([(x - q / 2, c.h * 0.20), (x - q * 0.3, c.h * 0.08), (x + q * 0.3, c.h * 0.08), (x + q / 2, c.h * 0.20)], 0.0010, "lace", 0.0004)
        c.stroke([(0, c.h * 0.86), (c.w, c.h * 0.86)], 0.0011, "lace", 0.0004)

    n = 9
    us = np.linspace(0, 1, 4 * n + 1)
    lace = Plate(A, float(T(1.2270)), lambda u: T(1.2030 - 0.0060 * np.abs(np.sin(np.asarray(u) * np.pi * n)) ** 0.7), off=lambda u, v: 0.0030 + 0.0016 * (1 - v), us=us, nv=1)
    out.append(closed_solid(lace, 0.001, ctx.cloth.rect("lace", *lace.size(), paint_lace, 1.3), mat="cloth_black", angle=80).rigid("upperarm_l"))

    def paint_band(c):
        m = 14
        for i in range(m):
            x = c.w * (i + 0.5) / m
            c.stroke(spiral(x, c.h * 0.52, c.h * 0.24, 200, 1.4, 1 if i % 2 else -1, 0.2), 0.0010, "lace", 0.0004)
        c.stroke([(0, c.h * 0.94), (c.w, c.h * 0.94)], 0.0014, "lace", 0.0004)
        c.stroke([(0, c.h * 0.05), (c.w, c.h * 0.05)], 0.0016, "gold", 0.0004)

    band = Plate(A, float(T(1.2580)), float(T(1.2400)), off=0.0026, nu=20, nv=1)
    out.append(closed_solid(band, 0.0018, ctx.cloth.rect("arm_band", *band.size(), paint_band, 1.3), mat="cloth_black").rigid("upperarm_l"))
    return out


def _forearm(ctx):
    A, T = ctx.arm, ctx.arm.t_of
    ey = float(ctx.p("lowerarm_l")[1])
    out = []

    def bend(p, soft=0.03):
        k = smoothstep(ey - soft, ey + soft, p.v[:, 1])
        return p.blend({"upperarm_l": k, "lowerarm_l": 1 - k})

    def ring(y, th, r):
        """Point at an absolute distance `r` from the bone, at the height `y` of the bone axis."""
        t = T(y)
        return A(t, th, np.asarray(r) - A.radius(t, th))

    ang = lambda u: (np.asarray(u, float) - 0.5) * 2 * np.pi

    # Sleeve under the cop, with a torn lace top. The skin of the arm ends below it.
    low = getattr(skin, "ARM_LOW", None)
    us = np.linspace(0, 1, 33)
    jag = lambda u: 0.0095 * np.abs(np.sin(u * np.pi * 5 + 0.6)) ** 0.7 + 0.0025 * np.abs(np.sin(u * np.pi * 13))
    top = (lambda u: T(1.1470 + jag(u))) if low else (lambda u: T(1.172 + 0.008 * np.abs(np.sin(u * np.pi * 5 + 0.6)) - 0.004 * np.cos(ang(u))))
    sl = Plate(A, top, float(T(1.030)), off=lambda u, v: 0.0022 + 0.0065 * np.sin(np.pi * np.clip((v - 0.12) / 0.62, 0, 1)) ** 2, us=us, vs=np.r_[0, 0.14, 0.28, 0.42, 0.56, 0.70, 0.84, 0.95, 1.0])
    
    def paint_sleeve(c):
        # Folds at the bend of the elbow.
        for x, y0, y1, d in ((0.42, 0.34, 0.52, 0.03), (0.50, 0.30, 0.44, 0.05), (0.60, 0.36, 0.56, -0.04), (0.36, 0.44, 0.60, 0.03), (0.66, 0.46, 0.62, -0.03)):
            c.stroke(catmull([(c.w * x, c.h * y0), (c.w * (x + d), c.h * (y0 + y1) / 2), (c.w * (x + d * 0.4), c.h * y1)], 24), 0.0012, "seam", -0.0005, (0.3, 0.5), 0.8)
        c.stroke([(0, c.h * 0.985), (c.w, c.h * 0.985)], 0.0010, "seam", 0.0, strength=0.6)

    out.append(bend(closed_solid(sl, 0.0014, ctx.cloth.rect("sleeve", *sl.size(), paint_sleeve, 0.6), mat="cloth_black", angle=80)))

    # Elbow cop: a cup open above, arched over the inside of the elbow and drawn to a faceted point behind.
    def cop_top(th):
        return 1.1525 - 0.0170 * np.cos(th) + 0.004 * np.clip(-np.cos(th), 0, 1)

    def cop_bot(th):
        a = np.abs(np.degrees(th))
        arch = 1.0665 + 0.0415 * np.sqrt(np.clip(1 - (a / 80) ** 2, 0, 1))
        return np.where(a < 80, arch, np.interp(a, [80, 100, 130, 180], [1.0665, 1.0800, 1.0880, 1.0720]))

    mid = poly((-180, 0.0720), (-128, 0.0570), (-105, 0.0525), (-80, 0.0490), (-40, 0.0465), (0, 0.0465), (40, 0.0490), (75, 0.0570), (100, 0.0595), (128, 0.0590), (180, 0.0720))
    rim_r = key((-180, 0.0540), (-90, 0.0515), (0, 0.0480), (90, 0.0525), (180, 0.0540))
    end_r = key((-180, 0.0560), (-110, 0.0480), (-80, 0.0440), (0, 0.0455), (80, 0.0490), (110, 0.0510), (180, 0.0560))

    def cup(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        th = ang(u)
        d = np.degrees(th)
        neck = 0.45 * rim_r(d) + 0.55 * mid(d) - 0.0035
        r = np.select([v < 0.45, v < 0.80], [lerp(end_r(d), mid(d), v / 0.45), lerp(mid(d), neck, (v - 0.45) / 0.35)], lerp(neck, rim_r(d), ((v - 0.80) / 0.20) ** 1.5))
        return ring(cop_bot(th) + (cop_top(th) - cop_bot(th)) * v, th, r)

    deg = np.r_[0, 10, 22, 36, 50, 63, 72, 80, 92, 106, 124, 145, 164, 180] / 360.0
    cop = Surf(cup, us=np.r_[0.5 - deg[::-1], 0.5 + deg[1:]], vs=[0, 0.04, 0.24, 0.45, 0.64, 0.80, 0.90, 0.965, 1.0])

    def paint_cop(c):
        k = Ink(c, cop)
        k.rim("top", 0.0034, "silver_edge", 0.0010)
        k.rim("bot", 0.0036, "silver_edge", 0.0010)
        for a, b, q in ((52, 60, 78), (-55, -60, -78)):
            v = np.linspace(0.06, 0.94, 24)
            th = np.interp(v, [0, 0.45, 1], [q, b, a])
            k.gold(cop.at(0.5 + th / 360, v), 0.0017, (0.05, 0.05), smooth=False)
        for a in (128, -128):
            v = np.linspace(0.0, 1.0, 24)
            th = a + 26 * np.sign(a) * np.abs(v - 0.45) * -1
            k.ink(cop.at((0.5 + th / 360) % 1.0, v), 0.0010, (0, 0), smooth=False)
        # Ridges that meet at the point of the elbow.
        for u in (0.0, 1.0):
            e = abs(u - 0.142)
            k.ink(cop.at(np.linspace(u, e, 20), np.full(20, 0.45)), 0.0011, (0, 0), smooth=False)
        k.ink(cop.at(np.zeros(24), np.linspace(0.06, 0.94, 24)), 0.0010, (0, 0), smooth=False)

    out.append(closed_solid(cop, 0.0030, ctx.armor.rect("elbow_cop", *cop.size(), paint_cop), back=True).blend({"upperarm_l": 0.5, "lowerarm_l": 0.5}))

    # Vambrace: a tapering tube with a raised rim, a strap and a flared cuff.
    tube_r = key((0.921, 0.0330), (0.930, 0.0302), (0.945, 0.0292), (0.966, 0.0308), (1.000, 0.0345), (1.033, 0.0392), (1.062, 0.0428), (1.075, 0.0440))

    def tube(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        th = ang(u)
        y = 0.9215 + (1.0735 - 0.0200 * np.clip(np.cos(th), 0, 1) ** 1.5 - 0.9215) * v
        return ring(y, th, tube_r(y) * (1 - 0.05 * np.cos(th) ** 2))

    tb = Surf(tube, us=np.linspace(0, 1, 25), vs=[0, 0.02, 0.07, 0.13, 0.30, 0.55, 0.80, 0.95, 0.985, 1.0])

    def paint_tube(c):
        k = Ink(c, tb)
        k.rim("top", 0.0030, "silver_edge", 0.0010)
        k.rim("bot", 0.0026, line=0.0010)
        for v in (0.285, 0.318):
            k.ink(tb.at(np.linspace(0, 1, 60), np.full(60, v)), 0.0010, (0, 0), smooth=False)

    out.append(closed_solid(tb, 0.0026, ctx.armor.rect("vambrace_tube", *tb.size(), paint_tube), back=True).rigid("lowerarm_l"))
    st = Plate(A, float(T(1.0385)), float(T(1.0290)), off=lambda u, v: tube_r(1.034) + 0.0016 - A.radius(T(1.034), ang(u)), nu=22, nv=1)
    out.append(closed_solid(st, 0.002, ctx.leather, mat="cloth_black").rigid("lowerarm_l"))

    # Long pointed plate on the outside, with the aether conduit.
    left = key((0, 2), (0.10, 8), (0.18, 14), (0.38, 22), (0.62, 19), (0.83, 7), (1.0, 14))
    g_top = poly((0, 1.0590), (0.5, 1.0925), (1, 1.0590))
    g_bot = poly((0, 0.9350), (0.5, 0.9130), (1, 0.9350))
    guard_r = key((0.910, 0.0365), (0.922, 0.0335), (0.938, 0.0345), (0.950, 0.0335), (0.953, 0.0320), (0.986, 0.0380), (1.015, 0.0430), (1.044, 0.0475), (1.071, 0.0520), (1.095, 0.0530))

    def shield(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        y = g_bot(u) + (g_top(u) - g_bot(u)) * v
        a = left(v)
        th = D(a + (176 - 2 * a) * u)
        ridge = 0.0022 * np.clip(1 - np.abs(2 * u - 1) * 2.4, 0, 1)
        return ring(y, th, guard_r(y) + ridge - 0.0008)

    gd = Surf(shield, us=[0, 0.03, 0.13, 0.25, 0.36, 0.44, 0.5, 0.56, 0.64, 0.75, 0.87, 0.97, 1.0], vs=[0, 0.02, 0.09, 0.17, 0.20, 0.32, 0.46, 0.60, 0.72, 0.83, 0.92, 0.985, 1.0])

    def paint_guard(c):
        k = Ink(c, gd)
        k.rim("left right top bot", 0.0030, line=0.0010)
        at = lambda *q: gd.at(np.array([p[0] for p in q]), np.array([p[1] for p in q]))
        k.ink(gd.at(np.linspace(0, 1, 40), np.full(40, 0.185)), 0.0010, (0, 0), smooth=False)
        for s in (1, -1):
            m = lambda *q: at(*[(0.5 + s * a, b) for a, b in q])
            # Star lines around the stone, then long stems down to the cuff.
            k.gold(m((0.00, 0.985), (0.10, 0.86), (0.26, 0.78), (0.12, 0.70), (0.00, 0.50)), 0.0015, (0.1, 0.2))
            k.gold(m((0.30, 0.70), (0.17, 0.62), (0.13, 0.46), (0.20, 0.24)), 0.0018, (0.2, 0.3))
            k.gold(m((0.00, 0.44), (0.06, 0.34), (0.05, 0.22)), 0.0014, (0.2, 0.4))
            k.gold(m((0.00, 0.04), (0.12, 0.07), (0.20, 0.14)), 0.0014, (0.2, 0.4))
        k.stroke(at((0.5, 0.47), (0.5, 0.24)), 0.0022, "blue", 0.0002, (0.3, 0.3))

    out.append(gd.solid(0.0030, ctx.armor.rect("vambrace", *gd.size(), paint_guard), angle=100).rigid("lowerarm_l"))
    for d in diamond_mount(0.021, 0.042, 0.0030, rim=0.76, gold=ctx.gold, inner_ring=False):
        if d.mat == "metal_armor":
            d.angle = 100.0
        out.append(gd.stud(d, 0.5, 0.76, -0.0012).rigid("lowerarm_l"))
    return out


def _hand(ctx):
    """Black glove from the hand mesh under slim articulated plates with pointed finger tips."""
    out = []
    rig = ctx.rig
    names = [b.name for b in rig.bones[: rig.base_count]]
    hand = [i for i, n in enumerate(names) if n.endswith("_l") and (n.startswith("hand") or n.split("_")[0] in FINGERS)]
    share = ctx.w[:, hand].sum(1)

    def bone(n_):
        return ctx.posed[n_]

    dorsal = -bone("hand_l")[:3, 0]  # away from the palm

    # Every phalanx is measured on the hand: centre line and radius at both ends.
    left = ctx.v[:, 0] > 0
    phalanges = []
    for f in FINGERS:
        joints = [bone(f"{f}_0{i}_l")[:3, 3] for i in (1, 2, 3)] + [bone(f"{f}_04_leaf_l")[:3, 3]]
        for i in range(3):
            a, b = joints[i], joints[i + 1]
            ax, L = unit(b - a), np.linalg.norm(b - a)
            v = ctx.v[left & (ctx.w[:, rig.index[f"{f}_0{i + 1}_l"]] > 0.5)]
            s = (v - a) @ ax / L
            ends = []
            for lo, hi in ((-0.1, 0.45), (0.55, 1.1)):
                q = v[(s > lo) & (s < hi)]
                q = q - a - np.outer((q - a) @ ax, ax)
                c = (q.max(0) + q.min(0)) / 2
                c = c - (c @ ax) * ax
                # The ball of the thumb and the web between the fingers must not swell the plates.
                c = c * min(1.0, 0.0028 / max(np.linalg.norm(c), 1e-9))
                ends.append((c, float(np.clip(np.percentile(np.linalg.norm(q - c, axis=1), 80), 0.0068, 0.0118 if f == "thumb" else 0.0100))))
            front = dorsal if f != "thumb" else unit(np.cross(ax, np.cross(unit(dorsal + np.array([0.5, 0, 0.9])), ax)))
            phalanges.append((f, i, a, ax, L, ends, unit(front - (front @ ax) * ax)))

    # Glove, drawn in under the last plates so that the tips stay inside.
    v = ctx.v.copy()
    for f, i, a, ax, L, ends, _ in phalanges:
        if i == 2:
            k = ctx.w[:, rig.index[f"{f}_03_l"]] * left
            s = (v - a) @ ax
            mid = a + np.outer(s, ax) + ends[1][0]
            v = v + (mid - v) * (k * 0.30 * smoothstep(0.1, 0.7, s / L))[:, None] - np.outer(k * 0.004 * smoothstep(0.6, 1.0, s / L), ax)
    v, tri, _ = clip_mesh(v, ctx.tri, np.where(left, share - 0.35, -1.0), ctx.w)
    v, tri = decimate(v, tri, 0.5, symmetry=False)
    n = _normals(v, tri)
    glove = Part(v + n * 0.0006, tri, np.column_stack([v[:, 2] * 0 + 0.5, v[:, 1] * 0 + 0.5]), mat="cloth_black", rect=ctx.black, angle=80, outline=0.7)
    glove.w = ctx.nearest_weights(v, k=3)
    out.append(glove)

    def paint_finger(c):
        c.border("bot", 0.0016, "silver_edge", 0.0004)
        c.border("left right", 0.0009, "dark", 0)
        c.stroke([(0, c.h * 0.84), (c.w, c.h * 0.84)], 0.0008, "dark", -0.0004)

    def paint_tip(c):
        c.border("left right", 0.0009, "dark", 0)
        c.stroke([(0, c.h * 0.84), (c.w, c.h * 0.84)], 0.0008, "dark", -0.0004)
        c.stroke([(c.w / 2, c.h * 0.05), (c.w / 2, c.h * 0.70)], 0.0009, "silver_edge", 0.0004, (0, 0.6))

    frect = ctx.armor.rect("finger", 0.024, 0.024, paint_finger)
    trect = ctx.armor.rect("finger_tip", 0.024, 0.026, paint_tip)
    for f, i, a, ax, L, ((c0, r0), (c1, r1)), front in phalanges:
        side = np.cross(-ax, front)
        tip = i == 2
        gap = 0.0017
        half = D(118 if f == "thumb" else 108)
        s0, s1 = (0.03 if i == 0 else -0.05), (1.0 + 0.0065 / L if tip else 0.95)

        def plate(u, v, tip=tip, a=a, ax=ax, L=L, c0=c0, r0=r0, c1=c1, r1=r1, front=front, side=side, s0=s0, s1=s1):
            u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
            k = 1 - v  # 0 at the near end
            s = s0 + (s1 - s0) * k
            r = lerp(r0, r1, np.clip(s, 0, 1)) + gap + 0.0006 * np.clip(1 - k / 0.22, 0, 1)
            if tip:
                r = (r0 * 0.98 + gap) * np.sqrt(np.clip(1 - (0.985 * k) ** 2.4, 0, 1)) + 0.0002
            else:
                r = r + 0.0008 * np.clip((k - 0.75) / 0.25, 0, 1)
            ph = (2 * u - 1) * half
            c = c0 + (c1 - c0) * np.clip(s, 0, 1)[..., None]
            if tip:
                c = c + np.outer((k ** 2).reshape(-1) * 0.0015, front).reshape(k.shape + (3,))
            # A faint ridge along the back keeps the plates crisp.
            r = r + 0.0009 * np.clip(1 - np.abs(2 * u - 1) * 3.0, 0, 1)
            return a + (s * L)[..., None] * ax + c + r[..., None] * (np.cos(ph)[..., None] * front + np.sin(ph)[..., None] * side)

        pl = Surf(plate, us=[0, 0.14, 0.30, 0.42, 0.5, 0.58, 0.70, 0.86, 1.0], vs=[0, 0.12, 0.30, 0.55, 0.82, 1.0] if tip else [0, 0.10, 0.80, 0.86, 1.0])
        out.append(pl.solid(0.0013, trect if tip else frect, back=False, angle=100, outline=0.7).rigid(f"{f}_0{i + 1}_l"))

    # Plate over the back of the hand, bent around both edges, and a lame at the wrist.
    h0 = bone("hand_l")[:3, 3]
    k1 = 0.5 * (bone("middle_01_l")[:3, 3] + bone("ring_01_l")[:3, 3])
    ax = unit(k1 - h0)
    out_ = unit(dorsal - (dorsal @ ax) * ax)
    side = np.cross(-ax, out_)
    thumbside = np.sign(side @ (bone("index_01_l")[:3, 3] - bone("pinky_01_l")[:3, 3]))
    L = np.linalg.norm(k1 - h0)
    ids = [rig.index[b] for b in ["hand_l"] + [f"{f}_01_l" for f in FINGERS[1:]]]
    q = ctx.v[left & (ctx.w[:, ids].sum(1) > 0.6)] - h0
    at, lat, up = q @ ax / L, q @ side, q @ out_
    ks = np.array([0.0, 0.25, 0.5, 0.75, 1.0])
    near = [np.abs(at - k) < 0.13 for k in ks]
    lo, hi = np.array([[np.percentile(lat[m], 3), np.percentile(lat[m], 97)] for m in near]).T
    crown = np.array([np.percentile(up[m], 93) for m in near])
    lo, hi, crown = (np.convolve(np.pad(x, 1, mode="edge"), [0.2, 0.6, 0.2], "valid") for x in (lo, hi, crown))

    def shell_of_hand(u, k, reach, gap):
        """Rounded section fitted to the hand: `u` across from edge to edge, `k` along from wrist to knuckles."""
        ph = D(reach) * (2 * u - 1)
        c, w = (np.interp(k, ks, lo) + np.interp(k, ks, hi)) / 2, (np.interp(k, ks, hi) - np.interp(k, ks, lo)) / 2 + gap * 0.6
        h = np.interp(k, ks, crown) + gap
        x = np.sign(ph) * np.abs(np.sin(ph)) ** 0.85 * w + c
        y = np.sign(np.cos(ph)) * np.abs(np.cos(ph)) ** 0.62 * h
        return h0 + (k * L)[..., None] * ax + x[..., None] * side + y[..., None] * out_

    def back(u, v):
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        x = 2 * u - 1
        k = 1 - v  # 0 at the wrist
        near_ = np.where(x * thumbside > 0, lerp(66.0, 97.0, smoothstep(0.15, 0.85, k)), lerp(84.0, 97.0, k))
        far = 0.985 + 0.018 * np.abs(np.sin(np.pi * 2 * x)) - 0.07 * x ** 4
        return shell_of_hand(0.5 + x * near_ / 194.0, 0.05 + (far - 0.05) * k, 97.0, 0.0030 + 0.0010 * smoothstep(0.85, 1.0, k) + 0.0010 * np.clip(1 - np.abs(x) * 1.5, 0, 1))

    def paint_hand(c):
        k = Ink(c, hp)
        k.rim("top bot left right", 0.0022, line=0.0008)
        for x in (0.31, 0.5, 0.69):
            k.ink(hp.at(np.linspace(x, 0.5 + (x - 0.5) * 0.8, 20), np.linspace(0.0, 0.42, 20)), 0.0009, (0, 0.7), smooth=False)
        for s in (1, -1):
            k.gold(hp.at(0.5 + s * np.array([0.0, 0.05, 0.10, 0.03, 0.0]), np.array([0.52, 0.62, 0.74, 0.82, 0.90])), 0.0011, (0.2, 0.2))

    hp = Surf(back, us=[0, 0.03, 0.10, 0.18, 0.25, 0.31, 0.38, 0.5, 0.62, 0.69, 0.75, 0.82, 0.90, 0.97, 1.0], vs=[0, 0.04, 0.22, 0.48, 0.75, 0.96, 1.0])
    out.append(hp.solid(0.0018, ctx.armor.rect("hand_plate", *hp.size(), paint_hand), back=False, angle=100, outline=0.8).rigid("hand_l"))

    wrist = Surf(lambda u, v: shell_of_hand(np.asarray(u, float), 0.13 - 0.22 * np.asarray(v, float), 78.0, 0.0046), us=np.linspace(0, 1, 11), vs=[0, 0.12, 0.88, 1.0])

    def paint_wrist(c):
        Ink(c, wrist).rim("bot", 0.0018, "silver_edge", 0.0008)

    out.append(wrist.solid(0.0016, ctx.armor.rect("wrist_lame", *wrist.size(), paint_wrist), back=False, angle=100, outline=0.7).rigid("hand_l"))
    return out


FINGERS = ("thumb", "index", "middle", "ring", "pinky")
