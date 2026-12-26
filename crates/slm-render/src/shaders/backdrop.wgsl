// Wide blur of the finished picture behind frosted interface panels (dual Kawase).
#include "frame.wgsl"
#include "fullscreen.wgsl"

@group(1) @binding(0) var source: texture_2d<f32>;

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, clamp_sampler, uv, 0.0).rgb;
}

@fragment
fn fs_down(in: FullscreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    var c = tap(in.uv) * 4.0;
    c += tap(in.uv + t) + tap(in.uv - t) + tap(in.uv + vec2f(t.x, -t.y)) + tap(in.uv + vec2f(-t.x, t.y));
    return vec4f(c / 8.0, 1.0);
}

@fragment
fn fs_up(in: FullscreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    var c = tap(in.uv + vec2f(t.x, 0.0)) + tap(in.uv - vec2f(t.x, 0.0)) + tap(in.uv + vec2f(0.0, t.y)) + tap(in.uv - vec2f(0.0, t.y));
    c += 2.0 * (tap(in.uv + t * 0.5) + tap(in.uv - t * 0.5) + tap(in.uv + vec2f(t.x, -t.y) * 0.5) + tap(in.uv + vec2f(-t.x, t.y) * 0.5));
    return vec4f(c / 12.0, 1.0);
}
