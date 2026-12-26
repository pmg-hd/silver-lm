// Resolves the tone mapped image to the output size when no temporal filter does it: FXAA-style
// edge blending, bicubic magnification and a little sharpening.
#include "frame.wgsl"
#include "fullscreen.wgsl"

struct Params {
    fxaa: f32,
    sharpen: f32,
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;

fn tap(uv: vec2f) -> vec3f {
    return textureSampleLevel(source, clamp_sampler, uv, 0.0).rgb;
}

// Perceptual luma: edges must be found in display space.
fn luma(c: vec3f) -> f32 {
    return sqrt(luminance(c));
}

fn bicubic(uv: vec2f, size: vec2f) -> vec3f {
    let p = uv * size;
    let center = floor(p - 0.5) + 0.5;
    let f = p - center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let a = (center - 1.0) / size;
    let b = (center + w2 / w12) / size;
    let c = (center + 2.0) / size;
    var sum = tap(vec2f(b.x, a.y)) * (w12.x * w0.y) + tap(vec2f(a.x, b.y)) * (w0.x * w12.y)
        + tap(b) * (w12.x * w12.y) + tap(vec2f(c.x, b.y)) * (w3.x * w12.y) + tap(vec2f(b.x, c.y)) * (w12.x * w3.y);
    let total = w12.x * (w0.y + w12.y + w3.y) + (w0.x + w3.x) * w12.y;
    return max(sum / total, vec3f(0.0));
}

@fragment
fn fs_resolve(in: FullscreenOut) -> @location(0) vec4f {
    let size = vec2f(textureDimensions(source));
    let t = 1.0 / size;
    var c = bicubic(in.uv, size);
    let n = tap(in.uv + vec2f(0.0, -t.y));
    let s = tap(in.uv + vec2f(0.0, t.y));
    let e = tap(in.uv + vec2f(t.x, 0.0));
    let w = tap(in.uv + vec2f(-t.x, 0.0));
    let low = min(c, min(min(n, s), min(e, w)));
    let high = max(c, max(max(n, s), max(e, w)));
    if params.fxaa > 0.5 {
        let nw = luma(tap(in.uv + vec2f(-t.x, -t.y)));
        let ne = luma(tap(in.uv + vec2f(t.x, -t.y)));
        let sw = luma(tap(in.uv + vec2f(-t.x, t.y)));
        let se = luma(tap(in.uv + t));
        let m = luma(c);
        let darkest = min(m, min(min(nw, ne), min(sw, se)));
        let brightest = max(m, max(max(nw, ne), max(sw, se)));
        if brightest - darkest > max(0.035, brightest * 0.10) {
            var along = vec2f(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
            let reduce = max((nw + ne + sw + se) * 0.03125, 0.0078);
            along = clamp(along / (min(abs(along.x), abs(along.y)) + reduce), vec2f(-8.0), vec2f(8.0)) * t;
            let near = 0.5 * (tap(in.uv - along / 6.0) + tap(in.uv + along / 6.0));
            let far = near * 0.5 + 0.25 * (tap(in.uv - along * 0.5) + tap(in.uv + along * 0.5));
            let l = luma(far);
            return vec4f(select(far, near, l < darkest || l > brightest), 1.0);
        }
    }
    c = clamp(c + (c - (n + s + e + w) * 0.25) * params.sharpen, low, high);
    return vec4f(c, 1.0);
}
