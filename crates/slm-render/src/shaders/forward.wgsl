// Opaque and hologram shading. One module per shading model, selected by SHADE_* defines.
#include "surface.wgsl"
#include "outline.wgsl"
#include "world_ink.wgsl"

struct ForwardOut {
    @invariant @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
    @location(4) local: vec3f,
    @location(5) local_normal: vec3f,
    @location(6) tangent: vec4f,
    @location(7) @interpolate(flat) instance: u32,
#ifdef SHADE_FACE
    @location(8) head: vec3f,
#endif
}

@vertex
fn vs_forward(in: VertexIn) -> ForwardOut {
    var p = place(in);
#ifdef OUTLINE
    p.world += outline_offset(p, in);
#endif
    var out: ForwardOut;
    out.position = frame.view_proj * vec4f(p.world, 1.0);
    out.world = p.world;
    out.normal = p.normal;
    out.uv = in.uv;
    out.color = in.color;
    out.local = in.position;
    out.local_normal = in.normal.xyz * 2.0 - 1.0;
    out.tangent = p.tangent;
    out.instance = in.instance;
#ifdef SHADE_FACE
#ifdef SKINNED
    // Centre of the head, carried by the bone that moves this vertex the most.
    let instance = instances[in.instance];
    out.head = vec4f(instance.face_center.xyz, 1.0) * palettes[instance.palette.x + in.joints.x];
#else
    out.head = vec4f(0.0, 0.0, 0.0, 1.0) * instances[in.instance].model;
#endif
#endif
    return out;
}

const AETHER = vec3f(0.16, 0.62, 1.0);

struct Pixel {
    view: vec3f, // towards the camera
    geometric_normal: vec3f,
    ndv: f32,
    fx: vec4f,
    wet: Wetness,
    seed: f32,
}

fn sample_base(uv: vec2f) -> vec3f {
#ifdef SHADE_FACE
    if material.flags.x == 2u || material.flags.x == 3u {
        // The temporal resolve already averages subpixel samples. Keep the pupil, limbal
        // ring and small catchlights on a finer mip until the eye is only a few pixels tall.
        let temporal = has_flag(FLAG_TEMPORAL);
        let dx = dpdx(uv);
        let dy = dpdy(uv);
        let close = 1.0 - smoothstep(0.025, 0.10, max(length(dx), length(dy)));
        let scale = frame.screen.x * frame.output.z;
        let width = mix(1.0, select(0.68, 0.36 * scale, temporal), close);
        let ink = textureSampleGrad(base_map, surface_sampler, uv, dx * width, dy * width).rgb;
        // Restore local contrast in luminance so the colour of the iris stays intact.
        let radius = 3.6 * scale;
        let soft = textureSampleGrad(base_map, surface_sampler, uv, dx * radius, dy * radius).rgb;
        let y = luminance(ink);
        let mean = luminance(soft);
        return saturate(ink * (1.0 + 0.88 * close * (y - mean) / (y + mean + 0.035)));
    }
    // The narrow lip seam and painted lid crease otherwise pick up a blurred
    // mip at portrait distance. Use the native filter for distant characters.
    let dx = dpdx(uv);
    let dy = dpdy(uv);
    let footprint = max(length(dx),length(dy));
    let bias = mix(select(0.8, 0.52, has_flag(FLAG_TEMPORAL)), 1.0, smoothstep(0.012,0.055,footprint));
    return textureSampleGrad(base_map, surface_sampler, uv, dx * bias, dy * bias).rgb;
#else
    return textureSample(base_map, surface_sampler, uv).rgb;
#endif
}

