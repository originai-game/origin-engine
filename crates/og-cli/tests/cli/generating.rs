use super::*;

mod animation;
mod audio;
mod effects;
mod environments;
mod evaluation;
mod fields;
mod icons;
mod library;
mod lightmaps;
mod locales;
mod materials;
mod models;
mod project;
mod rig2d;
mod scenes;
mod source_commands;
mod source_edits;
mod sprite_stack;
mod terrain;
mod texture_arrays;
mod tilemaps;
mod timelines;
mod videos;

fn terminal_json(out: &Output) -> serde_json::Value {
    serde_json::from_str(
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .last()
            .unwrap_or_else(|| panic!("no JSON result: {}", text(out))),
    )
    .unwrap_or_else(|error| panic!("invalid terminal JSON: {error}: {}", text(out)))
}
