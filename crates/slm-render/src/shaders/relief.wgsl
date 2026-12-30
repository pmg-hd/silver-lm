// Parallax occlusion mapping on opaque world surfaces. Only change the
// material lookup. Depth, silhouettes and contacts belong to the mesh.
struct Relief {
    eye: vec3f,
    sun: vec3f,
    span: f32,
}

fn relief_rays(n: vec3f, eye: vec3f, sun: vec3f, z: f32) -> Relief {
    let nv = dot(n, eye);
    let nl = dot(n, sun);
    let distance = linear_depth(z);
    let near = 1.0 - smoothstep(4.5, 15.0, distance);
    let span = material.surface.w * near * smoothstep(0.055, 0.26, nv);
    if !has_flag(FLAG_RELIEF) || span < 0.0001 {
        return Relief();
    }
    // Project the two rays onto the actual tangent plane. Bound the offset at
    // grazing incidence to avoid dragging texels across bevels.
    let sight = (eye - n * nv) / max(nv, 0.26);
    let light = (sun - n * nl) / max(nl, 0.20);
    return Relief(sight * span, light * span * smoothstep(0.0, 0.16, nl), span);
}

fn height_at(p: vec2f, layer: i32, lod: f32) -> f32 {
    return textureSampleLevel(surface_orm, repeat_sampler, p, layer, lod).b;
}

// xy = intersection on the sheet, z = fraction of direct sunlight reaching it.
fn trace_relief(uv: vec2f, dx: vec2f, dy: vec2f, layer: i32, rays: Relief, u: vec3f, up: vec3f) -> vec3f {
    if rays.span == 0.0 {
        return vec3f(uv, 1.0);
    }
    let texels = f32(textureDimensions(surface_orm, 0).x);
    let footprint = max(length(dx), length(dy));
    let lod = max(0.0, log2(max(footprint * texels * 0.65, 1e-5)));
    var fade = 1.0 - smoothstep(2.4, 4.1, lod);
    if fade <= 0.0 {
        return vec3f(uv, 1.0);
    }
    let to_uv = transpose(mat2x3f(u, -up));
    let eye_uv = to_uv * rays.eye;
    let sun_uv = to_uv * rays.sun;
    if layer == 3 {
        // Four independent friezes. Even the longest light ray must stay
        // inside this row, including a texel of padding at the selected mip.
        let row = fract(uv.y * 4.0);
        let space = 0.25 * min(row, 1.0 - row) - exp2(lod) / texels;
        let travel = 0.5 * abs(eye_uv.y) + abs(sun_uv.y);
        fade *= saturate1(space / max(0.01, travel));
    }
    let eye = eye_uv * fade;
    let sun = sun_uv * fade;
    let fine = has_flag(FLAG_FINE);
    let span_px = length(eye) / max(footprint, 1.0 / texels);
    let steps = ceil(clamp(4.0 + span_px * 0.70, 4.0, select(10.0, 17.0, fine)));
    // Anchor the middle of the relief to the mesh. Follow the view ray from
    // the highest point down, then interpolate the first crossing.
    let step = 1.0 / steps;
    var level = 1.0;
    var gap = level - height_at(uv + eye * 0.5, layer, lod);
    for (var i = 0; i < i32(steps); i += 1) {
        level -= step;
        let next = level - height_at(uv + eye * (level - 0.5), layer, lod);
        if next <= 0.0 {
            level += step * saturate1(-next / max(gap - next, 1e-5));
            break;
        }
        gap = next;
    }
    let hit = uv + eye * (level - 0.5);
    // A short second ray tests the sunward lip of a chip. Keep indirect
    // light in the recess and soften the edge as the blocker gets farther away.
    var shadow = 0.0;
    if dot(sun, sun) > 1e-8 && level < 0.975 {
        let count = select(3, 5, fine);
        for (var i = 1; i <= count; i += 1) {
            let t = f32(i) / (f32(count) + 0.5);
            let rise = (1.0 - level) * t * t;
            let blocker = height_at(hit + sun * rise, layer, lod) - level - rise;
            shadow = max(shadow, smoothstep(0.025, 0.095 + rise * 0.17, blocker));
        }
    }
    return vec3f(hit, 1.0 - 0.84 * shadow * fade);
}
