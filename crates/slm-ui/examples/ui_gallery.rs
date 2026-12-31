//! Renders every screen and HUD situation to PNG files without a window.
//!
//! ```text
//! cargo run -p slm-ui --example ui_gallery -- <output dir> [name filter] [--unorm]
//! ```
//! Uses the renderer's sRGB output format; `--unorm` draws to a plain target, which must look the
//! same. Screens are reached the way a player would, with input only, so the gallery doubles as a
//! walk through the navigation.

use std::path::PathBuf;

use anyhow::{Context, Result};
use glam::camera::rh::{proj::directx, view};
use glam::{Mat4, Vec2, Vec3};
use slm_core::i18n::{Language, Localizer};
use slm_core::input::{Buttons, InputDevice, InputFrame, Pointer};
use slm_core::settings::{Settings, SubtitleSize};
use slm_core::ui_model::*;
use slm_core::view::CombatStyle;
use slm_ui::{Screen, Ui, UiPaint, UiUpdate};
use wgpu::util::DeviceExt;

const DT: f32 = 1.0 / 60.0;

struct Stage {
    device: wgpu::Device,
    queue: wgpu::Queue,
    ui: Ui,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    scene: wgpu::Texture,
    backdrop: wgpu::Texture,
    target: wgpu::Texture,
    settings: Settings,
    device_kind: InputDevice,
    pointer: Pointer,
    hud: HudModel,
    out: PathBuf,
    filter: Option<String>,
    /// Frames updated and the time they took.
    updates: (u32, std::time::Duration),
}

fn camera(size: (u32, u32)) -> Mat4 {
    directx::perspective(0.95, size.0 as f32 / size.1 as f32, 0.1, 300.0)
        * view::look_at_mat4(Vec3::new(0.0, 2.2, 5.5), Vec3::new(0.0, 1.4, 0.0), Vec3::Y)
}

fn texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &image::RgbaImage,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        image.as_raw(),
    )
}

/// The upper part of the key art cropped to the screen: bright sky, stone and fine detail, the
/// hardest background the interface has to survive.
fn key_art(size: (u32, u32)) -> Result<image::RgbaImage> {
    let path = slm_core::assets::root().join("../docs/concept/silver.jpeg");
    let art = image::open(&path)
        .with_context(|| path.display().to_string())?
        .into_rgb8();
    let height = (art.width() * size.1 / size.0).min(art.height());
    let crop = image::imageops::crop_imm(&art, 0, 130, art.width(), height).to_image();
    let crop =
        image::imageops::resize(&crop, size.0, size.1, image::imageops::FilterType::Triangle);
    Ok(image::DynamicImage::ImageRgb8(crop).into_rgba8())
}

/// A dark interior for the opposite case.
fn sanctum(size: (u32, u32)) -> image::RgbaImage {
    image::RgbaImage::from_fn(size.0, size.1, |x, y| {
        let p = Vec2::new(x as f32 / size.0 as f32, y as f32 / size.1 as f32);
        let shaft = (-((p.x - 0.62 - (0.5 - p.y) * 0.22) * 7.0).powi(2)).exp() * (1.1 - p.y);
        let floor = ((p.y - 0.68) * 3.0).clamp(0.0, 1.0) * 0.25;
        let columns = ((p.x * 22.0).sin() * 0.5 + 0.5).powi(6) * 0.08 * (1.0 - p.y);
        let v = Vec3::new(0.05, 0.075, 0.12)
            + Vec3::new(0.75, 0.82, 0.88) * shaft * 0.7
            + Vec3::new(0.35, 0.33, 0.30) * floor
            + Vec3::splat(columns);
        let [r, g, b] = (v.clamp(Vec3::ZERO, Vec3::ONE) * 255.0)
            .to_array()
            .map(|c| c as u8);
        image::Rgba([r, g, b, 255])
    })
}

