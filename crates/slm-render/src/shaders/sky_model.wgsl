// Procedural anime sky: gradient, sun, cumulus banks, the Meridian and the sea of clouds.
#include "frame.wgsl"

fn noise_at(uv: vec2f, lod: f32) -> vec4f {
    return textureSampleLevel(noise_map, repeat_sampler, uv, lod);
}

fn sky_gradient(dir: vec3f) -> vec3f {
    let h = max(dir.y, 0.0);
    var c = mix(frame.sky_horizon.rgb, frame.sky_mid.rgb, smoothstep(0.0, 0.30, pow(h, 0.82)));
    c = mix(c, frame.sky_zenith.rgb, smoothstep(0.14, 0.88, h));
    let s = saturate1(dot(dir, frame.sun_dir.xyz) * 0.5 + 0.5);
    c += frame.sun_color.rgb * (pow(s, 9.0) * 0.10 + pow(s, 60.0) * 0.16);
    return c;
}

// The aether arc of the logo: thin concentric rings with ticks and beads, very high and faint.
fn meridian(dir: vec3f) -> vec3f {
    if dir.y < 0.0 {
        return vec3f(0.0);
    }
    let axis = normalize(vec3f(0.24, 0.66, 0.71));
    let side = normalize(cross(axis, vec3f(0.0, 1.0, 0.0)));
    let front = cross(side, axis);
    let c = dot(dir, axis) - 0.015;
    if abs(c) > 0.16 {
        return vec3f(0.0);
    }
    let angle = atan2(dot(dir, side), dot(dir, front)) / (2.0 * PI);
    let time = frame.camera.w;
    let fracture = frame.atmosphere.x;

    // Rings break up and shiver as the fracture grows.
    let crack = noise_at(vec2f(angle * 5.0, time * 0.013), 1.0).x;
    let shiver = (noise_at(vec2f(angle * 9.0 + time * 0.31, 0.5), 0.0).x - 0.5) * 0.045 * fracture;
    let broken = mix(1.0, smoothstep(0.30, 0.55, crack), fracture);
    let k = c + shiver;
    let width = 0.00075;
    var line = 0.0;
    line += 1.00 * smoothstep(width * 2.4, width, abs(k));
    line += 0.55 * smoothstep(width * 1.8, width * 0.7, abs(k - 0.0135));
    line += 0.75 * smoothstep(width * 1.9, width * 0.8, abs(k + 0.041));
    line += 0.35 * smoothstep(width * 1.6, width * 0.6, abs(k + 0.0475));

    // Graduation marks like a navigator's instrument.
    let tick = abs(fract(angle * 90.0) - 0.5);
    let long_tick = abs(fract(angle * 15.0) - 0.5);
    line += 0.45 * smoothstep(0.045, 0.025, tick) * step(0.0, -k) * step(-0.010, k);
    line += 0.70 * smoothstep(0.012, 0.006, long_tick) * step(0.0, -k) * step(-0.041, k);

    // Beads travelling along the inner ring.
    let slot = fract(angle * 6.0 + time * 0.0035) - 0.5;
    let bead = length(vec2f(slot * 2.0 * PI / 6.0, k + 0.041));
    line += 1.5 * smoothstep(0.0052, 0.0034, bead) + 0.5 * exp(-bead * 260.0);

    let glow = exp(-abs(k + 0.012) * 48.0) * 0.16;
    let fade = smoothstep(0.02, 0.24, dir.y) * (0.72 + 0.28 * noise_at(vec2f(angle * 2.0, 0.2), 0.0).x);
    let color = mix(vec3f(0.50, 0.80, 1.0), vec3f(1.6, 0.46, 0.34), fracture * (0.4 + 0.6 * crack));
    return color * (line * 0.34 + glow) * fade * broken * (1.0 + 1.5 * fracture);
}

struct CloudBank {
    repeats: f32,
    // Angular height of the base and typical thickness.
    base: f32,
    tallness: f32,
    drift: f32,
    offset: f32,
    lod: f32,
}

fn bank_density(uv: vec2f, elevation: f32, cluster: f32, bank: CloudBank) -> f32 {
    let n = noise_at(uv, bank.lod);
    let detail = noise_at(uv * 3.0 + 0.37, bank.lod).y;
    let shape = n.y * 0.66 + n.x * 0.26 + detail * 0.20;
    let above = (elevation - bank.base) / (bank.tallness * (0.25 + 1.25 * cluster));
    let floor_fade = smoothstep(-0.10, 0.06, elevation - bank.base);
    return (shape - 0.40 - 0.50 * max(above, 0.0)) * floor_fade - (1.0 - floor_fade) * 0.3;
}

