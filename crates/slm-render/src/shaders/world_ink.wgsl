// Scenery lines use the visible surface in the prepass. The normal here is geometric
// so a vein in marble or fine relief in a normal map cannot produce a black stroke.
fn world_ink(position: vec4f, normal: vec3f, view: vec3f, lit: vec3f) -> vec3f {
    let z = position.z;
    let dz = vec2f(dpdx(z), dpdy(z));
    let distance = linear_depth(z);
    if !has_flag(FLAG_OUTLINES) || distance >= 80.0 {
        return lit;
    }
    let here = vec2i(position.xy);
    let limit = vec2i(frame.screen.xy) - 1;
    let offsets = array(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
    // One sample step per ~1000 rows. Blend adjacent widths so dynamic resolution
    // and supersampling don't change the apparent weight of the silhouette.
    let width = clamp(frame.screen.y / 970.0, 1.0, 3.0);
    let step_px = i32(floor(width));
    let scale = frame.projection.w / (max(z, 1e-6) * width);
    var contour = 0.0;
    var crease = 0.0;
    for (var i = 0u; i < 4u; i += 1u) {
        let p = clamp(here + offsets[i] * step_px, vec2i(0), limit);
        let other = textureLoad(depth_map, p, 0);
        let packed = textureLoad(geometry_normals, p, 0);
        // In reversed Z, a positive residual means the neighbour is behind the
        // projected plane. Subtract its slope so a receding floor stays clear.
        let expected = z + dot(dz, vec2f(p - here));
        let gap = (min(z, expected) - other) * scale;
        let n = packed.xyz * 2.0 - 1.0;
        let corner = smoothstep(0.14, 0.65, 1.0 - dot(n, normal));
        let grazing = smoothstep(-0.25, 0.35, dot(n - normal, view));
        // Ink only the foreground. Characters already have their own silhouette.
        let solid = packed.a < 0.5 || other == 0.0;
        contour = max(contour, select(0.0, smoothstep(1.6, 7.0, gap), solid));
        let weight = corner * (0.33 + 0.67 * grazing) * smoothstep(-2.0, 0.0, gap);
        crease = max(crease, select(0.0, weight, packed.a < 0.16 && other > 0.0));
        if fract(width) > 0.0 {
            let q = clamp(here + offsets[i] * (step_px + 1), vec2i(0), limit);
            let zq = textureLoad(depth_map, q, 0);
            let jump = (z + min(dot(dz, vec2f(q - here)), 0.0) - zq) * scale;
            let edge = smoothstep(2.0, 9.0, jump) * fract(width);
            let visible = textureLoad(geometry_normals, q, 0).a < 0.5;
            contour = max(contour, select(0.0, edge, visible));
        }
    }
    // Receding joints in a floor merge quickly. Preserve distant upright silhouettes.
    let floor_fade = smoothstep(0.72, 0.98, normal.y) * smoothstep(5.0, 18.0, distance);
    let outer = contour * 0.94 * (1.0 - smoothstep(8.0, 80.0, distance)) * (1.0 - 0.85 * floor_fade);
    let inner = crease * 0.52 * (1.0 - smoothstep(4.0, 25.0, distance)) * (1.0 - floor_fade);
    let ink = vec3f(0.022, 0.026, 0.052) * (ambient_flat() + 0.35) + min(lit, vec3f(1.0)) * 0.028;
    return mix(lit, ink, max(outer, inner));
}
