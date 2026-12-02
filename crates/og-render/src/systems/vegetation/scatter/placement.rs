use super::*;

/// The placement's hash (scatter_place.wgsl draws from the same one).
use og_core::hash::{lowbias32 as hash, unit24 as unit};
use og_worldgen::place::skewed;

/// The hash a scatter's `seed` places its cells and clusters by.
pub(crate) fn seed_hash(seed: u32) -> u32 {
    hash(seed ^ 0x9e37_79b9)
}

/// How far (world metres) the layer's edge is moved about where its
/// weights put it, and the size of the patches that move it
/// (scatter_place.wgsl `PLACE_EDGE_REACH`, `PLACE_EDGE_PATCH`).
const EDGE_REACH: f32 = 1.5;
const EDGE_PATCH: f32 = 4.0;
/// Half the band of the cluster noise over which a cluster's copies thin
/// out about its threshold (scatter_place.wgsl `PLACE_CLUSTER_BAND`).
const CLUSTER_BAND: f32 = 0.1;
/// A copy's size where its layer's presence is 0 (scatter_place.wgsl
/// `PLACE_EDGE_SMALLEST`), as a share of its own.
const EDGE_SMALLEST: f32 = 0.45;

/// Where a copy at `p` (world metres from the terrain's origin, along x
/// and z) reads its layer's weights, relative to it: moved by a smooth
/// noise of [`EDGE_PATCH`] patches up to about [`EDGE_REACH`] (in world
/// metres), so the edge where the layer gives way wanders in tongues and
/// strays instead of following the weights' contour (scatter_place.wgsl
/// `place_edge_warp`).
fn edge_warp(seed: u32, p: Vec2) -> Vec2 {
    let at = p / EDGE_PATCH;
    let n = Vec2::new(
        og_core::noise::value_fbm2(seed ^ 0x2545_f491, at),
        og_core::noise::value_fbm2(seed ^ 0x7f4a_7c15, at),
    );
    (n - 0.5) * 3.0 * EDGE_REACH
}

/// How far (world metres) a copy reads its layer's presence to either side
/// of where it stands, at most (scatter_place.wgsl `PLACE_EDGE_SPREAD`).
const EDGE_SPREAD: f32 = 1.25;

/// The offset of a copy (its cell's hash `h0`) to the two points it reads
/// its layer's presence at, `p` plus and minus it: a direction and a
/// distance up to [`EDGE_SPREAD`] (world metres) of its own, spread evenly
/// over the disc. Their mean is the presence blurred over that disc,
/// whatever the control map's own sharpness: a layer's plants thin out
/// and shrink over the couple of metres either side of its edge, the
/// outermost strays past it (scatter_place.wgsl `place_edge_spread`).
fn edge_spread(h0: u32) -> Vec2 {
    let turn = unit(hash(h0 ^ 11)) * std::f32::consts::TAU;
    let reach = EDGE_SPREAD * unit(hash(h0 ^ 12)).sqrt();
    Vec2::new(turn.cos(), turn.sin()) * reach
}

/// How much layer `layer` holds the ground under weights `w` (summing to
/// 1): by its lead over the strongest other layer, 0 from 0.45 behind it,
/// 1 from 0.25 ahead, smooth between; where two stand level, 0.62. A copy
/// grows with that chance and at [`edge_size`] of its size, so a layer's
/// plants thin and shrink across its edge, a few straying past where its
/// texture gives way, and none grows on a layer that a trace of it
/// underlies (scatter_place.wgsl `place_presence`).
fn layer_presence(w: &[f32; MAX_TERRAIN_LAYERS], layer: usize) -> f32 {
    let other = w
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != layer)
        .fold(0.0f32, |m, (_, &x)| m.max(x));
    smoothstep(-0.45, 0.25, w[layer] - other)
}

/// A copy's size, as a share of its own, where its layer's presence times
/// its cluster's is `edge` (scatter_place.wgsl `place_edge_size`).
fn edge_size(edge: f32) -> f32 {
    EDGE_SMALLEST + (1.0 - EDGE_SMALLEST) * edge
}

