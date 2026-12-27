"""Contact sheets of dressed residents, drawn by the game itself (`lineup` reads the kit like the game does).

python3 preview.py KIT.gltf OUT_DIR [--set faces|bodies|dressed] [--piece NAME[,NAME...]] [lineup options]

--set     faces: ten faces; bodies: eight figures; dressed (default): eight figures with clothes from the kit
--piece   the figures wear these pieces, completed with others: every garment has to work on all of them
Anything else goes to lineup: --back, --motion, --front, --clip Crouch_Idle_Loop, --face 1,0,0,0,0, --silver, --level, --cell 500.
Build it once with `cargo build -p slm-render --example lineup`. Plain Python with NumPy."""

import argparse
import json
import os
import random
import subprocess

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
CLOTH = ["#8fb8cf", "#e9e0cd", "#c9795a", "#7fa8a0", "#d2a24c", "#4a4f63", "#6a3f5c", "#3f6e86", "#5d4a3c"]
HAIR = [("#7a4e33", "#a8734c"), ("#2f2c3a", "#4a4660"), ("#d98a4b", "#f0b875"), ("#5c78b8", "#8fb0e0"), ("#8c4a2c", "#c47a4a"), ("#33241e", "#5a4034"), ("#d9b56a", "#f2dfa0"), ("#cfcbd2", "#e8e6ea")]
FACES = [
    dict(skin="#fbdcc8", iris="#6e9bd0", brows="soft"),
    dict(skin="#fde8da", iris="#5faf7a", brows="thin", face=dict(face_round=.9, eyes_big=.8, cheeks=.5)),
    dict(skin="#efbd98", iris="#9a6cc4", brows="straight", face=dict(face_long=.8, eyes_narrow=.7, eyes_up=.6, nose_long=.5)),
    dict(skin="#8a5636", iris="#b9813f", brows="arched", face=dict(lips_full=.9, eyes_down=.7, cheeks=.5, nose_big=.5, eyes_apart=.5)),
    dict(skin="#f5cfb4", iris="#7c93a8", brows="thin", elder=1.0, face=dict(face_round=.4)),
    dict(male=1.0, skin="#efbd98", iris="#c9704a", brows="straight"),
    dict(male=1.0, strong=.8, skin="#cf9467", iris="#4f8f8b", brows="thick", beard="short", face=dict(face_square=.8, jaw=.6, brow_low=.6)),
    dict(male=1.0, slim=.6, skin="#fde8da", iris="#d1a23c", brows="soft", face=dict(face_sharp=.8, eyes_big=.6, eyes_up=.5)),
    dict(male=1.0, heavy=.9, skin="#f5cfb4", iris="#6a5648", brows="thick", beard="moustache", face=dict(face_round=.7, nose_big=.9, eyes_narrow=.4)),
    dict(male=1.0, elder=1.0, skin="#a86f49", iris="#6f8cb5", brows="thick", beard="full", face=dict(nose_long=.5, eyes_down=.4)),
]
BODIES = [dict(skin="#fbdcc8", brows="soft"), dict(heavy=.9, skin="#efbd98", brows="thin", face=dict(face_round=.8)), dict(slim=.7, elder=1.0, skin="#f5cfb4", brows="thin"),
          dict(strong=1.0, skin="#8a5636", brows="arched"), dict(male=1.0, skin="#fbdcc8", brows="straight"), dict(male=1.0, heavy=.9, skin="#efbd98", brows="thick"),
          dict(male=1.0, strong=1.0, skin="#a86f49", brows="thick", beard="short"), dict(male=1.0, elder=1.0, slim=.4, skin="#f5cfb4", brows="soft")]


def ron(x):
    if isinstance(x, dict):
        return "(" + ", ".join(f"{k}: {ron(v)}" for k, v in x.items()) + ")"
    if isinstance(x, list):
        return "[" + ", ".join(map(ron, x)) + "]"
    return json.dumps(x)


def catalogue(path):
    with open(path) as f:
        g = json.load(f)
    return {n["name"]: n.get("extras", {}) for n in g["nodes"] if "mesh" in n}


def dress(look, kit, wanted, rng, i):
    """Fills the look with fitting pieces of the kit, the wanted ones first."""
    sex = "f" if look.get("male") else "m"
    fits = lambda n: sex not in kit[n].get("tags", []) or n in wanted
    of = lambda kind: [n for n in wanted if n.startswith(kind + ":")] or [n for n in kit if n.startswith(kind + ":") and fits(n)]
    look = dict(look)
    if of("hair"):
        look["hair"] = rng.choice(of("hair")).split(":")[1]
    whole = any(n.startswith("dress:") for n in wanted) or (of("dress") and not of("top") and not wanted)
    kinds = ["dress", "shoes"] if whole else ["top", "bottom", "shoes"]
    kinds += [k for k in ("over", "hat", "extra") if any(n.startswith(k + ":") for n in wanted)]
    worn = []
    for k in kinds:
        if of(k):
            a, b, c = rng.sample(CLOTH, 3)
            worn.append(dict(piece=rng.choice(of(k)), main=a, second=b, accent=c))
    return {**look, "worn": worn}


def main():
    a = argparse.ArgumentParser()
    a.add_argument("kit")
    a.add_argument("out")
    a.add_argument("--set", choices=("faces", "bodies", "dressed"), default="dressed")
    a.add_argument("--piece", default="")
    a.add_argument("--seed", type=int, default=1)
    o, rest = a.parse_known_args()
    kit = catalogue(o.kit)
    wanted = [n for n in o.piece.split(",") if n]
    for n in wanted:
        assert n in kit, f"{n} is not in the kit"
    rng = random.Random(o.seed)
    looks = [dict(x) for x in (FACES if o.set == "faces" else BODIES)]
    for i, x in enumerate(looks):
        x["hair_root"], x["hair_tip"] = HAIR[7] if x.get("elder") else HAIR[i % 7]
    if o.set == "dressed" or wanted:
        looks = [dress(x, kit, wanted, rng, i) for i, x in enumerate(looks)]
    os.makedirs(o.out, exist_ok=True)
    recipe = os.path.join(os.path.abspath(o.out), "preview.ron")
    with open(recipe, "w") as f:
        f.write("[\n" + "".join(f"    {ron(x)},\n" for x in looks) + "]\n")
    run = [os.path.join(ROOT, "target/debug/examples/lineup"), os.path.abspath(o.out), "--kit", os.path.abspath(o.kit), "--looks", recipe, "--row", "5" if o.set == "faces" else "4", *rest]
    subprocess.run(["nice", *run], cwd=ROOT, check=True)


main()
