// Depth, motion vectors and world normals.
#include "mesh.wgsl"

struct PrepassOut {
    @invariant @builtin(position) position: vec4f,
    @location(0) clip: vec3f,
    @location(1) prev_clip: vec3f,
    @location(2) normal: vec3f,
#ifdef DISCARD
    @location(3) world: vec3f,
    @location(4) local: vec3f,
    @location(5) uv: vec2f,
    @location(6) @interpolate(flat) instance: u32,
#endif
}

@vertex
fn vs_prepass(in: VertexIn) -> PrepassOut {
    var p = place(in);
#ifdef OUTLINE
    let push = outline_offset(p, in);
    p.world += push;
    p.prev_world += push;
#endif
    var out: PrepassOut;
    out.position = frame.view_proj * vec4f(p.world, 1.0);
    out.clip = (frame.clean_view_proj * vec4f(p.world, 1.0)).xyw;
    out.prev_clip = (frame.prev_view_proj * vec4f(p.prev_world, 1.0)).xyw;
    out.normal = p.normal;
#ifdef DISCARD
    out.world = p.world;
    out.local = in.position;
    out.uv = in.uv;
    out.instance = in.instance;
#endif
    return out;
}

struct PrepassTargets {
    @location(0) velocity: vec2f,
    @location(1) normal: vec4f,
}

@fragment
fn fs_prepass(in: PrepassOut, @builtin(front_facing) front: bool) -> PrepassTargets {
#ifdef DISCARD
    if material.params.z > 0.0 {
        let alpha = textureSample(base_map, surface_sampler, in.uv).a * material.base_color.a;
        if alpha < material.params.z {
            discard;
        }
    }
    let instance = instances[in.instance];
    if should_discard(in.position.xy, in.world, in.local, instance.fx, instance.flash.w) {
        discard;
    }
#endif
    var out: PrepassTargets;
    // UV distance travelled since the previous frame.
    let now = in.clip.xy / in.clip.z;
    let before = in.prev_clip.xy / in.prev_clip.z;
    out.velocity = (now - before) * vec2f(0.5, -0.5);
    var n = normalize(in.normal);
    n = select(-n, n, front);
#ifdef SKINNED
    // Two-bit alpha distinguishes characters, vegetation and solid scenery.
    out.normal = vec4f(n * 0.5 + 0.5, 1.0);
#else
#ifdef FOLIAGE
    out.normal = vec4f(n * 0.5 + 0.5, 1.0 / 3.0);
#else
    out.normal = vec4f(n * 0.5 + 0.5, 0.0);
#endif
#endif
    return out;
}
#include "outline.wgsl"
