// Half resolution depth of field for staged shots.
// Output: blurred colour, a = coverage by out-of-focus foreground.
#include "frame.wgsl"
#include "fullscreen.wgsl"
#include "focus.wgsl"

struct Params {
    focus: f32,
    blur: f32,
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var source: texture_2d<f32>;
@group(1) @binding(2) var depth_map: texture_depth_2d;

@fragment
fn fs_dof(in: FullscreenOut) -> @location(0) vec4f {
    let center = blur_amount(in.uv, params.focus, params.blur);
    let aspect = vec2f(frame.output.y * frame.output.z, 1.0);
    let rotation = dither(in.position.xy) * 2.0 * PI;
    const COUNT = 28.0;
    const RADIUS = 0.017;
    let first = 0.02 + center.x;
    var sum = vec4f(textureSampleLevel(source, clamp_sampler, in.uv, 0.0).rgb, 1.0) * first;
    var foreground = 0.0;
    for (var i = 0.0; i < COUNT; i += 1.0) {
        let r = sqrt((i + 0.5) / COUNT);
        let a = i * 2.39996323 + rotation;
        let uv = in.uv + vec2f(cos(a), sin(a)) * r * RADIUS * aspect;
        let coc = blur_amount(uv, params.focus, params.blur);
        // A sample only reaches this pixel if its own disc is large enough, so the subject in
        // focus never smears over its surroundings.
        let w = smoothstep(r - 0.25, r + 0.05, coc.x) * smoothstep(0.02, 0.10, coc.x);
        let c = textureSampleLevel(source, clamp_sampler, uv, 0.0).rgb;
        // Bright spots win, as in a real lens.
        let bright = 1.0 + luminance(c) * 0.6;
        sum += vec4f(c * bright, bright) * w;
        foreground += w * coc.y;
    }
    return vec4f(sum.rgb / sum.a, saturate1(foreground / COUNT * 1.8));
}
