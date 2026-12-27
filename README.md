<p align="center"><img src="docs/concept/silver_title.png" alt="Silver and the Last Meridian" width="560"></p>

**Silver and the Last Meridian** is a third-person anime action adventure: parkour, sword and dual
pistols among floating ruins, written in Rust with SDL3, wgpu and rapier3d.

This repository currently holds the first milestone: **the prologue, _The Temple of Dawn_**, a playable
introduction that teaches every basic move without pausing the game or stopping to explain a button.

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
| Dodge (tap), sprint (hold) | Shift | B / ○ |
| Crouch, slide, dive | C | L3 |
| Light attack | Left mouse | X / □ |
| Heavy attack: launcher, plunge | R | Y / △ |
| Parry | Q | LB / L1 |
| Aim pistols / fire | Right mouse / left mouse while aiming | LT / RT |
| Energy grapple | F | RB / R1 |
| Interact | E | D-pad down |
| Healing vial | V | D-pad up |
| Lock on | Middle mouse | R3 |
| Pause | Esc | Start / Options |

Vaulting, wall running, ledge grabbing and landing rolls are contextual and need no button.

Among several enemies the stick or WASD says who and the button says what: a light attack leaps to the enemy in that
direction, a parry at the last moment turns a blow from behind against its owner, and the grapple close to a soldier
seizes him and throws him where you point. `silver --arena` opens a hall to practise.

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