fn evaluate_surface(in: ForwardOut, front: bool, px: ptr<function, Pixel>) -> Surface {
    let instance = instances[in.instance];
    var n = normalize(in.normal);
    n = select(-n, n, front);
    let n_local = normalize(in.local_normal) * select(-1.0, 1.0, front);
    (*px).view = normalize(frame.camera.xyz - in.world);
    (*px).geometric_normal = n;
    (*px).fx = instance.fx;
    (*px).seed = instance.face_forward.w;

    var s: Surface;
    s.albedo = material.base_color.rgb * in.color.rgb;
    s.roughness = material.params.y;
    s.metallic = material.params.x;
    s.occlusion = 1.0;
    s.height = 1.0;
    s.sun_visibility = 1.0;
    s.emissive = material.emissive.rgb;
    s.normal = n;

    if material.flags.x != 0u {
        s.albedo *= sample_base(in.uv);
    }
    if material.flags.z != 0u {
        let orm = textureSample(orm_map, surface_sampler, in.uv).rgb;
        s.occlusion = orm.x;
        s.roughness *= orm.y;
        s.metallic *= orm.z;
    }
    if material.flags.y != 0u {
        let t = textureSample(normal_map, surface_sampler, in.uv).xy * 2.0 - 1.0;
#ifdef SKINNED
        let along_v = normalize(in.tangent.xyz - n * dot(n, in.tangent.xyz));
        let along_u = cross(along_v, n) * in.tangent.w;
        s.normal = normalize(n + along_u * t.x - along_v * t.y);
#else
        let axes = uv_frame(in.world, in.uv, n);
        s.normal = normalize(n + axes[0] * t.x + axes[1] * t.y);
#endif
    }

#ifdef SHADE_ENVIRONMENT
    // Static art is projected in world space so neighbouring pieces match; moving pieces keep
    // their texture attached.
    let moving = instance.palette.z != 0u;
    let position = select(in.world, in.local, moving);
    let axis = select(n, n_local, moving);
    let ddx = dpdx(position);
    let ddy = dpdy(position);
    let layer = i32(material.surface.x);
    if layer >= 0 {
        var t: Texels;
        var rays = relief_rays(n, (*px).view, frame.sun_dir.xyz, in.position.z);
        if material.surface.y > 0.5 {
            if moving {
                rays.eye = rotate_between(n, axis, rays.eye);
                rays.sun = rotate_between(n, axis, rays.sun);
            }
            t = triplanar(position, ddx, ddy, axis, layer, material.surface.z, rays);
            if moving {
                t.bump = rotate_between(axis, n, t.bump);
            }
        } else {
            let uv = in.uv * material.surface.z;
            // Recover the sign of the world-space Jacobian. Screen Y increases
            // downwards, so the UV gradients would otherwise point backwards.
            let orientation = sign(dot(cross(dpdx(in.world), dpdy(in.world)), n));
            let axes = uv_frame(in.world, uv, n) * orientation;
            t = fetch(uv, dpdx(uv), dpdy(uv), layer, axes[0], axes[1], rays);
        }
        s.albedo *= t.albedo;
        s.occlusion = t.orm.x;
        // The default material roughness (0.8) means "as authored in the texture".
        s.roughness = clamp(t.orm.y * material.params.y * 1.25, 0.05, 1.0);
        s.height = t.orm.z;
        s.sun_visibility = t.orm.w;
        s.normal = normalize(s.normal + t.bump);
    }

    // Slow variation hides the tiling and gives walls a hand painted look.
    let broad = textureSampleLevel(noise_map, repeat_sampler, position.xz * 0.043 + position.y * 0.031, 0.0);
    let medium = textureSampleLevel(noise_map, repeat_sampler, position.zx * 0.19 + position.y * 0.13, 0.0);
    let tone = (broad.x - 0.5) * 0.30 + (medium.x - 0.5) * 0.16;
    s.albedo *= 1.0 + tone * vec3f(1.0, 0.96, 0.82);

    let weathering = material.emissive.w;
    if weathering > 0.0 {
        // Rain streaks on walls.
        let side = 1.0 - abs(n.y);
        let along = select(position.x, position.z, abs(axis.x) > abs(axis.z));
        let streak = textureSampleLevel(noise_map, repeat_sampler, vec2f(along * 0.42, position.y * 0.035), 0.0).x;
        s.albedo *= 1.0 - 0.34 * weathering * side * smoothstep(0.48, 0.80, streak);
        // Moss settles on ledges, in joints and wherever water stays.
        let up = smoothstep(0.35, 0.92, s.normal.y * 0.6 + n.y * 0.4);
        let growth = broad.y * 0.55 + medium.x * 0.55 + (1.0 - s.height) * 0.42 + (1.0 - in.color.a) * 0.35;
        let moss = up * smoothstep(1.02 - 0.40 * weathering, 1.24 - 0.40 * weathering, growth);
        if moss > 0.01 {
            let m = triplanar(position, ddx, ddy, vec3f(0.02, 1.0, 0.02), LAYER_MEADOW, 0.85, Relief());
            let tint = mix(vec3f(0.78, 0.92, 0.50), vec3f(1.15, 1.10, 0.62), medium.y);
            s.albedo = mix(s.albedo, m.albedo * tint, moss * 0.92);
            s.normal = normalize(s.normal + m.bump * moss * 0.7);
            s.roughness = mix(s.roughness, 0.95, moss);
        }
    }
#endif

    let wet = wetness_at(in.local, n_local, instance.fx.x);
    (*px).wet = wet;
    if wet.drops > 0.0 {
        s.normal = normalize(s.normal + rotate_between(n_local, n, wet.slope) * 0.55);
    }
    (*px).ndv = max(dot(s.normal, (*px).view), 1e-3);
    return s;
}

