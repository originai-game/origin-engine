//! Buildings on a terrain's plots (`file.buildings`): each plot the
//! terrain's plots stages laid (its cooked `settled.plots`, never
//! regenerated) takes a rule by the game's bounds and weights, and
//! og-shape's building mechanism builds the rule's building on the cooked
//! heights under it. Everything is terrain-local, as the plots are.
//!
//! It writes three outputs beside its scene: `<id>#model` (every
//! building's parts, a primitive per material, each label's material drawn
//! from the library per building as a district draws it), `<id>#collision`
//! (every solid surface as one triangle mesh, which the scene's
//! og.Collider of shape trimesh names and a navmesh bake walks) and
//! `<id>#instances` (the pieces the openings, corners and furnishing rules
//! place, drawn and collided per kind as a scatter's).

use glam::{DQuat, DVec2, Vec3};
use og_core::hash::splitmix64;
use og_render_data::instances::{Instance, InstanceSet};
use og_shape::generators::Mesh;
use og_shape::generators::building::{self as b, Ground};
use serde_json::json;

use super::build::{Acc, Library, add_mesh};
use super::*;
use crate::cook::source_content::Graph;
use crate::cook::source_schemas::procedural::{
    BuildingsInput, BuildingsRule, ScatterRole, ScatterTarget,
};

/// The derived outputs every buildings asset declares.
pub(crate) fn outputs() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("model".into(), "model".into()),
        ("collision".into(), "model".into()),
        (scene::INSTANCES.into(), "instances".into()),
    ])
}

/// A unit draw from `seed`.
fn unit(seed: u64) -> f64 {
    (splitmix64(seed) >> 11) as f64 / (1u64 << 53) as f64
}

fn area(q: &[DVec2]) -> f64 {
    let n = q.len();
    (0..n)
        .map(|i| q[i].perp_dot(q[(i + 1) % n]))
        .sum::<f64>()
        .abs()
        / 2.0
}

/// `q` with edge 0 moved in `front`, edge 2 `back` and the others `side`
/// (each edge's line moved toward the middle, then met with its
/// neighbours').
fn setback(q: &[DVec2], [front, side, back]: [f64; 3]) -> Result<Vec<DVec2>, String> {
    let n = q.len();
    let mid = q.iter().copied().sum::<DVec2>() / n as f64;
    let lines: Vec<(DVec2, DVec2)> = (0..n)
        .map(|i| {
            let (a, c) = (q[i], q[(i + 1) % n]);
            let e = (c - a).normalize_or_zero();
            let mut inward = e.perp();
            if inward.dot(mid - a) < 0.0 {
                inward = -inward;
            }
            let d = match i {
                0 => front,
                2 => back,
                _ => side,
            };
            (a + inward * d, e)
        })
        .collect();
    let out: Vec<DVec2> = (0..n)
        .map(|i| {
            let (p0, e0) = lines[(i + n - 1) % n];
            let (p1, e1) = lines[i];
            let den = e0.perp_dot(e1);
            if den.abs() < 1e-9 {
                p1
            } else {
                p0 + e0 * ((p1 - p0).perp_dot(e1) / den)
            }
        })
        .collect();
    let same = (0..n).all(|i| {
        let e = |p: &[DVec2]| p[(i + 1) % n] - p[i];
        e(&out).dot(e(q)) > 0.0
    });
    if !same || area(&out) <= 1e-6 {
        return Err(format!(
            "a setback of {front}/{side}/{back} m leaves the plot no footprint"
        ));
    }
    Ok(out)
}

/// Whether `rule` takes a plot of `area` m², `frontage` m and `slope`°.
fn takes(rule: &BuildingsRule, area: f64, frontage: f64, slope: f64) -> bool {
    let within = |r: Option<[f64; 2]>, v: f64| r.is_none_or(|[lo, hi]| v >= lo && v <= hi);
    within(rule.area, area)
        && within(rule.frontage, frontage)
        && rule.slope.is_none_or(|s| slope <= s)
}

