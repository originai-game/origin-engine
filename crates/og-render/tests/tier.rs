//! The tier an adapter is reported as (the probe's hello, the
//! reference-frame directories), from stubbed adapter infos: a software
//! rasterizer is `vulkan-cpu`, never `vulkan`, so a frame time measured in
//! an executor's sandbox is never taken for a GPU's.

use og_render::wgpu::{Backend, DeviceType};
use og_render::{
    Antialias, Caps, RendererMode, SOFTWARE_SHADOW_CASCADES, SOFTWARE_SHADOW_SIZE,
    SOFTWARE_SHADOWED_LIGHTS, parse_renderer_mode, software_adapter_allowed, software_antialias,
    software_caps, tier_name,
};

#[test]
fn a_cpu_vulkan_adapter_is_vulkan_cpu_and_a_gpu_one_vulkan() {
    let llvmpipe = "llvmpipe (LLVM 15.0.7, 256 bits)";
    assert_eq!(
        tier_name(Backend::Vulkan, DeviceType::Cpu, llvmpipe),
        "vulkan-cpu"
    );
    assert_eq!(
        tier_name(
            Backend::Vulkan,
            DeviceType::DiscreteGpu,
            "NVIDIA GeForce RTX 4070"
        ),
        "vulkan"
    );
    assert_eq!(
        tier_name(
            Backend::Vulkan,
            DeviceType::IntegratedGpu,
            "AMD Radeon Graphics (RADV PHOENIX)"
        ),
        "vulkan"
    );
}

#[test]
fn renderer_mode_parses_all_documented_values() {
    assert_eq!(parse_renderer_mode(None), RendererMode::Auto);
    assert_eq!(parse_renderer_mode(Some("")), RendererMode::Auto);
    assert_eq!(parse_renderer_mode(Some(" auto ")), RendererMode::Auto);
    assert_eq!(
        parse_renderer_mode(Some("software")),
        RendererMode::Software
    );
    assert_eq!(parse_renderer_mode(Some("CPU")), RendererMode::Software);
    assert_eq!(
        parse_renderer_mode(Some(" Hardware ")),
        RendererMode::Hardware
    );
    assert_eq!(parse_renderer_mode(Some("gpu")), RendererMode::Hardware);
    assert_eq!(parse_renderer_mode(Some("none")), RendererMode::None);
    assert_eq!(parse_renderer_mode(Some("OFF")), RendererMode::None);
}

#[test]
fn software_adapter_policy_gates_by_mode_target_and_backend() {
    // Hardware and None modes always refuse software adapters.
    for mode in [RendererMode::Hardware, RendererMode::None] {
        for allow in [false, true] {
            for has_surface in [false, true] {
                assert!(!software_adapter_allowed(
                    mode,
                    allow,
                    has_surface,
                    Backend::Vulkan
                ));
            }
        }
    }
    // Software mode permits offscreen Vulkan regardless of allow_software, never surfaces or other backends.
    assert!(software_adapter_allowed(
        RendererMode::Software,
        false,
        false,
        Backend::Vulkan
    ));
    assert!(software_adapter_allowed(
        RendererMode::Software,
        true,
        false,
        Backend::Vulkan
    ));
    assert!(!software_adapter_allowed(
        RendererMode::Software,
        true,
        true,
        Backend::Vulkan
    ));
    assert!(!software_adapter_allowed(
        RendererMode::Software,
        true,
        false,
        Backend::Metal
    ));
    // Auto mode permits offscreen Vulkan only when the caller opted in via allow_software.
    assert!(!software_adapter_allowed(
        RendererMode::Auto,
        false,
        false,
        Backend::Vulkan
    ));
    assert!(software_adapter_allowed(
        RendererMode::Auto,
        true,
        false,
        Backend::Vulkan
    ));
    assert!(!software_adapter_allowed(
        RendererMode::Auto,
        true,
        true,
        Backend::Vulkan
    ));
    assert!(!software_adapter_allowed(
        RendererMode::Auto,
        true,
        false,
        Backend::Dx12
    ));
}

#[test]
fn software_profile_strips_heavy_gpu_caps_and_temporal_or_msaa_aa() {
    let caps = software_caps(Caps::FULL);
    for stripped in [
        Caps::COMPUTE,
        Caps::INDIRECT,
        Caps::INDIRECT_FIRST_INSTANCE,
        Caps::FRAGMENT_STORAGE,
        Caps::VERTEX_STORAGE,
        Caps::TIMESTAMPS,
        Caps::HIGH_BINDING_SLOTS,
        Caps::SHADER_F16,
        Caps::SUBGROUP,
        Caps::MULTI_DRAW_INDIRECT_COUNT,
        Caps::BINDLESS_TEXTURES,
        Caps::RG32_STORAGE,
    ] {
        assert!(!caps.contains(stripped), "expected {stripped:?} stripped");
    }
    for kept in [
        Caps::MRT,
        Caps::INDEPENDENT_BLEND,
        Caps::RG32_RENDERABLE,
        Caps::ASYNC_PIPELINES,
        Caps::RG11B10_RENDERABLE,
    ] {
        assert!(caps.contains(kept), "expected {kept:?} preserved");
    }

    assert_eq!(software_antialias(Antialias::Tier), Antialias::Off);
    assert_eq!(software_antialias(Antialias::Taa), Antialias::Off);
    assert_eq!(software_antialias(Antialias::Msaa4), Antialias::Off);
    assert_eq!(software_antialias(Antialias::SmaaT2x), Antialias::Off);
    assert_eq!(software_antialias(Antialias::Off), Antialias::Off);
    assert_eq!(software_antialias(Antialias::Fxaa), Antialias::Fxaa);
    assert_eq!(software_antialias(Antialias::Smaa), Antialias::Smaa);

    assert_eq!(SOFTWARE_SHADOW_SIZE, 512);
    assert_eq!(SOFTWARE_SHADOW_CASCADES, 2);
    assert_eq!(SOFTWARE_SHADOWED_LIGHTS, 4);
}