// Rim from screen space depth: lights the silhouette with a constant pixel width, never creases.
fn silhouette_rim(in: ForwardOut, n: vec3f) -> f32 {
    let view_n = normalize((frame.view * vec4f(n, 0.0)).xy + vec2f(1e-4, 0.0));
    let depth = linear_depth(in.position.z);
    let reach = clamp(frame.projection.w * 0.013 / depth, 1.0, 7.0);
    let probe = vec2i(in.position.xy + view_n * vec2f(1.0, -1.0) * reach);
    let limit = vec2i(frame.screen.xy) - 1;
    let behind = linear_depth(textureLoad(depth_map, clamp(probe, vec2i(0), limit), 0));
    return smoothstep(0.10, 0.45, behind - depth);
}

// Like `silhouette_rim`, but wide enough to clear the drawn outline and softer inwards.
fn hero_edge(in: ForwardOut, n: vec3f) -> f32 {
    let view_n = normalize((frame.view * vec4f(n, 0.0)).xy + vec2f(1e-4, 0.0)) * vec2f(1.0, -1.0);
    let depth = linear_depth(in.position.z);
    // In close-ups it stays a line instead of growing into a band.
    let widest = max(frame.screen.y * 0.0075, 3.0);
    let reach = clamp(frame.projection.w * 0.026 / depth, 2.0, widest);
    let limit = vec2i(frame.screen.xy) - 1;
    var sum = 0.0;
    let start = dither(in.position.xy);
    for (var i = 0; i < 4; i += 1) {
        let probe = vec2i(in.position.xy + view_n * reach * (f32(i) + 0.5 + 0.5 * start) * 0.25);
        let behind = linear_depth(textureLoad(depth_map, clamp(probe, vec2i(0), limit), 0));
        sum += smoothstep(0.12, 0.45, behind - depth);
    }
    return smoothstep(0.0, 0.75, sum * 0.25);
}

// Light that only the heroine receives, so she reads against any background. It is built like the
// lights of a film set rather than as a glow painted on: two lamps behind her that travel with the
// camera, the strong one opposite to the sun, plus a dim one in front that models her in the shade.
// It obeys normals, colours and occlusion, which is what keeps it from looking like an error.
fn hero_light(in: ForwardOut, albedo: vec3f, n: vec3f, ndv: f32, lit: f32, occlusion: f32) -> vec3f {
    let strength = frame.sun_dir.w * bitcast<f32>(instances[in.instance].palette.w);
    if strength <= 0.0 {
        return vec3f(0.0);
    }
    let silver = vec3f(0.66, 0.88, 1.08);
    let view_n = (frame.view * vec4f(n, 0.0)).xyz;
    let sun_x = (frame.view * vec4f(frame.sun_dir.xyz, 0.0)).x;
    let level = 0.30 + 0.55 * luminance(ambient_flat());

    // Behind: a crisp line on the silhouette that melts inwards.
    let right = smoothstep(-0.10, 0.75, dot(view_n, vec3f(0.88, 0.38, -0.28)));
    let left = smoothstep(-0.10, 0.75, dot(view_n, vec3f(-0.88, 0.38, -0.28)));
    let away = smoothstep(-0.5, 0.5, sun_x);
    let lamps = right * mix(1.0, 0.45, away) + left * mix(0.45, 1.0, away);
    let line = hero_edge(in, n) * smoothstep(0.92, 0.55, ndv);
    // Lit skin of the face stays as it was drawn.
    var line_strength = 7.0;
#ifdef SHADE_FACE
    line_strength = 0.8;
#endif
    let melt = pow(1.0 - saturate1(ndv), 3.0) * 0.40;
    let tint = mix(vec3f(0.58), sqrt(max(albedo, vec3f(0.0))), 0.45);
    var c = silver * tint * (line * line_strength + melt) * lamps * level * mix(0.55, 1.0, occlusion);

    // In front: soft form where the sun does not reach.
    let form = smoothstep(0.30, 0.95, dot(view_n, vec3f(-0.42, 0.60, 0.68)) * 0.5 + 0.5);
    c += albedo * silver * form * level * 0.42 * (1.0 - lit) * occlusion;
    return c * strength;
}

// --- Cel shaded characters ------------------------------------------------------------------

struct CelStyle {
    shadow_tint: vec3f,
    // Saturated band where light turns into shadow.
    terminator: vec3f,
    softness: f32,
    // Half-lambert value where shadow starts.
    edge: f32,
    // How much of the colour of the sky the shade takes; the rest is neutral light.
    sky_color: f32,
}

fn cel_light(albedo: vec3f, n: vec3f, facing: f32, shadow: f32, occlusion: f32, style: CelStyle) -> vec3f {
    let form = smoothstep(style.edge - style.softness, style.edge + style.softness, facing);
    let cast_shadow = smoothstep(0.15, 0.75, shadow);
    let lit = min(form, cast_shadow);
    let sky = ambient_flat();
    let bright = frame.sun_color.rgb * 0.52 + sky * 0.62;
    // The shade keeps some form: brighter towards the sky, darker underneath.
    let skylight = 0.90 + 0.26 * n.y;
    let shade_sky = mix(vec3f(dot(sky, vec3f(0.2126, 0.7152, 0.0722))), sky, style.sky_color);
    let dark = shade_sky * style.shadow_tint * mix(0.78, 1.0, occlusion) * skylight;
    // Only the soft form transition gets the coloured band, a cast shadow edge gets less.
    let band = 4.0 * lit * (1.0 - lit) * mix(0.35, 1.0, step(form, cast_shadow));
    var c = albedo * mix(dark, bright, lit);
    c = mix(c, c * style.terminator, band * 0.55);
    return c;
}

