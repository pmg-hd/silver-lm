"""Trousers, breeches and skirts; the shoes are in bottoms_shoes.py.

Trousers are two grids per leg, joined at the seams: the outer one runs from the waist to the hem,
the inner one from the crotch. Both hang from the convex hull of the body, so they never cling."""

import numpy as np

import fabric
import garments
from figure import FEMALE
from kits import bgeo
from piece import Piece
from pieces import bottoms_sheet as sheet
from pieces import bottoms_shoes

smoothstep, lerp, unit = bgeo.smoothstep, bgeo.lerp, bgeo.unit
bump = sheet.bump
WAIST, CROTCH = 1.045, .796


def build(fig):
    sheet.measure(fig)
    return [straight(fig), linen(fig), work(fig), breeches(fig), fitted(fig), long_skirt(fig), pleated(fig), layered(fig), *bottoms_shoes.shoes(fig)]


# --- trousers --------------------------------------------------------------------------------------

def trousers(fig, rows, width, near, folds, paint, waist=.005, outer=26, inner=11, mat="cloth_main", dips=.012, seat=None, density=1.0):
    """rows    (height, distance added to the profile, 1 for rows of the inside) from the waist down
    width   function (y, azimuth) -> radius the leg wants to have; the body may ask for more
    near    distance to the skin that is always kept: number or function of y
    folds   function (y, azimuth, s) -> metres; s = 0..1 around, for the painter also the depth"""
    rows = np.asarray(rows, float)
    y0 = rows[:, 0]
    y0 = np.where(np.arange(len(y0)) == np.argmin(np.abs(y0 - CROTCH)), CROTCH, y0)
    start = int(np.flatnonzero(y0 == CROTCH)[0])
    hem = int(np.argmin(np.where(rows[:, 2] > 0, 9, y0)))
    near = near if callable(near) else (lambda y, k=near: np.full_like(y, k))

    def patch(az, turn, wide, first, crotch):
        Y = np.broadcast_to(y0[first:], (len(az), len(y0) - first))
        A, T, W = (np.broadcast_to(np.asarray(x, float)[:, None], Y.shape) for x in (az, turn, wide))
        extra = np.broadcast_to(rows[first:, 1], Y.shape)
        blend = smoothstep(0, 1, np.clip((CROTCH + .012 * np.abs(np.sin(np.radians(A))) - Y) / W, 0, 1)) if not crotch else smoothstep(0, 1, np.clip((CROTCH - Y) / W, 0, 1))
        wave = folds(Y, T)
        dip = np.clip(-wave / dips, 0, 1)

        def make(b):
            y, trunk = sheet.level(b, Y), sheet.trunks(fig)[b.name]
            leg = sheet.legs(fig)[b.name]
            r = leg.radius(np.minimum(y, sheet.level(b, .835)), T) + near(Y)
            want = width(Y, T) * (b.p("calf_l")[1] / .506)
            h = .012
            r = np.where(np.abs(r - want) < h, (r + want) / 2 + (r - want) ** 2 / (4 * h) + h / 4, np.maximum(r, want))
            down = leg.point(y, T, r + wave + extra)
            down[..., 0] = np.maximum(down[..., 0], .0015 + .10 * np.clip(sheet.level(b, CROTCH) - y, 0, .4))
            if crotch:
                f, k = (trunk.point(sheet.level(b, CROTCH), a, waist)[2] for a in (0.0, 180.0))
                x = np.linspace(0, 1, len(az))[:, None]
                up = np.stack([0 * Y, y - .010 * np.sin(np.pi * x), lerp(k, f, x) + 0 * Y], -1)
            else:
                up = trunk.point(y, A, waist + extra + wave * smoothstep(1.02, .93, Y) * (np.sin(np.radians(A)) if seat is None else 1))
            return lerp(up, down, blend[..., None])
        attrs = {"az": T, "y": Y, "turn": A if not crotch else T, "fold": wave}
        near_crotch = bump(Y, CROTCH, .045) * (1 if crotch else np.maximum(bump(A, 0, 22), bump(A, 180, 22)))
        ink = .9 * (1 - np.clip(1.3 * near_crotch, 0, 1)) * (rows[None, first:, 2] == 0) * (np.arange(len(rows) - first) < hem - first)
        return sheet.Patch(sheet.every(fig, make), mat, paint, attrs=attrs, dip=dip, hem=hem - first, density=density, outline=ink)

    a = np.linspace(0, 180, outer)
    # The inner grid goes on from the back seam to the front one.
    b = np.linspace(215, 325, inner)
    left = [patch(a, np.interp(a, [0, 90, 180], [-35, 90, 215]), .055 + .080 * np.sin(np.radians(a)), 0, False),
            patch(b, b, np.full(inner, .050), start, True)]
    # Both have to meet along the seams, where they are blended in different ways.
    x = np.linspace(0, 1, inner)[:, None, None]
    for n, g in left[1].grids.items():
        o = left[0].grids[n][:, start:]
        g += (1 - x) ** 2 * (o[-1] - g[0]) + x ** 2 * (o[0] - g[-1])
    return left + sheet.mirror(left)


