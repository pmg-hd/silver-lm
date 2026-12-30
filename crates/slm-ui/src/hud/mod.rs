//! Heads-up display: almost nothing, almost never.

mod combat;
mod dialogue;
mod quests;
mod prompts;
mod story;
mod vitals;

use glam::{Mat4, Vec2, Vec3, Vec4Swizzles};
use slm_core::i18n::Localizer;
use slm_core::input::InputDevice;
use slm_core::ui_model::HudModel;

use crate::draw::{Canvas, Rect, Shape};
use crate::theme::BLACK;

/// Where a world point falls on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Projected {
    pub at: Vec2,
    /// In front of the camera and inside the picture.
    pub visible: bool,
}

pub struct View {
    pub matrix: Mat4,
    pub size: Vec2,
}

impl View {
    pub fn project(&self, world: Vec3) -> Projected {
        let clip = self.matrix * world.extend(1.0);
        let behind = clip.w <= 0.01;
        // Mirrored behind the camera, so clamping to an edge still points the right way.
        let ndc = clip.xy() / clip.w.abs().max(0.01) * if behind { 1e3 } else { 1.0 };
        let at = Vec2::new(0.5 + ndc.x * 0.5, 0.5 - ndc.y * 0.5) * self.size;
        let inside = ndc.abs().cmple(Vec2::splat(1.0)).all();
        Projected {
            at,
            visible: !behind && inside,
        }
    }

    /// Direction of a horizontal world vector as seen from above: 0 = ahead, clockwise.
    pub fn bearing(&self, direction: Vec3) -> f32 {
        let right = self.matrix.row(0).xyz().normalize_or_zero();
        let forward = self.matrix.row(3).xyz().normalize_or_zero();
        direction.dot(right).atan2(direction.dot(forward))
    }

    /// Keeps a marker inside the safe area. The second value is the direction it was pushed from,
    /// zero when it was already inside.
    pub fn clamp(&self, p: Projected, margin: Vec2) -> (Vec2, Vec2) {
        let half = self.size * 0.5;
        let from_center = p.at - half;
        let limit = half - margin;
        let excess = (from_center.abs() / limit).max_element();
        if excess <= 1.0 && p.visible {
            return (p.at, Vec2::ZERO);
        }
        let inside = from_center / excess.max(1.0);
        (half + inside, from_center.normalize_or_zero())
    }
}

pub struct HudCx<'a> {
    pub canvas: &'a mut Canvas,
    pub text: &'a Localizer,
    pub model: &'a HudModel,
    pub view: View,
    pub device: InputDevice,
    pub subtitles: bool,
    /// Factor chosen by the player for subtitles and the words of prompts.
    pub subtitle_size: f32,
    pub subtitle_background: bool,
    pub time: f32,
    pub dt: f32,
    pub logo_aspect: f32,
}

#[derive(Default)]
pub struct Hud {
    vitals: vitals::Vitals,
    prompts: prompts::Prompts,
    combat: combat::Combat,
    story: story::Story,
    /// Copy of the last model while playing, so a paused HUD can fade out instead of vanishing.
    last: HudModel,
}

impl Hud {
    /// Forgets animation state, for a new game or a restart.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn remember(&mut self, model: &HudModel) {
        self.last.clone_from(model);
    }

    pub fn last(&self) -> HudModel {
        self.last.clone()
    }

    pub fn run(&mut self, cx: &mut HudCx<'_>) {
        if cx.model.conversation.is_some() {
            cx.canvas.snap = true;
            dialogue::draw(cx);
            return;
        }
        cx.canvas.snap = false;
        self.combat.low_health(cx);
        self.combat.world_markers(cx);
        self.prompts.run(cx);
        cx.canvas.snap = true;
        self.vitals.run(cx);
        self.combat.boss(cx);
        quests::draw(cx);
        letterbox(cx);
        self.story.run(cx);
    }
}

/// Height of one cinematic bar.
fn bar_height(cx: &HudCx<'_>) -> f32 {
    cx.canvas.size.y * 0.105 * cx.model.letterbox.clamp(0.0, 1.0)
}

