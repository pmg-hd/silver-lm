# Texture generator

Builds the prologue's tileable surfaces and foliage atlases from periodic noise, Voronoi cells, strokes and
vector drawings. All textures are original work under the licence of the repository.

| File | Contents |
| --- | --- |
| `generate.py` | Command line and the ten surface recipes (`SURFACES`) |
| `foliage.py` | Vector-drawn pieces: the carved friezes of the trim sheet and the four foliage atlases (`ATLASES`) |
| `tilekit.py` | Periodic building blocks: noise, cells, masonry courses, crags, strokes, height to normal and occlusion |

## Running

Needs Python 3 with numpy, scipy and Pillow.

```sh
python -B tools/textures/generate.py                        # everything, into assets/textures
python -B tools/textures/generate.py --only cliff ivy       # some stems
python -B tools/textures/generate.py --only cliff --out /tmp/preview
```

Every random stream is seeded per recipe, so with the same library versions a run repeats byte for byte and one stem
can be repainted without touching the others.

## Output

`surfaces/<stem>_{albedo,normal,orm}.png`, 1024 x 1024, seamless in both directions:

- `albedo`: sRGB surface colour, including mineral deposits, paint and weathering. Leave lighting, edge highlights
  and outlines to the renderer.
- `normal`: tangent space, OpenGL convention (+Y towards the top of the image), derived from the height field.
- `orm`: red is ambient occlusion, green is roughness and blue is height. Metalness belongs to the material.

`foliage/<stem>.png`, 1024 x 1024 sRGB with alpha: four cards in a 2 x 2 grid. The models pick one cell per card and
the renderer discards alpha below 0.45. Colour is bled under the transparent pixels to keep mip levels free of dark
fringes.

| Stem | Width of one tile | Used for |
| --- | --- | --- |
| `limestone_blocks` | 4 m | Distant or flat walls with recessed mortar joints |
| `limestone_fine` | 2.5 m | Modelled blocks, columns, statues and cool-tinted marble |
| `carved_trim` | 2 m | Four friezes of plait, meander, scrolls and diamonds |
| `paving` | 4 m | Broken pavement for the renderer gallery. The prologue models its flagstones individually. |
| `cliff` | 6 m | Crags under the islands |
| `meadow`, `dirt`, `lake_bed` | 5, 4 and 4 m | Garden ground |
| `bark` | 1.5 m | Trunks, roots and ivy stems |
| `syndicate_plate` | 2 m | Machines and crates of the Syndicate |

Width in metres sets the spacing of height samples when computing normals. Keep the widths in sync with
`Mat::material` (`crates/slm-world/src/kit/palette.rs`). Marble enlarges the grain of `limestone_fine`
to 9 m per tile and distant highlands use `cliff` at 26 m per tile.

All four masonry recipes use the same mineral model with independent seeds. Each mineral field affects colour,
height and roughness together. Calcite veins are smoother than the surrounding limestone, while small dissolution
pits scatter more light. Inspect both close up and at a distance under moving light after changing a recipe.

`Sheet.save` prints the 0.5th to 99.5th percentile height span in millimetres used for the blue channel.
After regenerating a sheet, convert this span to metres in `relief_metres` in
`crates/slm-render/src/material.rs`. The runtime divides by the tile width and caps travel at 2.5%
of a tile. Cliff relief is limited to 82 mm because the larger undulations belong in the geometry.
Check the result with the [world art inspection cameras](../../docs/WORLD_ART.md).
