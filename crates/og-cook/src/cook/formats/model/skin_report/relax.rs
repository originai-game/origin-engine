//! Local Jacobi relaxation on position-welded adjacency. Ordered groups,
//! neighbours and joint tie breaks make the same input produce the same weights.

use super::{Pose, Vec3, deform, stretch_threshold, stretched};
use std::collections::{BTreeMap, BTreeSet};

// Trace each free hem along welded edges, not the model's X axis: a pleat
// can cross the midline. Leave continuous skirts and healthy islands alone.
pub(super) fn separate_cuffs(
    positions: &[Vec3],
    indices: &[u32],
    binding: &super::Binding,
    legs: [(usize, Vec3, Vec3); 2],
    joints: &[[u16; 4]],
    weights: &mut [[f32; 4]],
) {
    let [(_, l, a), (_, r, b)] = legs;
    let shin = ((a - l) + (b - r)) * 0.5;
    if shin.length_squared() < 1e-8 {
        return;
    }
    let bind = binding.poses[0].bind;
    let depth = |i: usize| {
        (bind.transform_point3(positions[i]) - (l + r) * 0.5).dot(shin) / shin.length_squared()
    };
    let mut links = vec![Vec::new(); positions.len()];
    let mut seam = BTreeMap::new();
    for (i, &p) in positions.iter().enumerate() {
        if depth(i) < 0.25 {
            continue;
        }
        let key = bind
            .transform_point3(p)
            .to_array()
            .map(|x| (f64::from(x) * 1e5).round() as i64);
        if let Some(j) = seam.insert(key, i) {
            links[i].push(j);
            links[j].push(i);
        }
    }
    for tri in indices.as_chunks::<3>().0 {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (i, j) = (tri[i] as usize, tri[j] as usize);
            if depth(i) >= 0.25 && depth(j) >= 0.25 {
                links[i].push(j);
                links[j].push(i);
            }
        }
    }
    let mut seen = vec![false; positions.len()];
    let damaged: BTreeSet<_> = binding
        .poses
        .iter()
        .flat_map(|pose| stretched(positions, indices, joints, weights, pose))
        .flat_map(|(t, _, _)| &indices[t * 3..t * 3 + 3])
        .copied()
        .collect();
    for i in damaged {
        let i = i as usize;
        if seen[i] || links[i].is_empty() {
            continue;
        }
        let mut island = vec![i];
        seen[i] = true;
        let mut at = 0;
        let mut mass = [0.; 2];
        while at < island.len() {
            let v = island[at];
            for (&j, &w) in joints[v].iter().zip(&weights[v]) {
                if let Some(side) = legs
                    .iter()
                    .position(|leg| binding.region[j as usize] == Some(leg.0))
                {
                    mass[side] += w;
                }
            }
            for &n in &links[v] {
                if !std::mem::replace(&mut seen[n], true) {
                    island.push(n);
                }
            }
            at += 1;
        }
        let side = usize::from(mass[1] > mass[0]);
        if mass[side] < 0.8 * island.len() as f32 {
            continue;
        }
        for v in island {
            let mut row = weights[v];
            let fade = ((depth(v) - 0.25) * 4.).clamp(0., 1.);
            for (&j, w) in joints[v].iter().zip(&mut row) {
                if binding.region[j as usize] == Some(legs[1 - side].0) {
                    *w *= 1. - fade;
                }
            }
            let sum = row.iter().sum::<f32>();
            if sum > 0. && row != weights[v] {
                weights[v] = row.map(|w| w / sum);
            }
        }
    }
}

