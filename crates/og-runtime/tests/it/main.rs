#![feature(custom_test_frameworks, test)]
#![test_runner(gpu_tests::run)]
use og_render::wgpu as gpu_wgpu;
#[path = "../../../../tests/gpu.rs"]
mod gpu_tests;
#[path = "../../../../tests/temp.rs"]
mod temp;

fn init_project(root: &std::path::Path) {
    std::fs::create_dir_all(root.join("src")).unwrap();
    for (file, text) in [
        (
            "og-project.json",
            include_str!("../../../../tests/fixtures/cook-assets/og-project.json"),
        ),
        (
            "project.ts",
            include_str!("../../../../tests/fixtures/cook-assets/project.ts"),
        ),
        (
            "src/main.ts",
            include_str!("../../../../tests/fixtures/cook-assets/src/main.ts"),
        ),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
}

#[path = "../bundle_release_ownership.rs"]
mod bundle_release_ownership;
#[path = "../declared_weather.rs"]
mod declared_weather;
#[path = "../default_look.rs"]
mod default_look;
#[path = "../determinism_firewall.rs"]
mod determinism_firewall;
#[path = "../flow_acceptance.rs"]
mod flow_acceptance;
#[path = "../mid_tick_save.rs"]
mod mid_tick_save;
#[path = "../model_animation.rs"]
mod model_animation;
#[path = "../no_renderer.rs"]
mod no_renderer;
#[path = "../render_compile.rs"]
mod render_compile;
#[path = "../tilemap_colliders_nav.rs"]
mod tilemap_colliders_nav;
#[path = "../tween_system_access.rs"]
mod tween_system_access;
#[path = "../vfx.rs"]
mod vfx;
#[path = "../wave2_persistence.rs"]
mod wave2_persistence;
#[path = "../wire.rs"]
mod wire;
