---
name: character-art-direction
description: Art direction and aesthetic quality control for every character of the game. Read it BEFORE designing, modelling, dressing, recolouring or reviewing anybody - named NPCs such as Iria, townspeople, enemies, Silver's outfits - and before touching tools/people, tools/character, tools/syndicate, a Look recipe or anything in assets/models that has a face. Says what the style is, which tools to use, in what order, and which visual checks a character must pass before the author sees it.
---

# Character art direction

A character is finished when it is **beautiful and recognisable in the light of the game**, next to Silver.
Passing `check.py`, compiling and staying in budget are the entry ticket, not the goal.

The eye of the author decides. When the author says a character is ugly, it is: look for the cause, do not
argue that the file follows the contract.

Where to look:

* `docs/concept/` is the bar. Open the pictures before every design and every review.
* `docs/PEOPLE.md` and `docs/CHARACTERS.md` are the technical contract: names, bones, materials, budgets.
* [references/iria.md](references/iria.md) is a real character that was rejected, why, and a brief to redo her.

## The style in one paragraph

A key illustration of a bright, high-end anime adventure that happens to be in 3D. Clean hand-painted
colour with two tones of shadow, thin ink lines, large jewel-like eyes, hair in big sculpted locks that
frame the face, slim elegant figures and costumes with a designer behind them: layered, asymmetric,
trimmed, with one idea that tells who this is. Fresh, luminous, aspirational. Never a medieval peasant,
a mannequin, a realistic face with big eyes or a doll with separate parts.

Describe the style by these traits in documents, commits, prompts and file names. Do not name other games,
studios or artists, and do not copy the design of an existing character.

## How much design each one gets

| Tier | Who | What it takes |
| --- | --- | --- |
| Hero | Silver | Model of her own. Nobody else has plate armour, floor-long tails or as much saturation and glitter |
| **Named** | Anybody with a name, a conversation or a quest: Iria, the lamplighter, the innkeeper | Body and skeleton of the kit, plus **pieces of their own**: hair, eyes, one signature garment and one signature prop. A concept approved by the author |
| Resident | The crowd | A recipe over the kit (`Look::grow` or by hand). Must hold up at 3 m and never spoil a frame |
| Enemy | Syndicate, machines | A family: same silhouette language, rank readable at a glance |

A named character made only from a recipe over shared pieces is **not acceptable**, however well the
colours are chosen. It was tried: better recipes improve the clothes and leave the same face and the same hair.
`..Look::default()` in a named character is a bug: it means that nobody designed the face.

## Design rules

### Silhouette first

* Filled in black, at 100 pixels, the figure is recognised and not confused with the others of its scene.
* One **big shape** owns the silhouette (a mane, a cape on one shoulder, a wide sleeve, a hat); one or two medium
  ones answer it. Everything the same size is noise; no big shape is a mannequin.
* **Asymmetry** in at least one large element: parting, one sleeve, one shoulder, a hanging sash, a bag.
* Taper: volumes narrow towards waist, wrists and ankles and flare at hems and cuffs. A tunic to the hips
  over loose trousers is a tube on two tubes, the most common way to ruin a figure here.
* The waist, or where the legs start, shows somewhere: a high belt, an open coat, a short jacket. The kit's body
  has the right proportions, the hips at 55 % of the height like Silver's; bulky clothes are what hides them.

### Proportions

About 6.5 to 7 heads. Small ribcage, slim neck, long legs, fine wrists and hands, neat feet. Boots do not
double the size of the foot. Different builds are welcome, drawn with the same elegance: broad, heavy or old
people get clear rounded or angular shapes, never the same body inflated. Adults read as adults.

### Face

* The eyes carry the character. The upper lid is a thick tapering dark shape with one or two flicks, the lower
  one barely a hint. The lid cuts the top of the iris; white all around the iris reads as fright.
* **The iris is a jewel, not a disc of one colour**: dark and shaded under the lid, saturated body, a bright pool below in
  a *neighbouring hue*, a soft rim, a tinted pupil, one large and one small highlight. Silver's goes from
  `#352052` through `#7043CC` and `#BA63EF` to `#FFBFFF`, with sky blue at the sides.
* Nose: a hint. Mouth: small, soft, with corners that can smile. Blush light and high.
* Cheeks full, chin small. From the three-quarter view the outline goes brow, cheek, chin in one clean curve.
* Brows follow the character's temper. Thin slanted brows on a neutral mouth look angry.
* Skin stays clean: no visible seams, folds between the brows or shadows of the nose.
* Every named character has a resting expression of their own, and it is not zero on all five shapes.

