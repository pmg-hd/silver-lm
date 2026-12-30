# Iria: a rejected character, and how to start again

![Silver and the first Iria: full length, faces and profiles](iria_rejected.jpg)

She follows the contract, stays in budget and builds without a warning, and the author called her hideous.
She is the first person the player can hold a conversation with. This is what "correct" looks like when nobody designed it.

## What went wrong

| What one sees | Why | What to do |
| --- | --- | --- |
| Anybody's face, a little startled | `keeper()` in `crates/silver/src/stage.rs` ends in `..Look::default()`: no shape of the face, no build, no expression | Design the face first |
| Dull eyes | Iris `#6f8fae`, a greyed blue in one hue over a grey texture. On screen a third darker than Silver's | Iris of two hues, warm against the clothes |
| A helmet of hair | `hair:braid` stands 8 mm off the crown and 20 off the temples (Silver: 18 and 49), with a flat top and a saw-tooth fringe | A hairstyle of her own, with volume |
| Bare head in profile, a plank for a lock | Nothing covers temple, ear and jaw; a single straight strand hangs in front of them | Locks in groups that overlap the cheek |
| Two tubes | Loose tunic to the hips, loose trousers to the ankle, no waist | Short or open garment, high belt, tapered legs, boots |
| A block of green over a block of navy | Two flat areas of the same size and nearly the same value; no accent near the face | 60 / 30 / 10 and light around the face |
| "A villager" | No layers, no motif, no prop: neither the river, nor the gates, nor the lamp | Start from what she says |
| No line at the jaw | The ink of the face was switched off to hide stray marks | Correct the weights of the line on lids and lips |
| She tells a joke with the face of a statue | The conversation never sets an expression (`journey/mod.rs`) | Resting face, smile and brows per line |

Changing only the recipe was tried with three variants (other hair, coats, colours, larger eyes). The clothes improved; the
face and hair still belonged to the kit. She needs pieces of her own.

## Brief to start from

**A proposal, not yet approved by the author.** It comes from her lines: she keeps the sluice, signals her brother's ferry with two
flashes of a lamp, taught him to follow the bank, and jokes about singeing her eyebrows.

* **Idea**: the woman who holds back the river and lights the way home.
* **Temper**: quick, warm, teasing; an elder sister. About 25. Slim, strong forearms, weight on one leg, a hand on the hip.
* **Big shape**: a short oilskin cape over **one** shoulder, lifted by the wind, against hair that sweeps to the other side.
* **Hair**: thick waves like a current, deep teal to pale sea green at the tips, gathered low over one shoulder and held by a brass
  valve wheel. Long uneven fringe; one short lock with a singed, coppery tip.
* **Eyes**: amber with a coral pool, the colour of a lamp in a cool figure. Lively brows, one a little higher.
* **Signature garment**: a high-waisted keeper's jacket, cropped in front and longer behind, cream lining, piping in brass. One sleeve
  rolled up, a long leather glove on the hand that holds the lamp.
* **Signature prop**: a sluice key as long as her forearm at the hip. The signal lamp beside it has an **empty socket until the player
  brings the lens and the prism**, and shines afterwards.
* **Motif**: two diamonds side by side, the two flashes: on the clasp, along the hem, on the key.
* **Palette**: 60 lagoon teal, 30 cream, 10 amber and brass; dark blue-green instead of black. No sky blue as dominant colour: that is Silver's.
* **Resting face**: half a smile, attentive. She glances at the river between two sentences.
