//! The entity-id pass v2 (`Seam 5`): which object each pixel of a frame shows,
//! rendered on the CPU from the same [`RenderScene`] the GPU draws, at a fraction
//! of the frame (the probe's `describe` and `pick`).
//!
//! Covers all drawable families: static instances (with alpha cutout), skinned
//! instances (with CPU morph targets, deformed vertices, joint skinning, and
//! alpha cutout), terrains, terrain stamps, grass fields, 2D `tile_layers`,
//! `sprite_meshes` (2D skeletons) and `metaballs` (2D fluids), `scatters` (via CPU-identical `og_cover::grid::place`), `crowds`, `water`,
//! `particles`, and world `sprites`.

use crate::frame::camera_frame;
use crate::scene::{Camera, MeshData, MeshHandle, Projection, RenderScene};
use glam::{Mat4, Vec2, Vec3, Vec4};
use og_core::IdMap;
use std::collections::BTreeMap;

mod extras;
mod raster;

use extras::{
    AlphaCache, append_crowds, append_metaballs, append_particles, append_scatters,
    append_sprite_meshes, append_tile_layers, append_water,
};
pub use extras::{AlphaCutoutMask, IdAlpha};
use raster::*;

/// The id of each drawable, parallel to the scene's lists; 0 is none (the
/// drawable is not drawn into the pass), and a shorter list gives none to
/// the drawables past its end.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdSources {
    /// Per [`RenderScene::instances`].
    pub instances: Vec<u32>,
    /// Per [`RenderScene::skinned_instances`].
    pub skinned: Vec<u32>,
    /// Per [`RenderScene::sprites`] (world sprites only).
    pub sprites: Vec<u32>,
    /// Per [`RenderScene::terrains`].
    pub terrains: Vec<u32>,
    /// Per [`RenderScene::terrain_stamps`].
    pub stamps: Vec<u32>,
    /// Per [`RenderScene::grass`]: each field's coverage.
    pub grass: Vec<u32>,
    /// Per `scene.sprite.tile_layers` (2D tilemaps).
    pub tile_layers: Vec<u32>,
    /// Per `scene.sprite.sprite_meshes` (2D skeletons).
    pub sprite_meshes: Vec<u32>,
    /// Per `scene.sprite.metaballs` (2D fluids).
    pub metaballs: Vec<u32>,
    /// Per `scene.world.scatters` (forests/rocks/props via CPU `og_cover::grid::place`).
    pub scatters: Vec<u32>,
    /// Per `scene.objects.crowds`.
    pub crowds: Vec<u32>,
    /// Per `scene.world.water`.
    pub water: Vec<u32>,
    /// Per `scene.effects.particles` (depth-tested, non-depth-writing billboard proxies).
    pub particles: Vec<u32>,
}

/// The samples of the terrains whose fields the scene does not hold (a
/// streamed terrain's tiles live on the GPU): `(its index in
/// [`RenderScene::terrains`], column, row)` to the level-0 height there
/// and whether the cell at it is a hole, as its tile holds them
/// ([`crate::TerrainTile::holes`]); `None` leaves the terrain out of the
/// pass.
pub type IdHeights<'a> = dyn Fn(usize, u32, u32) -> Option<(f32, bool)> + 'a;

/// What the pass saw of one id.
#[derive(Clone, Debug, PartialEq)]
pub struct IdObject {
    pub id: u32,
    /// Pixels of the pass showing it.
    pub visible: u32,
    /// Pixels it covers drawn alone (with nothing in front of it).
    pub drawn: u32,
    /// The visible pixels' bounds, `[x0, y0, x1, y1]` in pass pixels (x1,
    /// y1 exclusive); all 0 when nothing shows.
    pub bounds: [u32; 4],
    /// The bounds of its coverage drawn alone (what shows and what is hidden).
    pub drawn_bounds: [u32; 4],
    /// The distance from the camera to its nearest visible point, in world
    /// units (along the view direction); infinite when nothing shows.
    pub depth: f32,
    /// The visible pixel nearest the centre of `bounds`, `[x, y]` in pass
    /// pixels: a point that shows it (what `pick` answers it at).
    pub point: [u32; 2],
}

impl IdObject {
    /// The share of its coverage drawn alone that something else hides,
    /// 0 to 1 (0 for an object that covers nothing).
    pub fn occlusion(&self) -> f32 {
        if self.drawn == 0 {
            0.0
        } else {
            1.0 - self.visible as f32 / self.drawn as f32
        }
    }
}

/// The pass's result.
#[derive(Clone, Debug, PartialEq)]
pub struct IdFrame {
    pub width: u32,
    pub height: u32,
    /// Per pixel, row-major from the top left: the id it shows (0 none).
    pub ids: Vec<u32>,
    /// Per pixel: Reverse-Z NDC depth (1.0 near, 0.0 far; 0.0 for none).
    pub depth: Vec<f32>,
    /// Every id that covers a pixel drawn alone, by id.
    pub objects: Vec<IdObject>,
    /// The camera's view-projection the pass used, for unprojecting.
    pub view_proj: Mat4,
}

