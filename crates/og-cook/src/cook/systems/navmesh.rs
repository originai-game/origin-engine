//! Checked TS navigation declarations bake through the shared native kernels.
//! Geometry is captured from imported models and scene snapshots; planning and
//! execution never reopen author files. Terrain consumers share its surface.
use super::{CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, stamp};
use crate::cook::formats::{prefab, scene::Document};
use crate::cook::source_schemas::world::{bake as input, scene::EntityInput};
use crate::cook::{formats::geometry, source_content::Graph};
use crate::format::{self, Area, BlobKind};
use og_blob::BlobWriter;
use og_core::glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_render_data::instances::{Instance, InstanceSet};
use std::collections::{BTreeMap, BTreeSet};

type Models<'a> = dyn Fn(&str) -> Result<&'a super::model::GltfSource, String> + 'a;

pub(crate) struct Prepared {
    input: input::NavmeshInput,
    origin: crate::cook::generator::source::Diagnostic,
    triangles: Vec<[Vec3; 3]>,
    /// The links its scene's og.Door entities stand for.
    doors: Vec<(u32, og_ai::nav::Link)>,
    /// Each door link's og.Door entity, by link id.
    door_names: BTreeMap<u32, String>,
    notes: Vec<String>,
    /// What the default profile's mesh must lead to.
    reach: Option<Reach>,
    hash: u64,
}

/// Somewhere a walk from [`Reach::start`] must end: `what` it is, for the
/// error, the points any of which will do, and how far off the mesh one may
/// be.
pub(crate) struct Goal {
    pub what: String,
    pub at: Vec<Vec3>,
    pub slack: f32,
}

/// What the bake must lead to for its cook to stand, through its scene's
/// doors, open or shut.
pub(crate) struct Reach {
    pub start: Vec3,
    pub goals: Vec<Goal>,
}

impl Reach {
    pub(crate) fn check(&self, mesh: &og_ai::nav::NavMesh) -> Result<(), String> {
        let opens = og_ai::nav::Filter {
            doors: true,
            ..Default::default()
        };
        let walks = |p: Vec3, slack: f32| {
            (mesh.find_path_filtered(self.start, p, Vec3::new(slack, 0.5, slack), &opens))
                .is_some_and(|path| path.complete)
        };
        let short: Vec<&str> = (self.goals.iter())
            .filter(|g| !g.at.iter().any(|p| walks(*p, g.slack)))
            .map(|g| g.what.as_str())
            .collect();
        if short.is_empty() {
            return Ok(());
        }
        Err(format!(
            "no one can walk from its start to {}",
            short.join("; ")
        ))
    }
}

impl Prepared {
    pub(crate) fn new(
        input: input::NavmeshInput,
        origin: crate::cook::generator::source::Diagnostic,
    ) -> Self {
        Self {
            input,
            origin,
            triangles: Vec::new(),
            doors: Vec::new(),
            door_names: BTreeMap::new(),
            notes: Vec::new(),
            reach: None,
            hash: 0,
        }
    }

    /// Its cook refused unless the bake leads where `reach` says.
    pub(crate) fn reaching(mut self, reach: Reach) -> Self {
        self.reach = Some(reach);
        self
    }

    fn error(&self, message: String) -> CookError {
        CookError(
            crate::cook::generator::source::Diagnostic {
                message,
                ..self.origin.clone()
            }
            .to_string(),
        )
    }
}

