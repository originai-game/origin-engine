//! `IdPass` v2 blind-spot collectors: `tile_layers`, `sprite_meshes`,
//! `metaballs`, `scatters` (via CPU-identical `og_cover::grid::place`),
//! `crowds`, `water`, `particles`, and 64×64 `AlphaCutoutMask`.

use super::*;
use crate::scene::{MaterialHandle, TextureHandle};
use std::sync::Arc;

/// Compact CPU alpha-cutout mask cached per texture when a material uses `alpha_cutoff > 0`.
/// Max 64×64 1-byte alpha mip (<= 4 KiB/texture), built from CPU texture data with zero GPU readback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlphaCutoutMask {
    pub width: u16,
    pub height: u16,
    pub alpha: Vec<u8>,
}

impl AlphaCutoutMask {
    /// Maximum side length of the compact CPU alpha mip.
    pub const MAX_DIM: u32 = 64;

    /// Builds a `<= 64×64` alpha mask by box-downsampling `tex.rgba`.
    pub fn from_texture(tex: &crate::TextureData) -> Self {
        let sw = tex.width.max(1);
        let sh = tex.height.max(1);
        let w = sw.min(Self::MAX_DIM);
        let h = sh.min(Self::MAX_DIM);
        let mut alpha = vec![255u8; (w * h) as usize];
        if tex.rgba.len() >= (sw * sh * 4) as usize {
            for dy in 0..h {
                let sy0 = (dy * sh) / h;
                let sy1 = (((dy + 1) * sh) / h).max(sy0 + 1).min(sh);
                for dx in 0..w {
                    let sx0 = (dx * sw) / w;
                    let sx1 = (((dx + 1) * sw) / w).max(sx0 + 1).min(sw);
                    let mut sum = 0u32;
                    let mut count = 0u32;
                    for sy in sy0..sy1 {
                        for sx in sx0..sx1 {
                            sum += u32::from(tex.rgba[((sy * sw + sx) * 4 + 3) as usize]);
                            count += 1;
                        }
                    }
                    alpha[(dy * w + dx) as usize] = (sum / count.max(1)) as u8;
                }
            }
        }
        Self {
            width: w as u16,
            height: h as u16,
            alpha,
        }
    }

    /// Samples the mask alpha in `[0.0, 1.0]` at wrapped UV coordinates.
    #[inline]
    pub fn sample(&self, uv: Vec2) -> f32 {
        if self.width == 0 || self.height == 0 || self.alpha.is_empty() {
            return 1.0;
        }
        let u = uv.x.rem_euclid(1.0);
        let v = uv.y.rem_euclid(1.0);
        let x = ((u * self.width as f32).floor() as u32).min(u32::from(self.width) - 1);
        let y = ((v * self.height as f32).floor() as u32).min(u32::from(self.height) - 1);
        f32::from(self.alpha[(y * u32::from(self.width) + x) as usize]) / 255.0
    }
}

/// Callback returning the alpha in `[0.0, 1.0]` for `(texture, uv)`.
pub type IdAlpha<'a> = dyn Fn(TextureHandle, Vec2) -> f32 + 'a;

/// Per-pass cache of compact `AlphaCutoutMask`s keyed by `TextureHandle::index()`.
#[derive(Default)]
pub(super) struct AlphaCache {
    masks: IdMap<usize, Arc<AlphaCutoutMask>>,
}

impl AlphaCache {
    pub(super) fn get(
        &mut self,
        scene: &RenderScene,
        tex: TextureHandle,
    ) -> Option<Arc<AlphaCutoutMask>> {
        let idx = tex.index();
        if let Some(m) = self.masks.get(&idx) {
            return Some(m.clone());
        }
        let data = scene.texture(tex)?;
        let mask = Arc::new(AlphaCutoutMask::from_texture(data));
        self.masks.insert(idx, mask.clone());
        Some(mask)
    }