/// The terrain's heights round `q` (terrain-local x and z), two samples
/// past it, as the building's ground.
fn ground_under(f: &crate::cook::systems::terrain::Field, q: &[DVec2]) -> Ground {
    let (columns, rows) = (f.columns as usize, f.rows as usize);
    let spacing = DVec2::new(
        f64::from(f.size[0]) / (columns - 1).max(1) as f64,
        f64::from(f.size[1]) / (rows - 1).max(1) as f64,
    );
    let half = DVec2::new(
        spacing.x * (columns - 1) as f64 * 0.5,
        spacing.y * (rows - 1) as f64 * 0.5,
    );
    let lo = q.iter().fold(DVec2::INFINITY, |a, p| a.min(*p));
    let hi = q.iter().fold(DVec2::NEG_INFINITY, |a, p| a.max(*p));
    let index = |v: f64, s: f64, h: f64, n: usize, round: fn(f64) -> f64| {
        (round((v + h) / s) as i64).clamp(0, n as i64 - 1) as usize
    };
    let c0 = index(lo.x, spacing.x, half.x, columns, f64::floor).saturating_sub(2);
    let r0 = index(lo.y, spacing.y, half.y, rows, f64::floor).saturating_sub(2);
    let c1 = (index(hi.x, spacing.x, half.x, columns, f64::ceil) + 2).min(columns - 1);
    let r1 = (index(hi.y, spacing.y, half.y, rows, f64::ceil) + 2).min(rows - 1);
    let (c1, r1) = (c1.max(c0 + 1), r1.max(r0 + 1));
    let mut heights = Vec::with_capacity((c1 - c0 + 1) * (r1 - r0 + 1));
    for r in r0..=r1 {
        heights.extend_from_slice(&f.heights[r * columns + c0..=r * columns + c1]);
    }
    Ground {
        spacing,
        start: DVec2::new(
            c0 as f64 - half.x / spacing.x,
            r0 as f64 - half.y / spacing.y,
        ),
        columns: c1 - c0 + 1,
        rows: r1 - r0 + 1,
        heights,
    }
}

/// One mesh's glb, positions with flat-shaded normals, for a collider.
pub(crate) fn collision_glb(m: &Mesh) -> Result<Vec<u8>, String> {
    let mut flat = Mesh::default();
    for t in m.indices.as_chunks::<3>().0 {
        let p = t.map(|i| Vec3::from_array(m.positions[i as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]).normalize_or(Vec3::Y);
        for q in p {
            flat.indices.push(flat.positions.len() as u32);
            flat.positions.push(q.to_array());
            flat.normals.push(n.to_array());
            flat.uvs.push([0.0, 0.0]);
            flat.colors.push([1.0; 4]);
        }
    }
    let mut bin = crate::cook::vox::Bin::default();
    let prim = glb::primitive(&mut bin, &flat, 0);
    bin.finish(json!({
        "asset": { "version": "2.0", "generator": "og-cook type buildings" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "collision", "mesh": 0 }],
        "meshes": [{ "name": "collision", "primitives": [prim] }],
        "materials": [{ "name": "collision" }],
    }))
}

/// What one buildings asset expands to.
struct Made {
    doc: scene::Document,
    model: Vec<u8>,
    collision: Vec<u8>,
    images: BTreeMap<String, Vec<u8>>,
}

