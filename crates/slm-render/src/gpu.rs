//! Device creation shared by the windowed and headless renderers.

use std::path::PathBuf;

use anyhow::{Context, Result};

pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    pub pipeline_cache: Option<wgpu::PipelineCache>,
    cache_file: Option<PathBuf>,
}

impl Gpu {
    pub fn new(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'static>>,
    ) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        }))
        .context("no compatible graphics adapter")?;
        let info = adapter.get_info();
        log::info!(
            "graphics adapter: {} ({:?}, {})",
            info.name,
            info.backend,
            info.driver_info
        );

        let supported = adapter.limits();
        let mut limits = wgpu::Limits::defaults();
        // Large levels may exceed the portable minimums; ask for what the adapter offers, never
        // for more than that.
        limits.max_buffer_size = supported.max_buffer_size.min(1 << 30);
        limits.max_storage_buffer_binding_size =
            supported.max_storage_buffer_binding_size.min(1 << 30);
        limits.max_texture_dimension_2d = supported.max_texture_dimension_2d.min(16384);
        let limits = limits.or_worse_values_from(&supported);

        let optional = wgpu::Features::PIPELINE_CACHE;
        let features = adapter.features() & optional;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("silver"),
            required_features: features,
            required_limits: limits,
            memory_hints: wgpu::MemoryHints::Performance,
            ..Default::default()
        }))
        .context("the graphics adapter refused to create a device")?;

        let cache_file = features
            .contains(wgpu::Features::PIPELINE_CACHE)
            .then(|| wgpu::util::pipeline_cache_key(&info))
            .flatten()
            .and_then(|key| Some(cache_dir()?.join(key)));
        let pipeline_cache = cache_file.as_ref().map(|file| {
            let data = std::fs::read(file).ok();
            // SAFETY: the blob was written by `save_pipeline_cache` for the same adapter key, and
            // `fallback` makes wgpu discard it if its header does not match this driver.
            unsafe {
                device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                    label: Some("pipeline cache"),
                    data: data.as_deref(),
                    fallback: true,
                })
            }
        });
        Ok(Self {
            adapter,
            device,
            queue,
            info,
            pipeline_cache,
            cache_file,
        })
    }

    /// Persists compiled pipelines so the next launch does not stutter. Failure is harmless.
    pub fn save_pipeline_cache(&self) {
        let (Some(cache), Some(file)) = (&self.pipeline_cache, &self.cache_file) else {
            return;
        };
        let Some(data) = cache.get_data() else { return };
        // Several processes may run at once: never let one see a half-written file.
        let temp = file.with_extension(format!("{}.tmp", std::process::id()));
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&temp, &data))
            .and_then(|()| std::fs::rename(&temp, file));
        if let Err(e) = written {
            log::warn!("pipeline cache not saved: {e}");
        }
    }
}

fn cache_dir() -> Option<PathBuf> {
    let var = |name| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("LOCALAPPDATA")
    } else {
        var("XDG_CACHE_HOME").or_else(|| Some(var("HOME")?.join(".cache")))
    };
    Some(base?.join("silver-lm"))
}
