// Group 0: data every pass may read. Mirrors `FrameUniforms` in frame.rs.

struct Light {
    position: vec4f, // w = radius
    color: vec4f,
}

struct Frame {
    view: mat4x4f,
    view_proj: mat4x4f,
    inv_view_proj: mat4x4f,
    clean_view_proj: mat4x4f,
    prev_view_proj: mat4x4f,
    shadow_matrix: array<mat4x4f, 4>,
    shadow_texel: vec4f,
    shadow_range: vec4f,
    shadow_params: vec4f, // cascade count, taps, light size, fade distance
    camera: vec4f, // w = time
    forward: vec4f, // w = previous time
    projection: vec4f, // tan half fov x/y, near plane, pixels per metre at 1 m
    screen: vec4f,
    output: vec4f,
    jitter: vec4f,
    sun_dir: vec4f, // w = strength of the hero light
    sun_color: vec4f,
    sky_zenith: vec4f,
    sky_mid: vec4f,
    sky_horizon: vec4f,
    cloud_light: vec4f,
    cloud_shade: vec4f,
    ambient_up: vec4f,
    ambient_side: vec4f,
    ambient_down: vec4f,
    fog: vec4f, // density, height falloff, cloud sea height, max opacity
    wind: vec4f, // w = speed
    atmosphere: vec4f, // fracture, focus time, fade, fade to white
    water_area: vec4f, // centre, half extent
    water: vec4f, // level, present, ripples, camera inside
    flags: vec4u, // bits, frame index, light count
    lights: array<Light, 16>,
}

const FLAG_FULL_WETNESS = 1u;
const FLAG_MICRO_NORMALS = 2u;
const FLAG_TEMPORAL = 4u;
const FLAG_AMBIENT_OCCLUSION = 8u;
const FLAG_RICH = 16u;
const FLAG_WATER_SSR = 32u;
const FLAG_SURFACE_SSR = 64u;
const FLAG_FINE = 128u;
const FLAG_RELIEF = 256u;
const FLAG_OUTLINES = 512u;

const PI = 3.14159265;

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var surface_sampler: sampler; // repeat, anisotropic
@group(0) @binding(2) var clamp_sampler: sampler;
@group(0) @binding(3) var repeat_sampler: sampler;
@group(0) @binding(4) var point_sampler: sampler;
@group(0) @binding(5) var noise_map: texture_2d<f32>; // soft, billow, fine cells, ridged

@group(0) @binding(6) var water_map: texture_2d<f32>; // slope, height, caustics

fn has_flag(bit: u32) -> bool {
    return (frame.flags.x & bit) != 0u;
}

fn saturate1(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}

fn luminance(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Interleaved gradient noise; animated only when a temporal filter can average it.
fn dither(pixel: vec2f) -> f32 {
    var p = floor(pixel);
    if has_flag(FLAG_TEMPORAL) {
        p += 5.588238 * f32(frame.flags.y % 64u);
    }
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

fn linear_depth(device_depth: f32) -> f32 {
    return frame.projection.z / max(device_depth, 1e-6);
}

// World position of a pixel of the jittered image.
fn world_from_depth(uv: vec2f, device_depth: f32) -> vec3f {
    let ndc = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(device_depth, 1e-7), 1.0);
    let p = frame.inv_view_proj * ndc;
    return p.xyz / p.w;
}

// Direction through a pixel, without going through the inverse matrix (robust at infinity).
fn view_ray(uv: vec2f) -> vec3f {
    let jitter = frame.jitter.xy * frame.screen.zw;
    let ndc = vec2f((uv.x - jitter.x) * 2.0 - 1.0, 1.0 - (uv.y - jitter.y) * 2.0) * frame.projection.xy;
    let v = vec3f(ndc, -1.0);
    // The view matrix is a rotation plus translation: its transpose rotates back to world space.
    let m = mat3x3f(frame.view[0].xyz, frame.view[1].xyz, frame.view[2].xyz);
    return normalize(v * m);
}