impl Terrain {
    /// The copy of cell (`x`, `z`) of `s`'s grid under every rule: its
    /// own ([`Self::copy_at`]), then clear of the water by `avoid_water`,
    /// outside every clearing (`ctx.clearings`), and of the copies of the scatters placed `before` it by the larger
    /// footprint. `Some(None)` where none grows, `None` where the ground is
    /// not resident yet.
    pub(super) fn copy_ruled(
        &self,
        g: &dyn Ground,
        s: &TerrainScatter,
        before: &[TerrainScatter],
        ctx: &ScatterContext,
        x: u32,
        z: u32,
    ) -> Option<Option<(u32, Mat4, Vec2)>> {
        let Some(copy) = self.copy_at(g, s, x, z)? else {
            return Some(None);
        };
        let at = copy.1.w_axis.truncate();
        if ctx.clearings.iter().any(|c| ScatterClearing::holds(c, at)) {
            return Some(None);
        }
        if s.avoid_water > 0.0 {
            for (to_local, half) in &ctx.water {
                let l = to_local.transform_point3(at);
                if l.x.abs() <= half.x && l.z.abs() <= half.y && l.y < s.avoid_water {
                    return Some(None);
                }
            }
            for river in &ctx.water_rivers {
                if river
                    .at(Vec2::new(at.x, at.z))
                    .is_some_and(|rp| at.y < rp.level + s.avoid_water)
                {
                    return Some(None);
                }
            }
            for mesh in &ctx.water_meshes {
                if mesh
                    .level(at.x, at.z)
                    .is_some_and(|y| at.y < y + s.avoid_water)
                {
                    return Some(None);
                }
            }
        }
        let along = horizontal_scale(self.transform).max(1e-6);
        let p = copy.2;
        let size = g.size();
        for (i, b) in before.iter().enumerate() {
            let reach = s.footprint.max(b.footprint) / along;
            if reach <= 0.0 {
                continue;
            }
            let cell = b.cell();
            let cells = (size / cell).ceil();
            let lo = ((p - reach + size * 0.5) / cell).floor().max(Vec2::ZERO);
            let hi = ((p + reach + size * 0.5) / cell).floor().min(cells - 1.0);
            for bz in lo.y as u32..=hi.y.max(0.0) as u32 {
                for bx in lo.x as u32..=hi.x.max(0.0) as u32 {
                    if let Some((_, _, q)) = self.copy_ruled(g, b, &before[..i], ctx, bx, bz)?
                        && (q - p).length() < reach
                    {
                        return Some(None);
                    }
                }
            }
        }
        Some(Some(copy))
    }

    /// The copy of cell (`x`, `z`) of `s`'s grid by its own rules (layer,
    /// slope, altitude, holes, clusters): `Some(None)` where none grows,
    /// `None` where the ground is not resident yet.
    fn copy_at(
        &self,
        g: &dyn Ground,
        s: &TerrainScatter,
        x: u32,
        z: u32,
    ) -> Option<Option<(u32, Mat4, Vec2)>> {
        let cell = s.cell();
        let size = g.size();
        let half = size * 0.5;
        let cells_x = (size.x / cell).ceil() as u32;
        let key = z.wrapping_mul(cells_x).wrapping_add(x);
        let seed = seed_hash(s.seed);
        let h0 = hash(key ^ seed);
        let (h1, h2, h3, h4) = (hash(h0), hash(h0 ^ 1), hash(h0 ^ 2), hash(h0 ^ 3));
        let p = Vec2::new(x as f32 + unit(h1), z as f32 + unit(h2)) * cell - half;
        if p.x > half.x || p.y > half.y {
            return Some(None);
        }
        let along = horizontal_scale(self.transform).max(1e-6);
        let presence = match s.any_layer {
            true => 1.0,
            false => {
                // Read on either side of the copy's own spread, about where
                // the warp moves the edge.
                let warp = edge_warp(seed, p * along) / along;
                let spread = edge_spread(h0) / along;
                let mut sum = 0.0;
                for o in [spread, -spread] {
                    let q = (p + warp + o).clamp(-half, half);
                    sum += layer_presence(&self.weights_on(g, q)?, s.layer as usize);
                }
                0.5 * sum
            }
        };
        if unit(h3) >= presence || g.hole(p)? {
            return Some(None);
        }
        let mut edge = presence;
        if s.noise_threshold > 0.0 {
            // Patches in the world's metres; a band dithered by the copy's
            // own value, so a cluster's edge thins out (and its copies
            // shrink, as at a layer's edge).
            let n = og_core::noise::value_fbm2(seed, p * along / s.noise_scale.max(1e-3));
            let cluster = smoothstep(
                s.noise_threshold - CLUSTER_BAND,
                s.noise_threshold + CLUSTER_BAND,
                n,
            );
            if unit(hash(h0 ^ 5)) >= cluster {
                return Some(None);
            }
            edge *= cluster;
        }
        let model = self.transform;
        let n3 = Mat3::from_mat4(model).inverse().transpose();
        let size = (s.scale[0] + (s.scale[1] - s.scale[0]) * skewed(unit(h4), s.scale_skew))
            * edge_size(edge);
        let normal = (n3 * g.normal(p)?).normalize_or(Vec3::Y);
        let up = Vec3::Y
            .lerp(normal, s.align.clamp(0.0, 1.0))
            .normalize_or(Vec3::Y);
        let turn = glam::Quat::from_rotation_y(unit(hash(h0 ^ 4)) * std::f32::consts::TAU);
        let mut rotation = glam::Quat::from_rotation_arc(Vec3::Y, up) * turn;
        let jitter = |k: u32| 1.0 + s.jitter * (unit(hash(h0 ^ k)) * 2.0 - 1.0);
        let scale = Vec3::new(jitter(6), jitter(7), jitter(8)) * size;
        if s.tilt > 0.0 {
            let bearing = unit(hash(h0 ^ 9)) * std::f32::consts::TAU;
            let axis = Vec3::new(bearing.cos(), 0.0, bearing.sin());
            rotation = glam::Quat::from_axis_angle(axis, s.tilt * unit(hash(h0 ^ 10))) * rotation;
        }
        let ground = g.normal(p)?;
        let gradient = (ground.x * ground.x + ground.z * ground.z).sqrt() / ground.y.max(1e-3);
        let y = g.height(p)? - s.sink * scale.y * (1.0 + gradient);
        let at = model.transform_point3(Vec3::new(p.x, y, p.y));
        Some(Some((
            key,
            Mat4::from_scale_rotation_translation(scale, rotation, at),
            p,
        )))
    }