/// Capture geometry only after generated scenes and all model imports exist;
/// and give the doors of a scene in one navmesh that navmesh (og.Door's
/// `mesh`), which they could not name before it was.
pub(crate) fn bind(sources: &mut [Source], graph: &Graph) -> Result<(), CookError> {
    let documents: BTreeMap<_, _> = sources
        .iter()
        .filter_map(|s| s.scene.as_ref().map(|d| (s.rel.clone(), d.clone())))
        .collect();
    let schemas = documents
        .values()
        .flat_map(|d| {
            d.records
                .iter()
                .map(|(name, r)| (name.clone(), r.schema.clone()))
        })
        .collect();
    let pending: Vec<_> = sources
        .iter_mut()
        .enumerate()
        .filter_map(|(index, source)| source.navmesh.take().map(|p| (index, p)))
        .collect();
    // The navmeshes each scene is baked in.
    let mut baked_in: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (index, mut prepared) in pending {
        let source = &sources[index];
        (|| {
            let input = &prepared.input;
            let mut triangles = Vec::new();
            let mut doors = Vec::new();
            let mut door_names = BTreeMap::new();
            let mut notes = Vec::new();
            // A collider's instance set (`<asset>#instances`): the scene
            // asset's own.
            let sets = |id: &str| -> Result<InstanceSet, String> {
                let asset = id
                    .strip_suffix(&format!("#{}", crate::cook::formats::scene::INSTANCES))
                    .ok_or_else(|| format!("'{id}' is not an instance set"))?;
                let bytes = documents
                    .get(asset)
                    .and_then(|d| d.instances.as_ref())
                    .ok_or_else(|| format!("instance set '{id}' has not been made"))?;
                InstanceSet::decode(bytes)
            };
            let models = |id: &str| {
                let source = sources
                    .iter()
                    .find(|s| s.rel == id)
                    .ok_or_else(|| format!("model '{id}' has not been imported"))?;
                source
                    .gltf
                    .as_ref()
                    .ok_or_else(|| format!("model '{id}' has no checked mesh"))
            };
            if let Some(scene) = &input.scene {
                let asset = &graph.outputs[&scene.id].asset;
                let clearance = input
                    .agents
                    .iter()
                    .map(|a| a.height.unwrap_or(1.8))
                    .reduce(f32::min)
                    .unwrap_or(1.8)
                    .max(input.cell_height.unwrap_or(0.1));
                let mut pending = vec![(asset.clone(), Mat4::IDENTITY, Vec::new())];
                let mut flatten = prefab::Flattener::new(&documents, &schemas);
                while let Some((asset, matrix, mut chain)) = pending.pop() {
                    if chain.contains(&asset) {
                        return Err(format!("subscene cycle: {} -> {asset}", chain.join(" -> ")));
                    }
                    chain.push(asset.clone());
                    let doc = documents
                        .get(&asset)
                        .ok_or_else(|| format!("scene '{asset}' has not been captured"))?;
                    (baked_in.entry(asset.clone()).or_default()).insert(source.rel.clone());
                    let nodes = flatten.scene(&asset, doc).map_err(|e| e.0)?;
                    let mut out = Baked {
                        clearance,
                        triangles: &mut triangles,
                        doors: &mut doors,
                        door_names: &mut door_names,
                        notes: &mut notes,
                    };
                    for (scene, matrix) in
                        scene_triangles(&nodes, matrix, &models, &sets, &mut out)?
                    {
                        pending.push((scene, matrix, chain.clone()));
                    }
                }
            }
            for b in &input.boxes {
                let m = Mat4::from_rotation_translation(
                    rotation(b.quaternion)?,
                    vector(b.center, Vec3::ZERO),
                );
                triangles.extend(
                    og_ai::nav::bake::box_triangles(Vec3::ZERO, vector(b.size, Vec3::ONE) * 0.5)
                        .into_iter()
                        .map(|t| t.map(|v| m.transform_point3(v))),
                );
            }
            for model in &input.models {
                let asset = &graph.outputs[&model.model.id].asset;
                let placement = geometry::placement(model.transform.as_ref())?;
                model_triangles(asset, placement.matrix().as_mat4(), &models, &mut triangles)?;
            }
            let mut hash = og_core::hash::StableHasher::new();
            for value in triangles.iter().flatten().flat_map(|v| v.to_array()) {
                hash.write_u32(value.to_bits());
            }
            for (id, l) in &doors {
                hash.write_u32(*id);
                for c in [l.start, l.end].iter().flat_map(|v| v.to_array()) {
                    hash.write_u32(c.to_bits());
                }
                hash.write_u64(u64::from(l.open));
            }
            for terrain in &input.terrains {
                hash.write_u64(super::terrain::get(source, &terrain.terrain.id)?.hash);
                hash.write_u32(u32::from(terrain.water_area.unwrap_or(0)));
                hash.write_u32(terrain.water_depth.unwrap_or(0.3).to_bits());
            }
            if let Some(r) = &prepared.reach {
                let points = r.goals.iter().flat_map(|g| &g.at);
                for v in points.chain([&r.start]).flat_map(|v| v.to_array()) {
                    hash.write_u32(v.to_bits());
                }
            }
            prepared.triangles = triangles;
            prepared.doors = doors;
            prepared.door_names = door_names;
            prepared.notes = notes;
            prepared.hash = hash.finish();
            Ok(())
        })()
        .map_err(|e| prepared.error(e))?;
        sources[index].navmesh = Some(prepared);
    }
    for s in sources.iter_mut() {
        // In several navmeshes a door goes by the one the game says.
        let only = baked_in.get(&s.rel).filter(|navs| navs.len() == 1);
        let (Some(nav), Some(doc)) = (only.and_then(BTreeSet::first), &s.scene) else {
            continue;
        };
        let mut doc = doc.as_ref().clone();
        if !hang(&mut doc, nav) {
            continue;
        }
        s.scene = Some(std::sync::Arc::new(doc));
        let mut hash = og_core::hash::StableHasher::new();
        hash.write_u64(s.hash);
        hash.write_str(nav);
        s.hash = hash.finish();
    }
    Ok(())
}

/// Puts the og.Doors of `doc` that have a link and no navmesh on `nav`;
/// whether there were any.
fn hang(doc: &mut Document, nav: &str) -> bool {
    fn walk(e: &mut EntityInput, path: String, nav: &str, hung: &mut Vec<String>) {
        if let Some(door) = e.components.get_mut("og.Door")
            && !door.contains_key("mesh")
            && (door.get("link").and_then(serde_json::Value::as_u64)).is_some_and(|id| id > 0)
        {
            door.insert("mesh".into(), serde_json::json!({"$ogRef": nav}));
            hung.push(format!("{path}/components/og.Door"));
        }
        for (i, child) in e.children.iter_mut().enumerate() {
            walk(child, format!("{path}/children/{i}"), nav, hung);
        }
    }
    let mut hung = Vec::new();
    for (i, e) in doc.scene.entities.iter_mut().enumerate() {
        walk(e, format!("/entities/{i}"), nav, &mut hung);
    }
    // Said to be where its link is.
    for door in &hung {
        if let Some(site) = doc.site(&format!("{door}/link")) {
            doc.sites.insert(format!("{door}/mesh"), site);
        }
    }
    !hung.is_empty()
}

fn vector(value: Option<[f32; 3]>, default: Vec3) -> Vec3 {
    value.map_or(default, Vec3::from_array)
}

fn rotation(value: Option<[f32; 4]>) -> Result<Quat, String> {
    let q = value.map_or(Quat::IDENTITY, Quat::from_array).as_dquat();
    if q.length_squared() < 1e-12 {
        return Err("quaternion is not a rotation (zero length)".into());
    }
    Ok(q.normalize().as_quat())
}

fn model_triangles(
    id: &str,
    matrix: Mat4,
    models: &Models<'_>,
    out: &mut Vec<[Vec3; 3]>,
) -> Result<(), String> {
    let mesh = super::model::operand_geometry(models(id)?, None)?;
    out.extend(
        mesh.indices.as_chunks::<3>().0.iter().map(|t| {
            t.map(|i| matrix.transform_point3(Vec3::from_array(mesh.positions[i as usize])))
        }),
    );
    Ok(())
}

