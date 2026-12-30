// U crosses a lock, V follows it. The breakup and ink stay on the mesh,
// even in a moving fringe. Only the reflected band follows the light.
fn shade_locks(in: ForwardOut, px: Pixel, n: vec3f, pigment: vec3f, diffuse: vec3f, lit: f32) -> vec3f {
#ifdef SKINNED
    let along = in.tangent.xyz - n * dot(n, in.tangent.xyz);
#else
    let along = uv_frame(in.world, in.uv, n)[1];
#endif
    let strand = along * inverseSqrt(max(dot(along, along), 1e-6));
    let u = in.uv.x;
    let v = in.uv.y;
    let wet = px.wet.amount;
    // Broad facets belong to the whole wave. Short brush tips break the
    // edge of the reflection, keeping a matte gap between neighbouring locks.
    let group = sin(u * 149.0 + 3.0 * v);
    let brush = sin(u * 507.0 - 9.0 * v + group);
    let accent = sin(u * 902.0 + 7.0 * v + group);
    let detail = 1.0 - smoothstep(0.0015, 0.006, fwidth(u));
    let cut = (0.57 * brush + 0.43 * accent) * detail;
    let half_vector = normalize(vec3f(0.0, 0.85, 0.0) + 0.29 * frame.sun_dir.xyz + 0.47 * px.view);
    let tilt = dot(strand, half_vector);
    let distance = abs(tilt + 0.042 * group + 0.038 * cut);
    // Only a small part of each lock catches the sky. At a distance a pixel
    // can span many hairs, so resolve the broad lobe without the short marks.
    let aa = clamp(fwidth(tilt) * 0.56, 0.013, 0.14);
    let width = mix(0.104, 0.074, wet) + 0.025 * group + 0.045 * cut;
    let core = 1.0 - smoothstep(width-aa, width+aa, distance);
    let body = 1.0 - smoothstep(0.085, 0.29, distance);
    let broken = smoothstep(-0.9, 0.18, group + cut);
    let broadside = smoothstep(0.17, 0.68, px.ndv);
    let tips = 1.0 - smoothstep(0.62, 0.91, v);
    let strength = broadside * tips * mix(0.22, 1.0, lit) * smoothstep(0.12, 0.6, dot(along, along));
    // Saturate the turned-away edge instead of adding a white specular
    // reflection. Avoid a black silhouette on light silver and blonde hair.
    let pale = smoothstep(0.12, 0.53, luminance(pigment));
    let edge = 1.0 - smoothstep(0.13, 0.51, px.ndv);
    // Draw the shadow inside a sweep in a few tapered, discontinuous strokes.
    // Filter them away before the screen sample spans two neighbouring strokes.
    let taper = smoothstep(0.12, 0.6, v) * (1.0 - smoothstep(0.74, 0.88, v));
    let scratch = smoothstep(0.88, 1.0, brush) * smoothstep(-0.5, 0.6, group) * detail;
    let ink = (edge * 0.68 + 0.34 * scratch * taper * broadside) * mix(1.0, 0.55, pale);
    let shade = diffuse * (vec3f(1.0) - vec3f(0.88,1.0,0.78) * ink);
    let lilac = vec3f(0.044, 0.034, 0.088) * (1.0 - smoothstep(0.01, 0.18, luminance(pigment)));
    let color = mix(sqrt(max(pigment, vec3f(0.0))) * 0.51 + pigment * 0.26 + lilac, vec3f(0.46,0.48,0.54), pale);
    let marks = core * mix(0.035, 0.81, broken) + 0.060 * body;
    return shade + strength * (color * marks * mix(1.0, 1.68, wet) + 0.10 * pigment * body);
}
