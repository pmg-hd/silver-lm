"""Shared anatomy of the Dawn Temple guardians: limestone armour over a silver mechanism.

Shapes are written in *guardian metres* (a 2.3 m statue). A `Knight` maps them onto a rig: torso
and head shapes are absolute positions scaled by `size`; limb shapes live in the frame of their
bone (origin at the joint, -Y towards the next joint, +Z front, +X outwards).
"""

import numpy as np

from .geo import (Form, Part, ball, bezier, blade, box, lathe, loft, lozenge, plate, polygon, prism, rad, rect, rivet, sweep,
                  tube, turn, wrap)

TORSO = [  # -y, cx, cz, rx, front, back, exponent
    (-1.93, 0, -.015, .080, .080, .085, 2.0), (-1.88, 0, -.020, .130, .095, .110, 2.0),
    (-1.84, 0, -.020, .226, .122, .142, 2.3), (-1.79, 0, -.012, .264, .150, .162, 2.7),
    (-1.70, 0, -.002, .252, .172, .162, 2.8), (-1.61, 0, .000, .216, .162, .142, 2.6),
    (-1.52, 0, .000, .178, .138, .122, 2.4), (-1.43, 0, -.002, .156, .120, .110, 2.3),
    (-1.35, 0, -.006, .152, .116, .110, 2.2), (-1.28, 0, -.010, .172, .126, .126, 2.3),
    (-1.18, 0, -.012, .204, .146, .150, 2.3), (-1.09, 0, -.012, .196, .138, .150, 2.3),
]
CORE_Y = 1.690


def bump(x, centre, width):
    return np.exp(-((x - centre) / width) ** 2)


def wrap_angle(u):
    return (u + np.pi) % (2 * np.pi) - np.pi


def peak(s, power=1.0):
    """0 at both ends of an outline, 1 in the middle."""
    return np.clip(1 - np.abs(2 * np.asarray(s, float) - 1), 0, 1) ** power


