"""Enemy weapons. blender -b -P weapons.py -- OUT.glb [--draft]

File convention (see README.md): origin at the grip, +Z is the blade or barrel direction, +Y is up
(the knuckle side of the fist for swords, the sights for rifles)."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import cli  # noqa: E402
from kit.geo import (bezier, blade, box, clone, edged, gem, lozenge, plate, polygon, prism, profile, rad, rect, rivet,  # noqa: E402
                     smooth_interp, sweep, tube, turn, turned)
from kit.model import Model, write_rigid  # noqa: E402

EMBER = {"crystal_core": "crystal_ember", "emissive_aether": "emissive_ember"}


def along(z0, z1, count):
    z = np.linspace(z0, z1, count)
    return np.stack([0 * z, 0 * z, z], -1), z


def sides(part):
    """The part and its mirror across the plane of symmetry."""
    return [part, part.mirrored()]


def grip(z0, z1, radius, rings=6, squash=1.18):
    """Leather wound handle with metal collars."""
    points, step = [], (z1 - z0) / rings
    for k in range(rings):
        z = z0 + k * step
        points += [(z, radius * .90, "leather"), (z + step * .25, radius, "leather"), (z + step * .75, radius, "leather")]
    points += [(z1, radius * .90)]
    return turned(points, 12, "leather").transform(np.diag([1.0, squash, 1.0]))


def guardian_blade():
    m = Model("guardian_blade", sizes={"stone": 512, "metal": 1024}, look={"ao": .05, "age": .8, "moss": .25}).begin("guardian_blade")
    path, z = along(.150, 1.285, 22)
    half = smooth_interp(z, [.150, .185, .26, .42, .75, 1.00, 1.12, 1.285], [.052, .080, .078, .060, .064, .076, .064, .002])
    thick = smooth_interp(z, [.150, .30, 1.00, 1.285], [.021, .019, .015, .003])
    # Bevelled silver edges, a cyan line on each side and a carved stone heart.
    section = [(-1, 0, "silver"), (-.66, .62, "glow"), (-.585, .70, "silver"), (-.50, .92, "pale:rune"), (.50, .92, "silver"),
               (.585, .70, "glow"), (.66, .62, "silver"), (1, 0, "silver")]
    m.add(edged(path, (1, 0, 0), half, thick, section, pat=(.46, .118), pieces=2))
    # Guard: a broken sun, two horns towards the blade.
    for part in sides_y(blade(bezier([(0, .010, .128), (0, .075, .118), (0, .130, .130), (0, .158, .205)], 10),
                              np.interp(np.linspace(0, 1, 10), [0, .3, 1], [.056, .044, .004]),
                              np.interp(np.linspace(0, 1, 10), [0, 1], [.046, .012]), (1, 0, 0), "stone", "gold", flat=.62)):
        m.add(part)
    m.add(profile([(.090, -.036), (.090, .036), (.128, .062), (.166, .050), (.215, 0), (.166, -.050), (.128, -.062)], .060, .006, "gold"))
    for part in sides(lozenge(.036, .062, .012, "crystal").transform(turn([1, 0, 0], 90)).transform(turn([0, 0, 1], -90)).move(.030, 0, .138)):
        m.add(part)
    m.add(grip(-.170, .092, .0205, 7))
    m.add(turned([(.078, .025, "gold"), (.082, .030, "gold"), (.096, .030, "gold"), (.100, .025, "gold")], 12))
    m.add(turned([(-.222, .012, "gold"), (-.212, .026, "stone"), (-.196, .034, "stone"), (-.180, .028, "gold"), (-.172, .030, "gold"),
                  (-.160, .024, "gold")], 12))
    m.add(gem(.026, .060, .026, sides=6).transform(turn([1, 0, 0], 90)).move(0, 0, -.232))
    return m


def sides_y(part):
    return [part, mirror_y(part)]


def mirror_y(part):
    """Copy across the XZ plane that keeps the same texels."""
    out = part.mirrored()
    return out.transform(np.diag([-1.0, -1.0, 1.0]))


def warden_mace():
    m = Model("warden_mace", sizes={"stone": 512, "metal": 512}, look={"ao": .08, "age": .9, "moss": .3}).begin("warden_mace")
    m.add(grip(-.20, .20, .0290, 9, 1.08))
    m.add(turned([(-.385, .010, "gold"), (-.370, .030, "gold"), (-.352, .040, "stone"), (-.318, .046, "stone"), (-.290, .036, "gold"),
                  (-.282, .038, "gold"), (-.268, .030, "silver"), (-.262, .026, "silver"), (-.205, .026, "gold"), (-.203, .034, "gold"),
                  (-.188, .034, "gold"), (-.186, .027, "gold")], 14))
    m.add(turned([(.186, .028, "gold"), (.188, .036, "gold"), (.206, .036, "gold"), (.210, .028, "silver"), (.34, .026, "silver"),
                  (.345, .034, "stone:knot"), (.395, .034, "silver"), (.40, .026, "silver"), (.60, .027, "gold"), (.605, .040, "gold"),
                  (.625, .044, "gold"), (.640, .040, "stone"), (.690, .058, "gold"), (.700, .066, "gold"), (.718, .066, "gold"),
                  (.726, .050, "gold"), (.740, .030)], 16))
    m.add(gem(.150, .460, .150, sides=6, waist=.42).transform(turn([1, 0, 0], 90)).move(0, 0, .955))
    # Six flanges hold the crystal like a closed crown.
    t = np.linspace(0, 1, 11)
    for k in range(6):
        path = bezier([(0, .040, .690), (0, .150, .740), (0, .152, .930), (0, .088, 1.070)], 11)
        width = np.interp(t, [0, .25, .6, 1], [.050, .084, .080, .006])
        outward = np.stack([0 * t + 1, 0 * t, 0 * t], -1)
        flange = blade(path, width, np.interp(t, [0, .5, 1], [.034, .028, .010]), outward, "stone", "gold", flat=.60)
        spin = turn([0, 0, 1], 60 * k)
        if k == 0:
            first = flange
            m.add(flange)
        else:
            copy = clone(first)
            m.add(copy.transform(spin))
    m.add(turned([(1.060, .020, "gold"), (1.066, .060, "gold"), (1.086, .066, "gold"), (1.104, .056, "gold"), (1.112, .024, "gold")], 14))
    m.add(blade([(0, 0, 1.10), (0, 0, 1.16), (0, 0, 1.24), (0, 0, 1.33)], [.050, .062, .040, .003], [.040, .046, .030, .003], (1, 0, 0), "silver"))
    return m


SHIELD_CURVE = 1.15     # radius of the shield face, metres


def warden_shield():
    m = Model("warden_shield", sizes={"stone": 1024, "metal": 512}, look={"ao": .12, "age": 1.0, "moss": .45}).begin("warden_shield")

    def face(u, v, off=0.0):
        """u = metres across, v = metres down from the strap."""
        u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
        a = u / SHIELD_CURVE
        r = SHIELD_CURVE + off
        return np.stack([r * np.sin(a), -v, r * np.cos(a) - SHIELD_CURVE + .175 - .05 * (v / .95) ** 2], -1)

    top = lambda s: -.800 - .130 * (1 - np.abs(2 * s - 1)) ** .8
    low = lambda s: .660 + .320 * (1 - np.abs(2 * s - 1)) ** .75
    half = lambda t: .400 + .055 * np.sin(np.pi * np.clip(t, 0, 1)) - .030 * t
    m.add(plate(lambda u, v: face(u, v), lambda t: -half(t), half, top, low, nu=14, nv=16, thick=.045, rim=.052, bevel=.010, lift=.014,
                groove=.010, rim_region="stone:knot", panel="stone"))
    # Gold fillet inside the border and stone wings that rise towards the sun.
    inner = plate(lambda u, v: face(u, v, .012), lambda t: -half(t) + .085, lambda t: half(t) - .085, lambda s: top(s) + .090,
                  lambda s: low(s) - .105, nu=12, nv=14, thick=.012, rim=.012, bevel=.004, lift=.005, panel="stone")
    m.add(inner)
    cy = .175
    centre = face(0.0, -cy, .018)
    disc = lambda q: q.move(0, cy, centre[2])
    m.add(disc(prism(polygon(32, .235), -.02, .020, .008, "stone", face="stone:sun", pat=.235)))
    a = np.linspace(0, 2 * np.pi, 33)[:-1]
    circle = lambda r, z: np.stack([np.cos(a) * r, np.sin(a) * r, 0 * a + z], -1)
    m.add(disc(sweep(rect(.026, .026, .006), circle(.240, .016), (0, 0, 1), "gold", closed=True)))
    # Rays of dawn above the disc.
    for k, angle in enumerate(np.linspace(12, 168, 9)):
        d = np.array([np.cos(np.radians(angle)), np.sin(np.radians(angle))])
        r1 = .43 if k % 2 == 0 else .355
        r1 = min(r1, .315 / max(abs(d[0]), .4) if abs(d[0]) > .7 else r1)
        pts = [(d[0] * r, d[1] * r + cy) for r in (.262, .30, r1)]
        path = np.array([face(x, -y, .016) for x, y in pts])
        m.add(blade(path, [.050, .058, .004], [.024, .026, .006], (0, 0, 1), "gold" if k % 2 == 0 else "stone"))
    # Silver ring socket for the grapple, standing proud of the relief.
    m.add(disc(prism(polygon(16, .105), .012, .040, .006, "gold")))
    m.add(disc(prism(polygon(16, .062), .036, .046, .003, "glow")))
    m.add(disc(sweep(polygon(8, .019), circle(.108, .066), (0, 0, 1), "silver", closed=True, smooth=80)))
    for k in range(4):
        spin = turn([0, 0, 1], 45 + 90 * k)
        m.add(disc(box(.050, .060, .044, .008, "gold").transform(turn([1, 0, 0], 0)).move(0, .140, .046).transform(spin)))
    # Lower field: a carved tabard with runes between two swept feathers.
    m.add(plate(lambda u, v: face(u, v, .020), lambda t: -.085 * (1 - .45 * t), lambda t: .085 * (1 - .45 * t), .110,
                lambda s: .700 + .090 * (1 - np.abs(2 * s - 1)), nu=4, nv=8, thick=.016, rim=.010, bevel=.004, panel="stone:rune",
                panel_pat=(.5, .5, .30)))
    for k in range(3):
        x0, y0 = .115 + .012 * k, .11 - .155 * k
        ctrl = [(x0, y0 - .10), (x0 + .10, y0 - .10), (x0 + .19, y0 - .03), (x0 + .215 - .02 * k, y0 + .10)]
        path = np.array([face(x, -y, .020) for x, y in bezier(ctrl, 9)])
        t = np.linspace(0, 1, 9)
        feather = blade(path, .085 * np.interp(t, [0, .25, .6, 1], [.45, .95, 1, .05]), .024 * np.interp(t, [0, 1], [1, .3]), (0, 0, 1), "stone", "gold", flat=.60)
        for part in sides(feather):
            m.add(part)
    # Back: braces, forearm strap at the origin and grip.
    m.add(box(.070, 1.30, .034, .008, "dark").move(0, .60, .118))
    for y in (.42, -.52):
        m.add(box(.60, .060, .030, .008, "dark").move(0, y + .03, .100))
    hoop = lambda y, r, w: sweep(rect(w, .010, .003), np.stack([np.cos(b) * r, 0 * b + y, np.sin(b) * r], -1), np.stack([np.cos(b), 0 * b, np.sin(b)], -1),
                                 "leather", closed=False)
    b = np.linspace(rad(20), rad(-200), 17)
    m.add(hoop(.0, .105, .055))
    m.add(hoop(-.26, .095, .040))
    for y, r in ((.0, .105), (-.26, .095)):
        m.add(box(.26, .070, .016, .004, "gold").move(0, y + .035, .100))
    return m


def rifle():
    m = Model("rifle", sizes={"metal": 1024}, look={"ao": .04, "tarnish": .6, **EMBER}).begin("rifle")
    add = m.add
    pair = lambda part: [add(p) for p in sides(part)]
    # Grip, trigger and guard.
    add(profile([(-.050, -.070), (.000, -.078), (.022, .040), (-.026, .046)], .034, .006, "leather"))
    add(profile([(-.054, -.086), (.004, -.094), (.002, -.074), (-.052, -.066)], .040, .004, "steel"))
    add(tube(bezier([(0, .040, .022), (0, -.018, .030), (0, -.018, .078), (0, .040, .088)], 9), .0045, 6, "steel", up=(1, 0, 0)))
    add(profile([(.036, .040), (.044, .012), (.050, .014), (.048, .040)], .008, .002, "copper"))
    # Receiver: two stepped blocks with a copper plate.
    add(profile([(-.090, .040), (.215, .040), (.235, .060), (.235, .096), (-.110, .096), (-.110, .058)], .046, .005, "steel"))
    add(profile([(-.120, .092), (.270, .092), (.270, .140), (.250, .156), (-.080, .156), (-.120, .132)], .056, .006, "steel"))
    pair(prism([(-.070, .104), (.080, .104), (.096, .120), (.096, .144), (-.070, .144)], -.002, .003, .0015, "copper").transform(turn([0, 1, 0], 90))
         .transform(np.diag([1.0, 1.0, -1.0])).move(.0285, 0, .05))
    for z in (-.10, .215, .255):
        pair(rivet(.0055, "copper").transform(turn([0, 0, 1], -90)).move(.0285, .112, z))
    for z in (-.075, .19):
        pair(rivet(.0045, "copper").transform(turn([0, 0, 1], -90)).move(.0235, .068, z))
    # Ejection port and charging handle.
    add(box(.004, .020, .070, .001, "black").move(.0285, .146, .165))
    add(box(.022, .010, .014, .002, "copper").move(-.034, .150, .02))
    # Magazine.
    add(profile([(.100, .046), (.160, .046), (.176, -.105), (.118, -.112)], .032, .004, "black"))
    add(profile([(.112, -.060), (.174, -.054), (.176, -.074), (.114, -.080)], .036, .003, "copper"))
    # Stock: a braced frame with a thick butt.
    add(profile([(-.340, .020), (-.300, .016), (-.200, .074), (-.108, .074), (-.108, .124), (-.340, .136)], .034, .005, "black"))
    add(profile([(-.352, -.002), (-.322, -.006), (-.318, .144), (-.352, .144)], .044, .005, "leather"))
    add(profile([(-.300, .046), (-.215, .090), (-.300, .108)], .038, .003, "steel"))
    # Handguard with glowing vents.
    add(profile([(.262, .070), (.480, .078), (.500, .092), (.500, .140), (.262, .150)], .052, .006, "black"))
    for k in range(5):
        z = .290 + .038 * k
        pair(prism([(-.006, -.018), (.006, -.018), (.014, .018), (.002, .018)], -.002, .0015, .001, "glow").transform(turn([0, 1, 0], 90)).move(.0262, .112, z))
        pair(prism([(-.010, -.023), (.009, -.023), (.018, .023), (-.001, .023)], -.004, .0006, .001, "steel").transform(turn([0, 1, 0], 90)).move(.0262, .112, z))
    add(profile([(.300, .070), (.300, .046), (.318, .038), (.390, .044), (.400, .074)], .030, .004, "steel"))
    # Barrel, shroud and muzzle brake.
    add(turned([(.48, .020, "copper"), (.505, .020, "steel"), (.510, .013, "steel"), (.590, .013, "copper"), (.592, .019, "copper"), (.604, .019, "steel"),
                (.606, .022, "steel"), (.668, .022, "steel"), (.674, .016, "black"), (.672, .008, "black"), (.640, .008)], 12).move(0, .114, 0))
    for z in (.622, .646):
        add(box(.050, .008, .010, .002, "black").move(0, .118, z))
    # Rail and sights.
    add(box(.022, .010, .330, .002, "black").move(0, .165, .080))
    for k in range(9):
        add(box(.026, .007, .014, .0015, "steel").move(0, .1705, -.060 + .034 * k))
    add(profile([(.000, .168), (.100, .168), (.092, .206), (.010, .206)], .030, .004, "steel"))
    add(turned([(.006, .010, "copper"), (.008, .014, "copper"), (.016, .014, "steel"), (.092, .012, "copper"), (.094, .009)], 10).move(0, .190, 0))
    add(lozenge(.012, .012, .002, "glow").move(0, .190, .0955))
    add(profile([(.470, .140), (.486, .140), (.482, .182), (.474, .182)], .006, .0015, "copper"))
    return m


def rifle_lance():
    m = Model("rifle_lance", sizes={"metal": 1024}, look={"ao": .05, "tarnish": .3, **EMBER}).begin("rifle_lance")
    add = m.add
    pair = lambda part: [add(p) for p in sides(part)]
    add(profile([(-.062, -.082), (-.012, -.094), (.020, .036), (-.022, .052)], .030, .007, "leather"))
    add(profile([(-.066, -.094), (-.008, -.108), (-.010, -.090), (-.064, -.078)], .036, .004, "copper"))
    add(tube(bezier([(0, .040, .018), (0, -.026, .024), (0, -.020, .090), (0, .046, .096)], 10), .004, 6, "copper", up=(1, 0, 0)))
    add(profile([(.036, .042), (.042, .008), (.047, .008), (.048, .042)], .006, .0015, "steel"))
    # Slender receiver that flows into the stock.
    add(profile([(-.430, .000), (-.405, -.012), (-.300, .036), (-.120, .044), (.250, .040), (.300, .062), (.300, .104), (.180, .126), (-.080, .126),
                 (-.200, .104), (-.420, .116)], .038, .008, "black"))
    add(profile([(-.446, -.010), (-.420, -.020), (-.412, .120), (-.436, .124)], .042, .005, "copper"))
    add(profile([(-.360, .030), (-.250, .058), (-.250, .080), (-.360, .092)], .044, .004, "steel"))
    line = lambda pts, r=.0024: pair(tube(np.array([(x, y, z) for z, y, x in pts]), r, 5, "copper", up=(1, 0, 0)))
    line([(-.390, .108, .0195), (-.200, .096, .0195), (-.080, .117, .0195), (.175, .117, .0195), (.292, .098, .0195)])
    line([(-.290, .044, .0195), (-.120, .052, .0195), (.245, .048, .0195), (.292, .066, .0195)])
    # The core: a small red crystal in a copper ring on both flanks.
    a = np.linspace(0, 2 * np.pi, 17)[:-1]
    ring = np.stack([0 * a + .0215, .084 + .024 * np.sin(a), .150 + .024 * np.cos(a)], -1)
    pair(sweep(polygon(6, .0045), ring, (1, 0, 0), "copper", closed=True, smooth=80))
    pair(prism(polygon(12, .021), -.004, .001, .001, "steel").transform(turn([0, 1, 0], 90)).move(.0205, .084, .150))
    pair(gem(.020, .038, .016, sides=6).move(.0215, .084, .150))
    for z in (.215, .240, .265):
        pair(prism([(-.0035, -.014), (.0035, -.014), (.007, .014), (0, .014)], -.002, .0012, .0006, "glow").transform(turn([0, 1, 0], 90)).move(.0192, .084, z))
    # Barrel and its copper rings.
    add(turned([(.290, .024, "steel"), (.340, .021, "copper"), (.343, .025, "copper"), (.357, .025, "steel"), (.360, .0165, "steel"), (.600, .0150, "copper"),
                (.603, .020, "copper"), (.617, .020, "steel"), (.620, .0145, "steel"), (.930, .0130, "copper"), (.932, .018, "copper"), (.944, .018, "steel"),
                (.948, .016, "steel"), (.985, .015, "black"), (.984, .007, "black"), (.950, .007)], 14).move(0, .092, 0))
    # Lance: a long leaf under the barrel that overtakes the muzzle.
    path, z = along(.330, 1.290, 20)
    path[:, 1] = np.interp(z, [.33, .60, 1.0, 1.29], [.050, .044, .062, .088])
    half = smooth_interp(z, [.33, .42, .60, .80, .98, 1.10, 1.29], [.012, .024, .020, .026, .040, .036, .001])
    thick = smooth_interp(z, [.33, .60, 1.00, 1.29], [.011, .010, .009, .0015])
    add(edged(path, (1, 0, 0), half, thick, [(-1, 0, "silver"), (-.55, .70, "copper"), (-.42, .74, "black"), (0, 1, "black"), (.42, .74, "copper"),
                                               (.55, .70, "silver"), (1, 0, "silver")], pieces=3))
    for zc in (.38, .610, .938):
        y = np.interp(zc, z, path[:, 1])
        add(profile([(zc - .016, y - .014), (zc + .016, y - .014), (zc + .010, .100), (zc - .010, .100)], .030, .004, "steel"))
    # Hooked wing guard at the root of the lance.
    for side in (1, -1):
        add(blade(bezier([(0, .070, .330), (side * .030, .040, .350), (side * .064, .030, .400), (side * .072, .040, .475)], 9),
                  np.interp(np.linspace(0, 1, 9), [0, .4, 1], [.020, .024, .002]), .008, (side * .4, 1, 0), "steel"))
    # Long sight.
    add(turned([(.010, .012, "copper"), (.012, .017, "copper"), (.030, .017, "black"), (.036, .012, "black"), (.150, .012, "copper"), (.156, .018, "copper"),
                (.186, .019, "copper"), (.188, .014, "black"), (.184, .013)], 12).move(0, .160, 0))
    for zc in (.050, .130):
        add(profile([(zc - .012, .122), (zc + .012, .122), (zc + .006, .152), (zc - .006, .152)], .012, .002, "steel"))
    add(profile([(-.424, .114), (-.300, .108), (-.200, .102), (-.210, .114), (-.400, .126)], .028, .003, "leather"))
    return m


if __name__ == "__main__":
    args = cli.parse("out")
    makers = (rifle, rifle_lance, guardian_blade, warden_mace, warden_shield)
    write_rigid(args.out, [make() for make in makers], args.draft, args.cache)