### Hair

Hair is half of the design. It fails first and it is what makes a face pretty.

* **Volume**: it stands well off the skull. Silver has 18 mm at the crown and 49 mm at the temples; the rejected braid had
  8 and 20 and looked like a helmet.
* **It frames the face**: locks beside the cheeks *overlap* the outline of the face and hide the temple and most of the
  ear. All the styles of the first kit with such locks leave a gap there, and all their faces look bare.
* Big, medium and small locks, in groups, each with a clear S or C curve and a pointed tip. Never a comb of equal strips,
  a saw-tooth fringe or strings that hang straight down.
* The fringe crosses the brows and comes close to the eyes in one or two places. No strip of bare forehead above a
  horizontal cut.
* A readable origin: a crown or parting from which the locks fan out. No flat top.
* Two colours that differ in **hue**, not only in brightness: the tips lean to a neighbouring hue.
* One ornament that belongs to the character: a clip, a ribbon, a pin.
* A few loose strands break the outline. It moves (springs), and it settles in a good shape.

### Costume

Start from the person, not from the wardrobe: what do they do, what do they carry, what are they proud of, what is broken?

1. **One idea** in a sentence ("keeps the river gate and signals with a lamp").
2. **One signature garment** nobody else wears and **one signature prop** seen from 10 m.
3. **Three layers** at least on the upper body (shirt, vest or bodice, something over it), with visible thickness.
4. **One motif**, taken from the idea, that appears three times at different sizes: hem, clasp, prop.
5. **Trims** where pieces end: piping, a contrasting lining, embroidery, a metal edge. An edge without a finish looks like a draft.
6. **Focus and rest**: detail gathers around the face and chest and one second spot (belt or hem). The rest stays calm.
7. **Materials that contrast**: matte cloth, leather, a little polished metal, perhaps glass.

It belongs to Aurelia: a breezy river city of white marble, brass, canals and markets. Work clothes are allowed and
welcome, but *designed* work clothes. Townspeople are modestly dressed, without pointed ears, horns, glowing marks or plate.

### Colour

* 60 / 30 / 10: a dominant colour, a second one, an accent. Three families of hue at most, plus one metal.
* The accent sits next to the face and repeats once or twice below. The eyes contrast with the hair.
* Three clear values. Face the point of greatest contrast. Do not cut the figure in half at the waist with
  a light and a dark block of the same size.
* Clean mid-to-light colours. Mud, pure grey, pure black and flat primaries are out: tint darks towards blue, wine or green.
* Named characters may be as saturated as Silver in their accent only. Residents stay calmer.
* Judge colours in a render, never from the hex code: the light of the game warms and lifts them.

### Surface

* Base textures hold colour, pattern and seams, never painted light or shadow; the shader makes the two tones.
* Folds are modelled, few and large. Fine noise breaks the edge of the cel shadow.
* Ink lines come from the alpha of the vertex colours: thin on face and hair, none on eyes and lips, a bit thicker on
  the outer silhouette. If lines misbehave, fix those weights; switching the outline of a face off hides the fault and
  loses the line of the jaw.
* Every hem, collar and cuff has thickness. No single sheets seen from the side, no parts that go through each other.

## Tools

| For | Use | Notes |
| --- | --- | --- |
| Concept | An image generator if the session has one, or a sheet from the author | Paid services only after the author agrees. Save approved sheets as `docs/concept/<name>*.jpeg` |
| Kit pieces: hair, clothes, props, heads | `tools/people` (Blender 4.0+ in the background, Python) | `strands.py` for hair, `garments.py` and `fabric.py` for clothes. Read its README first |
| Gathered sleeves, cuffs and flared panels | Optional GarmentCode measurements via `tools/people/iria_pattern.py` | See `docs/PEOPLE.md`. Check how much cloth gathers into the seam and how the folds read with a bent arm |
| Better heads and hair | `tools/character/outfit/head.py` and `hair.py` | How Silver's were made: the reference for painting eyes and building locks |
| Characters outside the kit | `tools/character/kit`, `tools/syndicate` | For the hero and enemies |
| Look at it with the real shading | `lineup` and `gallery` of `slm-render` | The only pictures that count. A Blender viewport or `preview.py` of `tools/character` is for shapes |
| Look at it in its scene | `silver --headless` | Also with the conversation on screen |
| Contract | `tools/people/check.py`, `tools/syndicate/check.py` | Necessary, says nothing about beauty |
| Flat hair | `scripts/hair_volume.py` | Compares any hairstyle with Silver's |
| Reading from afar | `scripts/squint.py` | Colour, grey and three values at 115 pixels |

