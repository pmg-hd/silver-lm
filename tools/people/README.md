# The kit of the people

Builds `assets/models/people/`, the kit every resident is put together from. `docs/PEOPLE.md` is the
contract: names, shapes, materials, springs, budgets. This page is for whoever adds pieces.

```text
export LIBRARY=.../UAL1_Standard.glb MAKEHUMAN=.../makehuman/data BLENDER=blender
tools/people/build.sh OUT/people.gltf --draft --only tops          # a minute; the other modules come from the cache
tools/people/build.sh assets/models/people/people.gltf     # final quality
python3 tools/people/check.py OUT/people.gltf                      # the contract
python3 tools/people/preview.py OUT/people.gltf DIR --piece top:tunic --back     # on eight bodies, in the game
python3 tools/people/preview.py OUT/people.gltf DIR --piece top:tunic --motion   # stand, walk, stop, turn, run
```

A draft has half size textures and quick occlusion; the geometry is the final one. The cache (`--cache
DIR`, by default in the temporary folder) keeps every module per source, so work in different modules
does not wait for each other. Drafts and final builds are cached apart. `--pieces DIR` takes modules
from another folder first: for experiments.

## Files

| File | |
| --- | --- |
| `figure.py` | Skeleton, the nine bodies, the spring chains, weights and shapes for any point |
| `skull.py` | The head as formulas: surface, shapes of the face |
| `piece.py` | `Part`, `Piece`, `join`; occlusion, normals, atlas, shapes of a finished module |
| `garments.py` | `shell`, `skirt`, `belt`, `collar`, `solid`; weights for capes and scarves |
| `strands.py` | `cap`, `lock`, `sheet`, `comb`, the drawing of hair |
| `fabric.py` | Painting: cloth, leather, metal, seams, stitches, hems, ribbons, embroidery |
| `atlas.py` | Atlases and the area of every module, noise |
| `surface.py` | Cutting, thinning and unrolling of meshes |
| `pieces/` | One module per file: `body`, `head`, `hair`, `tops` (tops, dresses, coats, capes), `bottoms` (bottoms, shoes), `extras` |

The body meshes come from the CC0 base mesh and targets of MakeHuman; everything else is made here.

## A module

A module has `build(fig)`, which returns a list of `Piece`. `hair` also has `images = strands.images`.
You model **once, on the average woman in the design pose** (standing, arms lowered 45 degrees; +Y up,
+Z front, +X her left, metres). The framework brings the piece to the T pose, gives it its shapes, packs
its charts into the area of the module and paints them.

```python
import numpy as np

import fabric
import garments
from piece import Piece


def linen(d):
    out = fabric.cloth(d, "linen")
    out = fabric.band(out, d["edge"], .024, .034, (.80, .84, .90))     # a woven stripe above the hem
    return fabric.hem(out, d["edge"], d["along"])


def build(fig):
    # Above the waist, sleeves to the elbow, open at the neck. Positive = cloth.
    keep = lambda z: np.minimum(np.where(z.arm > .5, .24 - z.reach, z.y - 1.00), z.neck - .014)
    top = garments.shell(fig, keep, off=lambda z: .010 + .010 * z.arm * np.clip(z.reach / .2, 0, 1),
                         relax=8, drape=.5, triangles=2800, paint=linen)
    skirt = garments.skirt(fig, top=1.04, hem=.36, flare=.08, folds=11, paint=linen)
    belt = garments.belt(fig, y=1.03, height=.036, off=.018, paint=lambda d: fabric.cloth(d, "leather"))
    return [Piece("dress:linen", [top, skirt, belt], hides=["belly", "hips", "thighs"], tags=["f", "long"])]
```

## Garments

* **`shell`** is the usual way: the body, smoothed (`relax`), lifted (`off`), cut where the field `keep`
  is positive, with thickness at the borders. The field gets `Zones`: `x y z side`, `arm` and `leg`
  (0..1), `reach` along the arm (elbow about .23, wrist .45) and `neck` (metres outside the neck). Combine
  with `np.minimum` (and), `np.maximum` (or). It is measured on the smoothed body, so hems come out even.
  A shell is never inside the skin on any of the nine bodies. `folds` adds modelled relief.
* **Layers** need their own distance. Trousers .006, a top .012, belt .018, vest or apron .020, coat .028,
  cape .034 at the shoulders. A top worn over the trousers covers their waist: let both overlap by 5 cm or more.
* **`skirt`** hangs on `spring_coat_*`. `hem` is .50 at the knee and .12 at the ankle; the last joint hangs at .30, and what is below follows it. With `opening` it is
  the lower part of a coat. Folds need `columns` of at least 8 per fold.
* **`hides`**: list every region the piece covers completely, or the skin shows in a run. A closed
  skirt below the knee hides `hips` and `thighs`, one to the ankles `knees` too, never `calves`, or
  its owner sits without shins; trousers to the ankle hide `hips thighs knees calves`; a
  top with sleeves to the wrist hides `belly upper_arms lower_arms` and, if it is closed at the
  neck, `chest`. Pieces only hide what stays covered on their own: a short top does not hide the hips.
