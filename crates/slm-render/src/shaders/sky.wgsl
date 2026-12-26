#include "sky_model.wgsl"
#include "fullscreen.wgsl"

@fragment
fn fs_sky(in: FullscreenOut) -> @location(0) vec4f {
    let dir = view_ray(in.uv);
    var c = sky_radiance(dir, frame.camera.xyz, has_flag(FLAG_RICH));
    if dir.y > -0.02 {
        c += sun_disc(dir);
    }
    return vec4f(c, 1.0);
}
