"""Loads the modelling kit of tools/character under a name of its own (`body_kit`)."""

import importlib
import importlib.machinery
import importlib.util
import os
import sys

TOOLS = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))

sys.dont_write_bytecode = True
_spec = importlib.machinery.ModuleSpec("body_kit", None, is_package=True)
_spec.submodule_search_locations = [os.path.join(TOOLS, "character", "kit")]
sys.modules["body_kit"] = importlib.util.module_from_spec(_spec)

body = importlib.import_module("body_kit.body")
bgeo = importlib.import_module("body_kit.geo")
bglb = importlib.import_module("body_kit.glb")
bpaint = importlib.import_module("body_kit.paint")
brig = importlib.import_module("body_kit.rig")
