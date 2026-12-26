// Finds what a ray meets among the things on screen, using `depth_map`.

struct ScreenHit {
    uv: vec2f,
    distance: f32,
    confidence: f32, // 0 = nothing found
}

fn trace_screen(origin: vec3f, direction: vec3f, noise: f32) -> ScreenHit {
    let steps = select(20, 40, has_flag(FLAG_FINE));
    var travelled = 0.12 + 0.10 * noise;
    var stride = 0.16 * (0.6 + 0.8 * noise);
    let growth = select(1.32, 1.15, has_flag(FLAG_FINE));
    var last = 0.0;
    for (var i = 0; i < steps; i += 1) {
        let clip = frame.view_proj * vec4f(origin + direction * travelled, 1.0);
        if clip.w <= frame.projection.z {
            break;
        }
        let uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
        if any(uv <= vec2f(0.0)) || any(uv >= vec2f(1.0)) {
            break;
        }
        let depth = linear_depth(textureLoad(depth_map, vec2i(uv * frame.screen.xy), 0));
        if depth < clip.w {
            // Refine between the last free point and this one.
            var low = last;
            var high = travelled;
            var hit_uv = uv;
            var gap = clip.w - depth;
            for (var j = 0; j < 5; j += 1) {
                let middle = (low + high) * 0.5;
                let c = frame.view_proj * vec4f(origin + direction * middle, 1.0);
                let u = c.xy / c.w * vec2f(0.5, -0.5) + 0.5;
                let d = linear_depth(textureLoad(depth_map, vec2i(u * frame.screen.xy), 0));
                if d < c.w {
                    high = middle;
                    hit_uv = u;
                    gap = c.w - d;
                } else {
                    low = middle;
                }
            }
            if gap > 0.25 + 0.04 * travelled {
                // Passed behind something thin; keep going.
                last = travelled;
                travelled += stride;
                stride *= growth;
                continue;
            }
            let border = min(hit_uv, 1.0 - hit_uv);
            let fade = smoothstep(0.0, 0.10, border.x) * smoothstep(0.0, 0.10, border.y);
            return ScreenHit(hit_uv, high, fade);
        }
        last = travelled;
        travelled += stride;
        stride *= growth;
    }
    return ScreenHit(vec2f(0.0), 0.0, 0.0);
}