fn cel_point_lights(albedo: vec3f, n: vec3f, world: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = 0u; i < frame.flags.z; i += 1u) {
        let l = point_light(i, world);
        let facing = dot(n, l.direction) * 0.5 + 0.5;
        sum += l.radiance * smoothstep(0.38, 0.62, facing);
    }
    return albedo * sum;
}

fn wet_gloss(n: vec3f, px: Pixel, shadow: f32, roughness: f32) -> vec3f {
    let sun = specular_ggx(n, px.view, frame.sun_dir.xyz, roughness, vec3f(0.035)) * frame.sun_color.rgb;
    let sky = reflection(reflect(-px.view, n), roughness) * environment_brdf(vec3f(0.035), roughness, px.ndv);
    return min(sun, vec3f(3.0)) * shadow + sky;
}

#ifdef SHADE_FACE
#include "iris.wgsl"
#endif
#ifdef SHADE_HAIR
#include "hair.wgsl"
#endif

fn shade_cel(in: ForwardOut, s: Surface, px: Pixel) -> vec3f {
    let l = frame.sun_dir.xyz;
    let wet = px.wet.amount;
    var albedo = s.albedo;
    var n = s.normal;
    var shadow = sun_shadow(in.world, px.geometric_normal, in.position.xy);
    var facing = dot(n, l) * 0.5 + 0.5;
    var style: CelStyle;
    var rim_strength = 0.55;
    let occlusion = s.occlusion * screen_occlusion(in.position.xy);

#ifdef SHADE_SKIN
    style = CelStyle(vec3f(1.62, 1.12, 1.02), vec3f(1.16, 0.88, 0.84), 0.055, 0.49, 1.0);
#endif
#ifdef SHADE_FACE
    style = CelStyle(vec3f(1.62, 1.14, 1.04), vec3f(1.14, 0.90, 0.87), 0.045, 0.47, 1.0);
    let instance = instances[in.instance];
    let head_forward = instance.face_forward.xyz;
    // A sphere around the head replaces the real normals: nose, lips and cheeks stay clean and
    // the shadow sweeps across the face as one smooth curve while the light turns.
    let round = normalize(in.world - in.head);
    var face_n = normalize(mix(round, head_forward, 0.34));
    face_n = normalize(face_n - vec3f(0.0, face_n.y * 0.65, 0.0));
    let flat_sun = normalize(vec3f(l.x, l.y * 0.30, l.z) + vec3f(0.0, 1e-4, 0.0));
    facing = dot(face_n, flat_sun) * 0.5 + 0.5;
    // Large occluders still darken the face, but its own relief and fringe barely do.
    let open_point = in.world + head_forward * 0.09 + l * 0.05;
    shadow = max(shadow * 0.55, sun_shadow(open_point, head_forward, in.position.xy));
    n = normalize(mix(n, face_n, 0.75));
    rim_strength = 0.22;
#endif
#ifdef SHADE_CLOTH
    style = CelStyle(vec3f(1.14, 1.16, 1.22), vec3f(0.94, 0.97, 1.06), 0.050, 0.50, 0.45);
    albedo *= mix(1.0, 0.55, wet);
#endif
#ifdef SHADE_HAIR
    style = CelStyle(vec3f(1.24, 1.20, 1.38), vec3f(1.00, 0.96, 1.05), 0.085, 0.46, 0.30);
    albedo *= mix(1.0, 0.72, wet);
    rim_strength = 0.42;
#endif

    var c = cel_light(albedo, n, facing, shadow, occlusion, style);
    c += cel_point_lights(albedo, n, in.world);
    let lit = smoothstep(style.edge - style.softness, style.edge + style.softness, facing) * shadow;

#ifdef SHADE_HAIR
    c = shade_locks(in, px, n, albedo, c, lit);
#endif
#ifdef SHADE_SKIN
    // A hint of sheen even when dry.
    c += wet_gloss(n, px, lit, 0.46) * 0.22;
#endif
#ifdef SHADE_CLOTH
    c += wet_gloss(n, px, lit, mix(0.62, 0.24, wet)) * mix(0.30, 1.5, wet);
#endif
#ifndef SHADE_CLOTH
#ifndef SHADE_HAIR
    if wet > 0.01 {
        let film = wet_gloss(n, px, lit, 0.20) * 1.3;
        let bead = wet_gloss(n, px, 1.0, 0.09) * 2.6 * px.wet.drops;
        c = c * (1.0 - 0.10 * wet) + film * wet + bead;
    }
#endif
#endif

    // Rim: sun coloured on the lit side, sky coloured elsewhere.
    let edge_light = silhouette_rim(in, n) * smoothstep(0.62, 0.30, px.ndv);
    let toward = saturate1(dot(n, l) + 0.35);
    let rim_color = mix(frame.sky_mid.rgb * 0.75, frame.sun_color.rgb * 0.62, toward * shadow);
    c += rim_color * (albedo * 0.7 + 0.25) * edge_light * rim_strength;
    c += hero_light(in, albedo, n, px.ndv, lit, occlusion);
#ifdef SHADE_FACE
    if material.flags.x == 3u {
        c = iris_light(c, in.uv, in.color.rgb, lit);
    } else if material.flags.x == 4u {
        c = face_accents(c, in.uv, lit);
    }
#endif
    return c + s.emissive * px.fx.w;
}

