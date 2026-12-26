// Temporal anti-aliasing and upscaling: resolves jittered render-resolution frames into a history
// at output resolution. The alpha channel counts the frames accumulated in every pixel.
#include "frame.wgsl"
#include "fullscreen.wgsl"

struct Params {
    reset: f32,
}

@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var color_map: texture_2d<f32>;
@group(1) @binding(2) var history_map: texture_2d<f32>;
@group(1) @binding(3) var velocity_map: texture_2d<f32>;
@group(1) @binding(4) var depth_map: texture_depth_2d;
@group(1) @binding(5) var reactive_map: texture_2d<f32>;

// Compress highlights while averaging so single bright pixels do not flicker.
fn compress(c: vec3f) -> vec3f {
    return c / (1.0 + max(c.r, max(c.g, c.b)));
}

fn expand(c: vec3f) -> vec3f {
    return c / max(1.0 - max(c.r, max(c.g, c.b)), 1e-3);
}

fn to_ycocg(c: vec3f) -> vec3f {
    return vec3f(dot(c, vec3f(0.25, 0.5, 0.25)), 0.5 * (c.r - c.b), dot(c, vec3f(-0.25, 0.5, -0.25)));
}

fn from_ycocg(c: vec3f) -> vec3f {
    return vec3f(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z);
}

// Bicubic history fetch in five bilinear taps; plain bilinear would blur more every frame.
fn sample_history(uv: vec2f) -> vec3f {
    let size = frame.output.xy;
    let p = uv * size;
    let center = floor(p - 0.5) + 0.5;
    let f = p - center;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let t0 = (center - 1.0) / size;
    let t3 = (center + 2.0) / size;
    let t12 = (center + w2 / w12) / size;
    var c = vec4f(0.0);
    c += vec4f(textureSampleLevel(history_map, clamp_sampler, vec2f(t12.x, t0.y), 0.0).rgb, 1.0) * (w12.x * w0.y);
    c += vec4f(textureSampleLevel(history_map, clamp_sampler, vec2f(t0.x, t12.y), 0.0).rgb, 1.0) * (w0.x * w12.y);
    c += vec4f(textureSampleLevel(history_map, clamp_sampler, t12, 0.0).rgb, 1.0) * (w12.x * w12.y);
    c += vec4f(textureSampleLevel(history_map, clamp_sampler, vec2f(t3.x, t12.y), 0.0).rgb, 1.0) * (w3.x * w12.y);
    c += vec4f(textureSampleLevel(history_map, clamp_sampler, vec2f(t12.x, t3.y), 0.0).rgb, 1.0) * (w12.x * w3.y);
    return max(c.rgb / c.a, vec3f(0.0));
}

@fragment
fn fs_taa(in: FullscreenOut) -> @location(0) vec4f {
    let limit = vec2i(frame.screen.xy) - 1;
    let jitter = frame.jitter.xy;
    // Position of this output pixel in the unjittered render image.
    let p = in.uv * frame.screen.xy;
    let nearest = vec2i(floor(p + jitter));

    var sum = vec3f(0.0);
    var weight = 0.0;
    var mean = vec3f(0.0);
    var square = vec3f(0.0);
    var closest_weight = 0.0;
    var front_depth = -1.0;
    var front = nearest;
    for (var y = -1; y <= 1; y += 1) {
        for (var x = -1; x <= 1; x += 1) {
            let q = clamp(nearest + vec2i(x, y), vec2i(0), limit);
            let c = to_ycocg(compress(max(textureLoad(color_map, q, 0).rgb, vec3f(0.0))));
            let offset = vec2f(nearest + vec2i(x, y)) + 0.5 - jitter - p;
            let w = exp(-2.3 * dot(offset, offset));
            sum += c * w;
            weight += w;
            closest_weight = max(closest_weight, w);
            mean += c;
            square += c * c;
            // Motion of the closest surface keeps thin moving silhouettes anti-aliased.
            let d = textureLoad(depth_map, q, 0);
            if d > front_depth {
                front_depth = d;
                front = q;
            }
        }
    }
    let current = sum / max(weight, 1e-4);
    mean /= 9.0;
    let deviation = sqrt(max(square / 9.0 - mean * mean, vec3f(0.0)));

    var velocity = textureLoad(velocity_map, front, 0).xy;
    if front_depth <= 0.0 {
        // The sky has no geometry: reproject its direction instead.
        let clip = frame.prev_view_proj * vec4f(view_ray((vec2f(front) + 0.5) * frame.screen.zw), 0.0);
        let now = (vec2f(front) + 0.5 - jitter) * frame.screen.zw;
        velocity = select(vec2f(0.0), now - (clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5), clip.w > 1e-4);
    }
    let before = in.uv - velocity;
    let outside = any(before < vec2f(0.0)) || any(before > vec2f(1.0));
    if params.reset > 0.5 || outside {
        return vec4f(expand(from_ycocg(current)), 1.0);
    }
    var age = textureLoad(history_map, vec2i(before * frame.output.xy), 0).a;

    var history = to_ycocg(compress(sample_history(before)));
    let speed = length(velocity * frame.output.xy);
    let box = deviation * mix(1.35, 0.95, saturate1(speed * 0.08)) + 0.002;
    let delta = history - mean;
    let units = abs(delta / box);
    let outlier = max(units.x, max(units.y, units.z));
    if outlier > 1.0 {
        history = mean + delta / outlier;
        // What was just uncovered must converge again.
        age = min(age, max(16.0 / outlier, 2.0));
    }
    // When upscaling, trust the new frame only as far as it has a sample near this pixel.
    let confidence = mix(0.45, 1.0, saturate1(closest_weight));
    let steady = mix(0.045, 0.13, saturate1(speed * 0.06));
    // Sparks and flashes move without a motion vector: averaging would erase them.
    let reactive = textureSampleLevel(reactive_map, clamp_sampler, (p + jitter) * frame.screen.zw, 0.0).x;
    let fresh = max(max(steady, 1.0 / (age + 1.0)), reactive * 0.88);
    let c = mix(history, current, fresh * confidence);
    return vec4f(max(expand(from_ycocg(c)), vec3f(0.0)), min(age + confidence, 64.0));
}
