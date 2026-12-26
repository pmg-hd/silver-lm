# Iron Syndicate characters

Blender 4.0 scripts that build the two human enemies of the prologue from nothing but code, the CC0
body data of MakeHuman and the skeleton of Quaternius' Universal Animation Library (CC0):

- `trooper.glb` — sealed helmet with a red visor, matte steel over a padded long coat, aether canister.
- `soren.glb` — Soren Halberg: anthracite coat with copper clasps, breastplate, left pauldron, loupe.

```sh
LIBRARY=UAL1_Standard.glb MAKEHUMAN=makehuman/makehuman/data tools/syndicate/build.sh [trooper] [soren] [--draft]
```

`--draft` bakes at half resolution with few samples and is enough to judge shapes. A full build takes
about two minutes per character on four cores.

| File | Content |
| --- | --- |
| `kits.py` | Imports the kits of `tools/character` and `tools/machines` as `body_kit` and `metal_kit` |
| `figure.py` | Skeleton, fitted body, support surfaces for plates, coat chains and their weights |
| `garments.py` | Clothes both share: coat, tails, trousers, gloves, boots |
| `fabric.py` | Painter of the cloth atlas: wool, padding, lining, leather |
| `model.py` | Atlases, smooth skinning, materials, GLB export |
| `trooper.py`, `soren.py` | The two characters |
| `face.py`, `hair.py` | Soren's head, in the drawing style of Silver's |
| `check.py` | Verifies skeleton, weights, normals and budgets of an exported file (plain Python) |

Shapes are modelled in a relaxed pose with the arms down and taken back to the T pose of the library
on export; the rest orientation of every library bone is copied untouched. The coat hangs from
`spring_coat_<strand>_<n>`: eight strands of four bones, numbered around the back from the right front
edge to the left one, so that the simulation links neighbours and leaves the front open. Garments and
hard surfaces are modelled as left halves and mirrored, sharing texels.

To look at a result:

```sh
blender -b -P tools/character/preview.py -- assets/models/soren.glb out/soren --views front,q,side,back
cargo run -p slm-render --example gallery -- out --character assets/models/soren.glb --clip Idle_Loop character bust face
cargo run -p slm-anim --example pose_sheet -- --out out --model assets/models/trooper.glb --only "t run,t aim"
```
