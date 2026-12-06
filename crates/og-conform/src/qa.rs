//! Stage 3 purely objective `AssetQaFacts` (RFC-05 §3.4.1).
//!
//! No taste judgements: every field reports deterministic geometric, photometric,
//! acoustic, or topological numbers.

use crate::Image;
use crate::model_ir::CookModelIr;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Standard humanoid core bone set checked when `RigExpectation::Humanoid` is requested.
pub const CORE_HUMANOID_BONES: &[&str] = &[
    "hips",
    "spine",
    "chest",
    "neck",
    "head",
    "left_upper_arm",
    "left_lower_arm",
    "left_hand",
    "right_upper_arm",
    "right_lower_arm",
    "right_hand",
    "left_upper_leg",
    "left_lower_leg",
    "left_foot",
    "right_upper_leg",
    "right_lower_leg",
    "right_foot",
];

/// Purely objective QA facts emitted by `og-conform` Stage 3.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AssetQaFacts {
    TextureMaterial {
        width: u32,
        height: u32,
        texels_per_meter: [f32; 2],
        seam_ratio_before: f32,
        seam_ratio_after: f32,
        luminance_p05: f32,
        luminance_p95: f32,
        alpha_coverage: f32,
    },
    Model3D {
        bounds_min: [f32; 3],
        bounds_max: [f32; 3],
        dimensions_m: [f32; 3],
        floor_offset_m: f32,
        triangles: u32,
        vertices: u32,
        submeshes: u32,
        non_manifold_edges: u32,
        degenerate_triangles: u32,
        uv_out_of_unit_ratio: f32,
        bone_count: u32,
        unnormalized_weight_vertices: u32,
        missing_humanoid_bones: Vec<String>,
        texture_bytes: u64,
    },
    Audio {
        duration_sec: f32,
        sample_rate: u32,
        channels: u16,
        integrated_lufs_before: f32,
        integrated_lufs_after: f32,
        peak_dbfs_after: f32,
        leading_silence_ms: f32,
        trailing_silence_ms: f32,
        loop_seam_delta_db: Option<f32>,
    },
    VfxFlipbook {
        frames: u32,
        frame_px: u32,
        max_border_alpha: f32,
        empty_frames: u32,
        loop_end_delta: Option<f32>,
    },
}

/// Computes purely objective `AssetQaFacts::Model3D` from a `CookModelIr`.
pub fn measure_model_qa(ir: &CookModelIr, check_humanoid: bool) -> AssetQaFacts {
    let (bounds_min, bounds_max) = ir.bounds();
    let dimensions_m = [
        (bounds_max[0] - bounds_min[0]).max(0.0),
        (bounds_max[1] - bounds_min[1]).max(0.0),
        (bounds_max[2] - bounds_min[2]).max(0.0),
    ];
    let floor_offset_m = bounds_min[1];

    let mut non_manifold_edges = 0u32;
    let mut degenerate_triangles = 0u32;
    let mut uv_total = 0u64;
    let mut uv_out = 0u64;
    let mut unnormalized_weight_vertices = 0u32;

    for prim in &ir.primitives {
        let mut edge_counts: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for tri in prim.indices.as_chunks::<3>().0 {
            let (a, b, c) = (tri[0], tri[1], tri[2]);
            if a == b || b == c || c == a {
                degenerate_triangles += 1;
                continue;
            }
            if let (Some(&pa), Some(&pb), Some(&pc)) = (
                prim.positions.get(a as usize),
                prim.positions.get(b as usize),
                prim.positions.get(c as usize),
            ) {
                let ab = glam::Vec3::from_array(pb) - glam::Vec3::from_array(pa);
                let ac = glam::Vec3::from_array(pc) - glam::Vec3::from_array(pa);
                if ab.cross(ac).length_squared() <= 1e-12 {
                    degenerate_triangles += 1;
                }
            }
            for (u, v) in [(a, b), (b, c), (c, a)] {
                let key = if u < v { (u, v) } else { (v, u) };
                *edge_counts.entry(key).or_default() += 1;
            }
        }
        non_manifold_edges += edge_counts.values().filter(|&&c| c > 2).count() as u32;

        for &uv in &prim.uvs {
            uv_total += 1;
            if uv[0] < -1e-4 || uv[0] > 1.0001 || uv[1] < -1e-4 || uv[1] > 1.0001 {
                uv_out += 1;
            }
        }

        for w in &prim.weights {
            let sum = w[0] + w[1] + w[2] + w[3];
            if (sum - 1.0).abs() > 1e-3 {
                unnormalized_weight_vertices += 1;
            }
        }
    }

    let uv_out_of_unit_ratio = if uv_total == 0 {
        0.0
    } else {
        (uv_out as f32) / (uv_total as f32)
    };

    let bone_count: u32 = ir.skins.iter().map(|s| s.joints.len() as u32).sum();
    let missing_humanoid_bones = if check_humanoid {
        let mut present = Vec::new();
        for skin in &ir.skins {
            for name in &skin.joint_names {
                present.push(canonical_bone_name(name));
            }
            for &node_idx in &skin.joints {
                if let Some(node) = ir.nodes.get(node_idx as usize) {
                    present.push(canonical_bone_name(&node.name));
                }
            }
        }
        CORE_HUMANOID_BONES
            .iter()
            .filter(|&&req| !present.iter().any(|p| p == req))
            .map(|&s| s.to_string())
            .collect()
    } else {
        Vec::new()
    };

    AssetQaFacts::Model3D {
        bounds_min,
        bounds_max,
        dimensions_m,
        floor_offset_m,
        triangles: ir.triangle_count(),
        vertices: ir.vertex_count(),
        submeshes: ir.primitives.len() as u32,
        non_manifold_edges,
        degenerate_triangles,
        uv_out_of_unit_ratio,
        bone_count,
        unnormalized_weight_vertices,
        missing_humanoid_bones,
        texture_bytes: ir.texture_bytes(),
    }
}

