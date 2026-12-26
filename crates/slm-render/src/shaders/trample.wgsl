// Footprint of everything that walks through the grass, in a window that follows the player.
#include "frame.wgsl"
#include "fullscreen.wgsl"

struct Trample {
    window: vec4f, // origin now, origin before
    params: vec4f, // window size, recovery factor, bend factor, count
    feet: array<vec4f, 16>, // position, radius
    motion: array<vec4f, 16>, // velocity
}

@group(1) @binding(0) var<uniform> trample: Trample;
@group(1) @binding(1) var previous: texture_2d<f32>;

@fragment
fn fs_trample(in: FullscreenOut) -> @location(0) vec4f {
    let p = trample.window.xy + in.uv * trample.params.x;
    let uv = (p - trample.window.zw) / trample.params.x;
    var push = vec3f(0.0);
    if all(uv > vec2f(0.0)) && all(uv < vec2f(1.0)) {
        push = textureSampleLevel(previous, clamp_sampler, uv, 0.0).xyz;
    }
    push = vec3f(push.xy * trample.params.y, push.z);
    for (var i = 0u; i < u32(trample.params.w); i += 1u) {
        let foot = trample.feet[i];
        let away = p - foot.xz;
        let reach = foot.w * 1.25 + 0.16;
        let d = length(away);
        let k = 1.0 - smoothstep(reach * 0.25, reach, d);
        if k > 0.0 {
            // Mostly outwards, dragged along by whoever runs through.
            let bent = away / max(d, 0.02) + trample.motion[i].xz * 0.13;
            let wanted = bent / max(length(bent), 0.3) * k;
            if length(wanted) > length(push.xy) * 0.8 {
                push = vec3f(mix(push.xy, wanted, trample.params.z), foot.y);
            }
        }
    }
    return vec4f(push, 1.0);
}
