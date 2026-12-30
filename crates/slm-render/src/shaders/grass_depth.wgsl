// Depth, motion vectors and normals of grass and flowers.
#include "grass_common.wgsl"
#include "flower.wgsl"

struct GrassDepthOut {
    @invariant @builtin(position) position: vec4f,
    @location(0) clip: vec3f,
    @location(1) prev_clip: vec3f,
    @location(2) normal: vec3f,
    @location(3) world: vec3f,
    @location(4) tall: f32,
}

fn depth_out(world: vec3f, prev_world: vec3f, normal: vec3f, tall: f32) -> GrassDepthOut {
    var out: GrassDepthOut;
    out.position = frame.view_proj * vec4f(world, 1.0);
    out.clip = (frame.clean_view_proj * vec4f(world, 1.0)).xyw;
    out.prev_clip = (frame.prev_view_proj * vec4f(prev_world, 1.0)).xyw;
    // Mostly up: ambient occlusion treats the meadow as soft ground, not as thousands of walls.
    out.normal = normalize(normal * 0.25 + vec3f(0.0, 1.0, 0.0));
    out.world = world;
    out.tall = tall;
    return out;
}

@vertex
fn vs_grass_depth(@location(0) entry: u32, @builtin(vertex_index) vertex: u32) -> GrassDepthOut {
    let p = grow(entry, vertex);
    return depth_out(p.world, p.prev_world, p.normal, f32(is_tall(blades[entry & 0x3fffffu])));
}

@vertex
fn vs_flower_depth(@location(0) entry: u32, @builtin(vertex_index) vertex: u32) -> GrassDepthOut {
    let p = bloom_at(entry, vertex);
    return depth_out(p.world, p.prev_world, p.normal, 0.0);
}

struct GrassTargets {
    @location(0) velocity: vec2f,
    @location(1) normal: vec4f,
}

@fragment
fn fs_grass_depth(in: GrassDepthOut) -> GrassTargets {
    if is_hidden(in.position.xy, in.world, in.tall) {
        discard;
    }
    var out: GrassTargets;
    out.velocity = (in.clip.xy / in.clip.z - in.prev_clip.xy / in.prev_clip.z) * vec2f(0.5, -0.5);
    out.normal = vec4f(normalize(in.normal) * 0.5 + 0.5, 1.0 / 3.0);
    return out;
}
