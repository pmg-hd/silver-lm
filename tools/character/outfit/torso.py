"""Gorget, winged breastplate, corset band, back plate and chains, traced from the front and profile sheets.

Heights and widths are those of the sheets in metres; the depth follows the body."""

import numpy as np

from kit.geo import catmull, curve, gem, lerp, place, resample, rhombus, shell, smoothstep, unit
from kit.ink import Ink, spiral_on
from kit.ornament import chain, diamond_mount
from kit.plate import Plate, Surf, key, poly

D = np.radians


# Upper border of the cups in front projection, as (angle in degrees, height).
NECK_ANG = [3, 8.7, 14, 21.5, 28.5, 35, 40, 47, 56, 64]
NECK_Y = [1.236, 1.258, 1.272, 1.287, 1.297, 1.304, 1.302, 1.294, 1.284, 1.266]

# Lower edge of the gorget around the neck (degrees from the front): height and distance from the neck axis.
LOW_Y = poly((0, 1.3565), (9, 1.3600), (16, 1.3665), (25, 1.3735), (34, 1.3790), (36, 1.3800), (39, 1.3870), (44, 1.3975), (62, 1.4010), (90, 1.4030), (130, 1.3985), (180, 1.3830))
LOW_R = curve([0, 40, 60, 90, 130, 180], [0.0950, 0.0820, 0.0700, 0.0640, 0.0620, 0.0600])


def neckline(th_deg):
    """Line the skin is cut against: low enough inside the cups to stay out of sight when seen from above."""
    return curve(NECK_ANG, NECK_Y)(np.abs(th_deg)) - 0.016


def build(ctx):
    W, T = ctx.torso, ctx.torso.t_of
    chest = Bust(W)
    ctx.bust = chest
    _band(ctx, chest, T)
    _cups(ctx, chest, T)
    _yoke(ctx)
    _gorget(ctx, T)


class Bust:
    """The torso wrap with the cleft between the breasts bridged, as a plate would do."""

    def __init__(self, W):
        self.W = W
        self.t_of = W.t_of
        r = W.r.copy()
        # Bridge: raise the radius near the sternum towards the value a tangent plane would give.
        ths = W.ths
        yy = W.axis[:, 1]
        for i, t in enumerate(W.ts):
            y = np.interp(t, np.linspace(0, 1, len(yy)), yy)
            k = smoothstep(1.155, 1.20, y) * smoothstep(1.285, 1.235, y)
            if k <= 0:
                continue
            x, z = r[i] * np.sin(ths), r[i] * np.cos(ths)
            f = np.abs(ths) < D(70)
            peak = z[f].max()
            th0 = np.abs(ths[f][np.argmax(z[f])])
            m = np.abs(ths) < th0
            flat = peak * lerp(0.86, 1.0, (np.abs(ths[m]) / th0) ** 2) / np.cos(ths[m])
            r[i, m] = lerp(r[i, m], np.maximum(r[i, m], flat), k)
        self.r = r
        self.th_table = np.radians(np.linspace(0, 88, 89))

    def __call__(self, t, th, off=0.0):
        keep = self.W.r
        self.W.r = self.r
        try:
            return self.W(t, th, off)
        finally:
            self.W.r = keep


    def t_at(self, y, th, off=0.008):
        """Parameter that puts the surface at height `y`: the rays are not level in front."""
        y, th = np.broadcast_arrays(np.asarray(y, float), np.asarray(th, float))
        q = y.copy()
        for _ in range(3):
            q = q - (self(self.t_of(q), th, off)[..., 1] - y)
        return self.t_of(q)


def closed_solid(pl, thick, rect, back=False, mat="metal_armor", angle=100, outline=1.0):
    """Solid of a plate that goes all the way around, without a wall at the seam."""
    n = pl.nrm[:-1].copy()
    wrap = pl.p[:-1]
    du = np.roll(wrap, -1, 0) - np.roll(wrap, 1, 0)
    n[[0, -1]] = unit(np.cross(du, np.gradient(wrap, axis=1)))[[0, -1]]
    return shell(wrap, n, thick, rect=rect, back=back, angle=angle, closed_u=True, uv=pl.uv[:-1], mat=mat, outline=outline)


def rows(n, a=0.05, b=0.05):
    """Row stations with one narrow row at each end: it carries the bevel of the edge."""
    return np.r_[0, np.linspace(a, 1 - b, n - 1), 1]