def rungs(top, hem, step, tight=(), turn=.045, thick=.003):
    """Rows from the waist to the hem, closer around the heights `tight`, then the inside."""
    y = [top]
    while y[-1] > hem + step * .6:
        k = min([1.0] + [.5 + .5 * min(abs(y[-1] - t) / .06, 1) for t in tight])
        y.append(y[-1] - step * k)
    y[-1] = hem
    out = [(v, 0, 0) for v in y]
    # The inside has the rows of the outside, or its folds would come through.
    inside = sorted({v for v in y if hem < v < hem + turn + step * .5})
    return out + [(hem + .0004, -thick, 1)] + [(v, -thick - .001, 1) for v in inside]


def creases(y, a, knee=.0045, ankle=.006, hip=.0035, ankle_at=.13, seed=0.0):
    """What makes trousers read as cloth: drapes behind and over the knee, a break above the shoe and
    drags that start at the crotch."""
    r = np.radians(a)
    back, front = .5 - .5 * np.cos(r), .5 + .5 * np.cos(r)
    ridge = lambda x: 1 - 2 * (.5 + .5 * np.cos(x)) ** 2.2
    k = knee * bump(y, .50, .075) * ridge((y + .020 * np.sin(r + seed) + .012 * front) * 2 * np.pi / .046) * (.35 + .65 * back)
    k = k + ankle * smoothstep(ankle_at + .13, ankle_at, y) * ridge((y + .018 * np.sin(r * 2 + 1.3 + seed) + .010 * front) * 2 * np.pi / .052)
    drag = (y - .80) - .13 * np.cos(r + .5)
    return k + hip * bump(y, .77, .10) * front * ridge(drag * 2 * np.pi / .060)