fn make(
    s: &Source,
    graph: &Graph,
    libraries: &BTreeMap<String, (Vec<parse::Material>, std::path::PathBuf)>,
    generated: &BTreeMap<std::path::PathBuf, Vec<u8>>,
) -> Result<Made, String> {
    let input: BuildingsInput = s.input()?;
    let field = crate::cook::systems::terrain::get(s, &graph.outputs[&input.terrain.id].asset)?
        .surface()?;
    let settled = field.settled.as_ref().ok_or_else(|| {
        format!(
            "terrain `{}` has no plots stage: buildings fill the plots it lays",
            input.terrain.id
        )
    })?;
    let (materials, module) = libraries.get(&input.materials.id).ok_or_else(|| {
        format!(
            "`{}` is not a material library content ID",
            input.materials.id
        )
    })?;
    let library = Library::new(materials);
    let pieces = input.pieces.as_deref().unwrap_or_default();
    let seed = u64::from(input.seed.unwrap_or(0));
    let mut acc: Acc = BTreeMap::new();
    let mut collision = Mesh::default();
    let mut set = InstanceSet::default();
    let mut entities = Vec::new();
    let mut built = 0usize;
    for (n, plot) in settled.plots.iter().enumerate() {
        let q: Vec<DVec2> = plot
            .footprint
            .iter()
            .map(|p| DVec2::new(f64::from(p.x), f64::from(p.y)))
            .collect();
        let draw = splitmix64(seed ^ splitmix64(n as u64));
        let frontage = q[0].distance(q[1]);
        let accepted: Vec<&BuildingsRule> = input
            .rules
            .iter()
            .filter(|r| takes(r, area(&q), frontage, f64::from(plot.slope)))
            .collect();
        let weights: Vec<f64> = accepted.iter().map(|r| r.weight.unwrap_or(1.0)).collect();
        let total: f64 = weights.iter().sum();
        if total <= 0.0 {
            continue;
        }
        // The drawn rule first, then the others that accept the plot in
        // their order: the first whose building fits stands on it. A plot
        // none fits stays empty.
        let mut at = unit(draw) * total;
        let first = weights
            .iter()
            .position(|w| {
                at -= w;
                at < 0.0
            })
            .unwrap_or(accepted.len() - 1);
        let whose = format!("plot {n}");
        let seed = splitmix64(draw);
        let Some((desc, made)) = (0..accepted.len())
            .map(|k| accepted[(first + k) % accepted.len()])
            .find_map(|rule| {
                let footprint = match rule.setback {
                    Some(sb) => setback(&q, sb).ok()?,
                    None => q.clone(),
                };
                let mut desc = og_generation::building_of(&rule.building.0).ok()?;
                desc.ground = Some(ground_under(field, &footprint));
                desc.footprint = footprint;
                desc.seed = seed;
                let made = b::build(&desc).ok()?;
                Some((desc, made))
            })
        else {
            continue;
        };
        for (label, m) in &made.parts {
            let look = library.draw(label, desc.seed, &whose)?;
            add_mesh(&mut acc, &look, 0, m, glam::DVec3::ZERO);
        }
        let first = collision.positions.len() as u32;
        collision.positions.extend(&made.collision.positions);
        collision
            .indices
            .extend(made.collision.indices.iter().map(|i| first + i));
        // Without `pieces` the openings stay bare holes.
        for p in made.pieces.iter().filter(|_| input.pieces.is_some()) {
            let Some(kind) = pieces.get(p.kind as usize).ok_or_else(|| {
                format!(
                    "{whose}: a piece of kind {} is not among the {} pieces",
                    p.kind,
                    pieces.len()
                )
            })?
            else {
                continue;
            };
            let q = DQuat::from_rotation_y(p.yaw);
            if kind.role == Some(ScatterRole::Entity) {
                let (model, asset) = match &kind.target {
                    ScatterTarget::Model { asset } => (true, &graph.outputs[&asset.id].asset),
                    ScatterTarget::Prefab { asset } => (false, &graph.outputs[&asset.id].asset),
                };
                entities.push(json!({
                    "name": format!("plot-{n}/piece-{}", entities.len()),
                    "model": model.then(|| json!({"$ogRef": asset})),
                    "prefab": (!model).then(|| json!({"$ogRef": asset})),
                    "components": {"og.Transform": {
                        "position": p.position.as_vec3().to_array(),
                        "quaternion": q.as_quat().to_array(),
                    }},
                }));
            } else {
                set.instances.push(Instance::new(
                    p.position.as_vec3(),
                    q.as_quat(),
                    Vec3::ONE,
                    p.kind as u16,
                    p.storey,
                ));
            }
        }
        built += 1;
    }
    if built == 0 {
        return Err(format!(
            "no rule builds on any of the terrain's {} plots",
            settled.plots.len()
        ));
    }
    let used: BTreeSet<&str> = acc.keys().map(|(m, _)| m.as_str()).collect();
    let mats: Vec<&parse::Material> = materials
        .iter()
        .filter(|m| used.contains(m.name.as_str()))
        .collect();
    let depth = s.rel.matches('/').count();
    let model = glb::write(&acc, &mats, &|id| format!("{}{id}", "../".repeat(depth)))?;
    let images = library_images(&s.rel, materials, module, generated)?;

    let mut doc = s
        .scene
        .as_ref()
        .ok_or("buildings needs its checked record context")?
        .as_ref()
        .clone();
    let at_origin = json!({"position": [0, 0, 0], "quaternion": [0, 0, 0, 1], "scale": [1, 1, 1]});
    let push = |doc: &mut scene::Document, v: serde_json::Value| {
        serde_json::from_value(v)
            .map(|e| doc.scene.entities.push(e))
            .map_err(|e| e.to_string())
    };
    push(
        &mut doc,
        json!({
            "name": "buildings",
            "model": {"$ogRef": format!("{}#model", s.rel)},
            "static": true,
            "components": {"og.Transform": at_origin},
        }),
    )?;
    push(
        &mut doc,
        json!({
            "name": "collision",
            "components": {
                "og.Transform": at_origin,
                "og.Collider": {"shape": "trimesh", "mesh": {"$ogRef": format!("{}#collision", s.rel)}},
            },
        }),
    )?;
    let set_ref = json!({"$ogRef": format!("{}#{}", s.rel, scene::INSTANCES)});
    for (k, kind) in pieces.iter().enumerate() {
        let Some(kind) = kind else { continue };
        let role = kind.role.unwrap_or(ScatterRole::Draw);
        if role == ScatterRole::Entity || !set.instances.iter().any(|i| usize::from(i.kind) == k) {
            continue;
        }
        let ScatterTarget::Model { asset } = &kind.target else {
            return Err(format!(
                "piece {k}: a prefab's copies are entities (role entity)"
            ));
        };
        if (role == ScatterRole::Collide) != kind.collider.is_some() {
            return Err(format!(
                "piece {k}: a collider is for role collide, which needs one"
            ));
        }
        let mut components = json!({
            "og.Transform": at_origin,
            "og.TerrainScatter": {
                "model": {"$ogRef": graph.outputs[&asset.id].asset},
                "instances": set_ref,
                "kind": k,
                "distance": kind.distance.unwrap_or(200.0),
                "castShadows": kind.cast_shadows.unwrap_or(true),
                "sway": kind.sway.unwrap_or(0.0),
            },
        });
        if let Some(c) = &kind.collider {
            let mut c = scene::collider(c);
            c["instances"] = set_ref.clone();
            c["instanceKind"] = json!(k);
            components["og.Collider"] = c;
        }
        push(
            &mut doc,
            json!({"name": format!("piece-{k}"), "components": components}),
        )?;
    }
    for e in entities {
        push(&mut doc, e)?;
    }
    if let Some(site) = doc.site("") {
        for (i, entity) in doc.scene.entities.iter().enumerate() {
            let path = format!("/entities/{i}");
            doc.sites.insert(path.clone(), site.clone());
            for (component, fields) in &entity.components {
                for field in fields.keys() {
                    doc.sites.insert(
                        format!("{path}/components/{component}/{field}"),
                        site.clone(),
                    );
                }
            }
        }
    }
    doc.instances = Some(std::sync::Arc::new(set.encode()));
    Ok(Made {
        doc,
        model,
        collision: collision_glb(&collision)?,
        images,
    })
}

