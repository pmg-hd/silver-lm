// Group 3: shadows, ambient light, reflections and aerial perspective for shaded passes.
#include "frame.wgsl"
#include "brdf.wgsl"
#include "water_common.wgsl"

@group(3) @binding(0) var shadow_map: texture_depth_2d_array;
@group(3) @binding(1) var shadow_sampler: sampler_comparison;
@group(3) @binding(2) var environment_map: texture_cube<f32>;
@group(3) @binding(3) var occlusion_map: texture_2d<f32>; // r = visibility, g = linear depth
@group(3) @binding(4) var depth_map: texture_depth_2d;
@group(3) @binding(5) var surface_albedo: texture_2d_array<f32>;
@group(3) @binding(6) var surface_normal: texture_2d_array<f32>;
@group(3) @binding(7) var surface_orm: texture_2d_array<f32>;
@group(3) @binding(8) var previous_color: texture_2d<f32>;
@group(3) @binding(9) var geometry_normals: texture_2d<f32>;

#include "ssr.wgsl"

const ENVIRONMENT_MAX_MIP = 5.0;

// --- Sun shadows ----------------------------------------------------------------------------

fn vogel(i: f32, count: f32, rotation: f32) -> vec2f {
    let r = sqrt((i + 0.5) / count);
    let a = i * 2.39996323 + rotation;
    return vec2f(cos(a), sin(a)) * r;
}

fn sample_cascade(index: i32, world: vec3f, n: vec3f, noise: f32) -> f32 {
    let texel = frame.shadow_texel[index];
    let slope = 1.0 - saturate1(dot(n, frame.sun_dir.xyz));
    let origin = world + n * texel * (1.1 + 1.6 * slope) + frame.sun_dir.xyz * texel * 0.6;
    let p = (frame.shadow_matrix[index] * vec4f(origin, 1.0)).xyz;
    let uv = p.xy * vec2f(0.5, -0.5) + 0.5;
    let size = vec2f(textureDimensions(shadow_map));
    let rotation = noise * 2.0 * PI;
    let taps = frame.shadow_params.y;

    var radius = 1.35; // texels
    if frame.shadow_params.z > 0.0 {
        // Percentage closer soft shadows: widen the filter with the distance to the occluder.
        let search = clamp(1.6 * frame.shadow_params.z / texel, 2.0, 12.0);
        var blocker = 0.0;
        var found = 0.0;
        for (var i = 0.0; i < 6.0; i += 1.0) {
            let offset = vogel(i, 6.0, rotation) * search / size;
            let texel_pos = vec2i((uv + offset) * size);
            let d = textureLoad(shadow_map, texel_pos, index, 0);
            if d < p.z {
                blocker += d;
                found += 1.0;
            }
        }
        if found < 0.5 {
            return 1.0;
        }
        let gap = (p.z - blocker / found) * frame.shadow_range[index];
        radius = clamp(gap * frame.shadow_params.z / texel, 1.1, search);
    }
    var lit = 0.0;
    for (var i = 0.0; i < taps; i += 1.0) {
        let offset = vogel(i, taps, rotation) * radius / size;
        lit += textureSampleCompareLevel(shadow_map, shadow_sampler, uv + offset, index, p.z);
    }
    return lit / taps;
}

// 1 = sunlit. Picks the sharpest cascade that contains the point; cascades cross-fade by dither.
fn sun_shadow(world: vec3f, n: vec3f, pixel: vec2f) -> f32 {
    let noise = dither(pixel);
    let count = i32(frame.shadow_params.x);
    for (var i = 0; i < count; i += 1) {
        let p = (frame.shadow_matrix[i] * vec4f(world, 1.0)).xyz;
        let edge = max(abs(p.x), abs(p.y));
        if edge < 0.97 - 0.10 * noise && p.z < 1.0 {
            let shadow = sample_cascade(i, world, n, noise);
            let fade = smoothstep(0.82, 1.0, distance(world, frame.camera.xyz) / frame.shadow_params.w);
            return mix(shadow, 1.0, fade);
        }
    }
    return 1.0;
}

// Large soft shadows of the drifting clouds; keeps wide meadows from looking flat.
fn cloud_shadow(world: vec3f) -> f32 {
    let p = (world.xz + frame.sun_dir.xz * world.y) * 0.0042 + frame.wind.xz * frame.camera.w * 0.0011;
    let cover = textureSampleLevel(noise_map, repeat_sampler, p, 1.0).x;
    return 1.0 - 0.42 * smoothstep(0.52, 0.72, cover);
}

// --- Ambient --------------------------------------------------------------------------------

fn ambient_light(n: vec3f) -> vec3f {
    let up = smoothstep(-0.1, 1.0, n.y);
    let down = smoothstep(0.1, 1.0, -n.y);
    var c = mix(frame.ambient_side.rgb, frame.ambient_up.rgb, up);
    c = mix(c, frame.ambient_down.rgb, down);
    // Sunlit ground bounces warm light onto faces turned away from the sky.
    let away = saturate1(0.5 - 0.5 * n.y);
    return c + frame.sun_color.rgb * vec3f(0.060, 0.052, 0.040) * away;
}

