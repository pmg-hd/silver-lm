// Effects made of billboards. Shapes are drawn with maths instead of textures: crisp edges at any
// distance, flat bands of light like hand drawn animation. Output is premultiplied, so glowing
// particles simply have no coverage.
#include "lighting.wgsl"
#include "blended.wgsl"

// Mirrors `GpuParticle` in effects.rs.
struct Particle {
    position: vec3f,
    size: f32,
    axis: vec3f,
    stretch: f32,
    color: vec4f,
    params: vec4f, // shape + 32 * facing, progress, rotation, pull in cm + seed
}

@group(1) @binding(0) var<storage, read> particles: array<Particle>;

const SHAPE_GLOW = 0u;
const SHAPE_SPARK = 1u;
const SHAPE_SMOKE = 2u;
const SHAPE_CHIP = 3u;
const SHAPE_STAR = 4u;
const SHAPE_RING = 5u;
const SHAPE_BLADE = 6u;
const SHAPE_DROP = 7u;
const SHAPE_BUBBLE = 8u;
const SHAPE_FOAM = 9u;
const SHAPE_BURST = 10u;
const SHAPE_MOTE = 11u;
const SHAPE_FIRE = 12u;
const SHAPE_STREAK = 13u;
const SHAPE_MIST = 14u;

struct ParticleOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    // Shape, progress, seed, distance over which it fades into the scene.
    @location(2) @interpolate(flat) params: vec4f,
    // Light on the bright and on the dark side.
    @location(3) @interpolate(flat) lit: vec3f,
    @location(4) @interpolate(flat) shade: vec3f,
    @location(5) @interpolate(flat) haze: vec4f,
    // Towards the sun in the plane of the quad.
    @location(6) @interpolate(flat) sun: vec2f,
}

@vertex
fn vs_particle(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> ParticleOut {
    let p = particles[instance];
    let corner = array<vec2f, 6>(
        vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0),
    )[index];
    let code = u32(p.params.x);
    let shape = code % 32u;
    let facing = code / 32u;
    let eye = frame.camera.xyz;
    let to_eye = eye - p.position;
    let dist = max(length(to_eye), 1e-3);
    let toward = to_eye / dist;

    var right = vec3f(frame.view[0].x, frame.view[1].x, frame.view[2].x);
    var up = vec3f(frame.view[0].y, frame.view[1].y, frame.view[2].y);
    var extent = vec2f(p.size * p.stretch, p.size);
    var dim = 1.0;
    if facing == 1u {
        let side = cross(p.axis, toward);
        right = select(right, normalize(side), dot(side, side) > 1e-6);
        up = p.axis;
        // Thinner than a pixel would flicker: widen and dim instead.
        let thinnest = 0.8 * dist / frame.projection.w;
        let width = max(p.size, thinnest);
        dim = p.size / width;
        extent = vec2f(width, max(p.size * p.stretch, width));
    } else {
        if facing == 2u {
            let helper = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(p.axis.y) > 0.9);
            right = normalize(cross(helper, p.axis));
            up = cross(p.axis, right);
        }
        let c = cos(p.params.z);
        let s = sin(p.params.z);
        let turned = right * c + up * s;
        up = up * c - right * s;
        right = turned;
    }
    var center = p.position;
    if shape == SHAPE_FOAM {
        center.y += wave_height(center.xz, frame.camera.w);
    }
    var world = center + right * corner.x * extent.x + up * corner.y * extent.y;
    // Nearer along the line of sight: same picture, but bodies and waves do not cut it.
    let pull = min(floor(p.params.w) * 0.01, dist * 0.5);
    world = eye + (world - eye) * (1.0 - pull / dist);

    var out: ParticleOut;
    out.position = frame.view_proj * vec4f(world, 1.0);
    out.uv = corner;
    out.color = p.color * dim;
    var soft = 0.0;
    if shape == SHAPE_SMOKE || shape == SHAPE_FIRE || shape == SHAPE_MIST {
        soft = min(p.size * 0.7, 0.5);
    } else if shape == SHAPE_GLOW || shape == SHAPE_BURST {
        soft = 0.12;
    }
    out.params = vec4f(f32(shape), p.params.y, fract(p.params.w), soft);
    if p.color.a > 0.0 {
        let sun = sun_shadow(center, vec3f(0.0, 1.0, 0.0), vec2f(f32(instance), 7.0)) * cloud_shadow(center);
        let ambient = ambient_flat();
        out.lit = ambient * 0.95 + frame.sun_color.rgb * 0.60 * sun;
        out.shade = ambient * 0.80 + frame.sun_color.rgb * 0.15 * sun;
    }
    out.haze = vec4f(haze_color(-toward), haze_amount(center));
    let l = frame.sun_dir.xyz;
    out.sun = vec2f(dot(l, right), dot(l, up));
    return out;
}

