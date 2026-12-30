# People

Everybody in a town who is not a named hero is put together from one kit, `assets/models/people/`,
following a `Look`: a small recipe that can be written by hand or grown from a seed. No resident has
a model of their own.

```text
tools/people (Blender) ──▶ people.gltf ─▶ slm_anim::people::Wardrobe ──dress(&Look)──▶ CharacterAsset
                                                    ▲
                       slm_core::people::Look ──────┘   by hand, or Look::grow(seed, &Folk)
```

`dress` runs once per resident while loading: it adds up the shapes, moves the joints, picks the
pieces, tints them and merges what shares a material. What comes out is an ordinary character; the
animator and the renderer cannot tell the difference.

## Look and style

What a character has to look like, and the visual checks before showing one, are in the
[art direction](../.claude/skills/character-art-direction/SKILL.md). Whoever has a name and a conversation keeps the body and
the skeleton of the kit and gets hair, eyes, a garment and a prop of their own.

Ordinary humans drawn like Silver: clean cel shading, large expressive eyes, thin outlines, about
seven heads tall. No pointed ears, horns or glowing marks. Skin covers the natural range from very
fair to very dark. Hair and eyes use the whole anime palette: natural colours are the most common,
blue, pink, green, violet or silver ones are normal too. They must sit next to Silver without looking
like another game, and she must still stand out: no plate armour, no floor-long twin tails, more
muted clothes. True to anime is the first requirement of the author; the second is that they belong to the
place: judge them in the light of the game, on its stone and grass, not on a grey background.
Everybody is modestly dressed for a mild, breezy city of white marble, canals and
markets. Clothes are sky blue, sea green, ochre, terracotta, cream, plum, navy.

## File

glTF space as in `CHARACTERS.md`: metres, +Y up, front +Z, left +X, T pose, bones, hierarchy and rest
orientations of the Universal Animation Library. The base is an average adult woman of 1.68 m.

`people.gltf` holds names and structure, and next to it every piece has a file of its own with its
vertices (`hair/bob.bin`), and so has every texture. GitHub dislikes large files, and Git keeps every
version of a file for ever: this way a new hairstyle adds one small file. Blender opens the whole.

Every piece is a skinned mesh node on that one skeleton. Pieces are complete (no mirroring left to
the reader), closed enough not to show their inside, and named by kind:

| Node | Content |
| --- | --- |
| `skin:<region>` | Body, cut along rings: `neck chest belly hips upper_arms lower_arms hands thighs knees calves feet` |
| `head` | Face, ears, inside of the mouth, lashes, eyes |
| `brows:<name>`, `beard:<name>` | Optional face pieces |
| `hair:<name>` | A complete hairstyle, including a scalp that covers the skull |
| `top:<name>` | Upper body |
| `bottom:<name>` | Trousers or skirt |
| `dress:<name>` | Replaces top and bottom |
| `shoes:<name>` | |
| `over:<name>` | Worn over a top or dress: coat, vest, cape, shawl, apron |
| `hat:<name>`, `extra:<name>` | Headwear; bags, belts, glasses, jewellery |

`extras` (glTF custom JSON) of a piece:

* `hides`: skin regions fully covered by it. They are left out, so nothing pokes through.
* `tags`: `f`, `m` (suits only that sex; none = both), `elder`, `work`, `fine`, `plain`, `sleeveless`,
  `signature` (reserved for an authored look and excluded from crowd generation),
  `long` (skirts and coats that reach below the knee), `rare` (chosen three times less often). A hat tagged `needs_flat_hair` only goes with
  hairstyles tagged `flat_hair`; any other `needs_<tag>` works the same way.
* `forbids`: kinds or full names that cannot be combined with it.

### Shapes

Morph targets shared by every piece, whatever its kind. A piece may leave out those that do not move
it. Deltas are relative to the base and add up:

`male`, `heavy_f`, `heavy_m`, `slim_f`, `slim_m`, `strong_f`, `strong_m`, `elder_f`, `elder_m`

The `_f`/`_m` pair is weighted by how male the body is, so the look only says `heavy: 0.6`. Garments
take their deltas from the skin under them. Joints move too: `extras.shapes` of the **scene** maps
shape → bone → offset of its bind position in model space (metres, T pose); bones left out do not move.
Rest orientations never change.

