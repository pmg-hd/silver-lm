//! Shared contracts between every subsystem of *Silver and the Last Meridian*.
//!
//! This crate holds plain data only: no GPU, no physics, no audio device. The simulation
//! (`slm-game`) produces a [`view::GameView`] every tick; the application crate translates it
//! into a [`scene::SceneFrame`] for the renderer, HUD data for the UI and an
//! [`audio::AudioState`] for the music system.
//!
//! Conventions used everywhere:
//! * right-handed, **Y up**, **-Z forward**, metres, seconds, radians;
//! * characters stand with their origin between the feet and face **-Z** in model space;
//! * colours are linear RGB unless a name says otherwise.

pub mod assets;
pub mod audio;
pub mod duet;
pub mod events;
pub mod i18n;
pub mod input;
pub mod material;
pub mod math;
pub mod mesh;
pub mod people;
pub mod scene;
pub mod settings;
pub mod talents;
pub mod ui_model;
pub mod view;

pub use glam;
