//! Runs the whole renderer without a window. Needs a Vulkan, Metal or DX12 driver; the software
//! rasteriser Mesa ships (llvmpipe) is enough. Without any adapter the tests pass vacuously.

use std::sync::Arc;

use slm_core::glam::{Mat4, Quat, Vec2, Vec3};
use slm_core::material::{Mapping, Material, Shading, Surface, Texture};
use slm_core::mesh::{MeshPart, ModelData, SkinnedModelData, SkinnedVertex, Vertex};
use slm_core::scene::{
    Displacer, FxBurst, FxKind, GrassBlade, ModelId, Ribbon, RibbonKind, RigidInstance, SceneFrame,
    SkinnedInstance, StaticScene, WaterBody, Waterfall,
};
use slm_core::settings::{AntiAliasing, GraphicsSettings, Preset};
use slm_core::view::{Atmosphere, CameraView, Fx};
use slm_render::{OverlayPass, Renderer};

const SIZE: (u32, u32) = (160, 90);

fn renderer(settings: &GraphicsSettings) -> Option<Renderer> {
    match Renderer::headless(SIZE, settings) {
        Ok(renderer) => Some(renderer),
        Err(error) => {
            eprintln!("skipped, no graphics adapter: {error:#}");
            None
        }
    }
}

fn quad(material: Material, corners: [Vec3; 4]) -> MeshPart<Vertex> {
    let n = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .normalize();
    let uvs = [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y];
    MeshPart {
        vertices: corners
            .iter()
            .zip(uvs)
            .map(|(p, uv)| Vertex::new(*p, n, uv))
            .collect(),
        indices: vec![0, 1, 2, 0, 2, 3],
        material,
    }
}

fn floor() -> StaticScene {
    let s = 20.0;
    let corners = [
        Vec3::new(-s, 0.0, s),
        Vec3::new(s, 0.0, s),
        Vec3::new(s, 0.0, -s),
        Vec3::new(-s, 0.0, -s),
    ];
    let stone = Material {
        surface: Some((Surface::Paving, Mapping::Triplanar, 2.0)),
        weathering: 0.5,
        ..Default::default()
    };
    StaticScene {
        models: vec![(
            ModelData {
                name: "floor".into(),
                parts: vec![quad(stone, corners)],
            },
            vec![Mat4::IDENTITY],
        )],
        sun_direction: Vec3::new(0.4, 0.8, 0.3),
        ..Default::default()
    }
}

/// A wall facing +Z, one metre in every direction.
fn panel(material: Material) -> ModelData {
    let corners = [
        Vec3::new(-1.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 2.0, 0.0),
        Vec3::new(-1.0, 2.0, 0.0),
    ];
    ModelData {
        name: "panel".into(),
        parts: vec![quad(material, corners)],
    }
}

fn skinned_panel(shading: Shading) -> SkinnedModelData {
    let part = panel(Material::default()).parts.remove(0);
    let vertices = part
        .vertices
        .iter()
        .map(|v| SkinnedVertex {
            position: v.position,
            normal: v.normal,
            smooth_normal: v.normal,
            uv: v.uv,
            color: [1.0; 4],
            joints: [0; 4],
            weights: [1.0, 0.0, 0.0, 0.0],
        })
        .collect();
    let material = Material {
        shading,
        outline: 0.004,
        ..Default::default()
    };
    SkinnedModelData {
        name: format!("{shading:?}"),
        parts: vec![MeshPart {
            vertices,
            indices: part.indices,
            material,
        }],
        joint_count: 1,
    }
}

fn camera() -> CameraView {
    CameraView {
        position: Vec3::new(0.0, 1.2, 4.0),
        rotation: Quat::IDENTITY,
        fov_y: 1.0,
        focus: None,
    }
}

fn frame() -> SceneFrame {
    SceneFrame {
        camera: camera(),
        dt: 1.0 / 60.0,
        time: 1.0,
        ..Default::default()
    }
}

