// Picks the visible blades of every chunk and files them by level of detail.
#include "grass_common.wgsl"

struct Args {
    index_count: u32,
    instance_count: atomic<u32>,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

@group(2) @binding(0) var<storage, read> chunks: array<vec2u>; // first blade, count
@group(2) @binding(1) var<storage, read_write> visible: array<u32>;
@group(2) @binding(2) var<storage, read_write> args: array<Args, 4>;

const FLOWERS = 3u;

fn push(list: u32, entry: u32) {
    let slot = atomicAdd(&args[list].instance_count, 1u);
    visible[list * arrayLength(&blades) + slot] = entry;
}

@compute @workgroup_size(64)
fn cs_cull(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_index) local: u32) {
    let chunk = chunks[group.x];
    if local >= chunk.y {
        return;
    }
    let index = chunk.x + local;
    let blade = blades[index];
    let tall = is_tall(blade);
    let reach = grass.look.x * select(1.0, 1.25, tall);
    let center = blade.position + vec3f(0.0, blade.height * 0.5, 0.0);
    let d = distance(center, frame.camera.xyz);
    if d >= reach {
        return;
    }
    let clip = frame.clean_view_proj * vec4f(center, 1.0);
    let margin = (blade.height + 0.15) * 1.6 / frame.projection.xy;
    if clip.w < -blade.height || any(abs(clip.xy) > vec2f(max(clip.w, 0.0)) + margin) {
        return;
    }
    // Thin out with distance, then sink the last ones into the ground.
    let far = d / reach;
    let keep = grass.look.y * mix(1.0, 0.16, smoothstep(0.12, 0.85, far));
    if blade.rank >= keep {
        return;
    }
    let edge = 1.0 - smoothstep(0.80, 1.0, far);
    let thin = 1.0 - smoothstep(0.88, 1.0, blade.rank / keep);
    let scale = u32(saturate1(edge * thin) * 1023.0);
    if scale == 0u {
        return;
    }
    let entry = index | (scale << 22u);
    let detail = d / select(1.0, 1.7, tall);
    if detail < 7.0 {
        push(0u, entry);
    } else if detail < 21.0 {
        push(1u, entry);
    } else {
        push(2u, entry);
    }
    if blade.kind > 1.5 && d < 48.0 {
        push(FLOWERS, entry);
    }
}
