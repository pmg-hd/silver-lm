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

## Approved direction B

[Approved sheet](../../../../docs/concept/iria.jpeg). Keep the high auburn knot with a brass valve
pin, fine curling ends and coral ties. Her sly look comes from upper lids that cut the green-gold
irises and a smile pulled to one side. Match the chestnut shadows, quiet burgundy and ivory.
She signals her brother with two flashes. Repeat the paired diamonds on the cropped bolero and
split layered train. Keep one long glove, gathered sleeves, tall boots, a clover key and a brass
signal lamp with a recessed socket.

The first 3D pass was recognisable. The author still found the hair rigid, the expression too
neutral, the clothes simplified, the palette oversaturated and the lamp and key flat. Compare
all five directly against the sheet before proposing acceptance.