    /// Returns a `CutTest` index if `material` has `alphaTest > 0.0` and a CPU-accessible base texture.
    pub(super) fn material_cut<'a>(
        &mut self,
        scene: &RenderScene,
        material: MaterialHandle,
        tests: &mut Vec<Box<CutTest<'a>>>,
    ) -> Option<usize> {
        let sm = scene.standard_material(material)?;
        let cutoff = sm.alphaTest;
        if cutoff <= 0.0 {
            return None;
        }
        let tex = crate::TextureHandle::from_slot(sm.map)?;
        let mask = self.get(scene, tex)?;
        tests.push(Box::new(move |uv: Vec2| mask.sample(uv) < cutoff));
        Some(tests.len() - 1)
    }
}

/// Emits 12 triangles (36 indices, 8 vertices) for an oriented bounding box `[lo, hi]` transformed by `m`.
fn push_obb_box(m: Mat4, lo: Vec3, hi: Vec3) -> (Vec<Vec3>, Vec<u32>) {
    let corners = [
        Vec3::new(lo.x, lo.y, lo.z),
        Vec3::new(hi.x, lo.y, lo.z),
        Vec3::new(hi.x, hi.y, lo.z),
        Vec3::new(lo.x, hi.y, lo.z),
        Vec3::new(lo.x, lo.y, hi.z),
        Vec3::new(hi.x, lo.y, hi.z),
        Vec3::new(hi.x, hi.y, hi.z),
        Vec3::new(lo.x, hi.y, hi.z),
    ]
    .map(|p| m.transform_point3(p));
    let indices = vec![
        0, 1, 2, 0, 2, 3, // -z
        4, 6, 5, 4, 7, 6, // +z
        0, 4, 5, 0, 5, 1, // -y
        3, 2, 6, 3, 6, 7, // +y
        0, 3, 7, 0, 7, 4, // -x
        1, 5, 6, 1, 6, 2, // +x
    ];
    (corners.to_vec(), indices)
}