def _arcs(*pts, sag=0.0, n=6):
    """Border through sharp points joined by arcs that rise by `sag` of their span."""
    out = []
    for i in range(len(pts) - 1):
        (a, ya), (b, yb) = pts[i][:2], pts[i + 1][:2]
        k = pts[i][2] if len(pts[i]) > 2 else sag
        s = np.linspace(0, 1, n, endpoint=False)
        out += [(a + (b - a) * q, ya + (yb - ya) * q + k * 4 * q * (1 - q)) for q in s]
    out.append(pts[-1][:2])
    return out


def _band(ctx, W, T):
    out = []
    # u = 0 at the back, 0.5 at the front.
    ang = lambda u: (np.asarray(u) - 0.5) * 2 * np.pi
    # Pointed lower edge: one tip below each cup, one at the side and one at the back.
    pts = _arcs((0, 1.1660, 0.0), (14, 1.1725, 0.004), (31, 1.1430, 0.0055), (62, 1.1690, 0.0035), (102, 1.1570, 0.0035), (150, 1.1625, 0.003), (180, 1.1500))
    lo = poly(*pts)
    bot = lambda u: W.t_at(lo(np.degrees(np.abs(ang(u)))), ang(u))
    # The upper edge climbs behind the cup and leaves the arm hole free.
    top_y = key((0, 1.206), (40, 1.206), (56, 1.212), (63, 1.255), (67, 1.262), (71, 1.251), (79, 1.236), (90, 1.227), (103, 1.228), (120, 1.232), (180, 1.232))
    top = lambda u: W.t_at(top_y(np.degrees(np.abs(ang(u)))), ang(u))
    half = np.r_[0, 7, 14, 17, 21, 25, 28, 31, 35, 41, 48, 56, 62, 67, 72, 80, 90, 102, 114, 130, 150, 165, 180] / 360.0
    us = np.r_[0.5 - half[::-1], 0.5 + half[1:]]
    off = lambda u, v: 0.0055 + 0.0035 * smoothstep(0.30, 0.0, v)
    band = Plate(W, top, bot, off=off, us=us, vs=[0, 0.06, 0.28, 0.6, 1.0])

    def paint(c):
        k = Ink(c, band)
        k.rim("bot", 0.0026, line=0.0010)
        e = k.edge("top", 400)
        a = np.degrees(np.arctan2(np.abs(e[:, 0]), e[:, 2]))
        for s in (1, -1):
            k.rim([e[(a > 60) & (a < 116) & (e[:, 0] * s > 0)]], 0.0026, line=0.0010)
            S = np.array([s, 1.0])
            for d in (0.0, 0.0050):
                k.ink(np.array([(0.0790 - d, 1.1900), (0.0715 - d, 1.1760), (0.0655 - d * 0.4, 1.1560)]) * S, 0.0009)
            # Side and back panels.
            for a in (62, 102, 150):
                th = np.full(8, D(a * s))
                y = np.linspace(float(lo(a)), float(top_y(a)), 8)
                k.ink(W(W.t_at(y, th), th, 0.008), 0.0011, (0, 0))
            th = D(s * np.linspace(66, 178, 60))
            k.ink(W(W.t_at(lo(np.degrees(np.abs(th))) + 0.0195, th), th, 0.008), 0.0009, (0, 0), smooth=False)

    w = {"spine_03": 0.55, "spine_02": 0.45}
    out.append(closed_solid(band, 0.004, ctx.armor.rect("corset", *band.size(), paint)).blend(w))

    # Pointed centre plate over it, below the diamond.
    ends = poly((0, 1.1400), (14.5, 1.1690))
    mid = lambda u: D(14.5 * (2 * np.asarray(u, float) - 1))
    vee = Plate(W, lambda u: W.t_at(np.full(np.shape(u), 1.204), mid(u)), lambda u: W.t_at(ends(np.degrees(np.abs(mid(u)))), mid(u)), D(-14.5), D(14.5),
                lambda u, v: 0.0095 + 0.0030 * np.clip(1 - np.abs(2 * u - 1), 0, 1) + 0.0020 * smoothstep(0.3, 0.0, v), us=[0, 0.06, 0.3, 0.5, 0.7, 0.94, 1], vs=[0, 0.08, 0.5, 1])

    def paint_vee(c):
        k = Ink(c, vee)
        k.rim("bot", 0.0024, line=0.0009)
        k.rim("left right", 0.0009, "dark", 0.0)
        for s in (1, -1):
            S = np.array([s, 1.0])
            k.gold(np.vstack([catmull([(0.010, 1.1585), (0.0185, 1.1690), (0.0165, 1.1800)], 16), spiral_on(0.0190, 1.1805, 0.0026, 180, 1.0, -1)]) * S, 0.0011, smooth=False)

    out.append(vee.solid(0.003, ctx.armor.rect("corset_mid", *vee.size(), paint_vee), angle=100, back=False).blend(w))

    # Back plate from the band to the gorget, bounded by the arm holes.
    lf = key((0, 103), (0.3, 111), (0.65, 116), (1, 121))
    back_top = key((0, 1.346), (0.25, 1.376), (0.5, 1.394), (0.75, 1.376), (1, 1.346))

    def paint_back(c):
        k = Ink(c, bp)
        k.rim("left right", 0.0026, line=0.0007)
        B = (0, 0, -1)
        k.ink([(0, 1.22), (0, 1.40)], 0.0009, (0, 0), face=B, smooth=False)
        for s in (1, -1):
            S = np.array([s, 1.0])
            k.gold(np.array([(0.004, 1.250), (0.020, 1.285), (0.016, 1.330), (0.040, 1.372)]) * S, 0.0017, (0.2, 0.2), face=B)
            k.gold(np.vstack([catmull([(0.017, 1.300), (0.034, 1.302), (0.046, 1.318)], 16), spiral_on(0.0385, 1.3215, 0.0082, -25, 1.25, 1)]) * S, 0.0015, face=B, smooth=False)
            k.gold(np.vstack([catmull([(0.013, 1.268), (0.034, 1.262), (0.050, 1.274)], 16), spiral_on(0.0445, 1.2795, 0.0072, -45, 1.2, 1)]) * S, 0.0014, face=B, smooth=False)

    bp = Plate(W, lambda u: T(back_top(u)), lambda u: T(np.full_like(np.asarray(u, float), 1.215)), lambda v: D(lf(v)), lambda v: D(360 - lf(v)),
               lambda u, v: 0.0090 + 0.0045 * v + 0.0025 * np.clip(1 - np.abs(2 * u - 1) * 3, 0, 1), us=rows(18, 0.02, 0.02), nv=8)
    out.append(bp.solid(0.004, ctx.armor.rect("backplate", *bp.size(), paint_back), angle=100, back=False).rigid("spine_03"))
    ctx.model.add(*out)