impl IdFrame {
    /// Cleared Reverse-Z depth for pixels with no drawn surface (far plane).
    pub const EMPTY_DEPTH: f32 = 0.0;

    /// Whether a point at pass pixel `(x, y)` with Reverse-Z NDC depth
    /// `ndc_z` is occluded by a different id in this pass (greater z is
    /// closer under Reverse-Z; out-of-bounds pixels are never occluded).
    pub fn occluded_by_other(&self, x: i32, y: i32, ndc_z: f32, own_id: u32) -> bool {
        if x < 0 || y < 0 || x as u32 >= self.width || y as u32 >= self.height {
            return false;
        }
        let k = y as usize * self.width as usize + x as usize;
        let hit = self.ids[k];
        hit != 0 && hit != own_id && self.depth[k] > ndc_z
    }

    /// The id at a pass pixel (0 for none or outside).
    pub fn id_at(&self, x: u32, y: u32) -> u32 {
        if x >= self.width || y >= self.height {
            return 0;
        }
        self.ids[(y * self.width + x) as usize]
    }

    /// What a point of the pass shows, `x`, `y` in pass pixels (fractions
    /// allowed): its id and the world point the pixel's centre sees there.
    pub fn at(&self, x: f32, y: f32) -> Option<(u32, Vec3)> {
        if !(x >= 0.0 && y >= 0.0) {
            return None;
        }
        let (px, py) = (x as u32, y as u32);
        let id = self.id_at(px, py);
        if id == 0 {
            return None;
        }
        let depth = self.depth[(py * self.width + px) as usize];
        Some((id, self.unproject(px as f32 + 0.5, py as f32 + 0.5, depth)))
    }

    /// The world point at pass coordinates and Reverse-Z NDC depth.
    pub fn unproject(&self, x: f32, y: f32, depth: f32) -> Vec3 {
        let ndc = Vec4::new(
            x / self.width as f32 * 2.0 - 1.0,
            1.0 - y / self.height as f32 * 2.0,
            depth,
            1.0,
        );
        let p = self.view_proj.inverse() * ndc;
        p.truncate() / p.w
    }

    /// The object of an id.
    pub fn object(&self, id: u32) -> Option<&IdObject> {
        self.objects
            .binary_search_by_key(&id, |o| o.id)
            .ok()
            .map(|i| &self.objects[i])
    }
}

/// The camera a frame of `aspect` uses (with the scene's shake), as the
/// renderer builds it.
fn view_proj(scene: &RenderScene, aspect: f32) -> (Mat4, Mat4) {
    let camera: Camera = crate::shaken_camera(&scene.frame.camera, scene.frame.shake);
    let f = camera_frame(&camera, aspect, Vec2::ZERO);
    (f.view_proj, f.view)
}

/// One triangle list to draw under an id: world-space positions.
pub(super) struct Item {
    pub(super) id: u32,
    /// Draw order within overlays (layer, index); opaque and water use (0, 0).
    pub(super) order: (i32, usize),
    pub(super) positions: Vec<Vec3>,
    pub(super) indices: Vec<u32>,
    pub(super) layer: RasterLayer,
    /// Cut test index and per-vertex 2D attribute (terrain xz or texture uv).
    pub(super) ground: Option<(usize, Vec<Vec2>)>,
}

/// The camera an id pass draws from: the main one ([`render_ids`]) or a
/// secondary camera's ([`view_id_cameras`]), with the layers it draws.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IdCamera {
    pub view_proj: Mat4,
    pub view: Mat4,
    /// Three.js layer mask: an object whose mask shares no bit is left out.
    pub layers: u32,
}

/// Each of the scene's views ([`RenderScene::views`]) as an id-pass camera,
/// whatever its `every`: (its index, the camera, the pixels it draws: its
/// target's size, or its viewport's rect of a frame of `frame` pixels).
pub fn view_id_cameras(
    scene: &RenderScene,
    frame: (u32, u32),
) -> Vec<(usize, IdCamera, (u32, u32))> {
    let main = crate::shaken_camera(&scene.frame.camera, scene.frame.shake);
    crate::views::plan(scene, &main, frame, |_| true)
        .into_iter()
        .map(|p| {
            (
                p.index,
                IdCamera {
                    view_proj: p.frame.view_proj,
                    view: p.frame.view,
                    layers: p.layers,
                },
                p.size,
            )
        })
        .collect()
}

/// Renders the id pass of `scene` at `width`×`height` pixels from the main
/// camera (on its layers, [`RenderScene::camera_layers`]); `heights`
/// answers the streamed terrains' samples.
pub fn render_ids(
    scene: &RenderScene,
    sources: &IdSources,
    heights: &IdHeights,
    width: u32,
    height: u32,
) -> IdFrame {
    let (vp, view) = view_proj(scene, width.max(1) as f32 / height.max(1) as f32);
    let camera = IdCamera {
        view_proj: vp,
        view,
        layers: scene.frame.camera_layers,
    };
    render_ids_from(scene, sources, heights, width, height, &camera)
}