fn show(renderer: &mut Renderer, frame: &SceneFrame) -> image::RgbaImage {
    for _ in 0..3 {
        renderer
            .render(frame, &mut |_| {})
            .expect("rendering failed");
    }
    renderer.capture().expect("capture failed")
}

fn mean(image: &image::RgbaImage, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> Vec3 {
    let count = (x.len() * y.len()) as f32;
    let mut sum = Vec3::ZERO;
    for py in y {
        for px in x.clone() {
            let p = image.get_pixel(px, py).0;
            sum += Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32);
        }
    }
    sum / count
}

fn center(image: &image::RgbaImage) -> Vec3 {
    mean(image, 70..90, 40..50)
}

#[test]
fn every_setting_renders() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Low)) else {
        return;
    };
    renderer.load_static(&floor()).unwrap();
    for preset in [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra] {
        for anti_aliasing in [AntiAliasing::Off, AntiAliasing::Fxaa, AntiAliasing::Taa] {
            for render_scale in [0.5, 1.0] {
                let settings = GraphicsSettings {
                    anti_aliasing,
                    render_scale,
                    ..GraphicsSettings::preset(preset)
                };
                renderer.apply_settings(&settings);
                let image = show(&mut renderer, &frame());
                assert_eq!(image.dimensions(), SIZE);
                let context = format!("{preset:?} {anti_aliasing:?} x{render_scale}");
                let sky = mean(&image, 0..160, 0..12);
                let ground = mean(&image, 0..160, 78..90);
                assert!(
                    sky.z > sky.x + 25.0,
                    "{context}: the sky should be blue, not {sky}"
                );
                assert!(
                    ground.x > ground.z,
                    "{context}: the stone should be warm, not {ground}"
                );
                assert!(
                    ground.min_element() > 40.0,
                    "{context}: the stone is too dark: {ground}"
                );
            }
        }
    }
}

#[test]
fn looking_down_into_the_void_is_never_dark() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Medium)) else {
        return;
    };
    for pitch in [-0.3f32, -0.8, -1.4] {
        let mut frame = frame();
        frame.camera.rotation = Quat::from_rotation_x(pitch);
        let darkest = show(&mut renderer, &frame)
            .pixels()
            .map(|p| p.0[2])
            .min()
            .unwrap();
        assert!(darkest > 110, "pitch {pitch}: {darkest}");
    }
}

#[test]
fn every_shading_model_draws_on_both_mesh_kinds() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Ultra)) else {
        return;
    };
    let empty = center(&show(&mut renderer, &frame()));
    for shading in [
        Shading::Environment,
        Shading::Skin,
        Shading::Face,
        Shading::Hair,
        Shading::Cloth,
        Shading::Metal,
        Shading::Crystal,
        Shading::Emissive,
        Shading::Foliage,
    ] {
        let paint = Material {
            shading,
            base_color: [0.5, 0.02, 0.02, 1.0],
            emissive: [0.4, 0.0, 0.0],
            ..Default::default()
        };
        let rigid = renderer.add_model(&panel(paint.clone()));
        let mut model = skinned_panel(shading);
        model.parts[0].material = Material {
            outline: 0.004,
            ..paint
        };
        let skinned = renderer.add_skinned_model(&model);
        for ghost in [0.0, 1.0] {
            let fx = Fx {
                ghost,
                wetness: 1.0,
                ..Default::default()
            };
            let mut frame = frame();
            frame.rigid.push(RigidInstance {
                model: rigid,
                transform: Mat4::IDENTITY,
                fx,
            });
            let image = center(&show(&mut renderer, &frame));
            assert!(
                image.distance(empty) > 20.0,
                "rigid {shading:?} ghost {ghost}: {image} on {empty}"
            );
            frame.rigid.clear();
            frame.skinned.push(SkinnedInstance {
                model: skinned,
                key: 1,
                palette: vec![Mat4::IDENTITY],
                center: Vec3::Y,
                radius: 1.5,
                face_forward: Vec3::Z,
                fx,
            });
            let image = center(&show(&mut renderer, &frame));
            assert!(
                image.distance(empty) > 20.0,
                "skinned {shading:?} ghost {ghost}: {image} on {empty}"
            );
        }
    }
}