def _tailored(kind, back=True, crease=False, patch=False, hem=.022, lace=False):
    """Painter of trousers: waistband, side seams, pockets, fly, hems."""
    def paint(d):
        f = sheet.woven(d, kind)
        y, a, along, top = d["y"], d["turn"], d["along"], d["top"]
        outer = d["az"] < 214
        side = (d["az"] - 90) / 57.3 * .08
        fabric.seam(f, np.where(outer, side, 1), 0, .0014, .0006)
        if not lace:
            fabric.stitches(f, np.where(outer, side, 1), top, .006, colour=(1, 1, 1))
        band = np.where(outer, y, 0)
        f["height"] += .0010 * smoothstep(WAIST - .0405, WAIST - .0385, band)
        fabric.shade(f, .5 * fabric.line(band, WAIST - .041, .0024))
        fabric.stitches(f, band, along, WAIST - .0365), fabric.stitches(f, band, along, WAIST - .004)
        # Fly and slanted pockets.
        x = a / 57.3 * .105
        fly = (y > .895) & (y < WAIST - .042) & outer
        fabric.stitches(f, np.where(fly, x, 1), y, .024 - .018 * np.exp(-((y - .895) / .018) ** 2))
        slot = (y - .925) - 1.15 * (x - .150)
        inside = outer & (y > .915) & (y < WAIST - .042) & (x > .06) & (x < .20)
        fabric.shade(f, .8 * fabric.line(np.where(inside, slot, 1), 0, .0030))
        f["height"] -= .0012 * fabric.line(np.where(inside, slot, 1), 0, .0035)
        fabric.stitches(f, np.where(inside, slot, 1), y, -.0075)
        if back:
            w, h = np.abs(x - .215) - .040, np.abs(y - .895 + .010 * bump(np.abs(x - .215), 0, .02)) - .045
            box = np.where(outer, np.maximum(w, h), 1)
            f["height"] += .0008 * smoothstep(.0006, -.0006, box)
            fabric.shade(f, .45 * fabric.line(box, .0010, .0024))
            fabric.stitches(f, box, x + y, -.0055)
        if crease:
            fabric.shade(f, .10 * bump(d["az"], 0, 7) * smoothstep(.86, .76, y)), fabric.tint(f, (1, 1, 1), .25 * bump(d["az"], 5, 3) * smoothstep(.86, .76, y))
        if patch:
            # A sewn-on piece over the knee.
            u, v = (d["az"] - 6) / 57.3 * .075, y - .500
            box = np.maximum(np.abs(u) - .043, np.abs(v) - .062) + .010 * smoothstep(-.02, .0, np.abs(u) - .043) * smoothstep(-.02, .0, np.abs(v) - .062)
            f["height"] += .0012 * smoothstep(.0008, -.0008, box)
            fabric.tint(f, (.80, .80, .84), .55 * smoothstep(.0006, -.0006, box))
            fabric.shade(f, .55 * fabric.line(box, .0010, .0026))
            fabric.stitches(f, box, u + v, -.006, .007, .0014)
        return sheet.finish(f, d, hem)
    return paint


def dressed(fig, name, patches, hides, tags=(), extra=(), soft=1, forbids=()):
    return Piece(name, [*sheet.sew(fig, patches, lambda p: sheet.leg_weights(fig, p), soft), *extra], hides=hides, tags=list(tags), forbids=list(forbids))


def straight(fig):
    """Tailored trousers that fall over the shoe."""
    width = lambda y, a: np.interp(y, [.05, .30, .50, .80], [.071, .070, .074, .082]) + .012 * bump(a % 360, 0, 40) * smoothstep(.14, .05, y)
    rows = rungs(WAIST, .046, .0215, (.50, .10))
    p = trousers(fig, rows, width, lambda y: np.interp(y, [.3, .6, .9], [.021, .014, .008]), lambda y, a: creases(y, a, ankle_at=.10), _tailored("wool", crease=True))
    return dressed(fig, "bottom:straight", p, ["hips", "thighs", "knees", "calves"], ["fine"])