/// Renders the id pass of `scene` at `width`×`height` pixels from `camera`.
#[allow(clippy::too_many_lines)]
pub fn render_ids_from(
    scene: &RenderScene,
    sources: &IdSources,
    heights: &IdHeights,
    width: u32,
    height: u32,
    camera: &IdCamera,
) -> IdFrame {
    let (width, height) = (width.max(1), height.max(1));
    let (vp, view) = (camera.view_proj, camera.view);
    let mut items: Vec<Item> = Vec::new();
    let mut bounds: BTreeMap<MeshHandle, Option<(Vec3, f32)>> = BTreeMap::new();
    let mut sphere = |mesh: MeshHandle, data: &MeshData| {
        *bounds.entry(mesh).or_insert_with(|| {
            data.bounds()
                .map(|(lo, hi)| ((lo + hi) * 0.5, (hi - lo).length() * 0.5))
        })
    };
    let planes = frustum(vp);
    let in_view = |center: Vec3, radius: f32| {
        planes
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    };
    let mut alpha = AlphaCache::default();
    let mut tests: Vec<Box<CutTest>> = Vec::new();

    // 1. Static instances (with AlphaCutoutMask support).
    for (i, inst) in scene.objects.instances.iter().enumerate() {
        let id = sources.instances.get(i).copied().unwrap_or(0);
        let shown = crate::views::layer_of(&scene.objects.instance_layers, i) & camera.layers != 0;
        let Some(data) = (id != 0 && shown).then(|| scene.mesh(inst.mesh)).flatten() else {
            continue;
        };
        if let Some((c, r)) = sphere(inst.mesh, data) {
            let scale = inst
                .transform
                .to_scale_rotation_translation()
                .0
                .abs()
                .max_element();
            if !in_view(inst.transform.transform_point3(c), r * scale) {
                continue;
            }
        }
        let ground = alpha
            .material_cut(scene, inst.material, &mut tests)
            .map(|k| {
                let uvs = data.vertices.iter().map(|v| Vec2::from(v.uv)).collect();
                (k, uvs)
            });
        items.push(Item {
            id,
            order: (0, 0),
            positions: data
                .vertices
                .iter()
                .map(|v| inst.transform.transform_point3(Vec3::from(v.position)))
                .collect(),
            indices: data.indices.clone(),
            layer: RasterLayer::Opaque,
            ground,
        });
    }

    // 2. Skinned & morphed instances (deformed vertices, CPU morph targets, skinning, alpha cutout).
    for (i, inst) in scene.objects.skinned_instances.iter().enumerate() {
        let id = sources.skinned.get(i).copied().unwrap_or(0);
        let shown = crate::views::layer_of(&scene.objects.skinned_layers, i) & camera.layers != 0;
        let Some(data) = (id != 0 && shown).then(|| scene.mesh(inst.mesh)).flatten() else {
            continue;
        };
        let vertex = crate::mesh::skin::world_vertex(scene, inst, data);
        let positions = (0..data.vertices.len()).map(vertex).collect();
        let ground = alpha
            .material_cut(scene, inst.material, &mut tests)
            .map(|k| {
                let uvs = data.vertices.iter().map(|v| Vec2::from(v.uv)).collect();
                (k, uvs)
            });
        items.push(Item {
            id,
            order: (0, 0),
            positions,
            indices: data.indices.clone(),
            layer: RasterLayer::Opaque,
            ground,
        });
    }

    // 3. Terrains, grass, and terrain stamps.
    let main = crate::shaken_camera(&scene.frame.camera, scene.frame.shake);
    for (k, t) in scene.world.terrains.iter().enumerate() {
        let id = sources.terrains.get(k).copied().unwrap_or(0);
        if id == 0 || !t.visible {
            continue;
        }
        let Some(layout) = scene.terrain_layout(t.terrain) else {
            continue;
        };
        let field = scene.terrain(t.terrain);
        let raw = move |c: u32, r: u32| match field {
            Some(d) => d.heights.get((r * d.columns + c) as usize).copied(),
            None => heights(k, c, r).map(|(h, _)| h),
        };
        let Some((positions, locals, indices)) = scene
            .terrain_clipmap(k, &terrain_view(&main, height, main.far))
            .and_then(|c| terrain_mesh(t, layout, &raw, &c, 0.0, &planes))
        else {
            continue;
        };
        let hole: Option<Box<CutTest>> = match field {
            Some(d) => d
                .holes
                .is_some()
                .then(|| Box::new(move |xz: Vec2| d.hole(xz)) as Box<CutTest>),
            None => layout.holes.then(|| {
                let (cols, rows) = (layout.columns, layout.rows);
                let cell = layout.cell();
                let lo = -layout.size * 0.5;
                Box::new(move |xz: Vec2| {
                    let s = ((xz - lo) / cell).floor().max(Vec2::ZERO);
                    let (c, r) = ((s.x as u32).min(cols - 1), (s.y as u32).min(rows - 1));
                    heights(k, c, r).is_some_and(|(_, hole)| hole)
                }) as Box<CutTest>
            }),
        };
        let ground = hole.map(|hole| {
            tests.push(hole);
            (tests.len() - 1, locals)
        });
        items.push(Item {
            id,
            order: (0, 0),
            positions,
            indices,
            layer: RasterLayer::Opaque,
            ground,
        });
    }
    for (i, g) in scene.world.grass.iter().enumerate() {
        let id = sources.grass.get(i).copied().unwrap_or(0);
        let Some(t) = scene
            .world
            .terrains
            .get(g.terrain)
            .filter(|t| id != 0 && t.visible)
        else {
            continue;
        };
        let grass = &g.grass;
        if !grass.usable() {
            continue;
        }
        let (Some(layout), Some(source)) = (
            scene.terrain_layout(t.terrain),
            scene.terrain_sources().0.get(t.terrain.index()),
        ) else {
            continue;
        };
        let k = g.terrain;
        let field = scene.terrain(t.terrain);
        let raw = |c: u32, r: u32| match field {
            Some(d) => d.heights.get((r * d.columns + c) as usize).copied(),
            None => heights(k, c, r).map(|(h, _)| h),
        };
        let lift = grass.tallest() * 0.5;
        let reach = crate::VegetationBudget::of(scene.frame.quality.vegetation).blade_reach;
        let far = main.far.min(reach + lift);
        let Some((positions, locals, indices)) = scene
            .terrain_clipmap(g.terrain, &terrain_view(&main, height, far))
            .and_then(|c| terrain_mesh(t, layout, &raw, &c, lift, &planes))
        else {
            continue;
        };
        let painted = grass.density_map.and_then(|h| scene.texture(h));
        let (eye, layers) = (main.position, grass.layers);
        tests.push(Box::new(move |xz: Vec2| {
            let tiles;
            let ground: &dyn crate::ground::Ground = match source {
                crate::ground::TerrainSource::Data(d, ..) => d,
                crate::ground::TerrainSource::Stream { tiles: t, .. } => {
                    tiles = crate::ground::TileGround { layout, tiles: t };
                    &tiles
                }
            };
            let (Some(h), Some(false), Some(w)) =
                (ground.height(xz), ground.hole(xz), t.weights_on(ground, xz))
            else {
                return true;
            };
            let root = t.transform.transform_point3(Vec3::new(xz.x, h, xz.y));
            let density = painted.map_or(1.0, |m| red_at(m, xz / layout.size + 0.5));
            let grows = w
                .iter()
                .enumerate()
                .filter(|(i, _)| layers == 0 || layers & (1 << i) != 0)
                .fold(0.0f32, |a, (_, v)| a.max(*v));
            root.distance(eye) > reach || grows * density < 0.5
        }));
        items.push(Item {
            id,
            order: (0, 0),
            positions,
            indices,
            layer: RasterLayer::Opaque,
            ground: Some((tests.len() - 1, locals)),
        });
    }
    for (i, st) in scene.world.terrain_stamps.iter().enumerate() {
        let id = sources.stamps.get(i).copied().unwrap_or(0);
        let drawn = scene
            .world
            .terrains
            .get(st.terrain)
            .is_some_and(|t| t.visible);
        let Some(data) = (id != 0 && drawn).then(|| scene.mesh(st.mesh)).flatten() else {
            continue;
        };
        items.push(Item {
            id,
            order: (0, 0),
            positions: data
                .vertices
                .iter()
                .map(|v| st.transform.transform_point3(Vec3::from(v.position)))
                .collect(),
            indices: data.indices.clone(),
            layer: RasterLayer::Opaque,
            ground: None,
        });
    }

    // 4. Seam 5 v2 additions: scatters, crowds, water, tile_layers, particles.
    append_scatters(
        scene, sources, heights, &main, &planes, &mut alpha, &mut tests, &mut items,
    );
    append_crowds(scene, sources, camera, &planes, &mut items);
    append_water(scene, sources, &main, &mut items);
    append_tile_layers(scene, sources, &planes, &mut alpha, &mut tests, &mut items);
    append_metaballs(scene, sources, &planes, &mut items);
    append_particles(scene, sources, view, &planes, &mut items);

    // 5. World sprites.
    for (i, s) in scene.sprite.sprites.iter().enumerate() {
        let id = sources.sprites.get(i).copied().unwrap_or(0);
        let shown = crate::views::layer_of(&scene.sprite.sprite_layers, i) & camera.layers != 0;
        if id == 0 || !shown || s.size.x == 0.0 || s.size.y == 0.0 || s.color[3] <= 0.0 {
            continue;
        }
        let (sin, cos) = s.rotation.sin_cos();
        let facing = crate::sprites::facing_of(&scene.sprite.sprite_facing, i);
        let (x, y) =
            crate::sprites::face_axes(facing, view.row(0).truncate(), view.row(1).truncate());
        let corner = |u: f32, v: f32| {
            let local = Vec2::new((u - s.anchor.x) * s.size.x, (v - s.anchor.y) * s.size.y);
            let r = Vec2::new(local.x * cos - local.y * sin, local.x * sin + local.y * cos);
            if facing == crate::SpriteFacing::None {
                s.position + r.extend(0.0)
            } else {
                s.position + x * r.x + y * r.y
            }
        };
        // A flipbook frame may be smaller than a texel of the whole sheet's
        // compact alpha mask. Sample its actual region, including flipped UVs.
        let ground = s.texture.and_then(|t| scene.texture(t)).map(|tex| {
            tests.push(Box::new(move |uv: Vec2| {
                let coord =
                    |v: f32, n: u32| ((v * n as f32) as u32).min(n.saturating_sub(1)) as usize;
                let x = coord(uv.x, tex.width);
                let y = coord(uv.y, tex.height);
                tex.rgba.get((y * tex.width as usize + x) * 4 + 3) == Some(&0)
            }));
            let [u0, v0, u1, v1] = s.uv_rect;
            let uvs = vec![
                Vec2::new(u0, v1),
                Vec2::new(u1, v1),
                Vec2::new(u1, v0),
                Vec2::new(u0, v0),
            ];
            (tests.len() - 1, uvs)
        });
        items.push(Item {
            id,
            order: (s.layer, i),
            positions: vec![
                corner(0.0, 0.0),
                corner(1.0, 0.0),
                corner(1.0, 1.0),
                corner(0.0, 1.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            layer: RasterLayer::Overlay,
            ground,
        });
    }
    append_sprite_meshes(scene, sources, &mut alpha, &mut tests, &mut items);

    // Opaque first (grouped by id), then Water (grouped by id), then Overlays in draw order.
    og_core::sort::sort_by_key(&mut items, |item| {
        (
            item.layer,
            if item.layer == RasterLayer::Overlay {
                0
            } else {
                item.id
            },
            item.order,
        )
    });

    let n = (width * height) as usize;
    let mut frame = Raster {
        width,
        height,
        ids: vec![0; n],
        depth: vec![IdFrame::EMPTY_DEPTH; n],
        mesh_depth: Vec::new(),
        stamp: vec![0; n],
        group: 0,
        drawn: IdMap::new(),
    };
    let mut last: Option<(RasterLayer, u32)> = None;
    for item in &items {
        if last != Some((item.layer, item.id)) || item.layer == RasterLayer::Overlay {
            frame.group += 1;
            last = Some((item.layer, item.id));
        }
        if item.layer == RasterLayer::Overlay && frame.mesh_depth.is_empty() {
            frame.mesh_depth = frame.depth.clone();
        }
        let clip: Vec<Vec4> = item.positions.iter().map(|p| vp * p.extend(1.0)).collect();
        let ground = item
            .ground
            .as_ref()
            .map(|(k, locals)| (&*tests[*k], locals));
        for tri in item.indices.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|k| clip.get(k as usize).copied());
            let (Some(a), Some(b), Some(c)) = (a, b, c) else {
                continue;
            };
            let cut = ground.and_then(|(hole, locals)| {
                let [p, q, r] = tri.map(|k| locals.get(k as usize).copied());
                Some(([p?, q?, r?], hole))
            });
            frame.triangle(item.id, item.layer, [a, b, c], cut);
        }
    }

    // Build per-id visibility summary.
    let forward = -view.row(2).truncate();
    let mut objects: IdMap<u32, IdObject> =
        IdMap::from_iter(frame.drawn.iter().map(|(&id, &(count, b))| {
            (
                id,
                IdObject {
                    id,
                    visible: 0,
                    drawn: count,
                    bounds: [0; 4],
                    drawn_bounds: b,
                    depth: f32::INFINITY,
                    point: [0, 0],
                },
            )
        }));
    let ivp = vp.inverse();
    let eye = view.inverse().w_axis.truncate();
    for y in 0..height {
        for x in 0..width {
            let k = (y * width + x) as usize;
            let id = frame.ids[k];
            let Some(o) = objects.get_mut(&id) else {
                continue;
            };
            o.visible += 1;
            if o.visible == 1 {
                o.bounds = [x, y, x + 1, y + 1];
            } else {
                o.bounds = [
                    o.bounds[0].min(x),
                    o.bounds[1].min(y),
                    o.bounds[2].max(x + 1),
                    o.bounds[3].max(y + 1),
                ];
            }
            let ndc = Vec4::new(
                (x as f32 + 0.5) / width as f32 * 2.0 - 1.0,
                1.0 - (y as f32 + 0.5) / height as f32 * 2.0,
                frame.depth[k],
                1.0,
            );
            let p = ivp * ndc;
            let p = p.truncate() / p.w;
            let d = (p - eye).dot(forward);
            if d < o.depth {
                o.depth = d;
            }
        }
    }
    for o in objects.values_mut() {
        if o.visible == 0 {
            continue;
        }
        let cx = (o.bounds[0] + o.bounds[2]) as f32 * 0.5;
        let cy = (o.bounds[1] + o.bounds[3]) as f32 * 0.5;
        let mut best = (f32::INFINITY, [0, 0]);
        for y in o.bounds[1]..o.bounds[3] {
            for x in o.bounds[0]..o.bounds[2] {
                if frame.ids[(y * width + x) as usize] != o.id {
                    continue;
                }
                let d = (x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2);
                if d < best.0 {
                    best = (d, [x, y]);
                }
            }
        }
        o.point = best.1;
    }
    IdFrame {
        width,
        height,
        ids: frame.ids,
        depth: frame.depth,
        objects: objects.into_values().collect(),
        view_proj: vp,
    }
}

