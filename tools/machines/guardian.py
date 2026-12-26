"""Guardian of the Dawn Temples (2.3 m). blender -b -P guardian.py -- LIBRARY.glb OUT.glb [--draft]"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import cli  # noqa: E402
from kit.knight import Knight  # noqa: E402
from kit.model import Model, write_character  # noqa: E402
from kit.rig import Design, Rig  # noqa: E402

LEG = 1.285
HAND = 1.62
OFFSETS = {
    "pelvis": LEG, "calf": LEG, "foot": LEG, "ball": 1.30, "lowerarm": 1.278, "hand": 1.32,
    "thumb": HAND, "index": HAND, "middle": HAND, "ring": HAND, "pinky": HAND,
}


def rig(library):
    return Rig(library, 1.265, OFFSETS, shoulder=(.300, 1.800, -.050), hip=(.114, 1.199, .000))


def shoulders(k):
    """The left pauldron is whole; the right one lost its outer half and the last lame."""
    cap, lames, crest, jewels = k.pauldron_parts()
    arm = lambda p, mirror: k.limb(p, "upperarm_l", "upperarm_l", "lowerarm_l", k.UPPER, k.arm_bulk, mirror)
    for part in (cap, *lames, crest, *jewels):
        arm(part, False)
    cap, lames, crest, _ = k.pauldron_parts()
    cap.cut([.100, -.030, .060], [.80, -.42, .42], "broken")
    cap.cut([.120, .010, -.030], [.86, -.25, -.44], "broken")
    cap.cut([.090, .080, .050], [.62, .60, .50], "broken")
    lames[0].cut([.060, -.120, .090], [.55, -.30, .78], "broken")
    crest.cut([.085, .150, .0], [.90, .30, .30], "broken")
    for part in (cap, lames[0], crest):
        k.model.add(part, "upperarm_r", right_arm(k))


def right_arm(k):
    """Mirrored frame of the left upper arm, for parts that exist on the right only."""
    m, real = k.design.limb("upperarm_l", "lowerarm_l")
    s = k.size * k.arm_bulk
    return np.diag([-1.0, 1.0, 1.0, 1.0]) @ m @ np.diag([s, real / k.UPPER, s, 1.0])


def build(library):
    design = Design(rig(library))
    model = Model("guardian", design, look={"age": 1.0, "moss": .55, "moss_low": .35, "shade": .45})
    k = Knight(model, hand=1.56)
    k.chassis()
    k.core()
    k.cuirass()
    k.medallion()
    k.mantle()
    k.ribs()
    k.pelvis()
    k.tabard()
    k.tassets()
    k.helmet()
    k.wings()
    shoulders(k)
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
