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

The first reachable, parryable blow introduces the parry button in adaptive mode. Press as
soon as it appears. Even a miss consumes the introduction. Later attacks keep the weapon
glint, sound and directional warnings. An echo can demonstrate the timing beside Silver.
Other combat lessons adapt to the situation.

* Badly hurt with a vial at hand, the glyph of the vial comes after 2 s.
* A blow with a red glint cannot be parried. The guardian's leaping slam is the first one; the clock
  of its hint only runs during such blows and is much shorter, above all after a failed parry.
* Between the Warden's attacks the grapple hint offers a shortcut while the shield is up.
  Sword hits keep the combo going and do not count as hesitation.
* The Dawn Warden's final-phase slam flashes red 0.44 s before impact. The other
  blows keep their 0.32 s warning.

Options → Gameplay → Hints: *Adaptive* (default), *Echoes only*, *Off*.

## Beats

| # | Place | Story | Introduces | How it is taught |
| --- | --- | --- | --- | --- |
| 0 | Title | Silver sleeps in the pod behind the logo | — | The title camera flies into the pod: no cut |
| 1 | Sanctum | A tremor cracks the pod. Silver wakes alone | Look, move | One light shaft, one open door, petals flying out |
| 2 | Corridor | The path opens onto a colonnade before the first yard | Walking, optional vault | A clear centre aisle and rubble on the left |
| 2b | Watch courts | Two groups of six soldiers, separated by a colonnade | Fists, kicks, counters and throws | Side rails protect the approach to the first gap |
| 3 | Causeway | First view of Aetheris; the Meridian flickers | Jump, slide, wall run, climb | Safe gap, leaning slab, glowing glyph wall, ledge |
| 4 | Chasm | — | Swing | A crystal ring that answers to her bracer |
| 5 | Shrine | Silver recovers her sword | Interact or light attack | Gilt arrows lead west along the gallery |
| 5a | Dawn court | A knight wakes as Silver approaches | Combo, parry, dodge, launcher | The knight telegraphs his unblockable slam in red |
| 5b | Western rampart | A shield bearer guards a second court 44 m beyond the first knight | Hold the opening light cut | A fully charged stroke breaks the shield |
| 6 | Armoury | Silver takes both pistols from a second altar | Interact or light attack | She lifts them and stows them at her thighs |
| 6b | Flight deck | A mixed patrol guards the return bridge | Pistols, soft lock, air combo | Three drones and five soldiers wait on the deck |
| 7 | Camp | Troopers are drilling the garden | Stealth in tall grass, takedowns, cover | Tall grass flanks the camp; frontal attack is equally valid |
| 7b | Lake (optional) | A sunken relic keeps a memory of the Order | Swim, dive, wetness | Something glows under the water |
| 7c | Forecourt | Syndicate reinforcements take up positions by the gate | Chain attacks across targets, counter, grab and throw | Soldiers approach from both tents, with loose cargo on the flanks |
| 8 | Gate | The counterweight still works | Pull | Same ring language as the swing |
| 9 | Temple | The Dawn Warden guards the regulator core | Shield tear, everything in combat | Wear down the shield or pull it off, aim at the core, survive the final strings |
| 10 | Temple | Soren Halberg thanks her for opening the way, takes the data and blows the supports | — | The exchange lasts about 22 seconds. Silver stays playable. Waiting by the exit cuts it short and preserves the ten-second warning. |
| 11 | Fracture | The bridge falls | — | Every traversal move at speed; no hints, except the glyph of an obstacle that caused three falls in a row |
| 12 | Balcony | Silver joins the echoes facing Aurelia. Title card | — | Once she steps onto the final balcony, the shot directs her last strides and the camera through the title. Restarting the checkpoint restores control. |

### Handoff to Act 1

The title stays on the balcony. As it fades, the camera moves in behind Silver, follows her
off the cliff and swings out to show the gorge. The normal jump, grapple and landing motors
run throughout. The aqueduct saves on touchdown. After the roll, the camera and controls
belong to the player and the first chapter card appears. The broken bridge stays down.

