// One instanced quad per primitive, evaluated as a signed distance field in physical pixels.
// Colours arrive in sRGB; the CPU side mirrors `Instance` in gpu.rs.

struct Globals {
    viewport: vec2f,
    logo_size: vec2f,
    // 1 when the target encodes to sRGB on write, so blending happens in linear light.
    target_linear: f32,
    // 1 when the backdrop texture yields linear values.
    backdrop_linear: f32,
    atlas_size: f32,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var atlas: texture_2d_array<f32>;
@group(0) @binding(3) var logo: texture_2d<f32>;
@group(0) @binding(4) var backdrop: texture_2d<f32>;

struct Instance {
    // centre.xy, half extent.xy
    @location(0) rect: vec4f,
    // corner radius or cut, rotation, softness, border width
    @location(1) shape: vec4f,
    // kind specific, see `distance_to`
    @location(2) args: vec4f,
    // clip rectangle min.xy, max.xy
    @location(3) clip: vec4f,
    // glyph or image rectangle in texels; gradient direction.xy and offset for shapes
    @location(4) uv: vec4f,
    @location(5) fill_a: vec4f,
    @location(6) fill_b: vec4f,
    @location(7) border: vec4f,
    // additive amount, frost amount, clip feather / 255 px, whole opacity
    @location(8) mix: vec4f,
    // kind, atlas page
    @location(9) @interpolate(flat) kind: vec2u,
};

struct Varying {
    @builtin(position) position: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) half: vec2f,
    @location(2) @interpolate(flat) shape: vec4f,
    @location(3) @interpolate(flat) args: vec4f,
    @location(4) @interpolate(flat) clip: vec4f,
    @location(5) @interpolate(flat) uv: vec4f,
    @location(6) @interpolate(flat) fill_a: vec4f,
    @location(7) @interpolate(flat) fill_b: vec4f,
    @location(8) @interpolate(flat) border: vec4f,
    @location(9) @interpolate(flat) mixing: vec4f,
    @location(10) @interpolate(flat) kind: vec2u,
};

const ROUND: u32 = 0u;
const CUT: u32 = 1u;
const DIAMOND: u32 = 2u;
const STAR: u32 = 3u;
const ARC: u32 = 4u;
const TRIANGLE: u32 = 5u;
const EYE: u32 = 6u;
const TEXT: u32 = 7u;
const LOGO: u32 = 8u;
const VIGNETTE: u32 = 9u;

@vertex
fn vertex_main(@builtin(vertex_index) index: u32, in: Instance) -> Varying {
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    // Glyphs and images carry their own margin; shapes need room for softness and antialiasing.
    let textured = in.kind.x == TEXT || in.kind.x == LOGO;
    let grow = select(in.shape.z + in.shape.w * 0.5 + 1.5, 0.0, textured);
    let local = corner * (in.rect.zw + grow);
    let s = sin(in.shape.y);
    let c = cos(in.shape.y);
    let place = in.rect.xy + vec2f(local.x * c - local.y * s, local.x * s + local.y * c);
    var out: Varying;
    out.position = vec4f(place / globals.viewport * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
    out.local = local;
    out.half = in.rect.zw;
    out.shape = in.shape;
    out.args = in.args;
    out.clip = in.clip;
    out.uv = in.uv;
    out.fill_a = in.fill_a;
    out.fill_b = in.fill_b;
    out.border = in.border;
    out.mixing = in.mix;
    out.kind = in.kind;
    return out;
}

fn to_linear(c: vec3f) -> vec3f {
    return select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}

fn to_srgb(c: vec3f) -> vec3f {
    let v = clamp(c, vec3f(0.0), vec3f(1.0));
    return select(1.055 * pow(v, vec3f(1.0 / 2.4)) - 0.055, v * 12.92, v <= vec3f(0.0031308));
}

fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.299, 0.587, 0.114));
}