// --- Metal ----------------------------------------------------------------------------------

// Painted studio reflection: soft tonal bands tied to the camera so plates always read as
// polished silver, whatever the surroundings are.
fn studio_bands(n: vec3f, roughness: f32) -> f32 {
    let view_n = (frame.view * vec4f(n, 0.0)).xyz;
    let k = view_n.y * 0.80 + view_n.x * 0.38;
    let soft = 0.05 + roughness * 0.32;
    let top = smoothstep(0.34 - soft, 0.34 + soft, k) * (1.0 - 0.60 * smoothstep(0.64 - soft, 0.64 + soft, k));
    let line = smoothstep(0.02 - soft, 0.02 + soft * 0.4, k) * (1.0 - smoothstep(0.10 - soft * 0.4, 0.10 + soft, k));
    let core = smoothstep(-0.56 - soft, -0.56 + soft, k) * (1.0 - smoothstep(-0.14 - soft, -0.14 + soft, k));
    let bounce = 1.0 - smoothstep(-0.78 - soft, -0.78 + soft, k);
    return 0.90 + top * 0.86 + line * 0.34 - core * 0.42 + bounce * 0.40;
}

fn shade_metal(in: ForwardOut, s_in: Surface, px: Pixel) -> vec3f {
    var s = s_in;
    let wet = px.wet.amount;
    if has_flag(FLAG_MICRO_NORMALS) {
        let slope = micro_slope(in.local, normalize(in.local_normal));
        s.normal = normalize(s.normal + rotate_between(normalize(in.local_normal), px.geometric_normal, slope) * 0.55);
    }
    let n = s.normal;
    let roughness = clamp(mix(s.roughness, s.roughness * 0.55, wet), 0.06, 1.0);
    let shadow = sun_shadow(in.world, px.geometric_normal, in.position.xy);
    let occlusion = s.occlusion * screen_occlusion(in.position.xy);
    let metal = s.metallic;
    let f0 = mix(vec3f(0.04), s.albedo, metal);
    let ndv = max(dot(n, px.view), 1e-3);

    let reflected = reflect(-px.view, n);
    var mirrored = reflection_of_scene(in.world, px.geometric_normal, reflected, roughness, in.position.xy);
    let bands = studio_bands(n, roughness);
    // More contrast than physics would give: bright areas bloom, dark areas stay blue-grey.
    let level = luminance(mirrored);
    mirrored *= mix(1.0, smoothstep(0.10, 0.85, level) * 1.25 + 0.25, 0.55) * bands;
    mirrored *= mix(0.62, 1.0, max(shadow, 0.35)) * mix(0.55, 1.0, occlusion);
    var c = mirrored * environment_brdf(f0, roughness, ndv);
    // Deep tones of coloured metals shift towards their own hue: gold turns amber, not grey.
    let chroma = max(f0.r, max(f0.g, f0.b)) - min(f0.r, min(f0.g, f0.b));
    let rich = pow(f0, vec3f(1.55)) / max(pow(luminance(f0), 0.55), 1e-3);
    c = mix(c, c * mix(rich, vec3f(1.0), saturate1(level * 0.8)), saturate1(chroma * 1.6));

    let l = frame.sun_dir.xyz;
    let sun = specular_ggx(n, px.view, l, max(roughness, 0.14), f0);
    c += min(sun, vec3f(9.0)) * frame.sun_color.rgb * shadow;
    // Broad sheen so rough plates also answer to the sun.
    let sheen = saturate1(dot(n, l)) * shadow;
    c += f0 * frame.sun_color.rgb * sheen * mix(0.16, 0.30, roughness);
    // Dielectric part (paint, leather trims) of partly metallic texels.
    let diffuse = s.albedo * (1.0 - metal);
    c += diffuse * (frame.sun_color.rgb * sheen + ambient_light(n) * occlusion);

    for (var i = 0u; i < frame.flags.z; i += 1u) {
        let p = point_light(i, in.world);
        c += specular_ggx(n, px.view, p.direction, max(roughness, 0.22), f0) * p.radiance * 1.6;
        c += (f0 * 0.25 + diffuse) * p.radiance * saturate1(dot(n, p.direction));
    }
    if px.wet.drops > 0.0 {
        c += wet_gloss(n, px, shadow, 0.08) * 3.0 * px.wet.drops;
    }
    // Drawn light: a hard edged shade on the side away from the sun, and a crisp highlight.
    let half_lambert = dot(n, l) * 0.5 + 0.5;
    let form = min(smoothstep(0.50, 0.58, half_lambert), smoothstep(0.20, 0.70, shadow));
    let core = smoothstep(0.34, 0.24, half_lambert);
    let grey = vec3f(luminance(c));
    let shade = mix(c, grey, 0.35) * vec3f(0.60, 0.63, 0.76) * mix(1.0, 0.80, core);
    // Painted steel never goes black: the shade keeps a floor of light from the sky.
    let sky_floor = s.albedo * mix(vec3f(luminance(ambient_flat())), ambient_flat(), 0.45) * mix(0.62, 0.88, n.y * 0.5 + 0.5) * mix(0.6, 1.0, occlusion);
    var shaded = max(shade, sky_floor * mix(0.86, 1.0, 1.0 - core));
#ifdef SKINNED
    // A hard ambient floor erases reflected light on shaded silver. Keep some
    // fill, but let bright sky, passing arches and nearby lamps model the plate.
    let silver = smoothstep(0.68, 0.93, metal) * smoothstep(0.24, 0.48, min(f0.r, min(f0.g, f0.b)))
        * (1.0 - smoothstep(0.36, 0.50, roughness));
    shaded = mix(shaded, 0.36 * sky_floor + shade * vec3f(1.43, 1.39, 1.27), silver);
    // The strip of bright sky just above the horizon rolls over convex edges.
    let blur = 0.045 + roughness * roughness * 0.84;
    let horizon = 1.0 - smoothstep(0.0, blur, abs(reflected.y - 0.085));
    let glimmer = silver * horizon * mirrored * f0 * 0.78;
    shaded += glimmer;
    c += glimmer;
#endif
    c = mix(shaded, c * 0.86, form);
    let glint = pow(saturate1(dot(n, normalize(l + px.view))), 46.0);
    c += f0 * frame.sun_color.rgb * smoothstep(0.42, 0.58, glint) * form * 0.55;
    let edge_light = silhouette_rim(in, n) * smoothstep(0.55, 0.20, ndv);
    c += edge_light * mix(frame.sky_horizon.rgb, frame.sun_color.rgb, 0.4) * f0 * 0.55;
    c += hero_light(in, s.albedo, n, ndv, form, occlusion);
    return c + s.emissive * px.fx.w;
}

