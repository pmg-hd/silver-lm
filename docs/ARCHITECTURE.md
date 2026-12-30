# Architecture

*Silver and the Last Meridian* is a Cargo workspace. Each crate has one job and talks to the
others through plain data defined in `slm-core`.

```text
                    ┌────────────┐
 SDL3 input ───────▶│            │──▶ InputFrame ──▶ slm-game ──▶ GameView
                    │   silver   │                     ▲  (ECS + rapier3d, no GPU)
 SDL3 window  ◀─────│   (app)    │                     │
 SDL3 audio   ◀─────│            │                 slm-level (blockout, metrics)
                    └─────┬──────┘                     │
       GameView ──────────┤                            ▼
          ├─▶ slm-anim    │ poses, hair, cloth     slm-world (art for the blockout)
          ├─▶ slm-render  │ SceneFrame ─▶ wgpu         │ StaticScene, props
          ├─▶ slm-ui      │ HudModel ─▶ SDF overlay ◀──┘
          └─▶ slm-audio   │ AudioState + events ─▶ tono
```

| Crate | Responsibility | Must not depend on |
| --- | --- | --- |
| `slm-core` | Contracts: math, input, events, view, scene, HUD model, settings, i18n | anything else in the workspace |
| `slm-level` | Where everything is: solids, terrain, zones, spawns; movement metrics | GPU, physics |
| `slm-game` | Simulation at a fixed 120 Hz: player, combat, AI, camera, tutorial director, story, bot | GPU, window, audio |
| `slm-anim` | glTF characters, clip blending, IK, spring bones | game, GPU |
| `slm-world` | Procedural level art and props built on the blockout | game, GPU |
| `slm-render` | wgpu passes and WGSL shaders | game |
| `slm-ui` | SDF vector UI, text, menus, HUD | game, renderer internals |
| `slm-audio` | Adaptive score, synthesised effects through `tono` and Silver's recorded vocal reactions | game, audio device |
| `silver` | Window, input mapping, glue, headless runner | — |

## Rules

* All code, comments, commits and documentation are in **English**; every string a player can read
  lives in `assets/locales/<lang>/*.json` (English, neutral Spanish, Japanese).
* The simulation is deterministic for a given input sequence. `slm-game::bot` finishes the whole
  level using only `InputFrame`s; that run is a test.
* Units are metres, seconds and radians. Right-handed, Y up, characters face -Z.
* Third-party assets are only accepted when compatible with MIT and are listed in
  `ASSETS_LICENSE.md`.

## Trying the combat

`silver --arena [leap|counter|throw|waves]`, windowed or with `--headless`, opens the Warden's hall with groups of
soldiers and without story; saved progress is not touched (`slm-game::scenario`). Headless, `bot::Showcase` plays the
drill with inputs only and the capture ends with it (`--speed 0.5` films at half speed). `crates/silver/examples/reel.rs` films
the same in software within a minute and measures jumps, sliding soles and overlaps. Moves for two bodies are data in
`assets/anims/duets/*.ron`, read by the simulation and by `slm-anim` through `slm_core::duet`. The plan is
[COMBAT.md](COMBAT.md).

## Files written for the player

`silver::preferences` owns one folder per user (`SLM_CONFIG_DIR` overrides it): `settings.ron`,
`progress.txt` with the last checkpoint, and `silver.log` of the last run. A value that cannot be
read costs only itself, and the original stays as `settings.ron.bad`. Errors that end the game are
shown in a message box, worded in the locale files compiled into the program (`silver::failure`).

## Frame

1. SDL3 events become one `InputFrame` (and a `Pointer` for menus).
2. `Game::update` steps the simulation 0..n times and interpolates a `GameView`.
3. `slm-anim` turns every `ActorView` into a matrix palette and weapon sockets.
   Its `footfalls` say which soles touched the floor in that very pose: step sounds and dust come
   from them, never from the simulation, whose `Footstep` events are only noise for the enemies.
   Its `thuds` do the same for the hips and the back of a dying body.
4. The application builds a `SceneFrame` (instances, ribbons, particle bursts, lights).
5. `Renderer::render` draws the scene, then calls the UI overlay on the tone mapped image so
   interface pixels never go through temporal filters.
6. `AudioControl` receives the `AudioState` and events; the audio thread only mixes.

## Silver's voice

