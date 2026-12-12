//! Emissive triangle importance sampling (Walker alias table) + Veach power
//! heuristic MIS for firefly-free interior light baking.

use crate::scene::Scene;
use crate::sky::luminance;
use glam::{Vec2, Vec3};

/// One emissive triangle entry in [`EmissiveLightTable`].
#[derive(Clone, Copy, Debug)]
pub struct EmissiveTri {
    pub triangle: u32,
    pub positions: [Vec3; 3],
    pub normal: Vec3,
    pub area: f32,
    pub emissive: Vec3,
    pub double_sided: bool,
    /// Discrete probability of choosing this triangle from the alias table.
    pub pdf_select: f32,
}

/// A sampled point on an emissive triangle.
#[derive(Clone, Copy, Debug)]
pub struct EmissiveSample {
    pub triangle: u32,
    pub position: Vec3,
    pub normal: Vec3,
    pub emissive: Vec3,
    pub double_sided: bool,
    /// Area-measure PDF (`pdf_select / area`).
    pub pdf_area: f32,
}

/// Deterministic Walker Alias Table over all emissive triangles in a scene,
/// weighted by `area * luminance(emissive)`.
#[derive(Clone, Debug, Default)]
pub struct EmissiveLightTable {
    entries: Vec<EmissiveTri>,
    prob: Vec<f32>,
    alias: Vec<u32>,
    /// Flat lookup from scene triangle index -> index into `entries` (`u32::MAX` if none).
    tri_to_entry: Vec<u32>,
    total_power: f32,
}

impl EmissiveLightTable {
    /// Builds a deterministic Walker alias table from `scene`'s emissive meshes.
    pub fn build(scene: &Scene, triangles: &[(u32, [u32; 3])]) -> Self {
        let mut entries = Vec::new();
        let mut weights = Vec::new();
        let mut tri_to_entry = vec![u32::MAX; triangles.len()];
        let mut total_power = 0.0f32;

        for (tri_idx, &(mi, [a, b, c])) in triangles.iter().enumerate() {
            let m = &scene.meshes[mi as usize];
            if scene.materials.is_empty() {
                continue;
            }
            let mat = &scene.materials[m.material.min(scene.materials.len() - 1)];
            if mat.emissive.max_element() <= 0.0 {
                continue;
            }
            // If an emissive map is attached, sample its centre UV as a proxy
            // weight so textured emissives still participate in NEE.
            let em_scale = mat
                .emissive_map
                .and_then(|img_i| scene.images.get(img_i))
                .map_or(Vec3::ONE, |img| {
                    let uvs = m.emissive_uvs();
                    let uv = if uvs.len() == m.positions.len() {
                        (uvs[a as usize] + uvs[b as usize] + uvs[c as usize]) / 3.0
                    } else {
                        Vec2::ZERO
                    };
                    let s = img.sample(uv);
                    Vec3::new(s[0], s[1], s[2])
                });
            let emissive = (mat.emissive * em_scale).max(Vec3::ZERO);
            let lum = luminance(emissive);
            if lum <= 1e-6 {
                continue;
            }
            let p = [
                m.positions[a as usize],
                m.positions[b as usize],
                m.positions[c as usize],
            ];
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let twice_area = cross.length();
            let area = 0.5 * twice_area;
            if area <= 1e-8 {
                continue;
            }
            let normal = cross / twice_area;
            let power = area * lum * if mat.double_sided { 2.0 } else { 1.0 };
            let entry_idx = entries.len() as u32;
            tri_to_entry[tri_idx] = entry_idx;
            entries.push(EmissiveTri {
                triangle: tri_idx as u32,
                positions: p,
                normal,
                area,
                emissive,
                double_sided: mat.double_sided,
                pdf_select: 0.0,
            });
            weights.push(power);
            total_power += power;
        }

        let n = entries.len();
        if n == 0 || total_power <= 0.0 {
            return Self::default();
        }

        // Normalize selection PDFs and build Walker alias table (Vose's algorithm).
        let inv_total = 1.0 / total_power;
        let mut scaled = vec![0.0f32; n];
        let mut small = Vec::with_capacity(n);
        let mut large = Vec::with_capacity(n);

        for i in 0..n {
            entries[i].pdf_select = weights[i] * inv_total;
            let s = entries[i].pdf_select * n as f32;
            scaled[i] = s;
            if s < 1.0 {
                small.push(i);
            } else {
                large.push(i);
            }
        }

        let mut prob = vec![1.0f32; n];
        let mut alias = vec![0u32; n];

        while let (Some(l), Some(g)) = (small.pop(), large.pop()) {
            prob[l] = scaled[l];
            alias[l] = g as u32;
            scaled[g] = (scaled[g] + scaled[l]) - 1.0;
            if scaled[g] < 1.0 {
                small.push(g);
            } else {
                large.push(g);
            }
        }
        while let Some(g) = large.pop() {
            prob[g] = 1.0;
            alias[g] = g as u32;
        }
        while let Some(l) = small.pop() {
            prob[l] = 1.0;
            alias[l] = l as u32;
        }

        Self {
            entries,
            prob,
            alias,
            tri_to_entry,
            total_power,
        }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[inline]
    pub fn total_power(&self) -> f32 {
        self.total_power
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn entries(&self) -> &[EmissiveTri] {
        &self.entries
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn prob(&self) -> &[f32] {
        &self.prob
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn alias(&self) -> &[u32] {
        &self.alias
    }

    /// Samples one point uniformly on a triangle selected proportionally to
    /// `area * luminance(emissive)` in O(1) via the Walker alias table.
    pub fn sample(&self, u_select: f32, u_tri: Vec2) -> Option<EmissiveSample> {
        let n = self.entries.len();
        if n == 0 {
            return None;
        }
        let scaled = (u_select.clamp(0.0, 0.999_999)) * n as f32;
        let col = (scaled as usize).min(n - 1);
        let frac = scaled - col as f32;
        let idx = if frac < self.prob[col] {
            col
        } else {
            self.alias[col] as usize
        };
        let e = &self.entries[idx];

        // Uniform triangle barycentric mapping.
        let su = u_tri.x.clamp(0.0, 1.0).sqrt();
        let b0 = 1.0 - su;
        let b1 = su * u_tri.y.clamp(0.0, 1.0);
        let b2 = 1.0 - b0 - b1;
        let position = e.positions[0] * b0 + e.positions[1] * b1 + e.positions[2] * b2;

        Some(EmissiveSample {
            triangle: e.triangle,
            position,
            normal: e.normal,
            emissive: e.emissive,
            double_sided: e.double_sided,
            pdf_area: e.pdf_select / e.area,
        })
    }

    /// O(1) area-measure PDF for hitting scene `triangle` via BSDF sampling
    /// (returns `0.0` if the triangle is not in the emissive table).
    #[inline]
    pub fn pdf_area(&self, triangle: u32) -> f32 {
        let Some(&entry_idx) = self.tri_to_entry.get(triangle as usize) else {
            return 0.0;
        };
        if entry_idx == u32::MAX {
            return 0.0;
        }
        let e = &self.entries[entry_idx as usize];
        e.pdf_select / e.area
    }
}

/// Veach power heuristic (`beta = 2`): `p_a^2 / (p_a^2 + p_b^2)`.
#[inline]
pub fn power_heuristic(pdf_a: f32, pdf_b: f32) -> f32 {
    let a = pdf_a.max(0.0);
    let b = pdf_b.max(0.0);
    let a2 = a * a;
    let b2 = b * b;
    let denom = a2 + b2;
    if denom <= 0.0 || !denom.is_finite() {
        0.0
    } else {
        a2 / denom
    }
}
