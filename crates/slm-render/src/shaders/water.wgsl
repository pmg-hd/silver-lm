// Surface of a lake seen from above and from below.
#include "lighting.wgsl"
#include "water_common.wgsl"

struct WaterBody {
    area: vec4f, // centre, half extent
    params: vec4f, // level, columns, rows, 1 when `ripple_map` belongs to this body
    window: vec4f, // origin of the ripple window, 1 / size, number of falls
    falls: array<vec4f, 4>, // foot of the waterfalls, width
}

@group(1) @binding(0) var<uniform> body: WaterBody;
@group(1) @binding(1) var scene_color: texture_2d<f32>;
@group(1) @binding(2) var ripple_map: texture_2d<f32>;

struct WaterOut {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) clip: vec3f,
    @location(2) prev_clip: vec3f,
}

fn ripple_at(p: vec2f) -> f32 {
    if body.params.w < 0.5 {
        return 0.0;
    }
    return textureSampleLevel(ripple_map, clamp_sampler, (p - body.window.xy) * body.window.z, 0.0).x;
}

@vertex
fn vs_water(@builtin(vertex_index) index: u32) -> WaterOut {
    let columns = u32(body.params.y);
    let quad = index / 6u;
    let corner = array<vec2u, 6>(
        vec2u(0u, 0u), vec2u(0u, 1u), vec2u(1u, 1u), vec2u(0u, 0u), vec2u(1u, 1u), vec2u(1u, 0u),
    )[index % 6u];
    let cell = vec2f(vec2u(quad % columns, quad / columns) + corner) / body.params.yz;
    let p = body.area.xy + (cell * 2.0 - 1.0) * body.area.zw;
    let height = wave_height(p, frame.camera.w) + ripple_at(p);
    var out: WaterOut;
    out.world = vec3f(p.x, body.params.x + height, p.y);
    out.position = frame.view_proj * vec4f(out.world, 1.0);
    out.clip = (frame.clean_view_proj * vec4f(out.world, 1.0)).xyw;
    out.prev_clip = (frame.prev_view_proj * vec4f(out.world, 1.0)).xyw;
    return out;
}

struct WaterTargets {
    @location(0) color: vec4f,
    @location(1) velocity: vec2f,
}

fn lake_normal(p: vec2f, dist: f32) -> vec3f {
    let time = frame.camera.w;
    var slope = water_slope(p * 0.085 + vec2f(0.021, 0.013) * time) * 0.10;
    slope += water_slope(p * 0.24 + vec2f(-0.031, 0.022) * time) * 0.13;
    slope += water_slope(p * 0.71 + vec2f(0.038, -0.052) * time) * 0.13 / (1.0 + dist * 0.05);
    slope += water_slope(p * 1.9 + vec2f(-0.09, -0.06) * time) * 0.08 / (1.0 + dist * 0.25);
    if body.params.w > 0.5 {
        let e = 1.0 / (body.window.z * f32(textureDimensions(ripple_map).x)) * 1.5;
        slope += vec2f(ripple_at(p + vec2f(e, 0.0)) - ripple_at(p - vec2f(e, 0.0)),
            ripple_at(p + vec2f(0.0, e)) - ripple_at(p - vec2f(0.0, e))) / (2.0 * e) * 1.25;
    }
    // Falling water keeps the pool beneath it boiling.
    for (var i = 0u; i < u32(body.window.w); i += 1u) {
        let d = distance(p, body.falls[i].xz) / body.falls[i].w;
        let churn = water_slope(p * 1.3 + vec2f(0.0, 0.9) * time) + water_slope(p * 1.1 - vec2f(0.7, 0.5) * time);
        slope += churn * 0.55 * (1.0 - smoothstep(0.2, 1.5, d));
    }
    return normalize(vec3f(-slope.x, 1.0, -slope.y));
}

fn scene_at(uv: vec2f) -> vec3f {
    return textureSampleLevel(scene_color, clamp_sampler, uv, 0.0).rgb;
}

fn scene_depth(uv: vec2f) -> f32 {
    return textureLoad(depth_map, vec2i(clamp(uv, vec2f(0.0), vec2f(0.9999)) * frame.screen.xy), 0);
}

