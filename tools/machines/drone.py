"""Iron Syndicate scout drone. blender -b -P drone.py -- OUT.glb [--draft]

Nodes: "body", "rotor_l" and "rotor_r". Every rotor spins around its own +Y with the origin at the
hub. The front (eye and gun) faces +Z, the left side is +X."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import cli  # noqa: E402
from kit.geo import TAU, bezier, blade, box, clone, lathe, loft, prism, profile, rivet, tube, turn, turned  # noqa: E402
from kit.model import Model, write_rigid  # noqa: E402

HUB = np.array([.300, .030, -.015])
# Travels along +Z with the drawing upright.
LAY = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float)


def hull(rows, region):
    """Rows: (z, half width, top, bottom, half width of the roof, half width of the floor)."""
    sections = []
    for z, w, top, bottom, roof, floor in rows:
        mid = (top * .35 + bottom * .65)
        points = [(-roof, top), (roof, top), (w, mid + (top - mid) * .30), (w, mid - .012), (floor, bottom), (-floor, bottom), (-w, mid - .012),
                  (-w, mid + (top - mid) * .30)]
        sections.append([(x, -z, y) for x, y in points])
    return loft(sections, region, smooth=28).transform(LAY)


def ring(radius, y, count=32):
    a = np.arange(count) * TAU / count
    return np.stack([np.sin(a) * radius, 0 * a + y, np.cos(a) * radius], -1)


def body(m):
    add = m.add
    pair = lambda part: m.add(part, mirror=True)
    # Hull: a wedge with a brow over the eye.
    add(hull([(-.268, .050, .046, -.012, .030, .030), (-.262, .062, .056, -.022, .040, .040), (-.180, .098, .082, -.052, .058, .060),
              (-.040, .122, .098, -.072, .070, .078), (.090, .116, .090, -.074, .064, .076), (.175, .092, .062, -.066, .048, .062),
              (.182, .084, .056, -.060, .044, .056)], "steel"))
    add(hull([(-.150, .064, .108, .070, .040, .060), (-.142, .074, .118, .070, .050, .070), (.030, .078, .122, .070, .052, .074),
              (.128, .066, .096, .058, .044, .062), (.136, .058, .088, .058, .038, .054)], "black"))
    # Side armour with copper edging.
    flank = [(-.150, -.034), (.030, -.048), (.095, -.030), (.095, .022), (.040, .046), (-.150, .034)]
    pair(profile(flank, .016, .004, "black", x=.121))
    pair(profile([(-.140, .036), (.036, .050), (.036, .058), (-.140, .044)], .012, .002, "copper", x=.114))
    for z, y in ((-.135, -.022), (-.135, .022), (-.040, -.030), (-.040, .032), (.055, -.034), (.075, .014)):
        pair(rivet(.0060, "copper").transform(turn([0, 0, 1], -90)).move(.128, y, z))
    # The eye: armoured housing, copper bezel, red lens under a brow plate.
    eye = lambda part: part.move(0, -.004, 0)
    add(eye(turned([(.150, .074, "steel"), (.184, .072, "black"), (.196, .064, "copper"), (.200, .066, "copper"), (.214, .064, "copper"), (.219, .056, "black"),
                    (.206, .050, "black"), (.196, .046)], 18, bottom=False)))
    add(eye(turned([(.194, .047, "glow"), (.201, .036, "glow"), (.205, .018, "glow"), (.206, .002)], 16, bottom=False, smooth=80)))
    add(eye(turned([(.200, .014, "crystal"), (.214, .013, "crystal"), (.220, .006)], 8)))
    add(prism([(-.086, .046), (.086, .046), (.074, .076), (-.074, .076)], .150, .226, .006, "steel"))
    for angle in (35, 145, 215, 325):
        d = np.array([np.cos(np.radians(angle)), np.sin(np.radians(angle))]) * .069
        add(rivet(.0065, "copper").transform(turn([1, 0, 0], 90)).move(d[0], d[1] - .004, .194))
    # Pylons and ducts.
    pair(pylon())
    x, y, z = HUB
    duct = lathe([(-.046, .152, "copper"), (-.052, .158, "copper"), (-.052, .164, "copper"), (-.046, .170, "steel"), (-.020, .174, "steel"), (.020, .174, "steel"),
                  (.046, .166, "black"), (.050, .158, "black"), (.046, .151, "black"), (-.046, .152)], 32, top=False, bottom=False, smooth=40)
    pair(duct.move(x, y, z))
    for k in range(8):
        a = (k + .5) * TAU / 8
        pair(box(.012, .066, .026, .003, "black").transform(turn([0, 1, 0], np.degrees(a) - 90)).move(x + np.cos(a) * .172, y + .033, z + -np.sin(a) * .172))
    # Stator under the rotor: motor and three struts.
    pair(lathe([(.006, .026, "copper"), (.010, .032, "black"), (.038, .030, "black"), (.052, .018, "steel"), (.058, .008)], 14, "black").move(x, y, z))
    for k in range(3):
        a = k * TAU / 3 + .5
        d = np.array([np.sin(a), 0, np.cos(a)])
        pair(tube([HUB + d * .026 + [0, -.026, 0], HUB + d * .154 + [0, -.034, 0]], .0065, 6, "steel", up=(0, 1, 0)))
    # Chin gun on a small turret.
    add(lathe([(.060, .038, "steel"), (.080, .044, "steel"), (.096, .040, "copper"), (.100, .034, "black"), (.112, .026)], 14, "steel").move(0, 0, .035))
    add(profile([(-.055, -.142), (.060, -.142), (.078, -.128), (.078, -.106), (-.040, -.100), (-.055, -.112)], .044, .005, "black"))
    add(turned([(.076, .014, "steel"), (.090, .0095, "steel"), (.205, .0085, "copper"), (.207, .013, "copper"), (.216, .013, "steel"), (.236, .012, "black"),
                (.235, .006, "black"), (.215, .006)], 10).move(0, -.124, 0))
    add(profile([(-.030, -.140), (.030, -.140), (.022, -.176), (-.024, -.172)], .026, .004, "steel"))
    # Exhaust, fins and antennae at the back.
    pair(turned([(-.296, .016, "copper"), (-.300, .022, "copper"), (-.270, .025, "steel"), (-.210, .026)], 12).move(.036, .018, 0))
    pair(turned([(-.293, .017, "glow"), (-.290, .002)], 10, top=False, bottom=False).move(.036, .018, 0))
    add(profile([(-.250, .060), (-.120, .112), (-.160, .165), (-.262, .188), (-.268, .176)], .012, .003, "steel"))
    add(profile([(-.262, .186), (-.160, .163), (-.163, .172), (-.264, .197)], .016, .002, "copper"))
    path = bezier([(.052, .100, -.110), (.070, .190, -.150), (.088, .270, -.235)], 7)
    pair(tube(path, .0036, 5, "black", scale=np.linspace(1.4, .7, 7)))
    pair(lathe([(-.010, .003, "copper"), (-.007, .006, "copper"), (.007, .006, "copper"), (.012, .003)], 8, "copper").move(*path[-1]))
    pair(lathe([(-.010, .008, "copper"), (.0, .010, "copper"), (.012, .010)], 8, "copper").move(.052, .108, -.108))
    # Landing skids.
    pair(tube(bezier([(.060, -.060, .070), (.105, -.150, .080), (.105, -.150, -.110), (.060, -.056, -.110)], 11), .007, 6, "steel", up=(1, 0, 0)))


def pylon():
    """Blade shaped arm between hull and duct."""
    rows = []
    for x, w, h, dy, dz in ((.100, .078, .030, .010, .010), (.106, .082, .034, .010, .010), (.170, .066, .026, .018, .0), (.176, .060, .022, .018, .0)):
        o = np.array([(-.5, .5), (.5, .5), (1, 0), (.5, -.5), (-.5, -.5), (-1, 0)]) * [w * .6, h]
        rows.append([(a + dz, -x, b + dy) for a, b in o])
    part = loft(rows, "steel", smooth=28)
    # Local -Y becomes +X, local X becomes -Z, local Z stays up.
    return part.transform(np.array([[0, -1, 0], [0, 0, 1], [-1, 0, 0]], float))


def rotor():
    parts = [lathe([(-.026, .004, "copper"), (-.024, .016, "copper"), (-.016, .024, "black"), (.004, .025)], 14, "black")]
    for k in range(5):
        t = np.linspace(0, 1, 7)
        pitch = np.radians(np.interp(t, [0, 1], [34, 12]))
        path = np.stack([.018 + .128 * t, 0 * t - .006, .010 * np.sin(np.pi * t)], -1)
        up = np.stack([0 * t, np.cos(pitch), np.sin(pitch)], -1)
        vane = blade(path, np.interp(t, [0, .3, .85, 1], [.022, .040, .044, .026]), np.interp(t, [0, 1], [.0065, .0025]), up, "steel", "copper", flat=.72) \
            if k == 0 else clone(parts[1]).transform(turn([0, 1, 0], 72 * k))
        parts.append(vane)
    return parts


def build():
    m = Model("drone", sizes={"metal": 1024}, look={"ao": .06, "tarnish": .6, "crystal_core": "crystal_ember", "emissive_aether": "emissive_ember"})
    m.begin("body")
    body(m)
    m.begin("rotor_l", HUB)
    left = [m.add(p.move(*HUB)) for p in rotor()]
    m.begin("rotor_r", HUB * [-1, 1, 1])
    for part in left:
        m.add(clone(part).move(-2 * HUB[0], 0, 0))
    return m


if __name__ == "__main__":
    args = cli.parse("out")
    write_rigid(args.out, [build()], args.draft, args.cache)
