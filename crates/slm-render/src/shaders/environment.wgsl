// Reflection cube: a graphic version of the sky and ground, then progressively rougher mips.
#include "sky_model.wgsl"
#include "fullscreen.wgsl"

struct Capture {
    right: vec4f,
    up: vec4f,
    forward: vec4f,
    roughness: vec4f, // x = roughness of the target mip
}

@group(1) @binding(0) var<uniform> capture: Capture;
@group(1) @binding(1) var source: texture_cube<f32>;

fn face_direction(uv: vec2f) -> vec3f {
    let p = uv * 2.0 - 1.0;
    return normalize(capture.forward.xyz + capture.right.xyz * p.x - capture.up.xyz * p.y);
}

// What polished silver sees. Polished metal looks right in illustration when it reflects clear
// shapes: a luminous sky, a crisp dark band under the horizon and a warm ground.
fn studio(dir: vec3f) -> vec3f {
    let sky = upper_sky(normalize(vec3f(dir.x, max(dir.y, 0.004), dir.z)));
    let grey = vec3f(luminance(sky));
    var c = mix(sky, grey * vec3f(0.95, 0.99, 1.08), 0.42) * 1.18;
    // Bright horizon line.
    c += frame.cloud_light.rgb * 0.55 * exp(-abs(dir.y - 0.05) * 14.0);
    let below = -dir.y;
    let slate = frame.cloud_shade.rgb * vec3f(0.33, 0.32, 0.33);
    let ground = frame.ambient_down.rgb * vec3f(1.10, 1.08, 1.08) + frame.sun_color.rgb * 0.30;
    let under = mix(slate, ground, smoothstep(0.22, 0.72, below));
    c = mix(c, under, smoothstep(-0.015, 0.045, below));
    // A soft box around the sun; the disc itself is added analytically by the shaders.
    let s = saturate1(dot(dir, frame.sun_dir.xyz));
    c += frame.sun_color.rgb * smoothstep(0.90, 0.99, s) * 0.9;
    return min(c, vec3f(6.0));
}

@fragment
fn fs_capture(in: FullscreenOut) -> @location(0) vec4f {
    return vec4f(studio(face_direction(in.uv)), 1.0);
}

@fragment
fn fs_prefilter(in: FullscreenOut) -> @location(0) vec4f {
    let n = face_direction(in.uv);
    let helper = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9);
    let tangent = normalize(cross(helper, n));
    let bitangent = cross(n, tangent);
    let a = capture.roughness.x * capture.roughness.x;
    var sum = vec3f(0.0);
    var total = 0.0;
    const COUNT = 40u;
    for (var i = 0u; i < COUNT; i += 1u) {
        let u = (f32(i) + 0.5) / f32(COUNT);
        let phi = f32(i) * 2.39996323;
        let cos_h = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
        let sin_h = sqrt(max(1.0 - cos_h * cos_h, 0.0));
        let h = tangent * (cos(phi) * sin_h) + bitangent * (sin(phi) * sin_h) + n * cos_h;
        let l = 2.0 * dot(n, h) * h - n;
        let ndl = dot(n, l);
        if ndl > 0.0 {
            sum += textureSampleLevel(source, clamp_sampler, l, 0.0).rgb * ndl;
            total += ndl;
        }
    }
    return vec4f(sum / max(total, 1e-3), 1.0);
}