// Lacy bubbles: 0 = clear water, 1 = solid foam.
fn foam_pattern(p: vec2f, amount: f32) -> f32 {
    let time = frame.camera.w;
    let warp = (textureSampleLevel(noise_map, repeat_sampler, p * 0.09 + time * 0.006, 0.0).xy - 0.5) * 0.35;
    let cells = textureSampleLevel(noise_map, repeat_sampler, p * 0.055 + warp * 0.3 + vec2f(0.004, 0.007) * time, 0.0).z;
    let fine = textureSampleLevel(noise_map, repeat_sampler, p * 0.13 - warp * 0.4 - vec2f(0.006, 0.002) * time, 0.0).z;
    let lace = max(cells, fine * 0.85);
    let level = 1.0 - amount;
    return smoothstep(level, level + 0.16, lace) * smoothstep(0.0, 0.12, amount);
}

fn scatter_light(world: vec3f, shadow: f32) -> vec3f {
    return ambient_flat() * 0.9 + frame.sun_color.rgb * (0.30 + 0.55 * shadow) * saturate1(frame.sun_dir.y + 0.2);
}

fn from_above(in: WaterOut, n: vec3f, view: vec3f, dist: f32) -> vec3f {
    let uv = in.position.xy * frame.screen.zw;
    let surface_depth = 1.0 / in.position.w;
    let straight = scene_depth(uv);
    let below = world_from_depth(uv, straight);
    let column = max(in.world.y - below.y, 0.0);

    // Refraction. Samples that belong to something in front of the water are not usable.
    let bend = (frame.view * vec4f(n.x, 0.0, n.z, 0.0)).xy * vec2f(1.0, -1.0);
    let strength = 0.16 * saturate1(column * 1.4) / (1.0 + dist * 0.16);
    var seen_uv = clamp(uv + bend * strength, vec2f(0.001), vec2f(0.999));
    var seen = scene_depth(seen_uv);
    if linear_depth(seen) < surface_depth {
        seen_uv = uv;
        seen = straight;
    }
    let bottom = world_from_depth(seen_uv, seen);
    let path = select(distance(bottom, in.world), 40.0, seen <= 0.0);
    let depth = max(in.world.y - bottom.y, 0.0);

    let shadow = sun_shadow(in.world, vec3f(0.0, 1.0, 0.0), in.position.xy) * cloud_shadow(in.world);
    let light = scatter_light(in.world, shadow);
    let clear = exp(-path * vec3f(0.36, 0.080, 0.060));
    let shallow = vec3f(0.050, 0.36, 0.36);
    let deep = vec3f(0.008, 0.115, 0.185);
    let body_color = mix(shallow, deep, 1.0 - exp(-depth * 0.42)) * light;
    var c = scene_at(seen_uv) * clear + body_color * (1.0 - exp(-path * 0.24));

    // Reflections: the sky, and the ruins around the lake where they are on screen.
    var mirror_n = normalize(mix(vec3f(0.0, 1.0, 0.0), n, 0.72));
    var r = reflect(-view, mirror_n);
    r.y = abs(r.y) + 0.01;
    r = normalize(r);
    var mirrored = reflection(r, 0.02);
    // Flat rays end in the banks and trees around the lake, which the sky probe does not contain.
    let banks = vec3f(0.17, 0.27, 0.13) * (ambient_flat() * 0.8 + frame.sun_color.rgb * 0.22);
    mirrored = mix(mirrored, banks, (1.0 - smoothstep(0.05, 0.34, r.y)) * 0.78);
    if has_flag(FLAG_WATER_SSR) {
        let hit = trace_screen(in.world, r, dither(in.position.xy));
        if hit.confidence > 0.0 {
            mirrored = mix(mirrored, min(scene_at(hit.uv), vec3f(6.0)), hit.confidence);
        }
    }
    let facing = saturate1(dot(mirror_n, view));
    // Without the real surroundings the mirror looks empty; show more of the water instead.
    let grazing = select(0.62, 0.90, has_flag(FLAG_WATER_SSR));
    let fresnel = 0.025 + grazing * pow(1.0 - facing, 4.2);
    c = mix(c, mirrored, fresnel);

    // Sun: a soft broad path plus glitter on single wavelets.
    let l = frame.sun_dir.xyz;
    let half_way = normalize(l + view);
    let ndh = saturate1(dot(n, half_way));
    let glitter_n = normalize(n + vec3f(water_slope(in.world.xz * 3.7 + frame.camera.w * 0.11).x, 0.0,
        water_slope(in.world.zx * 3.3 - frame.camera.w * 0.13).y) * 0.16);
    let sparkle = pow(saturate1(dot(glitter_n, half_way)), 1400.0) * 26.0;
    c += frame.sun_color.rgb * shadow * (pow(ndh, 220.0) * 1.6 + min(sparkle, 14.0));

    // Foam: along the shore, around everything that stands in the water, under the falls and on
    // steep ripples.
    let time = frame.camera.w;
    let swash = 0.05 * sin(time * 0.9 + dot(in.world.xz, vec2f(0.7, 0.5)));
    var foam = 1.0 - smoothstep(0.0, 0.30 + swash * 2.0, column);
    let line = smoothstep(0.55, 0.95, sin(column * 26.0 - time * 1.4 + swash * 30.0)) * (1.0 - smoothstep(0.08, 0.55, column));
    foam = foam * 0.75 + line * 0.38;
    let rip = ripple_at(in.world.xz);
    // Leave open water between the bow wave and the hands. Full white
    // foam belongs to larger impacts and the breaking shoreline.
    foam += smoothstep(0.035, 0.14, abs(rip)) * 0.39;
    for (var i = 0u; i < u32(body.window.w); i += 1u) {
        let fall = body.falls[i];
        let d = distance(in.world.xz, fall.xz) / fall.w;
        let rings = 0.5 + 0.5 * sin(d * 16.0 - time * 3.2);
        foam += (1.0 - smoothstep(0.25, 1.05, d)) * 0.95 + rings * 0.22 * (1.0 - smoothstep(0.7, 2.0, d));
    }
    let lace = foam_pattern(in.world.xz, saturate1(foam));
    let foam_light = frame.sun_color.rgb * (0.10 + 0.62 * shadow) + ambient_light(n) * 0.85;
    c = mix(c, foam_light * 0.92, lace * 0.92);
    return apply_haze(c, in.world);
}