# Contours of the wing over the left cup, root to tip: (x, y) of the front sheet, or (degrees, y, True) for the
# part that turns out of sight and was measured on the profile. (name, height, lower edge, upper edge)
FEATHERS = [
    ("h", 0.0010, [(0.060, 1.1915), (0.078, 1.1905), (0.095, 1.1950), (58, 1.2030, True), (65, 1.2160, True)], [(0.062, 1.2040), (0.080, 1.2075), (52, 1.2120, True), (65, 1.2165, True)]),
    ("g", 0.0010, [(0.076, 1.2045), (0.092, 1.2060), (52, 1.2100, True), (62, 1.2190, True), (68, 1.2360, True)], [(0.080, 1.2200), (0.093, 1.2250), (54, 1.2310, True), (68, 1.2365, True)]),
    ("f", 0.0010, [(0.084, 1.2200), (0.099, 1.2205), (52, 1.2250, True), (62, 1.2350, True), (68.5, 1.2560, True)], [(0.090, 1.2380), (0.101, 1.2440), (54, 1.2510, True), (68.5, 1.2565, True)]),
    ("e", 0.0010, [(0.095, 1.2350), (0.108, 1.2370), (56, 1.2440, True), (63, 1.2580, True), (67, 1.2800, True)], [(0.094, 1.2560), (0.105, 1.2630), (54, 1.2700, True), (67, 1.2805, True)]),
    ("d", 0.0010, [(0.078, 1.2520), (0.100, 1.2580), (53, 1.2660, True), (59, 1.2820, True), (58, 1.3015, True)], [(0.082, 1.2690), (0.098, 1.2760), (0.1060, 1.2880), (58, 1.3020, True)]),
    ("b", 0.0016, [(0.070, 1.2720), (0.092, 1.2760), (0.1055, 1.2880), (0.0985, 1.3185)], [(0.071, 1.2745), (0.0800, 1.2920), (0.0890, 1.3105), (0.0980, 1.3190)]),
    ("c", 0.0030, [(0.055, 1.2420), (0.075, 1.2545), (0.089, 1.2630), (0.0960, 1.2755)], [(0.0475, 1.2500), (0.0590, 1.2665), (0.0740, 1.2775), (0.0955, 1.2775)]),
]
VANE = ([(0.0440, 1.1960), (0.0620, 1.2020), (0.0800, 1.2180), (0.0970, 1.2380), (0.1085, 1.2620)],
        [(0.0400, 1.1985), (0.0320, 1.2120), (0.0345, 1.2300), (0.0550, 1.2450), (0.0800, 1.2550), (0.1080, 1.2630)])