/// The scene loader binds a Geometry to the first part in default-scene
/// depth-first order. Its collider is primitive-local, not node-transformed.
fn capsule_rows(id: &str, models: &Models<'_>) -> Result<Vec<[f32; 7]>, String> {
    let src = models(id)?;
    let scene = src.doc.default_scene().or_else(|| src.doc.scenes().next());
    let mut stack: Vec<_> = scene.iter().flat_map(|s| s.nodes()).collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        if let Some(mesh) = node.mesh()
            && let Some(p) = mesh
                .primitives()
                .find(|p| p.mode() == gltf::mesh::Mode::Triangles)
        {
            let prim = &src.json["meshes"][mesh.index()]["primitives"][p.index()];
            let rows = prim["extras"]
                .get("ogCapsules")
                .ok_or_else(|| format!("model '{id}': first geometry needs extras.ogCapsules"))?;
            return serde_json::from_value(rows.clone())
                .map_err(|e| format!("model '{id}': ogCapsules: {e}"));
        }
        let start = stack.len();
        stack.extend(node.children());
        stack[start..].reverse();
    }
    Err(format!("model '{id}' has no geometry for ogCapsules"))
}

fn numbers<const N: usize>(
    b: Option<&serde_json::Map<String, serde_json::Value>>,
    key: &str,
) -> Option<[f32; N]> {
    let values: Vec<_> = b?
        .get(key)?
        .as_array()?
        .iter()
        .map(|v| v.as_f64().map(|v| v as f32))
        .collect::<Option<_>>()?;
    values.try_into().ok()
}

/// What a scene's entities give a bake.
struct Baked<'a> {
    clearance: f32,
    triangles: &'a mut Vec<[Vec3; 3]>,
    doors: &'a mut Vec<(u32, og_ai::nav::Link)>,
    door_names: &'a mut BTreeMap<u32, String>,
    notes: &'a mut Vec<String>,
}

impl Baked<'_> {
    // Recast rasterises surfaces, not volumes. A hollow box could leave
    // walkable floor inside a wide trunk or add a floor on top of a branch.
    // Downward faces leave no headroom inside, even for the shortest agent.
    fn obstacle(&mut self, lo: Vec3, hi: Vec3) {
        let layers = ((hi.y - lo.y) / self.clearance)
            .ceil()
            .clamp(1., u16::MAX as f32) as u32;
        for i in 0..=layers {
            let y = lo.y + (hi.y - lo.y) * (i as f32 / layers as f32);
            let a = Vec3::new(lo.x, y, lo.z);
            let b = Vec3::new(hi.x, y, lo.z);
            let c = Vec3::new(hi.x, y, hi.z);
            let d = Vec3::new(lo.x, y, hi.z);
            self.triangles.extend([[a, b, c], [a, c, d]]);
        }
    }
}

/// The asset a component's reference field names.
fn reference(v: Option<&serde_json::Value>) -> Option<&str> {
    let v = v?;
    v.as_str()
        .or_else(|| v.get("$ogRef").and_then(serde_json::Value::as_str))
}