// x = outline and shading of a puff, y = coarse part.
fn puff_noise(uv: vec2f, seed: f32) -> vec2f {
    let offset = vec2f(seed * 7.31, seed * 3.77);
    let round = textureSampleLevel(noise_map, repeat_sampler, uv * 0.17 + offset, 1.5).x;
    let lumps = textureSampleLevel(noise_map, repeat_sampler, uv * 0.115 + offset, 2.0).y;
    let small = textureSampleLevel(noise_map, repeat_sampler, uv * 0.42 + offset.yx, 1.5).x;
    return vec2f(round * 0.45 + lumps * 0.33 + small * 0.22, round);
}

// Cartoon cloud: billowing outline, a bright and a dark side, eaten from the inside with age.
// x = coverage, y = 1 on the bright side, z = how deep inside.
fn puff(uv: vec2f, t: f32, seed: f32, sun: vec2f) -> vec3f {
    let r = length(uv);
    let n = puff_noise(uv, seed).x;
    let body = 1.0 - r * 1.05 + (n - 0.45) * 0.85;
    let level = mix(0.16, 0.86, pow(t, 1.35));
    let edge = max(fwidth(body), 0.012) * 1.6;
    let coverage = smoothstep(level, level + edge + 0.05, body) * (1.0 - smoothstep(0.82, 1.0, r));
    let toward_sun = puff_noise(uv + sun * 0.22, seed).x;
    let light = dot(uv, sun) * 0.95 + (n - toward_sun) * 3.4 + 0.16;
    return vec3f(coverage, smoothstep(-0.05, 0.07, light), saturate1((body - level) * 2.2));
}

fn star(uv: vec2f, thin: f32) -> f32 {
    let q = pow(abs(uv) + 1e-4, vec2f(thin));
    return saturate1(1.0 - (q.x + q.y));
}