HOOK = ([(0.0370, 1.2005), (0.0315, 1.2110), (0.0322, 1.2225), (0.0385, 1.2340), (0.0500, 1.2395), (0.0640, 1.2435)],
        [(0.0310, 1.2015), (0.0205, 1.2130), (0.0195, 1.2280), (0.0260, 1.2420), (0.0400, 1.2510), (0.0560, 1.2512), (0.0640, 1.2455)])


def _cups(ctx, W, T):
    out = []
    low = key((2, 1.222), (8, 1.205), (18, 1.194), (32, 1.190), (46, 1.194), (58, 1.206), (68, 1.226), (74, 1.245))
    a0, a1 = 3.0, 70.0
    deg = lambda u: a0 + (a1 - a0) * np.asarray(u, float)
    top_y = curve(NECK_ANG + [70], NECK_Y + [1.245])

    def dome(a, v):
        """Standoff of the cup: a smooth bowl, fuller towards the outside as drawn from the front."""
        return 0.0055 + 0.0045 * np.sin(np.pi * np.clip(v, 0, 1)) ** 0.7 + 0.0170 * smoothstep(32, 62, a)

    def paint(c):
        k = Ink(c, cup)
        k.rim("top", 0.0030, line=0.0011)
        k.gold([(0.0150, 1.2290), (0.0190, 1.2470), (0.0310, 1.2640), (0.0480, 1.2790)], 0.0010, (0.2, 0.3))
        k.shade("bot", 0.006, 0.5)

    cup = Plate(W, lambda u: W.t_at(top_y(deg(u)), D(deg(u))), lambda u: W.t_at(low(deg(u)), D(deg(u))), D(a0), D(a1), lambda u, v: dome(deg(u), v), us=rows(16, 0.02, 0.02), vs=rows(8, 0.04, 0.03))
    out.append(cup.solid(0.0042, ctx.armor.rect("cup", *cup.size(), paint), angle=100, back=False))

    def surf(a, y, off):
        """Point on the bowl at an angle and height."""
        a = np.asarray(a, float)
        yb, yt = low(a), top_y(np.clip(a, 3, 70))
        return W(W.t_at(y, D(a), 0.012), D(a), dome(a, (np.asarray(y, float) - yb) / (yt - yb)) + off)

    table = np.linspace(2, 60, 117)

    def polar(q):
        """Sheet coordinates to (angle, height)."""
        if len(q) > 2:
            return q[0], q[1]
        x = np.maximum.accumulate(surf(table, np.full(len(table), q[1]), 0.002)[:, 0])
        return float(np.interp(q[0], x + np.arange(len(x)) * 1e-9, table)), q[1]

    K = np.array([0.0021, 1.0])  # degrees to metres along the bowl, for even spacing

    def blade(name, lower, upper, lift, tip=0.0015, camber=0.0008, tilt=0.0016, nu=10, nv=4, thick=0.0020, point=True, paint=None):
        """Layered plate between two contours. Like shingles, the lower edge stands out over the next one."""
        L, U = (catmull(np.array([polar(q) for q in e]) * K, 65) for e in (lower, upper))

        def f(u, v):
            u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
            i = np.clip(u, 0, 1) * 64
            j = np.clip(i.astype(int), 0, 63)
            q = (i - j)[..., None]
            lo, up = L[j] * (1 - q) + L[j + 1] * q, U[j] * (1 - q) + U[j + 1] * q
            g = (lo + (up - lo) * v[..., None]) / K
            w = np.clip(np.linalg.norm((up - lo), axis=-1) / 0.020, 0.0, 1.0)
            return surf(g[..., 0], g[..., 1], lift + tilt * w * (1 - v) + tip * u ** 3 + camber * w * (4 * v * (1 - v)))

        pl = Surf(f, us=np.r_[0, np.linspace(0, 1, nu)[1:-1], 0.955, 1.0] if point else rows(nu, 0.03, 0.03), vs=rows(nv, 0.07, 0.07))

        def draw(c):
            k = Ink(c, pl)
            c.layer("silver_edge").fill(0.30)
            k.rim("top bot right", 0.0011, "dark", 0.0)
            k.rim("top bot right", 0.0024, "", 0.0004)
            if paint:
                paint(k)

        size = pl.size()
        out.append(pl.solid(thick, ctx.armor.rect(name, max(size[0], 0.02), max(size[1], 0.008), draw, 1.2), angle=100, back=False, outline=0.6))
        return pl

    for name, lift, lower, upper in FEATHERS:
        blade(name, lower, upper, lift)
    blade("vane", *VANE, 0.0050, tip=0.0, camber=0.0022, tilt=0.0, nu=12, nv=6)
    blade("hook", *HOOK, 0.0066, tip=0.0, camber=0.0012, tilt=0.0, nu=14, nv=3)
    ctx.model.add_mirrored(*[p.rigid("spine_03") for p in out])

    # Centre diamond over the sternum: concave star, fine gold rim, silver step and a slender stone.
    p0 = W(W.t_at(1.1995, 0.0), 0.0, 0.0125)
    n = unit([0, -0.12, 1.0])
    for d in _mounts(ctx, 0.0740, 0.0840, 0.0080, rim=0.86, pinch=0.20, gold=ctx.gold, silver=ctx.plain, crystal=False):
        ctx.model.add(place(d, p0, n).rigid("spine_03"))
    for d in _mounts(ctx, 0.0360, 0.0520, 0.0095, rim=0.80, pinch=0.12, gold=ctx.gold, silver=ctx.plain, inner_ring=False, crystal=False):
        ctx.model.add(place(d, p0, n).rigid("spine_03"))
    floor = _steel(ctx, gem(rhombus(0.0640, 0.0740, 0.20), 0.0035, table=0.5))
    ctx.model.add(place(floor, p0, n).rigid("spine_03"))
    ctx.model.add(place(gem(rhombus(0.0200, 0.0380), 0.0125, table=0.38), p0, n).rigid("spine_03"))


