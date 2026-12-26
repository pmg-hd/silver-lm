// Petals, dust and specks of aether that fill the air around the route, and plankton in the lake.
// Positions are a function of the instance number and of how far the wind has blown so far.
#include "lighting.wgsl"
#include "blended.wgsl"

struct Volume {
    low: vec4f, // w = 1 under water
    high: vec4f,
}

@group(1) @binding(0) var<uniform> drift: vec4f;
@group(1) @binding(1) var<storage, read> volumes: array<Volume>;

// Mirrors MOTE_STRIDE in particles.rs.
const STRIDE = 4096u;
const PETAL = 0.0;
const DUST = 1.0;
const AETHER = 2.0;

struct MoteOut {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec3f,
    // Kind, visibility, translucency, unused.
    @location(2) params: vec3f,
}

fn hash4(i: u32) -> vec4f {
    var v = vec4u(i, i ^ 0x9E3779B9u, i * 747796405u, i + 2891336453u);
    v = v * 1664525u + 1013904223u;
    v += v.yzxy * v.wxyz;
    v ^= v >> vec4u(16u);
    v += v.yzxy * v.wxyz;
    return vec4f(v & vec4u(0xFFFFFFu)) / 16777216.0;
}

@vertex
fn vs_mote(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> MoteOut {
    let volume = volumes[instance / STRIDE];
    let h = hash4(instance);
    let k = hash4(instance + 77777u);
    let wet = volume.low.w > 0.5;
    var kind = PETAL;
    if wet || h.w > 0.40 {
        kind = DUST;
    }
    if !wet && h.w > 0.74 {
        kind = AETHER;
    }
    let time = frame.camera.w;
    let sway = sin(time * (0.5 + k.xyz) + k.zxy * 40.0);
    var travel = vec3f(0.0);
    if wet {
        travel = vec3f(0.02, 0.012, 0.015) * time + sway * 0.12;
    } else if kind == PETAL {
        travel = drift.xyz * (0.55 + 0.35 * k.x) - vec3f(0.0, 0.34 + 0.2 * k.y, 0.0) * time + sway * vec3f(0.45, 0.16, 0.45);
    } else if kind == DUST {
        travel = drift.xyz * 0.22 + sway * 0.2;
    } else {
        travel = drift.xyz * 0.10 + vec3f(0.0, 0.10 + 0.12 * k.y, 0.0) * time + sway * 0.3;
    }
    let size = volume.high.xyz - volume.low.xyz;
    let cell = fract(h.xyz + travel / size);
    let center = volume.low.xyz + cell * size;
    // Grow and shrink at the walls, where a mote jumps to the opposite side.
    let wall = min(min(cell, 1.0 - cell) * size, vec3f(1.0));
    let dist = distance(center, frame.camera.xyz);
    var visible = min(wall.x, min(wall.y, wall.z));
    visible *= smoothstep(0.9, 2.4, dist) * (1.0 - smoothstep(26.0, 40.0, dist));

    // Two halves, folded along the middle.
    let corners = array<vec2f, 6>(
        vec2f(0.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, -1.0), vec2f(1.0, 1.0), vec2f(0.0, 1.0),
    );
    let half_sign = select(1.0, -1.0, index >= 6u);
    let corner = corners[index % 6u] * vec2f(half_sign, 1.0);
    var right = vec3f(frame.view[0].x, frame.view[1].x, frame.view[2].x);
    var up = vec3f(frame.view[0].y, frame.view[1].y, frame.view[2].y);
    var out: MoteOut;
    var world = center;
    var light = 1.0;
    var radius = 0.0;
    if kind == PETAL {
        let a = time * (0.7 + 1.8 * k.x) + k.y * 6.28;
        let b = time * (0.5 + 1.1 * k.z) + k.w * 6.28;
        up = vec3f(cos(a) * cos(b), sin(b), sin(a) * cos(b));
        right = normalize(cross(up, vec3f(-sin(a), 0.35, cos(a))));
        let lift = normalize(cross(right, up));
        radius = mix(0.028, 0.052, k.z);
        let n = normalize(lift - right * half_sign * 0.45);
        world += (right * corner.x * 0.85 + lift * abs(corner.x) * 0.38 + up * corner.y - lift * corner.y * corner.y * 0.18) * radius * visible;
        light = abs(dot(n, frame.sun_dir.xyz));
        let tint = fract(k.x * 3.0 + k.y);
        out.color = select(select(vec3f(0.72, 0.60, 0.90), vec3f(0.95, 0.55, 0.68), tint < 0.72), vec3f(0.95, 0.91, 0.92), tint < 0.36);
        let sun = sun_shadow(center, vec3f(0.0, 1.0, 0.0), vec2f(f32(instance), 3.0));
        out.color *= ambient_flat() * 1.05 + frame.sun_color.rgb * sun * (0.22 + 0.42 * light);
        out.color = apply_haze(out.color, center);
    } else {
        if kind == DUST {
            radius = mix(0.006, 0.013, k.z);
            let toward = pow(saturate1(dot(normalize(center - frame.camera.xyz), frame.sun_dir.xyz) * 0.5 + 0.5), 4.0);
            let sun = sun_shadow(center, vec3f(0.0, 1.0, 0.0), vec2f(f32(instance), 3.0));
            out.color = frame.sun_color.rgb * sun * (0.10 + 0.75 * toward) + ambient_flat() * 0.05;
            if wet {
                out.color = vec3f(0.45, 0.85, 0.80) * (0.18 + 0.25 * k.w);
            }
        } else {
            radius = mix(0.010, 0.022, k.z * k.z);
            let twinkle = 0.35 + 0.65 * pow(0.5 + 0.5 * sin(time * (1.0 + 2.0 * k.w) + k.x * 50.0), 2.0);
            out.color = vec3f(0.32, 1.35, 2.7) * twinkle;
        }
        // Never thinner than a pixel; dimmer instead.
        let thinnest = 1.1 * dist / frame.projection.w;
        let drawn = max(radius, thinnest);
        out.color *= pow(radius / drawn, 1.5);
        world += (right * corner.x + up * corner.y) * drawn;
    }
    out.position = frame.view_proj * vec4f(world, 1.0);
    out.uv = corner;
    out.params = vec3f(kind, visible, light);
    if visible <= 0.0 {
        out.position = vec4f(0.0, 0.0, -1.0, 1.0);
    }
    return out;
}

@fragment
fn fs_mote(in: MoteOut) -> Blended {
    let r = length(in.uv);
    if in.params.x < 0.5 {
        // Heart shaped tip, narrow foot.
        let q = vec2f(in.uv.x * (1.25 - 0.40 * in.uv.y), in.uv.y);
        let body = 0.97 - length(q);
        let notch = length(vec2f(in.uv.x * 1.6, in.uv.y - 1.05)) - 0.26;
        let inside = min(body, notch);
        let edge = max(fwidth(inside), 1e-3);
        let coverage = smoothstep(-edge * 0.5, edge, inside);
        let vein = 0.86 + 0.14 * smoothstep(0.0, 0.5, abs(in.uv.x)) - 0.12 * smoothstep(0.1, -0.9, in.uv.y);
        return blended(in.color * vein, coverage, vec3f(0.0));
    }
    let f = saturate1(1.0 - r);
    let core = select(f * f, smoothstep(0.45, 0.75, f) + f * f * f * 0.6, in.params.x > 1.5);
    return blended(vec3f(0.0), 0.0, in.color * core * saturate1(in.params.y));
}
