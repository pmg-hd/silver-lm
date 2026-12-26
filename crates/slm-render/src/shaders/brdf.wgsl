fn ggx_distribution(ndh: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 1e-7);
}

// Height-correlated Smith visibility, already divided by 4 * ndl * ndv.
fn smith_visibility(ndl: f32, ndv: f32, alpha: f32) -> f32 {
    let l = ndv * (ndl * (1.0 - alpha) + alpha);
    let v = ndl * (ndv * (1.0 - alpha) + alpha);
    return 0.5 / max(l + v, 1e-5);
}

fn schlick(f0: vec3f, cosine: f32) -> vec3f {
    let k = pow(1.0 - saturate1(cosine), 5.0);
    return f0 + (max(vec3f(1.0), f0) - f0) * k;
}

fn specular_ggx(n: vec3f, v: vec3f, l: vec3f, roughness: f32, f0: vec3f) -> vec3f {
    let h = normalize(v + l);
    let ndl = saturate1(dot(n, l));
    let ndv = max(dot(n, v), 1e-3);
    let alpha = max(roughness * roughness, 0.012);
    let d = ggx_distribution(saturate1(dot(n, h)), alpha);
    return schlick(f0, dot(v, h)) * d * smith_visibility(ndl, ndv, alpha) * ndl;
}

// Split-sum environment term without a lookup table (Karis, "Physically Based Shading on Mobile").
fn environment_brdf(f0: vec3f, roughness: f32, ndv: f32) -> vec3f {
    let c0 = vec4f(-1.0, -0.0275, -0.572, 0.022);
    let c1 = vec4f(1.0, 0.0425, 1.04, -0.04);
    let r = roughness * c0 + c1;
    let a004 = min(r.x * r.x, exp2(-9.28 * ndv)) * r.x + r.y;
    let ab = vec2f(-1.04, 1.04) * a004 + r.zw;
    return f0 * ab.x + ab.y;
}
