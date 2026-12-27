# Asset licences

Every asset that is not original work of this project is listed here with its origin, author,
licence and modifications. Only licences compatible with redistribution next to MIT code are accepted.

## Original assets (MIT, Pablo Medina)

| Files | Notes |
| --- | --- |
| `docs/concept/*`, `assets/ui/title.png`, `assets/ui/icon.png`, `crates/silver/windows/silver.ico` | Concept art and logo provided by the author; the icons are cropped from the logo |
| `assets/models/**` | Modelled by the Blender scripts in `tools/character`, `tools/machines`, `tools/syndicate` and `tools/people` (the human bodies start from MakeHuman, see below) |
| `assets/textures/**` | Painted by the scripts in `tools/textures` |
| `assets/dialogue/prologue.ron`, `assets/locales/**` | Script of the prologue and every text in English, Spanish and Japanese |
| `assets/ui/credits.json` | Contents of the credits screen |
| Music and sound effects | Synthesised at run time by `crates/slm-audio`; there are no audio files |

## Third-party assets

| Asset | Files | Author | Source | Licence | Modifications |
| --- | --- | --- | --- | --- | --- |
| Universal Animation Library (Standard) | `assets/anims/clips.glb` | Quaternius | https://quaternius.com/packs/universalanimationlibrary.html (SHA-256 of `UAL1_Standard.glb`: `69591853d817488edaa8fd9bf8fc1d821eaeaf789f8627b3cd23b41c4ed67997`) | CC0 1.0 | Mesh removed, selected clips merged |
| Universal Animation Library 2 (Standard) | `assets/anims/clips.glb` | Quaternius | https://quaternius.com/packs/universalanimationlibrary2.html (SHA-256 of the zip: `4008ea208a604773a2b2177d965f0f5d3195498b5bf838c3f5785d68e95f2a68`) | CC0 1.0 | Mesh removed, selected clips merged |
| MakeHuman base mesh and targets | `assets/models/silver.glb`, `guardian.glb`, `warden.glb`, `trooper.glb`, `soren.glb`, `people/` (body topology) | MakeHuman Team / Data Collection AB, Joel Palmius, Jonas Hauquier | https://github.com/makehumancommunity/makehuman | CC0 1.0 | Reshaped, restyled, re-rigged |
| Cinzel | `assets/fonts/Cinzel-Medium.ttf` | The Cinzel Project Authors | https://github.com/NDISCOVER/Cinzel (through npm `@fontsource/cinzel` 6.0.0) | [SIL OFL 1.1](assets/fonts/OFL-Cinzel.txt) | Subset, overlaps removed, hinting dropped, converted from WOFF2 |
| Figtree | `assets/fonts/Figtree-Medium.ttf`, `assets/fonts/Figtree-SemiBold.ttf` | The Figtree Project Authors | https://github.com/erikdkennedy/figtree (through npm `@fontsource/figtree` 6.0.0) | [SIL OFL 1.1](assets/fonts/OFL-Figtree.txt) | Subset, overlaps removed, hinting dropped, converted from WOFF2 |
| Noto Sans JP, Noto Serif JP | `assets/fonts/NotoSansJP-Regular.otf`, `assets/fonts/NotoSerifJP-Regular.otf` | Adobe (Noto is a trademark of Google LLC) | https://github.com/notofonts/noto-cjk (Ubuntu package `fonts-noto-cjk`) | [SIL OFL 1.1](assets/fonts/OFL-NotoCJK.txt) | Subset, hinting dropped |

## Libraries

The code compiled into the game is not listed here: `tools/package.sh` writes the licence text of
every library to `THIRD_PARTY_LICENSES.txt`, next to the executable.
