// Shape and motion of the grass, shared by its depth and colour passes.
#include "frame.wgsl"

struct Blade {
    position: vec3f,
    height: f32,
    yaw: f32,
    seed: f32,
    rank: f32, // 0..1 order in which blades disappear with distance
    kind: f32, // 0 meadow, 1 tall, +2 carries a flower
}

@group(1) @binding(0) var<storage, read> blades: array<Blade>;
@group(1) @binding(1) var trample_map: texture_2d<f32>; // xy = push, z = height of the feet
@group(1) @binding(2) var<uniform> grass: GrassParams;

struct GrassParams {
    trample: vec4f, // origin xz, 1 / size, enabled
    look: vec4f, // draw distance, density, chunk count, hidden
}

// Set per level of detail.
override SEGMENTS: u32 = 4u;
override CLUMP: u32 = 4u;
override WIDTH: f32 = 1.0;

fn hash11(x: f32) -> f32 {
    return fract(sin(x * 127.1 + 3.7) * 43758.547);
}

fn unpack_blade(entry: u32) -> Blade {
    var blade = blades[entry & 0x3fffffu];
    blade.height *= f32(entry >> 22u) / 1023.0;
    return blade;
}

fn is_tall(blade: Blade) -> bool {
    return fract(blade.kind * 0.5) > 0.25;
}

// How far the wind bends the grass, as an angle along its direction. Gusts travel downwind.
fn gust(p: vec2f, time: f32) -> f32 {
    let direction = frame.wind.xz / max(frame.wind.w, 0.05);
    let along = p - direction * time * (1.6 + frame.wind.w * 1.5);
    let broad = textureSampleLevel(noise_map, repeat_sampler, along * 0.021, 0.0).x;
    let fine = textureSampleLevel(noise_map, repeat_sampler, along * 0.083 + 0.37, 1.0).x;
    let wave = smoothstep(0.38, 0.72, broad) * 0.72 + (fine - 0.35) * 0.55;
    return max(wave, 0.0) * min(frame.wind.w, 9.0) * 0.30;
}

fn trample_at(root: vec3f) -> vec2f {
    if grass.trample.w < 0.5 {
        return vec2f(0.0);
    }
    let uv = (root.xz - grass.trample.xy) * grass.trample.z;
    let inside = step(max(abs(uv.x - 0.5), abs(uv.y - 0.5)), 0.49);
    let t = textureSampleLevel(trample_map, clamp_sampler, uv, 0.0);
    // Someone jumping over the meadow does not flatten it.
    let above = t.z - root.y;
    return t.xy * inside * (1.0 - smoothstep(0.35, 1.0, above)) * step(-1.2, above);
}

struct Curve {
    point: vec3f,
    tangent: vec3f,
}

// Circular arc of constant length that leaves the ground upright and ends bent by `lean`.
fn arc(root: vec3f, height: f32, lean: vec2f, t: f32) -> Curve {
    let angle = clamp(length(lean), 0.02, 2.1);
    let d = lean / max(length(lean), 1e-4);
    let a = angle * t;
    var out: Curve;
    let rise = sin(a) / angle;
    let reach = (1.0 - cos(a)) / angle;
    out.point = root + vec3f(d.x * reach, rise, d.y * reach) * height;
    out.tangent = vec3f(d.x * sin(a), cos(a), d.y * sin(a));
    return out;
}

fn lean_of(root: vec3f, facing: vec2f, seed: f32, tall: bool, time: f32) -> vec2f {
    let direction = frame.wind.xz / max(frame.wind.w, 0.05);
    let bend = gust(root.xz, time);
    let flutter = sin(time * (2.6 + 3.1 * seed) + seed * 61.0 + dot(root.xz, vec2f(1.3, 0.9)));
    let stiff = select(1.0, 0.72, tall) * (0.75 + 0.5 * hash11(seed * 7.3));
    var lean = facing * (0.22 + 0.55 * hash11(seed * 3.1));
    lean += direction * bend * stiff;
    lean += vec2f(-direction.y, direction.x) * flutter * (0.03 + 0.10 * bend);
    lean += direction * flutter * 0.05;
    return lean;
}

