// Flower heads that sit on the first blade of a clump: five petals of two triangles and a heart.
const PETALS = 5u;

struct BloomPoint {
    world: vec3f,
    prev_world: vec3f,
    normal: vec3f,
    // 0 at the heart, 1 at the petal tip.
    t: f32,
    seed: f32,
    root: vec3f,
}

fn bloom_at(entry: u32, vertex: u32) -> BloomPoint {
    let blade = unpack_blade(entry);
    let facing = vec2f(cos(blade.yaw), sin(blade.yaw));
    let push = trample_at(blade.position);
    // The stem is stiffer and longer than the blade it replaces.
    let height = blade.height * (1.05 + 0.35 * blade.seed);
    let now = arc(blade.position, height, lean_of(blade.position, facing, blade.seed, false, frame.camera.w) * 0.6 + push * 1.7, 1.0);
    let before = arc(blade.position, height, lean_of(blade.position, facing, blade.seed, false, frame.forward.w) * 0.6 + push * 1.7, 1.0);

    let distance = length(frame.camera.xyz - now.point);
    let radius = max(0.024 + 0.022 * blade.seed, 1.3 * distance / frame.projection.w);
    let up = normalize(now.tangent + vec3f(facing.x, 0.4, facing.y) * 0.45);
    let right = normalize(cross(up, vec3f(0.31, 0.2, 0.93)));
    let ahead = cross(right, up);

    // Vertices of a petal: heart, left, tip, right.
    let petal = f32(vertex / 4u);
    let corner = vertex % 4u;
    let open = 2.0 * PI / f32(PETALS);
    var angle = (petal + 0.12 * sin(petal * 5.0 + blade.seed * 40.0)) * open + blade.seed * 6.0;
    var reach = 0.0;
    if corner == 1u || corner == 3u {
        angle += select(0.46, -0.46, corner == 1u) * open;
        reach = 0.72;
    } else if corner == 2u {
        reach = 1.0;
    }
    let cup = 0.34 * reach * reach - 0.10;
    let local = (right * cos(angle) + ahead * sin(angle)) * reach + up * cup;
    var out: BloomPoint;
    out.world = now.point + local * radius;
    out.prev_world = before.point + local * radius;
    out.normal = normalize(up - (right * cos(angle) + ahead * sin(angle)) * 0.45 * reach);
    out.t = reach;
    out.seed = blade.seed;
    out.root = blade.position;
    return out;
}
