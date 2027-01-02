//! The IDL's `nav` module over og-ai's nav: grids, flow fields, navmeshes
//! (cooked, or built over a flat floor), path queries, obstacles and the
//! agents' paths. The registry is the engine's (`agents::Modules::navs`);
//! og.nav's system and state block are the world's.

use crate::engine::{Engine, engine};
use crate::host::wire::{
    self, FlowDesc, NavAlgorithm, NavAreaDesc, NavBakeDesc, NavBox, NavCell, NavGridDesc,
    NavLinkDesc, NavLinkKind, NavMeshDesc, NavMeshInfo, NavPath, NavRebuild, NavShape,
    NavShapeKind, NavVoxelsDesc, PathDesc, TilemapGridDesc,
};
use og_ai::nav::cooked::BundleNav;
use og_ai::nav::{
    Algorithm, Filter, FlowField, Grid, Ground, Nav, NavMesh, NavParams, Obstacle, Plane, Scratch,
    Shape,
};
use og_core::glam::{Vec2, Vec3};
use og_ecs::{Entity, World};
use serde_json::{Value, json};

fn j3(v: Vec3) -> Value {
    json!({ "x": v.x, "y": v.y, "z": v.z })
}

/// What a navmesh edit rebuilt: its tiles, and the mesh's polygons after.
fn rebuild(tiles: Vec<usize>, m: &NavMesh) -> NavRebuild {
    NavRebuild {
        tiles: tiles.into_iter().map(|t| t as u32).collect(),
        polygons: m.poly_count() as u32,
    }
}

/// og-ai's nav shape for a NavShape.
fn shape(s: NavShape) -> Result<Shape, String> {
    Ok(match s.kind {
        NavShapeKind::Box => Shape::Box {
            min: s.min,
            max: s.max,
        },
        NavShapeKind::OrientedBox => Shape::Oriented {
            center: s.center,
            half: s.size * 0.5,
            yaw: s.yaw,
        },
        NavShapeKind::Cylinder => Shape::Cylinder {
            base: s.center,
            radius: s.radius.max(0.0),
            height: s.height.max(0.0),
        },
        NavShapeKind::Convex => {
            if s.points.len() < 3 {
                return Err(format!(
                    "a convex shape needs at least three points, got {}",
                    s.points.len()
                ));
            }
            Shape::Convex {
                points: s.points.iter().map(|p| Vec2::new(p.x, p.z)).collect(),
                bottom: s.min.y,
                top: s.max.y,
            }
        }
    })
}

/// A path filter from areaCosts, excluded and opensDoors (PathDesc, as og.NavFilter);
/// area ids past 63 exclude nothing.
fn filter(d: &PathDesc) -> Filter {
    let mut excluded = 0u64;
    for &a in d.excluded.iter().filter(|&&a| a < 64) {
        excluded |= 1 << a;
    }
    Filter {
        costs: d.area_costs.clone(),
        excluded,
        doors: d.opens_doors,
    }
}