def _mounts(ctx, *a, **k):
    parts = diamond_mount(*a, **k)
    for p in parts:
        if p.mat == "metal_armor":
            p.angle = 100.0  # one closed contour line
    return parts


def _steel(ctx, part):
    part.mat, part.rect = "metal_armor", ctx.plain
    part.uv[:] = 0.5
    return part


def _yoke(ctx):
    """Dark mail between collar and pauldrons: the garment cut from the body, laid flat below the drawn shoulder line."""
    from .skin import garment, yoke_field
    old = [p for p in ctx.model.parts if getattr(p.rect, "name", "") == "mail"]
    if not old:
        return
    rect = old[0].rect
    ctx.model.parts = [p for p in ctx.model.parts if p.rect is not rect]
    rect.paint = _paint_mail
    head = ctx.bone_weight("neck_01", "Head")

    def field(v):
        # Nothing is left under the collar but a hem.
        a = np.degrees(np.arctan2(np.abs(v[:, 0]), v[:, 2] + 0.026))
        neck = np.hypot(v[:, 0], v[:, 2] + 0.026) - (LOW_R(a) - 0.0125)
        return np.minimum(yoke_field(ctx, v, head), np.where(v[:, 1] > np.where(v[:, 2] < -0.03, 1.384, 1.36), neck, 1.0))

    uv = lambda q: np.column_stack([np.clip(np.abs(q[:, 0]) / 0.17, 0, 1), np.clip((q[:, 1] - 1.25) / 0.17, 0, 1)])
    line = curve([0.040, 0.060, 0.085, 0.110, 0.140, 0.17], [1.4030, 1.4015, 1.3965, 1.3900, 1.3830, 1.3700])
    for p in garment(ctx, field, 0.0034, "metal_armor", rect, uv):
        # Soft clamp of the height to the shoulder line.
        x, y = np.abs(p.v[:, 0]), p.v[:, 1]
        lim = line(x)
        e = 0.012
        k = y - lim + e
        p.v[:, 1] = np.where(k > 0, lim - e + e * (1 - np.exp(-np.maximum(k, 0) / e)), y)
        _under_pauldron(p, 0.0060)
        front = smoothstep(120, 85, np.degrees(np.arctan2(x, p.v[:, 2] + 0.026)))
        p.v[:, 1] -= 0.0045 * front * smoothstep(0.006, -0.004, _hold(p))
        ctx.model.add(p)
    for p in ctx.model.parts:
        if p.mat == "skin_body":
            _under_pauldron(p, 0.0085)
            _hold(p, smoothstep(1.318, 1.345, p.v[:, 1]))


def _hold(p, mask=1.0):
    """What lies under and next to the gorget stays with the chest when neck and shoulders move. Returns the distance to its edge."""
    x, z = np.abs(p.v[:, 0]), p.v[:, 2] + 0.026
    out = np.hypot(x, z) - LOW_R(np.degrees(np.arctan2(x, z)))
    k = smoothstep(0.034, 0.010, out) * mask
    p.w = {b: w * (1 - k) for b, w in p.w.items()}
    p.w["spine_03"] = p.w.get("spine_03", 0) + k
    return out