Without a graphics card install a software driver (`mesa-vulkan-drivers` on Ubuntu); a sheet takes some 20 seconds.
The library of motions and the MakeHuman data are not in the repository. If they cannot be downloaded, ask the
author for them: do not replace the work on the model with a recolour and call it done.

Meshes from generative 3D services serve as a reference for volume at most. They lack the skeleton, the springs, the
shared shapes and the materials of the contract, and their licence would have to allow redistribution (`ASSETS_LICENSE.md`).

### Named pieces in the kit

Use the optional lower iris colour and smile bias for an individual expression. Tag exclusive pieces
`signature` to keep them out of random outfits. The exported kit also supports procedural additions
in bind space, such as `tools/people/iria.py`. Check them under animation just like a Blender export.

## Workflow

Do not skip a gate. Fixing a silhouette after painting the textures costs ten times more.

**1. Brief.** Read every line the character says and the place where they stand. Write ten lines: idea, temper, age, build,
big shape, hair, eyes, signature garment and prop, motif, palette with its 60/30/10, resting pose and expression.

**2. Concept.** Front, three-quarter, back and a portrait, in the manner of `docs/concept/silver_concept_art_sword.jpeg`.
Offer two or three clearly different directions. If there is no way to draw, say so and give the brief with palette swatches
and pictures of the closest pieces. **Stop: the author picks before anything is modelled.** Prompt for a generator:

> Full-body character sheet, front, three-quarter and back view plus portrait, plain light background. [Age, build, idea.] Bright
> high-end anime adventure game style, clean cel shading with two shadow tones, thin ink lines, large luminous eyes with layered
> gradient irises, voluminous hair in big sculpted locks framing the face, slim elegant proportions of about 7 heads, layered
> asymmetric costume with contrasting trims and one signature element: [garment, prop]. Palette: [60/30/10]. Setting: breezy river
> city of white marble and brass. Original design, modest practical clothes, relaxed pose, no text.

**3. Blockout.** Big shapes only, one flat colour each, `--draft`. Judge the silhouette from the front, three-quarter and back with
`squint.py`. Hair counts as a big shape and is blocked here.

**4. Model and paint.** Face and hair first, until the portrait is attractive **without clothes to help it**. Then the signature
garment, then the rest.

**5. Review.** The checks below, on fresh renders. Write down the three worst defects, fix them, render again. The first render
is never the final one: count on three rounds at least.

**6. Hand over.** Show the author the sheets next to Silver, with what still looks weak. Do not write that it
is done or that it looks great: show it and ask. Commit when the author says so.

## Quality control

### Pictures to produce

`look.ron` holds a list with the recipe; build once with `cargo build --release -p slm-render --example lineup`.

```sh
L=target/release/examples/lineup; Q=.claude/skills/character-art-direction/scripts
$L OUT/still  --looks look.ron --silver --back --cell 640          # full length, back and faces, next to Silver
$L OUT/level  --looks look.ron --silver --level --cell 640         # in the light and on the stone of the game
$L OUT/side   --looks look.ron --silver --faces --turn 90 --cell 640    # profile; also --turn 45 and -45
$L OUT/smile  --looks look.ron --silver --faces --face 0,0.7,0,0,0.3 --cell 640   # blink, smile, focus, pain, mouth open
$L OUT/motion --looks look.ron --motion --front --cell 300         # stand, walk, stop, turn, run; again without --front
$L OUT/crowd  --folk market --count 6 --silver --cell 420          # do they stand out from the residents?
python3 $Q/squint.py OUT/still/lineup_00.png                       # reading from afar
python3 $Q/hair_volume.py OUT/people.gltf STYLE                    # hair against Silver's
```

Add `--kit OUT/people.gltf` while the pieces are not in `assets/`. A character with a file of its own uses `lineup --portrait FILE.glb`
and `gallery -- OUT --character FILE.glb character character_back bust face`. Finish in the game, at the spot
where the player meets them and during the conversation:

```sh
cargo run --release -p silver -- --headless --checkpoint Aqueduct --seconds 80 --every 30 --out OUT/game
```

