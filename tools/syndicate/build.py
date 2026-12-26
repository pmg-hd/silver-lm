"""Builds one figure. blender -b -P build.py -- trooper LIBRARY.glb MAKEHUMAN_DATA OUT.glb [--draft]"""

import argparse
import importlib
import os
import sys
import tempfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy  # noqa: E402


def main():
    a = argparse.ArgumentParser()
    a.add_argument("who", choices=("trooper", "soren"))
    a.add_argument("library")
    a.add_argument("makehuman")
    a.add_argument("out")
    a.add_argument("--draft", action="store_true", help="fast, noisier textures")
    a.add_argument("--cache", default=os.path.join(tempfile.gettempdir(), "syndicate_cache"))
    o = a.parse_args(sys.argv[sys.argv.index("--") + 1:])
    os.makedirs(o.cache, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    module = importlib.import_module(o.who)
    figure = module.build(o.library, o.makehuman)
    figure.export(o.out, o.draft, o.cache, getattr(module, "MORPHS", ()))


main()
