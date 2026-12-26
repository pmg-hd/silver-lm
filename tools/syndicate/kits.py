"""Loads the modelling kits of the other characters under names of their own.

Both live in folders called `kit`, so they are registered as `body_kit` (tools/character: rig, fitted
body, small numeric helpers, GLB writer with morph targets) and `metal_kit` (tools/machines: bevelled
plates, atlas packing, baked wear)."""

import importlib
import importlib.machinery
import importlib.util
import os
import sys

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def _package(name, folder):
    spec = importlib.machinery.ModuleSpec(name, None, is_package=True)
    spec.submodule_search_locations = [os.path.join(TOOLS, folder, "kit")]
    sys.modules[name] = importlib.util.module_from_spec(spec)


sys.dont_write_bytecode = True
_package("body_kit", "character")
_package("metal_kit", "machines")

body = importlib.import_module("body_kit.body")
bgeo = importlib.import_module("body_kit.geo")
bglb = importlib.import_module("body_kit.glb")
bpaint = importlib.import_module("body_kit.paint")
brig = importlib.import_module("body_kit.rig")
geo = importlib.import_module("metal_kit.geo")
model = importlib.import_module("metal_kit.model")
paint = importlib.import_module("metal_kit.paint")