/// Sibling loaded navmesh handles sharing the same cooked asset id (for dynamic edit fan-out).
fn sibling_handles_in(m: &crate::bind::agents::Modules, primary: u64) -> Vec<u64> {
    let Some(asset) = m.nav_handle_asset.get(&primary) else {
        return Vec::new();
    };
    m.nav_asset_siblings
        .get(asset)
        .map(|list| {
            list.iter()
                .copied()
                .filter(|&h| h != primary)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
}

fn sibling_handles(world: u32, primary: u64) -> Vec<u64> {
    crate::bind::agents::with(world, |m| sibling_handles_in(m, primary)).unwrap_or_default()
}

/// Whether `a` and `b` are one navmesh, for whichever bodies.
pub(crate) fn same_mesh(world: u32, a: u64, b: u64) -> bool {
    a == b || sibling_handles(world, a).contains(&b)
}

pub fn og_nav_same_mesh(world: u32, a: f64, b: f64) -> bool {
    same_mesh(world, handle(a), handle(b))
}

/// Records `h` as a loaded profile handle of cooked navmesh `asset_id` so dynamic
/// edits (`setObstacle`, `carve`, `setArea`, `setLink`, `setLinkOpen`) synchronize
/// automatically across sibling profiles; each of its doors is as it stands on
/// those loaded before it.
fn register_nav_handle_in(agents: &mut crate::bind::agents::Modules, asset_id: &str, h: u64) {
    if let Some(&before) = (agents.nav_asset_siblings.get(asset_id)).and_then(|all| all.first()) {
        let mut navs = lock(&agents.navs);
        let doors: Vec<(u32, bool)> = match navs.get(before) {
            Some(Nav::Mesh(m)) => (m.links())
                .filter(|(_, l)| l.kind == og_ai::nav::LinkKind::Door)
                .map(|(id, l)| (id, l.open))
                .collect(),
            _ => Vec::new(),
        };
        if let Some(Nav::Mesh(m)) = navs.get_mut(h) {
            for (id, open) in doors {
                m.set_link_open(id, open);
            }
        }
    }
    agents.nav_handle_asset.insert(h, asset_id.to_owned());
    let list = agents
        .nav_asset_siblings
        .entry(asset_id.to_owned())
        .or_default();
    if !list.contains(&h) {
        list.push(h);
    }
}

/// Frees nav handle `h`: its entry and, for a cooked navmesh, its owner
/// bundle, asset and edit siblings; its name stays.
pub(crate) fn forget_nav_in(agents: &mut crate::bind::agents::Modules, h: u64) {
    lock(&agents.navs).remove(h);
    agents.nav_bundles.remove(&h);
    if let Some(asset) = agents.nav_handle_asset.remove(&h)
        && let Some(sibs) = agents.nav_asset_siblings.get_mut(&asset)
    {
        sibs.retain(|&x| x != h);
        if sibs.is_empty() {
            agents.nav_asset_siblings.remove(&asset);
        }
    }
}

fn register_nav_handle(eng: &Engine, asset_id: &str, h: u64) {
    let mut agents = eng.modules.agents.borrow_mut();
    register_nav_handle_in(&mut agents, asset_id, h);
}

fn apply_edit_with_siblings(
    n: &mut og_ai::nav::Navs,
    primary: u64,
    siblings: &[u64],
    mut edit: impl FnMut(&mut NavMesh) -> Vec<usize>,
) -> Result<NavRebuild, String> {
    let out = match n.get_mut(primary) {
        Some(Nav::Mesh(m)) => {
            let tiles = edit(m);
            rebuild(tiles, m)
        }
        _ => {
            return Err(format!(
                "{primary} is not a navmesh (og.nav.load, og.nav.build)"
            ));
        }
    };
    for &sib in siblings {
        if let Some(Nav::Mesh(m)) = n.get_mut(sib) {
            let _ = edit(m);
        }
    }
    Ok(out)
}

/// A navmesh edit on mesh handle `mesh` (fanned out to any loaded sibling profiles
/// of the same cooked navmesh asset): returns what `mesh` itself rebuilt.
fn edit_mesh(
    world: u32,
    mesh: f64,
    edit: impl FnMut(&mut NavMesh) -> Vec<usize>,
) -> Result<NavRebuild, String> {
    let primary = handle(mesh);
    let siblings = sibling_handles(world, primary);
    let n = navs(world)?;
    let mut n = lock(&n);
    apply_edit_with_siblings(&mut n, primary, &siblings, edit)
}

pub fn og_nav_carve(
    world: u32,
    mesh: f64,
    id: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::NavRebuild, String> {
    (|| {
        let s = wire::decode::<Option<NavShape>>(desc, "shape")?
            .map(shape)
            .transpose()?;
        edit_mesh(world, mesh, |m| m.carve(id, s.clone()))
    })()
}

/// Grid footprint, including pieces just outside the grid whose agent-radius
/// expansion reaches it. Polygon bounds can shrink after an earlier carve.
fn footprint(origin: Vec3, width: u32, depth: u32, p: NavParams) -> (Vec3, Vec3) {
    let size = Vec3::new(width as f32, 0.0, depth as f32) * p.cell_size;
    let pad = Vec3::splat(p.agent_radius);
    (origin - pad, origin + size + pad)
}

fn collider_boxes(
    world: u32,
    ids: &[u64],
    (min, max): (Vec3, Vec3),
) -> Result<Vec<(Vec3, Vec3)>, String> {
    let mut boxes = Vec::new();
    if ids.is_empty() {
        return Ok(boxes);
    }
    let eng = engine(world)?;
    let physics = eng
        .state
        .borrow()
        .physics
        .clone()
        .ok_or("og.nav needs physics to sample colliders")?;
    let mut sample = |c: og_physics::Collider, mat: og_core::glam::Mat4| -> Result<(), String> {
        let (scale, quaternion, position) = mat.to_scale_rotation_translation();
        let frame = og_physics::Transform {
            position,
            quaternion,
            scale,
        };
        let pieces = physics
            .collider_bounds(&c, frame)
            .map_err(|e| e.to_string())?;
        boxes.extend(
            pieces
                .into_iter()
                .filter(|(lo, hi)| hi.x > min.x && lo.x < max.x && hi.z > min.z && lo.z < max.z),
        );
        Ok(())
    };
    if let Some(f) = crate::engine::running(world) {
        // SAFETY: the frame is published during this call, with no game callbacks.
        let ctx = unsafe { f.ctx() };
        // matrix_world itself doesn't check the system's Transform read grant.
        ctx.try_get::<og_physics::Transform>(Entity::from_bits(ids[0]))
            .map_err(|e| e.to_string())?;
        for &id in ids {
            let e = Entity::from_bits(id);
            sample(
                ctx.get(e).map_err(|e| e.to_string())?,
                ctx.matrix_world(e).map_err(|e| e.to_string())?,
            )?;
        }
    } else {
        let w = eng.world_ref()?;
        for &id in ids {
            let e = Entity::from_bits(id);
            sample(
                w.get(e).map_err(|e| e.to_string())?,
                w.matrix_world(e).map_err(|e| e.to_string())?,
            )?;
        }
    }
    Ok(boxes)
}

pub fn og_nav_carve_colliders(
    world: u32,
    mesh: f64,
    first_id: u32,
    capacity: u32,
    colliders: Option<&[u8]>,
) -> Result<NavRebuild, String> {
    let last = capacity
        .checked_sub(1)
        .and_then(|n| first_id.checked_add(n))
        .ok_or("the obstacle id range is empty or overflows u32")?;
    let ids: Vec<u64> = wire::decode(colliders, "colliders")?;
    let primary = handle(mesh);
    let siblings = sibling_handles(world, primary);
    let navs = navs(world)?;
    let bounds = {
        let n = lock(&navs);
        let extent = |h| match n.get(h) {
            Some(Nav::Mesh(m)) => Some(footprint(
                m.origin(),
                m.meta.width,
                m.meta.depth,
                m.params(),
            )),
            _ => None,
        };
        let base = extent(primary).ok_or("expected a navmesh")?;
        siblings
            .iter()
            .copied()
            .filter_map(extent)
            .fold(base, |(lo, hi), (a, b)| (lo.min(a), hi.max(b)))
    };
    let batch = collider_boxes(world, &ids, bounds)?;
    if batch.len() > capacity as usize {
        return Err(format!(
            "{} collider pieces exceed capacity {capacity}",
            batch.len()
        ));
    }
    apply_edit_with_siblings(&mut lock(&navs), primary, &siblings, |m| {
        let obstacles = m
            .obstacles()
            .filter(|(id, _)| !(first_id..=last).contains(id))
            .map(|(id, s)| (id, s.clone()))
            .chain(
                batch
                    .iter()
                    .enumerate()
                    .map(|(i, &(min, max))| (first_id + i as u32, Shape::Box { min, max })),
            )
            .collect();
        let areas = m.areas().map(|(id, a)| (id, a.clone())).collect();
        m.apply_edits(obstacles, areas)
    })
}

pub fn og_nav_set_area(
    world: u32,
    mesh: f64,
    id: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::NavRebuild, String> {
    (|| {
        let a = match wire::decode::<Option<NavAreaDesc>>(desc, "desc")? {
            Some(d) => {
                if d.area > 63 {
                    return Err(format!("an area id is 0 to 63, got {}", d.area));
                }
                Some((shape(d.shape)?, d.area as u8))
            }
            None => None,
        };
        edit_mesh(world, mesh, |m| m.set_area(id, a.clone()))
    })()
}

fn plane_of(engine: u32) -> Plane {
    crate::bind::agents::with(engine, |m| crate::bind::agents::plane_of(m.profile))
        .unwrap_or(Plane::Xz)
}

/// The engine's navigation, in line with the voxels it is over: what reads
/// or edits any of it goes through here.
pub(crate) fn navs(engine: u32) -> Result<og_ai::nav::SharedNavs, String> {
    let eng = crate::engine::engine(engine)?;
    let navs = eng.modules.agents.borrow().navs.clone();
    if let Some(physics) = &eng.state.borrow().physics {
        lock(&navs).settle(&crate::bind::agents::cells(physics));
    }
    Ok(navs)
}

/// What a u64 in field `field` of record `schema` of engine `engine`'s
/// world names: as a handle of the field's IDL column (`Geometry`,
/// `Navigation`), an asset the game made at run time by the call that
/// made it (`og.path.create #…`, [`crate::world::assets::Assets::made`]),
/// a nav entry or a behaviour by its registry's name. A field of no known
/// column reads every one. A restart check compares a handle by these,
/// so one made or loaded again or in another order reads the same. Empty
/// for a value none gave.
pub fn world_handle_names(engine: u32, schema: &str, field: &str, h: u64) -> Vec<String> {
    let Ok(eng) = crate::engine::engine(engine) else {
        return Vec::new();
    };
    let column = handle_column(&eng, schema, field);
    let of = |c: &str| column.is_empty() || column == c;
    let mut out: Vec<String> = eng
        .assets
        .borrow()
        .made
        .get(&h)
        .into_iter()
        .flatten()
        .filter(|(c, _)| of(c))
        .map(|(_, n)| n.clone())
        .collect();
    if of("Navigation")
        && let Ok(n) = navs(engine)
        && let Some(name) = lock(&n).name(h)
    {
        out.push(format!("nav {name}"));
    }
    if of("Behaviour")
        && let Some(ai) = crate::bind::agents::with(engine, |m| m.ai.clone()).flatten()
        && let Some(name) = ai
            .behaviours
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .name(h)
    {
        out.push(format!("behaviour {name}"));
    }
    out
}

/// The column field `field` of record `schema` was declared with (a
/// list's is its element's); empty when unknown.
fn handle_column(eng: &Engine, schema: &str, field: &str) -> String {
    let declared = og_api::host::RECORDS
        .iter()
        .find(|d| d.schema == schema)
        .and_then(|d| d.fields.iter().find(|f| f.name == field))
        .map(|f| f.column.to_owned());
    declared
        .or_else(|| {
            let st = eng.state.borrow();
            let f = st
                .layouts
                .get(schema)?
                .fields
                .iter()
                .find(|f| f.name == field)?;
            Some(f.column.clone())
        })
        .unwrap_or_default()
}

fn handle(h: f64) -> u64 {
    if h.is_finite() && h >= 0.0 {
        h as u64
    } else {
        0
    }
}

use og_core::lock;

pub fn og_nav_grid(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        engine(world)?;
        let d: NavGridDesc = crate::host::wire::decode(desc, "desc")?;
        let w = d.width.clamp(1, 4096);
        let h = d.height.clamp(1, 4096);
        let (cs, origin) = (d.cell_size, d.origin);
        let costs_opt: Option<Vec<u8>> = match d.costs {
            None => None,
            Some(wire::OneOf::A(bytes)) => {
                if bytes.is_empty() {
                    None
                } else {
                    if bytes.len() != (w * h) as usize {
                        return Err(format!(
                            "costs has {} values; a {w} × {h} grid needs {} (or none)",
                            bytes.len(),
                            w * h
                        ));
                    }
                    Some(bytes)
                }
            }
            Some(wire::OneOf::B(nums)) => {
                if nums.is_empty() {
                    None
                } else {
                    if nums.len() != (w * h) as usize {
                        return Err(format!(
                            "costs has {} values; a {w} × {h} grid needs {} (or none)",
                            nums.len(),
                            w * h
                        ));
                    }
                    Some(nums.into_iter().map(|x| x.min(255) as u8).collect())
                }
            }
        };
        let grid = match costs_opt {
            None => Grid::new(w, h, cs, origin),
            Some(costs) => {
                Grid::from_costs(w, h, cs, origin, costs).ok_or("the costs do not fit the grid")?
            }
        };
        let n = navs(world)?;
        let h = lock(&n).insert(Nav::Grid(grid));
        Ok(h)
    })()
}

pub fn og_nav_grid_from_tilemap(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    engine(world).and_then(|eng| grid_from_tilemap(&eng, world, desc))
}

fn grid_from_tilemap(eng: &Engine, world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    if crate::engine::running(world).is_some() {
        return Err("og.nav.gridFromTilemap reads the map's components: call it in GameDesc.start or a command, not inside a system".into());
    }
    let d: TilemapGridDesc = wire::decode(desc, "desc")?;
    let e = Entity::from_bits(d.entity);
    let (map, origin) = {
        let st = eng.state.borrow();
        let w = eng.world()?;
        let tm = st
            .layouts
            .get("og.Tilemap")
            .ok_or("this engine has no og.Tilemap")?;
        let tr = st.layouts.get("og.Transform").ok_or("no og.Transform")?;
        let tid = w
            .id_by_name("og.Tilemap")
            .map_err(|e| e.reason().to_string())?;
        let rid = w
            .id_by_name("og.Transform")
            .map_err(|e| e.reason().to_string())?;
        let t: wire::record::Tilemap = tm.read(
            &w.get_bytes(e, tid)
                .map_err(|_| "the entity has no og.Tilemap".to_string())?,
        )?;
        let p: wire::record::Transform = tr.read(
            &w.get_bytes(e, rid)
                .map_err(|_| "the entity has no og.Transform".to_string())?,
        )?;
        (t.map, p.position)
    };
    let mut grid = {
        let st = eng.state.borrow();
        let feel = st.feel.as_ref().ok_or("this engine has no tilemaps")?;
        let tiles = feel.tiles.lock().unwrap_or_else(|e| e.into_inner());
        let fallback;
        let state: &og_tilemap::MapState =
            match tiles.live.get(&e.to_bits()).filter(|l| l.map == map) {
                Some(live) => &live.state,
                None => {
                    let asset = tiles.maps.get(&map).ok_or(
                        "the og.Tilemap's map is not loaded: load it with og.load.tilemap",
                    )?;
                    fallback = og_tilemap::MapState::new(&asset.asset, &asset.tilesets)
                        .map_err(|e| e.reason().to_string())?;
                    &fallback
                }
            };
        let asset = state.asset();
        let names = &d.layers;
        let layers: Vec<usize> = (0..asset.layers.len())
            .filter(|&l| {
                if names.is_empty() {
                    asset.layers[l].collision
                } else {
                    names.contains(&asset.layers[l].name)
                }
            })
            .collect();
        let size = asset.tile_size();
        let (w, h) = (asset.width, asset.height);
        // Cell (0, 0) is the map's bottom-left cell; its lower corner is the map's top-left minus its height.
        let gorigin = Vec2::new(origin.x, origin.y - h as f32 * size.y);
        let mut grid = Grid::new(w, h, size.x, gorigin);
        // Game code names its cells as the map's: row 0 at the top
        // (og.nav.setCost and og.nav.cellAt convert; the storage runs up).
        grid.rows_down = true;
        for l in layers {
            for ty in 0..h {
                for x in 0..w {
                    if og_tilemap::cell_blocked(state, l, x, ty) {
                        grid.set(x, grid.game_row(ty), og_ai::nav::BLOCKED);
                    }
                }
            }
        }
        grid
    };
    let (w, h) = (grid.width, grid.height);
    let inflate = d.inflate.min(8) as i32;
    if inflate > 0 {
        let base = grid.clone();
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if base.walkable(x, y) {
                    continue;
                }
                for dy in -inflate..=inflate {
                    for dx in -inflate..=inflate {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32 {
                            grid.set(nx as u32, ny as u32, og_ai::nav::BLOCKED);
                        }
                    }
                }
            }
        }
    }
    let n = navs(world)?;
    let h = lock(&n).insert(Nav::Grid(grid));
    Ok(h)
}

