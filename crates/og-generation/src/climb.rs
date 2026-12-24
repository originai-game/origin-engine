use crate::weathering::mesh;
use og_api::wire::{self, ClimbDesc, ClimbPlant, ClimbResult, PlantBranchDesc};
use og_worldgen::climb::{Climb, climb};

pub fn og_procgen_climb(desc: Option<&[u8]>) -> Result<ClimbResult, String> {
    let d: ClimbDesc = wire::decode(desc, "desc")?;
    let (at, triangles) = mesh("desc", &d.positions, &d.indices)?;
    let numbers = [
        ("length", d.length, 0.01, 1000.0),
        ("radius", d.radius, 3e-4, 1.0),
        ("step", d.step, 0.005, 10.0),
        ("rise", d.rise, 0.0, 1.0),
        ("wander", d.wander, 0.0, 1.0),
        ("fork", d.fork, 0.01, 1000.0),
        ("spacing", d.spacing, 0.005, 10.0),
        ("shoots", d.shoots, 0.005, 1000.0),
        ("shoot", d.shoot, 0.0, 10.0),
    ];
    for (name, value, low, high) in numbers {
        if !(low..=high).contains(&value) {
            return Err(format!(
                "desc.{name} is {value}; it goes from {low} to {high}"
            ));
        }
    }
    if d.roots.len() > 256 || d.roots.iter().any(|p| !p.is_finite()) {
        return Err("desc.roots must be at most 256 finite places".into());
    }
    if !d.favour.is_empty() && d.favour.len() != at.len()
        || d.favour.iter().any(|v| !(0.0..=1.0).contains(v))
    {
        return Err("desc.favour must hold 0 to 1 per vertex".into());
    }
    let corners: Vec<_> = (triangles.iter())
        .map(|t| t.map(|v| at[v as usize]))
        .collect();
    let favour: Vec<_> = if d.favour.is_empty() {
        Vec::new()
    } else {
        (triangles.iter())
            .map(|t| t.map(|v| d.favour[v as usize]))
            .collect()
    };
    let habit = Climb {
        seed: d.seed,
        length: d.length,
        radius: d.radius,
        step: d.step,
        rise: d.rise,
        wander: d.wander,
        fork: d.fork,
        spacing: d.spacing,
        shoots: d.shoots,
        shoot: d.shoot,
    };
    let plants = (climb(&corners, &favour, &d.roots, &habit).into_iter())
        .map(|stems| ClimbPlant {
            branches: (stems.into_iter())
                .map(|s| PlantBranchDesc {
                    parent: s.parent.map_or(-1, |p| p as i32),
                    path: s.path,
                    radii: s.radii,
                    segments: if s.parent.is_none() { 6 } else { 4 },
                })
                .collect(),
        })
        .collect();
    Ok(ClimbResult { plants })
}