#[test]
fn painted_eye_preserves_a_thin_dark_ring() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::High)) else {
        return;
    };
    // A vertical slice of a dark iris rim, about two pixels wide on the panel.
    let mut row = [200, 170, 240, 255].repeat(256);
    for texel in row.chunks_exact_mut(4).skip(122).take(12) {
        texel.copy_from_slice(&[48, 20, 80, 255]);
    }
    let texture = Arc::new(Texture {
        width: 256,
        height: 256,
        rgba: row.repeat(256),
        srgb: true,
    });
    let mut draw = |name: &str| {
        renderer.load_static(&floor()).unwrap(); // Clear temporal history between draws.
        let model = renderer.add_model(&panel(Material {
            name: name.into(),
            shading: Shading::Face,
            base_texture: Some(texture.clone()),
            ..Default::default()
        }));
        let mut frame = frame();
        frame.rigid.push(RigidInstance {
            model,
            transform: Mat4::IDENTITY,
            fx: Fx::default(),
        });
        let image = play(&mut renderer, frame, 16);
        mean(&image, 79..81, 36..54).y
    };
    let ordinary = draw("face_head");
    let rim = draw("face_eye");
    assert!(rim + 5.0 < ordinary, "eye {rim}, ordinary {ordinary}");
}

#[test]
fn textures_alpha_test_and_dissolve() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Medium)) else {
        return;
    };
    let empty = center(&show(&mut renderer, &frame()));
    let texture = |rgba: [u8; 4]| {
        Some(Arc::new(Texture {
            width: 8,
            height: 4,
            rgba: rgba.repeat(32),
            srgb: true,
        }))
    };
    let card = |alpha: u8| Material {
        base_texture: texture([200, 10, 10, alpha]),
        alpha_cutoff: 0.5,
        ..Default::default()
    };
    let solid = renderer.add_model(&panel(card(255)));
    let hole = renderer.add_model(&panel(card(40)));
    let mut draw = |model: ModelId, fx: Fx| {
        let mut frame = frame();
        frame.rigid.push(RigidInstance {
            model,
            transform: Mat4::IDENTITY,
            fx,
        });
        center(&show(&mut renderer, &frame))
    };
    let red = draw(solid, Fx::default());
    assert!(red.x > red.y + 60.0, "the texture is missing: {red}");
    let nothing = draw(hole, Fx::default());
    assert!(
        nothing.distance(empty) < 6.0,
        "alpha test failed: {nothing} instead of {empty}"
    );
    let gone = draw(
        solid,
        Fx {
            dissolve: 1.0,
            ..Default::default()
        },
    );
    assert!(
        gone.distance(empty) < 6.0,
        "a dissolved object is still visible: {gone}"
    );
}

#[test]
fn resizing_fades_and_overlays() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Medium)) else {
        return;
    };
    renderer.load_static(&floor()).unwrap();
    renderer.resize((0, 0));
    renderer
        .render(&frame(), &mut |_| {
            panic!("nothing is drawn while minimised")
        })
        .unwrap();
    renderer.resize((97, 61));
    assert_eq!(show(&mut renderer, &frame()).dimensions(), (97, 61));

    let mut black = frame();
    black.atmosphere = Atmosphere {
        fade: 1.0,
        ..Default::default()
    };
    let image = show(&mut renderer, &black);
    assert!(
        image.pixels().all(|p| p.0[0] <= 2 && p.0[2] <= 2),
        "fade = 1 must hide the picture"
    );

    let mut calls = 0;
    let format = renderer.output_format();
    renderer
        .render(&frame(), &mut |pass: &mut OverlayPass<'_>| {
            calls += 1;
            assert_eq!((pass.size, pass.format), ((97, 61), format));
            pass.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: pass.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::GREEN),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
        })
        .unwrap();
    assert_eq!(calls, 1);
    assert!(!renderer.stats().presented, "headless frames never reach a window");
    let image = renderer.capture().unwrap();
    assert_eq!(
        image.get_pixel(5, 5).0,
        [0, 255, 0, 255],
        "the capture must include the overlay"
    );
}