def _under_pauldron(p, gap):
    """Keeps mail and skin behind the front corner of the pauldron."""
    from scipy.interpolate import LinearNDInterpolator
    from .arms import _dome
    g = _dome()[0][:100:3, ::2].reshape(-1, 3)
    x = np.abs(p.v[:, 0])
    z = LinearNDInterpolator(g[:, :2], g[:, 2])(np.column_stack([x, p.v[:, 1]]))
    over = np.where(np.isfinite(z) & (p.v[:, 2] > 0) & (x < 0.150), p.v[:, 2] - z + gap, 0)
    p.v[:, 2] -= np.clip(over, 0, 0.014)


def _paint_mail(c):
    """Fine rings, almost black, so that the plates stand out."""
    c.layer("dark").fill(1.0)
    p = 0.0052
    X, Y = c.X / p, c.Y / (p * 0.5)
    row = np.floor(Y)
    for dy in (0, 1):
        fx = (X + 0.5 * ((row + dy) % 2)) % 1 - 0.5
        fy = (Y - row - dy) * 0.5
        d = np.abs(np.hypot(fx, fy) - 0.42) * p
        ring = np.clip((0.0006 - d) * c.ppm + 0.5, 0, 1).astype(np.float32)
        c.height = np.maximum(c.height, ring * 0.0006)
        m = c.layer("mail")
        np.maximum(m, ring * 0.45, out=m)


