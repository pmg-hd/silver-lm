// Wave equation on a window that covers the lake: r = height, g = height one step ago.
#include "frame.wgsl"
#include "fullscreen.wgsl"

struct Ripples {
    window: vec4f, // origin, size, drop count
    params: vec4f, // squared texels per step, loss per step
    // Position in metres, radius, strength.
    drops: array<vec4f, 32>,
}

@group(1) @binding(0) var<uniform> ripples: Ripples;
@group(1) @binding(1) var previous: texture_2d<f32>;

fn height_at(texel: vec2i, size: vec2i) -> f32 {
    return textureLoad(previous, clamp(texel, vec2i(0), size - 1), 0).x;
}

@fragment
fn fs_ripples(in: FullscreenOut) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(previous));
    let texel = vec2i(in.position.xy);
    let here = textureLoad(previous, texel, 0).xy;
    let near = height_at(texel + vec2i(1, 0), size) + height_at(texel - vec2i(1, 0), size)
        + height_at(texel + vec2i(0, 1), size) + height_at(texel - vec2i(0, 1), size);
    let far = height_at(texel + vec2i(1, 1), size) + height_at(texel - vec2i(1, 1), size)
        + height_at(texel + vec2i(1, -1), size) + height_at(texel - vec2i(1, -1), size);
    // Nine point Laplacian: rings stay round.
    let laplacian = near * 0.6667 + far * 0.1667 - here.x * 3.3333;
    var next = 2.0 * here.x - here.y + laplacian * ripples.params.x;
    next *= ripples.params.y;
    let border = min(in.uv, 1.0 - in.uv);
    next *= smoothstep(0.0, 0.03, min(border.x, border.y));

    let p = ripples.window.xy + in.uv * ripples.window.z;
    for (var i = 0u; i < u32(ripples.window.w); i += 1u) {
        let drop = ripples.drops[i];
        let d = distance(p, drop.xy) / drop.z;
        next -= drop.w * (1.0 - smoothstep(0.0, 1.0, d));
    }
    return vec4f(clamp(next, -0.35, 0.35), here.x, 0.0, 1.0);
}