def linen(fig):
    """Wide, light trousers with deep vertical folds, tied with a cord."""
    def width(y, a):
        out = np.sin(np.radians(a))
        return np.interp(y, [.05, .30, .60, .82], [.106, .100, .096, .086]) + .016 * out * smoothstep(.75, .1, y)

    def folds(y, a):
        r = np.radians(a)
        p = 7 * r + .9 * np.sin(2 * r + .6) + 1.2 * np.sin(y * 5.0)
        wave = 1 - 2 * (.5 + .5 * np.cos(p)) ** 1.8
        return .0115 * wave * smoothstep(.86, .38, y) * (.8 + .2 * np.sin(3 * r)) + .4 * creases(y, a, ankle=.0, seed=1.0)

    def paint(d):
        f = sheet.woven(d, "linen", .6, .42)
        y, outer = d["y"], d["az"] < 214
        band = np.where(outer, y, 0)
        # Gathered by the cord in the waistband.
        g = .5 + .5 * np.sin(d["along"] * 2 * np.pi / .0125 + 2 * np.sin(d["along"] * 40))
        fabric.shade(f, .38 * g ** 3 * smoothstep(.93, 1.0, band))
        f["height"] += .0010 * g * smoothstep(.93, 1.0, band) + .0012 * smoothstep(WAIST - .034, WAIST - .032, band)
        fabric.shade(f, .5 * fabric.line(band, WAIST - .034, .0022))
        side = (d["az"] - 90) / 57.3 * .09
        fabric.seam(f, np.where(outer, side, 1), 0, .0014, .0006)
        e = np.abs(d["down"])
        fabric.band(f, e, .046, .050, (.72, .74, .82)), fabric.band(f, e, .054, .064, (.72, .74, .82)), fabric.band(f, e, .068, .072, (.72, .74, .82))
        return fabric.hem(f, e, d["along"], .036)
    p = trousers(fig, rungs(WAIST, .066, .023, (.12,)), width, .014, folds, paint, outer=34, inner=14)
    piece = dressed(fig, "bottom:linen", p, ["hips", "thighs", "knees", "calves"], ["plain"])
    host = piece.parts[0]
    ends = []
    for s, drop, sway in ((1, .115, .010), (-1, .098, .016)):
        y = np.linspace(WAIST - .018, WAIST - .018 - drop, 7)
        q = sheet.trunks(fig)["base"].point(sheet.level(fig.base, y), s * np.linspace(1, 5, 7) + s * sway * 57 * np.sin(np.linspace(0, 2.4, 7)), .0078)
        q[:, 0] += s * .004
        ends.append(sheet.cord(q, .0026, 6, "cloth_accent", lambda d: fabric.cloth(d, "cotton"), scale=[1, 1, 1, 1, 1, 1.7, 1.5]).ride(host))
    ends.append(sheet.block((.013, .011, .007), sheet.trunks(fig)["base"].point(sheet.level(fig.base, WAIST - .018), 0, .0070), r=.7, mat="cloth_accent", paint=lambda d: fabric.cloth(d, "cotton")).rigid_ride(host))
    piece.parts += ends
    return piece


def work(fig):
    """Sturdy trousers, patched at the knees and turned up at the hem."""
    width = lambda y, a: np.interp(y, [.12, .30, .50, .80], [.075, .076, .080, .086])
    y = [r for r in rungs(WAIST, .222, .021, (.50,)) if not r[2]]
    rows = y + [(.220, .0015, 0), (.219, .0066, 0), (.200, .0086, 0), (.180, .0086, 0), (.160, .0080, 0), (.1475, .0070, 0), (.144, .0045, 0), (.1445, .0010, 1), (.160, .0010, 1), (.180, .0005, 1), (.200, .0, 1)]
    base = _tailored("canvas", patch=True, hem=.001)

    def paint(d):
        f = base(d)
        cuff = smoothstep(.2215, .2195, d["y"])
        fabric.tint(f, (.985, .98, .97), .55 * cuff)
        fabric.shade(f, .55 * fabric.line(d["y"], .2225, .003))
        return fabric.stitches(f, d["y"], d["along"], .212, .007, .0013)
    p = trousers(fig, rows, width, lambda y: np.interp(y, [.3, .6, .9], [.023, .016, .009]), lambda y, a: creases(y, a, .006, .007, .0045, .23, .7), paint)
    return dressed(fig, "bottom:work", p, ["hips", "thighs", "knees"], ["work"])


