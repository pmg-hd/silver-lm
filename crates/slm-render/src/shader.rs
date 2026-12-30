//! Tiny WGSL preprocessor: `#include "file"`, `#ifdef NAME`, `#ifndef NAME`, `#else`, `#endif`.
//!
//! Every file is included at most once per module, so shared code can be listed wherever it is
//! needed.

use std::collections::HashSet;

macro_rules! sources {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!("shaders/", $name)))),*]
    };
}

/// All WGSL files compiled into the binary.
const SOURCES: &[(&str, &str)] = sources![
    "backdrop.wgsl",
    "blended.wgsl",
    "bloom.wgsl",
    "brdf.wgsl",
    "composite.wgsl",
    "dof.wgsl",
    "environment.wgsl",
    "flower.wgsl",
    "forward.wgsl",
    "frame.wgsl",
    "fullscreen.wgsl",
    "focus.wgsl",
    "fxaa.wgsl",
    "god_rays.wgsl",
    "grass.wgsl",
    "grass_common.wgsl",
    "grass_cull.wgsl",
    "hair.wgsl",
    "grass_depth.wgsl",
    "gtao.wgsl",
    "iris.wgsl",
    "lighting.wgsl",
    "mesh.wgsl",
    "motes.wgsl",
    "outline.wgsl",
    "particles.wgsl",
    "prepass.wgsl",
    "present.wgsl",
    "relief.wgsl",
    "ribbon.wgsl",
    "ripples.wgsl",
    "shadow.wgsl",
    "sky.wgsl",
    "sky_model.wgsl",
    "ssr.wgsl",
    "surface.wgsl",
    "taa.wgsl",
    "trample.wgsl",
    "underwater.wgsl",
    "water.wgsl",
    "water_common.wgsl",
    "waterfall.wgsl",
    "world_ink.wgsl",
];

/// Expands `name` with the given defines.
pub fn expand(name: &str, defines: &[&str]) -> String {
    let mut out = String::with_capacity(64 << 10);
    let mut seen = HashSet::new();
    include(name, defines, &mut seen, &mut out);
    out
}

pub fn module(device: &wgpu::Device, name: &str, defines: &[&str]) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(name),
        source: wgpu::ShaderSource::Wgsl(expand(name, defines).into()),
    })
}

fn include(name: &str, defines: &[&str], seen: &mut HashSet<String>, out: &mut String) {
    if !seen.insert(name.to_owned()) {
        return;
    }
    let source = SOURCES
        .iter()
        .find_map(|(n, s)| (*n == name).then_some(*s))
        .unwrap_or_else(|| panic!("unknown shader `{name}`"));
    // One entry per open conditional: whether its current branch is taken.
    let mut stack: Vec<bool> = Vec::new();
    for line in source.lines() {
        let trimmed = line.trim_start();
        if let Some(flag) = trimmed.strip_prefix("#ifdef ") {
            stack.push(defines.contains(&flag.trim()));
        } else if let Some(flag) = trimmed.strip_prefix("#ifndef ") {
            stack.push(!defines.contains(&flag.trim()));
        } else if trimmed.starts_with("#else") {
            let top = stack
                .last_mut()
                .unwrap_or_else(|| panic!("#else without #ifdef in {name}"));
            *top = !*top;
        } else if trimmed.starts_with("#endif") {
            assert!(stack.pop().is_some(), "#endif without #ifdef in {name}");
        } else if stack.iter().all(|&taken| taken) {
            if let Some(file) = trimmed.strip_prefix("#include ") {
                include(file.trim().trim_matches('"'), defines, seen, out);
            } else {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    assert!(stack.is_empty(), "missing #endif in {name}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn validate(name: &str, defines: &[&str]) {
        let source = expand(name, defines);
        let module = naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{name} {defines:?}: {}", e.emit_to_string(&source)));
        naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name} {defines:?}: {}", e.emit_to_string(&source)));
    }

    #[test]
    fn full_screen_shaders_are_valid() {
        for name in [
            "backdrop.wgsl",
            "bloom.wgsl",
            "composite.wgsl",
            "dof.wgsl",
            "environment.wgsl",
            "fxaa.wgsl",
            "god_rays.wgsl",
            "grass.wgsl",
            "grass_cull.wgsl",
            "grass_depth.wgsl",
            "gtao.wgsl",
            "present.wgsl",
            "sky.wgsl",
            "taa.wgsl",
            "motes.wgsl",
            "particles.wgsl",
            "ribbon.wgsl",
            "ripples.wgsl",
            "trample.wgsl",
            "underwater.wgsl",
            "water.wgsl",
            "waterfall.wgsl",
        ] {
            validate(name, &[]);
        }
        validate("present.wgsl", &["ENCODE_SRGB"]);
    }

    #[test]
    fn mesh_shaders_are_valid_in_every_variant() {
        for skinned in [&[][..], &["SKINNED"][..]] {
            for extra in [
                &[][..],
                &["DISCARD"],
                &["FOLIAGE", "DISCARD"],
                &["OUTLINE"],
                &["OUTLINE", "DISCARD"],
            ] {
                let defines = [skinned, extra].concat();
                validate("prepass.wgsl", &defines);
                if !defines.contains(&"OUTLINE") {
                    validate("shadow.wgsl", &defines);
                }
            }
            let models: [&[&str]; 11] = [
                &["SHADE_ENVIRONMENT"],
                &["SHADE_CEL", "SHADE_SKIN"],
                &["SHADE_CEL", "SHADE_FACE"],
                &["SHADE_CEL", "SHADE_HAIR"],
                &["SHADE_CEL", "SHADE_CLOTH"],
                &["SHADE_METAL"],
                &["SHADE_CRYSTAL"],
                &["SHADE_EMISSIVE"],
                &["SHADE_FOLIAGE", "FOLIAGE"],
                &["SHADE_ENVIRONMENT", "GHOST"],
                &["SHADE_ENVIRONMENT", "OUTLINE"],
            ];
            for model in models {
                validate("forward.wgsl", &[skinned, model].concat());
            }
        }
    }

    #[test]
    fn conditionals_nest() {
        let out = expand("prepass.wgsl", &["SKINNED"]);
        assert!(!out.contains("#ifdef") && !out.contains("#include"));
        assert_eq!(out.matches("struct Frame {").count(), 1);
    }
}
