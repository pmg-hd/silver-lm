# Machines: temple guardians, scout drone and enemy weapons

Blender 4.0 scripts that build the mechanical enemies of the prologue from nothing but code. The only
input is the skeleton of Quaternius' Universal Animation Library (CC0): `UAL1_Standard.glb`.

- `guardian.glb` — Guardian of the Dawn Temples, 2.3 m: weathered stone and gold over a dark chassis.
- `warden.glb` — Dawn Warden, 3.4 m: heavier guardian with a broken halo and two articulated tabards.
- `drone.glb` — Iron Syndicate scout: one eye, a gun and two ducted rotors.
- `enemy_weapons.glb` — `rifle`, `rifle_lance`, `guardian_blade`, `warden_mace`, `warden_shield`.

```sh
LIBRARY=UAL1_Standard.glb tools/machines/build.sh [guardian] [warden] [drone] [weapons] [--draft]
```

`--draft` bakes with few samples and is enough to judge shapes. A full build takes about two minutes per
figure on four cores; unchanged ambient occlusion bakes come from `CACHE`.

## Conventions

Files are glTF space: metres, +Y up, front at +Z, left at +X. The loader turns them half a turn around
Y, so what points to +Z here points to -Z in the engine.

| File | Contract |
| --- | --- |
| Figures | Bone names, hierarchy and rest orientations of `UAL1_Standard.glb`; only offsets differ. Not the female mannequin of the second library: its clavicles rest 9 degrees higher |
| Warden | `spring_coat_front_{1,2}` and `spring_coat_back_{1,2}` carry the tabards |
| Drone | Nodes `body`, `rotor_l`, `rotor_r`; the origin of a rotor is its hub and it spins around its own +Y |
| Weapons | One node each, origin at the grip, blade or barrel along +Z, upper side (sights, knuckles) at +Y |
| Shield | Origin on the forearm, face towards +Z, top at +Y |
| Vertex alpha | Outline width on metal, thinner the smaller the part. Always 1 on stone, whose shading model reads it as baked light |
| Budgets | Triangles: guardian 35k, warden 55k, drone 15k, every weapon 8k. Files below 12 MB |

## Code

| File | Content |
| --- | --- |
| `kit/geo.py` | Bevelled plates, turned pieces, sweeps, blades, fractures: `Part`s with a region per face |
| `kit/model.py` | Normals, atlas packing, baked occlusion, skinning and export |
| `kit/paint.py` | Painter of the atlases: stone, reliefs, runes, metals, wear, moss |
| `kit/rig.py` | Library skeleton with new proportions, design pose, simulated chains |
| `kit/knight.py` | Parts shared by both guardians |
| `kit/glb.py`, `kit/clips.py`, `kit/cli.py` | GLB writer, clip sampler for previews, command line |
| `guardian.py`, `warden.py`, `drone.py`, `weapons.py` | The models |
| `check.py` | Verifies an exported file against the table above (plain Python with NumPy) |
| `render.py` | Contact sheets with Cycles, posed with library clips and holding weapons |

`tools/syndicate` uses `kit/geo.py`, `kit/model.py` and `kit/paint.py` too.

Figures are modelled in a standing pose with the arms down and taken back to the T pose of the library
on export. Every part is rigid and follows one bone, as in a real suit of armour (only rib lames and
tassets are shared by two); joints are closed by balls, hinges and dark cores behind the plates. Left halves are mirrored and share texels. The
region of a face (`stone:rune`, `gold`, `crystal`...) picks its atlas, its relief and the material:
`stone_`, `metal_`, `crystal_` or `emissive_`, the prefixes of `docs/CHARACTERS.md`.

To look at a result:

```sh
blender -b -P tools/machines/render.py -- assets/models/guardian.glb guardian.png --views front,q,side,back
blender -b -P tools/machines/render.py -- assets/models/guardian.glb attack.png --views q \
    --clip Sword_Attack:0.3,Walk_Loop:0.2 --library UAL1_Standard.glb \
    --weapons assets/models/enemy_weapons.glb --hold guardian_blade
cargo run -p slm-anim --example pose_sheet -- --out out --model assets/models/warden.glb --only "w idle,w attack 0"
```
