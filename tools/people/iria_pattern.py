"""Optional pattern pass for Iria. Run with GarmentCode 3b3c23c on PYTHONPATH.

Lengths are centimetres in GarmentCode and metres in the game's bind pose.
The saved dimensions keep the normal kit build independent of PyGarment.
"""
import json
from pathlib import Path

import pygarment as gc
from assets.garment_programs.sleeves import SleevePanel
from assets.garment_programs.skirt_paneled import SkirtPanel
from assets.garment_programs.bands import StraightBandPanel

body = dict(arm_length=46, wrist=16, shoulder_w=26, height=167, head_l=25, _shoulder_incl=8)
design = {
    "sleeve_angle": {"v": 12},
    "standing_shoulder": {"v": False},
    "end_width": {"v": 1.26},
    "connect_ruffle": {"v": 1},
    "length": {"v": .58},
    "cuff": {"top_ruffle": {"v": 1.48}},
}
armhole = gc.EdgeSeqFactory.from_verts([0, 0], [3, 7], [4, 16])
panel = SleevePanel("bolero", body, design, armhole)
width = panel.interfaces["out"].projecting_edges().length()
cuff = StraightBandPanel("cuff", width, 3.6)
skirt = SkirtPanel("panel", waist_length=9.2, length=78.5, ruffles=1.13, flare=5.8)


def metres(edge):
    return round(edge.length() / 100, 7)


dimensions = {
    "sleeve_opening": 2 * metres(panel.interfaces["out"].edges),
    "cuff_opening": 2 * metres(cuff.interfaces["top"].edges),
    "cuff_depth": metres(cuff.interfaces["left"].edges),
    "sleeve_length": metres(panel.interfaces["top"].edges),
    "panel_top": metres(skirt.waist),
    "panel_hem": metres(skirt.bottom),
}
Path(__file__).with_name("iria_pattern.json").write_bytes(
    (json.dumps(dimensions, indent=2) + "\n").encode()
)
