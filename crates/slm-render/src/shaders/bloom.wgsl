// Dual filter bloom: progressive 13-tap downsampling, then tent upsampling added on the way up.
#include "frame.wgsl"
#include "fullscreen.wgsl"

@group(1) @binding(0) var source: texture_2d<f32>;

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, clamp_sampler, uv, 0.0).rgb;
}

fn downsample(uv: vec2f) -> vec3f {
    let t = 1.0 / vec2f(textureDimensions(source));
    let inner = tap(uv + t * vec2f(-1.0, -1.0)) + tap(uv + t * vec2f(1.0, -1.0))
        + tap(uv + t * vec2f(-1.0, 1.0)) + tap(uv + t * vec2f(1.0, 1.0));
    let cross_taps = tap(uv + t * vec2f(-2.0, 0.0)) + tap(uv + t * vec2f(2.0, 0.0))
        + tap(uv + t * vec2f(0.0, -2.0)) + tap(uv + t * vec2f(0.0, 2.0));
    let corners = tap(uv + t * vec2f(-2.0, -2.0)) + tap(uv + t * vec2f(2.0, -2.0))
        + tap(uv + t * vec2f(-2.0, 2.0)) + tap(uv + t * vec2f(2.0, 2.0));
    return inner * 0.125 + cross_taps * 0.0625 + corners * 0.03125 + tap(uv) * 0.125;
}

// Keeps what is brighter than white, plus a whisper of everything for a luminous veil.
fn threshold(c: vec3f) -> vec3f {
    let peak = max(c.r, max(c.g, c.b));
    let knee = clamp(peak - 1.05, 0.0, 0.9);
    let soft = knee * knee / 1.8;
    let gain = max(soft, peak - 1.95) / max(peak, 1e-4);
    return min(c, vec3f(14.0)) * (gain + 0.022);
}

@fragment
fn fs_prefilter(in: FullscreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(source));
    var sum = vec3f(0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let o = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
        let c = threshold(max(tap(in.uv + o * t), vec3f(0.0)));
        // Weighting by brightness removes fireflies.
        let w = 1.0 / (1.0 + luminance(c));
        sum += c * w;
        total += w;
    }
    return vec4f(sum / total, 1.0);
}

@fragment
fn fs_down(in: FullscreenOut) -> @location(0) vec4f {
    return vec4f(downsample(in.uv), 1.0);
}

@fragment
fn fs_up(in: FullscreenOut) -> @location(0) vec4f {
    let t = 1.15 / vec2f(textureDimensions(source));
    var c = tap(in.uv) * 4.0;
    c += (tap(in.uv + vec2f(t.x, 0.0)) + tap(in.uv - vec2f(t.x, 0.0)) + tap(in.uv + vec2f(0.0, t.y)) + tap(in.uv - vec2f(0.0, t.y))) * 2.0;
    c += tap(in.uv + t) + tap(in.uv - t) + tap(in.uv + vec2f(t.x, -t.y)) + tap(in.uv + vec2f(-t.x, t.y));
    return vec4f(c / 16.0, 1.0);
}