fn ambient_flat() -> vec3f {
    return frame.ambient_up.rgb * 0.45 + frame.ambient_side.rgb * 0.40 + frame.ambient_down.rgb * 0.15;
}

// Depth-aware upsampling of the half resolution occlusion buffer.
fn screen_occlusion(pixel: vec2f) -> f32 {
    if !has_flag(FLAG_AMBIENT_OCCLUSION) {
        return 1.0;
    }
    let depth = linear_depth(textureLoad(depth_map, vec2i(pixel), 0));
    let size = vec2f(textureDimensions(occlusion_map));
    let p = pixel * frame.screen.zw * size - 0.5;
    let base = floor(p);
    let f = p - base;
    var sum = 0.0;
    var total = 1e-4;
    var plain = 0.0;
    for (var i = 0; i < 4; i += 1) {
        let o = vec2f(f32(i & 1), f32(i >> 1));
        let s = textureLoad(occlusion_map, clamp(vec2i(base + o), vec2i(0), vec2i(size) - 1), 0).xy;
        let bilinear = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y);
        let w = bilinear * exp(-abs(s.y - depth) / (0.02 * depth + 0.02));
        sum += s.x * w;
        total += w;
        plain += s.x * bilinear;
    }
    return mix(plain, sum / total, saturate1(total * 8.0));
}

fn reflection(direction: vec3f, roughness: f32) -> vec3f {
    return textureSampleLevel(environment_map, clamp_sampler, direction, sqrt(roughness) * ENVIRONMENT_MAX_MIP).rgb;
}

// Same, with the surroundings that are on screen in front of the sky.
fn reflection_of_scene(world: vec3f, n: vec3f, direction: vec3f, roughness: f32, pixel: vec2f) -> vec3f {
    let sky = reflection(direction, roughness);
    let sharp = 1.0 - smoothstep(0.24, 0.44, roughness);
    if !has_flag(FLAG_SURFACE_SSR) || sharp <= 0.0 {
        return sky;
    }
    let hit = trace_screen(world + n * 0.04, direction, dither(pixel));
    if hit.confidence <= 0.0 {
        return sky;
    }
    // This frame is not finished yet: take the colour from the last one.
    let clip = frame.prev_view_proj * vec4f(world + n * 0.04 + direction * hit.distance, 1.0);
    let uv = clip.xy / max(clip.w, 1e-3) * vec2f(0.5, -0.5) + 0.5;
    if clip.w <= 0.0 || any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
        return sky;
    }
    let seen = min(textureSampleLevel(previous_color, clamp_sampler, uv, 0.0).rgb, vec3f(6.0));
    return mix(sky, seen, hit.confidence * sharp);
}

// --- Point lights ---------------------------------------------------------------------------

struct LightSample {
    direction: vec3f,
    radiance: vec3f,
}

fn point_light(index: u32, world: vec3f) -> LightSample {
    let light = frame.lights[index];
    let to_light = light.position.xyz - world;
    let d2 = dot(to_light, to_light);
    let ratio = d2 / (light.position.w * light.position.w);
    let window = saturate1(1.0 - ratio * ratio);
    var out: LightSample;
    out.direction = to_light / sqrt(max(d2, 1e-4));
    out.radiance = light.color.rgb * window * window / (d2 + 0.35);
    return out;
}

// --- Aerial perspective ---------------------------------------------------------------------

fn haze_color(view_dir: vec3f) -> vec3f {
    let toward_sun = saturate1(dot(view_dir, frame.sun_dir.xyz) * 0.5 + 0.5);
    let blue = mix(frame.sky_mid.rgb, frame.sky_horizon.rgb, 0.62);
    let warm = mix(frame.sky_horizon.rgb, frame.sun_color.rgb * 0.62, 0.42);
    return mix(blue, warm, pow(toward_sun, 6.0) * 0.75);
}

// Distance haze plus a thicker layer near the sea of clouds.
fn haze_amount(world: vec3f) -> f32 {
    let to_point = world - frame.camera.xyz;
    let d = length(to_point);
    let clear = max(d - 14.0, 0.0);
    let base = 1.0 - exp(-clear * frame.fog.x);
    let depth_below = frame.fog.z + 16.0 - world.y;
    let low = (1.0 - exp(-max(depth_below, 0.0) * frame.fog.y * 1.6)) * saturate1(d * 0.02);
    return min(1.0 - (1.0 - base) * (1.0 - low), mix(frame.fog.w, 1.0, low));
}

fn apply_haze(color: vec3f, world: vec3f) -> vec3f {
    let dir = normalize(world - frame.camera.xyz);
    return mix(color, haze_color(dir), haze_amount(world));
}