/// Appends 2D tile layers (`scene.sprite.tile_layers`) with optional alpha-cutout masks.
pub(super) fn append_tile_layers<'a>(
    scene: &RenderScene,
    sources: &IdSources,
    planes: &[Vec4; 6],
    alpha: &mut AlphaCache,
    tests: &mut Vec<Box<CutTest<'a>>>,
    items: &mut Vec<Item>,
) {
    let in_view = |center: Vec3, radius: f32| {
        planes
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    };
    for (i, layer) in scene.sprite.tile_layers.iter().enumerate() {
        let id = sources.tile_layers.get(i).copied().unwrap_or(0);
        if id == 0 || layer.chunks.is_empty() {
            continue;
        }
        let mask_test = alpha.get(scene, layer.texture).map(|mask| {
            tests.push(Box::new(move |uv: Vec2| mask.sample(uv) < 0.5));
            tests.len() - 1
        });
        let (ax, ay) = (layer.axes[0], layer.axes[1]);
        let mut positions = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        for chunk in layer.chunks.iter() {
            if chunk.quads.is_empty() {
                continue;
            }
            let c0 = layer.origin + ax * chunk.min.x + ay * chunk.min.y;
            let c1 = layer.origin + ax * chunk.max.x + ay * chunk.max.y;
            let center = (c0 + c1) * 0.5;
            let radius = (c1 - c0).length() * 0.5 + 1e-3;
            if !in_view(center, radius) {
                continue;
            }
            for q in &chunk.quads {
                let base = positions.len() as u32;
                let p00 = layer.origin + ax * q.min.x + ay * q.min.y;
                let p10 = p00 + ax * q.size.x;
                let p11 = p10 + ay * q.size.y;
                let p01 = p00 + ay * q.size.y;
                positions.extend_from_slice(&[p00, p10, p11, p01]);
                let [u0, v0, u1, v1] = q.uv;
                // v runs top-to-bottom on tile textures: bottom corners use v1, top use v0.
                uvs.extend_from_slice(&[
                    Vec2::new(u0, v1),
                    Vec2::new(u1, v1),
                    Vec2::new(u1, v0),
                    Vec2::new(u0, v0),
                ]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        if !indices.is_empty() {
            items.push(Item {
                id,
                order: (layer.layer, i),
                positions,
                indices,
                layer: RasterLayer::Overlay,
                ground: mask_test.map(|k| (k, uvs)),
            });
        }
    }
}

/// The sprite meshes (a 2D skeleton's attachments) as drawn: their corners
/// posed by their skins, their texture's alpha cut, in the sprite order
/// after the sprites of their layer (`sprites` world sprites before them).
pub(super) fn append_sprite_meshes<'a>(
    scene: &RenderScene,
    sources: &IdSources,
    alpha: &mut AlphaCache,
    tests: &mut Vec<Box<CutTest<'a>>>,
    items: &mut Vec<Item>,
) {
    let sprites = scene.sprite.sprites.len();
    for (i, m) in scene.sprite.sprite_meshes.iter().enumerate() {
        let id = sources.sprite_meshes.get(i).copied().unwrap_or(0);
        if id == 0 || m.indices.is_empty() {
            continue;
        }
        let ground = m.texture.and_then(|t| alpha.get(scene, t)).map(|mask| {
            tests.push(Box::new(move |uv: Vec2| mask.sample(uv) < 0.5));
            let uvs = m.vertices.iter().map(|v| v.uv).collect();
            (tests.len() - 1, uvs)
        });
        items.push(Item {
            id,
            order: (m.layer, sprites + i),
            positions: (0..m.vertices.len()).map(|k| m.drawn_position(k)).collect(),
            indices: m.indices.clone(),
            layer: RasterLayer::Overlay,
            ground,
        });
    }
}

/// The 2D fluids (metaballs): each particle as the disc its kernel alone
/// lifts over the threshold (`metaballs.wgsl`: `(1 - d²)²`, so `d² <= 1 -
/// √threshold`), before the sprites of its layer. Neighbours' kernels add,
/// so the surface drawn is at least this.
pub(super) fn append_metaballs(
    scene: &RenderScene,
    sources: &IdSources,
    planes: &[Vec4; 6],
    items: &mut Vec<Item>,
) {
    const SIDES: u32 = 8;
    let ring: Vec<Vec2> = (0..SIDES)
        .map(|k| {
            let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            Vec2::new(a.cos(), a.sin())
        })
        .collect();
    for (i, f) in scene.sprite.metaballs.iter().enumerate() {
        let id = sources.metaballs.get(i).copied().unwrap_or(0);
        let reach = 1.0 - f.threshold.clamp(0.0, 1.0).sqrt();
        if id == 0 || reach <= 0.0 {
            continue;
        }
        let r = f.radius.max(1e-4) * reach.sqrt();
        let (mut positions, mut indices) = (Vec::new(), Vec::new());
        for p in f.particles.iter().filter(|p| p.is_finite()) {
            let c = p.extend(f.z);
            if planes.iter().any(|pl| pl.truncate().dot(c) + pl.w < -r) {
                continue;
            }
            let base = positions.len() as u32;
            positions.extend(ring.iter().map(|d| c + (*d * r).extend(0.0)));
            for k in 1..SIDES - 1 {
                indices.extend_from_slice(&[base, base + k, base + k + 1]);
            }
        }
        if !indices.is_empty() {
            items.push(Item {
                id,
                order: (f.layer, 0),
                positions,
                indices,
                layer: RasterLayer::Overlay,
                ground: None,
            });
        }
    }
}

/// CPU `og_cover::raster::Texels` implementation reading terrain height/hole/control data directly.
struct IdCoverTexels<'a> {
    field: Option<&'a crate::TerrainData>,
    terrain_idx: usize,
    heights: &'a IdHeights<'a>,
    layout: crate::TerrainLayout,
    laid: Option<&'a crate::LaidGround>,
}

impl og_cover::raster::Texels for IdCoverTexels<'_> {
    fn texel(&self, raster: u32, c: u32, r: u32) -> u32 {
        let own = |v: u32| v.checked_sub(self.layout.halo);
        match raster {
            0 => {
                // HEIGHT: a field's rasters begin at its halo's corner.
                let h = match self.field {
                    Some(d) => d.at(
                        i64::from(c) - i64::from(self.layout.halo),
                        i64::from(r) - i64::from(self.layout.halo),
                    ),
                    None => (self.heights)(self.terrain_idx, c, r).map_or(0.0, |(h, _)| h),
                };
                let laid =
                    (self.laid.zip(own(c).zip(own(r)))).and_then(|(l, (c, r))| l.sample(c, r));
                let h = laid.map_or(h, |[y, _]| h.max(y));
                og_cover::raster::height_of(h) as u32
            }
            1 => {
                // HOLE
                let is_hole = match self.field {
                    Some(d) => {
                        let lo = -self.layout.size * 0.5;
                        let cell = self.layout.cell();
                        let past = self.layout.halo as f32;
                        let xz = lo + (Vec2::new(c as f32, r as f32) + 0.5 - past) * cell;
                        d.hole(xz)
                    }
                    None => (self.heights)(self.terrain_idx, c, r).is_some_and(|(_, hole)| hole),
                };
                let laid = (self.laid.zip(own(c).zip(own(r)))).is_some_and(|(l, (c, r))| l.covers(c, r));
                if is_hole && !laid { 255 } else { 0 }
            }
            _ => {
                // Control layer weights: default full weight on layer 0 when unmapped.
                if raster == 2 { 255 } else { 0 }
            }
        }
    }
}

