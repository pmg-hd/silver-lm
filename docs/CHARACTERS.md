# Characters

This is the technical side. Style, tools and aesthetic review:
[art direction](../.claude/skills/character-art-direction/SKILL.md).

## Skeleton

Every humanoid (Silver, echoes, guardians, troopers, Soren) uses the skeleton of Quaternius'
*Universal Animation Library*: same bone names, same hierarchy and the **same rest orientation of
every bone**. Only bone lengths (local translations) differ, so any clip can be played on any
character by copying local rotations; the pelvis translation is scaled by leg length.

`root > pelvis > spine_01 > spine_02 > spine_03 > neck_01 > Head`,
`clavicle_* > upperarm_* > lowerarm_* > hand_* > {thumb,index,middle,ring,pinky}_0{1,2,3}_*`,
`thigh_* > calf_* > foot_* > ball_*` with `*` = `l` / `r`.

glTF models face **+Z** in the file as exported by the library (UE/Blender convention); the loader
rotates them to the engine convention (-Z forward).

## Secondary bones

Bones whose name starts with `spring_` are simulated, never animated. A chain is a sequence of
bones each parented to the previous one:

| Prefix | Parent | Use |
| --- | --- | --- |
| `spring_hair_tail_{l,r}_<strand>_<n>` | `Head` | Long twin tails |
| `spring_hair_front_<strand>_<n>` | `Head` | Fringe and side locks |
| `spring_ribbon_{l,r}_<n>` | `Head` | Hair ribbons |
| `spring_skirt_{l,r}_<strand>_<n>` | `pelvis` | Blue side cloths |
| `spring_coat_<strand>_<n>` | `pelvis` | Coats (Soren, troopers) |
| `spring_strap_{l,r}_<n>` | `pelvis` | Hanging hip straps |

## Materials

The glTF material name selects the shading model by prefix: `skin_`, `face_`, `hair_`, `cloth_`,
`metal_`, `crystal_`, `emissive_`, `stone_`. Factors, textures and vertex colours are read from the
file. Vertex colour alpha is the outline width multiplier.
Keep the material names `face_eye` (Silver's eye caps) and `face_iris` (separate irises)
for painted eyes. The face shader uses finer texture sampling and local contrast on
these materials in close shots and returns to ordinary filtering at a distance.

## Facial shapes

Morph targets on the head mesh: `blink`, `smile`, `focus`, `pain`, `mouth_open`.

## Silver — design reference

`docs/concept/`. Adult woman, confident and athletic, 1.72 m with heels, about 7 heads tall in
anime proportion. Silver-white hair with two braided buns, winged ornaments and very long twin
tails that fade to sky blue and then lavender; violet eyes. Light silver plate armour with gold filigree
and blue diamond crystals; blue side cloths with gold embroidery. The presentation is heroic: armour,
silhouette and hair carry the design.
