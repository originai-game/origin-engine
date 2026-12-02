//! Scenes timed only (no reference frame): the renderer's cost at scale,
//! each against `perf/<tier>-<adapter>/<id>.json` (`tests/perf.rs`).
//! Their variants change the load (a count, a camera, a setting) and are
//! timed under their own ids.

use crate::registry::{SceneDef, Variant};

mod city;
mod crowd;
mod effects;
mod lights_2d;
mod spheres;
mod tilemap;

pub const SCENES: &[SceneDef] = &[
    SceneDef::perf_only("spheres-20k", spheres::spheres)
        .variants(&[Variant::look("moving", spheres::moving)]),
    SceneDef::perf_only("tilemap-256", tilemap::tilemap),
    SceneDef::perf_only("lights-2d-64", lights_2d::lights_2d).variants(&[
        Variant::look("4096", lights_2d::angles_4096),
        Variant::look("normal", lights_2d::normal_maps),
    ]),
    SceneDef::perf_only("crowd", crowd::crowd).variants(&[
        Variant::look("20k", crowd::crowd_20k),
        Variant::look("50k", crowd::crowd_50k),
    ]),
    SceneDef::perf_only("city", city::street).variants(&[Variant::look("aerial", city::aerial)]),
    SceneDef::perf_only("effects-busy", effects::busy),
];
