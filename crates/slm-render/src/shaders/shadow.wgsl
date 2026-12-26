// Depth-only rendering into one shadow cascade.
#include "mesh.wgsl"

struct ShadowView {
    matrix: mat4x4f,
}

@group(3) @binding(0) var<uniform> shadow_view: ShadowView;

struct ShadowOut {
    @builtin(position) position: vec4f,
#ifdef DISCARD
    @location(0) local: vec3f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) instance: u32,
#endif
}

@vertex
fn vs_shadow(in: VertexIn) -> ShadowOut {
    let p = place(in);
    var out: ShadowOut;
    out.position = shadow_view.matrix * vec4f(p.world, 1.0);
    // Casters in front of the volume are flattened onto its near plane instead of clipped.
    out.position.z = max(out.position.z, 0.0);
#ifdef DISCARD
    out.local = in.position;
    out.uv = in.uv;
    out.instance = in.instance;
#endif
    return out;
}

#ifdef DISCARD
@fragment
fn fs_shadow(in: ShadowOut) {
    if material.params.z > 0.0 {
        let alpha = textureSample(base_map, surface_sampler, in.uv).a * material.base_color.a;
        if alpha < material.params.z {
            discard;
        }
    }
    let dissolve = instances[in.instance].fx.y;
    if dissolve > 0.0 && dissolve_front(in.local, dissolve) < 0.0 {
        discard;
    }
}
#endif
