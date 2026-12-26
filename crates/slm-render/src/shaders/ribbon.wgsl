// Sword trails, the grapple beam and projectile streaks. Strips are built in ribbons.rs.
#include "frame.wgsl"
#include "blended.wgsl"

// Mirrors `RibbonVertex` in ribbons.rs.
struct RibbonVertex {
    position: vec3f,
    kind: f32,
    uv: vec2f, // metres along, -1..1 across (trails: 0 at the hand, 1 at the tip)
    life: f32,
    level: f32,
    color: vec4f,
}

@group(1) @binding(0) var<storage, read> vertices: array<RibbonVertex>;

const TRAIL = 0u;
const BEAM = 1u;
const STRAND = 2u;
const TRACER = 3u;

struct RibbonOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) params: vec2f, // life, level
    @location(2) @interpolate(flat) color: vec3f,
    @location(3) @interpolate(flat) kind: u32,
}

@vertex
fn vs_ribbon(@builtin(vertex_index) index: u32) -> RibbonOut {
    let v = vertices[index];
    var out: RibbonOut;
    out.position = frame.view_proj * vec4f(v.position, 1.0);
    out.uv = v.uv;
    out.params = vec2f(v.life, v.level);
    out.color = v.color.rgb;
    out.kind = u32(v.kind);
    return out;
}

fn trail(uv: vec2f, life: f32, color: vec3f) -> Blended {
    let v = uv.y;
    // Streaks run along the swing; the older the trail, the more of it is torn away.
    let streaks = textureSampleLevel(noise_map, repeat_sampler, vec2f(uv.x * 0.045, v * 0.33), 0.0).x;
    let shreds = textureSampleLevel(noise_map, repeat_sampler, vec2f(uv.x * 0.11, v * 0.85 + 0.3), 0.0).w;
    let n = streaks * 0.65 + shreds * 0.45;
    let erosion = smoothstep(life * 1.05 - 0.18, life * 1.05 + 0.10, n);
    // Narrows towards the tip of the blade as it ages.
    let inner = smoothstep(life * 0.80, life * 0.80 + 0.30, v);
    let rim = 1.0 - smoothstep(0.985, 1.0, v);
    let age = (1.0 - life) * (1.0 - life);
    let shape = inner * rim * erosion;
    let edge = smoothstep(0.86, 0.965, v) * rim;
    let core = pow(v, 3.0) * (0.12 + 1.0 * smoothstep(0.36, 0.68, n));
    let peak = max(color.r, max(color.g, color.b));
    let white = vec3f(peak) * 0.75 + color * 0.6;
    let light = color * core * shape * 0.75 + white * edge * (1.15 - 0.5 * life) * smoothstep(life * 0.7, life * 0.7 + 0.25, n + 0.25);
    return blended(vec3f(0.0), 0.0, light * age);
}

@fragment
fn fs_ribbon(in: RibbonOut) -> Blended {
    let time = frame.camera.w;
    let across = abs(in.uv.y);
    let life = saturate1(in.params.x);
    let peak = max(in.color.r, max(in.color.g, in.color.b));
    switch in.kind {
        case TRAIL: {
            return trail(in.uv, life, in.color);
        }
        case BEAM: {
            let pulse = 0.72 + 0.28 * sin(in.uv.x * 5.0 - time * 26.0);
            let flow = textureSampleLevel(noise_map, repeat_sampler, vec2f(in.uv.x * 0.10 - time * 1.3, in.uv.y * 0.08), 0.0).x;
            let halo = pow(saturate1(1.0 - across), 3.0) * (0.05 + 0.12 * flow);
            let core = 1.0 - smoothstep(0.030, 0.075, across);
            let c = in.color * halo + (vec3f(peak) * 0.55 + in.color * 0.6) * core * pulse;
            return blended(vec3f(0.0), 0.0, c * in.params.y);
        }
        case STRAND: {
            let f = saturate1(1.0 - across);
            let core = smoothstep(0.52, 0.82, f);
            let c = in.color * (f * f * 0.55 + core * 0.9) + vec3f(peak) * core * 0.35;
            return blended(vec3f(0.0), 0.0, c * in.params.y);
        }
        default: {
            // Bright head, long thin tail.
            let along = 1.0 - life;
            let width = sqrt(along) * (1.0 - smoothstep(0.93, 1.0, along));
            let f = saturate1(1.0 - across / max(width, 0.02));
            let core = smoothstep(0.45, 0.8, f) * smoothstep(0.35, 0.9, along);
            let c = in.color * f * f * along + (vec3f(peak) + in.color) * core * 0.7;
            return blended(vec3f(0.0), 0.0, c);
        }
    }
}
