// Everything between the camera and the scene while the camera, or part of the picture, is under
// the surface: absorption, scattering, light shafts and the line where the water cuts the lens.
#include "lighting.wgsl"
#include "water_common.wgsl"
#include "fullscreen.wgsl"

struct Lens {
    window: vec4f, // origin of the ripple window, 1 / size, 0
}

@group(1) @binding(0) var<uniform> lens: Lens;
@group(1) @binding(1) var scene_color: texture_2d<f32>;
@group(1) @binding(2) var ripple_map: texture_2d<f32>;

fn surface_at(p: vec2f) -> f32 {
    let ripple = textureSampleLevel(ripple_map, clamp_sampler, (p - lens.window.xy) * lens.window.z, 0.0).x;
    return frame.water.x + wave_height(p, frame.camera.w) + ripple * frame.water.z;
}

@fragment
fn fs_underwater(in: FullscreenOut) -> @location(0) vec4f {
    let ray = view_ray(in.uv);
    let along = 1.0 / max(dot(ray, frame.forward.xyz), 0.05);
    let start = frame.camera.xyz + ray * frame.projection.z * along;
    let clearance = start.y - surface_at(start.xz);
    // The meniscus climbs the lens a little: a thin dark line under a bright one.
    let line = 0.0035;
    if clearance > line {
        discard;
    }
    let time = frame.camera.w;
    let depth_here = max(-clearance, 0.0);

    // Slow swell in the picture itself; strongest far from the waterline.
    let sway = vec2f(sin(in.uv.y * 11.0 + time * 1.3), cos(in.uv.x * 9.0 + time * 1.1)) * 0.0024 * saturate1(depth_here * 12.0);
    let uv = clamp(in.uv + sway, vec2f(0.001), vec2f(0.999));
    let raw = textureLoad(depth_map, vec2i(uv * frame.screen.xy), 0);
    let reach = min(linear_depth(raw) * along, 60.0);
    var c = textureSampleLevel(scene_color, clamp_sampler, uv, 0.0).rgb;

    let end_depth = frame.water.x - (start.y + ray.y * reach);
    let light = ambient_flat() * 0.8 + frame.sun_color.rgb * 0.62 * saturate1(frame.sun_dir.y + 0.2);
    let upward = saturate1(ray.y * 0.5 + 0.5);
    let glow = mix(vec3f(0.006, 0.085, 0.150), vec3f(0.035, 0.38, 0.43), upward * upward);
    let dim = exp(-max(max(end_depth, depth_here), 0.0) * 0.09);
    let clear = exp(-reach * vec3f(0.24, 0.060, 0.046));
    c = c * clear + glow * light * dim * (1.0 - exp(-reach * 0.082));

    // Shafts: march and ask how much light the waves focus on every point.
    let smooth_over_time = has_flag(FLAG_TEMPORAL);
    let steps = select(16.0, select(8.0, 12.0, has_flag(FLAG_RICH)), smooth_over_time);
    let far = min(reach, 13.0);
    // Without a temporal filter the noise would stay visible.
    let noise = mix(0.5, dither(in.position.xy), select(0.3, 1.0, smooth_over_time));
    var shafts = 0.0;
    for (var i = 0.0; i < steps; i += 1.0) {
        let d = far * (i + noise) / steps;
        let p = start + ray * d;
        let depth = frame.water.x - p.y;
        if depth > 0.0 {
            let entry = sun_entry(p);
            let beam = textureSampleLevel(water_map, repeat_sampler, entry * 0.10 + vec2f(0.011, 0.007) * time, 2.5).w * 4.0;
            shafts += pow(max(beam - 0.62, 0.0), 1.5) * exp(-depth * 0.12 - d * 0.14);
        }
    }
    let toward = pow(saturate1(dot(ray, frame.sun_dir.xyz) * 0.5 + 0.5), 2.0);
    c += frame.sun_color.rgb * vec3f(0.20, 0.62, 0.62) * shafts * far / steps * (0.05 + 0.34 * toward);

    let edge = smoothstep(-line * 1.6, line, clearance);
    c = mix(c, light * vec3f(0.25, 0.62, 0.66), edge * 0.65);
    c *= 1.0 - 0.45 * smoothstep(-line * 4.0, -line * 1.6, clearance) * (1.0 - edge);
    return vec4f(c, 1.0);
}