/// Every entity's drawn model and solid collider, placed: a box, sphere,
/// capsule or cylinder as its box; a capsule chain instead of its drawn
/// model as one world box per segment; a trimesh or convex shape as its mesh;
/// a collider over an instance set at each instance of its kind; and each
/// og.Door with a link a door link across its leaf, which the leaf's own
/// box seals and, where it swings or slides to, stands in the way of too.
fn scene_triangles(
    nodes: &[prefab::Node],
    parent: Mat4,
    models: &Models<'_>,
    sets: &dyn Fn(&str) -> Result<InstanceSet, String>,
    out: &mut Baked<'_>,
) -> Result<Vec<(String, Mat4)>, String> {
    let mut scenes = Vec::new();
    for e in nodes {
        let t = e.components.get("og.Transform");
        let m = parent
            * Mat4::from_scale_rotation_translation(
                vector(numbers(t, "scale"), Vec3::ONE),
                rotation(numbers(t, "quaternion"))?,
                vector(numbers(t, "position"), Vec3::ZERO),
            );
        let dynamic = e.components.get("og.RigidBody").is_some_and(|r| {
            r.get("kind")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("dynamic")
                == "dynamic"
        });
        if let Some(scene) = &e.subscene {
            scenes.push((scene.clone(), m));
        }
        let collider = e.components.get("og.Collider");
        let shape = collider
            .and_then(|c| c.get("shape"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("box");
        if let Some(model) = &e.model
            && !dynamic
            && shape != "capsules"
        {
            model_triangles(model, m, models, out.triangles)?;
        }
        if let Some(c) = collider
            && !dynamic
            && c.get("sensor").and_then(serde_json::Value::as_bool) != Some(true)
            && c.get("enabled").and_then(serde_json::Value::as_bool) != Some(false)
        {
            let scalar = |key: &str, default| {
                c.get(key)
                    .and_then(serde_json::Value::as_f64)
                    .map_or(default, |v| v as f32)
            };
            let offset = vector(numbers(Some(c), "offset"), Vec3::ZERO);
            let copies = |place: &mut dyn FnMut(Vec3, Option<&Instance>)| -> Result<(), String> {
                if let Some(id) = reference(c.get("instances")) {
                    let set = sets(id)?;
                    let kind = c
                        .get("instanceKind")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0);
                    let origin = og_core::glam::DVec3::from_array(set.origin).as_vec3();
                    for i in set.instances.iter().filter(|i| u64::from(i.kind) == kind) {
                        place(origin, Some(i));
                    }
                } else {
                    place(Vec3::ZERO, None);
                }
                Ok(())
            };
            let half = match shape {
                "box" => Some(vector(numbers(Some(c), "size"), Vec3::ONE) * 0.5),
                "sphere" => Some(Vec3::splat(scalar("radius", 0.5))),
                "capsule" | "cylinder" => {
                    let r = scalar("radius", 0.5);
                    Some(Vec3::new(
                        r,
                        scalar("height", 1.0) * 0.5 + if shape == "capsule" { r } else { 0.0 },
                        r,
                    ))
                }
                "capsules" => {
                    let mesh = reference(c.get("mesh"))
                        .or_else(|| e.capsule_model())
                        .ok_or_else(|| {
                            format!(
                                "entity '{}': capsules needs a model with extras.ogCapsules",
                                e.name
                            )
                        })?;
                    let rows = capsule_rows(mesh, models)?;
                    let local = rotation(numbers(Some(c), "quaternion"))?;
                    // As PhysicsSystem::collider_bounds: scale endpoints before
                    // the local turn, inflate each by the largest axis, and
                    // never join a high branch's bounds to the trunk's.
                    let (scale, turn, at) = m.to_scale_rotation_translation();
                    copies(&mut |origin, instance| {
                        let (s, q, p) = match instance {
                            Some(i) => (
                                scale * i.scale(),
                                turn * i.rotation(),
                                at + turn * (scale * (origin + Vec3::from_array(i.position))),
                            ),
                            None => (scale, turn, at),
                        };
                        let center = p + q * (offset * s);
                        let point = |v: Vec3| center + (q * local) * (s * v);
                        for &[x, y, z, u, v, w, r] in &rows {
                            let a = point(Vec3::new(x, y, z));
                            let b = point(Vec3::new(u, v, w));
                            let radius = Vec3::splat(r * s.abs().max_element());
                            out.obstacle(a.min(b) - radius, a.max(b) + radius);
                        }
                    })?;
                    None
                }
                "trimesh" | "convex" => {
                    match reference(c.get("mesh")) {
                        Some(mesh) => model_triangles(mesh, m, models, out.triangles)?,
                        None => out.notes.push(format!(
                            "entity '{}': its {shape} collider names no mesh",
                            e.name
                        )),
                    }
                    None
                }
                _ => {
                    out.notes.push(format!(
                        "entity '{}': a {shape} collider is not baked",
                        e.name
                    ));
                    None
                }
            };
            if let Some(half) = half {
                let shape = og_ai::nav::bake::box_triangles(offset, half);
                copies(&mut |origin, instance| {
                    let p =
                        instance.map_or(m, |i| m * Mat4::from_translation(origin) * i.transform());
                    out.triangles
                        .extend(shape.iter().map(|t| t.map(|v| p.transform_point3(v))));
                })?;
            }
        }
        if let Some(d) = e.components.get("og.Door") {
            let id = d
                .get("link")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32;
            let width = e
                .components
                .get("og.Collider")
                .and_then(|c| numbers::<3>(Some(c), "size"))
                .map_or(1.0, |s| s[0]);
            if id > 0 {
                out.door_names.insert(id, e.name.clone());
                let far = |name| {
                    d.get(name)
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0)
                };
                let (swing, slide) = (far("swing") as f32, far("slide") as f32);
                let c = e.components.get("og.Collider");
                if let Some(size) = numbers::<3>(c, "size").filter(|_| swing != 0.0 || slide != 0.0)
                {
                    let open =
                        m * Mat4::from_rotation_y(swing) * Mat4::from_translation(Vec3::Z * slide);
                    let offset = vector(numbers(c, "offset"), Vec3::ZERO);
                    let leaf = og_ai::nav::bake::box_triangles(offset, Vec3::from(size) / 2.0);
                    (out.triangles)
                        .extend(leaf.iter().map(|t| t.map(|v| open.transform_point3(v))));
                }
                // From a step before the closed leaf to a step past it.
                let across = |z: f32| m.transform_point3(Vec3::new(width / 2.0, 0.0, z));
                out.doors.push((
                    id,
                    og_ai::nav::Link {
                        start: across(-0.6),
                        end: across(0.6),
                        kind: og_ai::nav::LinkKind::Door,
                        bidirectional: true,
                        cost: 0.0,
                        duration: 0.0,
                        open: d
                            .get("open")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                        game: false,
                        area: 0,
                    },
                ));
            }
        }
        scenes.extend(scene_triangles(&e.children, m, models, sets, out)?);
    }
    Ok(scenes)
}

/// The terrain as a body meets it: its field, with the renderer's diagonals
/// and holes and without a quantized reload, and what stands on it.
fn terrain_triangles(
    source: &Source,
    terrain: &input::NavTerrain,
    bounds: Option<(Vec3, Vec3)>,
    column: f32,
    out: &mut Vec<[Vec3; 3]>,
) -> Result<usize, String> {
    let field = super::terrain::get(source, &terrain.terrain.id)?.surface()?;
    let position = vector(terrain.position, Vec3::ZERO);
    let (cols, rows) = (field.columns as usize, field.rows as usize);
    // A stride beyond the grid is equivalent to its extent; cap before
    // adding it to an index so even a finite f32::MAX cannot overflow.
    let step = (terrain.step.unwrap_or(1.0).max(1.0) as usize).min(cols.max(rows));
    let cut = |c: usize, r: usize| {
        let Some(h) = &field.holes else {
            return false;
        };
        let (c1, r1) = ((c + step).min(cols - 1), (r + step).min(rows - 1));
        let n = (r..r1)
            .flat_map(|r| (c..c1).map(move |c| (c, r)))
            .filter(|&(c, r)| h[r * (cols - 1) + c] != 0)
            .count();
        n * 2 > (c1 - c) * (r1 - r)
    };
    let size = field.size;
    let cell = (size[0] / (cols - 1) as f32, size[1] / (rows - 1) as f32);
    let height = |c: usize, r: usize| field.heights[r.min(rows - 1) * cols + c.min(cols - 1)];
    let at = |c: usize, r: usize| {
        let (c, r) = (c.min(cols - 1), r.min(rows - 1));
        Vec3::new(
            position.x - size[0] * 0.5 + c as f32 * cell.0,
            position.y + height(c, r),
            position.z - size[1] * 0.5 + r as f32 * cell.1,
        )
    };
    let before = out.len();
    for r in (0..rows - 1).step_by(step) {
        for c in (0..cols - 1).step_by(step) {
            let (p00, p10) = (at(c, r), at(c + step, r));
            let (p01, p11) = (at(c, r + step), at(c + step, r + step));
            let inside = bounds.is_none_or(|(lo, hi)| {
                p11.x >= lo.x && p00.x <= hi.x && p11.z >= lo.z && p00.z <= hi.z
            });
            if inside && !cut(c, r) {
                if og_core::math::heightfield_zigzag(
                    height(c, r),
                    height(c + step, r),
                    height(c, r + step),
                    height(c + step, r + step),
                ) {
                    out.extend([[p00, p01, p11], [p00, p11, p10]]);
                } else {
                    out.extend([[p00, p01, p10], [p01, p11, p10]]);
                }
            }
        }
    }
    // The rock faces, foundations and laid ground standing on the field: the
    // solid a body meets there.
    let stands = out.len();
    out.extend(
        (field.cliffs.solid()?.into_iter())
            .map(|t| t.map(|v| v + position))
            .filter(|&[a, b, c]| {
                let (low, high) = (a.min(b).min(c), a.max(b).max(c));
                bounds.is_none_or(|(lo, hi)| {
                    high.x >= lo.x && low.x <= hi.x && high.z >= lo.z && low.z <= hi.z
                })
            }),
    );
    let inside = filling(&out[before..stands], &out[stands..], column);
    out.extend(inside);
    Ok(out.len() - before)
}

