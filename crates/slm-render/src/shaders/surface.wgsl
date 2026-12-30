// Surface evaluation: textures, tileable surfaces, weathering and wetness.
#include "mesh.wgsl"
#include "lighting.wgsl"
#include "relief.wgsl"

struct Surface {
    albedo: vec3f,
    normal: vec3f,
    roughness: f32,
    metallic: f32,
    occlusion: f32,
    height: f32,
    sun_visibility: f32,
    emissive: vec3f,
}

const LAYER_FINE_STONE = 2;
const LAYER_MEADOW = 5;

struct Texels {
    albedo: vec3f,
    // Tangent-plane part of the normal, in the space the projection was made in.
    bump: vec3f,
    orm: vec4f, // occlusion, roughness, height, direct sun visibility
}

fn fetch(uv: vec2f, dx_in: vec2f, dy_in: vec2f, layer: i32, right: vec3f, up: vec3f, rays: Relief) -> Texels {
    var out: Texels;
    // Temporal accumulation resolves more detail than one frame holds: pick mips for the output.
    let sharpen = select(1.0, 0.75 * frame.screen.x * frame.output.z, has_flag(FLAG_TEMPORAL));
    let dx = dx_in * sharpen;
    let dy = dy_in * sharpen;
    // Keep the original gradients at occlusion boundaries to avoid mip flashes.
    let hit = trace_relief(uv, dx, dy, layer, rays, right, up);
    out.albedo = textureSampleGrad(surface_albedo, surface_sampler, hit.xy, layer, dx, dy).rgb;
    let n = textureSampleGrad(surface_normal, surface_sampler, hit.xy, layer, dx, dy).xy * 2.0 - 1.0;
    let slope = inverseSqrt(max(1.0 - dot(n, n), 0.12));
    out.bump = (right * n.x + up * n.y) * slope;
    out.orm = vec4f(textureSampleGrad(surface_orm, surface_sampler, hit.xy, layer, dx, dy).rgb, hit.z);
    // Reuse the fine limestone at grain scale. Keep the pores fixed to the
    // intersection and fade them out once a pixel covers several grains.
    if layer <= 3 && rays.span > 0.0 {
        let grain = 5.13;
        let width = f32(textureDimensions(surface_normal, 0).x) * grain;
        let weight = (1.0 - smoothstep(3.0, 14.0, max(length(dx), length(dy)) * width))
            * smoothstep(0.0, 0.004, rays.span);
        if weight > 0.0 {
            let p = hit.xy * grain + vec2f(0.39, 0.57);
            let d = textureSampleGrad(surface_normal, surface_sampler, p, LAYER_FINE_STONE, dx * grain, dy * grain).xy * 2.0 - 1.0;
            out.bump += (right * d.x + up * d.y) * (weight * 0.36);
        }
    }
    return out;
}

fn accumulate(sum: Texels, t: Texels, w: f32) -> Texels {
    return Texels(sum.albedo + t.albedo * w, sum.bump + t.bump * w, sum.orm + t.orm * w);
}

// `ddx` and `ddy` are the screen derivatives of `p`, taken where control flow is uniform.
fn triplanar(p: vec3f, ddx: vec3f, ddy: vec3f, n: vec3f, layer: i32, scale: f32, rays: Relief) -> Texels {
    let q = p * scale;
    let dx = ddx * scale;
    let dy = ddy * scale;
    let a = abs(n);
    var w = pow(a, vec3f(8.0));
    if !has_flag(FLAG_RICH) {
        // One projection only: a third of the texture reads for low-end hardware.
        w = vec3f(step(max(a.y, a.z), a.x), 0.0, 0.0);
        w.y = step(max(a.x, a.z), a.y) * (1.0 - w.x);
        w.z = 1.0 - w.x - w.y;
    }
    w /= w.x + w.y + w.z;
    let s = sign(n);
    var sum: Texels;
    if w.x > 0.02 {
        let k = vec2f(-s.x, -1.0);
        sum = accumulate(sum, fetch(q.zy * k, dx.zy * k, dy.zy * k, layer, vec3f(0.0, 0.0, -s.x), vec3f(0.0, 1.0, 0.0), rays), w.x);
    }
    if w.y > 0.02 {
        sum = accumulate(sum, fetch(q.xz, dx.xz, dy.xz, layer, vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, -1.0), rays), w.y);
    }
    if w.z > 0.02 {
        let k = vec2f(s.z, -1.0);
        sum = accumulate(sum, fetch(q.xy * k, dx.xy * k, dy.xy * k, layer, vec3f(s.z, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), rays), w.z);
    }
    let total = dot(w, vec3f(w > vec3f(0.02)));
    return Texels(sum.albedo / total, sum.bump / total, sum.orm / total);
}

