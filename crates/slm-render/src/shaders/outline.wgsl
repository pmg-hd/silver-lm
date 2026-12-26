// Inverted hull offset with nearly constant width on screen.
#ifdef OUTLINE
fn outline_offset(p: Placed, in: VertexIn) -> vec3f {
    let to_camera = frame.camera.xyz - p.world;
    let distance = length(to_camera);
    // `outline` is authored for 5 m; compensate the zoom so aiming does not thicken lines.
    let zoom = frame.projection.y / 0.52;
    let scale = clamp(distance * zoom / 5.0, 0.12, 4.5);
    // Below roughly a pixel the line would break up into dots.
    let pixel = distance / frame.projection.w;
    // Small figures get a finer line, or the ink would swallow hair and lace.
    let inked = material.params.w * 1.9 * pow(scale, 0.88);
    let thinnest = pixel * mix(0.95, 1.6, smoothstep(0.7, 2.2, inked / pixel));
    let width = max(inked, thinnest) * in.color.a;
    // Push the hull slightly away so creases do not show stray lines.
    return p.smooth_normal * width - to_camera / max(distance, 0.01) * width * 0.35;
}
#endif