/// What fills the solid `rock` standing on `field`, in columns `side` wide. A
/// bake knows surfaces alone, and the rock is a shell round air: the field
/// goes on under it as a floor. A place is in the rock where the next surface
/// over it faces up, and under a roof or in a cave where it faces down.
fn filling(field: &[[Vec3; 3]], rock: &[[Vec3; 3]], side: f32) -> Vec<[Vec3; 3]> {
    // Each column's surfaces: how high, and whether each faces up.
    let mut columns: BTreeMap<(i32, i32), Vec<(f32, bool)>> = BTreeMap::new();
    let mut cross = |&[a, b, c]: &[Vec3; 3], standing: bool| {
        let (ab, ac) = ((b - a).xz(), (c - a).xz());
        let whole = ab.perp_dot(ac);
        if whole.abs() < 1e-9 {
            return;
        }
        let low = (a.min(b).min(c).xz() / side - 0.5).ceil().as_ivec2();
        let high = (a.max(b).max(c).xz() / side - 0.5).floor().as_ivec2();
        for z in low.y..=high.y {
            for x in low.x..=high.x {
                let at = (Vec2::new(x as f32, z as f32) + 0.5) * side - a.xz();
                let (v, w) = (at.perp_dot(ac) / whole, ab.perp_dot(at) / whole);
                if v < 0.0 || w < 0.0 || v + w > 1.0 {
                    continue;
                }
                let surface = (a.y + v * (b.y - a.y) + w * (c.y - a.y), whole < 0.0);
                if standing {
                    columns.entry((x, z)).or_default().push(surface);
                } else if let Some(column) = columns.get_mut(&(x, z)) {
                    column.push(surface);
                }
            }
        }
    };
    rock.iter().for_each(|t| cross(t, true));
    field.iter().for_each(|t| cross(t, false));
    let mut out = Vec::new();
    for ((x, z), mut surfaces) in columns {
        surfaces.sort_by(|a, b| a.0.total_cmp(&b.0));
        for pair in surfaces.windows(2) {
            // Short of the surface over it, which slopes within the column.
            let (low, high) = (pair[0].0, pair[1].0 - side);
            if pair[1].1 && high > low {
                // Upright, across the column: a bake takes one for solid from
                // its foot to its top.
                let at = |k: i32, y| Vec3::new((x + k) as f32 * side, y, (z + k) as f32 * side);
                let (a, b, c, d) = (at(0, low), at(1, low), at(1, high), at(0, high));
                out.extend([[a, b, c], [a, c, d]]);
            }
        }
    }
    out
}

/// Emits NavMesh area shapes for a terrain's cooked sea, rivers and lakes
/// whose water depth reaches `terrain.water_depth` (default 0.3 m).
fn terrain_water_areas(
    source: &Source,
    terrain: &input::NavTerrain,
    out: &mut Vec<(og_ai::nav::Shape, u8)>,
) -> Result<usize, String> {
    let Some(area_id) = terrain.water_area.filter(|&id| (1..=63).contains(&id)) else {
        return Ok(0);
    };
    let field = super::terrain::get(source, &terrain.terrain.id)?.surface()?;
    let position = vector(terrain.position, Vec3::ZERO);
    let min_depth = terrain.water_depth.unwrap_or(0.3).max(0.0);
    let before = out.len();
    let min_h = field.heights.iter().copied().fold(f32::INFINITY, f32::min);
    let base_bottom = position.y + if min_h.is_finite() { min_h } else { 0.0 } - 1.0;

    if let Some((Some(sea), _)) = field.generated {
        let top = position.y + sea - min_depth;
        if top > base_bottom {
            let hx = field.size[0] * 0.5;
            let hz = field.size[1] * 0.5;
            out.push((
                og_ai::nav::Shape::Box {
                    min: Vec3::new(position.x - hx, base_bottom, position.z - hz),
                    max: Vec3::new(position.x + hx, top, position.z + hz),
                },
                area_id,
            ));
        }
    }

    if let Some(water) = &field.water {
        let mut rivers: BTreeMap<u32, Vec<&format::TerrainRiverRow>> = BTreeMap::new();
        for row in &water.rivers {
            rivers.entry(row.river).or_default().push(row);
        }
        for pts in rivers.values() {
            for seg in pts.windows(2) {
                let (a, b) = (seg[0], seg[1]);
                if a.depth.max(b.depth) < min_depth {
                    continue;
                }
                let dx = b.x - a.x;
                let dz = b.z - a.z;
                let len = (dx * dx + dz * dz).sqrt();
                if len < 1e-4 {
                    continue;
                }
                let width = a.width.max(b.width).max(0.5);
                let top = position.y + a.level.max(b.level) - min_depth;
                let bottom = position.y + (a.level - a.depth).min(b.level - b.depth) - 1.0;
                if top <= bottom {
                    continue;
                }
                // Shape::Oriented local +x maps to (cos yaw, 0, -sin yaw).
                let yaw = og_core::math::atan2(-dz, dx);
                out.push((
                    og_ai::nav::Shape::Oriented {
                        center: Vec3::new(
                            position.x + (a.x + b.x) * 0.5,
                            (bottom + top) * 0.5,
                            position.z + (a.z + b.z) * 0.5,
                        ),
                        half: Vec3::new(
                            len * 0.5 + width * 0.25,
                            (top - bottom) * 0.5,
                            width * 0.5,
                        ),
                        yaw,
                    },
                    area_id,
                ));
            }
        }
        for lake in &water.lakes {
            if lake.depth < min_depth || lake.vertex_count == 0 {
                continue;
            }
            let start = lake.vertex_start as usize;
            let end = start.saturating_add(lake.vertex_count as usize);
            let Some(verts) = water.vertices.get(start..end) else {
                continue;
            };
            let (mut min_x, mut max_x) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut min_z, mut max_z) = (f32::INFINITY, f32::NEG_INFINITY);
            for v in verts {
                min_x = min_x.min(v.x);
                max_x = max_x.max(v.x);
                min_z = min_z.min(v.z);
                max_z = max_z.max(v.z);
            }
            let top = position.y + lake.level - min_depth;
            let bottom = position.y + lake.level - lake.depth - 1.0;
            if min_x < max_x && min_z < max_z && top > bottom {
                out.push((
                    og_ai::nav::Shape::Box {
                        min: Vec3::new(position.x + min_x, bottom, position.z + min_z),
                        max: Vec3::new(position.x + max_x, top, position.z + max_z),
                    },
                    area_id,
                ));
            }
        }
    }

    Ok(out.len() - before)
}