def breeches(fig):
    """Full breeches gathered below the knee, with stockings."""
    width = lambda y, a: np.interp(y, [.420, .440, .475, .53, .62, .82], [.055, .058, .074, .089, .094, .088])

    def folds(y, a):
        r = np.radians(a)
        p = 11 * r + .8 * np.sin(3 * r)
        g = 1 - 2 * (.5 + .5 * np.cos(p)) ** 1.6
        return .0085 * g * smoothstep(.62, .49, y) * smoothstep(.438, .462, y) + creases(y, a, 0, 0, .0035)

    def paint(d):
        f = _tailored("cotton", back=False, hem=.001)(d)
        k = smoothstep(.439, .436, d["y"])
        f["height"] += .0012 * k
        fabric.shade(f, .5 * fabric.line(d["y"], .4385, .0026))
        # Two buttons at the side of the band.
        for h in (.428, .411):
            r = np.hypot((d["az"] - 84) / 57.3 * .062, d["y"] - h)
            fabric.tint(f, (1, .99, .95), smoothstep(.0062, .0052, r)), fabric.shade(f, .7 * fabric.line(r, .0062, .0016))
            f["height"] += .0016 * smoothstep(.0062, .0046, r)
        return f
    y = [r for r in rungs(WAIST, .440, .0195, (.47,)) if not r[2]]
    rows = y + [(.436, .001, 0), (.418, .001, 0), (.4005, .0005, 0), (.398, -.001, 0), (.3985, -.004, 1), (.43, -.005, 1)]
    p = trousers(fig, rows, width, lambda y: np.interp(y, [.42, .50, .9], [.0095, .014, .008]), folds, paint)

    def knit(d):
        f = fabric.cloth(d, "knit", .3)
        rib = .5 + .5 * np.cos(d["along"] * 2 * np.pi / .0052)
        f["height"] += .0003 * rib
        fabric.shade(f, .22 * (1 - rib))
        # A clock: the small ornament at the ankle.
        u, v = (np.abs(d["az"]) - 90) / 57.3 * .040, d["y"]
        k = fabric.line(np.abs(u), .0045 * smoothstep(.24, .16, v), .0016) * (v < .24) + smoothstep(.0062, .005, np.abs(u) + np.abs(v - .25))
        return fabric.tint(f, (.74, .74, .82), .85 * k)
    hose = sheet.tube(fig, [(v, .0050) for v in np.linspace(.45, .072, 22)], 24, paint=knit, mat="cloth_second", density=.7, weights=lambda q: sheet.leg_weights(fig, q, True))
    return dressed(fig, "bottom:breeches", p + [hose] + sheet.mirror([hose], len(p)), ["hips", "thighs", "knees", "calves"], ["fine"], forbids=["shoes:sandals", "shoes:wrapped"])


def fitted(fig):
    """Close trousers for riding and long walks: they go into every boot."""
    width = lambda y, a: np.interp(y, [.05, .45, .8], [0, .02, .06])
    p = trousers(fig, rungs(WAIST, .082, .021, (.50, .17, .12)), width, lambda y: np.interp(y, [.10, .20, .34, .40, .50, .75, .9], [-.0010, -.0020, -.0010, .0045, .0075, .0090, .008]),
                 lambda y, a: creases(y, a, .0032, .0, .0028, seed=2.0), _tailored("cotton", hem=.012), density=.9)
    return dressed(fig, "bottom:fitted", p, ["hips", "thighs", "knees", "calves"], [], forbids=["shoes:sandals"])


# --- skirts ----------------------------------------------------------------------------------------

