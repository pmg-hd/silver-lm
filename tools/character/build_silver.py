"""Builds assets/models/silver.glb.

blender -b -P build_silver.py -- --ual Mannequin_F.glb --makehuman <data dir> --out silver.glb
"""

import argparse
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np  # noqa: E402

from kit.context import Context  # noqa: E402
from outfit import bake, swatches  # noqa: E402

MODULES = ("skin", "legs", "hips", "torso", "arms", "head", "hair", "tails")
MORPHS = ("blink", "smile", "focus", "pain", "mouth_open")


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--ual", required=True)
    a.add_argument("--makehuman", required=True)
    a.add_argument("--out", required=True)
    a.add_argument("--only", default="", help="comma separated subset of modules, for fast iteration")
    a.add_argument("--atlas", type=int, default=2048)
    a.add_argument("--dump-textures", default="")
    o = a.parse_args(sys.argv[sys.argv.index("--") + 1:])
    t0 = time.time()
    np.random.seed(7)
    ctx = Context(o.ual, o.makehuman)
    ctx.armor.size = ctx.cloth.size = o.atlas
    swatches.add(ctx)
    names = [m for m in MODULES if not o.only or m in o.only.split(",")]
    for m in names:
        mod = __import__(f"outfit.{m}", fromlist=["build"])
        mod.build(ctx)
        print(f"[silver] {m}: {ctx.model.stats()[1]} triangles, {time.time() - t0:.1f} s", flush=True)
    materials, textures = bake.bake(ctx)
    if o.dump_textures:
        for k, data in textures.items():
            open(os.path.join(o.dump_textures, k + ".png"), "wb").write(data)
    tmp = o.out + ".tmp"
    report, size = ctx.model.export(tmp, materials, textures, MORPHS if "head" in names else ())
    os.replace(tmp, o.out)
    for name, nv, nt in report:
        print(f"[silver]   {name:14s} {nv:6d} vertices {nt:6d} triangles")
    print(f"[silver] {sum(r[2] for r in report)} triangles, {len(ctx.rig.bones)} joints, {size / 1e6:.1f} MB, {time.time() - t0:.1f} s")


main()
