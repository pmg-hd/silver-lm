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

The turnaround `docs/concept/silver_turnaround.webp` rules her shape and colours: face, hair and full
figure from eight angles. The older sheets of `docs/concept/` show her weapons and mood. Adult woman,
confident and athletic, 1.72 m with heels, about 7 heads tall in anime proportion.

* Lavender-white hair, parted in a zigzag behind, with two smooth wrapped buns, a pair of pale leaves and a
  teal stone at each one, large blue bows and very long wavy twin tails. Violet eyes, a slight smile.
* Smooth silver plates with plain edges and teal diamonds. Gold is left for the cords of the breastplate and
  the border and embroidery of the cloth. The back is bare under two crossed cords.
* Black straps on the arms, garters and thigh bands over dark stockings, small wings at knees and ankles.
* Vivid blue side cloths, open in front, with a slit behind and long pointed front corners.

Compare a new build with the sheet at the same angles:

```sh
V=0:0,45:0,90:0,135:0,180:0,225:0,270:0,315:0
cargo run --release -p slm-render --example lineup -- OUT --portrait assets/models/silver.glb --views $V --full
```
