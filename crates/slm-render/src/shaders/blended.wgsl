// Output of everything drawn over the finished scene.
struct Blended {
    @location(0) color: vec4f,
    @location(1) reactive: f32,
}

// Bright light also covers what is behind it, otherwise it would drown in a sunny scene.
fn blended(solid: vec3f, coverage: f32, glow: vec3f) -> Blended {
    let shine = 1.0 - exp(-max(glow.r, max(glow.g, glow.b)) * 0.34);
    let alpha = 1.0 - (1.0 - coverage) * (1.0 - shine);
    return Blended(vec4f(solid * coverage + glow, alpha), alpha);
}