/// Computes purely objective `AssetQaFacts::TextureMaterial` from before/after images.
pub fn measure_texture_qa(before: &Image, after: &Image, meters: [f32; 2]) -> AssetQaFacts {
    let seam_before = border_seam_ratio(before);
    let seam_after = border_seam_ratio(after);
    let (p05, p95, alpha_cov) = luminance_and_alpha_stats(after);
    let tpm_x = if meters[0] > 0.0 {
        after.width as f32 / meters[0]
    } else {
        0.0
    };
    let tpm_y = if meters[1] > 0.0 {
        after.height as f32 / meters[1]
    } else {
        0.0
    };
    AssetQaFacts::TextureMaterial {
        width: after.width,
        height: after.height,
        texels_per_meter: [tpm_x, tpm_y],
        seam_ratio_before: seam_before,
        seam_ratio_after: seam_after,
        luminance_p05: p05,
        luminance_p95: p95,
        alpha_coverage: alpha_cov,
    }
}

fn border_seam_ratio(img: &Image) -> f32 {
    let (w, h) = (img.width as usize, img.height as usize);
    if w < 2 || h < 2 || img.rgba.len() < w * h * 4 {
        return 0.0;
    }
    let diff = |a: usize, b: usize| -> f32 {
        let mut s = 0.0f32;
        for c in 0..3 {
            s += (img.rgba[a * 4 + c] as f32 - img.rgba[b * 4 + c] as f32).abs() / 255.0;
        }
        s / 3.0
    };
    let mut border_sum = 0.0f32;
    let mut border_n = 0usize;
    for y in 0..h {
        border_sum += diff(y * w, y * w + (w - 1));
        border_n += 1;
    }
    for x in 0..w {
        border_sum += diff(x, (h - 1) * w + x);
        border_n += 1;
    }
    let mut inner_sum = 0.0f32;
    let mut inner_n = 0usize;
    for y in 0..h {
        for x in 0..(w - 1) {
            inner_sum += diff(y * w + x, y * w + x + 1);
            inner_n += 1;
        }
    }
    let border_mean = border_sum / border_n.max(1) as f32;
    let inner_mean = (inner_sum / inner_n.max(1) as f32).max(1e-4);
    border_mean / inner_mean
}

fn luminance_and_alpha_stats(img: &Image) -> (f32, f32, f32) {
    let n = (img.width as usize).saturating_mul(img.height as usize);
    if n == 0 || img.rgba.len() < n * 4 {
        return (0.0, 0.0, 0.0);
    }
    let mut lumas = Vec::with_capacity(n);
    let mut alpha_hits = 0usize;
    for px in img.rgba.as_chunks::<4>().0.iter().take(n) {
        let l = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32) / 255.0;
        lumas.push(l);
        if px[3] >= 128 {
            alpha_hits += 1;
        }
    }
    lumas.sort_by(|a, b| a.total_cmp(b));
    let p05 = lumas[(n * 5 / 100).min(n - 1)];
    let p95 = lumas[(n * 95 / 100).min(n - 1)];
    (p05, p95, alpha_hits as f32 / n as f32)
}

fn canonical_bone_name(raw: &str) -> String {
    let lower = raw
        .trim()
        .to_ascii_lowercase()
        .replace(['-', '.', ' '], "_");
    let stripped = lower
        .strip_prefix("mixamorig:")
        .or_else(|| lower.strip_prefix("mixamorig_"))
        .or_else(|| lower.strip_prefix("bone_"))
        .unwrap_or(&lower);
    stripped.to_string()
}