def ease(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Knight:
    def __init__(self, model, size=1.0, torso=(1, 1), arm=1.0, leg=1.0, hand=1.40, head=1.0, trim="stone:line"):
        self.model, self.design = model, model.design
        self.size, self.arm_bulk, self.leg_bulk, self.hand_scale, self.head_scale = size, arm, leg, hand, head
        self.torso_scale = torso
        self.trim = trim            # border of the secondary plates
        self.torso = Form(TORSO)
        self.head_pivot = np.array([0, 2.003, .006])

    # --- placement ------------------------------------------------------------------------------

    def body(self, part, bones, mirror=False):
        s, (x, z) = self.size, self.torso_scale
        return self.model.add(part, bones, np.diag([s * x, s, s * z, 1.0]), mirror)

    def limb(self, part, bones, bone, child, length, bulk, mirror=True):
        """`length` is the guardian length of the segment, used to stretch the shape."""
        m, real = self.design.limb(bone, child)
        k = self.size * bulk
        return self.model.add(part, bones, m @ np.diag([k, real / length, k, 1.0]), mirror)

    def head(self, part, mirror=False):
        k = self.size * self.head_scale
        m = np.diag([k, k, k, 1.0])
        m[:3, 3] = self.design.pos("Head") - k * self.head_pivot
        return self.model.add(part, "Head", m, mirror)

    # --- torso ----------------------------------------------------------------------------------

    def chassis(self):
        t = self.torso
        cavity = Form(TORSO, keel=lambda u, v: -0.075 * bump(wrap_angle(u), 0, .40) * bump(v, -CORE_Y, .100))
        self.body(wrap(cavity, [(-1.86, -.03), (-1.80, -.022), (-1.75, -.022), (-1.69, -.022), (-1.63, -.022), (-1.57, -.026),
                                (-1.50, -.050)], 26, "dark", top="dark", bottom="dark"), "spine_03")
        # Bellows of the waist: two overlapping drums, one per bone.
        rows = [(-1.52, -.050), (-1.50, -.034), (-1.46, -.034), (-1.42, -.036), (-1.38, -.044)]
        self.body(wrap(t, rows, 18, "dark", top="dark", bottom="dark"), "spine_02")
        rows = [(-1.42, -.060), (-1.402, -.034), (-1.372, -.034, "silver"), (-1.366, -.024, "silver"), (-1.352, -.024, "silver"),
                (-1.346, -.034), (-1.334, -.034, "silver"), (-1.328, -.022, "silver"), (-1.312, -.022, "silver"), (-1.306, -.034),
                (-1.25, -.050)]
        self.body(wrap(t, rows, 18, "dark", top="dark", bottom="dark"), "spine_01")

    def core(self, width=.092, height=.205, depth=.060):
        """The aether crystal and the ribs that hold it like the prongs of a ring."""
        w, h = width / 2, height / 2
        self.body(cut_crystal(w, h, depth / 2).move(0, CORE_Y, .108), "spine_03")
        frame = np.array([(0, 1.18), (-1.22, .10), (-1.22, -.10), (0, -1.18), (1.22, -.10), (1.22, .10)]) * [w, h]
        self.body(prism(frame, -.012, .004, .003, "gold").move(0, CORE_Y, .074), "spine_03")
        self.body(prism(frame * .86, -.004, .002, .002, "glow").move(0, CORE_Y, .080), "spine_03")
        for k, (y, reach) in enumerate(((1.772, 8.5), (1.722, 11.5), (1.672, 11.0), (1.622, 8.0))):
            u = np.linspace(rad(32), rad(reach), 8)
            s = np.linspace(0, 1, 8)
            v = -y + .036 * s - .014 * s ** 3
            path = self.torso(u, v, .000) + np.stack([0 * s, 0 * s, .010 * np.sin(np.pi * s) - .022 * s ** 3], -1)
            width = np.interp(s, [0, .5, 1], [.024, .019, .004])
            self.body(blade(path, width, np.interp(s, [0, 1], [.016, .008]), (.35, 0, 1), "silver" if k in (1, 2) else "gold", smooth=50),
                      "spine_03", mirror=True)

    def cuirass(self, art="stone:feather", rim=.012, border="gold"):
        t = self.torso
        surface = lambda u, v: t(u, v, .020)
        # The opening is a long lozenge around the core.
        opening = lambda s: rad(5.5) + rad(18.5) * np.where(s < .44, s / .44, (1 - s) / .56) ** .9
        chest = plate(
            surface, left=opening, right=lambda s: rad(97) + 0 * s,
            top=lambda s: -1.838 + .038 * s + .085 * ease(.55, 1, s),
            bottom=lambda s: -1.512 - .092 * s ** .8 + .014 * np.sin(np.pi * s),
            nu=11, nv=8, thick=.042, rim=rim, bevel=.006, lift=.006, groove=.005, panel=art, rim_region=border,
            relief=lambda s, t: .012 * np.exp(-((s - .40) / .26) ** 2 - ((t - .42) / .26) ** 2),
            panel_pat=(.50, .47, .150))
        self.body(chest, "spine_03", mirror=True)
        back = plate(
            surface, left=rad(103), right=lambda s: rad(169) - rad(5) * np.sin(np.pi * s),
            top=lambda s: -1.755 - .080 * ease(0, .5, s), bottom=lambda s: -1.595 + .080 * s,
            nu=8, nv=6, thick=.040, rim=rim, rim_region=self.trim, panel="stone:scroll", panel_pat=(.52, .55, .125),
            relief=lambda s, t: .010 * np.exp(-((s - .55) / .32) ** 2 - ((t - .35) / .30) ** 2))
        self.body(back, "spine_03", mirror=True)
        # Vertebrae in the channel between the back plates.
        for k, y in enumerate(np.linspace(1.62, 1.50, 4)):
            p = t(np.pi, -y, .000)
            self.body(box(.042, .026, .034, .005, "silver").transform(turn([1, 0, 0], -12)).move(0, y + .013, p[2]), "spine_03")

    def medallion(self, radius=.088, y=1.735):
        z = self.torso(np.pi, -y, .032)[2]
        flip = turn([0, 1, 0], 180)
        parts = [prism(polygon(20, radius), -.022, .010, .005, "stone", face="stone:sun", pat=radius)]
        a = np.linspace(0, 2 * np.pi, 21)[:-1]
        parts.append(sweep(rect(.014, .012, .003), np.stack([np.cos(a) * radius, np.sin(a) * radius, 0 * a + .008], -1),
                           (0, 0, 1), "gold", closed=True))
        parts.append(lozenge(.030, .046, .012, "crystal").move(0, 0, .011))
        for p in parts:
            self.body(p.transform(flip).move(0, y, z), "spine_03")

    def mantle(self, spread=1.0, drop=.0):
        """Stone yoke around the neck that closes the top of the torso, plus the collar."""
        def yoke(u, v, off=0.0):
            u, v, off = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float), np.asarray(off, float))
            s, c = np.sin(u), np.cos(u)
            point = np.where(c > 0, .034, .050) * np.abs(c) ** 6
            rx = .092 + (.240 * spread - .092) * v
            rz = .094 + (np.where(c > 0, .146, .162) + point - .094) * v
            y = 1.915 - .092 * v ** 1.4 - (.034 + drop) * np.abs(c) ** 3 * v ** 2 - .016 * np.abs(s) * v
            return np.stack([s * (rx + .4 * off), y + .9 * off, -.014 + c * (rz + .4 * off)], -1)

        rows = [(0.0, 0, "stone"), (.10, .004, "stone"), (.58, .010, "stone:knot"), (.88, .012, "gold"), (.90, .016, "gold"),
                (1.0, .014, "stone"), (1.03, .004, "stone"), (1.01, -.026, "stone"), (.70, -.030)]
        self.body(wrap(yoke, rows, 30, "stone"), "spine_03")
        collar = Form([(-2.02, 0, -.012, .120, .116, .126, 2), (-1.95, 0, -.012, .108, .106, .112, 2),
                       (-1.88, 0, -.012, .104, .104, .106, 2)])

        def rise(u, v):
            """Taller at the nape, open under the chin."""
            return (-.046 * (1 - np.cos(u)) / 2 + .012 * np.clip(np.cos(u), 0, 1) ** 8) * np.clip((-1.88 - v) / .06, 0, 1)

        shape = lambda u, v, off=0.0: collar(u, v + rise(u, v), off)
        self.body(wrap(shape, [(-1.870, -.014, "stone"), (-1.940, -.014, "gold"), (-1.950, -.011, "gold"), (-1.950, .001, "gold"), (-1.940, .003, "gold"),
                               (-1.934, 0, "stone:knot"), (-1.896, 0, "stone"), (-1.875, .006, "stone")], 26, "stone"), "spine_03")
        neck = Form([(-2.03, 0, .000, .058, .060, .060, 2), (-1.86, 0, -.012, .064, .064, .064, 2)])
        rows = []
        for k in range(4):
            y = 1.985 - .034 * k
            rows += [(-y, 0, "dark"), (-y + .006, .007, "silver"), (-y + .022, .007, "silver"), (-y + .028, 0, "dark")]
        self.body(wrap(neck, rows, 14, "dark", top="dark", bottom="dark"), "neck_01")

    def ribs(self):
        """Overlapping stone lames under the breastplate, pointed at the front and the back."""
        t = self.torso
        dip = lambda amount: (lambda u: amount * np.clip(np.cos(u), 0, 1) ** 5 + .6 * amount * np.clip(-np.cos(u), 0, 1) ** 5)
        # Every lame takes its share of the bend, so that none bursts through its neighbour.
        for y, off, amount, bones in ((1.575, .002, .034, {"spine_03": .55, "spine_02": .45}), (1.513, .001, .038, {"spine_02": 1}),
                                      (1.451, .000, .040, {"spine_02": .4, "spine_01": .6})):
            d = dip(amount)
            shape = lambda u, v, o=0.0, d=d: t(u, v + d(u), o)
            rows = [(-y, -.012, "stone"), (-y + .004, off, "stone"), (-y + .046, off, "stone"), (-y + .049, off + .004, self.trim),
                    (-y + .063, off + .004, "stone"), (-y + .067, off - .001, "stone"), (-y + .061, off - .024, "stone")]
            self.body(wrap(shape, rows, 28, "stone"), bones)

    # --- hips -----------------------------------------------------------------------------------

    def pelvis(self, buckle=1.0):
        t = self.torso
        self.body(wrap(t, [(-1.29, -.045), (-1.27, -.030), (-1.17, -.030), (-1.12, -.040), (-1.075, -.075), (-1.045, -.13)],
                       18, "dark", top="dark", bottom="dark"), "pelvis")
        dip = lambda u: .022 * np.clip(np.cos(u), 0, 1) ** 8
        belt = lambda u, v, o=0.0: t(u, v + dip(u), o)
        self.body(wrap(belt, [(-1.285, -.012, "stone"), (-1.288, .014, "gold"), (-1.277, .018, "stone:knot"), (-1.222, .020, "stone"),
                              (-1.215, .026, "stone"), (-1.203, .026, "stone"), (-1.196, .010, "stone"), (-1.200, -.030)], 30, "stone"), "pelvis")
        z = t(0.0, -1.245, .028)[2]
        k = buckle
        frame = np.array([(0, .062), (-.030, .022), (-.072, 0), (-.030, -.026), (0, -.080), (.030, -.026), (.072, 0), (.030, .022)]) * k
        self.body(prism(frame, -.010, .010, .004, "gold").move(0, 1.228, z), "pelvis")
        self.body(lozenge(.046 * k, .078 * k, .016, "crystal").move(0, 1.226, z + .009), "pelvis")

    def tabard(self, length=.45, width=.072, art="stone:rune", back=True):
        for sign, z in ((1, .172), (-1, .182)) if back else ((1, .172),):
            def surface(u, v, sign=sign, z=z):
                u, v = np.broadcast_arrays(np.asarray(u, float), np.asarray(v, float))
                t = (v + 1.20) / length
                return np.stack([sign * u, -v, sign * (z + .030 * t - 2.0 * u * u)], -1)

            self.body(plate(surface, left=lambda t: -width * (1 - .22 * t), right=lambda t: width * (1 - .22 * t),
                            top=-1.205, bottom=lambda s: -1.20 + length - .075 * (1 - peak(s)), nu=5, nv=7, thick=.024, rim=.010, bevel=.005,
                            rim_region=self.trim, panel=art, panel_pat=(.5, .47, length * .44)), "pelvis")

    def tassets(self, rear=True, rim=.010, length=1.0):
        skirt = Form([(-1.225, 0, -.010, .228, .168, .174, 2.3), (-1.13, 0, -.010, .252, .184, .192, 2.3),
                      (-1.03, 0, -.010, .268, .200, .208, 2.3), (-.85, 0, -.010, .272, .206, .214, 2.3)])
        # Hung from the belt line, level with the hip joint: sharing the thigh swings a plate like a hinge.
        hinge = lambda share: {"pelvis": 1 - share, "thigh_l": share}

        def lame(u0, u1, v0, v1, point, off, bones, art="stone", border=None):
            v1 = v0 + (v1 - v0) * length
            size = .5 * (v1 + point - v0)
            self.body(plate(lambda u, v: skirt(u, v, off), rad(u0), rad(u1), v0, lambda s: v1 + point * peak(s, .9), nu=6, nv=4,
                            thick=.026, rim=rim, bevel=.005, rim_region=border or self.trim, panel=art, panel_pat=(.5, .50, size * .92)),
                      bones, mirror=True)

        lame(54, 126, -1.105, -.960, .075, .010, hinge(.88), "stone:scroll")
        lame(48, 132, -1.215, -1.105, .055, .026, hinge(.60))
        lame(20, 50, -1.205, -1.035, .060, .016, hinge(.94), "stone:scroll")
        if rear:
            lame(131, 161, -1.205, -1.035, .060, .004, hinge(.45), "stone:scroll")

    # --- head -----------------------------------------------------------------------------------

    HELM = [(-2.262, 0, -.010, .004, .004, .004, 2), (-2.252, 0, -.008, .026, .030, .034, 2), (-2.215, 0, -.002, .060, .074, .078, 2),
            (-2.155, 0, .004, .083, .102, .106, 2.1), (-2.085, 0, .006, .090, .112, .114, 2.1), (-2.020, 0, .006, .084, .108, .110, 2.1),
            (-1.970, 0, .006, .072, .100, .112, 2.0), (-1.925, 0, .006, .054, .088, .122, 2.0)]

    def helmet(self):
        k = Form(self.HELM)
        self.head(wrap(k, [(-2.236, -.014), (-2.20, -.014), (-2.13, -.016), (-2.05, -.018), (-1.98, -.020), (-1.955, -.030)], 16, "dark",
                       top="dark", bottom="dark"))
        # The mask: two smooth halves with a ridge that leave one vertical slit between them.
        keel = lambda u, v: .020 * bump(wrap_angle(u), 0, .36) + .010 * bump(v, -1.955, .06) * bump(wrap_angle(u), 0, .6)
        ridge = Form(self.HELM, keel=keel)
        mask = plate(lambda u, v: ridge(u, v, .006), left=lambda t: rad(3.8 - .8 * t), right=lambda t: rad(66 - 10 * t ** 2),
                     top=lambda s: -2.166 + .016 * s, bottom=lambda s: -1.905 - .092 * ease(0, 1, s), nu=8, nv=8, thick=.018,
                     rim=.0060, bevel=.003, lift=.0025, groove=.003, panel="pale")
        self.head(mask, mirror=True)
        slit = np.array([ridge(rad(a), -np.linspace(2.156, 1.962, 9), -.006) for a in (-5, 5)]).transpose(1, 0, 2)
        glow = Part()
        glow.grid(slit, "glow")
        self.head(glow)
        self.head(plate(lambda u, v: ridge(u, v, .010), rad(-9), rad(9), lambda s: -1.955 - .018 * peak(s), lambda s: -1.898 - .012 * (1 - peak(s)),
                        nu=2, nv=2, thick=.022, sides="", bevel=.003, panel="gold", back="gold", wall="gold"))
        # Skull, brow and comb.
        self.head(plate(lambda u, v: k(u, v, .008), left=rad(68), right=rad(292), top=lambda s: -2.250 + 0 * s,
                        bottom=lambda s: -1.985 + .055 * np.sin(np.pi * s) ** 2, nu=16, nv=7, thick=.020, rim=.010, bevel=.004,
                        rim_region=self.trim))
        self.head(plate(lambda u, v: k(u, v, .010), left=rad(-70), right=rad(70), top=-2.250,
                        bottom=lambda s: -2.166 + .036 * peak(s, 1.8) + .012 * (1 - peak(s)), nu=10, nv=5, thick=.022, rim=.010, bevel=.004,
                        rim_region="gold", sides="b"))
        self.head(lozenge(.028, .050, .012, "crystal").transform(turn([1, 0, 0], -10)).move(0, 2.164, .134))
        a = np.linspace(rad(-40), rad(122), 13)
        arc = np.stack([0 * a, 2.118 + .148 * np.cos(a), -.004 - .134 * np.sin(a)], -1)
        height = .016 + .018 * np.sin(np.linspace(0, np.pi, 13)) ** .8
        self.head(blade(arc, .020 * np.ones(13), height * 2.0, np.stack([0 * a, np.cos(a), -np.sin(a)], -1), "gold", flat=.30, smooth=50))

    def wings(self, lengths=(.250, .215, .170, .120), region="silver", splay=.070, width=.050, y=2.092, root=.030, vane="silver"):
        """Wing ornament at the temples: a boss and broad feathers that sweep up, back and out."""
        for k, length in enumerate(lengths):
            a = rad(16 + 17 * k)
            up, back = np.cos(a), np.sin(a)
            out = splay * (1 + .10 * k)
            start = np.array([.100 + .004 * k, y + .008 - .010 * k, .004 - .010 * k])
            path = bezier([start, start + [out * .55, length * .36 * up, -length * .20 * back],
                           start + [out * 1.10, length * .72 * up, -length * .74 * back],
                           start + [out * .95, length * 1.0 * up, -length * 1.02 * back]], 8)
            t = np.linspace(0, 1, 8)
            w = width * (1 - .08 * k) * np.interp(t, [0, .18, .45, .75, .92, 1], [.50, .82, 1.0, .82, .42, .03])
            self.head(blade(path, w, .012 * (1 - .55 * t), (.72, .10, .62), region, lean=.35, smooth=24), mirror=True)
        disc = turn([0, 0, 1], -90)
        self.head(lathe([(-.026, .010, "gold"), (-.024, root * .62, "gold"), (-.014, root * .72, "silver"), (-.012, root, "silver"),
                         (.010, root * 1.05)], 12, "gold", bottom=False).transform(disc).move(.104, y, .004), mirror=True)
        self.head(lozenge(.022, .036, .009, "crystal").transform(turn([0, 1, 0], 90)).move(.129, y, .004), mirror=True)

    # --- arms -----------------------------------------------------------------------------------

    UPPER, FORE = .35, .36
    DOME = [(-.150, -.014, 0, .020, .020, .020, 2), (-.140, -.014, 0, .070, .072, .072, 2), (-.112, -.014, 0, .118, .120, .120, 2.1),
            (-.060, -.012, 0, .158, .152, .152, 2.3), (.000, -.010, 0, .178, .162, .162, 2.3), (.080, -.006, 0, .182, .156, .156, 2.3),
            (.150, -.004, 0, .166, .142, .142, 2.3), (.250, .000, 0, .136, .122, .122, 2.2)]

    def pauldron_parts(self, border="gold"):
        """Dome, two lames and their ornaments, in the frame of the upper arm."""
        dome = Form(self.DOME)
        ridge = lambda s, t: .016 * np.exp(-((s - .5) / .055) ** 2) * ease(0, .25, t)
        cap = plate(lambda u, v: dome(u, v, .004), rad(-16), rad(196), lambda s: -.128 + .030 * (1 - peak(s, .5)),
                    lambda s: .030 + .085 * peak(s, .85), nu=14, nv=7, thick=.032, rim=.013, bevel=.006, lift=.006, relief=ridge,
                    rim_region=border, panel="stone:scroll", panel_pat=(.5, .54, .112))
        lames = []
        for v0, v1, off in ((.040, .128, -.012), (.110, .200, -.022)):
            lames.append(plate(lambda u, v, off=off: dome(u, v, off), rad(-4), rad(184), lambda s, v0=v0: v0 + .030 * peak(s),
                               lambda s, v1=v1: v1 + .055 * peak(s, .85), nu=12, nv=2, thick=.024, rim=.011, bevel=.005, relief=ridge,
                               rim_region=self.trim, sides="lrb"))
        # A raised collar on the neck side, like the peak of Silver's own pauldrons.
        fin = np.linspace(rad(8), rad(172), 11)
        rise = np.sin(np.linspace(0, np.pi, 11)) ** .8
        path = dome(fin, -.106 + 0 * fin, .010) + np.stack([.010 * rise, .040 * rise, 0 * rise], -1)
        radial = np.stack([np.sin(fin), 0 * fin + .35, np.cos(fin)], -1)
        crest = blade(path, .020 + .078 * rise, .018, radial, "stone", "gold", flat=.74, smooth=40)
        gemstone = lozenge(.036, .064, .016, "crystal").transform(turn([0, 1, 0], 90)).move(.198, -.010, 0)
        seat = prism(np.array([(0, .048), (-.030, 0), (0, -.048), (.030, 0)]), -.014, .008, .003, "gold") \
            .transform(turn([0, 1, 0], 90)).move(.191, -.010, 0)
        return cap, lames, crest, [seat, gemstone]

    def upper_arm(self):
        arm = lambda p, bones="upperarm_l": self.limb(p, bones, "upperarm_l", "lowerarm_l", self.UPPER, self.arm_bulk)
        arm(ball(.078, 14, 7, "silver"))
        arm(lathe([(.045, .040, "dark"), (.060, .056, "gold"), (.075, .056, "dark"), (.080, .050, "dark"), (.325, .050)], 12, "dark"))
        for x, z in ((.052, .032), (.052, -.032), (-.050, 0)):
            arm(tube([(x, -.070, z), (x * .95, -.320, z)], .011, 6, "silver", up=(0, 0, 1)))
        sleeve = Form([(.10, 0, 0, .086, .090, .090, 2.2), (.18, 0, 0, .090, .094, .093, 2.3), (.24, 0, 0, .084, .087, .086, 2.3), (.30, 0, 0, .075, .078, .077, 2.2)])
        dip = lambda u: .018 * np.clip(np.sin(u), 0, 1) ** 3
        shape = lambda u, v, o=0.0: sleeve(u, v + dip(u) * np.clip((v - .15) / .1, 0, 1), o)
        arm(wrap(shape, [(.130, -.024, "stone"), (.120, -.018, "stone"), (.118, .000, "stone"), (.215, .000, "stone:knot"), (.258, .000, "gold"),
                         (.262, .006, "gold"), (.274, .005, "stone"), (.278, -.004, "stone"), (.262, -.022)], 20, "stone"))

    def elbow(self):
        fore = lambda p: self.limb(p, "lowerarm_l", "lowerarm_l", "hand_l", self.FORE, self.arm_bulk)
        across = turn([0, 0, 1], 90)
        fore(lathe([(-.066, .026, "gold"), (-.064, .036, "gold"), (-.054, .038, "dark"), (-.052, .052, "dark"), (.052, .052, "gold"),
                    (.054, .038, "gold"), (.064, .036, "gold"), (.066, .026, "gold")], 14, "gold").transform(across))
        cup = Form([(-.10, 0, 0, .050, .050, .050, 2), (-.05, 0, 0, .080, .078, .080, 2), (0, 0, 0, .088, .086, .092, 2), (.06, 0, 0, .084, .082, .088, 2),
                    (.12, 0, 0, .070, .070, .070, 2)])
        fore(plate(cup, rad(104), rad(256), lambda s: -.026 - .062 * peak(s), lambda s: .045 + .045 * peak(s), nu=7, nv=4, thick=.022, rim=.010,
                   bevel=.004, rim_region=self.trim, relief=lambda s, t: .016 * np.exp(-((s - .5) / .10) ** 2)))

    VAMBRACE = [(.020, 0, 0, .060, .062, .070, 2.2), (.070, 0, 0, .080, .084, .090, 2.3), (.130, 0, 0, .092, .098, .098, 2.4),
                (.200, 0, 0, .086, .094, .092, 2.4), (.280, 0, 0, .066, .076, .072, 2.3), (.345, 0, 0, .052, .062, .058, 2.2)]

    def forearm(self):
        f = Form(self.VAMBRACE)
        fore = lambda p: self.limb(p, "lowerarm_l", "lowerarm_l", "hand_l", self.FORE, self.arm_bulk)
        # The cuff rises on the outer side and leaves room for the bend at the front.
        flare = lambda u: -.038 * np.clip(np.cos(u - rad(150)), 0, 1) ** 2 + .020 * np.clip(np.cos(u), 0, 1) ** 2
        shape = lambda u, v, o=0.0: f(u, v + flare(u) * np.clip((.16 - v) / .10, 0, 1), o)
        fore(wrap(shape, [(.080, -.026, "stone"), (.050, -.020, "gold"), (.047, .002, "gold"), (.053, .010, "gold"), (.062, .010, "stone"),
                          (.067, .004, "stone:knot"), (.112, .004, "stone"), (.116, .009, "stone"), (.124, .009, "stone"), (.129, .003, "stone"),
                          (.200, .002, "stone"), (.296, .002, "stone"), (.300, .009, "gold"), (.316, .010, "stone"), (.322, .004, "stone"),
                          (.334, -.004, "dark"), (.322, -.030)], 22, "stone", bottom="dark"))
        fore(plate(lambda u, v: f(u, v, .010), rad(42), rad(138), lambda s: .165 - .034 * peak(s), lambda s: .232 + .055 * peak(s), nu=5, nv=4,
                   thick=.018, rim=.009, bevel=.004, rim_region=self.trim, panel="stone:scroll", panel_pat=(.5, .5, .064),
                   relief=lambda s, t: .006 * peak(s)))
        x = f(rad(90), .205, .018)[0]
        fore(lozenge(.026, .056, .012, "crystal").transform(turn([0, 1, 0], 90)).move(x, -.205, 0))
        fore(lathe([(.310, .040), (.365, .038)], 12, "dark"))

    def hand(self):
        """Articulated gauntlet with a stone back plate."""
        h = self.hand_scale * self.size
        m = self.design.bone("hand_l") @ np.diag([-1.0, -1.0, 1.0, 1.0])
        put = lambda p, bone, mat: self.model.add(p, bone, mat @ np.diag([h, h, h, 1.0]), True)
        put(box(.042, .118, .092, .010, "dark", taper=.86, taper_d=1.06).move(-.002, -.004, -.004), "hand_l", m)
        put(turned_cuff(), "hand_l", m)
        pad = Form([(0, 0, -.004, .025, .048, .048, 3), (.12, 0, -.004, .020, .053, .053, 3)])
        put(plate(lambda u, v: pad(u, v, .006), rad(18), rad(162), lambda s: .010 - .012 * peak(s), lambda s: .098 + .014 * peak(s), nu=5, nv=3,
                  thick=.012, rim=.006, bevel=.0025, lift=.003, groove=.002, rim_region="gold"), "hand_l", m)
        for finger, w in (("index", .0225), ("middle", .0235), ("ring", .0225), ("pinky", .020), ("thumb", .025)):
            for n in (1, 2, 3):
                bone = f"{finger}_0{n}_l"
                b = self.design.bone(bone)
                f = b.copy()
                f[:3, 0], f[:3, 1], f[:3, 2] = -b[:3, 2], -b[:3, 1], -b[:3, 0]
                nxt = f"{finger}_0{n + 1}_l"
                length = np.linalg.norm(self.design.pos(nxt) - b[:3, 3]) / h if n < 3 else (.032 if finger != "thumb" else .036)
                part = box(w * (1.26 - .08 * n), length + (.004 if n < 3 else 0), w * (1.06 - .05 * n), .004, "silver",
                           taper=.92 if n < 3 else .66)
                put(part.move(0, .004, 0), bone, f)
                if n == 1:
                    put(rivet(w * .42, "gold", 6).transform(turn([0, 0, 1], -90)).move(w * .62, -.002, 0), bone, f)

    # --- legs -----------------------------------------------------------------------------------

    THIGH, SHIN = .515, .55
    CUISSE = [(.020, .014, 0, .100, .112, .114, 2.3), (.100, .012, 0, .106, .124, .118, 2.3), (.200, .008, .004, .100, .120, .108, 2.3),
              (.320, .003, .004, .084, .100, .088, 2.3), (.430, 0, .004, .070, .082, .072, 2.2)]

    def thigh(self, knots=True):
        f = Form(self.CUISSE)
        leg = lambda p, bones="thigh_l": self.limb(p, bones, "thigh_l", "calf_l", self.THIGH, self.leg_bulk)
        leg(ball(.092, 12, 6, "dark"))
        leg(lathe([(.03, .060, "dark"), (.40, .056, "silver"), (.41, .064, "silver"), (.45, .064, "dark"), (.46, .050, "dark"), (.51, .048)], 12, "dark"))
        dip = lambda u: .030 * np.clip(np.cos(u), 0, 1) ** 3
        shape = lambda u, v, o=0.0: f(u, v - dip(u) * np.clip((v - .30) / .08, 0, 1), o)
        leg(wrap(shape, [(.110, -.030, "stone"), (.070, -.024, "stone"), (.062, .000, "bare"), (.130, .002, "bare"), (.230, .002, "bare"),
                         (.322, .002, "stone"), (.325, .007, "stone"), (.331, .007, "stone:knot" if knots else "stone"), (.374, .006, "gold"),
                         (.378, .012, "gold"), (.390, .011, "stone"), (.395, .002, "stone"), (.385, -.024)], 24, "stone"))
        leg(plate(lambda u, v: f(u, v, .012), rad(-36), rad(50), lambda s: .080 - .020 * peak(s), lambda s: .230 + .070 * peak(s), nu=6, nv=5,
                  thick=.020, rim=.010, bevel=.005, rim_region="bare:line", panel="bare:scroll", panel_pat=(.5, .50, .088), relief=lambda s, t: .008 * peak(s)))

    def knee(self):
        shin = lambda p: self.limb(p, "calf_l", "calf_l", "foot_l", self.SHIN, self.leg_bulk)
        across = turn([0, 0, 1], 90)
        shin(lathe([(-.076, .026, "gold"), (-.074, .036, "gold"), (-.064, .038, "silver"), (-.060, .054, "dark"), (.060, .054, "silver"),
                    (.064, .038, "gold"), (.074, .036, "gold"), (.076, .026, "gold")], 16, "gold").transform(across))
        cup = Form([(-.14, 0, .010, .056, .074, .06, 2), (-.07, 0, .010, .078, .090, .06, 2), (0, 0, .012, .086, .102, .06, 2), (.07, 0, .010, .078, .092, .06, 2),
                    (.15, 0, .004, .060, .078, .06, 2)], keel=lambda u, v: .014 * bump(wrap_angle(u), 0, .22) * bump(v, 0, .07))
        shin(plate(cup, rad(-74), rad(74), lambda s: -.034 - .090 * peak(s, .9), lambda s: .038 + .085 * peak(s, .9), nu=8, nv=5, thick=.024, rim=.011,
                   bevel=.005, lift=.006, rim_region="gold"))
        shin(prism(np.array([(0, .030), (-.016, 0), (0, -.030), (.016, 0)]), -.01, .008, .003, "gold").move(0, 0, .130))

    GREAVE = [(.030, 0, .002, .064, .072, .070, 2.2), (.100, .002, -.002, .076, .080, .094, 2.3), (.180, .004, -.008, .080, .078, .108, 2.3),
              (.290, .002, -.008, .066, .068, .090, 2.2), (.410, 0, -.002, .048, .058, .058, 2.1), (.480, 0, .002, .049, .060, .058, 2.1),
              (.540, 0, .006, .062, .076, .074, 2.1)]

    def shin(self):
        f = Form(self.GREAVE, keel=lambda u, v: .016 * bump(wrap_angle(u), 0, .24))
        shin = lambda p: self.limb(p, "calf_l", "calf_l", "foot_l", self.SHIN, self.leg_bulk)
        dip = lambda u: .045 * np.clip(-np.cos(u), 0, 1) ** 2
        shape = lambda u, v, o=0.0: f(u, v + dip(u) * np.clip((.17 - v) / .10, 0, 1), o)
        shin(wrap(shape, [(.110, -.026, "stone"), (.084, -.020, "gold"), (.080, .000, "gold"), (.085, .008, "gold"), (.095, .008, "stone"),
                          (.100, .003, "stone:knot"), (.142, .003, "stone"), (.146, .007, "stone"), (.153, .007, "stone"), (.157, .002, "stone"),
                          (.250, .000, "stone"), (.350, .000, "stone"), (.448, .000, "stone"), (.452, .007, "gold"), (.468, .008, "stone"),
                          (.473, .002, "stone"), (.505, .004, "stone"), (.512, -.004, "dark"), (.500, -.028)], 24, "stone", bottom="dark"))
        shin(plate(lambda u, v: f(u, v, .008), rad(-44), rad(44), lambda s: .215 - .040 * peak(s), lambda s: .290 + .130 * peak(s), nu=6, nv=5, thick=.016,
                   rim=.009, bevel=.004, rim_region=self.trim, panel="stone:scroll", panel_pat=(.5, .47, .088)))
        shin(ball(.048, 12, 6, "silver").move(0, -.55, 0))

    def foot(self):
        ankle = self.design.pos("foot_l")
        k = self.size * self.leg_bulk
        # Sections are drawn upright and travel from heel to toe.
        base = np.eye(4)
        base[:3, :3] = np.array([[1, 0, 0], [0, 0, 1], [0, -1, 0]], float) * k
        base[:3, 3] = [ankle[0], 0, ankle[2]]
        outline = np.array([(-.34, .95), (0, 1.0), (.34, .95), (.78, .58), (1.0, .20), (.95, 0), (.4, 0), (-.4, 0), (-.95, 0), (-1.0, .20), (-.78, .58)])

        def shoe(rows, bone, region="stone"):
            sections = [np.stack([outline[:, 0] * w, np.full(len(outline), -z), outline[:, 1] * h], -1) for z, w, h in rows]
            self.model.add(loft(sections, region), bone, base, True)

        shoe([(-.118, .026, .044), (-.108, .044, .080), (-.075, .056, .116), (-.020, .060, .138), (.035, .061, .136), (.095, .066, .108), (.150, .070, .080),
              (.172, .067, .070)], "foot_l")
        shoe([(.150, .062, .060), (.160, .071, .072), (.200, .072, .062), (.255, .058, .048), (.310, .032, .036), (.345, .008, .020)], "ball_l")
        for z, w, h, region in ((.070, .068, .126, self.trim.split(":")[0]), (.118, .073, .102, "gold")):
            shoe([(z - .012, w - .006, h - .008), (z - .008, w, h), (z + .008, w + .001, h - .004), (z + .012, w - .005, h - .014)], "foot_l", region)
        shoe([(.186, .068, .060), (.190, .076, .070), (.204, .076, .066), (.208, .066, .057)], "ball_l")


def turned_cuff():
    """Flared wrist ring of a gauntlet, in the frame of the hand."""
    return lathe([(-.034, .036, "gold"), (-.032, .043, "gold"), (-.024, .044, "stone"), (-.020, .040, "stone"), (.004, .035, "silver"),
                  (.008, .032, "silver"), (.020, .031)], 14, "stone", bottom=False)


def cut_crystal(w, h, d):
    """The tall lozenge of the emblem: a table framed by facets, front and back."""
    part = Part(smooth=5)
    ring = np.array([(0, 1), (-1, .06), (-1, -.06), (0, -1), (1, -.06), (1, .06)])
    rows = []
    for k, z in ((.44, 1.0), (1.0, .10), (1.0, -.10), (.44, -1.0)):
        rows.append(np.column_stack([ring[:, 0] * w * k, ring[:, 1] * h * k, np.full(6, z * d)]))
    base = part.grid(rows, "crystal", closed=True)
    part.cap(range(base, base + 6), "crystal")
    part.cap(range(base + 18, base + 24), "crystal", flip=True)
    return part