// --- Environment ----------------------------------------------------------------------------

fn shade_environment(in: ForwardOut, s: Surface, px: Pixel) -> vec3f {
    let l = frame.sun_dir.xyz;
    let n = s.normal;
    let wet = px.fx.x;
    let albedo = s.albedo * mix(1.0, 0.62, wet);
    let roughness = mix(s.roughness, 0.25, wet * 0.8);
    var shadow = sun_shadow(in.world, px.geometric_normal, in.position.xy);
    // Never let normal maps light the unlit side of a wall.
    let geometric = smoothstep(-0.06, 0.12, dot(px.geometric_normal, l));
    shadow *= geometric * cloud_shadow(in.world) * s.sun_visibility;

    let wrapped = saturate1((dot(n, l) + 0.12) / 1.12);
    // Break up the large diffuse planes into three tones. Keep material relief,
    // ambient occlusion, specular and reflected light continuous within each tone.
    let facing = mix(dot(px.geometric_normal, l), dot(n, l), 0.24);
    let width = clamp(0.75 * fwidth(facing), 0.045, 0.18);
    let mid = smoothstep(0.19 - width, 0.19 + width, facing);
    let high = smoothstep(0.64 - width, 0.64 + width, facing);
    let form = mix(wrapped, 0.23 + 0.46 * mid + 0.31 * high, 0.63);
    let sun = form * shadow;
    let baked = in.color.a;
    let occlusion = min(s.occlusion, screen_occlusion(in.position.xy)) * baked;

    // Penumbrae pick up a warm tint, as if light scattered at the edge of the shadow.
    let edge = 4.0 * shadow * (1.0 - shadow) * form;
    let sun_light = frame.sun_color.rgb * sun * (vec3f(1.0) + vec3f(0.16, 0.02, -0.08) * edge);
    let skylight = mix(vec3f(0.88, 0.95, 1.08), vec3f(1.0), sun);
    var light = sun_light + ambient_light(n) * occlusion * skylight;
    for (var i = 0u; i < frame.flags.z; i += 1u) {
        let p = point_light(i, in.world);
        light += p.radiance * saturate1((dot(n, p.direction) + 0.25) / 1.25) * mix(0.5, 1.0, occlusion);
    }
    let diffuse = albedo * (1.0 - s.metallic);
    let f0 = mix(vec3f(0.035), albedo, s.metallic);
    var c = diffuse * light;
    c += min(specular_ggx(n, px.view, l, max(roughness, 0.2), f0), vec3f(4.0)) * frame.sun_color.rgb * shadow;
    let mirrored = reflection_of_scene(in.world, px.geometric_normal, reflect(-px.view, n), roughness, in.position.xy);
    c += mirrored * environment_brdf(f0, roughness, px.ndv) * occlusion * occlusion;
    return c + s.emissive * px.fx.w;
}

