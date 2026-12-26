# Prologue — *The Temple of Dawn*

First playable delivery: one continuous level, 8 to 12 minutes, no loading screens and no cuts.

## Teaching without stopping the game

The tutorial must respect the player. Hard rules:

1. **Never pause, never slow down, never take control away to explain a button.**
2. **No text boxes, no "press X to jump" banners, no mandatory practice.** Anything can be done
   earlier, differently or skipped.
3. **The space teaches first.** Every obstacle can be read before it is reached, first in a safe
   version, then combined, then under pressure during the escape.
4. **Echoes teach second.** The temple keeps *echoes*: aether memories of the Silver Valkyries.
   If the player hesitates in front of an obstacle, an echo runs past them and performs the move.
   When the player repeats it, the echo dissolves in a burst of motes. They are part of the story:
   Silver recognises her sisters.
5. **Glyphs teach last.** Only if the player still struggles a small floating button glyph appears
   in the world next to the obstacle. One or two words are added only after even longer.
6. **Whoever already knows is never told.** Performing a move at any moment, even far from its
   lesson, marks it as learnt and cancels its hints for good. What counts is the move working: a
   swing that ends in the chasm, or a dodge that was only the start of a sprint, teaches nothing.
7. **Failure is cheap.** Falling returns Silver to the last solid ground in under a second. A lost
   fight gives back the vials drunk in it, and the last checkpoint is saved for *Continue*.

### Adaptive hint ladder

Each lesson keeps a *hesitation* clock that only runs while the player stands in its zone without
making progress (idle, bouncing against the obstacle, falling and retrying add extra time).

| Hesitation | Help |
| --- | --- |
| 0 s | Level design only: light, petals carried by the wind, glyph bands, broken edges |
| 2.5 s (traversal) | An echo performs the move once, again every 6 s |
| 9 s | Button glyph beside the obstacle or beside Silver |
| 18 s | Glyph plus a one or two word verb, and Silver mutters a short contextual line |

Combat lessons follow the same ladder: the guardian's blade glints exactly one parry-lead before
each swing; an echo stands beside Silver and parries in sync with it until she does it herself;
only then a closing ring glyph appears on the attack. Three situations do not follow the ladder:

* Badly hurt with a vial at hand, the glyph of the vial comes after 2 s.
* A blow with a red glint cannot be parried. The guardian's leaping slam is the first one; the clock
  of its hint only runs during such blows and is much shorter, above all after a failed parry.
* While the Warden carries his shield, tearing it off comes before parrying, and every cut that
  bounces off it counts as hesitation.

Options → Gameplay → Hints: *Adaptive* (default), *Echoes only*, *Off*.

## Beats

| # | Place | Story | Introduces | How it is taught |
| --- | --- | --- | --- | --- |
| 0 | Title | Silver sleeps in the pod behind the logo | — | The title camera flies into the pod: no cut |
| 1 | Sanctum | A tremor cracks the pod. Silver wakes alone | Look, move | One light shaft, one open door, petals flying out |
| 2 | Corridor | Collapsed blocks | Vault | Knee-high rubble, running into it is enough |
| 3 | Causeway | First view of Aetheris; the Meridian flickers | Jump, slide, wall run, climb | Safe gap, leaning slab, glowing glyph wall, ledge |
| 4 | Chasm | — | Swing | A crystal ring that answers to her bracer |
| 5 | Shrine | Silver takes back her sword and pistols; a guardian no longer recognises her | Combo, parry, dodge, launcher | One slow, honest opponent. His slam glints red: dodge it |
| 6 | Garden | Two Syndicate drones find her | Pistols, soft lock, air combo | Enemies out of sword reach |
| 7 | Camp | Troopers are drilling the garden | Stealth in tall grass, takedowns, cover | Tall grass flanks the camp; frontal attack is equally valid |
| 7b | Lake (optional) | A sunken relic keeps a memory of the Order | Swim, dive, wetness | Something glows under the water |
| 8 | Gate | The counterweight still works | Pull | Same ring language as the swing |
| 9 | Temple | The Dawn Warden guards the regulator core | Shield tear, everything in combat | Three phases, each asks for one thing learnt |
| 10 | Temple | Soren Halberg thanks her for opening the way, takes the data and blows the supports | — | Dialogue plays while the player keeps control |
| 11 | Fracture | The bridge falls | — | Every traversal move at speed; no hints, except the glyph of an obstacle that caused three falls in a row |
| 12 | Balcony | Aurelia on the horizon. Title card | — | — |

## Controls

| Action | Keyboard / mouse | Gamepad |
| --- | --- | --- |
| Move / look | WASD / mouse | Left / right stick |
| Jump, climb | Space | A / ✕ |
| Dodge (tap), sprint (hold) | Shift | B / ○ |
| Crouch, slide, dive | C | L3 |
| Light attack | Left mouse | X / □ |
| Heavy attack (launcher, plunge) | R | Y / △ |
| Parry | Q | LB / L1 |
| Aim pistols / fire | Right mouse / left mouse while aiming | LT / RT |
| Energy grapple | F | RB / R1 |
| Interact | E | D-pad down |
| Healing vial | V | D-pad up |
| Lock on | Middle mouse | R3 |

Wall running, vaulting, ledge grabbing and landing rolls are contextual: they need no button.

## Story lines

Lines are short, spoken while playing, and never block. Keys live in
`assets/locales/<lang>/story.json`. Spanish is neutral (no voseo, no regionalisms).
There are no recorded voices, so subtitles carry the story; they are larger on small screens, and
Options → Gameplay offers two bigger sizes and a dark background.
Tone: Silver is calm, dry and warm; she has slept for decades and hides how lost she feels.
Soren is courteous, precise and tired; he never shouts.
