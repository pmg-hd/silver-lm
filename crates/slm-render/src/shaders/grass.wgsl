// Shading of grass and flowers. Depth is already resolved.
#include "lighting.wgsl"
#include "grass_common.wgsl"
#include "flower.wgsl"

struct GrassOut {
    @invariant @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) albedo: vec3f,
    // Along, across, distance to the camera / draw distance, 1 for flowers.
    @location(3) shape: vec4f,
    @location(4) root: vec3f,
}

const MEADOW_LAYER = 5;

// Colour of the meadow texture seen from afar, with the slow tone changes the ground also has.
fn meadow_tint(p: vec3f) -> vec3f {
    let ground = textureSampleLevel(surface_albedo, repeat_sampler, p.xz * 0.2, MEADOW_LAYER, 6.0).rgb;
    let broad = textureSampleLevel(noise_map, repeat_sampler, p.xz * 0.043 + p.y * 0.031, 0.0).x;
    let medium = textureSampleLevel(noise_map, repeat_sampler, p.zx * 0.19 + p.y * 0.13, 0.0).x;
    let tone = (broad - 0.5) * 0.30 + (medium - 0.5) * 0.16;
    return ground * (1.0 + tone * vec3f(1.0, 0.96, 0.82));
}

@vertex
fn vs_grass(@location(0) entry: u32, @builtin(vertex_index) vertex: u32) -> GrassOut {
    let blade = blades[entry & 0x3fffffu];
    let p = grow(entry, vertex);
    let tall = is_tall(blade);
    let far = distance(p.root, frame.camera.xyz) / grass.look.x;

    // Clumps drift between a cool and a sunny green; single blades vary a little, few are dry.
    let clump = textureSampleLevel(noise_map, repeat_sampler, p.root.xz * 0.11 + 0.3, 0.0).x;
    let hue = saturate1((clump - 0.30) * 1.9 + (p.seed - 0.5) * 0.45);
    var tint = mix(vec3f(0.74, 0.98, 0.92), vec3f(1.32, 1.12, 0.72), hue);
    tint *= 0.86 + 0.28 * hash11(p.seed * 9.1);
    let dry = step(0.955, hash11(p.seed * 17.3));
    tint = mix(tint, vec3f(1.75, 1.22, 0.95), dry * 0.6);
    var albedo = meadow_tint(p.root) * mix(tint, vec3f(1.0), smoothstep(0.35, 0.95, far) * 0.8);
    if tall {
        // The grass one can hide in is deeper, with pale seeded tips: readable from far away.
        let pale = vec3f(0.36, 0.40, 0.15) * (0.75 + 0.6 * hue);
        let seeded = step(0.45, hash11(p.seed * 23.9));
        albedo = mix(albedo * vec3f(0.56, 0.84, 0.72), pale, smoothstep(0.62, 1.0, p.t) * (0.25 + 0.55 * seeded));
    }
    // Leaning blades show their pale side: gusts read as light running over the meadow.
    let sheen = min(gust(p.root.xz, frame.camera.w), 1.0) * p.t * p.t;
    let tip = mix(vec3f(1.0), vec3f(1.22, 1.16, 0.86), p.t * p.t) * (1.0 + sheen * vec3f(0.42, 0.40, 0.52));

    var out: GrassOut;
    out.position = frame.view_proj * vec4f(p.world, 1.0);
    out.world = p.world;
    out.normal = p.normal;
    out.albedo = albedo * tip;
    // Tall grass is dense: daylight only reaches its upper half.
    out.shape = vec4f(select(p.t, p.t * p.t, tall), p.side, saturate1(far), 0.0);
    out.root = p.root;
    return out;
}

@vertex
fn vs_flower(@location(0) entry: u32, @builtin(vertex_index) vertex: u32) -> GrassOut {
    let p = bloom_at(entry, vertex);
    // White, blush, lavender and a few buttercups, in drifts rather than at random.
    let drift = textureSampleLevel(noise_map, repeat_sampler, p.root.xz * 0.06 + 0.7, 1.0).x;
    let pick = fract(drift * 2.6 + p.seed * 0.35);
    var petal = vec3f(0.86, 0.84, 0.80);
    petal = select(petal, vec3f(0.86, 0.42, 0.55), pick > 0.42);
    petal = select(petal, vec3f(0.50, 0.38, 0.88), pick > 0.68);
    petal = select(petal, vec3f(0.92, 0.70, 0.12), pick > 0.90);
    let heart = vec3f(0.95, 0.66, 0.10);

    var out: GrassOut;
    out.position = frame.view_proj * vec4f(p.world, 1.0);
    out.world = p.world;
    out.normal = p.normal;
    out.albedo = mix(heart, petal, smoothstep(0.0, 0.62, p.t));
    out.shape = vec4f(1.0, 0.0, saturate1(distance(p.root, frame.camera.xyz) / grass.look.x), 1.0);
    out.root = p.root;
    return out;
}

@fragment
fn fs_grass(in: GrassOut) -> @location(0) vec4f {
    let l = frame.sun_dir.xyz;
    let view = normalize(frame.camera.xyz - in.world);
    let flower = in.shape.w;
    let t = in.shape.x;
    let up = vec3f(0.0, 1.0, 0.0);
    // The meadow is lit like the ground it grows on; the blade only adds a hint of form.
    let n = normalize(mix(up, normalize(in.normal), mix(0.34, 0.6, flower)));
    let shadow = sun_shadow(in.world, up, in.position.xy) * cloud_shadow(in.world);
    let wrapped = saturate1((dot(n, l) + 0.2) / 1.2);
    let form = mix(wrapped, smoothstep(0.0, 0.72, wrapped), 0.5);

    // Little light reaches the roots. Far away single roots are not visible, so the average is
    // applied to the whole blade and the meadow blends with the bare ground.
    let depth = mix(0.30 + 0.80 * smoothstep(0.0, 0.85, t), 0.88, smoothstep(0.15, 0.8, in.shape.z));
    let open = mix(depth, 1.0, flower);
    let sun = frame.sun_color.rgb * shadow;
    var c = in.albedo * (sun * form * open + ambient_light(n) * open * screen_occlusion(in.position.xy));

    // Sun through the blade: strongest near the tip when looking against the light.
    let against = pow(saturate1(dot(-view, l) * 0.5 + 0.5), 5.0);
    let thin = mix(t * 0.95, 0.5, flower);
    c += in.albedo * mix(vec3f(1.10, 1.22, 0.40), vec3f(1.0), flower) * sun * (against * 0.95 + 0.10) * thin;
    // Waxy glint along the midrib.
    let half_way = normalize(l + view);
    let gloss = pow(saturate1(dot(normalize(in.normal + up * 0.4), half_way)), 26.0);
    c += sun * vec3f(0.95, 1.0, 0.78) * gloss * 0.16 * t * (1.0 - flower) * (1.0 - in.shape.z);

    for (var i = 0u; i < frame.flags.z; i += 1u) {
        c += in.albedo * point_light(i, in.world).radiance * (0.35 + 0.45 * t);
    }
    return vec4f(apply_haze(c, in.world), 1.0);
}