// --- Foliage --------------------------------------------------------------------------------

fn shade_foliage(in: ForwardOut, s: Surface, px: Pixel) -> vec3f {
    let l = frame.sun_dir.xyz;
    // Leaves share a softened, mostly upward normal: canopies read as painted volumes.
    let n = normalize(s.normal + vec3f(0.0, 0.55, 0.0));
    let shadow = sun_shadow(in.world, vec3f(0.0, 1.0, 0.0), in.position.xy) * cloud_shadow(in.world);
    let hue = textureSampleLevel(noise_map, repeat_sampler, in.world.xz * 0.05 + px.seed, 0.0).x;
    let albedo = s.albedo * mix(vec3f(0.86, 0.96, 0.90), vec3f(1.16, 1.06, 0.82), hue);
    let facing = dot(n, l) * 0.5 + 0.5;
    let form = smoothstep(0.30, 0.78, facing);
    let through = pow(saturate1(dot(-px.view, l) * 0.5 + 0.5), 5.0) * 0.85
        + saturate1(-dot(px.geometric_normal, l)) * 0.25;
    let occlusion = s.occlusion * screen_occlusion(in.position.xy);
    var c = albedo * (frame.sun_color.rgb * form * shadow + ambient_light(n) * occlusion);
    c += albedo * vec3f(1.05, 1.18, 0.42) * frame.sun_color.rgb * through * shadow;
    for (var i = 0u; i < frame.flags.z; i += 1u) {
        c += albedo * point_light(i, in.world).radiance * 0.7;
    }
    return c + s.emissive * px.fx.w;
}

// --- Crystal --------------------------------------------------------------------------------

fn shade_crystal(in: ForwardOut, s: Surface, px: Pixel) -> vec3f {
    // Hard facets whatever the vertex normals say.
    var facet = normalize(cross(dpdx(in.world), dpdy(in.world)));
    facet = select(facet, -facet, dot(facet, px.view) < 0.0);
    let ndv = saturate1(dot(facet, px.view));
    let fresnel = pow(1.0 - ndv, 3.0);
    let glow = max(s.emissive, s.albedo * 0.35);
    let hue = glow / max(max(glow.r, max(glow.g, glow.b)), 1e-3);
    // Internal facets: the refracted ray is snapped to a few directions, which sparkle as the
    // camera moves.
    let inside = refract(-px.view, facet, 1.0 / 1.45);
    let cells = floor(inside * 3.5 + in.local * 6.0 + 0.5);
    let sparkle = hash21(cells.xy + cells.z * 17.0);
    let depth = pow(ndv, 1.5);
    let pulse = 0.88 + 0.12 * sin(frame.camera.w * 1.9 + px.seed * 40.0);
    let shadow = sun_shadow(in.world, facet, in.position.xy);
    let facing = dot(facet, frame.sun_dir.xyz) * 0.5 + 0.5;
    var c = s.albedo * mix(ambient_flat() * 1.1, frame.sun_color.rgb * 0.55 + ambient_flat() * 0.6, facing * shadow);
    c = mix(c, s.albedo * hue, 0.35);
    c += glow * px.fx.w * pulse * (0.35 + 1.15 * depth * (0.55 + 0.65 * sparkle));
    c += mix(hue, vec3f(1.0), 0.55) * smoothstep(0.80, 0.98, sparkle) * depth * 0.8 * px.fx.w;
    c += reflection(reflect(-px.view, facet), 0.08) * (0.06 + 0.75 * fresnel);
    c += min(specular_ggx(facet, px.view, frame.sun_dir.xyz, 0.16, vec3f(0.08)), vec3f(5.0)) * frame.sun_color.rgb * shadow;
    return c;
}

// --- Hologram ("echo") ----------------------------------------------------------------------

struct GhostOut {
    color: vec3f,
    alpha: f32,
}

