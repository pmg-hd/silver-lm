# Silver and her weapons

`build.sh` rebuilds two files from scratch with Blender running in the background:

| Output | Script | Contents |
| --- | --- | --- |
| `assets/models/silver.glb` | `build_silver.py` | One skinned mesh with facial morph targets, the shared skeleton and the `spring_*` chains of hair, ribbons and side cloths |
| `assets/models/weapons.glb` | `weapons.py` | Two rigid top level nodes, `sword` and `pistol` |

```sh
export UAL2_MANNEQUIN=".../Female Mannequin/Unreal-Godot/Mannequin_F.glb"
export MAKEHUMAN_DATA=".../makehuman/makehuman/data"
tools/character/build.sh            # both files, about a minute and a half
tools/character/build.sh --draft --out /tmp/preview silver
```

Blender 4.0 or newer is needed (its bundled Python with NumPy, plus Pillow and SciPy). Nothing is
modelled by hand: every shape, weight and texture is written in the scripts, so a change is a change
of code and the result is reproducible. The files are written directly as glTF because a round trip
through an exporter does not keep the rest rotation of the bones, which the clips depend on.

## Inputs

| Input | What it gives | Licence | Where |
| --- | --- | --- | --- |
| *Universal Animation Library 2 (Standard)* by Quaternius, `Mannequin_F.glb` | Names, hierarchy and rest orientation of the bones. Its mesh is not used | CC0 1.0 | <https://quaternius.com/packs/universalanimationlibrary2.html> |
| MakeHuman `data` folder: `3dobjs/base.obj`, `rigs/default_weights.mhw` and the targets listed in `kit/body.py` | Topology and skin weights of the body under the armour | CC0 1.0 (assets of MakeHuman; the program itself is AGPL and is neither used nor distributed) | <https://github.com/makehumancommunity/makehuman> |
| `docs/concept/*`, above all `silver_turnaround.webp` | Reference for the design; no pixel of it ends in the model | Original work of the author | this repository |

Neither input is stored in the repository. `ASSETS_LICENSE.md` lists them for the finished models.

## Layout

* `kit/` — tools without opinions about the character: geometry (`geo.py`), armour plates described
  by their borders on a wrap surface (`plate.py`), wings, gems and chains (`ornament.py`), painting
  (`paint.py`), skeleton (`rig.py`), fitted body (`body.py`, `context.py`), glTF (`model.py`, `glb.py`).
* `outfit/` — the character, one module per region. `swatches.py` holds the palette and `bake.py` the
  materials. Skin hidden by armour is left out of the export.
* `weapons.py` uses the hard surface kit of `tools/machines`, so all weapon files share one
  convention: origin at the grip, +Z towards the tip or muzzle, +Y up (knuckles for the sword, sights
  for the pistol). The loader turns the file half a turn, and forward becomes the engine's -Z.
* `preview.py` renders toon previews of a GLB, posed by any clip of the libraries:
  `blender -b -P preview.py -- silver.glb out/shot --views front,face_q --clip UAL1.glb:Sprint_Loop:0.2`

## Rules of the model

* Bones, secondary chains, material prefixes and morph targets follow `docs/CHARACTERS.md`.
* The alpha of the vertex colours is the width of the ink line: thin on the face and on combed hair,
  zero on eyes, lashes and brows.
* Soft pieces above the knee copy the weights of the skin below them; plates are rigid or follow
  two bones. Jewellery on straps is rigid and rides on one point of the skin.
* The two side cloths are open in front and behind. Each has four chains of five bones,
  `spring_skirt_{l,r}_<strand>_<n>`, from the front edge (1) to the rear edge (4).
* Budget: 60 000 to 110 000 triangles, textures up to 2048 pixels, less than 25 MB.