fn letterbox(cx: &mut HudCx<'_>) {
    let h = bar_height(cx);
    if h < 0.5 {
        return;
    }
    let Vec2 { x: w, y: bottom } = cx.canvas.size;
    cx.canvas
        .add(Shape::rect(Rect::new(-2.0, -2.0, w + 4.0, h + 2.0)).fill(BLACK));
    cx.canvas
        .add(Shape::rect(Rect::new(-2.0, bottom - h, w + 4.0, h + 2.0)).fill(BLACK));
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::{proj::directx, view};

    use super::*;

    fn camera() -> View {
        let matrix = directx::perspective(1.0, 16.0 / 9.0, 0.1, 500.0)
            * view::look_at_mat4(Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, Vec3::Y);
        View {
            matrix,
            size: Vec2::new(1920.0, 1080.0),
        }
    }

    #[test]
    fn projection_matches_the_picture() {
        let view = camera();
        let center = view.project(Vec3::ZERO);
        assert!(center.visible && center.at.distance(Vec2::new(960.0, 540.0)) < 0.01);
        assert!(view.project(Vec3::X).at.x > 960.0);
        assert!(view.project(Vec3::Y).at.y < 540.0);
        assert!(!view.project(Vec3::new(0.0, 0.0, 9.0)).visible);
    }

    #[test]
    fn bearing_is_clockwise_from_ahead() {
        let view = camera();
        assert!(view.bearing(Vec3::NEG_Z).abs() < 1e-3);
        assert!((view.bearing(Vec3::X) - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        assert!(view.bearing(Vec3::new(0.01, 0.0, 1.0)) > 3.0);
    }

    #[test]
    fn markers_behind_the_camera_go_to_the_right_edge() {
        let view = camera();
        let margin = Vec2::splat(80.0);
        let (at, push) = view.clamp(view.project(Vec3::new(3.0, 0.0, 9.0)), margin);
        assert!(at.x > 1500.0 && push.x > 0.5, "{at} {push}");
        let (at, push) = view.clamp(view.project(Vec3::ZERO), margin);
        assert_eq!((at.round(), push), (Vec2::new(960.0, 540.0), Vec2::ZERO));
    }

    #[test]
    fn style_selector_clears_during_story_scenes() {
        use crate::text::FontSet;
        use slm_core::i18n::Language;
        use slm_core::ui_model::{Card, Speaker, Subtitle};
        use slm_core::view::CombatStyle;

        let mut vitals = vitals::Vitals::default();
        let mut canvas = Canvas::new(FontSet::load().unwrap());
        let text = Localizer::load(Language::Spanish).unwrap();
        let mut visible = |model: &HudModel| {
            canvas.begin((1280, 720));
            vitals.run(&mut HudCx {
                canvas: &mut canvas,
                text: &text,
                model,
                view: camera(),
                device: InputDevice::KeyboardMouse,
                subtitles: true,
                subtitle_size: 1.0,
                subtitle_background: false,
                time: 0.0,
                dt: 1.0 / 60.0,
                logo_aspect: 1.0,
            });
            !canvas.instances.is_empty()
        };
        let mut model = HudModel {
            health: 1.0,
            style: Some(CombatStyle::Sword),
            ..Default::default()
        };
        assert!(visible(&model));
        model.subtitle = Some(Subtitle {
            speaker: Speaker::Soren,
            key: "speaker.soren",
            time: 0.5,
            duration: 2.0,
        });
        assert!(!visible(&model));
        model.subtitle = None;
        model.letterbox = 0.5;
        assert!(!visible(&model));
        model.letterbox = 0.0;
        model.card = Some(Card {
            title_key: "speaker.soren",
            subtitle_key: None,
            time: 1.0,
            duration: 2.0,
        });
        assert!(!visible(&model));
        model.card = None;
        assert!(visible(&model));
        model.style = None;
        assert!(!visible(&model));
    }

    #[test]
    fn defence_cues_have_no_lead_in_or_tail() {
        use crate::text::FontSet;
        use slm_core::i18n::Language;
        use slm_core::input::Buttons;
        use slm_core::ui_model::{Prompt, PromptAnchor, PromptGlyph, Warning};

        let mut hud = Hud::default();
        let mut canvas = Canvas::new(FontSet::load().unwrap());
        let text = Localizer::load(Language::Spanish).unwrap();
        let mut frame = |model: &HudModel, time| {
            canvas.begin((1920, 1080));
            let mut cx = HudCx {
                canvas: &mut canvas,
                text: &text,
                model,
                view: camera(),
                device: InputDevice::KeyboardMouse,
                subtitles: false,
                subtitle_size: 1.0,
                subtitle_background: false,
                time,
                dt: 1.0 / 60.0,
                logo_aspect: 1.0,
            };
            hud.combat.world_markers(&mut cx);
            hud.prompts.run(&mut cx);
            bytemuck::cast_slice::<_, u8>(&canvas.instances).to_vec()
        };
        let mut model = HudModel::default();
        for action in [Buttons::PARRY, Buttons::DODGE] {
            model.prompts.push(Prompt {
                id: 1,
                glyph: PromptGlyph::Press(action),
                anchor: PromptAnchor::BesidePlayer,
                label: None,
                alpha: 1.0,
                ring: None,
            });
            let first = frame(&model, 0.0);
            assert!(!first.is_empty());
            assert_eq!(first, frame(&model, 0.2));
            model.prompts.clear();
            assert!(frame(&model, 0.22).is_empty());
        }
        model.warnings.push(Warning {
            pos: Vec3::X,
            left: 0.17,
            unblockable: false,
        });
        let first = frame(&model, 1.0);
        assert!(!first.is_empty());
        model.warnings[0].left = 0.01;
        assert_eq!(first, frame(&model, 1.16));
        model.warnings.clear();
        assert!(frame(&model, 1.18).is_empty());
    }
}
