"""Dawn Warden, mini-boss (3.4 m). blender -b -P warden.py -- LIBRARY.glb OUT.glb [--draft]"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import cli  # noqa: E402
from kit.geo import Form, bezier, blade, lozenge, plate, rad, rect, sweep, tube, turn  # noqa: E402
from kit.knight import Knight, peak  # noqa: E402
from kit.model import Model, write_character  # noqa: E402
from kit.rig import Design, Rig  # noqa: E402

SIZE = 1.44
LEG = 1.285 * SIZE
HAND = 1.52 * SIZE
OFFSETS = {
    "pelvis": LEG, "calf": LEG, "foot": LEG, "ball": 1.30 * SIZE, "lowerarm": 1.307 * SIZE, "hand": 1.34 * SIZE,
    "thumb": HAND, "index": HAND, "middle": HAND, "ring": HAND, "pinky": HAND,
}
TABARD = {1: [(1.205, .200), (.940, .226), (.590, .246)], -1: [(1.205, .205), (.900, .240), (.480, .272)]}


def rig(library):
    r = Rig(library, 1.265 * SIZE, OFFSETS, shoulder=(.350 * SIZE, 1.812 * SIZE, -.050 * SIZE), hip=(.130 * SIZE, 1.199 * SIZE, 0))
    for sign, name in ((1, "front"), (-1, "back")):
        points = [(0, y * SIZE, sign * z * SIZE) for y, z in TABARD[sign]]
        # Two hinged slabs in each chain; the last point only gives the direction of the last bone.
        r.add_chain(f"spring_coat_{name}", "pelvis", points)
    return r


def tabards(k):
    """Two articulated slabs of stone in front and behind, each on its own simulated chain."""
    for sign, name in ((1, "front"), (-1, "back")):
        rows = TABARD[sign]
        for n in range(2):
            (y0, z0), (y1, z1) = rows[n], rows[n + 1]
            width = (.108, .100)[n]

            def surface(u, v, y0=y0, z0=z0, y1=y1, z1=z1, n=n):
                u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
                t = (-v - y0) / (y1 - y0)
                return np.stack([sign * u, -v, sign * (z0 + (z1 - z0) * t - 1.6 * u * u - .012 * n)], -1)

            last = n == 1
            tip = (lambda s: -y1 - .010 + .0 * s - .085 * (1 - peak(s))) if last else (lambda s: -y1 + .035 + .025 * peak(s))
            part = plate(surface, lambda t, w=width: -w * (1 - .10 * t), lambda t, w=width: w * (1 - .10 * t), -y0 - .004, tip, nu=6, nv=6,
                         thick=.030, rim=.013, bevel=.006, rim_region="gold", panel="stone:rune" if last else "stone:sun",
                         panel_pat=(.5, .47, .155) if last else (.5, .52, .088))
            k.model.add(part, f"spring_coat_{name}_{n + 1}", np.diag([k.size, k.size, k.size, 1.0]))


def halo(k):
    """A dawn ring behind the shoulders, broken in two places."""
    centre = np.array([0, 2.030, -.262])
    radius = .420

    def at(degrees, r=radius, z=0.0):
        a = np.radians(degrees)
        return centre + np.stack([np.sin(a) * r, np.cos(a) * r, 0 * a + z], -1)

    pieces = [(-152, -98), (-92, -30), (-24, 38), (44, 71), (104, 152)]
    for a, b in pieces:
        t = np.linspace(a, b, max(4, int((b - a) / 7)))
        outward = at(t) - centre
        stone = sweep([(-.016, -.034), (.016, -.034), (.024, -.022), (.024, .022), (.016, .034), (-.016, .034), (-.024, .022), (-.024, -.022)],
                      at(t), outward, lambda e: "stone:knot" if e in (2, 6) else "stone", pat=.044, smooth=40)
        ends = [(at(np.array(a)), -1), (at(np.array(b)), 1)]
        rng = np.random.RandomState(int(a) + 400)
        for p, side in ends:
            tangent = np.array([np.cos(np.radians(a if side < 0 else b)), -np.sin(np.radians(a if side < 0 else b)), 0]) * side
            stone.cut(p - tangent * .014, tangent + rng.uniform(-.45, .45, 3), "broken", radius=.09)
        k.body(stone, "spine_03")
        inner = np.linspace(a + 2.5, b - 2.5, max(4, int((b - a) / 8)))
        k.body(sweep(rect(.020, .012, .003), at(inner, radius - .040), at(inner) - centre, "gold", smooth=40), "spine_03")
    # Rays between the segments and over the crown.
    for angle, length in ((-95, .10), (-27, .15), (-61, .09), (7, .21), (41, .14), (128, .09), (-125, .09)):
        d = at(np.array(angle), 1.0) - centre
        base = centre + d * (radius + .026)
        k.body(blade([base, base + d * length * .35, base + d * length], [.036, .044, .003], [.024, .022, .004], (0, 0, 1), "gold"), "spine_03")
    for angle in (-95, -27, 41):
        d = at(np.array(angle), 1.0) - centre
        turned = turn([0, 0, 1], -angle)
        k.body(lozenge(.034, .058, .014, "crystal").transform(turned).move(*(centre + d * radius + [0, 0, .020])), "spine_03")
    # Struts from the back plates.
    for x, a in ((.105, 118), (.085, 48)):
        start = np.array([x, 1.735 if a > 90 else 1.800, -.165])
        end = at(np.array(float(a)), radius - .044)
        path = bezier([start, start + [.02, .02, -.09], end + [-.06, -.02, .010], end], 7)
        for side in (1, -1):
            p = path * [side, 1, 1]
            k.body(tube(p, .013, 6, "silver", up=(0, 1, 0), scale=np.linspace(1.3, .8, 7)), "spine_03")


def pauldrons(k):
    """Guardian pauldrons under a second, winged layer."""
    arm = lambda p, mirror=True: k.limb(p, "upperarm_l", "upperarm_l", "lowerarm_l", k.UPPER, k.arm_bulk, mirror)
    cap, lames, crest, jewels = k.pauldron_parts()
    for part in (cap, *lames, crest, *jewels):
        arm(part)
    dome = Form(k.DOME)
    arm(plate(lambda u, v: dome(u, v, .034), rad(22), rad(158), lambda s: -.122 + .020 * (1 - peak(s, .5)), lambda s: -.055 + .060 * peak(s, .8), nu=10,
              nv=4, thick=.024, rim=.012, bevel=.005, rim_region="gold", panel="stone:feather", panel_pat=(.5, .5, .075)))
    # Three stone feathers rise from the shoulder.
    for n, (z, length, tilt) in enumerate(((.050, .150, 10), (.0, .205, 0), (-.052, .165, -12))):
        start = np.array([.100, .115, z])
        out = np.array([.55, .84, np.sin(np.radians(tilt)) * .9])
        path = bezier([start, start + out * length * .4 + [.012, 0, 0], start + out * length * .8 + [.0, .010, 0], start + out * length + [-.030, .030, 0]], 7)
        t = np.linspace(0, 1, 7)
        arm(blade(path, .062 * np.interp(t, [0, .3, .7, 1], [.8, 1, .7, .04]), .020 * (1 - .6 * t), (.84, -.55, .1), "stone", "gold", flat=.62, smooth=40))


def build(library):
    design = Design(rig(library))
    model = Model("warden", design, look={"age": .9, "moss": .45, "moss_low": .3, "shade": .45})
    k = Knight(model, size=SIZE, torso=(1.20, 1.14), arm=1.22, leg=1.22, hand=1.52, head=1.02)
    k.chassis()
    k.core(.116, .250, .072)
    k.cuirass(rim=.013)
    k.medallion(radius=.095)
    k.mantle(spread=1.04)
    k.ribs()
    k.pelvis(buckle=1.25)
    tabards(k)
    k.tassets(length=1.22, rim=.012)
    k.helmet()
    k.wings(lengths=(.330, .285, .235, .180), region="gold", splay=.105, width=.060, root=.034)
    halo(k)
    pauldrons(k)
    k.upper_arm()
    k.elbow()
    k.forearm()
    k.hand()
    k.thigh()
    k.knee()
    k.shin()
    k.foot()
    return model


if __name__ == "__main__":
    args = cli.parse("library", "out")
    write_character(args.out, build(args.library), args.draft, args.cache)
