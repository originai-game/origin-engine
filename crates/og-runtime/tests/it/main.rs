#![feature(custom_test_frameworks, test)]
#![test_runner(gpu_tests::run)]
use og_render::wgpu as gpu_wgpu;
mod fetched;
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
#[path = "../camera_cut.rs"]
mod camera_cut;
#[path = "../camera_zone_projection.rs"]
mod camera_zone_projection;
#[path = "../cell_bound_row.rs"]
mod cell_bound_row;
#[path = "../cjk_default_pack.rs"]
mod cjk_default_pack;
#[path = "../contact_response.rs"]
mod contact_response;
#[path = "../declared_weather.rs"]
mod declared_weather;
#[path = "../default_look.rs"]
mod default_look;
#[path = "../default_ui.rs"]
mod default_ui;
#[path = "../determinism_firewall.rs"]
mod determinism_firewall;
#[path = "../drawn_2d.rs"]
mod drawn_2d;
#[path = "../flow_acceptance.rs"]
mod flow_acceptance;
#[path = "../framing_camera.rs"]
mod framing_camera;
#[path = "../ground_seams.rs"]
mod ground_seams;
#[path = "../hidden_cover_model.rs"]
mod hidden_cover_model;
#[path = "../interiors.rs"]
mod interiors;
#[path = "../lines_color.rs"]
mod lines_color;
#[path = "../loading_screen.rs"]
mod loading_screen;
#[path = "../machine.rs"]
mod machine;
#[path = "../mid_tick_save.rs"]
mod mid_tick_save;
#[path = "../mip_tail.rs"]
mod mip_tail;
#[path = "../model_animation.rs"]
mod model_animation;
#[path = "../no_renderer.rs"]
mod no_renderer;
#[path = "../opening.rs"]
mod opening;
#[path = "../pipes.rs"]
mod pipes;
#[path = "../play_candidates.rs"]
mod play_candidates;
#[path = "../probe_record.rs"]
mod probe_record;
#[path = "../query_after_restore.rs"]
mod query_after_restore;
#[path = "../render_compile.rs"]
mod render_compile;
#[path = "../restore_before_first_use.rs"]
mod restore_before_first_use;
#[path = "../rooms_later.rs"]
mod rooms_later;
#[path = "../scene_preload_in_system.rs"]
mod scene_preload_in_system;
#[path = "../scope_restore.rs"]
mod scope_restore;
#[path = "../spots.rs"]
mod spots;
#[path = "../stream_requests.rs"]
mod stream_requests;
#[path = "../stream_shared_textures.rs"]
mod stream_shared_textures;
#[path = "../system_queries.rs"]
mod system_queries;
#[path = "../terrain_layers.rs"]
mod terrain_layers;
#[path = "../terrain_semantics.rs"]
mod terrain_semantics;
#[path = "../tilemap_colliders_nav.rs"]
mod tilemap_colliders_nav;
#[path = "../town.rs"]
mod town;
#[path = "../traffic.rs"]
mod traffic;
#[path = "../tween_system_access.rs"]
mod tween_system_access;
#[path = "../ui_ids.rs"]
mod ui_ids;
#[path = "../vfx.rs"]
mod vfx;
#[path = "../voxel_nav.rs"]
mod voxel_nav;
#[path = "../wave2_persistence.rs"]
mod wave2_persistence;
#[path = "../wire.rs"]
mod wire;
#[path = "../world_lending.rs"]
mod world_lending;