/// Expands every buildings asset (its scene's entities, its models as new
/// sources) once the terrains' surfaces are prepared.
pub(crate) fn expand(
    root: &Path,
    sources: &mut Vec<Source>,
    graph: &Graph,
    consumed: &mut BTreeSet<String>,
) -> Result<(), String> {
    let (libraries, generated) = super::libraries(sources)?;
    let mut extra = Vec::new();
    for s in sources.iter_mut() {
        if s.error.is_some()
            || graph
                .nodes
                .get(&s.rel)
                .is_none_or(|n| n.entry.factory != "buildings")
        {
            continue;
        }
        match make(s, graph, &libraries, &generated) {
            Ok(m) => {
                if let Ok(input) = s.input::<BuildingsInput>() {
                    consumed.insert(input.materials.id);
                }
                s.scene = Some(std::sync::Arc::new(m.doc));
                let mut model = Source::made(
                    root,
                    format!("{}#model", s.rel),
                    &crate::cook::model::MODEL,
                    m.model,
                );
                model.settings.files = m.images;
                model.settings.role = crate::cook::conform::ModelRole::Architecture;
                extra.push(model);
                let mut collision = Source::made(
                    root,
                    format!("{}#collision", s.rel),
                    &crate::cook::model::MODEL,
                    m.collision,
                );
                collision.settings.role = crate::cook::conform::ModelRole::Architecture;
                extra.push(collision);
            }
            Err(e) => s.error = Some(e),
        }
    }
    sources.extend(extra);
    Ok(())
}