impl Stage {
    fn new(size: (u32, u32), out: PathBuf, filter: Option<String>, srgb: bool) -> Result<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let format = if srgb {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let start = std::time::Instant::now();
        let ui = Ui::new(&device, &queue, format, Localizer::load(Language::English)?)?;
        println!("interface created in {:?}", start.elapsed());
        let art = key_art(size)?;
        let (scene, backdrop, target) = surfaces(&device, &queue, &art, format);
        Ok(Self {
            device,
            queue,
            ui,
            format,
            size,
            scene,
            backdrop,
            target,
            settings: Settings::default(),
            device_kind: InputDevice::KeyboardMouse,
            pointer: Pointer {
                position: Vec2::new(size.0 as f32, size.1 as f32) * 0.5,
                ..Default::default()
            },
            hud: HudModel {
                health: 1.0,
                aether: 1.0,
                vials: 3,
                ..Default::default()
            },
            out,
            filter,
            updates: Default::default(),
        })
    }

    fn background(&mut self, image: &image::RgbaImage) {
        self.size = image.dimensions();
        (self.scene, self.backdrop, self.target) =
            surfaces(&self.device, &self.queue, image, self.format);
    }

    fn step(&mut self, held: Buttons, pressed: Buttons) {
        let input = InputFrame {
            held,
            pressed,
            device: self.device_kind,
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let commands = self.ui.update(UiUpdate {
            input: &input,
            pointer: self.pointer,
            any_key: false,
            device: self.device_kind,
            settings: &mut self.settings,
            hud: &self.hud,
            view_proj: camera(self.size),
            size: self.size,
            dt: DT,
        });
        self.updates.0 += 1;
        self.updates.1 += start.elapsed();
        self.pointer.pressed = false;
        self.pointer.moved = false;
        for command in commands {
            if !matches!(command, slm_ui::UiCommand::Sound(_)) {
                println!("  command: {command:?}");
            }
        }
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT).round() as i32 {
            self.step(Buttons::empty(), Buttons::empty());
        }
    }

    fn press(&mut self, button: Buttons) {
        self.step(button, button);
        self.wait(0.12);
    }

    fn times(&mut self, button: Buttons, n: usize) {
        for _ in 0..n {
            self.press(button);
        }
    }

    fn shot(&mut self, name: &str) -> Result<()> {
        if self
            .filter
            .as_ref()
            .is_some_and(|f| !name.contains(f.as_str()))
        {
            return Ok(());
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.scene.as_image_copy(),
            self.target.as_image_copy(),
            self.scene.size(),
        );
        let target = self.target.create_view(&Default::default());
        let backdrop = self.backdrop.create_view(&Default::default());
        self.ui.paint(UiPaint {
            device: &self.device,
            queue: &self.queue,
            encoder: &mut encoder,
            target: &target,
            backdrop: &backdrop,
            size: self.size,
        });
        let row = (self.size.0 * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * self.size.1),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        self.queue.submit([encoder.finish()]);
        buffer.map_async(wgpu::MapMode::Read, .., |r| r.expect("readable buffer"));
        self.device.poll(wgpu::PollType::wait_indefinitely())?;
        let data = buffer.get_mapped_range(..)?;
        let mut pixels = Vec::with_capacity((self.size.0 * self.size.1 * 4) as usize);
        for line in data.chunks(row as usize) {
            pixels.extend_from_slice(&line[..(self.size.0 * 4) as usize]);
        }
        let image = image::RgbaImage::from_raw(self.size.0, self.size.1, pixels)
            .context("captured image size")?;
        let path = self.out.join(format!("{name}.png"));
        image::DynamicImage::ImageRgba8(image)
            .into_rgb8()
            .save(&path)?;
        println!("{}", path.display());
        Ok(())
    }

    /// Point of the world that the camera sees at `screen` (0..1, y down), `depth` metres away.
    fn world_at(&self, screen: Vec2, depth: f32) -> Vec3 {
        let inverse = camera(self.size).inverse();
        let ndc = Vec2::new(screen.x * 2.0 - 1.0, 1.0 - screen.y * 2.0);
        let near = inverse.project_point3(ndc.extend(0.0));
        let far = inverse.project_point3(ndc.extend(1.0));
        near + (far - near).normalize() * depth
    }

    fn hover(&mut self, x: f32, y: f32) {
        self.pointer.position = Vec2::new(self.size.0 as f32 * x, self.size.1 as f32 * y);
        self.pointer.moved = true;
    }
}

