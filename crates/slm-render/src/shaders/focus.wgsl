// Circle of confusion, shared by the depth of field pass and the composite. Needs `depth_map`.

// x = blur in [0, 1], y = 1 in front of the focus plane.
fn blur_amount(uv: vec2f, focus: f32, strength: f32) -> vec2f {
    let size = vec2f(textureDimensions(depth_map));
    let d = linear_depth(textureLoad(depth_map, clamp(vec2i(uv * size), vec2i(0), vec2i(size) - 1), 0));
    // The subject itself (about a metre deep) stays sharp.
    let away = max(abs(d - focus) - 0.55, 0.0);
    return vec2f(saturate1(away / (d + 0.4) * 1.15) * strength, step(d, focus));
}
