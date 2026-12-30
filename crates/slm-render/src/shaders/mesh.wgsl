// Vertex side shared by every mesh pass, plus the per-pixel discard rules.
#include "frame.wgsl"

struct Material {
    base_color: vec4f,
    emissive: vec4f, // w = weathering
    params: vec4f, // metallic, roughness, alpha cutoff, outline width
    surface: vec4f, // layer, triplanar, repeats per metre, height span in UV units
    flags: vec4u, // base (0 absent, 1 standard, 2 painted eye, 3 iris disc, 4 resident face), has normal / orm, shading
}

struct Instance {
    model: mat3x4f, // rows of the world matrix
    prev_model: mat3x4f,
    fx: vec4f, // wetness, dissolve, ghost, glow
    flash: vec4f, // w = near fade
    face_forward: vec4f, // w = random value
    face_center: vec4f,
    palette: vec4u, // current, previous, can move, bits of the hero light share
}

@group(1) @binding(0) var<uniform> material: Material;
@group(1) @binding(1) var base_map: texture_2d<f32>;
@group(1) @binding(2) var normal_map: texture_2d<f32>;
@group(1) @binding(3) var orm_map: texture_2d<f32>;

@group(2) @binding(0) var<storage, read> instances: array<Instance>;
@group(2) @binding(1) var<storage, read> palettes: array<mat3x4f>;

struct VertexIn {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
#ifdef SKINNED
    @location(4) smooth_normal: vec4f,
    @location(5) tangent: vec4f,
    @location(6) joints: vec4u,
    @location(7) weights: vec4f,
#endif
    @location(8) instance: u32,
}

struct Placed {
    world: vec3f,
    prev_world: vec3f,
    normal: vec3f,
    // Along +V, w = handedness.
    tangent: vec4f,
    smooth_normal: vec3f,
}

fn skin(first: u32, joints: vec4u, weights: vec4f) -> mat3x4f {
    return palettes[first + joints.x] * weights.x
        + palettes[first + joints.y] * weights.y
        + palettes[first + joints.z] * weights.z
        + palettes[first + joints.w] * weights.w;
}

// Correct for non-uniform scale and mirroring: the cofactor matrix transforms normals.
fn transform_normal(m: mat3x4f, n: vec3f) -> vec3f {
    let a = m[0].xyz;
    let b = m[1].xyz;
    let c = m[2].xyz;
    return normalize(vec3f(dot(cross(b, c), n), dot(cross(c, a), n), dot(cross(a, b), n)));
}

fn transform_direction(m: mat3x4f, d: vec3f) -> vec3f {
    return vec3f(dot(m[0].xyz, d), dot(m[1].xyz, d), dot(m[2].xyz, d));
}

// Leaves: `loose` comes from the vertex alpha. Large slow sway plus fast flutter.
fn wind_offset(p: vec3f, loose: f32, time: f32) -> vec3f {
    let direction = frame.wind.xyz / max(frame.wind.w, 0.05);
    let strength = min(frame.wind.w, 9.0) * 0.045;
    let phase = dot(p.xz, vec2f(0.31, 0.27));
    let gust = 0.6 + 0.4 * sin(time * 0.7 + phase * 0.6);
    let sway = sin(time * 1.7 + phase) * 0.5 + 0.6;
    let flutter = sin(time * 6.3 + p.x * 4.1 + p.y * 3.7 + p.z * 4.7);
    let push = direction * sway * gust + vec3f(0.0, flutter * 0.22, 0.0) + direction.zyx * flutter * 0.18;
    return push * strength * loose * loose;
}

fn place(in: VertexIn) -> Placed {
    let instance = instances[in.instance];
    var out: Placed;
#ifdef SKINNED
    let m = skin(instance.palette.x, in.joints, in.weights);
    let previous = skin(instance.palette.y, in.joints, in.weights);
    out.tangent = vec4f(transform_direction(m, in.tangent.xyz * 2.0 - 1.0), select(1.0, -1.0, in.tangent.w > 0.5));
    out.smooth_normal = transform_normal(m, in.smooth_normal.xyz * 2.0 - 1.0);
#else
    let m = instance.model;
    let previous = instance.prev_model;
    out.tangent = vec4f(0.0);
#endif
    let local = vec4f(in.position, 1.0);
    out.world = local * m;
    out.prev_world = local * previous;
    out.normal = transform_normal(m, in.normal.xyz * 2.0 - 1.0);
#ifndef SKINNED
    out.smooth_normal = out.normal;
#endif
#ifdef FOLIAGE
    out.world += wind_offset(out.world, in.color.a, frame.camera.w);
    out.prev_world += wind_offset(out.prev_world, in.color.a, frame.forward.w);
#endif
    return out;
}

// Dissolve pattern in bind space so it sticks to the surface: 0 dissolves first.
fn dissolve_noise(local: vec3f) -> f32 {
    let a = textureSampleLevel(noise_map, repeat_sampler, local.xy * 0.9 + local.z * 0.37, 0.0);
    let b = textureSampleLevel(noise_map, repeat_sampler, local.zy * 1.3 + local.x * 0.21, 0.0);
    return saturate1((a.x * 0.45 + b.y * 0.55) * 1.35 - 0.18);
}

// Signed distance to the dissolve front; negative texels are gone.
fn dissolve_front(local: vec3f, amount: f32) -> f32 {
    return dissolve_noise(local) - (amount * 1.12 - 0.06);
}

fn should_discard(pixel: vec2f, world: vec3f, local: vec3f, fx: vec4f, near_fade: f32) -> bool {
    if fx.y > 0.0 && dissolve_front(local, fx.y) < 0.0 {
        return true;
    }
    let visible = mix(1.0, smoothstep(0.30, 0.85, distance(world, frame.camera.xyz)), near_fade);
    return dither(pixel) >= visible;
}
