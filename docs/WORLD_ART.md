# World art and review

Build environments at metre scale. The scene should read under changing light and from a moving
camera. The renderer supplies the cel tones and ink that tie the environment to Silver.

## Decide where depth belongs

* Model anything that changes a silhouette, casts a distinct shadow, overlaps another object or
  touches the character. Give paving an underside at exposed edges, a recessed bed, continuous
  bevels and occasional broken corners. Close cut faces and check their winding from below.
  Keep walkable surfaces and landmarks aligned with the collision model.
* Use relief for shallow carving, pitting, mortar and other local hollows. Give each material a
  measured tile width and a height span in metres. Derive normals and cavity occlusion from the
  same height field. Let wear, sediment and mineral differences affect roughness and colour.
  Keep forms readable with the normal map alone on Low and Medium.
* Keep albedo free of ink, directional shadows, highlights and painted bevels. The renderer traces
  nearby relief on High and Ultra. It fades with distance, grazing angle and mip level. A texel
  cannot hide the skyline or support Silver's feet. Move shapes that need either effect to the mesh.
* Judge contours at play distance. Use geometric depth and normals for lines so pores and blades of
  grass stay legible without outlining every speck. Check with outlines both enabled and disabled.

## Make growth follow the site

Collect plants where water and soil settle. Place related sizes in patches around broken slabs,
joints, wall feet and column bases. Vary leaf angle, age, scale and species. Leave the travel lane,
combat cues and jump edges readable. Anchor roots below the actual bed and let the tips move.
Reuse instanced clusters with local deterministic seeds so changing a frond cannot move a wall.

## Review a change

Run the same cameras before and after. Compare the fixed near views with low sunlight and the
checkpoints with the usual lighting. Repeat the first command with `--pan 0.35` and look for
sliding grain, light leaks across trim rows and unstable edges. Inspect the moving result in game.

```sh
cargo run -p slm-render --example gallery -- target/near --raking-light --preset ultra --size 1600x900 --frames 16 floor edge wall trim ivy
cargo run -p slm-render --example gallery -- target/play --level --character assets/models/silver.glb --preset high --size 1280x720 pod arcade slideslab shrine
cargo test -p slm-world -p slm-render --lib
```

Repeat a checkpoint on Low for readability. Check stored geometry against the existing 1,600,000
triangle limit and compare drawn triangles, shadow triangles and draw calls at the same checkpoint.
Instancing reduces storage while each visible instance still costs work in the frame.
Follow the [texture recipe and calibration notes](../tools/textures/README.md) for new materials.
