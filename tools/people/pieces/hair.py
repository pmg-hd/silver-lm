"""Hairstyles. Every one is a cap combed over the skull with clumps on it; see hair_kit.py for the tools.

`x` grows to her left. Keys of a lock run from the root to the tip."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import hair_kit  # noqa: E402
from hair_kit import BACK, MIDDLE, TAIL_LEFT, Head, Volume, front, lerp, smoothstep, unit  # noqa: E402
from piece import Piece  # noqa: E402

images = hair_kit.images

# Where hair ends on the skull, by azimuth (0 forehead, 90 left ear, 180 nape).
_AZ = [0, 18, 40, 58, 72, 82, 92, 112, 126, 140, 160, 180]
SOFT = [34, 33, 30, 22, 7, -6, 10, 12, -8, -30, -41, -43]
MANLY = [31, 33, 35, 28, 12, -8, 8, 12, -4, -26, -39, -42]

# Combed back: no hair in front of the ear, or the strands would cross on their way to the knot.
PULLED = [34, 33, 31, 26, 20, 16, 13, 9, 0, -15, -34, -44]
# The same for knots behind the ear: the tip of the ear is covered.
OVER = [34, 33, 31, 26, 17, 8, 0, -11, -22, -32, -41, -44]
# The same for knots behind the ear: the tip of the ear is covered.

# Hats that lie so close that thicker hair shows through them.
TIGHT_HATS = ["hat:headscarf", "hat:headband"]


def line(kind=SOFT, up=0.0):
    return lambda a: np.interp(np.abs(a), _AZ, kind) + up


def fringe(h, locks, top=66, lift=.004, thick=.0065, tip=(0, .5), **kw):
    """Locks over the forehead. Each: azimuth of the root, x and y half way, x and y of the tip, width."""
    v = h.v
    for i, (az, x1, y1, x2, y2, w) in enumerate(locks):
        up = lift + .0022 * (i % 2)
        lean = (.0032 if x2 >= x1 else -.0032) * (-1 if abs(x2) < abs(x1) and abs(x1) < .03 else 1)
        keys = [v.dome(az, top, 0), v.dome(az * .8 + np.degrees(np.arctan2(x1, .11)) * .2, 46, up), v.face(x1, y1, up), v.face(lerp(x1, x2, .55) + lean, lerp(y1, y2, .55), up + .001), v.face(x2, y2, up - .003)]
        h.clump(keys, w, **{**dict(shape=(.55, .9, 1.0, .88, 0), thick=thick, lift=lift * .6, t=tip, n=19, sink=.006), **kw})


def around(h, azs, el, bottom, w, lift=.004, curl=0.0, swing=0.0, chains=None, t=None, jitter=.0, top=None, start=.02, **kw):
    """Locks that fall from the crown over the sides and the back down to `bottom` (face space)."""
    v = h.v
    for i, az in enumerate(azs):
        e0 = el + 6 * (i % 2)
        y = (bottom(az) if callable(bottom) else bottom) + h.rng.uniform(-1, 1) * jitter
        up = lift + .0025 * (i % 2)
        a = np.radians(az)
        d = np.array([np.sin(a), 0, np.cos(a)])
        turn = az + swing
        side = 1 if np.sin(a) > 0 else -1
        r = lambda q, yy, off: _wall(v, q, yy, off)
        ys = lerp(v.y + .012, y, np.array([0, .45, .8, 1]))
        keys = [v.dome(az, e0, 0), v.dome(az, 40, up), r(az, ys[0], up), r(az + swing * .3, ys[1], up), r(turn, ys[2], up + curl * .15), r(turn + swing * .4, ys[3], up + curl)]
        ch = () if chains is None else (front(side) + BACK if np.cos(a) > -.25 else BACK) if chains == "auto" else chains
        h.clump(keys, w * h.rng.uniform(.92, 1.08), **{**dict(shape=(.5, .85, 1.0, .85, 0), lift=lift * .6, chains=ch, start=start, t=t, limp=(.35, .6) if ch else None), **kw})


def _wall(v, az, y, off):
    """Point of the volume at an azimuth and a height, also far below the head."""
    a = np.radians(az)
    d = np.array([np.sin(a), 0, np.cos(a)])
    return v._lift(v.cast([0, y, 0], d), off)


def sides(h, spec, chains=True, t=(0, .7), **kw):
    """Locks in front of the ears. Each: side, z and y at the temple, z and y half way, z and y of the
    tip, how far the tip stands off, width."""
    v = h.v
    for s, z0, y0, z1, y1, z2, y2, off, w in spec:
        keys = [v.dome(s * 38, 62, 0), v.dome(s * 58, 38, .004), v.flank(s, z0, y0, .005), v.flank(s, z1, y1, .004), v.flank(s, z2, y2, off)]
        h.clump(keys, w, **{**dict(shape=(.4, .8, 1.0, .9, 0), t=t, chains=front(s) if chains else (), start=.03, limp=(.4, .65), lift=.003, thick=.0065), **kw})


BLUNT = (.45, .85, 1.0, 1.0, .85, .30)

# --- feminine ---------------------------------------------------------------------------------------

def bob(fig):
    """Chin long, straight fringe, tips turned in."""
    h = Head(fig, 3, Volume(wide=.0987, nape=.20, side=-.02), tip=.8)
    h.cap(line(), parting=0, lobes=18)
    around(h, [92, 118, 143, 167, 193, 217, 242, 268], 50, 1.462, .062, lift=.000, curl=-.010, chains="auto", ribs=2, t=(0, .6), shape=BLUNT)
    around(h, [78, 104, 130, 155, 180, 205, 230, 256, 282], 58, lambda a: 1.452 + .012 * abs(np.cos(np.radians(a))), .054, lift=.005, curl=-.012, chains="auto", ribs=2, jitter=.004, shape=BLUNT)
    sides(h, [(s, .012, 1.60, .010, 1.53, .014, 1.455, -.004, .050) for s in (1, -1)] + [(s, .036, 1.60, .037, 1.53, .046, 1.452, -.005, .042) for s in (1, -1)], shape=(.4, .8, 1, .95, .15))
    fringe(h, [(-56, -.066, 1.612, -.071, 1.552, .038), (56, .066, 1.612, .071, 1.552, .038), (-10, -.014, 1.616, -.005, 1.560, .040), (14, .020, 1.616, .024, 1.573, .034),
               (-38, -.050, 1.614, -.049, 1.571, .044), (38, .050, 1.614, .050, 1.570, .046), (-22, -.032, 1.616, -.028, 1.578, .034)])
    return Piece("hair:bob", h.parts, tags=["f", "flat_hair"], forbids=TIGHT_HATS + ["hat:hood"])


def long_curtain(h, rows, w, length, spread=1.0, wave=(0, 0, 0), t=(0, 1), jitter=.03, shape=(.45, .75, .95, 1.0, .95, 0), ribs=2, depth=-.128, **kw):
    """Long hair down the back: `rows` of azimuths, from the layer on the skin to the outer one."""
    v = h.v
    for j, azs in enumerate(rows):
        for i, az in enumerate(azs):
            off = .000 + .006 * j + .002 * (i % 2)
            a = 180 - az                                    # -90..90 across the back, positive to her left
            x = .118 * spread * np.sin(np.radians(np.clip(a, -84, 84)))
            zz = depth - .008 * j + .034 * (abs(x) / .118) ** 2
            end = length + .10 * (abs(a) / 90) ** 2 * (1.3 - length) / .3 + h.rng.uniform(-1, 1) * jitter + .03 * (len(rows) - 1 - j)
            mid = lerp(1.36, end, .5)
            keys = [v.dome(az, 52 + 6 * (i % 2), 0), v.dome(az, 30, .003 + off), _wall(v, az, 1.565, .003 + off), _wall(v, az, 1.51, .004 + off),
                    h.body(x * .98, 1.375, zz + .006), h.body(x * 1.02, mid, zz), h.body(x * .95, end, zz + .004)]
            h.clump(keys, w * h.rng.uniform(.92, 1.08), shape=shape, chains=BACK, start=.03, t=t, ribs=ribs, n=kw.get("n", 22), wrap=.13, wave=(wave[0], wave[1], wave[2] + .13 * i + .3 * j) if wave[0] else wave,
                    limp=(.12, .32), thick=kw.get("thick", .0075), lift=.002)


def long(fig):
    """Straight to the waist, blunt fringe, side locks cut at the chin."""
    h = Head(fig, 5, Volume(wide=.0973, nape=.14, side=-.01))
    h.cap(line(), parting=6, lobes=18)
    long_curtain(h, [np.linspace(104, 256, 7), np.linspace(97, 263, 9)], .066, 1.06)
    sides(h, [(s, .030, 1.60, .030, 1.53, .040, 1.450, .000, .034) for s in (1, -1)])
    # Two longer strands fall over the collarbones.
    for s in (1, -1):
        h.clump([h.v.dome(s * 52, 58, 0), h.v.flank(s, .020, 1.60, .003), h.v.flank(s, .018, 1.52, .003), h.body(s * .096, 1.405, .052), h.body(s * .100, 1.36, .102), h.body(s * .098, 1.31, .142)],
                .040, (.45, .8, 1, .95, .7, 0), chains=front(s), start=.03, limp=(.25, .5), n=20, t=(0, .9), ribs=2)
    fringe(h, [(-58, -.067, 1.612, -.073, 1.550, .036), (58, .067, 1.612, .073, 1.550, .036), (-6, -.008, 1.615, -.011, 1.566, .040), (-26, -.034, 1.614, -.034, 1.572, .040),
               (20, .026, 1.614, .023, 1.570, .040), (-44, -.054, 1.612, -.055, 1.573, .036), (40, .050, 1.612, .051, 1.573, .040), (8, .012, 1.617, .010, 1.578, .024)])
    return Piece("hair:long", h.parts, tags=["f", "flat_hair"], forbids=TIGHT_HATS + ["hat:hood"])


def wavy(fig):
    """Loose waves below the shoulders, parted on her right, a swept fringe."""
    h = Head(fig, 8, Volume(wide=.0994, high=.1263, nape=.12, side=-.05))
    h.cap(line(), parting=-22, lobes=17, relief=.0055)
    long_curtain(h, [np.linspace(104, 256, 6), np.linspace(96, 264, 9)], .062, 1.16, spread=1.12, wave=(.011, 1.7, 0), shape=(.45, .8, .95, 1.0, .9, 0), depth=-.130, n=26)
    for s in (1, -1):
        for k, (z, w) in enumerate(((.034, .036), (.012, .040))):
            h.clump([h.v.dome(s * (44 + 20 * k), 58, 0), h.v.flank(s, z, 1.60, .005), h.v.flank(s, z, 1.52, .008), h.body(s * .102, 1.41, .050 - .03 * k), h.body(s * .108, 1.36, .106 - .02 * k), h.body(s * .100, 1.295, .150)],
                    w, chains=front(s), start=.03, limp=(.25, .5), n=24, wave=(.009, 1.7, .1 + .4 * k), t=(0, 1), ribs=2)
    sweep(h, -22, [(.072, 1.612, .078, 1.545, .036, 40), (.050, 1.620, .063, 1.572, .038, 26), (.024, 1.622, .043, 1.578, .038, 8), (-.001, 1.622, .016, 1.574, .034, -8)], s=1)
    sweep(h, -22, [(-.062, 1.622, -.074, 1.552, .036, -46), (-.046, 1.628, -.055, 1.580, .030, -34)], s=-1)
    return Piece("hair:wavy", h.parts, tags=["f"])


def sweep(h, part, locks, s=1, lift=.005, top=64, **kw):
    """Fringe combed away from a parting at azimuth `part`. Each: x, y half way, x, y of the tip, width, azimuth above."""
    v = h.v
    for i, (x1, y1, x2, y2, w, az) in enumerate(locks):
        up = lift + .002 * (i % 2)
        keys = [v.dome(part + s * 2, 74 - 7 * i if i < 4 else 50, 0), v.dome(lerp(part, az, .55), 58 - 3 * i, up), v.face(x1, y1, up + .002), v.face(lerp(x1, x2, .55) - .004 * s, lerp(y1, y2, .55) - .002, up + .002), v.face(x2, y2, up - .002)]
        h.clump(keys, w, **{**dict(shape=(.5, .92, 1.0, .85, 0), lift=lift * .6, t=(0, .5), n=20, sink=.006), **kw})


def tied(h, tie, kind=PULLED, up=0.0, lobes=22, parting=None, pinch=.004, t=(0, .4), relief=.0032, **kw):
    """Cap combed into a knot at (azimuth, elevation)."""
    h.cap(line(kind, up), whorl=tie, bow=.28, lobes=lobes, reverse=True, parting=parting, pinch=pinch, t=t, relief=relief, rows=18, cols=5, **kw)
    p = h.v.dome(tie[0], tie[1], 0)
    return p, h.v.normal(p)


def tail(h, root, axis, points, width, chains, count=9, t=(.2, 1.0), start=0.0, spread=.7, wave=(0, 0, 0), n=20, ends=.10, ribs=2, thick=None, shape=(.34, .8, 1.0, 1.0, .75, 0)):
    """A tied tail: locks around a core. `points` are its middle line after the root."""
    axis = unit(np.asarray(axis, float))
    a0 = unit(np.cross(axis, [0, 1, .3]))
    b0 = np.cross(a0, axis)
    pts = np.array(points, float)
    L = len(pts)
    for i in range(count):
        a = 2 * np.pi * i / (count - 1) if i else 0
        r = 0 if i == 0 else 1
        o = (a0 * np.cos(a) + b0 * np.sin(a)) * r
        keys = [root - axis * .012 + o * width * .10, root + axis * .012 + o * width * .16]
        side = np.array([1.0, 0, 0])
        for j, q in enumerate(pts):
            f = np.interp(j / max(L - 1, 1), [0, .35, .8, 1], [.24, .40, .36, .14]) * spread / .7
            d = unit((pts[min(j + 1, L - 1)] - pts[max(j - 1, 0)]))
            up = unit(np.cross(d, np.cross([0, .3, -1.0], d)) if abs(d[2]) < .9 else np.array([0, 1.0, 0]))
            sd = np.cross(d, up)
            last = j == L - 1
            stretch = d * (h.rng.uniform(-ends, ends * .3) if last and i else 0)
            keys.append(q + (sd * np.cos(a) + up * np.sin(a) * .7) * r * width * f + stretch)
        n_up = None if i else [0, .1, -1]
        ups = np.array([o if r else -np.array([0, 0, 1.0])] * 2 + [unit(k - q + [0, 0, -1e-4]) for k, q in zip(keys[2:], pts)])
        h.clump(keys, width * (.60 if r else .7), shape=shape, up=ups if r else [0, .15, -1], chains=chains, start=start, t=t, n=n, ribs=ribs, thick=thick or width * .13, wrap=width * .55, gap=.004, free=True,
                wave=(wave[0], wave[1], wave[2] + .07 * i) if wave[0] else wave, rounding=.45)


def wisps(h, spec, **kw):
    """Loose strands at the temples and the nape. Each: side, z, y of the root, z, y of the tip, off, width."""
    for s, z0, y0, z1, y1, off, w in spec:
        keys = [h.v.flank(s, z0, y0 + .03, -.004), h.v.flank(s, z0, y0, .003), h.v.flank(s, lerp(z0, z1, .5), lerp(y0, y1, .5), .005), h.v.flank(s, z1, y1, off)]
        h.clump(keys, w, **{**dict(shape=(.5, 1, .9, .6, 0), n=11, cols=4, t=(0, .7), chains=front(s), start=.02, limp=(.1, .5), free=True, gap=.003, thick=.005), **kw})


def ponytail(fig):
    """High tail with a ribbon, full fringe, loose strands in front of the ears."""
    h = Head(fig, 13, Volume(wide=.093, high=.121, ahead=.1134, behind=.1094, nape=.34, side=.12))
    at, out = tied(h, (180, 44))
    out = unit(out + [0, .35, 0])
    pts = [at + [0, .022, -.052], at + [0, -.026, -.096], at + [0, -.085, -.108], h.body(0, 1.47, -.180), h.body(0, 1.33, -.182), h.body(.004, 1.18, -.166), h.body(.012, 1.02, -.146)]
    tail(h, at + out * .010, out, pts, .108, MIDDLE, wave=(.004, 1.2, 0))
    h.tie(at + out * .012, out, .0165, .013, MIDDLE)
    h.bow(at + out * .014 + [0, .016, 0], [0, .9, -.45], .040, MIDDLE, tails=.075, down=(0, -.4, -1))
    fringe(h, [(-50, -.062, 1.614, -.070, 1.550, .038), (50, .062, 1.614, .071, 1.552, .038), (-32, -.042, 1.616, -.051, 1.570, .042), (34, .042, 1.616, .044, 1.568, .042),
               (-12, -.018, 1.618, -.028, 1.570, .040), (14, .016, 1.618, .008, 1.556, .044), (2, .002, 1.620, -.008, 1.576, .026)], top=62)
    wisps(h, [(s, .036, 1.585, .046, 1.440, .004, .022) for s in (1, -1)] + [(s, .020, 1.585, .022, 1.470, .000, .018) for s in (1, -1)])
    return Piece("hair:ponytail", h.parts, tags=["f"])


def side_tail(fig):
    """Tail over her left ear, fringe combed to the same side."""
    h = Head(fig, 17, Volume(wide=.0937, high=.121, ahead=.1134, behind=.111, nape=.34, side=.10))
    at, out = tied(h, (118, 26), parting=-28)
    out = unit(out + [.2, .1, 0])
    pts = [at + out * .045 + [0, -.006, 0], h.body(.150, 1.50, -.066), h.body(.168, 1.40, -.074), h.body(.172, 1.28, -.080), h.body(.168, 1.16, -.082), h.body(.160, 1.05, -.076)]
    tail(h, at + out * .006, out, pts, .092, TAIL_LEFT, wave=(.006, 1.3, .2), start=0)
    h.tie(at + out * .010, out, .0155, .013, TAIL_LEFT)
    h.bow(at + out * .014 + [0, .010, .012], [.6, .3, .75], .036, TAIL_LEFT, tails=.070)
    sweep(h, -28, [(.068, 1.612, .075, 1.553, .034, 40), (.046, 1.620, .060, 1.572, .036, 24), (.020, 1.622, .040, 1.578, .036, 8), (-.006, 1.622, .012, 1.572, .034, -8)], s=1)
    sweep(h, -28, [(-.064, 1.618, -.074, 1.548, .034, -48), (-.048, 1.626, -.052, 1.580, .028, -36)], s=-1)
    wisps(h, [(s, .036, 1.585, .046, 1.440, .004, .022) for s in (1, -1)])
    return Piece("hair:side_tail", h.parts, tags=["f"])


def braid(fig):
    """One plait down the back, centre parting."""
    h = Head(fig, 19, Volume(wide=.0937, high=.121, ahead=.1134, behind=.111, nape=.30, side=.08))
    at, out = tied(h, (180, -24), parting=0, lobes=20)
    pts = [at + out * .000, at + out * .020 + [0, -.022, 0], h.body(0, 1.385, -.124), h.body(0, 1.28, -.136), h.body(0, 1.14, -.140), h.body(0, .99, -.138)]
    end, tan, up = h.plait(pts, .056, 7.5, MIDDLE, steps=12, t=(.2, .95), tail=.085)
    h.tie(end, tan, .0125, .012, MIDDLE)
    h.bow(end + [0, 0, -.012], [0, 0, -1], .030, MIDDLE, tails=.05)
    middle_fringe(h)
    wisps(h, [(s, .034, 1.585, .044, 1.432, .004, .022) for s in (1, -1)])
    return Piece("hair:braid", h.parts, tags=["f", "flat_hair"], forbids=["hat:hood"])


def middle_fringe(h, y=0.0, w=1.0, lift=.005):
    """Curtains to both sides of a centre parting."""
    for s in (1, -1):
        sweep(h, 0, [(s * .062, 1.620, s * .076, 1.540 + y, .034 * w, s * 40), (s * .042, 1.630, s * .061, 1.572 + y, .036 * w, s * 26), (s * .018, 1.634, s * .036, 1.583 + y, .030 * w, s * 12)], s=s, lift=lift)


def twin_braids(fig):
    """Two low plaits over the collarbones."""
    h = Head(fig, 23, Volume(wide=.0944, high=.121, ahead=.1126, behind=.1102, nape=.30, side=.06))
    # Two halves, each combed to its own knot behind the ear.
    halves(h, (128, -26))
    for s in (1, -1):
        at = h.v.dome(s * 128, -26, .004)
        pts = [at + [-s * .004, .010, .004], at + [s * .010, -.024, .012], h.body(s * .100, 1.415, .018), h.body(s * .104, 1.365, .094), h.body(s * .102, 1.29, .150), h.body(s * .098, 1.20, .160)]
        end, tan, up = h.plait(pts, .042, 5.0, front(s), steps=11, sides=8, t=(.2, .95), tail=.06, up=[s * .5, .25, .8], start=.02)
        h.tie(end, tan, .010, .010, front(s))
        h.tie(at + [s * .009, -.018, .010], unit(np.array([s * .25, -1, .30])), .0195, .012)
    fringe(h, [(-48, -.060, 1.614, -.070, 1.550, .038), (48, .060, 1.614, .070, 1.550, .038), (-6, -.010, 1.618, -.002, 1.560, .042), (-28, -.036, 1.616, -.040, 1.570, .044), (26, .034, 1.616, .036, 1.568, .046),
               (10, .014, 1.620, .018, 1.578, .024)], top=62)
    return Piece("hair:twin_braids", h.parts, tags=["f", "flat_hair"], forbids=["hat:hood"])


def halves(h, tie, **kw):
    """Cap in two halves, combed from the middle to a knot on each side."""
    for s in (1, -1):
        h.cap(line(OVER), bow=.35, whorl=(s * tie[0], tie[1]), middle=s, lobes=16, reverse=True, relief=.0032, pinch=.003, rows=14, cols=4, t=(0, .4), **kw)


def bun(fig):
    """Combed up into a knot high at the back."""
    h = Head(fig, 29, Volume(wide=.0922, high=.1202, ahead=.1126, behind=.1094, nape=.36, side=.12))
    at, out = tied(h, (180, 38))
    out = unit(out + [0, .3, 0])
    h.knot(at + out * .024, out, .043)
    h.tie(at + out * .003, out, .032, .012)
    sweep(h, 24, [(-.060, 1.614, -.072, 1.552, .034, -40), (-.036, 1.622, -.056, 1.574, .036, -20), (-.010, 1.624, -.032, 1.580, .034, -4)], s=-1)
    sweep(h, 24, [(.062, 1.616, .074, 1.550, .034, 46), (.044, 1.626, .048, 1.580, .028, 34)], s=1)
    wisps(h, [(s, .036, 1.585, .044, 1.446, .004, .020) for s in (1, -1)] + [(s, -.050, 1.52, -.056, 1.452, .004, .014) for s in (1, -1)])
    return Piece("hair:bun", h.parts, tags=["f"])


def half_up(fig):
    """Shoulder blades long, the upper half gathered by a bow."""
    h = Head(fig, 31, Volume(wide=.0966, high=.1232, nape=.18, side=.0))
    h.cap(line(), parting=0, lobes=16, rows=13)
    long_curtain(h, [np.linspace(98, 262, 6), np.linspace(94, 266, 7)], .070, 1.18, wave=(.004, 1.0, .2))
    knot = h.v.back(0, 1.628, .012)
    for s in (1, -1):
        for k, (az, el, w) in enumerate(((30, 48, .030), (52, 36, .032), (70, 24, .030))):
            q = [h.v.dome(s * az, el, -.002), h.v.dome(s * (az + 30), el + 8 - 4 * k, .009), h.v.dome(s * 140, 34 - 3 * k, .012), knot + [s * .004, .004 - .006 * k, .004]]
            h.clump(q, w, (.35, .9, 1, .8, .5), n=16, ribs=2, lift=.006, t=(.05, .4))
    for i, x in enumerate((-.018, .018, 0)):
        h.clump([knot + [x * .2, 0, .006], knot + [x * .7, -.03, -.012], h.body(x * 1.4, 1.44, -.146), h.body(x * 1.8, 1.33, -.156), h.body(x * 1.5, 1.20 - .02 * i, -.152)], .046, (.4, .9, 1, .8, 0), chains=MIDDLE, start=0,
                t=(.3, 1), ribs=2, n=18)
    h.bow(knot + [0, 0, -.010], [0, .12, -1], .050, tails=.10)
    fringe(h, [(-58, -.067, 1.612, -.076, 1.535, .036), (58, .067, 1.612, .076, 1.535, .036), (-36, -.050, 1.614, -.057, 1.566, .042), (36, .050, 1.614, .057, 1.566, .042),
               (-16, -.024, 1.617, -.032, 1.573, .040), (18, .026, 1.617, .033, 1.573, .040), (0, .000, 1.619, .003, 1.558, .034)])
    sides(h, [(s, .032, 1.60, .032, 1.52, .042, 1.436, .002, .028) for s in (1, -1)])
    return Piece("hair:half_up", h.parts, tags=["f"])


# --- masculine --------------------------------------------------------------------------------------

def spikes(h, spec, thick=.007, **kw):
    """Short locks. Each: azimuth, elevation of the root, azimuth, elevation of the tip, lift, width."""
    for a0, e0, a1, e1, off, w in spec:
        keys = [h.v.dome(a0, e0, -.004), h.v.dome(lerp(a0, a1, .35), lerp(e0, e1, .35), off * .25 + .003), h.v.dome(lerp(a0, a1, .72), lerp(e0, e1, .72), off * .55 + .004), h.v.dome(a1, e1, off)]
        h.clump(keys, w, **{**dict(shape=(.5, .95, 1, .68, 0), n=11, cols=5, thick=thick, t=(0, .8), lift=.002, sink=.006), **kw})


def ring(rng, n, e0, drop, off, w, a=(0, 360), swirl=0, jitter=.35):
    out = []
    for i in range(n):
        az = lerp(a[0], a[1], (i + .5 + rng.uniform(-jitter, jitter)) / n)
        out.append((az, e0 + rng.uniform(-3, 3), az + swirl + rng.uniform(-6, 6), e0 - drop * rng.uniform(.85, 1.15), off * rng.uniform(.7, 1.3), w * rng.uniform(.85, 1.15)))
    return out


def crop(fig):
    """Short all around, fringe brushed forward."""
    h = Head(fig, 37, Volume(wide=.0901, high=.121, ahead=.1118, behind=.1078, nape=.42, side=.16), tip=.6)
    h.cap(line(MANLY), lobes=20, rise=.22)
    r = h.rng
    around(h, np.linspace(122, 238, 6), 50, 1.500, .050, lift=-.004, curl=.000, jitter=.008, ribs=2, n=14, t=(0, .6))
    around(h, np.linspace(98, 262, 7), 64, 1.545, .054, lift=.001, curl=.003, jitter=.014, ribs=2, n=14, swing=6, t=(0, .55))
    around(h, np.linspace(80, 280, 7) + 6, 74, 1.595, .054, lift=.005, curl=.004, jitter=.012, ribs=2, n=13, swing=9, t=(0, .5))
    spikes(h, [(s * 66, 34, s * 74, 2, .001, .030) for s in (1, -1)] + [(s * 84, 40, s * 92, 10, .003, .032) for s in (1, -1)])
    fringe(h, [(-54, -.060, 1.624, -.068, 1.584, .036), (56, .060, 1.626, .070, 1.586, .036), (-34, -.042, 1.628, -.054, 1.582, .042), (36, .046, 1.628, .042, 1.584, .040),
               (-12, -.018, 1.630, -.032, 1.580, .044), (16, .020, 1.630, .008, 1.576, .044), (2, .004, 1.632, -.010, 1.588, .028)], top=64, lift=.007, tip=(0, .6))
    return Piece("hair:crop", h.parts, tags=["m", "flat_hair"], forbids=["hat:headband"])


def slick(fig):
    """Combed back from the forehead."""
    h = Head(fig, 41, Volume(wide=.0894, high=.1202, ahead=.1102, behind=.1102, nape=.40, side=.16), tip=.6)
    h.cap(line(PULLED, 1), bow=.28, whorl=(180, -8), lobes=24, reverse=True, relief=.0040, rise=.16, t=(0, .4), rows=18, cols=5)
    for i, (a, w) in enumerate(((-50, .034), (-32, .036), (-13, .038), (7, .038), (27, .036), (47, .034))):
        e = 34 - .10 * abs(a)
        q = [h.v.dome(a, e, -.006), h.v.dome(a * 1.02, e + 13, .009), h.v.dome(a * 1.25, 72, .008), h.v.dome(np.sign(a) * (180 - abs(a) * .62), 52, .006),
             h.v.dome(np.sign(a) * (180 - abs(a) * .60), 22, .004), h.v.dome(np.sign(a) * (180 - abs(a) * .52), -6, .003)]
        h.clump(q, w, (.75, 1, 1.0, .85, 0), n=22, ribs=2, lift=.004, sink=.006, t=(0, .5), limp=None)
    for s in (1, -1):
        for a, e, w in ((62, 40, .034), (74, 31, .032)):
            h.clump([h.v.dome(s * a, e, -.004), h.v.dome(s * (a + 16), e + 3, -.003), h.v.dome(s * (a + 46), e - 3, -.005), h.v.dome(s * (a + 78), e - 24, -.005)], w, (.7, 1, 1, .7, 0), n=14, ribs=2, t=(0, .5), lift=-.008, sink=0, thick=.0055)
    spikes(h, ring(h.rng, 7, -4, 34, .004, .034, (130, 230), jitter=.15))
    return Piece("hair:slick", h.parts, tags=["m", "flat_hair"])


def messy(fig):
    """Thick, tousled, tips in every direction."""
    h = Head(fig, 43, Volume(wide=.0951, high=.1247, ahead=.115, behind=.1126, nape=.36, side=.10), tip=.7)
    h.cap(line(MANLY, -1), lobes=17, relief=.006)
    r = h.rng
    around(h, np.linspace(116, 244, 7), 50, 1.480, .048, lift=.000, curl=.014, jitter=.012, ribs=2, n=14, thick=.008, t=(0, .6))
    around(h, np.linspace(92, 268, 8), 62, 1.525, .054, lift=.006, curl=.020, jitter=.018, ribs=2, n=14, swing=10, thick=.009, t=(0, .6))
    around(h, np.linspace(78, 282, 7) + 8, 74, 1.580, .056, lift=.012, curl=.022, jitter=.018, ribs=2, n=14, swing=18, thick=.010, t=(0, .6))
    spikes(h, ring(r, 5, 84, 44, .026, .050, (50, 310), 26), thick=.010, ribs=2, n=12)
    spikes(h, [(s * 62, 40, s * 76, -14, .003, .036) for s in (1, -1)] + [(s * 82, 40, s * 94, 0, .006, .038) for s in (1, -1)])
    fringe(h, [(-52, -.062, 1.614, -.077, 1.560, .040), (54, .062, 1.616, .079, 1.556, .042), (-30, -.042, 1.620, -.058, 1.568, .044), (34, .046, 1.620, .038, 1.566, .044),
               (-12, -.018, 1.622, -.036, 1.566, .042), (14, .018, 1.622, .000, 1.548, .046), (24, .032, 1.626, .022, 1.576, .030), (-22, -.030, 1.628, -.014, 1.584, .024)], top=62, lift=.010, tip=(0, .6), thick=.008)
    # A strand that will not lie down.
    h.clump([h.v.dome(170, 80, -.004), h.v.dome(150, 84, .014), h.v.dome(60, 82, .026), h.v.dome(40, 66, .034)], .018, (.6, 1, .8, .5, 0), n=11, cols=4, t=(0, .8), free=True, gap=None)
    return Piece("hair:messy", h.parts, tags=["m"])


def undercut(fig):
    """Shaved sides, long top thrown to her left."""
    def close(az, el):
        return smoothstep(24, 38, el)
    h = Head(fig, 47, Volume(wide=.0922, high=.124, ahead=.1142, behind=.1094, nape=.34, side=.10), tip=.75)
    h.cap(line(MANLY), lobes=26, relief=.0010, level=.93, t=(0, .10), edge=.3, jag=.4)
    v = h.v
    # Top: from the parting on her right over to the left and back.
    for i, (a0, e0, a1, e1, a2, e2, off, w) in enumerate((
            (-52, 50, 10, 58, 52, 30, .008, .044), (-60, 56, 30, 66, 74, 28, .010, .046), (-76, 60, 60, 74, 94, 27, .010, .048), (-96, 60, 110, 76, 114, 26, .010, .048),
            (-118, 58, 150, 74, 136, 24, .009, .048), (-140, 54, 178, 64, 158, 20, .008, .046), (-156, 48, -178, 50, 178, 16, .006, .042))):
        a1 = a1 if a1 > -170 else a1
        ends = [v.dome(a0, e0, -.004)]
        mid = v.dome(a1, e1, .012)
        ends += [unit_mid(v, ends[0], mid, .010), mid, v.dome(a2, e2 + 12, .012), v.dome(a2, e2, off)]
        h.clump(ends, w, (.6, .95, 1, .8, 0), n=17, ribs=2, t=(0, .7), lift=.006, thick=.009)
    for a0, e0, a1, e1, w in ((-60, 46, -76, 26, .034), (-84, 48, -98, 25, .036), (-108, 46, -120, 23, .036), (-134, 42, -144, 18, .036), (-158, 38, -164, 14, .034)):
        spikes(h, [(a0, e0 + 8, a1, e1, -.014, w)], lift=-.018, sink=0, thick=.004)
    sweep(h, -34, [(.060, 1.628, .080, 1.566, .036, 38), (.040, 1.636, .068, 1.572, .038, 26), (.014, 1.640, .046, 1.578, .038, 10), (-.010, 1.640, .020, 1.580, .034, -8)], s=1, lift=.012, thick=.008)
    spikes(h, [(-36, 56, -52, 30, .006, .032), (-28, 56, -34, 32, .010, .028)])
    return Piece("hair:undercut", h.parts, tags=["m"])


def unit_mid(v, a, b, off):
    d = unit((a + b) / 2 - hair_kit.skull.CENTER)
    return v._lift(v.cast(hair_kit.skull.CENTER, d), off)


def tied_long(fig):
    """Long, tied at the nape, two strands framing the face."""
    h = Head(fig, 53, Volume(wide=.0915, high=.1202, ahead=.1118, behind=.1102, nape=.32, side=.12))
    at, out = tied(h, (180, -20), parting=-6, lobes=20)
    pts = [at + [0, -.030, -.012], h.body(0, 1.40, -.122), h.body(0, 1.30, -.138), h.body(0, 1.18, -.140), h.body(0, 1.05, -.136)]
    ax = unit(np.array([0, -.75, -.6]))
    tail(h, at + ax * .008, ax, pts, .064, MIDDLE, count=7, n=18)
    h.tie(at + ax * .012, ax, .0150, .018, MIDDLE, mat="cloth_leather")
    for s in (1, -1):
        sweep(h, -6, [(s * .058, 1.632, s * .080, 1.500, .032, s * 38), (s * .036, 1.640, s * .070, 1.556, .030, s * 24)], s=s, lift=.007)
    wisps(h, [(s, .034, 1.590, .040, 1.450, .005, .018) for s in (1, -1)])
    return Piece("hair:tied", h.parts, tags=["flat_hair"], forbids=["hat:hood"])


# --- for everybody ----------------------------------------------------------------------------------

def pixie(fig):
    """Short and feathered, fringe swept to one side."""
    h = Head(fig, 59, Volume(wide=.0937, high=.1217, ahead=.1126, behind=.111, nape=.42, side=.12), tip=.6)
    h.cap(line(), parting=-30, lobes=18)
    r = h.rng
    around(h, np.linspace(124, 236, 6), 50, 1.492, .048, lift=-.005, curl=-.002, jitter=.006, ribs=2, n=14, t=(0, .6))
    around(h, np.linspace(98, 262, 7), 62, 1.532, .054, lift=.000, curl=.001, jitter=.012, ribs=2, n=14, swing=-6, t=(0, .55))
    around(h, np.linspace(78, 282, 7) - 6, 74, 1.585, .056, lift=.005, curl=.002, jitter=.010, ribs=2, n=13, swing=-10, t=(0, .5))
    spikes(h, [(s * 62, 42, s * 72, -22, -.002, .034) for s in (1, -1)] + [(s * 80, 44, s * 88, -10, .002, .036) for s in (1, -1)] + [(s * 98, 40, s * 108, 0, .004, .036) for s in (1, -1)])
    sweep(h, -30, [(.066, 1.614, .078, 1.548, .036, 40), (.046, 1.620, .066, 1.564, .038, 24), (.020, 1.622, .046, 1.574, .038, 8), (-.008, 1.622, .018, 1.572, .036, -8)], s=1)
    sweep(h, -30, [(-.062, 1.620, -.072, 1.560, .032, -48), (-.048, 1.628, -.054, 1.582, .026, -38)], s=-1)
    return Piece("hair:pixie", h.parts, tags=["flat_hair"], forbids=TIGHT_HATS)


def layered(fig):
    """To the nape in layers, tips flicked out."""
    h = Head(fig, 61, Volume(wide=.0951, high=.1232, nape=.26, side=.06), tip=.8)
    h.cap(line(), parting=14, lobes=18)
    around(h, np.linspace(104, 256, 8), 36, 1.440, .046, lift=.000, curl=.012, chains="auto", jitter=.010, swing=0, ribs=2)
    around(h, np.linspace(92, 268, 9), 50, 1.482, .046, lift=.004, curl=.014, chains="auto", jitter=.010, t=(0, .65), ribs=2, start=.05)
    around(h, np.linspace(84, 276, 9), 62, 1.535, .048, lift=.009, curl=.012, jitter=.008, t=(0, .5), ribs=2)
    sides(h, [(s, .034, 1.60, .034, 1.53, .044, 1.470, .004, .032) for s in (1, -1)])
    fringe(h, [(-56, -.066, 1.612, -.077, 1.540, .036), (58, .066, 1.612, .078, 1.542, .036), (-36, -.047, 1.614, -.060, 1.562, .042), (38, .050, 1.614, .060, 1.565, .042),
               (-14, -.020, 1.617, -.037, 1.569, .044), (20, .028, 1.618, .034, 1.572, .040), (2, .004, 1.619, -.010, 1.554, .040), (10, .014, 1.622, .010, 1.580, .024)], lift=.006)
    return Piece("hair:layered", h.parts)


def curly(fig):
    """A round crown of tight curls."""
    h = Head(fig, 67, Volume(wide=.0966, high=.1278, ahead=.1126, behind=.1174, y=1.605, nape=.24, side=.04, square=2.15, dome=2.2), tip=.8)
    h.cap(line(MANLY, 3), lobes=14, relief=.004, t=(0, .0), rise=.14, rows=11, cols=4)
    r, v = h.rng, h.v
    # Evenly spread over the sphere, each curl a short corkscrew that stands off.
    n, low = 216, line(MANLY, -5)
    for i in range(n):
        el = np.degrees(np.arcsin(1 - 1.66 * (i + .5) / n))
        az = (i * 137.508) % 360 - 180
        if el < low(az):
            continue
        up = v.normal(v.dome(az, el))
        p = v.dome(az, el, -.006)
        fall = unit(np.array([0, -1.0, 0]) + r.normal(size=3) * .7)
        fall = unit(fall - up * (fall @ up))
        L = r.uniform(.028, .040)
        h.curl([p - fall * .004, p + up * .012 + fall * L * .25, p + up * .018 + fall * L * .65, p + up * .012 + fall * L * 1.05], .0125, .0215, 1.35, steps=9, sides=4, phase=r.uniform(), hand=r.choice([1, -1]), t=(.05, .9))
    return Piece("hair:curly", h.parts)


def tight_braids(fig):
    """Rows plaited along the skull that hang free below the nape, with small metal beads."""
    h = Head(fig, 71, Volume(wide=.0879, high=.1146, ahead=.1078, behind=.1062, nape=.40, side=.16, dome=2.6))
    h.cap(line(PULLED, 0), bow=.28, whorl=(180, -10), lobes=22, relief=.0006, reverse=True, level=.7, t=(0, .05), edge=.3, jag=.3, neat=.05, rows=12, cols=2)
    v = h.v
    rows = (72, 54, 36, 18, 0, -18, -36, -54, -72)
    for i, a in enumerate(rows):
        s, k = (np.sign(a) or 1), abs(a)
        top = lambda q, lo, hi: np.interp(q, [0, 72], [lo, hi])
        back = s * top(k, 180, 114)
        x = s * top(k, 0, .096)
        end_y = 1.16 + .10 * (k / 72) ** 2 + h.rng.uniform(-.02, .02)
        keys = [v.dome(a, line(MANLY, -5)(a), .003), v.dome(a, top(k, 62, 40), .004), v.dome(s * top(k, 180, 92), top(k, 82, 46), .004), v.dome(back, top(k, 40, 26), .004),
                v.dome(back, top(k, 0, 2), .005), v.dome(back, -26, .007), h.body(x, 1.385, -.120 + .3 * abs(x)), h.body(x * 1.04, lerp(1.385, end_y, .5), -.132 + .15 * abs(x)), h.body(x, end_y, -.132 + .1 * abs(x))]
        end, tan, up = h.rope(keys, .025, .025, BACK, t=(0, .9), start=.05, steps=3, sides=5)
        h.tuft(end, tan, .016, .026, BACK, 0, (.9, 1), up, count=3, n=4, cols=2)
        h.tie(end, tan, .0092, .013, BACK, mat="metal_trim")
    for s in (1, -1):
        for z, y in ((.046, 1.440), (.026, 1.405)):
            end, tan, up = h.rope([v.dome(s * 62, 24, 0), v.flank(s, z, 1.57, .008), v.flank(s, z + .002, 1.51, .010), v.flank(s, z + .004, y, .012)], .018, .018, front(s), t=(0, .9), start=.02, steps=3)
            h.tuft(end, tan, .012, .022, front(s), 0, (.9, 1), up, count=3, n=4, cols=2)
            h.tie(end, tan, .0072, .011, front(s), mat="metal_trim")
    return Piece("hair:tight_braids", h.parts, tags=["flat_hair"], forbids=["hat:hood"])


STYLES = (bob, long, wavy, ponytail, side_tail, braid, bun, twin_braids, half_up, crop, slick, messy, undercut, tied_long, pixie, layered, curly, tight_braids)


def build(fig):
    only = [s for s in os.environ.get("HAIR", "").split(",") if s]
    return [f(fig) for f in STYLES if not only or f.__name__ in only]
