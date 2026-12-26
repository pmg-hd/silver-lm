// Height of the lake surface and the light that falls through it. Needs frame.wgsl.

// Moving height of the surface above its calm level, without ripples. The blurred levels hold only
// waves that the coarsest mesh can follow, so the mesh and the waterline on the lens agree.
fn wave_height(p: vec2f, time: f32) -> f32 {
    let a = textureSampleLevel(water_map, repeat_sampler, p * 0.085 + vec2f(0.021, 0.013) * time, 3.5).z;
    let b = textureSampleLevel(water_map, repeat_sampler, p * 0.145 + vec2f(-0.026, 0.017) * time, 4.0).z;
    return (a - 0.4) * 0.12 + (b - 0.4) * 0.07;
}

fn water_slope(uv: vec2f) -> vec2f {
    return textureSample(water_map, surface_sampler, uv).xy * 2.0 - 1.0;
}

fn over_water(p: vec2f) -> bool {
    return frame.water.y > 0.5 && all(abs(p - frame.water_area.xy) < frame.water_area.zw);
}

// Network of light on the bottom, about 1 on average.
fn caustics(p: vec2f, depth: f32, time: f32) -> f32 {
    let lod = 1.2 + depth * 0.35;
    let a = textureSampleLevel(water_map, repeat_sampler, p * 0.29 + vec2f(0.035, 0.021) * time, lod).w;
    let b = textureSampleLevel(water_map, repeat_sampler, p * 0.23 + vec2f(-0.030, 0.026) * time + 0.41, lod).w;
    return min(a, b) * 4.0;
}

// Point on the calm surface where the sunlight that reaches `p` came in.
fn sun_entry(p: vec3f) -> vec2f {
    let l = frame.sun_dir.xyz;
    let refracted = l.xz / 1.33;
    let slant = sqrt(max(1.0 - dot(refracted, refracted), 0.2));
    return p.xz + refracted / slant * max(frame.water.x - p.y, 0.0);
}

// Tint and caustics for anything below the surface; dark wet rim right above it.
fn underwater_light(c: vec3f, p: vec3f, n: vec3f) -> vec3f {
    if !over_water(p.xz) {
        return c;
    }
    let depth = frame.water.x - p.y;
    if depth < 0.0 {
        let noise = textureSampleLevel(noise_map, repeat_sampler, p.xz * 0.4, 0.0).x;
        let wet = 1.0 - smoothstep(0.02, 0.10 + 0.16 * noise, -depth);
        return c * mix(vec3f(1.0), vec3f(0.62, 0.60, 0.58), wet);
    }
    let net = caustics(sun_entry(p), depth, frame.camera.w);
    let facing = saturate1(n.y * 0.7 + 0.45);
    let strength = facing * smoothstep(0.0, 0.35, depth) * exp(-depth * 0.10);
    let light = mix(1.0, 0.62 + pow(net, 1.6) * 0.62, strength);
    // Red light is gone after a few metres.
    let tint = exp(-depth * vec3f(0.20, 0.045, 0.035));
    return c * light * tint * mix(0.62, 1.0, exp(-depth * 3.0));
}