/// `og.nav.fromVoxels`.
pub fn og_nav_from_voxels(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    if crate::engine::running(world).is_some() {
        return Err("og.nav.fromVoxels reads the ground's components: call it in GameDesc.start or a command, not inside a system".into());
    }
    let d: NavVoxelsDesc = wire::decode(desc, "desc")?;
    for (name, x) in [
        ("cellSize", d.cell_size),
        ("cellHeight", d.cell_height),
        ("agentRadius", d.agent_radius),
        ("agentHeight", d.agent_height),
        ("agentClimb", d.agent_climb),
    ] {
        finite(name, x)?;
    }
    let eng = engine(world)?;
    let physics = eng.state.borrow().physics.clone();
    let physics = physics.ok_or("this engine has no physics")?;
    let said = |e: og_core::Error| e.reason().to_string();
    let e = Entity::from_bits(d.entity);
    let (collider, placed) = {
        let w = eng.world_ref()?;
        let collider = w.get::<og_physics::Collider>(e).map_err(said)?;
        (collider, w.matrix_world(e).map_err(said)?)
    };
    if collider.shape != og_physics::SHAPE_VOXELS {
        return Err("its og.Collider has another shape than voxels".into());
    }
    let (size, edge) = physics.voxels_size(collider.mesh).map_err(said)?;
    let (scale, turn, at) = placed.to_scale_rotation_translation();
    if (turn * collider.quaternion)
        .dot(og_core::glam::Quat::IDENTITY)
        .abs()
        < 1.0 - 1e-6
    {
        return Err("the ground is turned: og.nav.fromVoxels takes voxels that stand upright and face along x and z".into());
    }
    if (scale - Vec3::splat(scale.x)).abs().max_element() > 1e-4 * scale.x.abs() {
        return Err("the ground is scaled by another amount on one axis than on the next".into());
    }
    let mut ground = Ground::new(
        collider.mesh,
        size,
        at + turn * (collider.offset * scale),
        edge * scale.x.abs(),
    );
    let read = crate::bind::agents::cells(&physics);
    let nav = match plane_of(world) {
        Plane::Xz => Nav::Mesh(Box::new(ground.mesh(
            NavParams {
                cell_size: d.cell_size.clamp(0.02, 4.0),
                cell_height: d.cell_height.clamp(0.02, 4.0),
                agent_radius: d.agent_radius.max(0.0),
                agent_height: d.agent_height.max(0.1),
                agent_climb: d.agent_climb.max(0.0),
                tile_size: d.tile_size.clamp(8, 256),
                ..NavParams::default()
            },
            &read,
        )?)),
        Plane::Xy => {
            let [w, h, _] = size;
            let filled = read(ground.cells, [0; 3], [w as i32, h as i32, 1]);
            let costs = filled
                .iter()
                .map(|&f| if f { og_ai::nav::BLOCKED } else { 1 });
            let grid =
                Grid::from_costs(w, h, ground.cell, ground.corner.truncate(), costs.collect());
            Nav::Grid(grid.ok_or("the voxels do not fit a grid")?)
        }
    };
    let origin = crate::bind::agents::with(world, |m| m.nav.as_ref().map(|n| n.origin()));
    let n = navs(world)?;
    let h = lock(&n).insert_on(nav, ground, origin.flatten().unwrap_or(Vec3::ZERO));
    Ok(h)
}