Shapes of the face, on `head`, `brows`, `beard`, `hair` and `hat` where they move something:

`face_round`, `face_long`, `face_square`, `face_sharp`, `cheeks`, `jaw`, `eyes_big`, `eyes_narrow`,
`eyes_up`, `eyes_down`, `eyes_apart`, `nose_big`, `nose_long`, `lips_full`, `mouth_wide`, `brow_low`

A small negative amount, down to -0.5, gives the opposite: eyes closer together, a small mouth, thin lips,
a short nose, high brows.

Expressions are the usual five: `blink`, `smile`, `focus`, `pain`, `mouth_open`. An expression that
falls short on a shaped face may bring a correction, `blink+eyes_big`, which counts as much as the
shape does. Expressions only move vertices that hang from `Head` alone; the neck stays still.

### Materials and tints

Shading comes from the prefix as always. The rest of the name says which colour of the look multiplies
it. Textures are therefore light and nearly colourless; they carry folds, seams, weave, embroidery.

| Material | Tint |
| --- | --- |
| `skin_body`, `face_head` | Skin. Blush, lips and lines are painted as multipliers that work on any skin |
| `face_eye_white`, `face_eye_shine` | None |
| `face_iris` | Eyes; the texture is grey with the drawing of the iris |
| `face_lash`, `face_mouth` | None, or a dark shade of the hair for lashes |
| `hair_main` | Hair. `COLOR_0.r` runs from 0 at the root to 1 at the tip; the runtime mixes two colours |
| `cloth_main`, `cloth_second`, `cloth_accent` | Colours of that garment |
| `cloth_leather` | Leather of the look |
| `metal_trim` | Gold, brass, silver or copper |

All cloth and leather share one atlas, all metal another, hair another. `COLOR_0.a` is the outline
width as usual, `COLOR_0.rgb` is white except on hair.

### Springs

Loose parts use the prefixes of `CHARACTERS.md`. Bones must exist in the one skeleton, so pieces share
a fixed set: `spring_hair_tail_{l,r}_a_{1..4}`, `spring_hair_back_{a,b,c}_{1..4}` (behind the head),
`spring_hair_front_{l,r}_{1..2}`, `spring_coat_{0..7}_{1..4}` (skirts and coats). The runtime removes
the chains no piece uses. A closed skirt whose triangles join strands 7 and 0 is tied into a ring; an
open coat is not. The families `spring_cape_{0..4}_{1..4}` (behind the shoulders, right to left) and
`spring_scarf_{0,1}_{1..3}` (right and left of the chest) are also simulated, for whatever hangs from
the shoulders (`spine_03`).

Hair and cloth must really move: every hairstyle that reaches the neck, and every skirt, open coat,
cape, shawl and scarf hangs from springs, with weights that let it swing without tearing or entering
the body. Verify it while walking, stopping and turning, not only at rest.

Whoever keeps still, on a bench or a wall, takes `slm_anim::people::settled_palette`: the pose of a clip
with hair and cloth lying where they come to rest. The clips to sit are not in `clips.glb` yet.

## Budgets

Detail comes first; performance is measured and tuned later, with levels of detail made from the full
pieces. A dressed resident may have up to 80k triangles (about 60k is usual) and 10 draws; a hairstyle up to 14k, a garment
up to 10k, the head up to 12k, all skin together up to 10k. Use them where they show: rounder
silhouettes, modelled folds, hems, seams, buttons, buckles, single locks of hair. Texture atlases are
4096 for cloth and 2048 for the rest. The kit stays under 90 MB and none of its files
over 8 MB.

## Trying it

```text
cargo run -p slm-render --example lineup -- OUT --kit people.gltf --folk market --count 12 --silver --back
cargo run -p slm-render --example lineup -- OUT --looks OUT/looks.ron --motion
cargo run -p slm-render --example lineup -- OUT --clips LIBRARY.glb --clip Sitting_Idle_Loop
cargo run -p slm-render --example lineup -- OUT --faces --turn 90
```

The first draws full length and face sheets with the shading of the game and writes the recipes to
`OUT/looks.ron`; the second plays standing, walking, stopping, turning and running with hair and
cloth. `--clip NAME` holds a library clip, `--face 1,0,0,0,0` an expression.