/// Appends scattered copies (`scene.world.scatters`) via CPU-identical `og_cover::grid::place`
/// (and cooked `instance_sets` when present).
#[allow(clippy::too_many_arguments)]
pub(super) fn append_scatters<'a>(
    scene: &RenderScene,
    sources: &IdSources,
    heights: &'a IdHeights<'a>,
    main: &Camera,
    planes: &[Vec4; 6],
    alpha: &mut AlphaCache,
    tests: &mut Vec<Box<CutTest<'a>>>,
    items: &mut Vec<Item>,
) {
    let in_view = |center: Vec3, radius: f32| {
        planes
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    };
    let max_copies_per_scatter: usize = 2048;

    for (i, sd) in scene.world.scatters.iter().enumerate() {
        let id = sources.scatters.get(i).copied().unwrap_or(0);
        if id == 0 {
            continue;
        }
        // Pick coarsest available LOD mesh (or base mesh) to keep CPU rasterization fast.
        let lod_mesh = sd
            .lods
            .iter()
            .rev()
            .flatten()
            .next()
            .map(|&(m, _)| m)
            .unwrap_or(sd.mesh);
        let mesh = scene.mesh(lod_mesh).or_else(|| scene.mesh(sd.mesh));
        let bounds = mesh
            .and_then(MeshData::bounds)
            .unwrap_or((Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.5, 0.5)));
        let center_local = (bounds.0 + bounds.1) * 0.5;
        let radius_local = (bounds.1 - bounds.0).length() * 0.5;
        let cut_idx = alpha.material_cut(scene, sd.material, tests);

        let mut emit_copy = |xform: Mat4| {
            let scale = xform.to_scale_rotation_translation().0.abs().max_element();
            if !in_view(xform.transform_point3(center_local), radius_local * scale) {
                return;
            }
            if let Some(data) = mesh {
                let positions: Vec<Vec3> = data
                    .vertices
                    .iter()
                    .map(|v| xform.transform_point3(Vec3::from(v.position)))
                    .collect();
                let ground = cut_idx.map(|k| {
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
            } else {
                let (positions, indices) = push_obb_box(xform, bounds.0, bounds.1);
                items.push(Item {
                    id,
                    order: (0, 0),
                    positions,
                    indices,
                    layer: RasterLayer::Opaque,
                    ground: None,
                });
            }
        };

        // 1. Cooked instance set scatter.
        if let Some(inst_ref) = sd.instances {
            if let Some(set) = scene.world.instance_sets.get(&inst_ref.set) {
                let mut emitted = 0usize;
                for inst in &set.instances {
                    if inst.kind != inst_ref.kind {
                        continue;
                    }
                    emit_copy(inst_ref.transform * inst.transform());
                    emitted += 1;
                    if emitted >= max_copies_per_scatter {
                        break;
                    }
                }
            }
            continue;
        }

        // 2. Terrain-placed scatter using CPU-identical `og_cover::grid::place`.
        let Some(terrain) = scene.world.terrains.get(sd.terrain).filter(|t| t.visible) else {
            continue;
        };
        let Some(layout) = scene.terrain_layout(terrain.terrain) else {
            continue;
        };
        let cover_ground = crate::fields::cover_ground::ground_of(
            &layout,
            &terrain.layers,
            og_cover::rules::Moisture::default(),
        );
        let texels = IdCoverTexels {
            field: scene.terrain(terrain.terrain),
            terrain_idx: sd.terrain,
            heights,
            layout,
            laid: terrain.laid.as_deref(),
        };
        let rasters = og_cover::raster::Rasters {
            table: &cover_ground.rasters,
            texels: &texels,
        };
        let rules = [sd.scatter.rule()];
        let reach = main.far.min(
            crate::VegetationBudget::of(scene.frame.quality.vegetation)
                .blade_reach
                .max(64.0),
        );
        let cam_local = terrain.transform.inverse().transform_point3(main.position);
        let half = layout.size * 0.5;
        let lo_local = Vec2::new(
            (cam_local.x - reach).max(-half.x),
            (cam_local.z - reach).max(-half.y),
        );
        let hi_local = Vec2::new(
            (cam_local.x + reach).min(half.x),
            (cam_local.z + reach).min(half.y),
        );
        if lo_local.x >= hi_local.x || lo_local.y >= hi_local.y {
            continue;
        }
        let frame = crate::fields::cover_ground::CoverFrame::of(&layout);
        let own = og_cover::grid::Area {
            lo: frame.units(lo_local),
            hi: frame.units(hi_local),
        };
        let margin = og_cover::grid::reach(&rules);
        let area = own.grown(margin.min(i32::MAX as u32) as i32);
        let Ok(copies) = og_cover::grid::place(&cover_ground.ground, &rules, &rasters, area, own)
        else {
            continue;
        };
        let field = scene.terrain(terrain.terrain);
        let scale_lo = sd.scatter.scale[0].min(sd.scatter.scale[1]).max(1e-3);
        let scale_hi = sd.scatter.scale[0].max(sd.scatter.scale[1]).max(scale_lo);
        for c in copies.into_iter().take(max_copies_per_scatter) {
            let xz = frame.metres([c.x, c.z]);
            let y = match field {
                Some(d) => d.height(xz),
                None => {
                    let s = ((xz + half) / layout.cell()).floor().max(Vec2::ZERO);
                    let col = (s.x as u32).min(layout.columns.saturating_sub(1));
                    let row = (s.y as u32).min(layout.rows.saturating_sub(1));
                    heights(sd.terrain, col, row).map_or(0.0, |(h, _)| h)
                }
            };
            let y = terrain.laid.as_ref().map_or(y, |l| l.height(xz, y));
            let t = (c.draw & 0xffff) as f32 / 65535.0;
            let s = scale_lo + (scale_hi - scale_lo) * t;
            let yaw = ((c.draw >> 16) as f32 / 65535.0) * std::f32::consts::TAU;
            let local = Mat4::from_scale_rotation_translation(
                Vec3::splat(s),
                glam::Quat::from_rotation_y(yaw),
                Vec3::new(xz.x, y - sd.scatter.sink, xz.y),
            );
            emit_copy(terrain.transform * local);
        }
    }
}

/// Appends crowds (`scene.objects.crowds`) using coarsest LOD mesh or oriented bounding proxy.
pub(super) fn append_crowds(
    scene: &RenderScene,
    sources: &IdSources,
    camera: &IdCamera,
    planes: &[Vec4; 6],
    items: &mut Vec<Item>,
) {
    let in_view = |center: Vec3, radius: f32| {
        planes
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    };
    for (i, crowd) in scene.objects.crowds.iter().enumerate() {
        let id = sources.crowds.get(i).copied().unwrap_or(0);
        if id == 0 || (crowd.layers & camera.layers) == 0 || crowd.members.is_empty() {
            continue;
        }
        // Derive local bounds from crowd's coarsest part mesh or its bounding sphere.
        let part_mesh = crowd
            .parts
            .first()
            .and_then(|p| p.levels.last().copied())
            .and_then(|h| scene.mesh(h));
        let (lo, hi) = part_mesh.and_then(MeshData::bounds).unwrap_or_else(|| {
            let r = crowd.radius.max(0.5);
            (
                crowd.center - Vec3::new(r * 0.5, r, r * 0.5),
                crowd.center + Vec3::new(r * 0.5, r, r * 0.5),
            )
        });
        let local_center = (lo + hi) * 0.5;
        let local_radius = (hi - lo).length() * 0.5;
        for m in &crowd.members {
            let scale = m
                .transform
                .to_scale_rotation_translation()
                .0
                .abs()
                .max_element();
            if !in_view(
                m.transform.transform_point3(local_center),
                local_radius * scale,
            ) {
                continue;
            }
            let (positions, indices) = push_obb_box(m.transform, lo, hi);
            items.push(Item {
                id,
                order: (0, 0),
                positions,
                indices,
                layer: RasterLayer::Opaque,
                ground: None,
            });
        }
    }
}

/// Appends water surfaces (`scene.world.water`) into `RasterLayer::Water`.
pub(super) fn append_water(
    scene: &RenderScene,
    sources: &IdSources,
    main: &Camera,
    items: &mut Vec<Item>,
) {
    for (i, body) in scene.world.water.iter().enumerate() {
        let id = sources.water.get(i).copied().unwrap_or(0);
        if id == 0 {
            continue;
        }
        match &body.form {
            crate::WaterForm::Lake(lake) => match &lake.outline {
                crate::LakeOutline::Rect(ext) => {
                    let hx = ext.x * 0.5;
                    let hz = ext.y * 0.5;
                    let pts = [
                        Vec3::new(-hx, 0.0, -hz),
                        Vec3::new(hx, 0.0, -hz),
                        Vec3::new(hx, 0.0, hz),
                        Vec3::new(-hx, 0.0, hz),
                    ]
                    .map(|p| body.transform.transform_point3(p));
                    items.push(Item {
                        id,
                        order: (0, 0),
                        positions: pts.to_vec(),
                        indices: vec![0, 1, 2, 0, 2, 3],
                        layer: RasterLayer::Water,
                        ground: None,
                    });
                }
                crate::LakeOutline::Mesh { mesh, .. } => {
                    if let Some(data) = scene.mesh(*mesh) {
                        items.push(Item {
                            id,
                            order: (0, 0),
                            positions: data
                                .vertices
                                .iter()
                                .map(|v| body.transform.transform_point3(Vec3::from(v.position)))
                                .collect(),
                            indices: data.indices.clone(),
                            layer: RasterLayer::Water,
                            ground: None,
                        });
                    }
                }
            },
            crate::WaterForm::Sea(sea) => {
                let (hx, hz) = if sea.endless {
                    let r = main.far.min(2048.0);
                    (r, r)
                } else {
                    (sea.size.x * 0.5, sea.size.y * 0.5)
                };
                let center = if sea.endless {
                    let local_cam = body.transform.inverse().transform_point3(main.position);
                    Vec3::new(local_cam.x, 0.0, local_cam.z)
                } else {
                    Vec3::ZERO
                };
                let pts = [
                    center + Vec3::new(-hx, 0.0, -hz),
                    center + Vec3::new(hx, 0.0, -hz),
                    center + Vec3::new(hx, 0.0, hz),
                    center + Vec3::new(-hx, 0.0, hz),
                ]
                .map(|p| body.transform.transform_point3(p));
                items.push(Item {
                    id,
                    order: (0, 0),
                    positions: pts.to_vec(),
                    indices: vec![0, 1, 2, 0, 2, 3],
                    layer: RasterLayer::Water,
                    ground: None,
                });
            }
            crate::WaterForm::River(river) => {
                let pts = river.course.points();
                let widths = river.course.widths();
                if pts.len() < 2 {
                    continue;
                }
                let mut positions = Vec::with_capacity(pts.len() * 2);
                let mut indices = Vec::with_capacity((pts.len() - 1) * 6);
                for (k, &p) in pts.iter().enumerate() {
                    let dir = if k + 1 < pts.len() {
                        pts[k + 1] - p
                    } else {
                        p - pts[k - 1]
                    };
                    let side = Vec3::new(-dir.z, 0.0, dir.x).normalize_or(Vec3::X);
                    let half_w = widths.get(k).copied().unwrap_or(2.0) * 0.5;
                    positions.push(p - side * half_w);
                    positions.push(p + side * half_w);
                    if k + 1 < pts.len() {
                        let b = (k * 2) as u32;
                        indices.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
                    }
                }
                items.push(Item {
                    id,
                    order: (0, 0),
                    positions,
                    indices,
                    layer: RasterLayer::Water,
                    ground: None,
                });
            }
        }
    }
}

/// Appends particle emitter billboard proxies (`scene.effects.particles`) into `RasterLayer::Overlay`
/// (depth-tested, never depth-writing so particles never falsely occlude solid entities).
pub(super) fn append_particles(
    scene: &RenderScene,
    sources: &IdSources,
    view: Mat4,
    planes: &[Vec4; 6],
    items: &mut Vec<Item>,
) {
    let right = view.row(0).truncate().normalize_or(Vec3::X);
    let up = view.row(1).truncate().normalize_or(Vec3::Y);
    let in_view = |center: Vec3, radius: f32| {
        planes
            .iter()
            .all(|p| p.truncate().dot(center) + p.w >= -radius)
    };
    for (i, ps) in scene.effects.particles.iter().enumerate() {
        let id = sources.particles.get(i).copied().unwrap_or(0);
        if id == 0 {
            continue;
        }
        let world_xform = ps.drawn_transform();
        let center = world_xform.transform_point3(Vec3::ZERO);
        let scale = world_xform
            .to_scale_rotation_translation()
            .0
            .abs()
            .max_element();
        let base_radius = scene.emitter(ps.emitter).map_or(0.5, |em| match em.shape {
            crate::EmitterShape::Point => 0.5,
            crate::EmitterShape::Sphere { radius, .. }
            | crate::EmitterShape::Points { radius }
            | crate::EmitterShape::Line { half: radius }
            | crate::EmitterShape::Cone { radius, .. }
            | crate::EmitterShape::Ring { radius, .. } => radius.max(0.25),
            crate::EmitterShape::Box { half_extents } => half_extents.length().max(0.25),
            crate::EmitterShape::Mesh { .. } | crate::EmitterShape::Spline { .. } => 1.0,
        });
        let r = (base_radius * scale).max(0.25);
        if !in_view(center, r) {
            continue;
        }
        let positions = vec![
            center - right * r - up * r,
            center + right * r - up * r,
            center + right * r + up * r,
            center - right * r + up * r,
        ];
        items.push(Item {
            id,
            order: (i32::MAX / 2, i),
            positions,
            indices: vec![0, 1, 2, 0, 2, 3],
            layer: RasterLayer::Overlay,
            ground: None,
        });
    }
}