**Open every picture and look at it at full size.** A command that ended without errors has not checked anything.
Crop the face and compare it with Silver's, feature by feature.

### Fidelity to an approved concept

For named residents, use the shared [concept-fidelity skill](../../../.agents/skills/concept-fidelity/SKILL.md)
and [approved sheets](../../../docs/concept/README.md). Preserve all rows. Score the chosen row
independently in stills, in motion and in dialogue. A missing view, a changed asset or an open
discrepancy blocks sign-off. A drawing selection alone only authorizes modelling.

For a named character, put the approved portrait, full figure and three-quarter view beside matched
in-engine views at the same scale. Also inspect the actual conversation frame. Review each of these
separately and record a visible difference, its location and the result of the next render.

| Compare | Return to modelling or paint when |
| --- | --- |
| Expression | The lid angle, visible iris, brow or mouth corners change the intended attitude at rest or while speaking |
| Hair | Locks have uniform sections, harsh repeated highlights, blunt ends or move together like a rigid shell |
| Tailoring | The folds, layered edges, seams, rolled cuffs or recurring ornaments disappear at conversation distance |
| Palette | The hair shifts hue, the dominant textile becomes louder than the accent or the lighting collapses two distinct materials |
| Props | The signature objects read as cutouts. Check edge thickness, recessed details, highlights and the attachment to the body in profile and in motion |

Any failed comparison blocks artistic acceptance even if the character is recognisable and every
technical check passes. Score concept fidelity separately from family resemblance to Silver. Mark
missing views unverified. Revisit the specific comparison after the fix and keep the weaker result
when reviewers disagree.

### Reasons to reject at once

Any of these sends the character back, whatever the rest looks like:

- [ ] Default face, or a hairstyle that a passer-by also wears, on a named character
- [ ] Hair like a helmet: flat top, equal strips, saw-tooth fringe, bare temples, or `hair_volume.py` says `flat` without a reason in the design
- [ ] One-colour or lifeless eyes, white around the iris, eyes that look past the camera
- [ ] A figure without waist or taper; tube on tubes; shoulders wider than the hips *and* the hair because of the cloth
- [ ] No answer to "what is the signature element?" in two seconds
- [ ] Two big flat blocks of colour, or a brown, beige and grey villager
- [ ] Parts that cross each other, holes, floating pieces, stray or broken ink lines, sheets without thickness
- [ ] Hair or cloth that is stiff, tears or enters the body in `--motion`
- [ ] Next to Silver it looks like another game, or an unfinished one

### Score

Score every axis from 1 to 5 and cite the exact view and reason. For named characters
require 5 in silhouette, face, eyes, hair, costume, finish, concept and family. Require
at least 4 in colour and life. Take the lower score from two independent reviews on each
axis. For background residents require at least 4 on all applicable axes. A blocked angle,
missing evidence, interchangeable faces or an outstanding defect veto the result.
Use [the four-view review](../../../.agents/skills/turnaround-review/SKILL.md) alongside
[the engine capture](../../../.agents/skills/concept-fidelity/SKILL.md) for Aurelia.

| | 1 | 3 | 5 |
| --- | --- | --- | --- |
| Silhouette | Mannequin | Clear, generic | Known at 100 pixels |
| Face | Odd, empty | Correct, anybody's | You want to talk to them |
| Eyes | Flat disc | Clean, one hue | Depth, light and intent |
| Hair | Helmet | Tidy, some volume | Sculpted, frames the face, could be drawn |
| Costume | Thrown together | Coherent, seen before | One idea, told without words |
| Colour | Mud or noise | Pleasant | Palette you remember |
| Finish | Defects at 5 m | Clean at 3 m | Clean in the close-up of a conversation |
| Life | Stiff | Moves well | Pose and expression of their own |
| Concept (named) | Different intent | Recognisable with lost details | Keeps the expression, palette, materials and tailoring across views |
| Family | Another game | Fits with Silver | Looks drawn by the same hand |

Whoever made the model is the worst judge of it. If there are subagents, give the pictures, `docs/concept` and this section to one that
knows nothing else and ask for its score and the three worst defects. If independent review is unavailable, keep the result pending.
If two scores differ, the lower one counts.

### Questions for the end

1. Would somebody put this character on their wallpaper, or at least remember them the next day?
2. With the name and the dialogue removed, could one guess who they are and what they do?
3. If it stood in the concept sheet of Silver, would it look like the same project?

A "no" is a defect like any other: name the cause and go back to its gate.