const PRESETS: [Preset; 4] = [Preset::Low, Preset::Medium, Preset::High, Preset::Ultra];

/// Mean colour distance between two pictures, in steps of 8 bit.
fn difference(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    let sum: u32 = a
        .as_raw()
        .iter()
        .zip(b.as_raw())
        .map(|(a, b)| u32::from(a.abs_diff(*b)))
        .sum();
    sum as f32 / (a.width() * a.height()) as f32
}

/// Broken arithmetic ends up as black holes, which nothing in these bright scenes explains.
fn assert_no_holes(image: &image::RgbaImage, context: &str) {
    let holes = image
        .pixels()
        .filter(|p| p.0[0] < 4 && p.0[1] < 4 && p.0[2] < 4)
        .count();
    assert_eq!(holes, 0, "{context}: black pixels");
}

fn play(renderer: &mut Renderer, mut frame: SceneFrame, frames: u32) -> image::RgbaImage {
    for _ in 0..frames {
        renderer
            .render(&frame, &mut |_| {})
            .expect("rendering failed");
        frame.bursts.clear();
        frame.time += frame.dt;
    }
    renderer.capture().expect("capture failed")
}

fn pond(level: f32) -> StaticScene {
    let mut scene = floor();
    scene.water = vec![WaterBody {
        center: Vec2::ZERO,
        half_extent: Vec2::splat(12.0),
        level,
    }];
    scene.waterfalls = vec![Waterfall {
        top: Vec3::new(4.0, 6.0, -6.0),
        bottom: Vec3::new(4.0, level, -5.0),
        width: 3.0,
    }];
    scene
}

#[test]
fn grass_grows_on_every_preset() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Low)) else {
        return;
    };
    let mut scene = floor();
    for i in 0..14_000u32 {
        let (x, z) = ((i % 100) as f32, (i / 100) as f32);
        let seed = (i as f32 * 0.618).fract();
        scene.grass.push(GrassBlade {
            position: [(x + seed) * 0.08 - 4.0, 0.0, 2.0 - (z + seed * 0.7) * 0.05],
            height: 0.4,
            yaw: seed * 6.0,
            seed,
            tall: 0.0,
            flower: 0.0,
        });
    }
    for preset in PRESETS {
        renderer.apply_settings(&GraphicsSettings::preset(preset));
        renderer.load_static(&floor()).unwrap();
        let bare = mean(&show(&mut renderer, &frame()), 40..120, 60..80);
        renderer.load_static(&scene).unwrap();
        let image = show(&mut renderer, &frame());
        let grown = mean(&image, 40..120, 60..80);
        assert_no_holes(&image, &format!("{preset:?}"));
        assert!(
            grown.y - grown.x > bare.y - bare.x + 15.0,
            "{preset:?}: {grown} should be greener than {bare}"
        );
    }
}

#[test]
fn water_covers_the_floor_and_the_lens() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::Low)) else {
        return;
    };
    for preset in PRESETS {
        renderer.apply_settings(&GraphicsSettings::preset(preset));
        renderer.load_static(&floor()).unwrap();
        let dry = show(&mut renderer, &frame());
        renderer.load_static(&pond(0.7)).unwrap();
        let wet = show(&mut renderer, &frame());
        assert_no_holes(&wet, &format!("{preset:?} above"));
        let (floor, water) = (mean(&dry, 0..60, 60..85), mean(&wet, 0..60, 60..85));
        assert!(
            water.z - water.x > floor.z - floor.x + 20.0,
            "{preset:?}: {water} should be bluer than {floor}"
        );

        renderer.load_static(&pond(3.0)).unwrap();
        let mut frame = frame();
        for pitch in [-0.3, 0.6] {
            frame.camera.rotation = Quat::from_rotation_x(pitch);
            let image = show(&mut renderer, &frame);
            assert_no_holes(&image, &format!("{preset:?} below"));
            let c = mean(&image, 0..160, 0..90);
            assert!(
                c.y > c.x + 20.0 && c.z > c.x + 20.0,
                "{preset:?}: {c} is not under water"
            );
        }
        // The surface cuts the picture in two.
        frame.camera.rotation = Quat::IDENTITY;
        frame.camera.position.y = 3.0;
        assert_no_holes(
            &show(&mut renderer, &frame),
            &format!("{preset:?} at the surface"),
        );
    }
}