fn surfaces(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    image: &image::RgbaImage,
    format: wgpu::TextureFormat,
) -> (wgpu::Texture, wgpu::Texture, wgpu::Texture) {
    // Same idea as the renderer: a small, strongly blurred copy.
    let small = image::imageops::resize(
        image,
        (image.width() / 12).max(1),
        (image.height() / 12).max(1),
        image::imageops::FilterType::Triangle,
    );
    let blurred = image::imageops::blur(&small, 3.0);
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: image.width(),
            height: image.height(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    (
        texture(device, queue, image, format),
        texture(device, queue, &blurred, format),
        target,
    )
}

fn prompt(id: u32, anchor: PromptAnchor, glyph: PromptGlyph) -> Prompt {
    Prompt {
        id,
        anchor,
        glyph,
        label: None,
        alpha: 1.0,
        ring: None,
    }
}

fn menus(stage: &mut Stage, tag: &str, full: bool) -> Result<()> {
    let ok = Buttons::UI_ACCEPT;
    let down = Buttons::UI_DOWN;
    if stage.ui.screen() == Screen::Loading {
        for i in 0..90 {
            stage.ui.set_loading(i as f32 / 130.0);
            stage.step(Buttons::empty(), Buttons::empty());
        }
        stage.shot(&format!("{tag}_loading"))?;
        stage.ui.show(Screen::Title);
        stage.wait(1.5);
        stage.shot(&format!("{tag}_title_reveal"))?;
        stage.wait(3.1);
        stage.shot(&format!("{tag}_title_press"))?;
        stage.press(ok);
    } else {
        stage.ui.show(Screen::Title);
    }
    stage.wait(1.6);
    stage.shot(&format!("{tag}_title_menu"))?;
    stage.press(down);
    stage.press(ok);
    stage.wait(1.2);
    let next = if stage.device_kind == InputDevice::KeyboardMouse {
        Buttons::INTERACT
    } else {
        Buttons::GRAPPLE
    };
    stage.shot(&format!("{tag}_options_graphics"))?;
    if full {
        stage.times(down, 5);
        stage.wait(0.8);
        stage.shot(&format!("{tag}_options_graphics_reflections"))?;
        stage.times(down, 10);
        stage.wait(0.8);
        stage.shot(&format!("{tag}_options_graphics_end"))?;
    }
    stage.press(next);
    stage.wait(0.8);
    if full {
        stage.shot(&format!("{tag}_options_audio"))?;
    }
    stage.press(next);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_options_controls"))?;
    stage.times(down, 12);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_options_bindings"))?;
    stage.press(down);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_options_bindings_pistols"))?;
    stage.times(down, 3);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_options_bindings_guard"))?;
    stage.press(next);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_options_gameplay"))?;
    if full {
        stage.press(next);
        stage.wait(0.8);
        stage.shot(&format!("{tag}_options_language"))?;
    }
    stage.press(Buttons::UI_BACK);
    stage.wait(0.6);
    stage.press(down);
    stage.press(ok);
    if full {
        stage.wait(3.5);
        stage.shot(&format!("{tag}_credits_start"))?;
        for _ in 0..85 {
            stage.step(down, Buttons::empty());
        }
        stage.wait(0.6);
        stage.shot(&format!("{tag}_credits_middle"))?;
        for _ in 0..240 {
            stage.step(down, Buttons::empty());
        }
        stage.wait(0.6);
        stage.shot(&format!("{tag}_credits_end"))?;
    }
    stage.press(Buttons::UI_BACK);
    stage.wait(0.6);
    // Begin, then pause.
    stage.times(Buttons::UI_UP, 2);
    stage.press(ok);
    stage.wait(1.0);
    assert_eq!(stage.ui.screen(), Screen::Playing);
    stage.press(Buttons::PAUSE);
    stage.wait(1.2);
    assert_eq!(stage.ui.screen(), Screen::Pause);
    stage.shot(&format!("{tag}_pause"))?;
    {
        use slm_core::talents::{Palette, Talent::*};
        let saved = stage.hud.talents;
        let mut p = Palette {
            safe: true,
            rest: true,
            market: true,
            vials: 2,
            ..Default::default()
        };
        p.book.dawn = true;
        p.book.monsoon = true;
        p.book.coins = 142;
        p.book.flasks = 3;
        p.book.mana = 55;
        for t in [Echo, Bond, Frost] {
            p.book.learn(t);
        }
        stage.hud.talents = p;
        stage.press(down);
        stage.press(ok);
        stage.wait(0.65);
        assert_eq!(stage.ui.screen(), Screen::Talents);
        stage.shot(&format!("{tag}_talents_tree"))?;
        for tab in ["gear", "shop"] {
            stage.press(Buttons::INTERACT | Buttons::GRAPPLE);
            stage.wait(0.45);
            stage.shot(&format!("{tag}_talents_{tab}"))?;
        }
        stage.press(Buttons::UI_BACK);
        stage.wait(0.5);
        stage.hud.talents = saved;
    }
    stage.times(down, 3);
    stage.press(ok);
    stage.wait(0.8);
    stage.shot(&format!("{tag}_confirm"))?;
    stage.press(Buttons::UI_BACK);
    stage.press(Buttons::PAUSE);
    stage.wait(1.0);
    assert_eq!(stage.ui.screen(), Screen::Playing);
    Ok(())
}

fn hud(stage: &mut Stage, tag: &str) -> Result<()> {
    if stage.ui.screen() != Screen::Playing {
        stage.ui.show(Screen::Playing);
    }
    let player = stage.world_at(Vec2::new(0.5, 0.62), 5.2);
    let base = HudModel {
        health: 1.0,
        aether: 1.0,
        vials: 3,
        player_anchor: player,
        ..Default::default()
    };
    let line = |speaker, key, time| {
        Some(Subtitle {
            speaker,
            key,
            time,
            duration: 4.0,
        })
    };

    // Exploring: nothing at all on screen, then the ladder of hints.
    stage.hud = base.clone();
    stage.wait(6.0);
    stage.shot(&format!("{tag}_hud_calm"))?;
    let ledge = stage.world_at(Vec2::new(0.30, 0.42), 9.0);
    stage.hud = HudModel {
        prompts: vec![
            prompt(
                1,
                PromptAnchor::World(ledge),
                PromptGlyph::Press(Buttons::JUMP),
            ),
            Prompt {
                label: Some("bind.look"),
                ..prompt(2, PromptAnchor::BesidePlayer, PromptGlyph::Look)
            },
            prompt(
                3,
                PromptAnchor::World(stage.world_at(Vec2::new(0.72, 0.30), 9.0)),
                PromptGlyph::Move,
            ),
            Prompt {
                label: Some("bind.crouch"),
                ..prompt(
                    4,
                    PromptAnchor::World(stage.world_at(Vec2::new(0.70, 0.72), 7.0)),
                    PromptGlyph::Combo(Buttons::DODGE, Buttons::CROUCH),
                )
            },
            prompt(
                5,
                PromptAnchor::World(stage.world_at(Vec2::new(-0.4, 0.5), 7.0)),
                PromptGlyph::Press(Buttons::INTERACT),
            ),
        ],
        grapple: Some(GrappleMarker {
            position: stage.world_at(Vec2::new(0.5, 0.2), 14.0),
            ready: 1.0,
        }),
        ..base.clone()
    };
    stage.wait(1.5);
    stage.shot(&format!("{tag}_hud_prompts"))?;

    // A fight with everything visible.
    let mut enemies = vec![
        EnemyBar {
            id: 1,
            position: stage.world_at(Vec2::new(0.60, 0.34), 7.0),
            health: 0.62,
            stagger: 0.7,
            targeted: true,
            attack: None,
            alert_flash: 0.0,
            awareness: None,
        },
        EnemyBar {
            id: 2,
            position: stage.world_at(Vec2::new(0.24, 0.40), 9.0),
            health: 0.9,
            stagger: 0.2,
            targeted: false,
            attack: Some(Warning {
                pos: stage.world_at(Vec2::new(0.24, 0.46), 9.0),
                left: 0.15,
                unblockable: false,
            }),
            alert_flash: 0.0,
            awareness: None,
        },
        EnemyBar {
            id: 3,
            position: stage.world_at(Vec2::new(0.84, 0.36), 9.0),
            health: 1.0,
            stagger: 0.0,
            targeted: false,
            attack: None,
            alert_flash: 0.0,
            awareness: Some(0.55),
        },
        EnemyBar {
            id: 4,
            position: stage.world_at(Vec2::new(0.13, 0.30), 9.0),
            health: 1.0,
            stagger: 0.0,
            targeted: false,
            attack: None,
            alert_flash: 0.0,
            awareness: Some(0.12),
        },
    ];
    stage.hud = HudModel {
        in_combat: true,
        style: Some(CombatStyle::Sword),
        styles_unlocked: 3,
        enemies: enemies.clone(),
        lock_on: Some(stage.world_at(Vec2::new(0.60, 0.50), 7.0)),
        prompts: vec![prompt(
            9,
            PromptAnchor::World(stage.world_at(Vec2::new(0.68, 0.50), 7.0)),
            PromptGlyph::Press(Buttons::PARRY),
        )],
        threats: vec![
            (player + Vec3::new(-4.0, 0.0, 3.0), 0.9),
            (player + Vec3::new(1.0, 0.0, -5.0), 0.6),
        ],
        warnings: vec![
            Warning {
                pos: player + Vec3::new(1.5, 0.0, 4.0),
                left: 0.16,
                unblockable: false,
            },
            Warning {
                pos: player + Vec3::new(5.0, 0.0, 1.0),
                left: 0.1,
                unblockable: true,
            },
        ],
        subtitle: line(Speaker::Silver, "options.hints.help", 1.0),
        health: 0.82,
        aether: 0.6,
        ..base.clone()
    };
    stage.wait(1.2);
    enemies[0].health = 0.4;
    stage.hud.enemies = enemies.clone();
    stage.hud.health = 0.55;
    stage.hud.aether = 0.45;
    stage.wait(0.35);
    stage.shot(&format!("{tag}_hud_combat"))?;
    stage.hud.subtitle = None;
    stage.wait(0.15);
    stage.shot(&format!("{tag}_hud_combat_style"))?;
    stage.hud.style = Some(CombatStyle::Unarmed);
    stage.wait(0.15);
    stage.shot(&format!("{tag}_hud_combat_style_unarmed"))?;
    {
        use slm_core::talents::Talent::{Echo, Frost};
        let p = &mut stage.hud.talents;
        p.book.dawn = true;
        p.book.learn(Echo);
        p.book.learn(Frost);
        p.book.coins = 56;
        p.book.mana = 53;
        p.book.flasks = 2;
        p.book.mana_key = true;
        p.companion = 8.5;
        p.channel = Some((Frost, 0.65));
        stage.wait(0.3);
        stage.shot(&format!("{tag}_talents_cast"))?;
    }

    // Boss, low health, aiming.
    stage.hud = HudModel {
        in_combat: true,
        style: Some(CombatStyle::Pistols),
        styles_unlocked: 3,
        health: 0.18,
        aether: 0.9,
        vials: 1,
        boss: Some(BossBar {
            name_key: "speaker.trooper",
            health: 0.7,
            stagger: 0.55,
        }),
        reticle: Some(Reticle {
            target: stage.world_at(Vec2::new(0.56, 0.44), 9.0),
            on_enemy: true,
            spread: 0.3,
        }),
        prompts: vec![Prompt {
            ring: Some(0.4),
            label: Some("bind.grapple"),
            ..prompt(
                12,
                PromptAnchor::BesidePlayer,
                PromptGlyph::Hold(Buttons::GRAPPLE),
            )
        }],
        subtitle: line(Speaker::Soren, "options.anti_aliasing.help", 1.0),
        ..base.clone()
    };
    stage.wait(1.6);
    stage.shot(&format!("{tag}_hud_boss"))?;

    // Under water, with a grapple point that is still too far.
    stage.hud = HudModel {
        oxygen: Some(0.32),
        grapple: Some(GrappleMarker {
            position: stage.world_at(Vec2::new(0.3, 0.3), 14.0),
            ready: 0.0,
        }),
        subtitle: line(Speaker::Echo, "options.reflections.high", 1.0),
        reticle: Some(Reticle {
            target: stage.world_at(Vec2::new(0.62, 0.40), 9.0),
            on_enemy: false,
            spread: 0.0,
        }),
        ..base.clone()
    };
    stage.wait(1.5);
    stage.shot(&format!("{tag}_hud_water"))?;
    stage.settings.gameplay.subtitle_size = SubtitleSize::ExtraLarge;
    stage.settings.gameplay.subtitle_background = true;
    stage.wait(0.1);
    stage.shot(&format!("{tag}_hud_large_subtitles"))?;
    stage.settings.gameplay = Default::default();

    // Cards and letterbox.
    let card = |key, sub, time| {
        Some(Card {
            title_key: key,
            subtitle_key: sub,
            time,
            duration: 5.0,
        })
    };
    for (key, hint, count) in [
        ("card.styles", "card.styles.subtitle", 2),
        ("card.pistols", "card.pistols.subtitle", 3),
    ] {
        stage.hud = HudModel {
            card: card(key, Some(hint), 1.0),
            styles_unlocked: count,
            style: Some(CombatStyle::Unarmed),
            ..base.clone()
        };
        stage.wait(1.0);
        stage.shot(&format!("{tag}_hud_styles_{count}"))?;
    }
    stage.hud = HudModel {
        card: card("options.god_rays", Some("options.shadows"), 0.55),
        ..base.clone()
    };
    stage.wait(1.0);
    stage.shot(&format!("{tag}_hud_card_in"))?;
    stage.hud.card = card("options.god_rays", Some("options.shadows"), 2.2);
    stage.hud.letterbox = 1.0;
    stage.hud.subtitle = line(Speaker::Soren, "options.vsync.help", 1.0);
    stage.wait(1.0);
    stage.shot(&format!("{tag}_hud_card"))?;
    stage.hud = HudModel {
        card: card("card.final", Some("options.shadows"), 4.05),
        ..base
    };
    stage.hud.card.as_mut().unwrap().duration = 9.0;
    stage.wait(1.0);
    stage.shot(&format!("{tag}_hud_final"))?;
    Ok(())
}

fn main() -> Result<()> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let srgb = !args.iter().any(|a| a == "--unorm");
    args.retain(|a| a != "--unorm");
    let out = PathBuf::from(
        args.first()
            .context("usage: ui_gallery <output dir> [filter] [--unorm]")?,
    );
    std::fs::create_dir_all(&out)?;
    let full = (1920, 1080);
    let mut stage = Stage::new(full, out, args.get(1).cloned(), srgb)?;

    menus(&mut stage, "en", true)?;
    hud(&mut stage, "en")?;

    stage.settings.language = Language::Spanish;
    stage.device_kind = InputDevice::XboxPad;
    stage.background(&sanctum(full));
    menus(&mut stage, "es_dark", true)?;
    hud(&mut stage, "es_dark")?;

    stage.settings.language = Language::Japanese;
    stage.device_kind = InputDevice::PlayStationPad;
    stage.background(&key_art(full)?);
    menus(&mut stage, "ja", true)?;
    hud(&mut stage, "ja")?;

    // 720p handheld, with the mouse on a slider.
    stage.settings.language = Language::Spanish;
    stage.device_kind = InputDevice::KeyboardMouse;
    stage.background(&key_art((1280, 720))?);
    menus(&mut stage, "720p_es", false)?;
    hud(&mut stage, "720p_es")?;
    stage.settings.language = Language::Japanese;
    menus(&mut stage, "720p_ja", false)?;
    stage.settings.language = Language::English;
    stage.press(Buttons::PAUSE);
    stage.wait(0.5);
    stage.times(Buttons::UI_DOWN, 2);
    stage.press(Buttons::UI_ACCEPT);
    stage.wait(1.0);
    stage.hover(0.52, 0.55);
    stage.wait(0.6);
    stage.shot("720p_en_options_hover")?;
    stage.times(Buttons::UI_BACK, 2);

    stage.background(&key_art((2560, 1080))?);
    menus(&mut stage, "ultrawide", false)?;
    hud(&mut stage, "ultrawide")?;

    stage.settings.language = Language::Japanese;
    stage.background(&key_art((3840, 2160))?);
    menus(&mut stage, "4k_ja", false)?;
    hud(&mut stage, "4k_ja")?;
    let (frames, time) = stage.updates;
    println!("{frames} updates, {:?} each", time / frames);
    Ok(())
}