@fragment
fn fs_particle(in: ParticleOut) -> Blended {
    let shape = u32(in.params.x);
    let t = in.params.y;
    let seed = in.params.z;
    let uv = in.uv;
    let r = length(uv);
    let aa = max(fwidth(r), 1e-3);
    var glow = vec3f(0.0);
    var solid = vec4f(0.0); // colour, coverage
    let out_t = 1.0 - t;

    switch shape {
        case SHAPE_GLOW: {
            let f = saturate1(1.0 - r);
            glow = in.color.rgb * f * f * f * out_t;
        }
        case SHAPE_SPARK: {
            // Head at the top, tail thinning out behind.
            let along = uv.y * 0.5 + 0.5;
            let width = along * (1.0 - smoothstep(0.88, 1.0, along));
            let body = saturate1(1.0 - abs(uv.x) / max(width, 0.02));
            glow = in.color.rgb * body * (0.3 + 0.7 * along) * sqrt(out_t);
            glow += vec3f(luminance(in.color.rgb)) * pow(body, 3.0) * along * 0.5 * out_t;
        }
        case SHAPE_SMOKE: {
            let p = puff(uv, t, seed, in.sun);
            let light = mix(in.shade, in.lit, p.y);
            solid = vec4f(in.color.rgb * light, p.x * in.color.a * (1.0 - t * t));
        }
        case SHAPE_MIST: {
            let n = puff_noise(uv, seed).x;
            let f = saturate1(1.0 - r) * (0.35 + 1.3 * n);
            let fade = smoothstep(0.0, 0.18, t) * out_t;
            solid = vec4f(in.color.rgb * mix(in.shade, in.lit, 0.75), saturate1(f * 1.5) * in.color.a * fade);
        }
        case SHAPE_FIRE: {
            let p = puff(uv, t * 0.92, seed, in.sun);
            let light = mix(in.shade, in.lit, p.y);
            // Heat retreats to the middle of the puff, then dies.
            let heat = saturate1(1.25 - t * 3.6) * (0.35 + 0.65 * p.z) + saturate1(0.42 - t) * p.z * 0.6;
            solid = vec4f(in.color.rgb * light, p.x * in.color.a * (1.0 - t * t));
            // Three flat steps: ember, flame, white hot.
            let ember = smoothstep(0.14, 0.19, heat);
            let flame = smoothstep(0.40, 0.46, heat);
            let white = smoothstep(0.72, 0.78, heat);
            var fire = mix(vec3f(0.0), vec3f(1.6, 0.20, 0.05), ember);
            fire = mix(fire, vec3f(4.6, 1.45, 0.22), flame);
            fire = mix(fire, vec3f(8.0, 5.6, 2.8), white);
            glow = fire * p.x;
        }
        case SHAPE_CHIP: {
            // Broken stone: a lopsided polygon with one lit facet.
            var inside = 1.0;
            for (var i = 0.0; i < 5.0; i += 1.0) {
                let a = (i + 0.35 * sin(seed * 40.0 + i * 2.3)) * 1.2566;
                let reach = 0.55 + 0.35 * fract(seed * 13.7 + i * 0.618);
                inside = min(inside, reach - dot(uv, vec2f(cos(a), sin(a))));
            }
            let facet = step(0.0, dot(uv, vec2f(cos(seed * 21.0), sin(seed * 21.0))) + 0.08);
            let light = mix(in.shade, in.lit, facet);
            solid = vec4f(in.color.rgb * light, smoothstep(0.0, aa * 1.5, inside) * (1.0 - smoothstep(0.75, 1.0, t)));
        }
        case SHAPE_STAR: {
            let swell = smoothstep(0.0, 0.14, t) * (1.0 - smoothstep(0.42, 1.0, t));
            let q = uv / max(swell, 0.02);
            let points = star(q, 0.36);
            let core = saturate1(1.0 - length(q) * 3.4);
            glow = in.color.rgb * (smoothstep(0.0, 0.16, points) * 0.75 + points * 1.2);
            glow += vec3f(max(in.color.r, max(in.color.g, in.color.b))) * (smoothstep(0.24, 0.40, points) * 0.8 + core * core) * 0.8;
            glow += in.color.rgb * pow(saturate1(1.0 - r), 3.0) * 0.10 * swell;
        }
        case SHAPE_RING: {
            let width = mix(0.34, 0.05, sqrt(t));
            let d = 0.94 - r;
            let band = smoothstep(-aa, aa, d) * (1.0 - smoothstep(0.0, width, d));
            glow = in.color.rgb * (band * band + 0.7 * smoothstep(-aa, aa, d) * (1.0 - smoothstep(0.0, width * 0.22, d))) * out_t;
        }
        case SHAPE_BLADE: {
            let width = 0.24 * (1.0 - uv.y * uv.y);
            let inside = width - abs(uv.x + 0.12 * uv.y * uv.y);
            let light = mix(in.shade, in.lit, step(0.0, uv.x + 0.12 * uv.y * uv.y));
            solid = vec4f(in.color.rgb * light * 1.15, smoothstep(0.0, aa * 1.5, inside) * (1.0 - smoothstep(0.7, 1.0, t)));
        }
        case SHAPE_DROP: {
            let along = uv.y * 0.5 + 0.5;
            let width = sqrt(saturate1(along)) * sqrt(saturate1(1.0 - along * along)) * 1.35;
            let inside = saturate1(1.0 - abs(uv.x) / max(width, 0.03));
            let spark = smoothstep(0.62, 0.85, inside) * smoothstep(0.35, 0.7, along);
            let coverage = smoothstep(0.0, 0.25, inside) * in.color.a * (1.0 - smoothstep(0.7, 1.0, t));
            solid = vec4f(in.color.rgb * in.lit * (0.62 + 0.55 * spark), coverage);
        }
        case SHAPE_BUBBLE: {
            let disc = 1.0 - smoothstep(0.94 - aa, 0.94 + aa, r);
            let rim = smoothstep(0.55, 0.93, r) * disc;
            let shine = 1.0 - smoothstep(0.10, 0.20 + aa, distance(uv, vec2f(-0.36, 0.40)));
            let coverage = (0.10 * disc + 0.62 * rim + 0.9 * shine) * in.color.a * smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.9, 1.0, t));
            solid = vec4f(in.color.rgb * in.lit * (0.8 + 0.8 * shine), saturate1(coverage));
        }
        case SHAPE_FOAM: {
            let width = mix(0.55, 0.16, sqrt(t));
            let wobble = (textureSampleLevel(noise_map, repeat_sampler, normalize(uv + 1e-4) * 0.11 + seed, 0.0).x - 0.5) * 0.12;
            let d = 0.90 - r + wobble;
            let band = smoothstep(0.0, 0.04, d) * (1.0 - smoothstep(width * 0.3, width, d));
            let cells = textureSampleLevel(noise_map, repeat_sampler, uv * 0.20 + seed, 0.0).z;
            let lace = smoothstep(t * 0.75, t * 0.75 + 0.2, cells + 0.12);
            solid = vec4f(in.color.rgb * in.lit, band * lace * in.color.a * out_t);
        }
        case SHAPE_BURST: {
            // Comic impact: spikes of random length around a white heart.
            let a = atan2(uv.y, uv.x) / (2.0 * PI);
            let long = textureSampleLevel(noise_map, repeat_sampler, vec2f(a * 1.0 + seed, seed * 3.1), 0.0).z;
            let short = textureSampleLevel(noise_map, repeat_sampler, vec2f(a * 2.0 - seed, seed * 1.7), 0.0).x;
            let reach = 0.22 + 0.55 * long * long + 0.35 * short;
            let f = saturate1(1.0 - r / max(reach, 0.05));
            let heart = saturate1(1.0 - r * 2.6);
            glow = in.color.rgb * (smoothstep(0.0, 0.25, f) * 0.55 + f * f) + vec3f(luminance(in.color.rgb)) * heart * heart;
            glow *= out_t * out_t * (1.0 - smoothstep(0.85, 1.0, r));
        }
        case SHAPE_MOTE: {
            let diamond = saturate1(1.0 - (abs(uv.x) + abs(uv.y)) * 1.7);
            let halo = saturate1(1.0 - r);
            let twinkle = 0.65 + 0.35 * sin(t * 30.0 + seed * 40.0);
            glow = in.color.rgb * (smoothstep(0.0, 0.3, diamond) + halo * halo * halo * 0.35) * twinkle * smoothstep(0.0, 0.08, t) * out_t;
        }
        case SHAPE_STREAK: {
            let body = saturate1(1.0 - abs(uv.x) / max(1.0 - abs(uv.y), 0.02));
            glow = in.color.rgb * body * out_t;
        }
        default: {}
    }

    var fade = 1.0;
    if in.params.w > 0.0 {
        let depth = 1.0 / in.position.w;
        let behind = linear_depth(textureLoad(depth_map, vec2i(in.position.xy), 0));
        fade = saturate1((behind - depth) / in.params.w) * smoothstep(0.15, 0.7, depth);
    }
    let c = mix(solid.rgb, in.haze.rgb, in.haze.a);
    return blended(c, solid.a * fade, glow * fade * (1.0 - in.haze.a));
}