The loader prepares the [CC0 takes](../ASSETS_LICENSE.md) alongside the menu sounds.
The clips share the normal effect bank, room response and Effects volume. A separate voice
trim applies before the room send. Slow motion leaves Silver's pitch alone.

Send each frame's events before `AudioControl::update`. It picks one vocal reaction for the
frame, so a plunge takes precedence over its landing and a hit can interrupt a breath.
`MeleeSwing` marks the start of a punch or kick even when it misses. `CatchBreath` marks
the start of stamina recovery after a sustained sprint. Dialogue remains subtitled.

## Impacts

Blades, bullets, thrown bodies and the torn shield are not recordings. `slm-audio::physical` keeps
one bank of 24 resonances per kind of body, derived from its material (stiffness, density, loss)
and its dimensions. A `Blow` pushes the bank for the time both things touch (Hertz), which follows
from the materials and the speed, at a random place, which decides what rings most.

* An `Impact` says what hit which surface and how fast. The simulation sends it for what it moves
  itself; `Stage::crashes` for bodies that only fall in the animation.
* `AudioControl::impact` decides which bodies ring: the thing, the ground and what is loose on it.
* To add a thing: a `Thing` in `slm-core`, a `Sounding` with material and size, and a line in
  `AudioControl::impact`. `render_demo <folder> impacts` lets you hear and measure it.
* Recipes under a computed blow only add what does not ring: dust, crumbs, sparks. No sweeps and no
  notes there; `boom`, the pitch drop, is for explosions.
* Grass, dirt, water, cloth and explosions do not ring. They stay recipes in `slm-audio::sfx`.

### Friction

What slides or rolls is not an event but a `Rub`, present in every picture while it lasts
(`GameView::rubs`). `slm-audio::friction` turns its speed into bumps per second over the grain of
the ground: faster is brighter and louder. The noise is heard directly and rings the bodies of both
things.

* Silver's boots and hand, the torn shield and loose pieces come from the simulation. Blades grazing
  walls are found by `Stage` in the drawn pose, so they change nothing in a fight.
* To add one: a `Slider` in `slm-core`, a `Rubber` with its nature in `friction.rs` and a line in
  `AudioControl::rub`. `render_demo <folder> rubs` lets you hear and measure it.

## Loose things

Pieces of broken crates, rubble and spent casings are rigid bodies of the solver (`slm-game::debris`).
Characters are not: they move by queries, and rapier only answers those.

* Pieces have a collision group no query asks for. They never stop a character, a bullet, a line of
  sight or the camera, so nothing in the balance or in the bot depends on where they end up.
  A kinematic capsule around Silver pushes them aside.
* `Debris::react` throws rubble and casings in answer to events; `Debris::shatter` takes a crate
  apart when combat has worn it down.
* A sudden change of velocity with something solid behind it is an `Impact`, at most three a step.
* Their number is capped, casings and rubble dissolve after a while, crates stay in pieces.
* To add a piece: a `Piece` in `slm-core` with its half extents, its `nature` in `debris.rs`, a
  model in `slm-world::camp::piece` and a line in `AudioControl::clatter`.

## Renderer passes

Shadow cascades → depth/velocity/normal prepass → GTAO → forward opaque (environment PBR with cel
diffuse and contours, cel skin/hair/cloth, reflective metals) → character outline hulls → sky → grass → water (refraction,
caustics, foam) → particles and ribbons → TAA → bloom, god rays → tone mapping → UI overlay.

The scenery pass reads the prepass depth and geometric normals. `world_ink.wgsl` draws silhouettes
on the nearer surface and finer creases at changes of plane, before haze and temporal filtering.
The normal target's two-bit alpha marks solids (0), vegetation (1/3) and skinned meshes (1).
Material normal maps, roughness and occlusion supply small-scale detail independently of the lines.
On High and Ultra the scenery pass also traces a short ray through the local height field for each
visible projection and a second ray towards the sun. This only shifts the material lookup and
attenuates direct light. The prepass, motion vectors, contacts and ink keep the actual mesh.
See [world art and review](WORLD_ART.md) for placement, scale and reference cameras.
The metal shader uses the environment cubemap plus screen-space reflections at supported presets.
On satin silver the ambient fill preserves moving highlights even in shade.

Motion vectors and depth are produced every frame; the frame generation pass of milestone 3 will
be inserted between tone mapping and the UI overlay.