## Review of the first complete kit: where it stands

1. Melon heads: done. Heads are widest at the temples and taper to the chin; round and square faces are
   milder and rare; hair and hats hug the skull.
2. Inflated bodies: done. Sloped, narrower shoulders, slimmer necks, arms and wrists.
3. Faces look alike: `Look::grow` starts from eight coherent types of face and shifts them per person.
4. The hair highlight: done. It breaks into arcs per lock and takes the colour of the hair; only fair hair
   shines white (`forward.wgsl`).
5. Knees through skirts: open for the pleated and the long skirt in the widest stride of a run, where a
   knee or a boot still shows. The strands keep out of the leg, the flat cloth between them does not.
   A boot heel can also show through a long skirt from behind. Seated, skirts fall over the knees, but an
   apron still stands out stiffly from the lap.

## Named residents in Aurelia

The approved [design index](concept/README.md) preserves all alternatives. Each
resident has a recipe in assets/models/people, a Python tailor for original geometry
and a corresponding pose in slm-anim. The optional lip_tint colours vertices along
the mouth in face space before the expression animates them. Leave it out for the
base skin. Geometry checks and [visual acceptance](../.agents/skills/concept-fidelity/SKILL.md)
are separate steps. A positive brow_lift in [-1, 1] lifts the right brow at rest,
a negative value lifts the left, and zero retains the base expression. See the [build commands](../tools/people/README.md#named-residents-of-aurelia).

## Iria at the sluice

The approved sheet is in [docs/concept/iria.jpeg](concept/iria.jpeg). The game and
`lineup --looks assets/models/people/iria.ron` use the same recipe. Her spring-driven
locks, valve pin, cropped jacket, glove, split train, lamp and key are exclusive to her.
The optional `iris_lower` tint follows the vertical UV of the iris texture.
`smile_bias` in [-1, 1] shifts the lift of the lip corners during the smile.
The first worn piece supplies the accent for hair ribbons.

After changing the signature pieces run `python tools/people/iria.py` followed by
`python tools/people/check.py`. The first command replaces the appended geometry
in the exported kit, leaving the original residents' buffers and textures intact.
The full Blender build runs this step automatically. For silhouette experiments,
use `--draft` on a separate copy of the kit with a stock blouse in the look.

### Optional pattern pass

The [GarmentCode](https://github.com/maria-korosteleva/GarmentCode/tree/3b3c23c)
panel construction tools supply six measurements in `tools/people/iria_pattern.json`.
A pair of 20.16 cm sleeve edges gathers into a 27.24 cm cuff. Ten panels set the
flare of the skirt before the asymmetric cut. The game mesh uses those dimensions
with its own folds, seam lines, skin weights and spring chains. It uses the game's
cloth solver. No simulator, third-party body model or garment dataset ships with it.

To recut the panels, put the GarmentCode checkout on `PYTHONPATH` in an isolated
environment with NumPy 1.26, SciPy, PyYAML, svgwrite, svgpathtools, CairoSVG,
Matplotlib and psutil. Run `python tools/people/iria_pattern.py` and inspect the
changed dimensions before rebuilding Iria. Normal kit regeneration reads the saved
measurements directly. After a recut, review the bent elbow, cuff opening, belt
attachments and back hem in the conversation and both directions of `lineup --motion`.

### Portraits and movement

The optional look parameters have neutral defaults. `ink_gain` adds up to twice
the original stroke width while preserving zero-width edges. `rest_smile` takes a
fraction of the smile target (0–0.65) into the bind shape and reduces the remaining
delta to preserve the full expression. `smile_bias` and `brow_lift` are signed.
`gaze:Some((x,y))` moves the pupils and highlights along the eye surface. Positive
values point towards the character's right and up. Both values must stay within ±1.

Mara's freckles and Alba's smile creases use the same triangle and barycentric weights
for every morph of the skin under them. Rebuild with tools/people/signatures.py.
The skin atlas comes from tools/people/pieces/head.py and applies to the whole
resident kit. The heroine has her own head and textures. Test the exposed iris,
mouth seam, nose and neutral expression in dialogue as well as the calibration sheet.