fn areas(input: &[input::Area]) -> Vec<(og_ai::nav::Shape, u8)> {
    input
        .iter()
        .map(|area| {
            use input::AreaShape::*;
            use og_ai::nav::Shape;
            let shape = match &area.shape {
                Box { center, size, yaw } => {
                    let center = vector(*center, Vec3::ZERO);
                    let half = vector(*size, Vec3::ONE) * 0.5;
                    match yaw.unwrap_or(0.0) {
                        0.0 => Shape::Box {
                            min: center - half,
                            max: center + half,
                        },
                        yaw => Shape::Oriented { center, half, yaw },
                    }
                }
                Cylinder {
                    center,
                    radius,
                    height,
                } => Shape::Cylinder {
                    base: vector(*center, Vec3::ZERO),
                    radius: radius.max(0.0),
                    height: height.unwrap_or(2.0).max(0.0),
                },
                Convex {
                    points,
                    bottom,
                    top,
                } => Shape::Convex {
                    points: points
                        .iter()
                        .copied()
                        .map(og_core::glam::Vec2::from_array)
                        .collect(),
                    bottom: bottom.unwrap_or(-1.0),
                    top: top.unwrap_or(2.0),
                },
            };
            (shape, area.id)
        })
        .collect()
}

fn links(input: &[input::Link]) -> Result<Vec<(u32, og_ai::nav::Link)>, CookError> {
    let mut ids = BTreeSet::new();
    input
        .iter()
        .map(|link| {
            if !ids.insert(link.id) {
                return Err(CookError(format!("link id {} is used twice", link.id)));
            }
            Ok((
                link.id,
                og_ai::nav::Link {
                    start: Vec3::from_array(link.start),
                    end: Vec3::from_array(link.end),
                    kind: match link.kind {
                        None | Some(input::LinkKind::Jump) => og_ai::nav::LinkKind::Jump,
                        Some(input::LinkKind::Ladder) => og_ai::nav::LinkKind::Ladder,
                        Some(input::LinkKind::Door) => og_ai::nav::LinkKind::Door,
                        Some(input::LinkKind::Teleport) => og_ai::nav::LinkKind::Teleport,
                    },
                    bidirectional: link.bidirectional.unwrap_or(true),
                    cost: link.cost.unwrap_or(0.0).max(0.0),
                    duration: link.duration.unwrap_or(0.0).max(0.0),
                    open: link.open.unwrap_or(true),
                    game: matches!(link.traverse, Some(input::Traverse::Game)),
                    area: link.area.unwrap_or(0).min(63),
                },
            ))
        })
        .collect()
}

