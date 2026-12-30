// The iris has its own UV disc, separate from the whites and the two
// skinned catchlights. Reflections stay inside it as the lids move.
fn iris_light(base: vec3f, uv: vec2f, dye: vec3f, lit: f32) -> vec3f {
    let p = (uv - vec2f(0.5)) / 0.492;
    let r = length(p);
    let aa = clamp(fwidth(r)*0.55, 0.02, 0.22);
    let island = 1.0 - smoothstep(0.86-aa, 0.92+aa, r);
    let arc = p.y - 0.28*p.x*p.x + 0.09*p.x;
    // A cool wedge below the lid, a broken gold crescent above the lower rim.
    let sky = smoothstep(-0.63-aa, -0.55+aa, arc) * (1.0 - smoothstep(-0.27-aa, -0.19+aa, arc));
    let crescent = smoothstep(0.42-aa, 0.54+aa, arc) * (1.0 - smoothstep(0.69-aa, 0.74+aa, r));
    let pool = smoothstep(0.33-aa, 0.47+aa, r);
    let glint = length((p - vec2f(0.50, -0.34)) * vec2f(0.84,1.2));
    let shard = 1.0 - smoothstep(0.064-aa, 0.096+aa, glint);
    let strength = mix(0.40,1.0,lit) * island;
    let cool = vec3f(0.038, 0.064, 0.13) * sky * (0.26 + 0.74 * pool);
    let warm = (dye * 0.32 + vec3f(0.24,0.14,0.058)) * crescent * pool;
    let rim = vec3f(0.009,0.005,0.016) * (1.0-island);
    return base + rim + strength * (cool + warm + vec3f(0.38,0.47,0.63) * shard);
}

// Match face_uv in tools/people/pieces/head.py. The painted base is multiplied
// by the complexion, so the two small reflected accents need a separate pass.
fn face_accents(base: vec3f, uv: vec2f, lit: f32) -> vec3f {
    let p = (uv / 0.875 - vec2f(0.5, 1.0)) * vec2f(176.0, -176.0);
    let nose = (p - vec2f(-1.6, 85.5)) / vec2f(1.0, 2.30);
    let lip = (p - vec2f(-0.1, 50.6)) / vec2f(3.1, 1.02);
    let radius = min(length(nose), length(lip));
    let aa = clamp(fwidth(radius)*0.55, 0.12, 2.0);
    let fleck = 1.0 - smoothstep(0.89-aa, 1.05+aa, radius);
    let fade = 1.0 - smoothstep(2.1, 6.0, fwidth(p.x));
    return base * (1.0 + fleck * fade * mix(0.18, 0.85, lit));
}
