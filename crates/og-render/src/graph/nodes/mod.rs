//! Modular frame-stage node implementations decomposing `draw_frame.rs`
//! (1,788L -> <180L) cleanly by responsibility.

mod bind_and_encode;
mod prepare_cull_world;
mod prepare_effects;
mod prepare_scene;
mod upload_and_graph;
