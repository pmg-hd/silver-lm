# Aurelia — hub city

The first inhabited place and the home of Act 1: quests start and end here, shops live here and every
later region is reached from here. It is dense rather than large: crossed in about two minutes at a
run, with something to look at every five metres.

## Promise to the player

* **Nobody knows Silver.** She is one more traveller in odd armour. People step aside, stare, or ask
  whether it is a costume. How they talk to her changes with what she does, never all at once.
* **Safe, with exceptions.** Weapons stay sheathed and nobody can be hurt. Only some quests bring
  danger, and then the street clears: people run indoors, music and light change.
* **It floats, it does not threaten.** The city lies in a wide shallow bowl of water on top of a
  floating island. Its rims are parapets, arcades, terraced gardens and pools, never bare edges. A
  fall ends in a canal, and she climbs out wet. The abyss is only seen from two railed viewpoints.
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
                       [ Ferry landing ]                       -4 m
                        arrival of Silver
```

* **Ferry landing**: where the prologue ends up. The ferry crosses the clouds, passes under the
  water gate and moors; the camera never cuts and the player can walk on deck all the way.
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
| West gate, a counterweight lift | The valley of the Currents: villages, tall grass | First main quest |
| East gate, a causeway | Mirror lake and the Sunken Citadel | After the valley |
| Quay | Ferries back to the Temple of Dawn, later to further islands | From the start |
| Observatory | The Iron Fault, across a bridge that does not work yet | End of Act 1 |

Travel is a short ride the player stays in control of, which is also when the next region loads. There
is no loading screen. Regions remember what was done in them.

## Things to do

1. **Main line, _A Name on the Ledger_**: the harbour clerk will not let her past the square without
   a name on the ledger. She needs somebody to vouch for her. Three people can; each knows a piece of
   why the lamps flicker together. It ends at the west gate.
2. **Side quests**, each about a person: a lamplighter who has lost the map of her own round; two
   rival cooks with the same grandmother's recipe; an old man who swears he saw a Valkyrie as a boy;
   a courier whose parcels arrive opened, which turns out to be the Syndicate, the first exception to
   the safe city.
3. **Always there**: rooftop courier runs against the clock, relics to sell or give to the archive,
   music to listen to, a bench to sit on in every district, rumours that point to other regions.
4. **Shops**: remedies, the aether smith, the tailor, curiosities, street food.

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