pub(crate) fn cook_navmesh(s: &Source, stamp: u64) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let prepared = s.navmesh.as_ref().expect("bound typed navigation");
    let input = &prepared.input;
    let mut areas_list = Vec::new();
    let mut notes = prepared.notes.clone();
    for terrain in &input.terrains {
        let added = terrain_water_areas(s, terrain, &mut areas_list).map_err(CookError)?;
        if added > 0 {
            notes.push(format!(
                "terrain '{}': {added} water area shapes",
                terrain.terrain.id
            ));
        }
    }
    areas_list.extend(areas(&input.areas));
    let areas = areas_list;
    let authored_links = links(&input.links)?;
    for (id, _) in &prepared.doors {
        if authored_links.iter().any(|(i, _)| i == id) {
            return Err(prepared.error(format!(
                "link id {id} is a link line's and a door's in its scene"
            )));
        }
    }
    let mut profiles = Vec::new();
    let mut names = BTreeSet::new();
    for agent in &input.agents {
        let name = agent.name.as_deref().unwrap_or("");
        if !names.insert(name) {
            return Err(CookError(format!("agent profile '{name}' is used twice")));
        }
        profiles.push((name, Some(agent)));
    }
    if let Some(i) = profiles.iter().position(|(n, _)| n.is_empty()) {
        let unnamed = profiles.remove(i);
        profiles.insert(0, unnamed);
    }
    if profiles.is_empty() {
        profiles.push(("", None));
    }
    let bounds = input.bounds.as_ref().map(|b| {
        (
            vector(b.min, Vec3::splat(-10.0)),
            vector(b.max, Vec3::splat(10.0)),
        )
    });
    let mut tris = prepared.triangles.clone();
    for terrain in &input.terrains {
        let column = input.cell_size.unwrap_or(0.2);
        let n = terrain_triangles(s, terrain, bounds, column, &mut tris).map_err(CookError)?;
        notes.push(format!("terrain '{}': {n} triangles", terrain.terrain.id));
    }
    if tris.iter().flatten().any(|v| !v.is_finite()) {
        return Err(CookError("placed navigation geometry is not finite".into()));
    }
    let mut baked = Vec::with_capacity(profiles.len());
    for (name, agent) in &profiles {
        let params = og_ai::nav::NavParams {
            cell_size: input.cell_size.unwrap_or(0.2),
            cell_height: input.cell_height.unwrap_or(0.1),
            agent_radius: agent.and_then(|a| a.radius).unwrap_or(0.4),
            agent_height: agent.and_then(|a| a.height).unwrap_or(1.8),
            agent_climb: agent.and_then(|a| a.climb).unwrap_or(0.4),
            max_slope: agent.and_then(|a| a.slope).unwrap_or(45.0),
            tile_size: input.tile_size.unwrap_or(32.0).clamp(8.0, 256.0) as u32,
            max_error: input.max_error.unwrap_or(1.3),
        };
        let baked_grid = og_ai::nav::bake::bake(&tris, &params, bounds).map_err(CookError)?;
        // Scale cooked og.Door link endpoints outward per profile so wider agents land
        // outside the eroded doorway border cleanly.
        let half_span = (params.agent_radius + 0.35).max(0.6);
        let mut profile_links = authored_links.clone();
        for (id, door) in &prepared.doors {
            let mut l = door.clone();
            let mid = (l.start + l.end) * 0.5;
            let dir = (l.end - l.start).normalize_or(Vec3::Z);
            l.start = mid - dir * half_span;
            l.end = mid + dir * half_span;
            profile_links.push((*id, l));
        }
        if let Some(reach) = prepared.reach.as_ref().filter(|_| baked.is_empty()) {
            let mesh = og_ai::nav::NavMesh::build_with_areas(baked_grid.clone(), areas.clone());
            let mesh = mesh.with_links(profile_links.clone());
            reach.check(&mesh).map_err(CookError)?;
        }
        let mut own = Vec::new();
        let (w, polys, tiles) = navmesh_blob(
            &baked_grid,
            &params,
            &areas,
            &profile_links,
            &prepared.door_names,
            stamp,
            &mut own,
        )?;
        baked.push((*name, baked_grid.meta, w, polys, tiles, own));
    }
    let (_, meta, mut w, polys, tiles, own) = baked.remove(0);
    notes.extend(own);
    if profiles.len() > 1 || !profiles[0].0.is_empty() {
        let mut names = profiles[0].0.to_string();
        for (name, _, b, polys, tiles, own) in baked {
            notes.push(format!(
                "agent profile '{name}': {polys} polygons in {tiles} tiles"
            ));
            notes.extend(
                own.into_iter()
                    .map(|n| format!("agent profile '{name}': {n}")),
            );
            w.raw(&format!("profile.{name}"), b.finish(), 16);
            names.push('\n');
            names.push_str(name);
        }
        w.raw("profiles", names.into_bytes(), 1);
    }
    notes.insert(
        0,
        format!(
            "navmesh: {} triangles into {} × {} cells, {polys} polygons in {tiles} tiles",
            tris.len(),
            meta.width,
            meta.depth
        ),
    );
    Ok((w.finish(), notes))
}

#[inline]
fn pack_u16_pair(lo: u16, hi: u16) -> u32 {
    u32::from(lo) | (u32::from(hi) << 16)
}

