// Screen space light shafts: bright sky around the sun, smeared away from it in two passes.
#include "frame.wgsl"
#include "fullscreen.wgsl"

struct Params {
    sun: vec2f, // position of the sun in UV space
    strength: f32,
    reach: f32, // fraction of the way to the sun covered by this pass
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var depth_map: texture_depth_2d;

@fragment
fn fs_mask(in: FullscreenOut) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(depth_map));
    var open = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let o = vec2f(f32(i & 1), f32(i >> 1)) * 2.0 - 1.0;
        let p = clamp(vec2i(in.uv * size + o), vec2i(0), vec2i(size) - 1);
        open += select(0.0, 0.25, textureLoad(depth_map, p, 0) <= 0.0);
    }
    let c = textureSampleLevel(source, clamp_sampler, in.uv, 0.0).rgb;
    let to_sun = (in.uv - params.sun) * vec2f(frame.screen.x * frame.screen.w, 1.0);
    let near = exp(-dot(to_sun, to_sun) * 5.5);
    return vec4f(min(c, vec3f(2.2)) * frame.sun_color.rgb * open * near, 1.0);
}

@fragment
fn fs_smear(in: FullscreenOut) -> @location(0) vec4f {
    let path = (params.sun - in.uv) * params.reach;
    const COUNT = 10.0;
    let jitter = dither(in.position.xy);
    var sum = vec3f(0.0);
    var total = 0.0;
    for (var i = 0.0; i < COUNT; i += 1.0) {
        let k = (i + jitter) / COUNT;
        let w = 1.0 - k * 0.75;
        sum += textureSampleLevel(source, clamp_sampler, in.uv + path * k, 0.0).rgb * w;
        total += w;
    }
    return vec4f(sum / total * params.strength, 1.0);
}
