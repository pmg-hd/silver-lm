// Sheets of falling water, from the lake shore to the canals of the city on the horizon.
#include "lighting.wgsl"
#include "blended.wgsl"

struct Fall {
    top: vec4f, // w = width
    bottom: vec4f, // w = random value
}

@group(1) @binding(0) var<storage, read> falls: array<Fall>;

const COLUMNS = 8u;
const ROWS = 24u;
const LAYERS = 2u;

struct FallOut {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Across -1..1, metres fallen, fraction fallen, layer.
    @location(1) sheet: vec4f,
    @location(2) @interpolate(flat) fall: u32,
}

@vertex
fn vs_waterfall(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> FallOut {
    let id = instance / LAYERS;
    let layer = f32(instance % LAYERS);
    let fall = falls[id];
    let corner = array<vec2u, 6>(
        vec2u(0u, 0u), vec2u(1u, 0u), vec2u(1u, 1u), vec2u(0u, 0u), vec2u(1u, 1u), vec2u(0u, 1u),
    )[index % 6u];
    let quad = index / 6u;
    let cell = vec2u(quad % COLUMNS, quad / COLUMNS) + corner;
    let across = f32(cell.x) / f32(COLUMNS) * 2.0 - 1.0;
    let t = f32(cell.y) / f32(ROWS);

    let drop = fall.top.xyz - fall.bottom.xyz;
    var out_dir = vec3f(-drop.x, 0.0, -drop.z);
    let run = length(out_dir);
    out_dir = select(normalize(vec3f(frame.camera.x, 0.0, frame.camera.z) - vec3f(fall.top.x, 0.0, fall.top.z)), out_dir / max(run, 1e-3), run > 0.05);
    let side = vec3f(-out_dir.z, 0.0, out_dir.x);
    // Horizontal speed is constant while the water accelerates downwards: a parabola.
    let ahead = sqrt(t);
    let width = fall.top.w * 0.5 * (1.0 + 0.22 * t);
    let bulge = (1.0 - across * across) * width * (0.10 + 0.08 * layer);
    var p = fall.top.xyz - vec3f(0.0, drop.y * t, 0.0) + out_dir * (run * ahead + bulge) + side * across * width;
    p += out_dir * layer * width * 0.05;

    var out: FallOut;
    out.position = frame.view_proj * vec4f(p, 1.0);
    out.world = p;
    out.sheet = vec4f(across, drop.y * t, t, layer);
    out.fall = id;
    return out;
}

@fragment
fn fs_waterfall(in: FallOut) -> Blended {
    let fall = falls[in.fall];
    let width = fall.top.w;
    let time = frame.camera.w;
    let layer = in.sheet.w;
    let seed = fall.bottom.w;
    // Texture coordinates follow the water: time to fall this far grows with the square root.
    let u = in.sheet.x * 0.5 * width;
    let size = max(width / 5.0, 1.0);
    let flight = sqrt(in.sheet.y / size + 0.05) * 1.1 - time * (0.62 + 0.10 * layer) / sqrt(size) * 1.3;
    let warp = textureSampleLevel(noise_map, repeat_sampler, vec2f(u * 0.05 / size, flight * 0.30) + seed, 0.0).x - 0.5;
    let coarse = textureSampleLevel(noise_map, repeat_sampler, vec2f(u * 0.13 / size + warp * 0.05 + layer * 0.37, flight * 0.13) + seed, 0.0);
    let fine = textureSampleLevel(noise_map, repeat_sampler, vec2f(u * 0.52 / size + warp * 0.03, flight * 0.17 + layer * 0.5) + seed, 0.0);
    let thin = textureSampleLevel(noise_map, repeat_sampler, vec2f(u * 1.35 / size, flight * 0.33 + layer * 0.3) + seed, 0.0);
    let threads = coarse.x * 0.40 + fine.w * 0.42 + thin.x * 0.30;

    let edge = 1.0 - smoothstep(0.55 + 0.25 * (coarse.x - 0.3), 1.0, abs(in.sheet.x));
    // Glassy at the lip, torn to white on the way down.
    let torn = smoothstep(0.0, 0.55, in.sheet.z);
    let body = mix(0.80, 0.30 + 0.66 * smoothstep(0.42, 0.66, threads), torn);
    var alpha = body * edge * (1.0 - 0.35 * layer);
    let white = smoothstep(0.50 - 0.08 * torn, 0.70, threads + 0.05 * in.sheet.z);
    // Falls that end in the void dissolve into spray.
    let ends_in_clouds = fall.bottom.y < frame.fog.z + 14.0;
    if ends_in_clouds {
        alpha *= 1.0 - smoothstep(0.30, 0.95, in.sheet.z + (coarse.y - 0.5) * 0.5);
    }
    let foot = select(smoothstep(0.86, 1.0, in.sheet.z), 0.0, ends_in_clouds);

    let light = sun_shadow(in.world, vec3f(0.0, 1.0, 0.0), in.position.xy);
    let lit = frame.sun_color.rgb * (0.16 + 0.56 * light) + ambient_flat() * 0.95;
    let water = vec3f(0.30, 0.62, 0.74);
    var c = mix(water, vec3f(0.96, 0.99, 1.0), saturate1(white + foot)) * lit;
    // Light through the thin parts.
    let view = normalize(frame.camera.xyz - in.world);
    c += frame.sun_color.rgb * pow(saturate1(dot(-view, frame.sun_dir.xyz)), 6.0) * white * 0.5;
    c = apply_haze(c, in.world);
    alpha = saturate1(alpha + foot * edge * 0.5);
    // The sheet hangs still; only half of it needs refreshing.
    return Blended(vec4f(c * alpha, alpha), alpha * 0.4);
}