pub(super) fn relax(
    positions: &[Vec3],
    indices: &[u32],
    palettes: &[&Pose],
    joints: &mut [[u16; 4]],
    weights: &mut [[f32; 4]],
) {
    let bad = |js: &[[u16; 4]], ws: &[[f32; 4]]| -> Vec<Vec<usize>> {
        palettes
            .iter()
            .map(|p| {
                stretched(positions, indices, js, ws, p)
                    .into_iter()
                    .map(|e| e.0)
                    .collect()
            })
            .collect()
    };
    let mut found = bad(joints, weights);
    if found.iter().all(Vec::is_empty) {
        return;
    }
    let mut best = (joints.to_vec(), weights.to_vec());
    let mut best_counts: Vec<_> = found.iter().map(Vec::len).collect();
    // Five decimal places matches the source-position seam weld used by the
    // authoring repair; do not weld by normals or UVs (those split seams).
    let mut groups = BTreeMap::new();
    let weld: Vec<_> = positions
        .iter()
        .map(|p| {
            let key = palettes[0]
                .bind
                .transform_point3(*p)
                .to_array()
                .map(|v| (f64::from(v) * 100_000.0).round() as i64);
            let next = groups.len();
            *groups.entry(key).or_insert(next)
        })
        .collect();
    let mut near = vec![BTreeSet::new(); groups.len()];
    for t in indices.as_chunks::<3>().0 {
        let ids = t.map(|v| weld[v as usize]);
        for a in ids {
            for b in ids {
                if a != b {
                    near[a].insert(b);
                }
            }
        }
    }
    // Averaging cannot introduce a joint absent from the source. This also
    // keeps zero-weight slots valid for bindings with no topology probes.
    let count = joints
        .iter()
        .flatten()
        .copied()
        .max()
        .map_or(0, |j| j as usize + 1);
    let mut dense = vec![vec![0.0f32; count]; groups.len()];
    let mut counts = vec![0; groups.len()];
    for ((&g, js), ws) in weld.iter().zip(joints.iter()).zip(weights.iter()) {
        counts[g] += 1;
        for (&j, &w) in js.iter().zip(ws) {
            dense[g][j as usize] += w;
        }
    }
    for (row, n) in dense.iter_mut().zip(counts) {
        for w in row {
            *w /= n as f32;
        }
    }
    let mut touched = BTreeSet::new();
    let mut next = Vec::new();
    for pass in 0..12 {
        if found.iter().all(Vec::is_empty) {
            break;
        }
        let mut region: BTreeSet<_> = found
            .iter()
            .flatten()
            .flat_map(|&id| {
                indices[id * 3..id * 3 + 3]
                    .iter()
                    .map(|&v| weld[v as usize])
            })
            .collect();
        for _ in 0..1 + pass {
            let neighbours: Vec<_> = region
                .iter()
                .flat_map(|&g| near[g].iter().copied())
                .collect();
            region.extend(neighbours);
        }
        // Try a light correction before spreading weights across a joint.
        // Jacobi needs a second buffer only for the affected neighbourhood.
        next.resize_with(region.len(), || vec![0.0; count]);
        for _ in 0..if pass == 0 { 1 } else { 16 } {
            for (&g, row) in region.iter().zip(&mut next) {
                if near[g].is_empty() {
                    row.copy_from_slice(&dense[g]);
                    continue;
                }
                for (j, weight) in row.iter_mut().enumerate() {
                    let mean =
                        near[g].iter().map(|&n| dense[n][j]).sum::<f32>() / near[g].len() as f32;
                    *weight = 0.5 * dense[g][j] + 0.5 * mean;
                }
            }
            for (&g, row) in region.iter().zip(&mut next) {
                std::mem::swap(&mut dense[g], row);
            }
        }
        touched.extend(region);
        let mut packed = BTreeMap::new();
        for &g in &touched {
            let mut top: Vec<_> = (0..count).collect();
            top.sort_by(|&a, &b| dense[g][b].total_cmp(&dense[g][a]).then(a.cmp(&b)));
            let mut js = [0; 4];
            let mut ws = [0.0; 4];
            for (slot, &j) in top.iter().take(4).enumerate() {
                js[slot] = j as u16;
                ws[slot] = dense[g][j];
            }
            let sum: f32 = ws.iter().sum();
            if sum > 0.0 {
                for w in &mut ws {
                    *w /= sum;
                }
            }
            // Continue from what the four-slot vertex stream actually
            // retained. A discarded fifth influence can otherwise keep
            // resurfacing on alternating sides of a seam.
            dense[g].fill(0.);
            for (&j, &w) in js.iter().zip(&ws) {
                dense[g][j as usize] += w;
            }
            packed.insert(g, (js, ws));
        }
        for ((&g, js), ws) in weld.iter().zip(joints.iter_mut()).zip(weights.iter_mut()) {
            if let Some(&(j, w)) = packed.get(&g) {
                *js = j;
                *ws = w;
            }
        }
        found = bad(joints, weights);
        // Exploration may temporarily spread stretch across the boundary of
        // the relaxed region. Never publish a pass that worsens any probe.
        if found
            .iter()
            .zip(&best_counts)
            .all(|(ids, &n)| ids.len() <= n)
            && found
                .iter()
                .zip(&best_counts)
                .any(|(ids, &n)| ids.len() < n)
        {
            best = (joints.to_vec(), weights.to_vec());
            best_counts = found.iter().map(Vec::len).collect();
        }
    }
    joints.copy_from_slice(&best.0);
    weights.copy_from_slice(&best.1);
    // A pleat joining two dense fans can stretch even when every vertex
    // already equals its neighbours' mean. Project the strained edges in
    // posed space, sharing the correction across all copies of a UV seam.
    let mut members = vec![Vec::new(); groups.len()];
    for (i, &g) in weld.iter().enumerate() {
        members[g].push(i);
    }
    let triangles = indices.as_chunks::<3>().0;
    let mut incident = vec![Vec::new(); groups.len()];
    for (id, t) in triangles.iter().enumerate() {
        for &i in t {
            incident[weld[i as usize]].push(id);
        }
    }
    let mut active: BTreeSet<_> = touched
        .iter()
        .flat_map(|&g| incident[g].iter().copied())
        .collect();
    for pass in 0..48 {
        let mut next = BTreeSet::new();
        for id in active {
            let tri = triangles[id].map(|i| i as usize);
            for &pose in palettes {
                let bind = tri.map(|i| pose.bind.transform_point3(positions[i]));
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    // A broad triangle can hide strain on its short edge.
                    // First reserve slack for poses between probes, then
                    // release it so neighbouring tight edges can converge.
                    let rest = bind[a].distance(bind[b]);
                    let slack = (0.5 + pass as f32 / 64.).min(1.);
                    let limit = rest + (stretch_threshold(rest) - rest) * slack;
                    let (i, j) = (tri[a], tri[b]);
                    let p = |v: usize| deform(positions[v], &joints[v], &weights[v], pose);
                    let length = p(i).distance(p(j));
                    if length <= limit {
                        continue;
                    }
                    // Equal weights leave at most the bind edge under rigid
                    // joint transforms. Interpolate towards that midpoint.
                    let mix = (0.5 * (length - 0.92 * limit) / (length - rest)).min(0.5);
                    let pair = [(joints[i], weights[i]), (joints[j], weights[j])];
                    for (side, v) in [i, j].into_iter().enumerate() {
                        let mut row = BTreeMap::new();
                        for (k, (js, ws)) in pair.iter().enumerate() {
                            let scale = if k == side { 1. - mix } else { mix };
                            for (&joint, &w) in js.iter().zip(ws) {
                                *row.entry(joint).or_insert(0f32) += w * scale;
                            }
                        }
                        let mut slots: Vec<_> = row.into_iter().collect();
                        slots.sort_by(|a, b| b.1.total_cmp(&a.1));
                        let sum: f32 = slots.iter().take(4).map(|x| x.1).sum();
                        if sum == 0. {
                            continue;
                        }
                        let g = weld[v];
                        for &u in &members[g] {
                            joints[u] = std::array::from_fn(|s| slots.get(s).map_or(0, |x| x.0));
                            weights[u] =
                                std::array::from_fn(|s| slots.get(s).map_or(0., |x| x.1 / sum));
                        }
                        next.extend(incident[g].iter().copied());
                    }
                }
            }
        }
        if next.is_empty() {
            break;
        }
        active = next;
    }
    if bad(joints, weights)
        .iter()
        .zip(best_counts)
        .any(|(ids, n)| ids.len() > n)
    {
        joints.copy_from_slice(&best.0);
        weights.copy_from_slice(&best.1);
    }
}