fn hash(p: vec2f) -> f32 {
    let q = fract(p * vec2f(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}

fn round_box(p: vec2f, half: vec2f, radius: f32) -> f32 {
    let r = min(radius, min(half.x, half.y));
    let q = abs(p) - half + r;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Box whose corners are cut at 45 degrees. `mask` holds the cut of each corner as a factor:
// top-left, top-right, bottom-right, bottom-left.
fn cut_box(p: vec2f, half: vec2f, cut: f32, mask: vec4f) -> f32 {
    let q = abs(p) - half;
    let edges = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0);
    let side = select(
        select(mask.w, mask.x, p.y < 0.0),
        select(mask.z, mask.y, p.y < 0.0),
        p.x > 0.0,
    );
    let bevel = (abs(p.x) + abs(p.y) - (half.x + half.y - cut * side)) * 0.70710678;
    return max(edges, bevel);
}

fn rhombus(point: vec2f, half: vec2f) -> f32 {
    let p = abs(point);
    let h = clamp(
        dot(half - 2.0 * p, vec2f(half.x, -half.y)) / dot(half, half),
        -1.0,
        1.0,
    );
    let d = length(p - 0.5 * half * vec2f(1.0 - h, 1.0 + h));
    return d * sign(p.x * half.y + p.y * half.x - half.x * half.y);
}

// Four-pointed star with concave sides (the sparkle of the logo). `waist` is where the sides
// cross the diagonal, as a fraction of the extent.
fn star(point: vec2f, half: vec2f, waist: f32) -> f32 {
    let p = abs(point) / half;
    let scale = min(half.x, half.y);
    // Distance to the two straight sides from each tip to the waist point.
    let w = vec2f(waist);
    let tip_x = vec2f(1.0, 0.0);
    let tip_y = vec2f(0.0, 1.0);
    let a = p - tip_x;
    let ab = w - tip_x;
    let da = length((a - ab * clamp(dot(a, ab) / dot(ab, ab), 0.0, 1.0)) * half);
    let b = p - tip_y;
    let bb = w - tip_y;
    let db = length((b - bb * clamp(dot(b, bb) / dot(bb, bb), 0.0, 1.0)) * half);
    let inside_a = ab.x * a.y - ab.y * a.x;
    let inside_b = bb.x * b.y - bb.y * b.x;
    let inside = select((inside_b < 0.0), (inside_a > 0.0), p.x > p.y);
    return select(1.0, -1.0, inside && scale > 0.0) * min(da, db);
}

// Ring segment with round ends: args = thickness, start, sweep (clockwise from the top).
fn arc(p: vec2f, radius: f32, args: vec4f) -> f32 {
    let ring = abs(length(p) - radius) - args.x * 0.5;
    if args.z >= 6.2831 {
        return ring;
    }
    let half_sweep = args.z * 0.5;
    let middle = args.y + half_sweep;
    let s = sin(middle);
    let c = cos(middle);
    // Bring the middle of the arc to the top and mirror.
    let q = vec2f(abs(p.x * c + p.y * s), -(p.y * c - p.x * s));
    let end = vec2f(sin(half_sweep), cos(half_sweep));
    let beyond = end.y * q.x > end.x * q.y;
    return select(ring, length(q - end * radius) - args.x * 0.5, beyond);
}

fn triangle(point: vec2f, half: vec2f) -> f32 {
    // Isosceles, tip up.
    let p = vec2f(abs(point.x), point.y);
    let tip = vec2f(0.0, -half.y);
    let base = half;
    let e = base - tip;
    let v = p - tip;
    let side = v - e * clamp(dot(v, e) / dot(e, e), 0.0, 1.0);
    let floor_point = vec2f(min(p.x, half.x), half.y);
    let d = min(length(side), length(p - floor_point));
    let inside = e.x * v.y - e.y * v.x > 0.0 && p.y < half.y;
    return select(d, -d, inside);
}

// Lens between two circles, corners at the left and right.
fn eye(p: vec2f, half: vec2f) -> f32 {
    let q = abs(p);
    let offset = (half.x * half.x - half.y * half.y) / (2.0 * half.y);
    let radius = offset + half.y;
    let corner = vec2f(half.x, 0.0);
    let to_corner = (q.x - half.x) * offset > q.y * half.x;
    return select(length(q + vec2f(0.0, offset)) - radius, length(q - corner), to_corner);
}

fn distance_to(in: Varying) -> f32 {
    let p = in.local;
    switch in.kind.x {
        case ROUND: { return round_box(p, in.half, in.shape.x); }
        case CUT: { return cut_box(p, in.half, in.shape.x, in.args); }
        case DIAMOND: { return rhombus(p, in.half); }
        case STAR: { return star(p, in.half, in.args.x); }
        case ARC: { return arc(p, in.half.x - in.args.x * 0.5, in.args); }
        case TRIANGLE: { return triangle(p, in.half); }
        case EYE: { return eye(p, in.half); }
        default: { return 0.0; }
    }
}

fn median(v: vec3f) -> f32 {
    return max(min(v.x, v.y), min(max(v.x, v.y), v.z));
}

struct Paint {
    color: vec3f,
    alpha: f32,
};

fn text_sample(uv: vec2f, page: u32, soft: bool) -> f32 {
    let t = textureSampleLevel(atlas, smooth_sampler, uv, page, 0.0);
    // The channels may agree by accident far from the outline and leave a stray speck; the plain
    // distance in alpha never does, so the two are not allowed to drift apart.
    let sharp = clamp(median(t.rgb), t.a - 0.12, t.a + 0.12);
    return select(sharp, t.a, soft) - 0.5;
}

// args = distance range in pixels, extra stroke weight in pixels, gradient top and bottom y.
fn text(in: Varying) -> Paint {
    let t = in.local / in.half * 0.5 + 0.5;
    let texels = mix(in.uv.xy, in.uv.zw, t);
    let uv = texels / globals.atlas_size;
    let range = in.args.x;
    let soft = in.shape.z;
    var coverage = 0.0;
    if soft > 0.0 {
        let d = text_sample(uv, in.kind.y, true) * range + in.args.y;
        coverage = smoothstep(-soft, soft * 0.35, d);
    } else {
        // Small text minifies the field, four samples keep thin strokes even.
        let px = (in.uv.zw - in.uv.xy) / (in.half * 2.0) / globals.atlas_size;
        let o = px * 0.25;
        for (var i = 0; i < 4; i++) {
            let offset = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * o;
            let d = text_sample(uv + offset, in.kind.y, false) * range + in.args.y;
            coverage += clamp(d * 1.25 + 0.5, 0.0, 1.0) * 0.25;
        }
    }
    let y = in.position.y;
    let g = smoothstep(in.args.z, max(in.args.w, in.args.z + 0.001), y);
    let c = mix(in.fill_a, in.fill_b, g);
    return Paint(c.rgb, c.a * coverage);
}

// args = reveal 0..1, glint position 0..1, flash 0..1.
fn logo_paint(in: Varying) -> Paint {
    let t = in.local / in.half * 0.5 + 0.5;
    // Derivatives are not available inside this branch; the image is never rotated.
    let level = log2(max(globals.logo_size.x / (in.half.x * 2.0), 1.0));
    let texel = textureSampleLevel(logo, smooth_sampler, t, level);
    let color = texel.rgb / max(texel.a, 0.001);
    let aspect = in.half.x / in.half.y;
    // The crystal is the source of the light that uncovers the rest.
    let from_crystal = (t - vec2f(0.4925, 0.245)) * vec2f(aspect, 1.0);
    let reach = in.args.x * 1.75 - 0.22;
    let front = reach - length(from_crystal * vec2f(0.86, 1.0));
    let shown = smoothstep(0.0, 0.26, front);
    let rim = shown * (1.0 - smoothstep(0.10, 0.42, front)) * (1.0 - smoothstep(0.85, 1.0, in.args.x));
    let sweep = t.x * 0.86 + t.y * 0.32 - (in.args.y * 1.7 - 0.25);
    let glint = exp(-sweep * sweep * 900.0) * 0.55 * smoothstep(0.35, 0.9, luma(color));
    let aether = vec3f(0.55, 0.85, 1.0);
    let lit = color + aether * rim * 0.85 + vec3f(glint) + color * in.args.z;
    return Paint(clamp(lit, vec3f(0.0), vec3f(1.0)), texel.a * shown * in.fill_a.a);
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4f {
    let feather = max(in.mixing.z * 255.0, 1.0);
    let inside = min(in.position.xy - in.clip.xy, in.clip.zw - in.position.xy) / feather + 0.5 / feather;
    let clipped = clamp(min(inside.x, inside.y), 0.0, 1.0);
    var paint: Paint;
    if in.kind.x == TEXT {
        paint = text(in);
    } else if in.kind.x == LOGO {
        paint = logo_paint(in);
    } else if in.kind.x == VIGNETTE {
        // args = inner radius, outer radius as fractions of the half extent.
        let q = in.local / in.half;
        let r = length(q * q) ;
        let d = smoothstep(in.args.x, in.args.y, pow(r, 0.5));
        paint = Paint(in.fill_a.rgb, in.fill_a.a * d);
    } else {
        let d = distance_to(in);
        let soft = in.shape.z;
        let coverage = select(
            clamp(0.5 - d, 0.0, 1.0),
            1.0 - smoothstep(-soft, soft, d),
            soft > 0.0,
        );
        // Gradient along uv.xy, from -1 to 1 across the shape.
        let along = dot(in.local / max(in.half, vec2f(1.0)), in.uv.xy) * 0.5 + 0.5 + in.uv.z;
        var fill = mix(in.fill_a, in.fill_b, clamp(along, 0.0, 1.0));
        if in.mixing.y > 0.0 {
            // Frosted glass: the blurred scene bends slightly at the rim and picks up the tint.
            let rim = clamp(1.0 + d / 26.0, 0.0, 1.0);
            let bend = in.local / max(in.half, vec2f(1.0)) * rim * rim * 14.0;
            let uv = (in.position.xy - bend) / globals.viewport;
            var behind = textureSampleLevel(backdrop, smooth_sampler, uv, 0.0).rgb;
            if globals.backdrop_linear > 0.5 {
                behind = to_srgb(behind);
            }
            let grain = (hash(floor(in.position.xy)) - 0.5) * 0.018;
            let glass = mix(behind, fill.rgb, fill.a) + grain;
            fill = vec4f(mix(fill.rgb, glass, in.mixing.y), mix(fill.a, 1.0, in.mixing.y));
        }
        let border_width = in.shape.w;
        if border_width > 0.0 {
            // Centred on the edge, painted over the fill.
            let line = clamp(0.5 - (abs(d) - border_width * 0.5), 0.0, 1.0);
            let line_alpha = in.border.a * line;
            let body = fill.a * coverage;
            let alpha = line_alpha + body * (1.0 - line_alpha);
            let color = (in.border.rgb * line_alpha + fill.rgb * body * (1.0 - line_alpha)) / max(alpha, 0.0001);
            paint = Paint(color, alpha);
        } else {
            paint = Paint(fill.rgb, fill.a * coverage);
        }
    }

    var alpha = paint.alpha * clipped * in.mixing.w;
    var color = paint.color;
    // One bit of noise hides the banding of large soft gradients.
    alpha = clamp(alpha + (hash(in.position.xy + 7.0) - 0.5) / 255.0 * step(0.002, alpha), 0.0, 1.0);
    if globals.target_linear > 0.5 {
        // Everything was designed for blending in sRGB. Dark layers match exactly with this
        // curve when the target blends in linear light, bright ones closely.
        let dark = 1.0 - pow(1.0 - alpha, 2.2);
        let bright = pow(alpha, 1.45);
        alpha = mix(dark, bright, smoothstep(0.0, 0.6, luma(color)));
        color = to_linear(color);
    }
    return vec4f(color * alpha, alpha * (1.0 - in.mixing.x));
}
