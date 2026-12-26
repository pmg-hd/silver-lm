"""Silver's sword and pistol: assets/models/weapons.glb.

blender -b -P weapons.py -- OUT.glb [--draft] [--cache DIR]

Built with the hard surface kit of tools/machines, so both weapon files share one convention:
origin at the grip, +Z is the blade or barrel direction, +Y is up (the knuckle side of the fist for
the sword, the sights for the pistol). The loader turns +Z into the engine's -Z."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), os.pardir, "machines"))
from kit import cli  # noqa: E402
from kit.geo import (bezier, blade, clone, edged, gem, lozenge, polygon, prism, profile, rect, rivet, smooth_interp, sweep,  # noqa: E402
                     tube, turn, turned)
from kit.model import EMISSIVE, Model, write_rigid  # noqa: E402

# Aether glass: deeper and calmer than the lamps of the machines, so that the facets still read.
EMISSIVE["crystal_aether"] = ((0.20, 0.62, 0.98), (0.03, 0.42, 1.0), 1.1, 0.10)
AETHER = {"crystal_core": "crystal_aether"}


def cusped(points, steps=4):
    """Outline through sharp cusps joined by arcs: points = [(a, b, sag)...], where `sag` bends the
    run to the next point towards its right as a fraction of its length."""
    p = np.array([q[:2] for q in points], float)
    out = []
    for k, (a, b) in enumerate(zip(p, np.roll(p, -1, 0))):
        d = b - a
        right = np.array([d[1], -d[0]])
        n = steps if points[k][2] else 1
        t = np.arange(n)[:, None] / n
        out.append(a + d * t + right * points[k][2] * 4 * t * (1 - t))
    return np.vstack(out)


def symmetric(points):
    """Closes a half outline (first and last points on the axis b = 0) with its mirror image."""
    half = cusped(points + [(points[-1][0], 0, 0)])[:-1] if points[-1][1] else cusped(points)
    half = half[:next(k for k in range(len(half) - 1, -1, -1) if np.allclose(half[k], points[-1][:2])) + 1]
    mirror = half[1:-1][::-1] * [1, -1]
    return np.vstack([half, mirror])


def faces(m, part):
    """Adds a piece that sits on the +X flank and its twin on the other flank."""
    m.add(part)
    m.add(part.mirrored())


def outwards(part):
    """Takes a piece drawn facing +Z with its top at +Y to the +X flank, top towards the grip."""
    return part.transform(turn([1, 0, 0], -90)).transform(turn([0, 0, 1], -90))


def diamond(m, z, y, width, height, x, rim=.0045):
    """Cut stone in a gold setting on both flanks; `height` runs along the weapon."""
    d = lambda k: np.array([(0, height / 2), (-width / 2, 0), (0, -height / 2), (width / 2, 0)]) * k
    at = lambda part: outwards(part).move(x, y, z)
    grow = 1 + 2.6 * rim / min(width, height)
    faces(m, at(prism(d(grow), -.004, rim * .75, rim * .45, "gold")))
    faces(m, at(lozenge(width, height, min(width, height) * .22).move(0, 0, rim * .70)))


def sword():
    m = Model("sword", sizes={"metal": 1024}, look={"ao": .035, "tarnish": .25, **AETHER}).begin("sword")
    z = np.array([.158, .180, .205, .232, .262, .300, .345, .42, .52, .64, .76, .88, .935, .985, 1.035, 1.082])
    path = np.stack([0 * z, 0 * z, z], -1)
    half = np.interp(z, [.158, .180, .205, .232, .262, .300, .345, .88, .935, 1.082], [.050, .062, .071, .071, .058, .053, .0510, .0465, .0430, .0008])
    thick = np.interp(z, [.158, .30, .88, 1.082], [.0135, .0120, .0095, .0016])
    # Wide bright bevels, a fine gold fillet and a sunken channel where the aether runs.
    m.add(edged(path, (1, 0, 0), half, thick, [(-1, 0, "silver"), (-.60, .86, "gold"), (-.545, .92, "silver"), (-.50, .62, "silver"),
                                               (.50, .62, "silver"), (.545, .92, "gold"), (.60, .86, "silver"), (1, 0, "silver")], pieces=2))
    # The core is a long crystal with a ridge; it ends in a point short of the tip.
    zc = np.array([.190, .215, .245, .30, .36, .44, .54, .66, .78, .88, .925, .965])
    core = np.stack([0 * zc, 0 * zc, zc], -1)
    wide = np.interp(zc, z, half) * .50 * np.interp(zc, [.190, .215, .245, .925, .965], [.05, .9, 1, .82, .02])
    m.add(edged(core, (1, 0, 0), wide, np.interp(zc, [.19, .30, .88, .965], [.0092, .0092, .0074, .0030]),
                [(-1, 0, "crystal"), (-.86, .86, "crystal"), (0, 1.08, "crystal"), (.86, .86, "crystal"), (1, 0, "crystal")], smooth=4))
    # A silver laurel climbs the channel from the guard.
    stem = np.stack([0 * z[:9] + .0098, 0 * z[:9], np.linspace(.235, .560, 9)], -1)
    faces(m, tube(stem, .0024, 5, "silver", up=(1, 0, 0), scale=np.linspace(1.3, .35, 9)))
    t = np.linspace(0, 1, 6)
    for k in range(9):
        z0, size = .240 + .0335 * k, .062 * (1 - .062 * k)
        for side in (1, -1):
            reach = min(.62, .020 / size + .12) * side
            leaf = blade(bezier([(.0100, 0, z0), (.0135, size * reach * .75, z0 + size * .30), (.0125, size * reach * .85, z0 + size * .75),
                                 (.0100, size * reach * .55, z0 + size)], 6),
                         size * np.interp(t, [0, .35, .7, 1], [.10, .30, .24, .01]), .0050 * np.interp(t, [0, .5, 1], [.8, 1, .3]), (1, 0, 0), "silver")
            faces(m, leaf)
    # Guard: a cusped cross with hooked arms, drawn as (z, y).
    c = .137
    arm = [(-.052, 0, 0), (-.034, .019, .10), (-.022, .050, .10), (-.030, .086, -.10), (-.064, .112, .12), (-.024, .134, .13), (-.002, .170, .13),
           (.022, .136, .13), (.070, .116, .13), (.030, .094, .10), (.022, .066, .20), (.064, .047, .10), (.070, .030, 0), (.096, 0, 0)]
    outline = symmetric([(a + c, b, s) for a, b, s in arm])
    m.add(profile(outline, .030, .0032, "silver"))
    inner = [(-.036, 0, 0), (-.022, .026, .08), (-.008, .080, .06), (-.010, .112, .10), (-.003, .140, .10), (.010, .110, .08), (.010, .062, .12),
             (.040, .036, .06), (.066, 0, 0)]
    m.add(profile(symmetric([(a + c, b, s) for a, b, s in inner]), .0345, .0022, "gold"))
    small = [(a * .86 + .0015 + c, b * .93, s) for a, b, s in inner]
    m.add(profile(symmetric(small), .0360, .0018, "silver", face="silver"))
    # Wings: three feathers a side sweep over the arms towards the blade.
    t = np.linspace(0, 1, 8)
    for k, (reach, rise, root) in enumerate(((.118, .098, .026), (.092, .090, .020), (.064, .078, .015))):
        curve = [(.0165 + .0035 * k, root, c + .004 + .006 * k), (.0215 + .0035 * k, reach * .62, c - .006 + .010 * k),
                 (.0200 + .0030 * k, reach, c + .014 + .008 * k), (.0150 + .0025 * k, reach * .97, c + rise)]
        feather = blade(bezier(curve, 8), np.interp(t, [0, .3, .65, 1], [.012, .024, .021, .001]), np.interp(t, [0, .4, 1], [.006, .008, .002]),
                        (1, 0, 0), "silver")
        m.add(feather)
        m.add(feather.mirrored())
        m.add(clone(feather).transform(np.diag([1.0, -1.0, 1.0])))
        m.add(feather.mirrored().transform(np.diag([1.0, -1.0, 1.0])))
    diamond(m, c + .004, 0, .030, .046, .0185)
    diamond(m, c + .064, 0, .019, .032, .0128, .0035)
    for side in (1, -1):
        diamond(m, c - .001, side * .124, .013, .020, .0170, .0028)
    # Two handed grip, bound in dark leather, and a star pommel.
    points, rings, z0, z1 = [], 9, -.128, .078
    step = (z1 - z0) / rings
    for k in range(rings):
        a = z0 + k * step
        points += [(a, .0125, "leather"), (a + step * .25, .0142, "leather"), (a + step * .75, .0142, "leather")]
    m.add(turned(points + [(z1, .0125)], 10, "leather").transform(np.diag([1.0, 1.22, 1.0])))
    for a, r in ((-.128, .0168), (.072, .0172)):
        m.add(turned([(a - .005, r * .80, "gold"), (a - .002, r, "gold"), (a + .010, r, "gold"), (a + .013, r * .80)], 10).transform(np.diag([1.0, 1.18, 1.0])))
    star = [(-.036, 0, .07), (-.010, .013, .07), (.001, .033, .07), (.012, .013, .06), (.028, 0, 0)]
    m.add(profile(symmetric([(a - .152, b, s) for a, b, s in star]), .024, .0026, "silver"))
    diamond(m, -.152, 0, .013, .022, .0120, .0030)
    return m


def pistol():
    m = Model("pistol", sizes={"metal": 1024}, look={"ao": .03, "tarnish": .25, **AETHER}).begin("pistol")
    axis = .078
    # Grip: dark, raked back, closed by a flared gold cap.
    m.add(profile([(-.058, -.066), (-.030, -.075), (-.006, -.076), (.000, -.052), (.001, -.026), (.008, .000), (.013, .018), (.024, .040), (-.032, .052), (-.031, .026),
                   (-.036, .000), (-.043, -.032)], .031, .0088, "leather"))
    m.add(profile(cusped([(-.074, -.062, .08), (-.050, -.060, .06), (-.004, -.070, .10), (.010, -.088, .10), (-.034, -.090, .06)]), .038, .0034, "gold"))
    diamond(m, -.030, -.075, .007, .011, .0190, .0022)
    faces(m, rivet(.0055, "silver", 8).transform(turn([0, 0, 1], -90)).move(.0148, -.012, -.010))
    # Trigger guard with a spur, and the trigger.
    loop = bezier([(0, .040, .026), (0, -.004, .020), (0, -.030, .060), (0, .000, .104), (0, .046, .096)], 12)
    m.add(tube(loop, .0042, 6, "gold", up=(1, 0, 0)))
    m.add(blade(bezier([(0, -.004, .075), (0, -.018, .086), (0, -.022, .104)], 5), [.009, .010, .008, .005, .001], .006, (1, 0, 0), "gold"))
    m.add(blade(bezier([(0, .040, .046), (0, .018, .052), (0, .006, .042)], 5), [.009, .008, .006, .005, .002], .006, (1, 0, 0), "dark"))
    # Frame around the cylinder: spine above, tang behind, strap below.
    m.add(profile(cusped([(-.046, .040, 0), (.020, .036, 0), (.106, .036, -.10), (.126, .046, 0), (.126, .054, 0), (.030, .054, 0), (.024, .072, 0),
                          (.024, .108, 0), (.112, .110, 0), (.112, .122, -.06), (.010, .124, -.10), (-.040, .104, -.16), (-.058, .066, -.08)]), .034, .0045, "silver"))
    faces(m, profile([(-.036, .052), (.012, .050), (.014, .096), (-.026, .092), (-.044, .068)], .0045, .0018, "gold", x=.0172))
    faces(m, profile([(-.031, .056), (.008, .054), (.010, .091), (-.024, .087), (-.038, .069)], .0055, .0015, "silver", x=.0176))
    diamond(m, -.010, .072, .017, .026, .0200, .0026)
    # Hammer: three flame horns.
    t = np.linspace(0, 1, 8)
    for a, b, e, w in (((.104, -.034), (.128, -.062), (.158, -.050), .017), ((.110, -.020), (.136, -.036), (.150, -.018), .013),
                       ((.092, -.046), (.104, -.078), (.124, -.082), .011)):
        horn = bezier([(0, a[0], a[1]), (0, (a[0] + b[0]) / 2, a[1] - .020), (0, b[0], b[1]), (0, e[0], e[1])], 8)
        m.add(blade(horn, w * np.interp(t, [0, .4, 1], [1, .85, .04]), .012 * np.interp(t, [0, 1], [1, .3]), (1, 0, 0), "gold"))
    # Cylinder: six flutes of blue crystal between gold bands.
    m.add(turned([(.030, .0230, "silver"), (.033, .0268, "gold"), (.040, .0268, "gold"), (.041, .0258, "silver"), (.093, .0258, "gold"),
                  (.094, .0268, "gold"), (.101, .0268, "silver"), (.104, .0230, "silver")], 18).move(0, axis, 0))
    for k in range(6):
        flute = lozenge(.0125, .044, .0030).transform(turn([1, 0, 0], -90)).move(0, .0256, .067)
        m.add(flute.transform(turn([0, 0, 1], 60 * k + 30)).move(0, axis, 0))
    # Barrel: a faceted slab with a rib on top, long blue windows and a dark muzzle.
    z = np.array([.120, .132, .150, .318, .326, .345])
    section = np.array([(-.0135, .036), (.0135, .036), (.0190, .024), (.0190, -.020), (.0120, -.033), (-.0120, -.033), (-.0190, -.020), (-.0190, .024)])
    grow = np.interp(z, [.120, .132, .150, .318, .326, .345], [.90, 1.04, 1.0, .94, 1.06, 1.02])
    m.add(sweep(section[::-1], np.stack([0 * z, 0 * z + axis, z], -1), (0, 1, 0), "silver", scale=grow, smooth=30))
    m.add(sweep(rect(.0085, .0070, .0015), [(0, .1165, .125), (0, .1155, .20), (0, .1125, .322)], (0, 1, 0), "gold"))
    m.add(profile([(.300, .108), (.334, .110), (.331, .133), (.322, .124)], .0055, .0015, "gold"))
    m.add(profile(cusped([(.262, .050, 0), (.345, .048, 0), (.356, .030, .16), (.318, .036, .10)]), .016, .0024, "silver"))
    m.add(turned([(.340, .0205, "dark"), (.352, .0205, "dark"), (.354, .0180, "dark"), (.353, .0095, "black"), (.325, .0090)], 12).move(0, axis + .002, 0))
    # Gold collar at the root of the barrel, its points running along the flanks.
    collar = [(.112, .104, 0), (.132, .118, .12), (.146, .106, .16), (.172, .092, .14), (.152, .078, .14), (.172, .064, .16), (.146, .052, .12),
              (.132, .038, 0), (.112, .050, 0)]
    faces(m, profile(cusped(collar), .0060, .0022, "gold", x=.0190))
    diamond(m, .131, axis, .020, .027, .0215, .0030)
    window = np.array([(0, .058), (-.0095, .018), (-.0070, -.030), (0, -.058), (.0070, -.030), (.0095, .018)])
    faces(m, outwards(prism(window[::-1] * [1.34, 1.08], -.003, .0022, .0014, "gold")).move(.0190, axis + .003, .222))
    faces(m, outwards(prism(window[::-1], -.003, .0044, .0030, "crystal")).move(.0190, axis + .003, .222))
    # Filigree towards the muzzle.
    x = .0192
    vine = lambda pts, r=.0016: faces(m, tube(np.column_stack([np.full(9, x), bezier(pts, 9)]), r, 5, "gold", up=(1, 0, 0), scale=np.linspace(1.2, .5, 9)))
    vine([(axis + .003, .282), (axis + .020, .296), (axis - .012, .306), (axis + .006, .322)])
    vine([(axis + .003, .282), (axis - .016, .292), (axis - .020, .312), (axis - .006, .310)])
    vine([(axis + .008, .292), (axis + .026, .296), (axis + .026, .318), (axis + .014, .312)])
    vine([(axis + .030, .176), (axis + .022, .215), (axis + .034, .250), (axis + .020, .272)])
    vine([(axis - .026, .176), (axis - .014, .215), (axis - .030, .250), (axis - .012, .272)])
    return m


if __name__ == "__main__":
    args = cli.parse("out")
    write_rigid(args.out, [sword(), pistol()], args.draft, args.cache)
