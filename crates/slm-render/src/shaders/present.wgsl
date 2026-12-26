#include "frame.wgsl"
#include "fullscreen.wgsl"

@group(1) @binding(0) var source: texture_2d<f32>;

@fragment
fn fs_present(in: FullscreenOut) -> @location(0) vec4f {
    let c = textureSampleLevel(source, clamp_sampler, in.uv, 0.0);
#ifdef ENCODE_SRGB
    // The window surface has no sRGB format: encode by hand.
    let low = c.rgb * 12.92;
    let high = 1.055 * pow(c.rgb, vec3f(1.0 / 2.4)) - 0.055;
    return vec4f(select(high, low, c.rgb <= vec3f(0.0031308)), 1.0);
#else
    return vec4f(c.rgb, 1.0);
#endif
}
