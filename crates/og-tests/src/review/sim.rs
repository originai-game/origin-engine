//! Visual simulation on the GPU: soft bodies, garments, fluids, particles against colliders.

use crate::registry::{SceneDef, Variant};

mod bodies;
mod fluid;
mod garment;
mod particles;
mod stage;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("sim-bodies", bodies::sim_bodies)
        .variants(&[Variant::path("cpu", stage::no_compute)]),
    SceneDef::new("sim-garment", garment::sim_garment)
        .variants(&[Variant::path("cpu", stage::no_compute)]),
    SceneDef::new("sim-fluid", fluid::sim_fluid)
        .variants(&[Variant::path("cpu", stage::no_compute)]),
    SceneDef::new("sim-particles", particles::sim_particles),
];