* **`solid`** makes a sheet with two sides from a grid of points `make(body)`; it is evaluated on all bodies.
  `Body.girdle(y, azimuth, off)` is the hull of trunk and legs at a height, `Body.neck(azimuth, t, off)` the neck.
  Capes take `garments.cape_weights`, scarf ends `garments.scarf_weights(fig, p, side)`.
* **Small things** (buttons, buckles, pockets) are ordinary `Part`s. `part.ride(host)` bends with the
  cloth, `part.rigid_ride(host)` moves in one piece. Shapes made in `tools/syndicate/geo.py` (`bgeo` in `kits.py`: tubes,
  lathes, boxes) can be used after wrapping them in a `Part`.
* Hang **everything loose** on springs and look at `--motion`.

A part without weights and shapes takes both from the skin next to it (`follow="body"`), from the head
(`"head"`, `"hair"`), or brings its own (`w`, `morphs`).

* **What cannot be worn together** goes into `forbids`: puffed sleeves under a shawl, a coat over a belted
  tunic. It is cheaper than making every layer clear every other.
* **Two patches that share a border** must get the same points there on every body, or the dark inside
  shows through the gap. A sheet that hangs from the arms takes hold of them slowly (see `mantle_weights`).

## Hair

Points are in *face space*: chin 1.455, crown 1.709, +Z front; `strands.on_skull(points, off)` and
`strands.comb(keys, n)` take azimuth (0 face, 90 left ear, 180 nape) and elevation. Start with a `cap` so
that no skull shows, put `lock`s and `sheet`s over it and let their roots start *under* the surface of the cap.
What hangs below the ears is given in design space (`design=True`, convert single points with `fig.head`)
with `chains=("spring_hair_back_b",)` and so on; `fig.chains` lists all chains. Tag styles that lie close
to the skull `flat_hair`. The bright ring of the shader runs across the strands: uv v must run from root to tip,
which the helpers do. Level strands turn their uv, as the moustache does.

## Painting

A painter gets a dictionary of texels: `pos`, `nrm`, `uv` (pattern metres), `ao`, for garments `edge` and
`along` (metres from the closest border and along it), and every entry of `attrs`. It returns `base` and
optionally `rough`, `metal`, `height` (metres; becomes the normal map). Keep `base` **light and nearly
grey**: the look multiplies it with its colours. Use `cloth_second` and `cloth_accent` for parts that should
get another colour: a collar, cuffs, a sash. Strong relief makes the edge of the cel shadow ragged: model
folds instead of painting them. All pieces of a module share its area, so `density` below 1 on hidden
parts leaves more texels to the others. The build prints the density it reached.

## The head

`pieces/head.py` meshes the face around the drawn eyes and mouth. Shapes come from `skull.shape`, expressions from
`warp`. Lines of age lie under the skin and come out with the elder shapes. Wide open eyes need a longer
way to close, which is what `blink+eyes_big` is for.

## Before you hand over

Run `check.py`; look at `preview.py --piece` from the front, with `--back`, `--motion`, `--motion --front` and
`--clip Crouch_Idle_Loop`, and next to the heroine with `--silver`. Heavy men, slim elders and strong men are
where garments fail first.


## Named residents of Aurelia

The approved drawings and their alternatives live in [docs/concept](../../docs/concept/README.md).
Use the [concept-fidelity review](../../.agents/skills/concept-fidelity/SKILL.md) for every change.
The named tailors extend the baked body in bind space. Python and NumPy are sufficient
to rebuild them from an existing complete kit. Run from the repository root.

~~~powershell
python tools/people/signatures.py --only ines --out target/ines-preview
cargo run -p slm-render --example lineup -- target/ines-preview/pose --kit target/ines-preview/people.gltf --looks assets/models/people/ines.ron --talk --back --silver --cell 640
python tools/people/signatures.py
python tools/people/check.py
cargo test -p slm-anim --lib named_residents
~~~

The first two commands isolate a single tailor. The third rebuilds all named buffers
in the shared manifest. Reserve --draft for private previews. Use separate output
folders to compare revisions. Add new names to signatures.DESIGNS, the resident recipes
and poses, the wardrobe test and the review cast. Keep each signed piece tagged
signature so passers-by cannot draw it at random.

### Hair and eye paint

Build tapered signature curls with `locks.lock`. The frames follow the path around
a turn. On `hair_main`, red in `COLOR_0` is the root-to-tip gradient and green is
the remaining pigment. Use one for natural colour. A lower value mixes in silver,
so a white lock still gets the same outlines and shading as the rest of the hair.
Keep each curl's U across the lock and V along it. Check the profile for visible
roots, and the underside for hard cuts where two curls meet.

The eye disc uses `face_iris` and a circular UV chart. The heroine's `face_eye`
already has its own painting. The cheek and mouth details on `face_head` use the
frontal projection defined by `face_uv` in `pieces/head.py`. Update `face_accents`
in the renderer if that chart changes. In a resident recipe, `lash_length` controls
the two tapered upper lashes from 0 to 1 independently of `ink_gain`. Verify them
on both sides of a blink. To rebuild the face and iris textures use the full head
build above. The signature builder alone only replaces the named pieces.
