<p align="center"><img src="docs/concept/silver_title.png" alt="Silver and the Last Meridian" width="560"></p>

**Silver and the Last Meridian** is a third-person anime action adventure: parkour, sword and dual
pistols among clifftop ruins, written in Rust with SDL3, wgpu and rapier3d.

This repository currently holds the first milestone: **the prologue, _The Temple of Dawn_**, a playable
introduction that teaches every basic move without pausing the game or stopping to explain a button.
The closing shot continues into [the Aqueduct Road](docs/AURELIA.md#the-aqueduct-road).
Silver saves on landing. Follow the aqueduct to the bounty board, talk to Iria and
walk through the sluice to the quarry. Follow the mill road through the orchards
to Aurelia. Talk to Mara on the south bridge, visit Alba across the canal or
look for Teo on the quay. In the inn, ask Alba about the string at the window.
Three flights of steps beyond the sundial lead to the weavers’ workshop and
hanging gardens. All four jobs are optional. Use E or D-pad down
to interact, W/S, arrows or the left stick to choose, Enter or A to confirm and
Esc or B to leave.

The carved sign by the east bank of Aurelia’s canal leads to the
[Rain Sanctuary](docs/AURELIA.md#rain-sanctuary). Use E or D-pad down to
cross. Take your pistols and look for places to grapple above the ravine.
For a quiet approach, put your weapon away, close in behind an unsuspecting
guard and press E. Other guards can spot and revive a fallen companion.

*Created by Pablo Medina. Code under the [MIT licence](LICENSE).*

## How the prologue teaches

* The level shows each move in a safe spot first, then combines them, then asks for them under pressure.
* If you hesitate, an **echo** — an aether memory of another Valkyrie — runs past and performs the move.
* A small button glyph appears only if you are still stuck, and never for something you already did.
* No pauses, no text boxes, no mandatory practice. *Options → Gameplay → Hints* offers
  *Adaptive*, *Echoes only* and *Off*.

The full design is in [docs/PROLOGUE.md](docs/PROLOGUE.md).

## Controls

| Action | Keyboard / mouse | Gamepad |
| --- | --- | --- |
| Move / look | WASD / mouse | Left / right stick |
| Jump, climb | Space | A / ✕ |
| Sprint (hold or toggle in Controls) | Shift | B / ○ |
| Dodge | Ctrl | B / ○ |
| Crouch, slide, dive / combat roll or sword slide | C | L3 |
| Draw or sheathe the sword (Athena) | 1 | D-pad left |
| Draw or holster the pistols (Artemis) | 2 | D-pad right |
| Primary attack | Left mouse | X / □ |
| Heavy attack (launcher, plunge) / reload pistols | R | Y / △ |
| Parry or hold to guard with fists or sword | Right mouse | LB / L1 |
| Parry with pistols (also works with fists) | Q | LB / L1 |
| Aim pistols / fire pistols | Right mouse / left mouse | LT / RT |
| Energy grapple | F | RB / R1 |
| Interact | E | D-pad down |
| Selected health or mana potion | V | D-pad up |
| Equipped techniques | Z / X | Hold View or Create and press X / Y or □ / △ |
| Lock on | Middle mouse or Tab | R3 |
| Change locked target | Flick mouse left or right | Flick right stick left or right |
| Pause | Esc | Start / Options |
| Save a screenshot | F12 | — |

Open **Pause → Talents** and switch tabs with Q/E or the shoulder buttons.
Each stance has one technique and two passives. Equip any two techniques in
Loadout, then stand still to cast. Moving or taking damage interrupts the cast
without spending mana. The echo waits for enemies to engage and hides when
Silver crouches. Mana recovers slowly, or fully when resting at a checkpoint or the inn.
Rest sites also allow a free refund of all spent points.

Major bosses award five points between them. Two hidden shards and a single
shard sold by Alba bring the total to eight. Enemies and quests pay crowns.
Visit Alba or open Shop while in Aurelia to buy potions and choose which to
drink in Loadout.

Press F12 once to save the next frame the game presents, including its HUD or menus.
The game creates a `screenshots/` folder in the working directory and gives each PNG
a unique name. Check `silver.log` for the saved path or an error. This shortcut leaves
the system clipboard alone.

Hold Shift to sprint for up to six seconds. Choose Toggle in Controls to start and stop
with a tap. The gold bar recovers when you ease off. Ctrl sidesteps. Outside combat C crouches at rest or while walking and slides at speed.
In combat C rolls in the chosen direction, or sideways at rest. With the blade it gives a
shorter slide. Hold right mouse to cover against frontal fire, or time the press to reflect
a round. The pistols share 12 shots and reload automatically. Press R for an early reload.

*Options → Audio → Silver's voice* adjusts her efforts, combat cries and breathing.
It starts at 80%. Turning it down to zero leaves footsteps and weapons audible.
The Effects slider controls the whole group.

An eye fills as a patrol spots Silver. Break sight behind cover or crouch in tall grass.
A red exclamation mark means the enemy has spotted her and will alert nearby allies.

Vaulting, wall running, ledge grabbing and landing rolls are contextual and need no button.

Walk down the middle of the corridor or vault the rubble on the left. The long gallery leads to two courts
with six soldiers apiece before the first jump. Silver starts in Iris, chaining two punches
into a spinning kick. After collecting a weapon, press its button to draw it. Press the
same button again to go back to Iris, or the other button to swap in one move.

In sword style, hold the first light attack until the blade flashes to break the second
knight's shield. Release early for a normal cut or cancel into a dodge or guard. The heavy
attack launches an enemy. Follow the gilt arrows west to two separate knight courts. At the
armoury, press E at the crystal arch to take both pistols. Turn east to face three drones
and five soldiers on the flight deck before returning to the camp.
Tap the primary attack in pistol style to fire from the hip or hold it to alternate both guns.
Hold aim with the pistols drawn for a precise shot. Both weapons are available in the arena.

In close combat, tap the primary attack as you change weapons to chain a special move.
Draw the sword from Iris for a rising cut or from Artemis for a lunging cut. Sheathe the
sword for a spinning kick. Drawing pistols from Iris with a hip shot lets Silver flip
back and fire if there is room. Hold aim to keep your feet planted.

In a crowd, point with WASD or the left stick and attack to leap between enemies. Use the grapple
up close to throw one soldier into another. At range F pulls a light soldier in. The blue
bar refills over three seconds before another pull. Traversal hooks remain available. The gate stays accessible throughout the fight.
`silver --arena` opens a hall to practise.

Lock on to circle or sidestep a target. Tap parry as soon as the weapon flashes or the attack
mark appears. An arc warns of a blow from outside the view. Dodge a red cross. With fists,
a perfect parry counters a soldier automatically. With the sword, hold guard to deflect incoming
fire from the front or time a fresh press to send a shot back.

## Download

Every push to `main` is tested and published as the
[nightly build](https://github.com/pmg-hd/silver-lm/releases/tag/nightly) for Windows and Linux. Extract it and run
`silver.exe` or `./silver`.

## Building

Requirements: a recent stable Rust (developed with 1.100), a C/C++ compiler and CMake (SDL3 is built from source and linked
statically), and a GPU with Vulkan, Direct3D 12 or Metal.

On Debian or Ubuntu, SDL also needs the headers of the window systems and audio servers:

```bash
sudo apt install build-essential cmake pkg-config libx11-dev libxext-dev libxrandr-dev libxcursor-dev libxi-dev libxss-dev libxtst-dev libxkbcommon-dev libwayland-dev wayland-protocols libdecor-0-dev libegl-dev libgles-dev libasound2-dev libpulse-dev libpipewire-0.3-dev libudev-dev libdbus-1-dev libibus-1.0-dev
```

Run the game:

```bash
cargo run --release -p silver
```

Create a distributable folder in `dist/` (add `windows` to cross-compile with mingw-w64):

```bash
tools/package.sh linux
```

Settings, the last checkpoint and the log of the last run (`silver.log`) are kept in the user's data
folder: `~/.local/share/Silver/SilverAndTheLastMeridian` on Linux,
`%APPDATA%\Silver\SilverAndTheLastMeridian` on Windows.

Useful options: `--lang en|es|ja`, `--preset low|medium|high|ultra`, `--help` for the rest.

## Development

* [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crates, data flow, frame and rules.
* [World art and review](docs/WORLD_ART.md) covers geometry, surface depth, vegetation and inspection cameras.
* [docs/CHARACTERS.md](docs/CHARACTERS.md): skeleton, material names and secondary bones.
* [docs/GDD.es.md](docs/GDD.es.md): original game design document (Spanish).

```bash
cargo test --workspace
```

The simulation runs without window, GPU or sound, so one of the tests is a bot that plays the whole
prologue. The same bot can record what the player would see:

```bash
cargo run --release -p silver -- --headless --seconds 20 --video preview.mp4
```

## Licences

Code and original assets: [MIT](LICENSE). Third-party assets and their licences are listed in
[ASSETS_LICENSE.md](ASSETS_LICENSE.md). Packages also carry the licence texts of every library, collected by
`tools/third_party_licences.py`.