pub fn og_nav_set_cost(world: u32, grid: f64, x: u32, y: u32, cost: u32) -> Result<(), String> {
    match (|| -> Result<(), String> {
        let n = navs(world)?;
        let mut n = lock(&n);
        match n.get_mut(handle(grid)) {
            Some(Nav::Grid(g)) => {
                if g.set(x, g.game_row(y), cost.min(255) as u8) {
                    Ok(())
                } else {
                    Err(format!(
                        "cell {x}, {y} is outside the {} × {} grid",
                        g.width, g.height
                    ))
                }
            }
            _ => Err(format!(
                "{grid} is not a grid (og.nav.grid, og.nav.gridFromTilemap)"
            )),
        }
    })() {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn og_nav_cell_at(world: u32, grid: f64, point: &[u8]) -> crate::host::wire::NavCell {
    let p: Vec3 = wire::decode(Some(point), "point").unwrap_or_default();
    let plane = plane_of(world);
    let cell = navs(world)
        .ok()
        .and_then(|n| match lock(&n).get(handle(grid)) {
            Some(Nav::Grid(g)) => g
                .cell_at(plane.to_plane(p))
                .map(|(x, y)| (x, g.game_row(y))),
            _ => None,
        });
    match cell {
        Some((x, y)) => NavCell { x, y, inside: true },
        None => NavCell {
            x: 0,
            y: 0,
            inside: false,
        },
    }
}

fn path_value(
    points: &[Vec3],
    complete: bool,
    expanded: u32,
    algorithm: &str,
    links: &[og_ai::nav::PathLink],
) -> NavPath {
    NavPath {
        points: points.to_vec(),
        length: points.windows(2).map(|w| w[0].distance(w[1])).sum(),
        complete,
        expanded,
        algorithm: algorithm.into(),
        links: links.iter().map(|l| l.corner).collect(),
    }
}

/// og-ai's off-mesh link for a NavLinkDesc.
fn link_desc(d: NavLinkDesc) -> og_ai::nav::Link {
    og_ai::nav::Link {
        start: d.start,
        end: d.end,
        kind: match d.kind {
            NavLinkKind::Jump => og_ai::nav::LinkKind::Jump,
            NavLinkKind::Ladder => og_ai::nav::LinkKind::Ladder,
            NavLinkKind::Door => og_ai::nav::LinkKind::Door,
            NavLinkKind::Teleport => og_ai::nav::LinkKind::Teleport,
        },
        bidirectional: d.bidirectional,
        cost: d.cost.max(0.0),
        open: d.open,
        duration: d.duration.max(0.0),
        game: d.game,
        area: d.area.min(63) as u8,
    }
}

/// og.NavLinkReached / Completed / Aborted join the world (lazy records) once a mesh has a link.
fn links_used(world: u32) -> Result<(), String> {
    let eng = engine(world)?;
    crate::engine::lazy::ensure(
        &eng,
        &mut *eng.world()?,
        <og_ai::nav::NavLinkReached as og_core::Reflect>::NAME,
    )
}

pub fn og_nav_set_link(
    world: u32,
    mesh: f64,
    id: u32,
    desc: Option<&[u8]>,
) -> Result<bool, String> {
    (|| {
        let l = wire::decode::<Option<NavLinkDesc>>(desc, "desc")?.map(link_desc);
        if l.is_some() {
            links_used(world)?;
        }
        let primary = handle(mesh);
        let siblings = sibling_handles(world, primary);
        let n = navs(world)?;
        let mut n = lock(&n);
        let res = match n.get_mut(primary) {
            Some(Nav::Mesh(m)) => m.set_link(id, l.clone()),
            _ => {
                return Err(format!(
                    "{mesh} is not a navmesh (og.nav.load, og.nav.build)"
                ));
            }
        };
        for sib in siblings {
            if let Some(Nav::Mesh(m)) = n.get_mut(sib) {
                let _ = m.set_link(id, l.clone());
            }
        }
        Ok(res)
    })()
}

pub fn og_nav_set_link_open(world: u32, mesh: f64, id: u32, open: bool) -> Result<(), String> {
    (|| {
        let primary = handle(mesh);
        let siblings = sibling_handles(world, primary);
        let n = navs(world)?;
        let mut n = lock(&n);
        match n.get_mut(primary) {
            Some(Nav::Mesh(m)) => {
                if !m.set_link_open(id, open) {
                    return Err(format!("navmesh {mesh} has no link {id}"));
                }
            }
            _ => {
                return Err(format!(
                    "{mesh} is not a navmesh (og.nav.load, og.nav.build)"
                ));
            }
        }
        for sib in siblings {
            if let Some(Nav::Mesh(m)) = n.get_mut(sib) {
                let _ = m.set_link_open(id, open);
            }
        }
        Ok(())
    })()
}

pub fn og_nav_finish_link(world: u32, entity: f64) -> bool {
    crate::bind::agents::with(world, |m| {
        m.nav
            .as_ref()
            .is_some_and(|n| n.finish_link(Entity::from_bits(handle(entity))))
    })
    .unwrap_or(false)
}

pub fn og_nav_cancel_link(world: u32, entity: f64) -> bool {
    crate::bind::agents::with(world, |m| {
        m.nav
            .as_ref()
            .is_some_and(|n| n.cancel_link(Entity::from_bits(handle(entity))))
    })
    .unwrap_or(false)
}

pub fn og_nav_find_path(world: u32, desc: Option<&[u8]>) -> Result<NavPath, String> {
    (|| {
        let d: PathDesc = wire::decode(desc, "desc")?;
        let plane = plane_of(world);
        let (from, to) = (d.from, d.to);
        let n = navs(world)?;
        let n = lock(&n);
        match n.get(d.nav) {
            Some(Nav::Grid(g)) => {
                let algorithm = match d.algorithm {
                    NavAlgorithm::Astar => Algorithm::AStar,
                    NavAlgorithm::Jps => Algorithm::Jps,
                };
                let (a, b) = (plane.to_plane(from), plane.to_plane(to));
                let sc = g
                    .nearest_walkable(a, 4)
                    .ok_or("the start is off the grid or walled in")?;
                let gc = g
                    .nearest_walkable(b, 4)
                    .ok_or("the end is off the grid or walled in")?;
                let mut scratch = Scratch::default();
                let p = match g.find_path(sc, gc, algorithm, &mut scratch) {
                    Some(p) => p,
                    None => {
                        return Ok(path_value(
                            &[from],
                            false,
                            0,
                            if algorithm == Algorithm::Jps {
                                "jps"
                            } else {
                                "astar"
                            },
                            &[],
                        ));
                    }
                };
                let smooth = d.smooth;
                let clearance = (d.radius / g.cell_size).min(0.45);
                let end = if g.cell_at(b) == Some(gc) {
                    b
                } else {
                    g.center(gc.0, gc.1)
                };
                let pts: Vec<Vec3> = g
                    .waypoints(&p, a, end, smooth, clearance)
                    .into_iter()
                    .map(|q| plane.to_world(q, plane.height(from)))
                    .collect();
                Ok(path_value(
                    &pts,
                    g.cell_at(b) == Some(gc),
                    p.expanded,
                    if p.algorithm == Algorithm::Jps {
                        "jps"
                    } else {
                        "astar"
                    },
                    &[],
                ))
            }
            Some(Nav::Mesh(m)) => {
                let extent = Vec3::new(2.0, m.meta.params.agent_height.max(2.0), 2.0);
                let p = m
                    .find_path_filtered(from, to, extent, &filter(&d))
                    .ok_or("the start is not on the navmesh (within 2 m)")?;
                Ok(path_value(
                    &p.points, p.complete, p.expanded, "navmesh", &p.links,
                ))
            }
            Some(Nav::Flow { .. }) => {
                Err("a flow field answers directions, not paths: use og.nav.flowAt".into())
            }
            None => Err("desc.nav is not a grid or navmesh of this world".into()),
        }
    })()
}

fn cells_of(g: &Grid, plane: Plane, targets: &[Vec3]) -> Vec<(u32, u32)> {
    targets
        .iter()
        .filter_map(|&t| g.cell_at(plane.to_plane(t)))
        .collect()
}

pub fn og_nav_flow_field(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    (|| {
        let d: FlowDesc = wire::decode(desc, "desc")?;
        let plane = plane_of(world);
        let n = navs(world)?;
        let mut n = lock(&n);
        let gh = d.grid;
        let Some(Nav::Grid(g)) = n.get(gh) else {
            return Err("desc.grid is not a grid of this world".into());
        };
        let targets = cells_of(g, plane, &d.targets);
        let field = FlowField::build(g, &targets);
        Ok(n.insert(Nav::Flow {
            grid: gh,
            targets,
            field,
        }))
    })()
}

/// `og.nav.destroy`: frees a grid, navmesh or flow field made at run time.
pub fn og_nav_destroy(world: u32, nav: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let h = handle(nav);
    let n = navs(world)?;
    let Some(kind) = lock(&n).get(h).map(Nav::kind) else {
        return Err(format!(
            "{nav} is not a grid, navmesh or flow field of this world (or it was destroyed or its bundle released)"
        ));
    };
    if eng
        .modules
        .agents
        .borrow()
        .nav_assets
        .values()
        .any(|&x| x == h)
    {
        return Err(
            "og.nav.destroy frees what og.nav made at run time; a navmesh a scene bound goes with its bundle (og.load.release)"
                .into(),
        );
    }
    let over = lock(&n)
        .entries
        .iter()
        .find(|(_, e)| matches!(e, Nav::Flow { grid, .. } if *grid == h))
        .map(|(f, _)| *f);
    if let Some(f) = over {
        return Err(format!(
            "og.nav.destroy: flow field {f} is over the grid; destroy it first"
        ));
    }
    let what = if kind == "flow" { "flow field" } else { kind };
    crate::world::assets::refuse_named(&eng, "og.nav.destroy", what, &["Navigation"], &[h])?;
    forget_nav_in(&mut eng.modules.agents.borrow_mut(), h);
    Ok(())
}

pub fn og_nav_set_flow_targets(world: u32, field: f64, targets: &[u8]) -> Result<(), String> {
    match (|| -> Result<(), String> {
        let plane = plane_of(world);
        let t: Vec<Vec3> = wire::decode(Some(targets), "targets")?;
        let n = navs(world)?;
        let mut n = lock(&n);
        let gh = match n.get(handle(field)) {
            Some(Nav::Flow { grid, .. }) => *grid,
            _ => return Err(format!("{field} is not a flow field (og.nav.flowField)")),
        };
        let Some(Nav::Grid(g)) = n.get(gh).cloned() else {
            return Err("the flow field's grid is gone".into());
        };
        let cells = cells_of(&g, plane, &t);
        if let Some(Nav::Flow { targets, field, .. }) = n.get_mut(handle(field)) {
            *field = FlowField::build(&g, &cells);
            *targets = cells;
        }
        Ok(())
    })() {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

pub fn og_nav_flow_cost_at(world: u32, field: f64, point: &[u8]) -> Result<f64, String> {
    let p = plane_of(world).to_plane(wire::decode(Some(point), "point")?);
    let nav = navs(world)?;
    let n = lock(&nav);
    let Some(Nav::Flow { field, .. }) = n.get(handle(field)) else {
        return Err(format!("{field} is not a flow field (og.nav.flowField)"));
    };
    let cell = (p - field.origin) / field.cell_size;
    if !(0.0..field.width as f32).contains(&cell.x) || !(0.0..field.height as f32).contains(&cell.y)
    {
        return Err("point outside the flow field".into());
    }
    Ok(field.cost_at(p).map_or(-1., |cost| cost as f64))
}

pub fn og_nav_flow_at(world: u32, field: f64, point: &[u8]) -> glam::Vec3 {
    let p: Vec3 = wire::decode(Some(point), "point").unwrap_or_default();
    let plane = plane_of(world);
    let d = navs(world)
        .ok()
        .and_then(|n| match lock(&n).get(handle(field)) {
            Some(Nav::Flow { field, .. }) => Some(field.sample(plane.to_plane(p))),
            _ => None,
        });
    d.map_or(Vec3::ZERO, |d| plane.to_world(d, 0.0))
}

/// `NavMeshInfo`: the bounds are its polygons' (FINDINGS #9 of
/// kestrel-stair: the floor's origin plus the agent's height was
/// not where a baked level's terraces are).
fn mesh_info(h: u64, m: &NavMesh) -> NavMeshInfo {
    let (min, max) = m.bounds();
    NavMeshInfo {
        mesh: h,
        polygons: m.poly_count() as u32,
        tiles: m.tiles.len() as u32,
        min,
        max,
        cell_size: m.meta.params.cell_size,
        profile: String::new(),
        agent_radius: m.meta.params.agent_radius,
        agent_height: m.meta.params.agent_height,
        agent_climb: m.meta.params.agent_climb,
        max_slope: m.meta.params.max_slope,
        profiles: Vec::new(),
        origin: m.meta.origin,
        tile_size: m.meta.params.tile_size.max(4),
        tiles_x: m.tiles_x,
        tiles_z: m.tiles_z,
    }
}

/// The triangles `positions` (x, y, z each) and `indices` (three a
/// triangle; none: every three vertices) name.
fn triangles(positions: &[f32], indices: &[u32]) -> Result<Vec<[Vec3; 3]>, String> {
    let (vertices, rest) = positions.as_chunks::<3>();
    if !rest.is_empty() {
        return Err(format!(
            "positions has {} numbers: a vertex is three (x, y, z)",
            positions.len()
        ));
    }
    if positions.iter().any(|p| !p.is_finite()) {
        return Err("positions holds something that is not a finite number".into());
    }
    let vertex = |i: u32| {
        vertices
            .get(i as usize)
            .map(|v| Vec3::from_array(*v))
            .ok_or_else(|| {
                format!(
                    "indices names vertex {i}: positions holds {}",
                    vertices.len()
                )
            })
    };
    let count = if indices.is_empty() {
        vertices.len()
    } else {
        indices.len()
    };
    if !count.is_multiple_of(3) {
        return Err(format!(
            "{count} {} are not whole triangles: a triangle is three",
            if indices.is_empty() {
                "vertices"
            } else {
                "indices"
            }
        ));
    }
    (0..count as u32 / 3)
        .map(|t| {
            let corner = |k: u32| match indices.get((t * 3 + k) as usize) {
                Some(&i) => vertex(i),
                None => vertex(t * 3 + k),
            };
            Ok([corner(0)?, corner(1)?, corner(2)?])
        })
        .collect()
}

/// A bake's number, refused when it is not one: a NaN passes every clamp
/// and an infinity every `max`.
fn finite(name: &str, x: f32) -> Result<f32, String> {
    if x.is_finite() {
        Ok(x)
    } else {
        Err(format!("desc.{name} is {x}: it must be a finite number"))
    }
}

/// `og.nav.bakeTriangles`.
pub fn og_nav_bake_triangles(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::NavMeshInfo, String> {
    engine(world)?;
    let d: NavBakeDesc = wire::decode(desc, "desc")?;
    for (name, x) in [
        ("cellSize", d.cell_size),
        ("cellHeight", d.cell_height),
        ("agentRadius", d.agent_radius),
        ("agentHeight", d.agent_height),
        ("agentClimb", d.agent_climb),
        ("maxSlope", d.max_slope),
    ] {
        finite(name, x)?;
    }
    let params = NavParams {
        cell_size: d.cell_size.clamp(0.02, 4.0),
        cell_height: d.cell_height.clamp(0.02, 4.0),
        agent_radius: d.agent_radius.max(0.0),
        agent_height: d.agent_height.max(0.1),
        agent_climb: d.agent_climb.max(0.0),
        max_slope: d.max_slope.clamp(0.0, 90.0),
        tile_size: d.tile_size.clamp(8, 256),
        ..NavParams::default()
    };
    let level = triangles(&d.positions, &d.indices)?;
    let mesh = NavMesh::build(og_ai::nav::bake::bake(&level, &params, None)?);
    let n = navs(world)?;
    let mut n = lock(&n);
    let mut info = mesh_info(0, &mesh);
    info.mesh = n.insert(Nav::Mesh(Box::new(mesh)));
    Ok(info)
}

/// `og.nav.rebuildTile`.
pub fn og_nav_rebuild_tile(
    world: u32,
    mesh: f64,
    tx: u32,
    tz: u32,
    positions: &[u8],
    indices: &[u8],
) -> Result<crate::host::wire::NavRebuild, String> {
    let positions: Vec<f32> = wire::decode(Some(positions), "positions")?;
    let indices: Vec<u32> = wire::decode(Some(indices), "indices")?;
    let level = triangles(&positions, &indices)?;
    // Each profile of a cooked navmesh bakes the tile for its own agent.
    let mut refused = None;
    let rebuilt = edit_mesh(world, mesh, |m| {
        match og_ai::nav::bake::bake_single_tile(&level, &m.meta, tx, tz) {
            Ok(layer) => m.replace_tile(tx, tz, layer).into_iter().collect(),
            Err(e) => {
                refused.get_or_insert(e);
                Vec::new()
            }
        }
    })?;
    match refused {
        Some(e) => Err(e),
        None => Ok(rebuilt),
    }
}

pub fn og_nav_profiles(world: u32, path: String) -> Result<Vec<String>, String> {
    engine(world).and_then(|eng| {
        let id = og_bundle::runtime::asset_id(&path).to_string();
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        bundle
            .navmesh_profiles(&id, bytes.bytes())
            .map_err(|e| e.to_string())
    })
}

/// Selects the smallest navmesh profile whose `agent_radius >= radius`,
/// falling back to the largest profile when `radius` exceeds every profile.
/// Returns `None` for an empty profile list or when the chosen profile is unnamed (`""`).
fn select_profile_for_radius(profiles: &[(f32, String)], radius: f32) -> Option<String> {
    let mut best_fit: Option<(f32, &str)> = None;
    let mut largest: Option<(f32, &str)> = None;
    for (r, name) in profiles {
        if *r >= radius && best_fit.is_none_or(|(br, _)| *r < br) {
            best_fit = Some((*r, name.as_str()));
        }
        if largest.is_none_or(|(lr, _)| *r > lr) {
            largest = Some((*r, name.as_str()));
        }
    }
    best_fit
        .or(largest)
        .map(|(_, n)| n.to_owned())
        .filter(|n| !n.is_empty())
}

pub fn og_nav_load_for_radius(
    world: u32,
    path: String,
    radius: f32,
) -> Result<crate::host::wire::NavMeshInfo, String> {
    let chosen = engine(world).and_then(|eng| {
        let id = og_bundle::runtime::asset_id(&path).to_string();
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        let names = bundle
            .navmesh_profiles(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        if names.is_empty() {
            return Ok(None);
        }
        let mut profiles = Vec::with_capacity(names.len());
        for name in &names {
            let Some(pbytes) = bundle
                .navmesh_profile(&id, bytes.bytes(), name)
                .map_err(|e| e.to_string())?
            else {
                continue;
            };
            let (field, _) = bundle.navmesh(&id, pbytes).map_err(|e| e.to_string())?;
            profiles.push((field.params.agent_radius, name.clone()));
        }
        Ok(select_profile_for_radius(&profiles, radius))
    })?;
    og_nav_load(world, path, chosen)
}

pub fn og_nav_load(
    world: u32,
    path: String,
    profile: Option<String>,
) -> Result<crate::host::wire::NavMeshInfo, String> {
    engine(world).and_then(|eng| {
        let id = og_bundle::runtime::asset_id(&path).to_string();
        let want = profile.unwrap_or_default();
        let (field, tiles, areas, links, profile, all_profiles, owner) = {
            let assets = eng.assets.borrow();
            let owner = assets.source(&id, None).ok();
            let (bytes, bundle) = assets.blob(&id)?;
            let names = bundle
                .navmesh_profiles(&id, bytes.bytes())
                .map_err(|e| e.to_string())?;
            let bytes = bundle
                .navmesh_profile(&id, bytes.bytes(), &want)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| {
                    if names.is_empty() {
                        format!("{id} has one unnamed agent, no profile '{want}': omit the profile")
                    } else {
                        format!(
                            "{id} has no agent profile '{want}': {}",
                            names
                                .iter()
                                .map(|n| if n.is_empty() { "(unnamed)" } else { n })
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    }
                })?;
            let (field, tiles) = bundle.navmesh(&id, bytes).map_err(|e| e.to_string())?;
            let areas = bundle
                .navmesh_areas(&id, bytes)
                .map_err(|e| e.to_string())?;
            let links = bundle
                .navmesh_links(&id, bytes)
                .map_err(|e| e.to_string())?;
            let profile = if want.is_empty() {
                names.first().cloned().unwrap_or_default()
            } else {
                want
            };
            (field, tiles, areas, links, profile, names, owner)
        };
        let mesh = NavMesh::from_tiles_with_areas(field, tiles, areas)
            .ok_or_else(|| {
                format!("{id}: the navmesh's tiles do not fit its heightfield; cook it again")
            })?
            .with_links(links.clone());
        if !links.is_empty() {
            crate::engine::lazy::ensure(
                &eng,
                &mut *eng.world()?,
                <og_ai::nav::NavLinkReached as og_core::Reflect>::NAME,
            )?;
        }
        let n = navs(world)?;
        let mut n = lock(&n);
        let mut info = mesh_info(0, &mesh);
        info.mesh = n.insert(Nav::Mesh(Box::new(mesh)));
        info.profile = profile;
        info.profiles = all_profiles;
        drop(n);
        register_nav_handle(&eng, &id, info.mesh);
        if let Some(b) = owner {
            eng.modules
                .agents
                .borrow_mut()
                .nav_bundles
                .insert(info.mesh, b);
        }
        Ok(info)
    })
}

/// Loads a cooked navmesh profile (`asset` or `asset#profile`) once per
/// `(asset_id, profile)` key for scene and prefab `Navigation` column bindings,
/// sharing the handle across agents. An asset's own id may hold a `#`
/// (`town#nav`, a place's).
pub(crate) fn bind_navmesh(eng: &Engine, world: &mut World, path: &str) -> Result<u64, String> {
    let whole = og_bundle::runtime::asset_id(path);
    let (raw_path, want_profile) = match path.rsplit_once('#') {
        Some(split) if eng.assets.borrow().source(whole, None).is_err() => split,
        _ => (path, ""),
    };
    let id = og_bundle::runtime::asset_id(raw_path).to_string();
    let cache_key = format!("{id}#{want_profile}");
    {
        let agents = eng.modules.agents.borrow();
        if let Some(&h) = agents.nav_assets.get(&cache_key)
            && lock(&agents.navs).get(h).is_some()
        {
            return Ok(h);
        }
    }
    let (field, tiles, areas, links, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let bytes = bundle
            .navmesh_profile(&id, bytes.bytes(), want_profile)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| {
                if want_profile.is_empty() {
                    format!("{id} has no default navmesh profile")
                } else {
                    format!("{id} has no navmesh profile '{want_profile}'")
                }
            })?;
        let (field, tiles) = bundle.navmesh(&id, bytes).map_err(|e| e.to_string())?;
        let areas = bundle
            .navmesh_areas(&id, bytes)
            .map_err(|e| e.to_string())?;
        let links = bundle
            .navmesh_links(&id, bytes)
            .map_err(|e| e.to_string())?;
        (field, tiles, areas, links, owner)
    };
    let mesh = NavMesh::from_tiles_with_areas(field, tiles, areas)
        .ok_or_else(|| {
            format!("{id}: the navmesh's tiles do not fit its heightfield; cook it again")
        })?
        .with_links(links.clone());
    if !links.is_empty() {
        crate::engine::lazy::ensure(
            eng,
            world,
            <og_ai::nav::NavLinkReached as og_core::Reflect>::NAME,
        )?;
    }
    let h = {
        let mut agents = eng.modules.agents.borrow_mut();
        let h = lock(&agents.navs).insert(Nav::Mesh(Box::new(mesh)));
        agents.nav_assets.insert(cache_key, h);
        if let Some(b) = owner {
            agents.nav_bundles.insert(h, b);
        }
        h
    };
    register_nav_handle(eng, &id, h);
    Ok(h)
}

pub fn og_nav_build(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::NavMeshInfo, String> {
    (|| {
        engine(world)?;
        let d: NavMeshDesc = wire::decode(desc, "desc")?;
        let (min, max) = (d.min, d.max);
        if max.x <= min.x || max.z <= min.z {
            return Err("the floor is empty: max must be beyond min on x and z".into());
        }
        for (name, x) in [
            ("cellSize", d.cell_size),
            ("agentRadius", d.agent_radius),
            ("agentHeight", d.agent_height),
        ] {
            finite(name, x)?;
        }
        let params = NavParams {
            cell_size: d.cell_size.clamp(0.02, 4.0),
            agent_radius: d.agent_radius.max(0.0),
            agent_height: d.agent_height.max(0.1),
            tile_size: d.tile_size.clamp(8, 256),
            ..NavParams::default()
        };
        let cs = params.cell_size;
        let width = ((max.x - min.x) / cs).floor().max(1.0) as u32;
        let depth = ((max.z - min.z) / cs).floor().max(1.0) as u32;
        if (width as u64) * (depth as u64) > 16_000_000 {
            return Err(format!(
                "the floor is {width} × {depth} cells: raise cellSize"
            ));
        }
        let origin = Vec3::new(min.x, min.y, min.z);
        let r = params.agent_radius;
        let mut boxes: Vec<(Vec3, Vec3)> = d.blocked.iter().map(|b| (b.min, b.max)).collect();
        let pieces = collider_boxes(world, &d.colliders, footprint(origin, width, depth, params))?;
        boxes.extend(
            pieces
                .into_iter()
                .filter(|(lo, hi)| lo.y < min.y + params.agent_height && hi.y > min.y),
        );
        let rc = params.radius_cells();
        let mesh = NavMesh::build_flat(params, origin, width, depth, |x, z| {
            // The floor's edge and every box, grown by the agent radius.
            if x < rc || z < rc || x + rc >= width || z + rc >= depth {
                return true;
            }
            let c = Vec3::new(
                origin.x + (x as f32 + 0.5) * cs,
                0.0,
                origin.z + (z as f32 + 0.5) * cs,
            );
            boxes.iter().any(|(lo, hi)| {
                c.x > lo.x - r && c.x < hi.x + r && c.z > lo.z - r && c.z < hi.z + r && hi.y > min.y
            })
        });
        let n = navs(world)?;
        let mut n = lock(&n);
        let mut info = mesh_info(0, &mesh);
        info.mesh = n.insert(Nav::Mesh(Box::new(mesh)));
        Ok(info)
    })()
}

pub fn og_nav_set_obstacle(
    world: u32,
    mesh: f64,
    id: u32,
    obstacle: Option<&[u8]>,
) -> Result<crate::host::wire::NavRebuild, String> {
    (|| {
        let o = wire::decode::<Option<NavBox>>(obstacle, "obstacle")?.map(|b| Obstacle {
            min: b.min,
            max: b.max,
        });
        edit_mesh(world, mesh, |m| m.set_obstacle(id, o))
    })()
}

pub fn og_nav_nearest(
    world: u32,
    mesh: f64,
    point: &[u8],
    extent: Option<&[u8]>,
) -> Option<glam::Vec3> {
    let p: Vec3 = wire::decode(Some(point), "point").unwrap_or_default();
    let e = wire::decode::<Vec3>(extent, "extent")
        .ok()
        .filter(|e| *e != Vec3::ZERO)
        .unwrap_or(Vec3::splat(2.0));

    navs(world)
        .ok()
        .and_then(|n| match lock(&n).get(handle(mesh)) {
            Some(Nav::Mesh(m)) => m.nearest(p, e).map(|r| r.1),
            _ => None,
        })
}

fn path_of(engine: u32, e: Entity) -> Option<og_ai::nav::system::PathState> {
    crate::bind::agents::with(engine, |m| m.nav.as_ref().and_then(|n| n.path_of(e))).flatten()
}

pub fn og_nav_raycast(
    world: u32,
    mesh: f64,
    from: &[u8],
    to: &[u8],
) -> Option<crate::host::wire::NavRayHit> {
    let from: Vec3 = wire::decode(Some(from), "from").ok()?;
    let to: Vec3 = wire::decode(Some(to), "to").ok()?;
    let n = navs(world).ok()?;
    let n = lock(&n);
    let Nav::Mesh(m) = n.get(handle(mesh))? else {
        return None;
    };
    let h = m.raycast(from, to, &og_ai::nav::Filter::default())?;
    Some(crate::host::wire::NavRayHit {
        t: h.t,
        position: h.position,
        normal: h.normal,
        hit_wall: h.hit_wall,
    })
}

pub fn og_nav_random_point(world: u32, mesh: f64, seed: u32) -> Option<Vec3> {
    let n = navs(world).ok()?;
    let n = lock(&n);
    let Nav::Mesh(m) = n.get(handle(mesh))? else {
        return None;
    };
    let mut state = (seed as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    m.random_point(&mut state, &og_ai::nav::Filter::default())
}

pub fn og_nav_remove_tile(world: u32, mesh: f64, tx: u32, tz: u32) -> Result<bool, String> {
    let n = navs(world)?;
    let mut n = lock(&n);
    let Some(Nav::Mesh(m)) = n.get_mut(handle(mesh)) else {
        return Err("unknown navmesh handle".into());
    };
    Ok(m.remove_tile(tx, tz).is_some())
}

pub fn og_nav_path_of(world: u32, entity: f64) -> Option<NavPath> {
    let p = path_of(world, Entity::from_bits(handle(entity)))?;
    (!p.corners.is_empty()).then(|| {
        path_value(
            &p.corners,
            p.status != og_ai::nav::STATUS_PARTIAL,
            0,
            "agent",
            &p.links,
        )
    })
}

/// `dump_nav`'s JSON: the agent's path, the corner it heads for and its status.
pub(crate) fn path_json(engine: u32, world: &World, e: Entity) -> Option<Value> {
    let p = path_of(engine, e)?;
    let status = [
        "idle",
        "moving",
        "arrived",
        "unreachable",
        "partial",
        "onLink",
        "atDoor",
    ]
    .get(p.status as usize)
    .copied()
    .unwrap_or("idle");
    let mut v = json!({
        "entity": og_probe::Names.id_of(world, e),
        "status": status,
        "corners": p.corners.iter().map(|c| j3(*c)).collect::<Vec<_>>(),
        "next": p.next,
        "target": j3(p.target),
        "age": p.age,
    });
    // Off-mesh links, only on a path that crosses one.
    if !p.links.is_empty() {
        v["links"] = json!(p.links.iter().map(|l| l.corner).collect::<Vec<_>>());
    }
    if let Some(t) = p.traverse {
        v["crossing"] = json!({ "link": t.link, "kind": t.kind.name(), "to": j3(t.to) });
    }
    Some(v)
}

/// The lazy records og.nav reads (crate::engine::lazy): granted to its system.
pub(crate) fn enable_filters(w: &mut World) -> og_core::Result<()> {
    og_ai::nav::enable_filters(w)
}

pub(crate) fn enable_crowds(w: &mut World) -> og_core::Result<()> {
    og_ai::nav::enable_crowds(w)
}

pub(crate) fn enable_links(w: &mut World) -> og_core::Result<()> {
    og_ai::nav::enable_links(w)
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_ai::nav::{Filter, Link, LinkKind};

    #[test]
    fn select_profile_picks_smallest_fit_and_falls_back_to_largest() {
        let profiles = vec![
            (0.35_f32, "human".to_owned()),
            (1.20_f32, "boss".to_owned()),
            (0.75_f32, "ogre".to_owned()),
        ];
        assert_eq!(
            select_profile_for_radius(&profiles, 0.20).as_deref(),
            Some("human")
        );
        assert_eq!(
            select_profile_for_radius(&profiles, 0.35).as_deref(),
            Some("human")
        );
        assert_eq!(
            select_profile_for_radius(&profiles, 0.50).as_deref(),
            Some("ogre")
        );
        assert_eq!(
            select_profile_for_radius(&profiles, 1.10).as_deref(),
            Some("boss")
        );
        assert_eq!(
            select_profile_for_radius(&profiles, 2.50).as_deref(),
            Some("boss")
        );
        assert_eq!(select_profile_for_radius(&[], 0.4), None);
        assert_eq!(
            select_profile_for_radius(&[(0.4, String::new())], 0.3),
            None
        );
    }

    #[test]
    fn triangles_are_read_with_or_without_indices_and_refused_by_name() {
        let quad = [0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 4.0, 0.0, 4.0, 4.0, 0.0, 0.0];
        let indexed = triangles(&quad, &[0, 1, 2, 0, 2, 3]).unwrap();
        assert_eq!(indexed.len(), 2);
        assert_eq!(indexed[1][2], Vec3::new(4.0, 0.0, 0.0));
        // Without indices every three vertices are a triangle.
        assert_eq!(triangles(&quad[..9], &[]).unwrap(), indexed[..1]);
        assert!(triangles(&quad, &[]).unwrap_err().contains("whole"));
        assert!(triangles(&quad, &[0, 1]).unwrap_err().contains("whole"));
        assert!(triangles(&quad, &[0, 1, 4]).unwrap_err().contains("4"));
        assert!(triangles(&quad[..10], &[]).unwrap_err().contains("three"));
        let mut bent = quad;
        bent[1] = f32::NAN;
        assert!(triangles(&bent, &[0, 1, 2]).is_err());
    }

    struct NoHooks;
    impl crate::Hooks for NoHooks {
        fn dispatch(&self, _: &crate::Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> crate::Fetch<Vec<u8>> {
            crate::Fetch::Failed(path.into())
        }
    }

    fn wire_of(v: Value) -> Vec<u8> {
        wire::encode_value(&wire::WireValue::from(v))
    }

    #[test]
    fn instanced_colliders_build_and_replace_a_range_in_one_mesh_edit() {
        crate::set_hooks(std::rc::Rc::new(NoHooks));
        crate::og_host_begin_bundle();
        let game = crate::og_game_game(Some(&wire_of(json!({ "seed": 1 }))));
        let world = crate::og_engine_create(game, &wire_of(json!({}))).unwrap();
        let h = og_nav_build(world, Some(&wire_of(json!({})))).unwrap().mesh;
        let mesh = h as f64;
        // Quarter turn about +Y, scale (2, 1, 1). Two matching rows form a wall.
        let row = |z: f32, kind: u16| {
            let mut bytes = [0u8; 32];
            bytes[0..4].copy_from_slice(&3f32.to_le_bytes());
            bytes[8..12].copy_from_slice(&z.to_le_bytes());
            bytes[14..16].copy_from_slice(&23170i16.to_le_bytes());
            bytes[18..20].copy_from_slice(&23170i16.to_le_bytes());
            for (i, scale) in [2.0, 1.0, 1.0].into_iter().enumerate() {
                bytes[20 + i * 2..22 + i * 2]
                    .copy_from_slice(&og_core::half::f32_to_f16(scale).to_le_bytes());
            }
            bytes[26..28].copy_from_slice(&kind.to_le_bytes());
            bytes
        };
        // The other kind and the distant copy consume no local obstacle ids.
        let rows = [row(6.0, 1), row(9.0, 0), row(14.0, 1), row(200.0, 1)].concat();
        let set = crate::og_terrain_create_instances(world, &wire_of(json!(rows))).unwrap();
        let trees = crate::og_world_spawn(
            world,
            Some(&wire_of(json!({
                "position": {"x":1,"y":0,"z":0}
            }))),
        )
        .unwrap();
        crate::og_world_insert(
            world,
            trees as f64,
            "og.Collider".into(),
            Some(&wire_of(json!({
                "instances":set, "instanceKind":1, "shape":"box",
                "offset":{"x":1,"y":0,"z":0}, "size":{"x":4,"y":2,"z":1}
            }))),
        )
        .unwrap();
        let ids = wire_of(json!([trees]));
        let sync = || og_nav_carve_colliders(world, mesh, 10, 2, Some(&ids));
        let inspect = |h| {
            let n = navs(world).unwrap();
            let n = lock(&n);
            let Some(Nav::Mesh(m)) = n.get(h) else {
                panic!("expected mesh")
            };
            let path = m.find_path(
                Vec3::new(2.0, 0.0, 4.0),
                Vec3::new(12.0, 0.0, 4.0),
                Vec3::ONE,
            );
            (
                m.version(),
                m.obstacles().map(|(id, _)| id).collect::<Vec<_>>(),
                path.is_some_and(|p| p.complete),
            )
        };
        let built = og_nav_build(world, Some(&wire_of(json!({"colliders":[trees]})))).unwrap();
        assert!(!inspect(built.mesh).2);
        let state = || inspect(h);
        assert!(state().2);
        og_nav_carve(
            world,
            mesh,
            9,
            Some(&wire_of(
                json!({"kind":"cylinder","center":{"x":13,"y":0,"z":13},"radius":1,"height":2}),
            )),
        )
        .unwrap();
        let v = state().0;
        assert_eq!(sync().unwrap().tiles, vec![0, 2]);
        {
            let n = navs(world).unwrap();
            let n = lock(&n);
            let Some(Nav::Mesh(m)) = n.get(h) else {
                panic!("expected mesh")
            };
            let (_, wall) = m.obstacles().find(|(id, _)| *id == 10).unwrap();
            let (low, high) = wall.bounds();
            assert!(low.abs_diff_eq(Vec3::new(3.5, -1.0, 0.0), 1e-4));
            assert!(high.abs_diff_eq(Vec3::new(4.5, 1.0, 8.0), 1e-4));
        }
        assert_eq!(state(), (v + 1, vec![9, 10, 11], false));
        assert!(sync().unwrap().tiles.is_empty());
        assert!(og_nav_carve_colliders(world, mesh, 10, 1, Some(&ids)).is_err());
        assert!(og_nav_carve_colliders(world, mesh, u32::MAX, 2, None).is_err());
        assert_eq!(state(), (v + 1, vec![9, 10, 11], false));
        crate::og_terrain_update_instances(world, set, &wire_of(json!(row(6.0, 1)))).unwrap();
        sync().unwrap();
        assert_eq!(state(), (v + 2, vec![9, 10], true));
        assert!(!inspect(built.mesh).2);
        crate::og_world_despawn(world, trees as f64).unwrap();
        crate::og_terrain_destroy_instances(world, set).unwrap();
        assert!(sync().is_err());
        og_nav_carve_colliders(world, mesh, 10, 2, None).unwrap();
        assert_eq!(state(), (v + 3, vec![9], true));
    }

    #[test]
    fn a_level_is_baked_from_its_triangles_and_one_tile_baked_again() {
        crate::set_hooks(std::rc::Rc::new(NoHooks));
        crate::og_host_begin_bundle();
        let game = crate::og_game_game(Some(&wire_of(json!({ "seed": 1 }))));
        let world = crate::og_engine_create(game, &wire_of(json!({}))).unwrap();
        // A floor 12 m × 4 m: three tiles of sixteen 0.25 m cells along x.
        let floor = vec![0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 12.0, 0.0, 4.0, 12.0, 0.0, 0.0];
        let info = og_nav_bake_triangles(
            world,
            Some(&wire_of(json!({
                "positions": floor,
                "indices": [0, 1, 2, 0, 2, 3],
                "agentRadius": 0.25,
                "tileSize": 16,
            }))),
        )
        .unwrap();
        assert_eq!((info.tiles_x, info.tiles_z, info.tile_size), (3, 1, 16));
        assert!(info.polygons > 0);
        assert_eq!((info.origin.x, info.origin.z), (0.0, 0.0));
        let crossing = |complete: bool| {
            let n = navs(world).unwrap();
            let n = lock(&n);
            let Some(Nav::Mesh(m)) = n.get(info.mesh) else {
                panic!("the baked navmesh");
            };
            let path = m.find_path(
                Vec3::new(1.0, 0.0, 2.0),
                Vec3::new(11.0, 0.0, 2.0),
                Vec3::splat(1.0),
            );
            assert_eq!(path.is_some_and(|p| p.complete), complete);
        };
        crossing(true);
        let salts = || {
            let n = navs(world).unwrap();
            let n = lock(&n);
            let Some(Nav::Mesh(m)) = n.get(info.mesh) else {
                panic!("the baked navmesh");
            };
            m.tile_salts.clone()
        };
        assert_eq!(salts(), vec![1; 3]);
        let saved = crate::og_world_snapshot(world, None).unwrap();

        // The middle of the floor falls away: the middle tile alone is
        // baked again, from the two ends that are left.
        let ends = vec![
            0.0, 0.0, 0.0, 0.0, 0.0, 4.0, 4.0, 0.0, 4.0, //
            8.0, 0.0, 0.0, 8.0, 0.0, 4.0, 12.0, 0.0, 4.0,
        ];
        let mesh = info.mesh as f64;
        let rebuilt = og_nav_rebuild_tile(
            world,
            mesh,
            1,
            0,
            &wire_of(json!(ends)),
            &wire_of(json!([])),
        )
        .unwrap();
        assert_eq!(rebuilt.tiles, vec![1]);
        assert!(rebuilt.polygons < info.polygons);
        crossing(false);

        let level = (wire_of(json!(floor)), wire_of(json!([0, 1, 2, 0, 2, 3])));
        og_nav_rebuild_tile(world, mesh, 1, 0, &level.0, &level.1).unwrap();
        crossing(true);
        let outside = og_nav_rebuild_tile(world, mesh, 3, 0, &level.0, &level.1).unwrap_err();
        assert!(outside.contains("3 × 1"), "{outside}");
        assert!(og_nav_rebuild_tile(world, 0.0, 1, 0, &level.0, &level.1).is_err());

        // A number that is none is refused by its name, and an agent whose
        // border no tile can hold before a cell of it is made.
        let desc = |field: &str, x: f64| {
            use wire::WireValue as W;
            let mut d = std::collections::BTreeMap::new();
            d.insert("positions".to_string(), W::F32(floor.clone()));
            d.insert("indices".to_string(), W::U32(vec![0, 1, 2, 0, 2, 3]));
            d.insert(field.to_string(), W::Number(x));
            wire::encode_value(&W::Object(d))
        };
        for (field, x) in [
            ("agentRadius", f64::INFINITY),
            ("maxSlope", f64::NAN),
            ("cellSize", f64::NAN),
        ] {
            let refused = og_nav_bake_triangles(world, Some(&desc(field, x))).unwrap_err();
            assert!(refused.contains(field), "{refused}");
        }
        let wide = og_nav_bake_triangles(world, Some(&desc("agentRadius", 1.0e6))).unwrap_err();
        assert!(wide.contains("agent radius"), "{wide}");
        // A triangle far below the level leaves the tile's floor in range.
        let mut deep = ends.clone();
        deep.extend([4.0, -3.0e38, 0.0, 4.0, -3.0e38, 4.0, 8.0, -3.0e38, 4.0]);
        og_nav_rebuild_tile(
            world,
            mesh,
            1,
            0,
            &wire_of(json!(deep)),
            &wire_of(json!([])),
        )
        .unwrap();
        crossing(false);

        // Back at the save made before any tile was baked again, a path
        // saved then names its polygons as it did: every tile's salt is
        // the one it had.
        assert_ne!(salts(), vec![1; 3]);
        crate::og_world_restore(world, saved, None).unwrap();
        assert_eq!(salts(), vec![1; 3]);
    }

    #[test]
    fn sibling_profiles_fan_out_dynamic_obstacles_and_links() {
        let mut modules = crate::bind::agents::Modules::default();
        let make_mesh = |radius: f32| {
            let params = NavParams {
                cell_size: 0.25,
                agent_radius: radius,
                agent_height: 2.0,
                tile_size: 16,
                ..NavParams::default()
            };
            NavMesh::build_flat(params, Vec3::ZERO, 32, 32, |x, z| {
                x == 0 || z == 0 || x == 31 || z == 31
            })
        };

        let (h_small, h_large) = {
            let mut n = lock(&modules.navs);
            let s = n.insert(Nav::Mesh(Box::new(make_mesh(0.35))));
            let l = n.insert(Nav::Mesh(Box::new(make_mesh(0.85))));
            (s, l)
        };
        register_nav_handle_in(&mut modules, "nav/arena", h_small);
        register_nav_handle_in(&mut modules, "nav/arena", h_large);

        assert_eq!(sibling_handles_in(&modules, h_small), vec![h_large]);
        assert_eq!(sibling_handles_in(&modules, h_large), vec![h_small]);

        let door = Link {
            start: Vec3::new(2.5, 0.0, 4.0),
            end: Vec3::new(5.5, 0.0, 4.0),
            kind: LinkKind::Door,
            bidirectional: true,
            cost: 1.0,
            open: true,
            duration: 0.0,
            game: false,
            area: 0,
        };
        // Fan-out a full-width blocking wall obstacle across both profiles.
        let siblings = sibling_handles_in(&modules, h_small);
        {
            let mut n = lock(&modules.navs);
            let wall = Some(Obstacle {
                min: Vec3::new(3.5, -1.0, 0.0),
                max: Vec3::new(4.5, 3.0, 8.0),
            });
            apply_edit_with_siblings(&mut n, h_small, &siblings, |m| m.set_obstacle(1, wall))
                .expect("wall edit should succeed");

            let extent = Vec3::new(2.0, 2.0, 2.0);
            for h in [h_small, h_large] {
                let Some(Nav::Mesh(m)) = n.get(h) else {
                    panic!("missing mesh {h}");
                };
                let p = m
                    .find_path_filtered(
                        Vec3::new(1.5, 0.0, 4.0),
                        Vec3::new(6.5, 0.0, 4.0),
                        extent,
                        &Filter::default(),
                    )
                    .expect("start should be on navmesh");
                assert!(
                    !p.complete,
                    "blocking wall should disconnect path on sibling handle {h}"
                );
            }

            // Add a door link bridging the wall on both profiles, then toggle open -> false -> true.
            for h in [h_small, h_large] {
                let Some(Nav::Mesh(m)) = n.get_mut(h) else {
                    panic!("missing mesh {h}");
                };
                assert!(m.set_link(10, Some(door.clone())));
            }
            for h in [h_small, h_large] {
                let Some(Nav::Mesh(m)) = n.get(h) else {
                    panic!("missing mesh {h}");
                };
                let p = m
                    .find_path_filtered(
                        Vec3::new(1.5, 0.0, 4.0),
                        Vec3::new(6.5, 0.0, 4.0),
                        extent,
                        &Filter::default(),
                    )
                    .expect("start should be on navmesh");
                assert!(
                    p.complete,
                    "open door link should bridge wall on handle {h}"
                );
            }
            for h in [h_small, h_large] {
                let Some(Nav::Mesh(m)) = n.get_mut(h) else {
                    panic!("missing mesh {h}");
                };
                assert!(m.set_link_open(10, false));
            }
            for h in [h_small, h_large] {
                let Some(Nav::Mesh(m)) = n.get(h) else {
                    panic!("missing mesh {h}");
                };
                let p = m
                    .find_path_filtered(
                        Vec3::new(1.5, 0.0, 4.0),
                        Vec3::new(6.5, 0.0, 4.0),
                        extent,
                        &Filter::default(),
                    )
                    .expect("start should be on navmesh");
                assert!(
                    !p.complete,
                    "closed door link should block path on handle {h}"
                );
            }
        }

        // One loaded now, baked with its door open, has it shut as they have.
        let late = make_mesh(0.35).with_links(vec![(10, door)]);
        let h_late = lock(&modules.navs).insert(Nav::Mesh(Box::new(late)));
        register_nav_handle_in(&mut modules, "nav/arena", h_late);
        let door_is_open = |h: u64| match lock(&modules.navs).get(h) {
            Some(Nav::Mesh(m)) => m.off_mesh_link(10).expect("its door").open,
            _ => panic!("missing mesh {h}"),
        };
        assert!(
            !door_is_open(h_late),
            "a late copy's door is as it was baked"
        );
        assert!(!door_is_open(h_small));
    }
}