fn from_below(in: WaterOut, n: vec3f, view: vec3f) -> vec3f {
    let uv = in.position.xy * frame.screen.zw;
    let shadow = cloud_shadow(in.world);
    let light = scatter_light(in.world, shadow);
    // Snell's window: beyond the critical angle the surface is a mirror of the deep.
    let up = saturate1(dot(-view, n));
    let window = smoothstep(0.60, 0.72, up);
    let bend = (frame.view * vec4f(n.x, 0.0, n.z, 0.0)).xy * vec2f(1.0, -1.0);
    let outside = scene_at(clamp(uv + bend * 0.22, vec2f(0.001), vec2f(0.999)));
    let mirror = reflect(-view, vec3f(-n.x, -n.y, -n.z));
    let shimmer = caustics(in.world.xz + mirror.xz * 1.2, 0.5, frame.camera.w);
    let inside = mix(vec3f(0.010, 0.13, 0.20), vec3f(0.05, 0.40, 0.44), saturate1(shimmer * 0.42)) * light;
    var c = mix(inside, outside * vec3f(0.80, 0.98, 1.0) + vec3f(0.01, 0.05, 0.06) * light, window);
    let rim = window * (1.0 - window) * 4.0;
    c += frame.sun_color.rgb * rim * 0.16;
    // The sun, broken into dancing pieces.
    let refracted = refract(-view, -n, 1.33);
    let sun = pow(saturate1(dot(refracted, frame.sun_dir.xyz)), 260.0);
    return c + frame.sun_color.rgb * min(sun * 9.0, 9.0) * shadow;
}

@fragment
fn fs_water(in: WaterOut, @builtin(front_facing) front: bool) -> WaterTargets {
    let to_camera = frame.camera.xyz - in.world;
    let dist = length(to_camera);
    let view = to_camera / dist;
    let n = lake_normal(in.world.xz, dist);
    var out: WaterTargets;
    let above = from_above(in, n, view, dist);
    let below = from_below(in, n, view);
    out.color = vec4f(select(below, above, front), 1.0);
    out.velocity = (in.clip.xy / in.clip.z - in.prev_clip.xy / in.prev_clip.z) * vec2f(0.5, -0.5);
    return out;
}