fn terrain_mesh(
    t: &crate::Terrain,
    layout: crate::TerrainLayout,
    raw: &dyn Fn(u32, u32) -> Option<f32>,
    clipmap: &crate::TerrainClipmap,
    lift: f32,
    planes: &[Vec4; 6],
) -> Option<(Vec<Vec3>, Vec<Vec2>, Vec<u32>)> {
    let (cols, rows) = (layout.columns.max(1), layout.rows.max(1));
    let top = Vec2::new(cols as f32 - 1.0, rows as f32 - 1.0);
    let height = |s: Vec2| -> Option<f32> {
        let s = s.clamp(Vec2::ZERO, top);
        let i = s.floor();
        let f = s - i;
        let (c0, r0) = (i.x as u32, i.y as u32);
        let (c1, r1) = ((c0 + 1).min(cols - 1), (r0 + 1).min(rows - 1));
        let (h00, h10) = (raw(c0, r0)?, raw(c1, r0)?);
        let (h01, h11) = (raw(c0, r1)?, raw(c1, r1)?);
        Some(crate::ground::split_height([h00, h10, h01, h11], f))
    };
    let n = clipmap.ring;
    let (mut positions, mut locals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for level in &clipmap.levels {
        let corners =
            crate::ground::level_vertices(clipmap, level, layout, t.displaces(), &height)?;
        let world: Vec<Vec3> = corners
            .iter()
            .map(|p| t.transform.transform_point3(*p) + Vec3::Y * lift)
            .collect();
        let at = |x: u32, z: u32| (z * (n + 1) + x) as usize;
        for z in 0..n {
            for x in 0..n {
                if crate::ground::in_hole(n, level.hole, x, z) {
                    continue;
                }
                let k = [at(x, z), at(x + 1, z), at(x, z + 1), at(x + 1, z + 1)];
                let outside = planes
                    .iter()
                    .any(|p| k.iter().all(|&i| p.truncate().dot(world[i]) + p.w < 0.0));
                if outside {
                    continue;
                }
                for i in crate::ground::cell_fan(n, x, z) {
                    let i = i as usize;
                    indices.push(positions.len() as u32);
                    positions.push(world[i]);
                    locals.push(Vec2::new(corners[i].x, corners[i].z));
                }
            }
        }
    }
    Some((positions, locals, indices))
}

fn frustum(m: Mat4) -> [Vec4; 6] {
    let (r0, r1, r2, r3) = (m.row(0), m.row(1), m.row(2), m.row(3));
    [r3 + r0, r3 - r0, r3 + r1, r3 - r1, r2, r3 - r2].map(|p| p / p.truncate().length().max(1e-20))
}

fn red_at(m: &crate::TextureData, uv: Vec2) -> f32 {
    let (w, h) = (m.width.max(1), m.height.max(1));
    let texel = |x: i64, y: i64| {
        let (x, y) = (x.clamp(0, w as i64 - 1), y.clamp(0, h as i64 - 1));
        let v = m
            .rgba
            .get(((y * w as i64 + x) * 4) as usize)
            .copied()
            .unwrap_or(255) as f32
            / 255.0;
        match m.color_space {
            crate::ColorSpace::Srgb => og_core::color::srgb_to_linear(v),
            crate::ColorSpace::Linear => v,
        }
    };
    let s = uv.clamp(Vec2::ZERO, Vec2::ONE) * Vec2::new(w as f32, h as f32) - 0.5;
    let i = s.floor();
    let f = s - i;
    let (x, y) = (i.x as i64, i.y as i64);
    let lo = texel(x, y) + (texel(x + 1, y) - texel(x, y)) * f.x;
    let hi = texel(x, y + 1) + (texel(x + 1, y + 1) - texel(x, y + 1)) * f.x;
    lo + (hi - lo) * f.y
}

fn terrain_view(camera: &Camera, height: u32, far: f32) -> crate::TerrainView {
    crate::TerrainView {
        far,
        ..crate::TerrainView::of(camera, height * 2)
    }
}

/// The aspect-preserving id pass size for a frame: a quarter of its pixels
/// (half its width and half its height), at least 1×1.
pub fn id_pass_size(width: u32, height: u32) -> (u32, u32) {
    (width.div_ceil(2).max(1), height.div_ceil(2).max(1))
}

/// Projection kind of a camera as the probe reports it.
pub fn projection_name(camera: &Camera) -> &'static str {
    match camera.projection {
        Projection::Perspective { .. } | Projection::PerspectiveShifted { .. } => "perspective",
        Projection::Orthographic { .. } => "orthographic",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{ColorSpace, Material, TextureData, Vertex};

    fn quad_mesh() -> MeshData {
        let v = |x: f32, y: f32, u: f32, tv: f32| Vertex {
            position: [x, y, 0.0],
            normal: [0.0, 0.0, 1.0],
            uv: [u, tv],
            color: [1.0; 4],
            tangent: [1.0, 0.0, 0.0, 1.0],
        };
        MeshData {
            vertices: vec![
                v(-1.0, -1.0, 0.0, 1.0),
                v(1.0, -1.0, 1.0, 1.0),
                v(1.0, 1.0, 1.0, 0.0),
                v(-1.0, 1.0, 0.0, 0.0),
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    #[test]
    fn occluded_by_other_uses_reverse_z_and_bounds_checks() {
        let frame = IdFrame {
            width: 2,
            height: 2,
            ids: vec![2, 2, 0, 7],
            depth: vec![0.8, 0.2, IdFrame::EMPTY_DEPTH, 0.9],
            objects: Vec::new(),
            view_proj: Mat4::IDENTITY,
        };
        assert!(frame.occluded_by_other(0, 0, 0.5, 7));
        assert!(!frame.occluded_by_other(1, 0, 0.5, 7));
        assert!(!frame.occluded_by_other(0, 0, 0.8, 7));
        assert!(!frame.occluded_by_other(0, 1, 0.5, 7));
        assert!(!frame.occluded_by_other(1, 1, 0.5, 7));
        assert!(!frame.occluded_by_other(-1, 0, 0.5, 7));
        assert!(!frame.occluded_by_other(2, 0, 0.5, 7));
    }

    #[test]
    fn alpha_cutout_mask_sees_through_transparent_pixels() {
        let mut scene = RenderScene::default();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 0.0, 4.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            ..Camera::default()
        };
        // 4x4 texture: left half alpha=0 (transparent), right half alpha=255 (opaque).
        let mut rgba = Vec::with_capacity(4 * 4 * 4);
        for _y in 0..4 {
            for x in 0..4 {
                let a = if x < 2 { 0 } else { 255 };
                rgba.extend_from_slice(&[255, 255, 255, a]);
            }
        }
        let tex = scene.add_texture(TextureData {
            width: 4,
            height: 4,
            rgba,
            color_space: ColorSpace::Srgb,
            mips: crate::Mips::None,
        });
        let mat_cut = scene.add_material(Material {
            base_color_texture: Some(tex),
            alpha_mode: crate::AlphaMode::Mask { cutoff: 0.5 },
            ..Material::default()
        });
        let mat_solid = scene.add_material(Material::default());
        let mesh = scene.add_mesh(quad_mesh());

        // Front cutout quad at z=1 (id=1), back solid quad at z=0 (id=2).
        scene.add_instance(
            mesh,
            mat_cut,
            Mat4::from_translation(Vec3::new(0.0, 0.0, 1.0)),
        );
        scene.add_instance(mesh, mat_solid, Mat4::IDENTITY);
        let sources = IdSources {
            instances: vec![1, 2],
            ..Default::default()
        };
        let frame = render_ids(&scene, &sources, &|_, _, _| None, 32, 32);
        // Right half hits front cutout (1); left half passes through transparent texels to back quad (2).
        assert!(frame.object(1).is_some_and(|o| o.visible > 0));
        assert!(frame.object(2).is_some_and(|o| o.visible > 0));
    }

    #[test]
    fn transparent_sprite_frame_texels_leave_the_mesh_pickable() {
        let mut scene = RenderScene::default();
        scene.frame.camera.position = Vec3::Z * 4.0;
        scene.frame.camera.target = Vec3::ZERO;
        let mesh = scene.add_mesh(quad_mesh());
        let mat = scene.add_material(Material::default());
        scene.add_instance(mesh, mat, Mat4::IDENTITY);
        // The second frame has a hole at its top right. Flip it horizontally.
        let tex = scene.add_texture(TextureData {
            width: 4,
            height: 2,
            rgba: [255, 255, 255, 0, 255, 255, 255, 255]
                .into_iter()
                .flat_map(|a| [255, 255, 255, a])
                .collect(),
            color_space: ColorSpace::Srgb,
            mips: crate::Mips::None,
        });
        scene.sprite.sprites.push(crate::Sprite {
            texture: Some(tex),
            position: Vec3::Z,
            size: Vec2::splat(2.0),
            anchor: Vec2::splat(0.5),
            rotation: 0.0,
            color: [1.0; 4],
            uv_rect: [1.0, 0.0, 0.5, 1.0],
            layer: 0,
            clip: None,
        });
        let sources = IdSources {
            instances: vec![1],
            sprites: vec![2],
            ..Default::default()
        };
        let frame = render_ids(&scene, &sources, &|_, _, _| None, 32, 32);
        assert_eq!(frame.id_at(14, 14), 1);
        assert_eq!(frame.id_at(18, 14), 2);
        assert_eq!(frame.id_at(14, 18), 2);
    }

    #[test]
    fn id_pass_covers_tiles_water_crowds_particles_and_morphs() {
        let mut scene = RenderScene::default();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 3.0, 6.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            ..Camera::default()
        };
        // Water pond at y = 0.
        scene.world.water.push(crate::WaterBody::default());
        // Crowd member standing above water at (1.5, 0.5, 0).
        let mut crowd = crate::Crowd {
            radius: 0.75,
            ..Default::default()
        };
        crowd.members.push(crate::CrowdMember::new(
            Mat4::from_translation(Vec3::new(1.5, 0.5, 0.0)),
            0,
            0.0,
        ));
        scene.objects.crowds.push(crowd);
        // Particle emitter at (-1.5, 1.0, 0).
        scene.effects.particles.push(crate::ParticleSystem::new(
            1,
            crate::EmitterHandle(0),
            Mat4::from_translation(Vec3::new(-1.5, 1.0, 0.0)),
            1,
            0,
        ));
        // Morphed skinned instance shifted right by +2 via morph target 0.
        let m = scene.add_mesh(quad_mesh());
        scene.set_morph_targets(
            m,
            crate::MorphTargets {
                positions: vec![vec![Vec3::new(0.0, 1.0, 0.0); 4]],
                normals: None,
            },
        );
        let mat = scene.add_material(Material::default());
        let mut weights = [0.0; crate::MAX_MORPH_TARGETS];
        weights[0] = 1.0;
        scene
            .objects
            .skinned_instances
            .push(crate::SkinnedInstance {
                mesh: m,
                material: mat,
                transform: Mat4::from_translation(Vec3::new(0.0, 0.0, 1.0)),
                palette: 0,
                morph_weights: weights,
                bounds_scale: 2.0,
                fx: crate::InstanceFx::NONE,
                deformed: None,
                baked: None,
                cast_shadows: true,
                receive_shadows: true,
            });

        let sources = IdSources {
            skinned: vec![10],
            water: vec![20],
            crowds: vec![30],
            particles: vec![40],
            ..Default::default()
        };
        let frame = render_ids(&scene, &sources, &|_, _, _| None, 64, 64);
        assert!(
            frame.object(10).is_some_and(|o| o.visible > 0),
            "morphed mesh"
        );
        assert!(frame.object(20).is_some_and(|o| o.visible > 0), "water");
        assert!(frame.object(30).is_some_and(|o| o.visible > 0), "crowd");
        assert!(frame.object(40).is_some_and(|o| o.visible > 0), "particles");

        // Verify Reverse-Z unproject roundtrip at a visible pixel.
        let obj = frame.object(20).unwrap();
        let (_, world_pt) = frame.at(obj.point[0] as f32, obj.point[1] as f32).unwrap();
        assert!(world_pt.y.abs() < 0.1, "water plane y={}", world_pt.y);
    }

    /// A 2D skeleton's mesh shows where its skin poses it, and a 2D fluid
    /// where its particles are.
    #[test]
    fn id_pass_covers_sprite_meshes_posed_and_metaballs() {
        let mut scene = RenderScene::default();
        scene.frame.camera = Camera {
            position: Vec3::new(0.0, 0.0, 10.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            projection: Projection::Orthographic { height: 10.0 },
            ..Camera::default()
        };
        // Every corner at the origin, posed by one bone 3 units right.
        let corners = [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)];
        scene.sprite.sprite_meshes.push(crate::SpriteMesh {
            vertices: vec![crate::SpriteMeshVertex::default(); 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            skin: Some(crate::SpriteSkin {
                bones: vec![Mat4::from_translation(Vec3::new(3.0, 0.0, 0.0))],
                influences: corners
                    .iter()
                    .map(|&(x, y)| crate::SpriteInfluence {
                        position: Vec2::new(x, y),
                        weight: 1.0,
                        bone: 0,
                    })
                    .collect(),
                ranges: vec![[0, 1], [1, 1], [2, 1], [3, 1]],
            }),
            ..Default::default()
        });
        scene.sprite.metaballs.push(crate::Metaballs {
            particles: std::sync::Arc::from(vec![Vec2::new(-3.0, 0.0)]),
            radius: 1.0,
            ..Default::default()
        });
        let sources = IdSources {
            sprite_meshes: vec![1],
            metaballs: vec![2],
            ..Default::default()
        };
        let frame = render_ids(&scene, &sources, &|_, _, _| None, 64, 64);
        let centre = |id: u32| {
            let o = frame.object(id).filter(|o| o.visible > 0)?;
            Some((o.bounds[0] + o.bounds[2]) as f32 / 2.0)
        };
        assert!(centre(1).is_some_and(|x| x > 32.0), "posed mesh right");
        assert!(centre(2).is_some_and(|x| x < 32.0), "fluid left");
    }
}
