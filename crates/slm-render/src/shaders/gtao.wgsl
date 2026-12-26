// Ground truth ambient occlusion at half resolution (Jimenez et al. 2016), then a depth-aware
// blur. Output: r = visibility, g = linear depth for the upsampling in `lighting.wgsl`.
#include "frame.wgsl"
#include "fullscreen.wgsl"

@group(1) @binding(0) var depth_map: texture_depth_2d;
@group(1) @binding(1) var normal_map: texture_2d<f32>;

fn view_position(uv: vec2f, depth: f32) -> vec3f {
    let ndc = vec2f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    return vec3f(ndc * frame.projection.xy * depth, -depth);
}

fn depth_at(uv: vec2f) -> f32 {
    let size = vec2f(textureDimensions(depth_map));
    let p = clamp(vec2i(uv * size), vec2i(0), vec2i(size) - 1);
    return linear_depth(textureLoad(depth_map, p, 0));
}

const RADIUS = 1.15; // metres
const FAR = 160.0;

@fragment
fn fs_gtao(in: FullscreenOut) -> @location(0) vec4f {
    let depth = depth_at(in.uv);
    if depth > FAR {
        return vec4f(1.0, FAR, 0.0, 1.0);
    }
    let p = view_position(in.uv, depth);
    let v = normalize(-p);
    let size = vec2f(textureDimensions(normal_map));
    let packed = textureLoad(normal_map, vec2i(in.uv * size), 0);
    let n = normalize((frame.view * vec4f(packed.xyz * 2.0 - 1.0, 0.0)).xyz);

    let noise = dither(in.position.xy);
    let noise2 = fract(noise * 7.13 + 0.37);
    let aspect = vec2f(frame.screen.y * frame.screen.z, 1.0);
    let radius_uv = clamp(RADIUS / (2.0 * frame.projection.y * depth), 0.006, 0.24);
    const SLICES = 2.0;
    const STEPS = 4.0;
    var visibility = 0.0;
    for (var slice = 0.0; slice < SLICES; slice += 1.0) {
        let phi = (slice + noise) * PI / SLICES;
        let omega = vec2f(cos(phi), sin(phi));
        let direction = vec3f(omega, 0.0);
        let ortho = direction - v * dot(direction, v);
        let axis = normalize(cross(direction, v));
        let projected = n - axis * dot(n, axis);
        let weight = length(projected);
        let sign_n = sign(dot(ortho, projected));
        let gamma = sign_n * acos(clamp(dot(projected, v) / max(weight, 1e-4), -1.0, 1.0));
        var horizon = vec2f(-1.0);
        for (var side = 0; side < 2; side += 1) {
            let s = select(-1.0, 1.0, side == 1);
            for (var i = 0.0; i < STEPS; i += 1.0) {
                let k = (i + noise2 * 0.9 + 0.1) / STEPS;
                let uv = in.uv + vec2f(omega.x, -omega.y) * aspect * s * radius_uv * k * k;
                if any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) {
                    break;
                }
                let delta = view_position(uv, depth_at(uv)) - p;
                let d2 = dot(delta, delta);
                let c = dot(delta, v) * inverseSqrt(max(d2, 1e-6));
                // Occluders fade out with distance instead of ending abruptly.
                let falloff = saturate1(1.0 - d2 / (RADIUS * RADIUS));
                horizon[side] = max(horizon[side], mix(-1.0, c, falloff));
            }
        }
        let h1 = gamma + max(-acos(horizon.x) - gamma, -PI * 0.5);
        let h2 = gamma + min(acos(horizon.y) - gamma, PI * 0.5);
        let arc = (cos(gamma) + 2.0 * h1 * sin(gamma) - cos(2.0 * h1 - gamma)
            + cos(gamma) + 2.0 * h2 * sin(gamma) - cos(2.0 * h2 - gamma)) * 0.25;
        visibility += weight * arc;
    }
    visibility = saturate1(visibility / SLICES);
    // Characters keep clean colour fields: lighter occlusion.
    visibility = mix(visibility, 1.0, step(0.5, packed.w) * 0.45);
    let fade = smoothstep(FAR * 0.5, FAR, depth);
    return vec4f(mix(pow(visibility, 1.25), 1.0, fade), depth, 0.0, 1.0);
}

@group(1) @binding(2) var source: texture_2d<f32>;

fn blur(position: vec2f, axis: vec2i) -> vec4f {
    let limit = vec2i(textureDimensions(source)) - 1;
    let p = vec2i(position);
    let center = textureLoad(source, p, 0).xy;
    var sum = center.x;
    var total = 1.0;
    for (var i = -3; i <= 3; i += 1) {
        if i == 0 {
            continue;
        }
        let s = textureLoad(source, clamp(p + axis * i, vec2i(0), limit), 0).xy;
        let w = exp(-f32(i * i) * 0.16 - abs(s.y - center.y) / (0.025 * center.y + 0.02));
        sum += s.x * w;
        total += w;
    }
    return vec4f(sum / total, center.y, 0.0, 1.0);
}

@fragment
fn fs_blur_x(in: FullscreenOut) -> @location(0) vec4f {
    return blur(in.position.xy, vec2i(1, 0));
}

@fragment
fn fs_blur_y(in: FullscreenOut) -> @location(0) vec4f {
    return blur(in.position.xy, vec2i(0, 1));
}