def hang(fig, rows, wave, paint, lining, columns=144, parts=3, mat="cloth_main", dip=None, tilt=0.0, density=1.0, dense_lining=.35):
    """A closed skirt on the springs. `rows`: (height, distance to the hull, fold amplitude 0..1);
    `wave(theta, y)` -> -1..1; every one of the `parts` sectors shares the texels of the first."""
    rows = np.asarray(rows, float)
    th = np.linspace(0, 2 * np.pi, columns + 1)
    whole = rows[:, 0]          # from the waist down

    def surface(rows, inset=0.0):
        A, Y = np.meshgrid(th, rows[:, 0], indexing="ij")
        off, amp = (np.broadcast_to(rows[:, k], Y.shape) for k in (1, 2))
        w = wave(A, Y)

        def make(b):
            k = b.p("pelvis")[1] / FEMALE["pelvis"][1]
            y = (Y - tilt * smoothstep(1.0, rows[:, 0].min(), Y) * (.5 - .5 * np.cos(A))) * k
            p = sheet.trunks(fig)[b.name].point(np.maximum(sheet.level(b, Y), sheet.level(b, .84)), np.degrees(A))
            r = np.hypot(p[..., 0], p[..., 2] + .012)
            # Hangs from the widest place above.
            q = sheet.trunks(fig)[b.name].point(np.maximum(sheet.level(b, whole[None]), sheet.level(b, .84)), np.degrees(th)[:, None])
            wide = np.maximum.accumulate(np.hypot(q[..., 0], q[..., 2] + .012), axis=1)[:, np.abs(whole[:, None] - rows[None, :, 0]).argmin(0)]
            # Under the hem of a top only: a belly would push it through the top.
            r = lerp(r, wide, smoothstep(.965, .86, Y)) + off + amp * w - inset
            return np.stack([r * np.sin(A), y, -.012 + r * np.cos(A)], -1)
        return sheet.every(fig, make), w, A, Y

    def cut(grids, mat, paint, w, A, Y, flip, share, density, hem=None, ink=None):
        n, out = columns // parts, []
        for i in range(parts):
            c = slice(i * n, i * n + n + 1)
            out.append(sheet.Patch({k: g[c] for k, g in grids.items()}, mat, paint, flip, attrs={"az": np.degrees(A[c]), "y": Y[c], "fold": w[c]},
                                   dip=np.clip(-w[c], 0, 1) * np.clip(rows[:, 2].max() and np.interp(Y[c], rows[::-1, 0], rows[::-1, 2] / rows[:, 2].max()), 0, 1),
                                   twin=None if i == 0 else 0, density=density, share=share, hem=hem, outline=ink))
        return out
    outside = cut(*_order(surface(rows), mat, paint), False, None, density)
    # Its rows are rows of the outside, so that both bend at the same places. The hips need none.
    first = int(np.argmax(rows[:, 0] < max(.88, rows[-2, 0])))
    inner = rows[np.unique(np.linspace(first, len(rows) - 1, lining).round().astype(int))][::-1]
    # It hangs on the same springs as the cloth in front of it, and further up it is smooth.
    front = surface(inner)[0]["base"]
    up = smoothstep(0, .16, inner[:, 0] - rows[-1, 0])
    inner[:, 1] -= .012 * up + inner[:, 2] * up
    inner[:, 2] *= 1 - up
    g, w, A, Y = surface(inner, .0045)
    # The first row of the lining closes the hem.
    edge = surface(rows[-1:])[0]
    g = {k: np.concatenate([edge[k], q], 1) for k, q in g.items()}
    w, A, Y = (np.concatenate([x[:, :1], x], 1) for x in (w, A, Y))
    inside = cut(g, mat, paint, w, A, Y, False, 1, dense_lining, 0, 0.0)
    front = np.concatenate([edge["base"], front], 1)
    n = columns // parts
    for i, p in enumerate(inside):
        q = front[i * n:i * n + n + 1].reshape(-1, 3)
        # Seen when the hem turns over: in shade, not black.
        p.dip, p.attrs["ao"] = None, np.full(p.attrs["az"].shape, .80)
        p.weights = lambda _, q=q: garments.skirt_weights(fig, q, "closed")
    return outside, inside


def _order(s, mat, paint):
    g, w, A, Y = s
    return g, mat, paint, w, A, Y


def skirt_parts(fig, *layers):
    """Every layer: (outside, inside) of `hang`."""
    parts = []
    for group in layers:
        for patches in group:
            parts += sheet.sew(fig, patches, lambda p: garments.skirt_weights(fig, p, "closed"))
    return parts