#[test]
fn walkers_leave_ripples() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::High)) else {
        return;
    };
    renderer.load_static(&pond(0.7)).unwrap();
    let calm = play(&mut renderer, frame(), 14);
    renderer.load_static(&pond(0.7)).unwrap();
    let mut wading = frame();
    wading.displacers = vec![Displacer {
        position: Vec3::ZERO,
        radius: 0.54,
        velocity: Vec3::X * 3.0,
    }];
    let rippled = play(&mut renderer, wading, 14);
    let change = difference(&calm, &rippled);
    assert!(change > 0.5, "the surface did not react: {change}");
}

#[test]
fn every_effect_is_visible() {
    use FxKind::*;
    let settings = GraphicsSettings {
        bloom: false,
        ..GraphicsSettings::preset(Preset::High)
    };
    let Some(mut renderer) = renderer(&settings) else {
        return;
    };
    renderer.load_static(&floor()).unwrap();
    let empty = play(&mut renderer, frame(), 24);
    let kinds = [
        FootDust,
        LandDust,
        SlideDust,
        GrassClippings,
        WaterSplash,
        WaterRing,
        Drips,
        Bubbles,
        StoneChips,
        MetalSparks,
        AetherBurst,
        ParryFlash,
        DodgeAfterimage,
        TelegraphGlint,
        MuzzleFlashBlue,
        MuzzleFlashRed,
        HealMotes,
        Explosion,
        Collapse,
        GrappleSpark,
    ];
    for kind in kinds {
        // Loading a scene removes what the last effect left behind.
        renderer.load_static(&floor()).unwrap();
        let mut acted = frame();
        let position = Vec3::new(0.0, 0.8, 1.5);
        acted.bursts = vec![FxBurst {
            kind,
            position,
            direction: Vec3::Y,
            scale: 1.0,
        }];
        let image = play(&mut renderer, acted, 3);
        assert_no_holes(&image, &format!("{kind:?}"));
        let change = difference(&empty, &image);
        assert!(change > 0.05, "{kind:?} is invisible: {change}");
    }
}

#[test]
fn ribbons_and_motes_are_visible() {
    let Some(mut renderer) = renderer(&GraphicsSettings::preset(Preset::High)) else {
        return;
    };
    renderer.load_static(&floor()).unwrap();
    let empty = show(&mut renderer, &frame());
    let along = |i: i32| Vec3::new(i as f32 * 0.2, 1.0, 1.0);
    for kind in [
        RibbonKind::SwordTrail,
        RibbonKind::EnergyBeam,
        RibbonKind::Tracer,
    ] {
        let width = if kind == RibbonKind::SwordTrail {
            Vec3::Y * 0.6
        } else {
            Vec3::ZERO
        };
        let points = (-5..=5)
            .map(|i| (along(i), along(i) + width, (5 - i) as f32 / 10.0))
            .collect();
        let mut drawn = frame();
        drawn.ribbons = vec![Ribbon {
            kind,
            points,
            color: Vec3::new(0.5, 2.0, 4.6),
        }];
        let image = show(&mut renderer, &drawn);
        assert_no_holes(&image, &format!("{kind:?}"));
        let change = difference(&empty, &image);
        assert!(change > 1.0, "{kind:?} is invisible: {change}");
    }
    let mut scene = floor();
    scene.ambient_motes = vec![(Vec3::new(-5.0, 0.0, -8.0), Vec3::new(5.0, 4.0, 4.0))];
    renderer.load_static(&scene).unwrap();
    let image = show(&mut renderer, &frame());
    assert_no_holes(&image, "motes");
    let change = difference(&empty, &image);
    assert!(change > 0.05, "no motes: {change}");
}
