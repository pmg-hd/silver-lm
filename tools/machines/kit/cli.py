"""Command line shared by the build scripts (everything after `--`)."""

import argparse
import os
import sys
import tempfile

import bpy


def parse(*positional):
    parser = argparse.ArgumentParser()
    for name in positional:
        parser.add_argument(name)
    parser.add_argument("--draft", action="store_true", help="fast, noisier textures")
    parser.add_argument("--cache", default=os.path.join(tempfile.gettempdir(), "machines_cache"))
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    args = parser.parse_args(argv)
    os.makedirs(args.cache, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return args