def waistband(f, d, height=.034, at=WAIST):
    k = smoothstep(at - height - .001, at - height + .001, d["y"])
    f["base"] = lerp(f["base"], np.broadcast_to(np.float32([.94, .935, .93]), f["base"].shape), (.75 * k)[:, None])
    f["height"] = f["height"] * (1 - k) + .0012 * k
    fabric.shade(f, .6 * fabric.line(d["y"], at - height - .0012, .0030))
    fabric.stitches(f, d["y"], d["along"], at - height + .004)
    return fabric.stitches(f, d["y"], d["along"], at - .004)


def valley(p, sharp=1.8):
    return 1 - 2 * (.5 + .5 * np.cos(p)) ** sharp


def ladder(top, hem, n, power=1.0):
    return top + (hem - top) * np.linspace(0, 1, n) ** power


def below(y, hem):
    """0 above the hem of a top .. 1 at the hem of the skirt: it only opens where no top lies over it."""
    return np.clip((.945 - y) / (.945 - hem), 0, 1)


def long_skirt(fig):
    """To the ankles: small gathers at the waist run together into deep folds. Embroidered border."""
    def wave(t, y):
        s = smoothstep(.98, .62, y)
        fine = valley(27 * t + .7 * np.sin(3 * t), 1.4)
        deep = valley(12 * t + .9 * np.sin(3 * t + .4) + .35 * np.sin(6 * t + 1.0) + .5 * np.sin(4.0 * y))
        return lerp(.55 * fine, deep, s) * (.82 + .18 * np.sin(3 * t + 1.0))
    y = np.r_[WAIST, WAIST - .018, WAIST - .034, ladder(WAIST - .046, .115, 20)]
    amp = np.where(y > WAIST - .036, 0, .0022 + .0195 * below(y, .115) ** .9)
    # Wide enough at the knee for a stride.
    rows = np.column_stack([y, .0045 + .128 * below(y, .115) ** .85, amp])

    def paint(d):
        f = waistband(sheet.woven(d, "cotton", .5, .50), d)
        e = np.abs(d["down"])
        cool = (.70, .74, .86)
        fabric.band(f, e, .030, .034, cool), fabric.band(f, e, .094, .098, cool), fabric.band(f, e, .103, .1045, cool)
        zone = smoothstep(.033, .036, e) * smoothstep(.095, .092, e)
        size = _whole(d, .046)
        fabric.embroider(f, d["along"], e - .064, lambda u, v: zone * sprig(u, v, size), cool)
        return fabric.hem(f, e, d["along"], .024)
    piece = Piece("bottom:long_skirt", skirt_parts(fig, hang(fig, rows, wave, paint, 11, 144)), hides=["hips", "thighs", "knees"], tags=["f", "long"], forbids=["shoes:tall"])
    return piece


def _whole(d, size):
    """Repeat of a pattern that fits the sector it is painted on."""
    wide = float(np.max(d["along"]))
    return wide / max(round(wide / size), 1)


def sprig(u, v, size):
    """A row of leaves on a waving stem."""
    x = (u / size) % 1
    stem = .011 * np.sin(2 * np.pi * x)
    k = fabric.line(v, stem, .0026)
    for at, side in ((.17, 1), (.42, 1), (.67, -1), (.92, -1)):
        a, b = ((x - at + .5) % 1 - .5) * size, v - .011 * np.sin(2 * np.pi * at) + side * .009
        p, q = (a + b * side * .6), (b - a * side * .6)
        k = np.maximum(k, smoothstep(1.0, .8, np.hypot(p / .0040, q / .0085)))
    dot = np.hypot(((x + .5) % 1 - .5) * size, v - .020)
    return np.maximum(k, smoothstep(.0042, .0032, dot))