// Returns premultiplied colour and coverage of one ring of cumulus around the horizon.
fn cloud_bank(dir: vec3f, bank: CloudBank) -> vec4f {
    let azimuth = atan2(dir.x, -dir.z) / (2.0 * PI);
    let elevation = dir.y / max(length(dir.xz), 0.05);
    if elevation > bank.base + bank.tallness * 1.7 || elevation < bank.base - 0.12 {
        return vec4f(0.0);
    }
    let time = frame.camera.w;
    let drift = time * bank.drift;
    let scale = bank.repeats / (2.0 * PI) * 1.55;
    let uv = vec2f(azimuth * bank.repeats + drift, elevation * scale + bank.offset);
    let cluster = smoothstep(0.34, 0.74, noise_at(vec2f(azimuth * 2.0 + drift * 0.6, bank.offset), 2.0).x);
    let d = bank_density(uv, elevation, cluster, bank);
    if d <= 0.0 {
        return vec4f(0.0);
    }
    // Light comes along the screen direction of the sun: neighbouring density gives volume.
    let sun_azimuth = atan2(frame.sun_dir.x, -frame.sun_dir.z) / (2.0 * PI);
    let sun_elevation = frame.sun_dir.y / max(length(frame.sun_dir.xz), 0.05);
    let toward = normalize(vec2f(sin((sun_azimuth - azimuth) * 2.0 * PI), max(sun_elevation - elevation, 0.15)));
    let step_uv = toward * vec2f(1.0, 1.55) * bank.repeats * 0.0062;
    let e_step = toward.y * 0.0062 * 2.0 * PI;
    let d1 = bank_density(uv + step_uv, elevation + e_step, cluster, bank);
    let d2 = bank_density(uv + step_uv * 2.6, elevation + e_step * 2.6, cluster, bank);
    // Smaller puffs in front of the big shape: without them a front-lit cloud is a white stain.
    let puffs = noise_at(uv * 2.0 + 0.11, bank.lod).y - noise_at(uv * 2.0 + 0.11 + step_uv * 1.6, bank.lod).y;
    let rise = saturate1((elevation - bank.base) / (bank.tallness * (0.35 + 0.85 * cluster)));
    // Sculpt the shaded underside too. At the top both sunward samples can
    // already be outside the cloud, so reserve contrast for the smaller lobes.
    let lit = 0.18 + saturate1((d - d1) * 2.8 + (d - d2) * 1.3) * 0.41 + puffs * 1.7 + rise * 0.20;
    let light = smoothstep(0.28, 0.42, lit) * 0.48 + smoothstep(0.57, 0.71, lit) * 0.52;
    let near_sun = pow(saturate1(dot(dir, frame.sun_dir.xyz)), 14.0);
    let shade = frame.cloud_shade.rgb * vec3f(0.87, 0.90, 0.98);
    var c = mix(shade, frame.cloud_light.rgb, light * (0.70 + 0.30 * rise));
    let rim = (1.0 - smoothstep(0.015, 0.082, d)) * smoothstep(0.0, 0.09, d - d1);
    c = mix(c, frame.cloud_light.rgb * 1.15, rim);
    // Against the light the body turns grey-blue and only the thin edge glows.
    let core = smoothstep(0.03, 0.20, d);
    c = mix(c, mix(frame.cloud_light.rgb, frame.cloud_shade.rgb, 0.62), near_sun * core * 0.75);
    c += frame.sun_color.rgb * near_sun * (1.0 - core) * 0.55;
    // The foot of each bank melts into the horizon haze.
    c = mix(frame.sky_horizon.rgb, c, smoothstep(-0.02, 0.20, elevation) * 0.75 + 0.25);
    let alpha = smoothstep(0.0, 0.035, d) * smoothstep(bank.base - 0.10, bank.base + 0.03, elevation);
    return vec4f(c * alpha, alpha);
}

fn over(top: vec4f, below: vec3f) -> vec3f {
    return top.rgb + below * (1.0 - top.a);
}

