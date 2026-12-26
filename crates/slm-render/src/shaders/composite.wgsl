// Bloom, light shafts, tone mapping and grading. Writes display-referred colour.
#include "frame.wgsl"
#include "fullscreen.wgsl"
#include "focus.wgsl"

struct Params {
    bloom: f32,
    rays: f32,
    // Focus distance in metres; negative switches depth of field off.
    focus: f32,
    sharpen: f32,
    blur: f32,
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var color_map: texture_2d<f32>;
@group(1) @binding(2) var bloom_map: texture_2d<f32>;
@group(1) @binding(3) var rays_map: texture_2d<f32>;
@group(1) @binding(4) var dof_map: texture_2d<f32>;
@group(1) @binding(5) var depth_map: texture_depth_2d;

// Uchimura's "Gran Turismo" curve: linear mid tones keep anime colours intact, only the
// shoulder and the toe bend.
fn curve(x: vec3f) -> vec3f {
    const P = 1.0;
    const A = 1.0;
    const M = 0.26;
    const L = 0.42;
    const C = 1.12;
    const L0 = (P - M) * L / A;
    const S0 = M + L0;
    const S1 = M + A * L0;
    const C2 = A * P / (P - S1);
    let w0 = 1.0 - smoothstep(vec3f(0.0), vec3f(M), x);
    let w2 = step(vec3f(S0), x);
    let w1 = 1.0 - w0 - w2;
    let toe = M * pow(max(x, vec3f(0.0)) / M, vec3f(C));
    let linear_part = M + A * (x - M);
    let shoulder = P - (P - S1) * exp(-C2 * (x - S0) / P);
    return toe * w0 + linear_part * w1 + shoulder * w2;
}

fn tone_map(c: vec3f) -> vec3f {
    // Per-channel mapping whitens highlights, peak mapping keeps their hue. Use some of both.
    let per_channel = curve(c);
    let peak = max(max(c.r, max(c.g, c.b)), 1e-4);
    let hue_kept = c / peak * curve(vec3f(peak)).x;
    return mix(per_channel, hue_kept, 0.60);
}

fn rotate_hue(c: vec3f, angle: f32) -> vec3f {
    let k = vec3f(0.57735);
    return c * cos(angle) + cross(k, c) * sin(angle) + k * dot(k, c) * (1.0 - cos(angle));
}

fn grade(c_in: vec3f, uv: vec2f) -> vec3f {
    var c = c_in;
    // Slight saturation lift, stronger in mid tones than in highlights.
    let y = luminance(c);
    c = max(mix(vec3f(y), c, 1.16 - 0.08 * y), vec3f(0.0));

    let centered = (uv - 0.5) * vec2f(min(frame.output.x * frame.output.w, 1.9), 1.0);
    let edge = dot(centered, centered);
    c *= 1.0 - smoothstep(0.25, 1.25, edge) * 0.20;

    let fracture = frame.atmosphere.x;
    if fracture > 0.0 {
        let time = frame.camera.w;
        let tremor = sin(time * 3.1) * sin(time * 1.7 + 1.0) + 0.6 * sin(time * 11.0) * smoothstep(0.4, 1.0, sin(time * 0.9));
        c = max(rotate_hue(c, tremor * 0.055 * fracture), vec3f(0.0));
        let warm = vec3f(1.06, 0.955, 0.94);
        c *= mix(vec3f(1.0), warm, fracture * 0.8);
        c = mix(c, c * vec3f(1.05, 0.80, 0.80), smoothstep(0.20, 0.95, edge) * fracture * 0.7);
    }

    let focus = frame.atmosphere.y;
    if focus > 0.0 {
        // Perfect dodge: the world turns to moonlit blue around a centre that keeps its colour.
        let grey = luminance(c);
        let cool = pow(grey, 1.12) * vec3f(0.55, 0.94, 1.58);
        c = mix(c, cool, focus * mix(0.30, 0.82, smoothstep(0.01, 0.42, edge)));
        c *= 1.0 - focus * 0.72 * smoothstep(0.08, 0.85, edge);
    }
    return c;
}

@fragment
fn fs_composite(in: FullscreenOut) -> @location(0) vec4f {
    let t = 1.0 / vec2f(textureDimensions(color_map));
    var c = textureSampleLevel(color_map, clamp_sampler, in.uv, 0.0).rgb;
    if params.sharpen > 0.0 {
        let a = textureSampleLevel(color_map, clamp_sampler, in.uv + vec2f(t.x, 0.0), 0.0).rgb;
        let b = textureSampleLevel(color_map, clamp_sampler, in.uv - vec2f(t.x, 0.0), 0.0).rgb;
        let d = textureSampleLevel(color_map, clamp_sampler, in.uv + vec2f(0.0, t.y), 0.0).rgb;
        let e = textureSampleLevel(color_map, clamp_sampler, in.uv - vec2f(0.0, t.y), 0.0).rgb;
        let low = min(c, min(min(a, b), min(d, e)));
        let high = max(c, max(max(a, b), max(d, e)));
        c = clamp(c + (c - (a + b + d + e) * 0.25) * params.sharpen, low, high);
    }
    if params.focus >= 0.0 {
        // `a` is how far blurred foreground spreads over this pixel; the pixel's own blur comes
        // from full resolution depth so silhouettes in focus stay crisp.
        let blurred = textureSampleLevel(dof_map, clamp_sampler, in.uv, 0.0);
        let own = blur_amount(in.uv, params.focus, params.blur).x;
        c = mix(c, blurred.rgb, max(smoothstep(0.04, 0.26, own), blurred.a));
    }
    c += textureSampleLevel(bloom_map, clamp_sampler, in.uv, 0.0).rgb * params.bloom;
    c += textureSampleLevel(rays_map, clamp_sampler, in.uv, 0.0).rgb * params.rays;
    c = grade(tone_map(c), in.uv);
    c = mix(c, vec3f(frame.atmosphere.w), frame.atmosphere.z);
    // One 8-bit step of noise hides banding in the sky gradient.
    let noise = (dither(in.position.xy) - 0.5) / 255.0;
    return vec4f(saturate(c + noise * (0.35 + sqrt(max(c, vec3f(0.0))))), 1.0);
}