def pleated(fig):
    """Knife pleats to below the knee, sewn down over the hips."""
    count = 30        # seven columns each

    def wave(t, y):
        x = (t * count / (2 * np.pi)) % 1
        # A long slope and a short way back under the next pleat.
        return np.where(x < 6 / 7 + 1e-6, -1 + 2 * x * 7 / 6, 1 - 14 * (x - 6 / 7))
    y = np.r_[WAIST, WAIST - .018, WAIST - .034, ladder(WAIST - .042, .325, 15)]
    amp = np.where(y > WAIST - .036, 0, .0022 + .0130 * below(y, .325) ** .9)
    rows = np.column_stack([y, .0050 + .094 * below(y, .325) ** .85, amp])

    def paint(d):
        f = sheet.woven(d, "wool", .3, .0)
        x = (d["az"] / 360 * count) % 1
        low = smoothstep(WAIST - .036, WAIST - .05, d["y"])
        fabric.shade(f, .75 * low * (smoothstep(.16, .0, x) * .55 + smoothstep(.855, .885, x) * .9), (.62, .62, .74))
        fabric.tint(f, (1, 1, 1), .5 * low * bump(x, .825, .035))
        f = waistband(f, d)
        e = np.abs(d["down"])
        fabric.band(f, e, .040, .050, (.66, .68, .80)), fabric.band(f, e, .058, .062, (.66, .68, .80))
        return fabric.hem(f, e, d["along"], .016)
    parts = skirt_parts(fig, hang(fig, rows, wave, paint, 5, 210, 5))
    return Piece("bottom:pleated", parts, hides=["hips", "thighs"], tags=["f", "fine"])


def layered(fig):
    """Three tiers, each gathered under the seam of the one above."""
    tiers = [(WAIST, .775, 15), (.790, .520, 21), (.535, .235, 30)]
    layers = []
    for i, (top, hem, count) in enumerate(tiers):
        def wave(t, y, i=i, top=top, hem=hem, count=count):
            s = smoothstep(top, hem + .10, y)
            fine = valley(count * 2 * t + .8 * np.sin(3 * t + i), 1.3)
            return lerp(.45 * fine, valley(count * t + .9 * np.sin(3 * t + 1.7 * i) + .35 * np.sin(6 * t + i)), s)
        head = [WAIST, WAIST - .018, WAIST - .034] if i == 0 else []
        y = np.r_[head, ladder(top if i else WAIST - .046, hem, 9)]
        t = (top - y) / (top - hem)
        amp = np.where((y > WAIST - .036) & (i == 0), 0, .0022 + (.010, .0125, .0145)[i] * (below(y, .775) if i == 0 else t) ** .7)
        # Every tier starts inside of the one above and ends outside of the next one.
        off = .0045 + .100 * below(y, .235) ** 1.15 + (.013 + .008 * i) * (below(y, .775) if i == 0 else t) - (.011 if i else 0) * (1 - t)
        rows = np.column_stack([y, off, amp])

        def paint(d, i=i):
            f = sheet.woven(d, "cotton", .5, .5)
            if i == 0:
                f = waistband(f, d)
            else:
                fabric.shade(f, .5 * smoothstep(.030, .012, d["top"]))
            e = np.abs(d["down"])
            # Lace: a row of small arches and holes.
            size = _whole(d, .016)
            u = ((d["along"] / size) % 1 - .5) * size
            fabric.band(f, e, .0215, .0235, (.70, .72, .84))
            fabric.embroider(f, u, e - .012, lambda a, b: np.maximum(fabric.line(np.hypot(a, b + .004), .0062, .0020), smoothstep(.0026, .0018, np.hypot(a, b + .003))), (.70, .72, .84))
            return fabric.hem(f, e, d["along"], .004)
        layers.append(hang(fig, rows, wave, paint, 5, (84, 111, 135)[i], 3, "cloth_second" if i == 1 else "cloth_main"))
    return Piece("bottom:layered", skirt_parts(fig, *layers), hides=["hips", "thighs", "knees"], tags=["f", "long"])