fn upper_sky(dir: vec3f) -> vec3f {
    var c = sky_gradient(dir);
    let time = frame.camera.w;
    c += meridian(dir);

    // Thin combed cirrus high above everything.
    if dir.y > 0.05 {
        let p = dir.xz / (dir.y + 0.16);
        let q = vec2f(p.x * 0.10 + p.y * 0.045, p.y * 0.26 - p.x * 0.08) + vec2f(time * 0.0006, 0.0);
        let wisps = noise_at(q, 0.0);
        let cover = noise_at(p * 0.05 + 0.61, 1.0).x;
        let a = smoothstep(0.52, 0.92, wisps.x * 0.72 + wisps.w * 0.34) * smoothstep(0.42, 0.70, cover);
        c = mix(c, frame.cloud_light.rgb * 0.94, a * 0.50 * smoothstep(0.05, 0.30, dir.y));
    }
    c = over(cloud_bank(dir, CloudBank(3.0, 0.10, 0.62, 0.00050, 0.17, 0.0)), c);
    c = over(cloud_bank(dir, CloudBank(6.0, 0.015, 0.25, 0.00032, 0.63, 0.0)), c);
    return c;
}

fn sun_disc(dir: vec3f) -> vec3f {
    let d = distance(dir, frame.sun_dir.xyz);
    let disc = 1.0 - smoothstep(0.026, 0.031, d);
    return frame.sun_color.rgb * (disc * 7.0 + exp(-d * 26.0) * 0.9);
}

// Height of the cloud sea in [0, 1] at a horizontal position.
fn sea_height(p: vec2f, lod: f32) -> f32 {
    let drift = frame.wind.xz * frame.camera.w * 0.00045;
    let large = noise_at(p * 0.0030 + drift, lod);
    let small = noise_at(p * 0.0112 - drift * 1.7 + 0.21, lod);
    return saturate1(large.y * 0.62 + large.x * 0.22 + small.y * 0.30 - 0.12);
}

const SEA_THICKNESS = 15.0;

// The world floats above an endless sea of clouds.
fn cloud_sea(dir: vec3f, origin: vec3f, detailed: bool) -> vec3f {
    let haze = mix(frame.sky_horizon.rgb, frame.cloud_light.rgb * 0.92, 0.35);
    let down = max(-dir.y, 0.0015);
    let top = frame.fog.z + SEA_THICKNESS * 0.5;
    let above = max(origin.y - top, 2.0);
    let t0 = above / down;
    let t1 = (above + SEA_THICKNESS) / down;
    let lod = clamp(log2(t0 * 0.0075), 0.0, 5.0);

    var t = (t0 + t1) * 0.5;
    var h = 0.5;
    if detailed && t0 < 900.0 {
        // March the height field; the first sample under the surface is the visible puff.
        let steps = 14.0;
        var before = 0.0;
        for (var i = 0.0; i <= steps; i += 1.0) {
            let k = i / steps;
            let p = origin.xz + dir.xz * mix(t0, t1, k);
            h = sea_height(p, lod);
            let gap = (1.0 - k) - h;
            if gap <= 0.0 {
                let refine = before / max(before - gap, 1e-4);
                t = mix(t0, t1, max(k - (1.0 - refine) / steps, 0.0));
                break;
            }
            before = gap;
            t = t1;
        }
    }
    let p = origin.xz + dir.xz * t;
    h = sea_height(p, lod);
    let toward = frame.sun_dir.xz / max(length(frame.sun_dir.xz), 0.05);
    let reach = 9.0 * exp2(lod);
    let slope = (h - sea_height(p + toward * reach, lod)) * 2.6 + (h - sea_height(p + toward * reach * 3.0, lod)) * 1.2;
    let lit = smoothstep(0.10, 0.95, 0.46 + slope + (h - 0.45) * 0.75);
    var c = mix(frame.cloud_shade.rgb, frame.cloud_light.rgb, lit * 0.92 + 0.04);
    c = mix(mix(frame.sky_mid.rgb, frame.cloud_shade.rgb, 0.55) * 0.92, c, smoothstep(0.16, 0.52, h));
    let far = 1.0 - exp(-t * 0.0021);
    return mix(c, haze, far);
}

fn sky_radiance(dir: vec3f, origin: vec3f, detailed: bool) -> vec3f {
    if dir.y < -0.004 {
        return cloud_sea(dir, origin, detailed);
    }
    let c = upper_sky(dir);
    let haze = mix(frame.sky_horizon.rgb, frame.cloud_light.rgb * 0.92, 0.35);
    return mix(haze, c, smoothstep(-0.004, 0.045, dir.y));
}