/// Writes a Detour-grade `og.NavMesh` blob: per-tile convex polygons (<= 6
/// verts), `DetailMesh` heights, 16-bit quantized `BVTree`, and LZ4-compressed
/// eroded Recast `CompactHeightfield` tile layers for independent dynamic edits.
fn navmesh_blob(
    baked: &og_ai::nav::BakedGrid,
    params: &og_ai::nav::NavParams,
    areas: &[(og_ai::nav::Shape, u8)],
    links: &[(u32, og_ai::nav::Link)],
    doors: &BTreeMap<u32, String>,
    stamp: u64,
    notes: &mut Vec<String>,
) -> Result<(BlobWriter, usize, usize), CookError> {
    let mesh = og_ai::nav::NavMesh::build_with_areas(baked.clone(), areas.to_vec());
    let gm = baked.meta;
    let meta = format::NavMeshMeta {
        cell_size: params.cell_size,
        cell_height: params.cell_height,
        agent_height: params.agent_height,
        agent_radius: params.agent_radius,
        agent_climb: params.agent_climb,
        max_slope: params.max_slope,
        tile_size: params.tile_size,
        max_error: params.max_error,
        origin_x: gm.origin.x,
        origin_y: gm.origin.y,
        origin_z: gm.origin.z,
        width: gm.width,
        depth: gm.depth,
        tiles_x: gm.tiles_x,
        tiles_z: gm.tiles_z,
        border_size: u32::from(gm.border_size),
    };
    let mut tiles = Vec::with_capacity(mesh.tiles.len());
    let mut verts = Vec::new();
    let mut polys = Vec::new();
    let mut bv_nodes = Vec::new();
    let mut detail_verts_bytes = Vec::new();
    let mut detail_tris_bytes = Vec::new();
    let mut layers_bytes = Vec::new();
    let mut detail_vert_cursor = 0u32;
    let mut detail_tri_cursor = 0u32;

    for t in &mesh.tiles {
        let vert_first = verts.len() as u32;
        let poly_first = polys.len() as u32;
        let bv_first = bv_nodes.len() as u32;
        let detail_vert_first = detail_vert_cursor;
        let detail_tri_first = detail_tri_cursor;
        let layer_offset = layers_bytes.len() as u32;

        for v in &t.verts {
            verts.push(format::NavVertRow {
                x: v.x,
                y: v.y,
                z: v.z,
            });
        }
        for (pi, p) in t.polys.iter().enumerate() {
            let dm = t.detail_meshes.get(pi).copied().unwrap_or_default();
            polys.push(format::NavPolyRow {
                verts_01: pack_u16_pair(p.verts[0], p.verts[1]),
                verts_23: pack_u16_pair(p.verts[2], p.verts[3]),
                verts_45: pack_u16_pair(p.verts[4], p.verts[5]),
                neis_01: pack_u16_pair(p.neighbors[0], p.neighbors[1]),
                neis_23: pack_u16_pair(p.neighbors[2], p.neighbors[3]),
                neis_45: pack_u16_pair(p.neighbors[4], p.neighbors[5]),
                meta_packed: u32::from(p.vert_count)
                    | (u32::from(p.area) << 8)
                    | (u32::from(p.region) << 16),
                detail_vert_base: dm.vert_base,
                detail_counts: pack_u16_pair(dm.vert_count, dm.tri_count),
                detail_tri_base: dm.tri_base,
                flags_pad: 0,
            });
        }
        for b in &t.bv_tree {
            bv_nodes.push(format::NavBvNodeRow {
                bmin_xy: pack_u16_pair(b.bmin[0], b.bmin[1]),
                bmin_z_bmax_x: pack_u16_pair(b.bmin[2], b.bmax[0]),
                bmax_yz: pack_u16_pair(b.bmax[1], b.bmax[2]),
                index: b.i,
            });
        }
        for v in &t.detail_verts {
            detail_verts_bytes.extend_from_slice(&v.x.to_le_bytes());
            detail_verts_bytes.extend_from_slice(&v.y.to_le_bytes());
            detail_verts_bytes.extend_from_slice(&v.z.to_le_bytes());
        }
        detail_vert_cursor += t.detail_verts.len() as u32;
        for tri in &t.detail_tris {
            detail_tris_bytes.extend_from_slice(tri);
        }
        detail_tri_cursor += t.detail_tris.len() as u32;
        layers_bytes.extend_from_slice(&t.layer_lz4);

        tiles.push(format::NavTileRow {
            bmin_x: t.bmin.x,
            bmin_y: t.bmin.y,
            bmin_z: t.bmin.z,
            bmax_x: t.bmax.x,
            bmax_y: t.bmax.y,
            bmax_z: t.bmax.z,
            vert_first,
            vert_count: t.verts.len() as u32,
            poly_first,
            poly_count: t.polys.len() as u32,
            detail_vert_first,
            detail_vert_count: t.detail_verts.len() as u32,
            detail_tri_first,
            detail_tri_count: t.detail_tris.len() as u32,
            bv_first,
            bv_count: t.bv_tree.len() as u32,
            layer_offset,
            layer_len: t.layer_lz4.len() as u32,
        });
    }

    let mut w = BlobWriter::new(format::NavMesh::type_hash(), stamp);
    w.table("meta", &[meta], format::row_hash::<format::NavMeshMeta>())
        .table("tiles", &tiles, format::row_hash::<format::NavTileRow>())
        .table("verts", &verts, format::row_hash::<format::NavVertRow>())
        .table("polys", &polys, format::row_hash::<format::NavPolyRow>())
        .table(
            "bv_nodes",
            &bv_nodes,
            format::row_hash::<format::NavBvNodeRow>(),
        )
        .raw("detail_verts", detail_verts_bytes, 4)
        .raw("detail_tris", detail_tris_bytes, 1)
        .raw("tile_layers_lz4", layers_bytes, 4);
    if !areas.is_empty() {
        let mut shapes = Vec::new();
        for (shape, area) in areas {
            shapes.push(*area);
            shape.write(&mut shapes);
        }
        w.raw("areas", shapes, 4);
        notes.push(format!(
            "areas: {} shapes, {} polygons off the ground area",
            areas.len(),
            mesh.tiles
                .iter()
                .flat_map(|t| &t.polys)
                .filter(|p| p.area != 0)
                .count()
        ));
    }
    if !links.is_empty() {
        let linked = og_ai::nav::NavMesh::from_tiles(gm, mesh.tiles.clone())
            .map(|m| m.with_links(links.to_vec()));
        let mut bytes = Vec::new();
        for (id, l) in links {
            bytes.extend_from_slice(&id.to_le_bytes());
            l.write(&mut bytes);
        }
        w.raw("links", bytes, 4);
        // A link with an end off the mesh is kept (a later edit may bring
        // the mesh to it) and said: a warning when it stands over the bake,
        // a note when it lies wholly outside the bake's bounds.
        let lo = gm.origin;
        let hi = lo + Vec3::new(gm.width as f32, 0.0, gm.depth as f32) * params.cell_size;
        let over = |p: Vec3| (lo.x..=hi.x).contains(&p.x) && (lo.z..=hi.z).contains(&p.z);
        let (mut off, mut outside) = (Vec::new(), Vec::new());
        for (id, l) in links {
            if linked.as_ref().is_some_and(|m| m.link_ends(*id).is_some()) {
                continue;
            }
            let named = match doors.get(id) {
                Some(door) => format!("{id} (door '{door}')"),
                None => id.to_string(),
            };
            if over(l.start) || over(l.end) {
                off.push(named);
            } else {
                outside.push(named);
            }
        }
        notes.push(format!("links: {}", links.len()));
        if !outside.is_empty() {
            notes.push(format!(
                "links {} lie outside the bake's bounds; agents on this mesh never cross them",
                outside.join(", ")
            ));
        }
        if !off.is_empty() {
            notes.push(format!("warning: links {} have an end with no walkable floor for the agent within 1 m; agents never cross them", off.join(", ")));
        }
    }
    Ok((w, mesh.poly_count(), mesh.tiles.len()))
}

pub(crate) static NAVMESH: KindDef = KindDef {
    name: "navmesh",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_nav_mesh,
};
pub(crate) static KINDS: &[&KindDef] = &[&NAVMESH];

fn plan_nav_mesh<'a>(
    _: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let prepared = s.navmesh.as_ref().expect("bound typed navigation");
    let st = stamp(
        &[Area::Nav],
        &[b"typed navmesh", &hash, &prepared.hash.to_le_bytes()],
    );
    outs.push((
        s.rel.clone(),
        format::NavMesh::NAME,
        st,
        Box::new(NavMeshJob(s)),
    ));
}
struct NavMeshJob<'a>(&'a Source);
impl Job for NavMeshJob<'_> {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        cook_navmesh(self.0, p.stamp).map_err(|e| {
            self.0
                .navmesh
                .as_ref()
                .expect("bound typed navigation")
                .error(e.0)
        })
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}