// Unit vectors along +U and -V (image up), from screen space derivatives.
fn uv_frame(world: vec3f, uv: vec2f, n: vec3f) -> mat2x3f {
    let dp1 = dpdx(world);
    let dp2 = dpdy(world);
    let du1 = dpdx(uv);
    let du2 = dpdy(uv);
    let q1 = cross(dp2, n);
    let q2 = cross(n, dp1);
    let t = q1 * du1.x + q2 * du2.x;
    let b = q1 * du1.y + q2 * du2.y;
    let scale = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-20));
    return mat2x3f(t * scale, -b * scale);
}

// Rotation that takes unit vector `a` to `b`, applied to `v`.
fn rotate_between(a: vec3f, b: vec3f, v: vec3f) -> vec3f {
    let half_way = a + b;
    let k = 1.0 + dot(a, b);
    return v - half_way * dot(half_way, v) / max(k, 1e-3) + 2.0 * b * dot(a, v);
}

struct Wetness {
    amount: f32,
    // Water beads: coverage and slope in the surface plane.
    drops: f32,
    slope: vec3f,
}

fn bead(p: vec2f, radius: f32) -> vec3f {
    let d = length(p);
    let m = 1.0 - smoothstep(radius * 0.7, radius, d);
    return vec3f(p / max(radius, 1e-3) * m, m);
}

fn hash21(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.547);
}

// Resting beads plus drops running down in columns. `p` in metres, y up.
fn water_beads(p: vec2f, amount: f32) -> vec3f {
    let grid = p * 95.0;
    let cell = floor(grid);
    let id = hash21(cell);
    let jitter = vec2f(id, fract(id * 37.0)) * 0.4 - 0.2;
    var out = bead(fract(grid) - 0.5 + jitter, 0.30 * fract(id * 91.0) * step(1.0 - 0.75 * amount, fract(id * 13.0)));

    let column = floor(p.x * 34.0);
    let speed = 0.05 + 0.10 * hash21(vec2f(column, 3.0));
    let run = vec2f(p.x * 34.0, p.y * 9.0 + frame.camera.w * speed * 9.0 + hash21(vec2f(column, 9.0)) * 7.0);
    let run_cell = floor(run);
    let alive = step(1.0 - 0.55 * amount, hash21(run_cell + 0.5));
    var q = fract(run) - 0.5;
    q.x += sin(run.y * 3.0 + column) * 0.12;
    // Teardrop: round below, stretched above.
    let stretched = vec2f(q.x, q.y * select(3.4, 1.1, q.y > 0.0));
    out += bead(stretched, 0.33) * alive;
    return vec3f(out.xy, saturate1(out.z));
}

fn wetness_at(local: vec3f, n_local: vec3f, amount: f32) -> Wetness {
    var out: Wetness;
    out.amount = amount;
    if amount <= 0.01 || !has_flag(FLAG_FULL_WETNESS) {
        return out;
    }
    let side = abs(n_local.x) > abs(n_local.z);
    let p = select(local.xy, local.zy, side);
    let b = water_beads(p, amount) * smoothstep(0.02, 0.25, amount);
    out.drops = b.z;
    let horizontal = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), side);
    out.slope = horizontal * b.x + vec3f(0.0, b.y, 0.0);
    return out;
}

// Fine brushed scratches and pores for metal on Ultra, in bind space.
fn micro_slope(local: vec3f, n_local: vec3f) -> vec3f {
    let side = abs(n_local.x) > abs(n_local.z);
    let p = select(local.xy, local.zy, side);
    let e = 0.02;
    let uv = p * vec2f(9.0, 2.2);
    let a = textureSampleLevel(noise_map, repeat_sampler, uv, 0.0).x;
    let b = textureSampleLevel(noise_map, repeat_sampler, uv + vec2f(e, 0.0), 0.0).x;
    let c = textureSampleLevel(noise_map, repeat_sampler, uv + vec2f(0.0, e), 0.0).x;
    let horizontal = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), side);
    return horizontal * (a - b) + vec3f(0.0, (a - c) * 0.4, 0.0);
}