def _gorget(ctx, T):
    """Standing collar with a V notch that spreads into pointed plates lying over the mail."""
    W = ctx.torso
    body = ctx.bvh((ctx.v[:, 1] > 1.28) & (ctx.bone_weight("upperarm_l", "upperarm_r") < 0.4) & (ctx.bone_weight("Head") < 0.3))
    axis_z = curve([1.33, 1.39, 1.42, 1.455], [-0.030, -0.027, -0.025, -0.019])
    # Heights of the rim and of the second layer around the neck (degrees from the front).
    low_y, low_r = LOW_Y, LOW_R
    rim_y = poly((0, 1.4025), (5, 1.4040), (9.5, 1.4170), (14, 1.4285), (20, 1.4310), (36, 1.4350), (60, 1.4395), (90, 1.4435), (135, 1.4475), (180, 1.4490))
    under_y = poly((0, 1.3480), (8, 1.3440), (15.5, 1.3530), (16.5, 1.3610), (28, 1.3670), (37, 1.3720), (41, 1.3790))
    rim_r = curve([0, 14, 45, 90, 135, 180], [0.0500, 0.0490, 0.0440, 0.0418, 0.0405, 0.0395])
    waist_r = curve([0, 14, 45, 90, 135, 180], [0.0500, 0.0500, 0.0445, 0.0402, 0.0395, 0.0390])

    def clear(th, y, gap):
        """Radius of the chest and shoulders under the plate."""
        d = np.array([np.sin(D(th)), 0, np.cos(D(th))])
        best = 0.0
        for drop in (0.0, 0.006):
            o = np.array([0, y - drop, float(axis_z(y))]) + d * 0.2
            h = body(o, -d, 0.2)
            if np.isfinite(h):
                best = max(best, 0.2 - h + gap)
        return best

    def collar(low, high, gap, push=0.0):
        def f(u, v):
            """(nu, nv) grid; the radius is averaged with its neighbours where it follows the shoulders."""
            th = (u - 0.5) * 360
            a = np.abs(th)
            y0, y1 = low(a), high(a)
            # Level rows up to the foot of the notch, then rows that follow the rim.
            ym = np.where(y1 > 1.402, np.minimum(1.3985, y1), y1)
            y = np.where(y1 > 1.402, np.where(v < 0.72, y0 + (ym - y0) * v / 0.72, ym + (y1 - ym) * (v - 0.72) / 0.28), y0 + (y1 - y0) * v)
            yw = 1.4150
            s = np.clip((yw - y) / (yw - low_y(a)), 0, 1.15) ** lerp(1.05, 1.55, smoothstep(10, 60, a))
            cap = 1.10 * low_r(a)
            r = np.where(y >= yw, lerp(waist_r(a), rim_r(a), smoothstep(yw, 1.4450, y)), lerp(waist_r(a), low_r(a), s))
            for i in np.ndindex(u.shape):
                k = float(smoothstep(1.396, 1.384, y[i]))
                if k > 0:
                    r[i] = max(r[i], lerp(r[i], min(clear(a[i], y[i], gap), cap[i]), k))
            for _ in range(3):
                e = np.pad(r, 1, mode="edge")
                b = (e[:-2, 1:-1] + e[2:, 1:-1] + e[1:-1, :-2] + e[1:-1, 2:] + 2 * r) / 6
                r = lerp(r, b, smoothstep(yw, yw - 0.010, y))
            r = r + push
            t = D(th)
            return np.stack([r * np.sin(t), y, axis_z(y) + r * np.cos(t)], -1)
        return f

    half = np.r_[0, 2.5, 5, 7, 9.5, 14, 20, 28, 34, 36, 39, 44, 53, 62, 76, 90, 112, 135, 158, 180] / 360.0
    us = np.r_[0.5 - half[::-1], 0.5 + half[1:]]
    vs = [0, 0.05, 0.24, 0.48, 0.72, 0.84, 0.96, 1.0]
    g = Surf(_Table(collar(low_y, rim_y, 0.0075), us, vs), us=us, vs=vs)

    def paint(c):
        k = Ink(c, g)
        k.rim("top", 0.0024, line=0.0009)
        low = k.edge("bot", 400)
        front = np.degrees(np.arctan2(np.abs(low[:, 0]), low[:, 2] + 0.026)) < 45
        k.rim([low], 0.0022, "silver_edge", 0.0009)
        k.rim([low[low[:, 0] < 0][~front[low[:, 0] < 0]], low[low[:, 0] >= 0][~front[low[:, 0] >= 0]]], 0.0024, line=0.0009)
        for s in (1, -1):
            S = np.array([s, 1.0])
            k.gold(np.vstack([catmull([(0.0135, 1.3800), (0.0245, 1.3850), (0.0345, 1.3960), (0.0330, 1.4060)], 20), spiral_on(0.0268, 1.4060, 0.0062, 0, 1.25, 1)]) * S, 0.0012, (0.3, 0.1), smooth=False)
            k.gold(np.vstack([catmull([(0.0290, 1.3890), (0.0400, 1.3880), (0.0440, 1.3940)], 14), spiral_on(0.0410, 1.3955, 0.0034, -20, 1.0, 1)]) * S, 0.0010, (0.3, 0.1), smooth=False)
            k.gold(np.vstack([catmull([(0.0200, 1.3930), (0.0190, 1.4020), (0.0130, 1.4056)], 12), spiral_on(0.0130, 1.4020, 0.0036, 90, 1.0, 1)]) * S, 0.0010, (0.3, 0.1), smooth=False)
            k.gold(np.array([(0.0200, 1.3745), (0.0300, 1.3785), (0.0405, 1.3835)]) * S, 0.0009, (0.4, 0.4))

    def weigh(p):
        k = 0.55 * smoothstep(1.385, 1.430, p.v[:, 1])
        return p.blend({"neck_01": k, "spine_03": 1 - k})

    # The skin under the collar moves with neck and shoulders: it is sunk so that it never comes through the plate.
    for p in ctx.model.parts:
        if p.mat == "skin_body":
            c = np.column_stack([np.zeros(len(p.v)), p.v[:, 1], axis_z(np.clip(p.v[:, 1], 1.33, 1.455))])
            r = p.v - c
            a = np.degrees(np.arctan2(np.abs(r[:, 0]), r[:, 2]))
            k = smoothstep(0.001, 0.013, p.v[:, 1] - low_y(a)) * smoothstep(75, 55, a) * (p.v[:, 1] > 1.35)
            p.v = p.v - unit(r) * (0.011 * k)[:, None]

    ctx.model.add(weigh(closed_solid(g, 0.0022, ctx.armor.rect("gorget", *g.size(), paint, 1.3), back=True)))

    # Second, darker layer that shows below the first and ends in two small points under the stone.
    lay = np.r_[0, 4, 8, 12, 15.5, 16.5, 22, 28, 33, 37, 41] / 360.0
    ul = np.r_[0.5 - lay[::-1], 0.5 + lay[1:]]
    gy = g.p[..., 1]
    gr = np.hypot(g.p[..., 0], g.p[..., 2] - axis_z(gy))

    def tucked(u, v):
        """Follows the inner side of the first plate and leaves it below with the same slope."""
        r = np.empty(u.shape)
        a = np.abs((u - 0.5) * 360)
        y = under_y(a) + (low_y(a) + 0.0050 - under_y(a)) * v
        for i in np.ndindex(u.shape):
            col = np.array([[np.interp(u[i], us, q[:, j]) for j in range(4)] for q in (gy, gr)])
            slope = (col[1, 0] - col[1, 2]) / (col[0, 2] - col[0, 0])
            r[i] = np.interp(y[i], col[0], col[1]) + max(col[0, 0] - y[i], 0) * slope * 0.8 - 0.0032
            if y[i] < col[0, 0] - 0.002:
                r[i] = max(r[i], min(clear(a[i], y[i], 0.0035), r[i] + 0.004))
        t = D((u - 0.5) * 360)
        return np.stack([r * np.sin(t), y, axis_z(y) + r * np.cos(t)], -1)

    vl = [0, 0.12, 0.55, 1.0]
    g2 = Surf(_Table(tucked, ul, vl), us=ul, vs=vl)
    g2.us = (ul - ul[0]) / (ul[-1] - ul[0])
    g2.uv[..., 0] = g2.us[:, None]

    def paint2(c):
        k = Ink(c, g2)
        k.rim("bot", 0.0016, "silver_edge", 0.0006)
        d, _ = k.dist(np.vstack([k.edge("top")]))
        L = c.layer("dark")
        np.maximum(L, 0.75 * np.clip(1 - d / 0.016, 0, 1) ** 0.7, out=L)

    ctx.model.add(g2.solid(0.0022, ctx.armor.rect("gorget_low", *g2.size(), paint2), angle=100, back=False).rigid("spine_03"))

    # Stone in front of the notch and the steel drop that hangs from it.
    p0 = np.array([0, 1.3720, np.interp(1.3720, g.p[len(us) // 2, ::1, 1], g.p[len(us) // 2, ::1, 2])])
    n = unit([0, 0.40, 1.0])
    for d in _mounts(ctx, 0.0270, 0.0425, 0.0050, rim=0.62, gold=ctx.plain, inner_ring=False):
        ctx.model.add(place(d, p0 + n * 0.0030, n).rigid("spine_03"))
    p1 = ctx.bust(ctx.bust.t_at(1.3370, 0.0), 0.0, 0.0085)
    n1 = unit([0, 0.45, 1.0])
    drop = _steel(ctx, gem(rhombus(0.0205, 0.0285), 0.0052, table=0.20, depth=0.001))
    ctx.model.add(place(drop, p1, n1).rigid("spine_03"))

    def hang(*q, k=15, off=0.0052):
        """Chain through front view points, laid on the chest."""
        q = catmull(np.array(q, float), k)
        z = []
        for x, y in q:
            h = max((0.3 - v for v in (body((x + dx, y + dy, 0.3), (0, 0, -1), 0.5) for dx in (-0.004, 0.004) for dy in (-0.004, 0.004)) if np.isfinite(v)), default=0.05)
            z.append(h)
        z = np.convolve(np.pad(z, 2, mode="edge"), [0.1, 0.2, 0.4, 0.2, 0.1], "valid")
        return np.column_stack([q, z + off])

    out = [chain(hang((0.0150, 1.3640), (0.0270, 1.3550), (0.0420, 1.3455), (0.0600, 1.3385), (0.0780, 1.3325), (0.0960, 1.3280)), 0.0118, 0.0013, ctx.dark_chain),
           chain(hang((0.0590, 1.3960), (0.0610, 1.3840), (0.0680, 1.3680), (0.0780, 1.3520), (0.0900, 1.3380), (0.0980, 1.3300), k=13, off=0.0085), 0.0105, 0.0013, ctx.dark_chain)]
    out.append(chain(catmull([(0.0995, 1.3350, 0.0715), (0.1035, 1.3180, 0.0680), (0.1130, 1.3065, 0.0600), (0.1245, 1.3060, 0.0530), (0.1335, 1.3160, 0.0405), (0.1355, 1.3260, 0.0320)], 11), 0.0105, 0.0013, ctx.dark_chain))
    # Stud at the corner of the pauldron, where the three chains meet.
    out.append(place(_steel(ctx, gem(rhombus(0.0170, 0.0230), 0.0050, table=0.35, depth=0.004)), np.array([0.1020, 1.3450, 0.0735]), unit([-0.25, 0.25, 1.0])))
    for c in out:
        c.outline[:] = 0.5
    ctx.model.add_mirrored(*[c.rigid("spine_03") for c in out])


class _Table:
    """Samples an expensive surface once on its own grid and interpolates in between."""

    def __init__(self, f, us, vs):
        self.us, self.vs = np.asarray(us, float), np.asarray(vs, float)
        self.g = f(*np.meshgrid(self.us, self.vs, indexing="ij"))

    def __call__(self, u, v):
        from kit.ink import _bilinear
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        return _bilinear(self.us, self.vs, self.g, u, v)

