# Aurelia — the road and the river town

The playable route after the [prologue](PROLOGUE.md#beats) runs from the aqueduct through
the quarry and mill to Aurelia’s south quarter, the weavers’ steps and the hanging
gardens. The observatory and valley beyond town are planned.

## The Aqueduct Road

The title plays over the balcony. The echoes fade, Silver speaks, runs and jumps off
the ledge. She catches the ring under a ruined arch and releases it above the river.
The player takes over on the aqueduct after her landing roll. Continue starts here too.

The current regions share a scene. The 56 m aqueduct opens onto a 116 m long
quarry with a winding descent, two hoists and a level cutting floor. Both use
the same coordinates for art and collision. Crossing the sluice in either
direction updates the checkpoint. The observatory beyond the terraces is scenery.
The playable routes use one scene, with no streaming or loading screen between them.

### Exploring by water

After the landing on the aqueduct, Silver can jump into the river, dive between
the piers and follow the channel to the south bridge. Four pairs of gravel beaches
give access to the quarry and the mill. Follow the sloping banks beside the two
bridges to return to the road. Save points still require solid ground.

The town canal sits 11.6 m above the river. A closed lock separates them. Three
stone stairways connect the canal to the streets and both footbridges have
clearance for swimming. Hold C to dive and Space to rise.

The rendered river extends into the scenery. `slm_level::river` defines the
playable reach, from the aqueduct to the city foundations. The renderer and
physics share its bed and banks. Steep rock faces close the sides, backed by
collision barriers. The prologue keeps its original fall recovery until the
aqueduct checkpoint.

### The two notices

The board on the right holds two notices. Iria, the keeper, stands on the
opposite side of the road. Both jobs are optional and can run together.

| Notice | First contact | Goals | Payment from Iria |
| --- | --- | --- | --- |
| Clear passage | Accept at the board | Defeat the seven soldiers in two groups of three and four | Two vials |
| The sluice light | Follow the notice to Iria or ask her directly | Collect the lens and prism in either order | One vial |

The guard count follows the fight. Retreating to the sluice resets an unfinished
fight. A cleared yard stays clear, even when Silver takes the job afterwards.
Each part, completed fight and payment is saved with the checkpoint. Older saves
start with both notices available.

The shared geography lives in `slm-level/src/road.rs`. The plants, cranes and board
live in `slm-world/src/quarry.rs`. Dialogue branches, quest state and the interactions
are in `slm-game/src/journey/`. The HUD renders those models in `slm-ui/src/hud/`.
Only localization keys cross that boundary. The headless driver for the round trip
uses the same controls as a player.

```sh
cargo test -p slm-game --test road
cargo run -p silver -- --headless --lang es --checkpoint Aqueduct --seconds 80 --every 30 --out target/road
```

### The mill road and south quarter

The last turn out of the quarry dips into a ravine. Four soldiers hold the log yard
by the mill. Pursuit ends in the orchards. At the south bridge Silver puts her weapons
away. Cross the canal to the market and inn, turn right for the quay, or walk straight
to the sundial. The mill approach and bridge both save progress in either direction.

Mara takes one look at Silver’s armour and sword and asks her rate for finding the
missing mail. Silver can explain she just needs a bed, ask about the job, volunteer,
shield the lamp from the wind or walk away. Alba at the inn notices the lamp. Ask
her about the dark river to hear what happened across the water.

**Letters from the mill** tracks the patrol and the satchel by the logs separately.
Clearing the patrol early counts. Bring the mail to Teo at the quay for two vials.
His sister’s letter is in the bag. He vouches for Silver, who can now give Inés her
name at the sundial. The next time the neighbours ask, Inés knows who helped.

The shared plan is in `slm-level/src/aurelia.rs`, the scenery in `slm-world/src/aurelia/`
and the conversations in `slm-game/src/journey/town.rs`. The automated route uses
normal gameplay inputs. Start it at the mill for a shorter recording.

```sh
cargo run -p silver -- --headless --lang es --checkpoint Mill --seconds 102 --every 30 --out target/arrival
```

### The inn and upper streets

Enter the inn through the open door under the striped awning west of the canal.
Alba stands by the counter. She offers soup to restore health and an optional
errand, **The inn’s kite**. Ask about the thread tied to the window. A girl wants
her father to spot their home from a boat on the river.

Follow any of the three staircases north of the sundial up eight metres to
the terraces. At the west end walk under the hanging cloth into the weavers’
workshop and pick up a spool by the loom. At the east end find the torn kite
beneath the flowering pergola. Either order works. Alba gives Silver a vial
and hangs the mended kite above the counter. Both finds and the payment persist
when continuing from the bridge.

The room walls, tables, steps and terraces share a layout in
`slm-level/src/aurelia/heights.rs`. The furnishings and garden use separate
modules in `slm-world/src/aurelia/`. The interactive interiors share the street
scene and camera. Other houses are still closed. To record the journey after
meeting Inés, run the following command.

```sh
cargo run -p silver -- --headless --lang es --checkpoint Aurelia --skip 74 --seconds 112 --every 60 --out target/terraces-tour
```

### Planned staging and further encounters

As the way opens, the lamps go dark **from the temple down to the bridge**. A single
warm light comes back on at the far end. It starts to move. Follow the water all the
way to town. Frame the observatory between the arches whenever the road opens up.

The Syndicate is withdrawing after Soren took the readings. Its rear guard is stripping the
blue conductors out of the lamp posts. The player can see what the soldiers are doing before
the first blow. Leave a few empty sockets farther downhill to point the way.

### First playtest route

Aim for 8–12 minutes at an exploratory pace. Counts and times are starting points for playtests.
Carry over health, inventory, weapons, style and learnt moves. Offer supplies at the keeper's hut.

| Stretch | Terrain and action | Rhythm |
| --- | --- | --- |
| Keeper's steps | Descend pale limestone ledges in the spray. A broken arch offers an optional grapple shortcut alongside the stairs. Look through it to see the southern crossing. | 1 min to get one's bearings |
| Stonecutters' yard | Three troopers dismantle a lamp. Four more climb out of the cutting when a sentry whistles. Crates and a low retaining wall give Silver room to throw one soldier into the next. | 2 min, close enough for fists |
| Alder ravine | The channel splits around tree roots and fern banks. A high maintenance walk and a ford converge at a sawmill. Hear the saw stop before seeing the patrol. | 1 min to explore and choose an approach |
| Sawmill | Four soldiers in the log yard, then two riflemen on the loading dock and three troopers from the timber shed. Cut through the group with the sword, shoot across the stream or climb straight up to the riflemen. | 2–3 min, switching ranges |
| Millrace | Three soldiers wheel away the last spool of copper. Four more and two drones cover them from the sluice. The dry channel lets Silver close under cover. The towpath gives a clear line of fire. | 2–3 min, one last mixed fight |
| Orchards and south bridge | The wheel starts turning again. Below the last bend, apple trees give way to reeds, laundry and moored boats. The moving light is a woman lighting the bridge lamps by hand. | At least a minute of quiet at walking pace |

Let the next group start moving when one fighter remains in the previous wave. Telegraph it
with boots, a whistle or a shed door opening. Keep all styles available. Avoid a fresh tutorial,
arena gates and a boss. Save at each approach and after the sluice. A retry restores that fight's
starting resources. Never send pursuers across the orchard boundary or replay cleared waves on return.

## Rain Sanctuary

Follow the east side of the canal from the south gate. The leaf seal by the
first crossing offers a round trip. The crossing is instantaneous for now.
The landing at either end of the zipline offers the return to Aurelia.

The two open courts and the drone nest lead to the Monsoon Keeper in the
crown. Watch the reliefs and the changes in the suspended lights. Interact
with objects using E or D-pad down. The bracer uses F or the right bumper.
At the Nest, sprint along the left edge, jump, aim up at the ring and
hold the bracer. Keep moving forward to run along the stone. On the
upswing, jump or release the bracer to kick away. You can also swing
across the middle without touching the wall.
Once the Keeper falls, collect the Rain Seed and take the cable down.
Falls and defeats return Silver to the last terrace reached during this
visit. The save file records the Seed and resumes in Aurelia.

The temple plan in `slm-level/src/canopy.rs` drives the collision drums,
grapple points, checkpoints, carved terraces, cable and puzzle locations.
Use `cargo test -p slm-game --test canopy` to check the jumps, bracer,
combat, puzzles, stealth and return. The weapons test uses invulnerability
to isolate encounter completion from difficulty. The separate
`monsoon_keeper_on_one_life` test starts a fresh duel without vials or
invulnerability and stops at the first fall or defeat. Run it with
`-- --nocapture` to inspect the time and remaining health for each tactic.

Use `cargo run -p silver -- --headless --checkpoint RainWall --fps 30 --skip 0.3 --seconds 3.6 --every 1`
to capture the crossing from the cleared Nest to the puzzle hall.

For a reproducible shot of the descent, use
`cargo run -p silver -- --headless --checkpoint RainCable --skip 0.3 --seconds 5.6 --every 6`.
This stages Silver at the top and pans with normal camera input.

## Terrain and production

* Replace the prologue's distant islands and cloud floor with a continuous valley, cliff bases
  and river. Keep the jump distances and silhouettes of the playable ruins. The old aqueduct
  must reach the hillside, and each visible waterfall must have a source and a pool or river below.
  Check both the first vista and final balcony against the walkable route.
* Lay out the drainage, bends, sight lines, fighting space and both paths by hand in `slm-level`.
  Extend the [garden's shared height field](../crates/slm-level/src/terrain.rs) in tiles for
  terrain, collision and grass. Give arches, undercuts and overhanging rock their own geometry
  and collision. Keep footwork, enemy silhouettes and the camera clear in combat.
* In `slm-world`, blend exposed limestone into damp scree, moss and leaf litter by slope,
  shade and distance to water. Scatter roots, broken slabs, reeds and orchard rows with fixed
  seeds. Let alder seedlings appear upstream and old cut stones reappear in farm walls below.
  Check transitions at ground level and from the high walk.
* Commit small terrain parameters, reusable meshes and tiling materials. Generate dense detail
  locally, instance repeated props and keep generated caches out of Git. Aim for under 20 MiB
  per new source asset, leaving ample margin below 50 MiB. No LFS dependency.

## Promise to the player

* **Nobody knows Silver.** She is one more traveller in odd armour. People step aside, stare, or ask
  whether it is a costume. How they talk to her changes with what she does, never all at once.
* **Safe, with exceptions.** Weapons stay sheathed and nobody can be hurt. Only some quests bring
  danger, and then the street clears: people run indoors, music and light change.
* **A town between two arms of the river.** The rocky northern end rises above the floodplain.
  Terraced gardens descend to the canals and working quays. Steps at water level let Silver
  climb out wet. From the gardens she can look back up the valley to the broken bridge.
* **Parkour is a shortcut, never a toll.** Everywhere can be walked to by stairs and ramps. Roofs,
  awnings, canal walls and aether lamps are faster and hide things.

## Plan

About 170 x 150 m and 22 m from the lowest canal to the highest terrace. North is up.

```text
                     [ Observatory terrace ]            <- high quarter, +16 m
                      scholars, gardens, archive
                    /          |           \
     [ Weavers' steps ]   great stair   [ Hanging gardens ]     +8 m
       homes, laundry,         |          pergolas, viewpoint
       workshops        ______|______
              \        |             |        /
  [ West gate ]------- [ Sundial square ] ------- [ East gate ]     0 m
   lift to the valley  |  fountain, inn  |     causeway to the lake
              \        |______ ______|        /
               \              |              /
         [ Lantern market ]===|===[ Boatwrights' quay ]        -3 m
           covered lanes,   Grand canal   ferries, cranes, taverns
           shops, food        |
             [ Ferry landing ]--[ South bridge ]                -4 m
                                       |
                               [ Aqueduct Road ]
```

* **South bridge**: first arrival on foot. Turn left to the landing, right to the boatwrights
  or follow the canal to the square.
* **Ferry landing**: for later trips. The ferry passes under the water gate and moors.
  The player can walk on deck throughout the crossing.
* **Boatwrights' quay**: aether skiffs in dry dock, cranes, nets, a tavern with music.
* **Lantern market**: striped awnings, stalls of fruit, cloth, pottery, crystals; the shops.
* **Sundial square**: the heart. A sundial fountain whose shadow is wrong since the tremors began,
  the quest board, the inn, benches, children of the city racing paper boats.
* **Weavers' steps**: stacked homes, stairs, laundry lines, dye vats, cats.
* **Hanging gardens**: pergolas, bees, quiet benches, the best view of the Meridian.
* **Observatory terrace**: the scholars who watch the Meridian, and the archive that denies the Order
  ever existed.

White marble and pale plaster, blue tiled roofs, brass, sky blue and terracotta cloth, water
everywhere. Marks of the Fracture are small and grow with the story: a crack kept open with pins,
lamps that flicker together, a canal running backwards at noon.

## Ways out

Every region hangs from a gate that can be seen, heard about and approached from the first visit.

| Gate | Region | Opens |
| --- | --- | --- |
| South bridge | Aqueduct Road and the temple steps | First arrival, both ways thereafter |
| West gate, a counterweight lift | Valley of the Currents, the first field quests | A Name on the Ledger |
| East gate, a causeway | Mirror lake and the Sunken Citadel | After the valley |
| Quay | Ferry upstream to the foot of the temple, later to other river ports | After reaching town on foot |
| Observatory | The Iron Fault, across a bridge that does not work yet | End of Act 1 |

Load the next region as Silver walks or rides towards it. Keep the player in control throughout
the crossing. Regions remember what was done in them.

## Things to do

1. **Main line, _A Name on the Ledger_**: the west lift carries registered workers and guests.
   The harbour clerk accepts a reference from the lamplighter, a boatwright or the innkeeper.
   Ask any one of them. Each has a different clue about the blackout. Registration opens the
   lift whenever the player wants to leave. The whole town is open before registration.
2. **Side quests**, each about a person: a lamplighter who has lost the map of her own round; two
   rival cooks with the same grandmother's recipe; an old man who swears he saw a Valkyrie as a boy;
   a courier whose parcels arrive opened, which turns out to be the Syndicate, the first exception to
   the safe city.
3. **Always there**: rooftop courier runs against the clock, relics to sell or give to the archive,
   music to listen to, a bench to sit on in every district, rumours that point to other regions.
4. **Shops**: remedies, the aether smith, the tailor, curiosities, street food.

## First field quests — Valley of the Currents

Introduce the neighbours in town and let the player choose when to take work. Each lead sends
Silver west into the valley. Keep every objective off the arrival road.

| Neighbour | Job in the valley | Change on return |
| --- | --- | --- |
| Apothecary | Identify and gather silverleaf by its reflection in shaded pools. | The shop stocks a new salve. |
| Orchard keeper | Hunt the shell beetles chewing through the irrigation gates. | Water reaches the market gardens again. |
| Boatwright | Follow repair marks and ask ferrymen where the missing apprentice went. | The apprentice returns to work at the quay. |
| Lamplighter | Recover her lost route map from a flooded tollhouse using the grapple. | She marks an old service way on Silver's map. |

## People

About 60 residents, 25 of them near at any time, all made with the kit of `PEOPLE.md`. Fifteen have
names, written looks and conversations; the others are grown from the `Folk` of their district.
Everybody has somewhere to be: a route of places with something to do in each (sell, sweep, carry,
sit, talk in pairs, lean on a railing, feed birds). They make way, look at Silver when she comes close
or does something odd (runs over roofs, drips water), and answer in a word when bumped into.

## Systems this needs

| Step | What | Where |
| --- | --- | --- |
| 1 | The people kit | `tools/people`, `slm-core::people`, `slm-anim::people` |
| 2 | Regions: `slm-level` holds one layout per region instead of a single one; loading in the background; travel between them; progress per region | `slm-level`, `slm-game`, `slm-world`, `silver` |
| 3 | Blockout and art of the city | `slm-level`, `slm-world` |
| 4 | Residents: routes, tasks, avoiding, noticing | `slm-game::town` |
| 5 | Conversations: branching, flags, close camera, gestures and faces, three languages | `slm-game`, `assets/dialogue`, `slm-ui` |
| 6 | Quests, journal, money, items, shops | same |

Each step can be played or seen on its own before the next one starts.

## Later: Silver's wardrobe

Asked for by the author, to be done after the city works:

* Use what is learnt from the faces of the residents to refine Silver's own face and features. She
  keeps her identity: compare with `docs/concept` before and after.
* Outfits she can change: capes, vests, other armorkinis (brighter, lighter or more ornate) and
  ordinary clothes. Garments of the people kit should fit her, so keep its helpers independent of the
  base body.
* Outfits matter. Armour gives resistance and is recognised; ordinary clothes give less, but let her
  pass unnoticed where the heroine would be spotted at once. This starts to count when the city knows
  who she is.