struct BladePoint {
    world: vec3f,
    prev_world: vec3f,
    normal: vec3f,
    // Along the blade 0..1, across it -1..1.
    t: f32,
    side: f32,
    seed: f32,
    root: vec3f,
}

// Blades below a pixel would sparkle; widen them instead, as painters do with distant grass.
fn blade_width(distance: f32, tall: bool) -> f32 {
    let natural = select(0.0125, 0.0165, tall) * WIDTH;
    let sparse = 1.0 / sqrt(clamp(grass.look.y, 0.2, 1.0));
    return max(natural * mix(sparse, 1.0, 0.35), 0.75 * distance / frame.projection.w);
}

fn grow(entry: u32, vertex: u32) -> BladePoint {
    let blade = unpack_blade(entry);
    let tall = is_tall(blade);
    let per_blade = 2u * SEGMENTS + 1u;
    let member = f32(vertex / per_blade);
    let step_index = vertex % per_blade;
    let t = f32(step_index / 2u) / f32(SEGMENTS);
    let side = select(f32(step_index % 2u) * 2.0 - 1.0, 0.0, step_index == per_blade - 1u);

    let seed = fract(blade.seed + member * 0.3819);
    let yaw = blade.yaw + member * 2.39996;
    let facing = vec2f(cos(yaw), sin(yaw));
    let spread = select(0.065, 0.095, tall) * step(0.5, member) * (0.5 + hash11(seed * 11.0));
    let root = blade.position + vec3f(facing.x, 0.0, facing.y) * spread;
    let height = blade.height * (1.0 - 0.38 * hash11(seed * 5.7) * step(0.5, member));
    let push = trample_at(root);
    let trodden = 1.0 - 0.35 * min(length(push), 1.0);

    let lean = lean_of(root, facing, seed, tall, frame.camera.w) * trodden + push * 1.7;
    let now = arc(root, height, lean, t);
    let before = arc(root, height, lean_of(root, facing, seed, tall, frame.forward.w) * trodden + push * 1.7, t);

    let to_camera = frame.camera.xyz - root;
    let distance = length(to_camera);
    // Half turned towards the camera: never a hairline, still not a billboard.
    let across = vec3f(-facing.y, 0.0, facing.x);
    let view_side = normalize(cross(vec3f(0.0, 1.0, 0.0), to_camera));
    let turned = view_side * select(-1.0, 1.0, dot(view_side, across) >= 0.0);
    let axis = normalize(mix(across, turned, 0.5));
    let taper = (0.72 + 0.28 * smoothstep(0.0, 0.3, t)) * (1.0 - pow(t, 2.2));
    let offset = axis * side * blade_width(distance, tall) * taper;

    var out: BladePoint;
    out.world = now.point + offset;
    out.prev_world = before.point + offset;
    var n = normalize(cross(axis, now.tangent));
    n *= select(-1.0, 1.0, dot(n, to_camera) >= 0.0);
    out.normal = normalize(n + axis * side * 0.55);
    out.t = t;
    out.side = side;
    out.seed = seed;
    out.root = root;
    return out;
}

// Tall grass between the camera and a crouching player melts away, and so does anything that
// touches the lens.
fn is_hidden(pixel: vec2f, world: vec3f, tall: f32) -> bool {
    let d = distance(world, frame.camera.xyz);
    var visible = smoothstep(0.35, 1.1, d);
    let centre = (pixel * frame.screen.zw - 0.5) * vec2f(1.0, 0.75);
    let open = grass.look.w * tall * (1.0 - smoothstep(0.16, 0.55, length(centre)));
    visible *= mix(1.0, smoothstep(2.6, 6.0, d), open * 0.92);
    return dither(pixel) >= visible;
}
