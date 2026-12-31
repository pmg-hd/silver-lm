//! *Silver and the Last Meridian* — application entry point.

// Release builds on Windows do not open a console next to the game window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod access_keys;
mod audio;
mod failure;
mod fx;
mod headless;
mod input;
mod preferences;
mod screenshot;
mod stage;
mod residents;
mod window;

use std::process::ExitCode;

use anyhow::{Context, Result, bail};
use slm_core::i18n::Language;
use slm_core::settings::{Preset, Settings};
use slm_game::scenario::{Drill, Scenario};

const HELP: &str = "\
Silver and the Last Meridian

USAGE: silver [OPTIONS]

  --lang <en|es|ja>          Language for this run
  --preset <low|medium|high|ultra>
                             Graphics preset for this run
  --hero-light <0..1>        Strength of the light that keeps Silver visible
  --arena [leap|counter|throw|waves]
                             Practise fighting groups (default waves); progress is not touched
  --headless                 Let the bot play without a window and save pictures

Headless options:
  --size <WxH>               Picture size (default 1280x720)
  --fps <N>                  Simulated frame rate (default 30)
  --speed <0.05..1>          Slow motion: game seconds per second of film (default 1)
  --checkpoint <NAME>        Checkpoint or test scene (RainCable, RainWall, RainEcho)
  --skip <SECONDS>           Simulate without drawing first
  --seconds <SECONDS>        Length of the capture (default 10)
  --every <N>                Save one PNG every N frames, 0 = none (default 30)
  --out <DIR>                Output folder (default captures)
  --video <FILE.mp4>         Also encode a video with sound (needs ffmpeg)
  --title                    Capture the title screen
  --seed <N>                 Bot seed
";

fn start_log(file: Option<Box<dyn std::io::Write + Send>>) {
    let filter = env_logger::Env::default().default_filter_or("info,wgpu_core=warn,wgpu_hal=error,naga=warn");
    let mut builder = env_logger::Builder::from_env(filter);
    if let Some(file) = file {
        builder.target(env_logger::Target::Pipe(file));
    }
    builder.init();
}

fn main() -> Result<ExitCode> {
    let mut args = std::env::args().skip(1).peekable();
    let mut language = None;
    let mut preset = None;
    let mut hero_light = None;
    let mut headless = false;
    let mut scenario = Scenario::default();
    let mut options = headless::Options::default();
    while let Some(arg) = args.next() {
        let mut value = || args.next().with_context(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--help" | "-h" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            "--lang" => language = Some(Language::from_locale(&value()?)),
            "--preset" => {
                preset = Some(match value()?.as_str() {
                    "low" => Preset::Low,
                    "medium" => Preset::Medium,
                    "high" => Preset::High,
                    "ultra" => Preset::Ultra,
                    other => bail!("unknown preset {other}"),
                });
            }
            "--hero-light" => hero_light = Some(value()?.parse::<f32>()?.clamp(0.0, 1.0)),
            "--headless" => headless = true,
            "--arena" => {
                // The drill may be left out, so the next argument can be another option.
                let drill = match args.next_if(|next| !next.starts_with("--")) {
                    Some(name) => Drill::named(&name).with_context(|| format!("unknown drill {name}"))?,
                    None => Drill::default(),
                };
                scenario = Scenario::Arena(drill);
            }
            "--size" => {
                let text = value()?;
                let (w, h) = text.split_once('x').context("--size expects WxH")?;
                options.size = (w.parse()?, h.parse()?);
            }
            "--fps" => options.fps = value()?.parse::<u32>()?.max(1),
            "--speed" => options.speed = value()?.parse::<f32>()?.clamp(0.05, 1.0),
            "--checkpoint" => options.checkpoint = Some(value()?),
            "--skip" => options.skip = value()?.parse()?,
            "--seconds" => options.seconds = value()?.parse()?,
            "--every" => options.every = value()?.parse()?,
            "--out" => options.out = value()?.into(),
            "--video" => options.video = Some(value()?.into()),
            "--title" => options.title = true,
            "--seed" => options.seed = value()?.parse()?,
            other => bail!("unknown option {other}\n\n{HELP}"),
        }
    }

    start_log(if headless { None } else { failure::log_file() });
    // Captures must not depend on whatever the user configured on this machine.
    let mut settings = if headless { Settings::default() } else { preferences::load() };
    if let Some(language) = language {
        settings.language = language;
    }
    if let Some(preset) = preset {
        settings.graphics.apply_preset(preset);
    }
    if let Some(strength) = hero_light {
        settings.graphics.hero_light = strength;
    }
    if headless {
        headless::run(settings, scenario, &options)?;
        return Ok(ExitCode::SUCCESS);
    }
    failure::watch_panics(settings.language);
    Ok(match window::run(settings, scenario) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            failure::report(&error, settings.language);
            ExitCode::FAILURE
        }
    })
}