The current [Aqueduct Road](AURELIA.md#the-aqueduct-road) continues through the sluice to the quarry. To preview
the transition from the last escape checkpoint, use the normal headless bot.

```sh
cargo run -p silver -- --headless --checkpoint EscapeSwing --seconds 40 --every 30 --out target/arrival
```

### First wall run

The first low slab opens onto 13 m of level ground. Silver can finish a full slide, stand up
and follow the glowing chevrons towards the wall on her right. A 9 m gap still demands the wall. The escape
keeps its shorter approach and longer crossing.

### Swimming

Silver swims breaststroke. At cruising speed she finishes 36 cycles per minute,
rising to about 44 at a surface sprint and 43 during a fast dive. The simulation
advances one stroke phase for the hands, kick and water effects. The splash
coincides with the widest sweep of the hands, 60% through the cycle. Changing
speed or diving preserves the phase. Floating in place produces no stroke sounds.

### Combat styles

Silver starts with Iris. Taking the sword at the shrine adds Athena and shows a ten-second
guide comparing the two styles. The pistol altar introduces Artemis in a seven-second guide.
Both appear above the action while the player keeps moving. Keyboard prompts show the
unlocked number keys and gamepad prompts show the horizontal directions on the D-pad.

When at least two hostiles fight within 12 m of Silver, defeating each member of that
group restores 1.5% of her maximum health, including the last opponent. This costs no vial.
Staggers and temporary knockdowns give no health. A duel starts without this bonus.

### The relief

All thirteen soldiers are posted around the tents at level load. As Silver passes the drill,
three walk to the gate while ten watch the flanks. Each can relay an alarm to nearby allies. Silver can take the guards by surprise or aim high at the
gate ring and slip through. The patrol also arrives if she bypasses the camp.

Silver keeps the current weapon through the gate. Stow it to return to Iris and chain two
punches into a spinning kick. A perfect unarmed counter or a directed kick can send one
soldier into another. Crouch in tall grass or break sight behind cover to let suspicion fade
before the eye fills. A red exclamation mark confirms detection.

Aim a light attack at another soldier to leap across the yard, parry an incoming blow
from behind to turn and counter, or use the
grapple button at close range and steer the throw into another soldier or a crate. Adaptive
hints offer the relevant move when needed. The ring remains usable throughout the fight.

Crossing into the hall ends the pursuit. A defeat or manual restart during the fight sends
Silver to the camp checkpoint and restores the first patrol as she approaches. Riflemen
already defeated stay down. The practice arena keeps its own layout and wave sizes.

### Dawn Warden

The Warden has 2,800 health. Once awake, he takes damage from the front throughout the fight.
The bar drops immediately and briefly shows the health lost to a chain of hits.

* The shield takes normal sword and pistol damage. At 80% health it comes off and the Warden
  staggers. Two grapple pulls can bring him straight to that point. The first pulls him off balance.
* Cuts around the shield or after it falls deal 20% extra damage. Shots to the revealed core
  deal 2.2 times base damage. Perfect parries still set up a riposte and build stagger.
* At 40% health he gathers himself for faster strings and a red slam. Hits during this transition
  still count, including any damage that crossed the threshold.

## Controls

| Action | Keyboard / mouse | Gamepad |
| --- | --- | --- |
| Move / look | WASD / mouse | Left / right stick |
| Jump, climb | Space | A / ✕ |
| Sprint (hold or toggle in Controls) | Shift | B / ○ |
| Dodge | Ctrl | B / ○ |
| Crouch, slide, dive | C | L3 |
| Draw or sheathe the sword (Athena) | 1 | D-pad left |
| Draw or holster the pistols (Artemis) | 2 | D-pad right |
| Primary attack | Left mouse | X / □ |
| Heavy attack (launcher, plunge) | R | Y / △ |
| Parry or hold to guard with fists or sword | Right mouse | LB / L1 |
| Parry with pistols (also works with fists) | Q | LB / L1 |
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