    /// Places `s`'s copies for a camera at `camera` on the CPU: each a cell
    /// key (stable while the cell is in range) and its local-to-world
    /// transform, at full size within `distance` of the camera along x and
    /// z (the renderer fades the outer `fade` of it), at most
    /// [`MAX_SCATTER_INSTANCES`], nearest rows first. `data` is this
    /// terrain's data.
    pub fn scatter(
        &self,
        data: &TerrainData,
        s: &TerrainScatter,
        camera: Vec3,
    ) -> Vec<(u32, Mat4)> {
        self.scatter_among(data, s, &ScatterContext::default(), camera)
    }

    /// [`Self::scatter`] with the scatters placed before `s` and the
    /// water (`ctx`): the copies the renderer draws for it in that scene.
    pub fn scatter_among(
        &self,
        data: &TerrainData,
        s: &TerrainScatter,
        ctx: &ScatterContext,
        camera: Vec3,
    ) -> Vec<(u32, Mat4)> {
        let mut out = Vec::new();
        if !s.usable(self.layers.len()) {
            return out;
        }
        let cell = s.cell();
        let half = data.size * 0.5;
        // Placed in the terrain's own space; distances are the world's.
        let along = horizontal_scale(self.transform);
        let local_camera = self.transform.inverse().transform_point3(camera);
        let eye = Vec2::new(local_camera.x, local_camera.z);
        let reach = s.distance / along;
        let cells = (data.size / cell).ceil();
        let lo = ((eye - reach + half) / cell).floor().max(Vec2::ZERO);
        let hi = ((eye + reach + half) / cell).ceil().min(cells);
        if lo.x >= hi.x || lo.y >= hi.y {
            return out;
        }
        let (x0, x1, z0, z1) = (lo.x as u32, hi.x as u32, lo.y as u32, hi.y as u32);
        // Rows outwards from the camera's, so the cap drops the farthest.
        let centre =
            (((eye.y + half.y) / cell).floor() as i64).clamp(z0 as i64, z1 as i64 - 1) as u32;
        let rows = (0..(z1 - z0)).map(|k| {
            let step = (k as i64 + 1) / 2;
            if k % 2 == 0 {
                centre as i64 + step
            } else {
                centre as i64 - step
            }
        });
        for z in rows
            .filter(|&z| z >= z0 as i64 && z < z1 as i64)
            .map(|z| z as u32)
        {
            for x in x0..x1 {
                if let Some(Some((key, m, p))) = self.copy_ruled(data, s, &ctx.before, ctx, x, z)
                    && (p - eye).length() <= reach
                {
                    out.push((key, m));
                    if out.len() >= MAX_SCATTER_INSTANCES {
                        return out;
                    }
                }
            }
        }
        out
    }
}