fn shade_ghost(in: ForwardOut, s: Surface, px: Pixel) -> GhostOut {
    let n = px.geometric_normal;
    let time = frame.camera.w;
    let ndv = saturate1(dot(n, px.view));
    let fresnel = pow(1.0 - ndv, 2.2);
    // Form light keeps the pose and the face readable inside the glow.
    let form = smoothstep(0.25, 0.85, dot(normalize(s.normal), frame.sun_dir.xyz) * 0.5 + 0.5);
    let detail = pow(saturate1(luminance(s.albedo)), 0.7);
    // One bright band climbs the body; fine scan lines drift the other way.
    let height = in.world.y;
    let sweep = fract(height * 0.46 - time * 0.36 + px.seed);
    let band = smoothstep(0.86, 0.965, sweep) * (1.0 - smoothstep(0.965, 1.0, sweep));
    let lines = 0.5 + 0.5 * sin(height * 210.0 + time * 5.0);
    // Aether flowing through the body like smoke.
    let flow = textureSampleLevel(noise_map, repeat_sampler, vec2f(in.world.x + in.world.z, height * 0.55 - time * 0.16) * 0.75, 0.0);
    let veil = smoothstep(0.35, 0.85, flow.w * 0.6 + flow.y * 0.5);

    var out: GhostOut;
    // A dark indigo core under a bright shell: reads against white clouds and dark stone alike.
    let deep = vec3f(0.006, 0.050, 0.27);
    let bright = vec3f(0.50, 1.05, 1.55);
    // The painted detail of the model survives as a print in blue tones.
    var c = mix(deep, vec3f(0.05, 0.40, 1.02), saturate1(form * 0.55 + detail * 0.65 - 0.45));
    c += bright * (fresnel * 1.0 + silhouette_rim(in, n) * 0.55);
    c += bright * band * 0.50;
    c += AETHER * veil * 0.10;
    c *= 0.86 + 0.14 * lines;
    c += s.emissive * px.fx.w * 0.6;
    out.color = c;
    out.alpha = saturate1((0.93 + 0.07 * fresnel - 0.14 * veil * (1.0 - fresnel)) * px.fx.z);
    return out;
}

// --- Entry points ---------------------------------------------------------------------------

fn finish(in: ForwardOut, c_in: vec3f, px: Pixel) -> vec3f {
    var c = c_in;
    let instance = instances[in.instance];
    if instance.fx.y > 0.0 {
        let front = dissolve_front(in.local, instance.fx.y);
        let edge = 1.0 - smoothstep(0.0, 0.085, front);
        let ember = 1.0 - smoothstep(0.0, 0.030, front);
        c = mix(c, AETHER * 1.6, edge * 0.8) + vec3f(0.9, 1.8, 2.6) * ember;
    }
    let fresnel = 1.0 - px.ndv;
    // Around the outline, not all over: whoever is hit lights up, he does not turn into a ghost.
    c += instance.flash.rgb * (0.10 + 1.6 * fresnel * fresnel);
    c = underwater_light(c, in.world, px.geometric_normal);
    return apply_haze(c, in.world);
}

@fragment
fn fs_forward(in: ForwardOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    var px: Pixel;
    let s = evaluate_surface(in, front, &px);
#ifdef GHOST
    let ghost = shade_ghost(in, s, px);
    return vec4f(finish(in, ghost.color, px) * ghost.alpha, ghost.alpha);
#else
#ifdef OUTLINE
    // A darker, more saturated version of the surface instead of pure black.
    let deep = s.albedo * s.albedo * vec3f(0.060, 0.045, 0.060) + vec3f(0.006, 0.005, 0.010);
    // The heroine is drawn with a bluer, lighter ink, so that it does not vanish in the dark.
    let hero = frame.sun_dir.w * bitcast<f32>(instances[in.instance].palette.w);
    let ink = deep * (ambient_flat() + 0.35) + vec3f(0.030, 0.062, 0.100) * hero;
    return vec4f(finish(in, ink, px), 1.0);
#else
    var c = vec3f(0.0);
#ifdef SHADE_ENVIRONMENT
    c = shade_environment(in, s, px);
#ifndef SKINNED
    c = world_ink(in.position, px.geometric_normal, px.view, c);
#endif
#endif
#ifdef SHADE_CEL
    c = shade_cel(in, s, px);
#endif
#ifdef SHADE_METAL
    c = shade_metal(in, s, px);
#ifndef SKINNED
    c = world_ink(in.position, px.geometric_normal, px.view, c);
#endif
#endif
#ifdef SHADE_CRYSTAL
    c = shade_crystal(in, s, px);
#endif
#ifdef SHADE_FOLIAGE
    c = shade_foliage(in, s, px);
#endif
#ifdef SHADE_EMISSIVE
    var shape = vec3f(1.0);
    if material.flags.x != 0u {
        shape = textureSample(base_map, surface_sampler, in.uv).rgb;
    }
    c = s.emissive * shape * px.fx.w * in.color.rgb;
#endif
    return vec4f(finish(in, c, px), 1.0);
#endif
#endif
}
