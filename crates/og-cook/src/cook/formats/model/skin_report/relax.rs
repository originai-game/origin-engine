//! Local Jacobi relaxation on position-welded adjacency. Ordered groups,
//! neighbours and joint tie breaks make the same input produce the same weights.
//! Vertices of different `parts` are not welded: where the cook cut an arm
//! from the coat it touched, their rims stay two. Weights the cook made are
//! smooth already: only [`project`] works on them.

use super::{FLOOR, Pose, Vec3, stretch_threshold, stretched};
use std::collections::{BTreeMap, BTreeSet};

// Trace each free hem along welded edges, not the model's X axis: a pleat
// can cross the midline. Leave continuous skirts and healthy islands alone.
pub(super) fn separate_cuffs(
    positions: &[Vec3],
    indices: &[u32],
    binding: &super::Binding,
    legs: [(usize, Vec3, Vec3); 2],
    parts: &[u8],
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
        if let Some(j) = seam.insert((parts[i], key), i) {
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
        .flat_map(|pose| stretched(positions, indices, joints, weights, pose, FLOOR))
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

/// What lies at a place in `hold` keeps its weights.
pub(super) fn relax(
    positions: &[Vec3],
    indices: &[u32],
    parts: &[u8],
    palettes: &[&Pose],
    hold: &BTreeSet<[i64; 3]>,
    (joints, weights): (&mut [[u16; 4]], &mut [[f32; 4]]),
) {
    let bad = |js: &[[u16; 4]], ws: &[[f32; 4]]| -> Vec<Vec<usize>> {
        palettes
            .iter()
            .map(|p| {
                stretched(positions, indices, js, ws, p, FLOOR)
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
    let (weld, groups) = welded(positions, parts, palettes[0]);
    let held = held(positions, &weld, groups, palettes[0], hold);
    let mut near = vec![BTreeSet::new(); groups];
    for t in indices.as_chunks::<3>().0 {
        for a in t.map(|v| v as usize) {
            for b in t.map(|v| v as usize) {
                if weld[a] != weld[b] {
                    near[weld[a]].insert(weld[b]);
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
    let mut dense = vec![vec![0.0f32; count]; groups];
    let mut counts = vec![0; groups];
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
        region.retain(|&g| !held[g]);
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
    let mut incident = vec![Vec::new(); groups];
    let triangles = indices.as_chunks::<3>().0;
    for (id, t) in triangles.iter().enumerate() {
        for &i in t {
            incident[weld[i as usize]].push(id);
        }
    }
    let active = touched
        .iter()
        .flat_map(|&g| incident[g].iter().copied())
        .collect();
    let surface = Surface {
        positions,
        triangles,
        weld: &weld,
        incident: &incident,
        held: &held,
        floor: FLOOR,
    };
    strain(&surface, active, palettes, 48, joints, weights);
    if bad(joints, weights)
        .iter()
        .zip(best_counts)
        .any(|(ids, n)| ids.len() > n)
    {
        joints.copy_from_slice(&best.0);
        weights.copy_from_slice(&best.1);
    }
}

/// Where a vertex is bound. Five decimal places matches the source-position
/// seam weld used by the authoring repair; do not weld by normals or UVs
/// (those split seams).
pub(super) fn place(p: Vec3, pose: &Pose) -> [i64; 3] {
    pose.bind
        .transform_point3(p)
        .to_array()
        .map(|v| (f64::from(v) * 100_000.0).round() as i64)
}

/// Vertices at one place in one part move as one.
fn welded(positions: &[Vec3], parts: &[u8], pose: &Pose) -> (Vec<usize>, usize) {
    let mut groups = BTreeMap::new();
    let weld = positions
        .iter()
        .zip(parts)
        .map(|(p, part)| {
            let key = place(*p, pose);
            let next = groups.len();
            *groups.entry((part, key)).or_insert(next)
        })
        .collect();
    (weld, groups.len())
}

/// Which welded vertices lie at a place in `hold`.
fn held(
    positions: &[Vec3],
    weld: &[usize],
    groups: usize,
    pose: &Pose,
    hold: &BTreeSet<[i64; 3]>,
) -> Vec<bool> {
    let mut held = vec![false; groups];
    for (&p, &g) in positions.iter().zip(weld) {
        held[g] = hold.contains(&place(p, pose));
    }
    held
}

/// Brings every edge of a skin the cook made to what [`super::stretch_threshold`]
/// allows over `floor`. What lies at a place in `hold` keeps its weights.
pub(super) fn project(
    positions: &[Vec3],
    indices: &[u32],
    parts: &[u8],
    palettes: &[&Pose],
    hold: &BTreeSet<[i64; 3]>,
    floor: f32,
    (joints, weights): (&mut [[u16; 4]], &mut [[f32; 4]]),
) {
    let Some(pose) = palettes.first() else {
        return;
    };
    let (weld, groups) = welded(positions, parts, pose);
    let triangles = indices.as_chunks::<3>().0;
    let mut incident = vec![Vec::new(); groups];
    for (id, t) in triangles.iter().enumerate() {
        for &i in t {
            incident[weld[i as usize]].push(id);
        }
    }
    let held = held(positions, &weld, groups, pose, hold);
    let surface = Surface {
        positions,
        triangles,
        weld: &weld,
        incident: &incident,
        held: &held,
        floor,
    };
    let all = (0..triangles.len()).collect();
    // It ends by itself once every edge holds; a plate over a shoulder, whose
    // few edges share a whole arm's turn, takes a few hundred.
    strain(&surface, all, palettes, 1024, joints, weights);
}

struct Surface<'a> {
    positions: &'a [Vec3],
    triangles: &'a [[u32; 3]],
    weld: &'a [usize],
    /// Each welded vertex's triangles.
    incident: &'a [Vec<usize>],
    /// Welded vertices whose weights stay.
    held: &'a [bool],
    floor: f32,
}

/// A pleat joining two dense fans can stretch even when every vertex
/// already equals its neighbours' mean. Project the strained edges in
/// posed space, sharing the correction across all copies of a UV seam.
fn strain(
    surface: &Surface,
    mut active: BTreeSet<usize>,
    palettes: &[&Pose],
    passes: usize,
    joints: &mut [[u16; 4]],
    weights: &mut [[f32; 4]],
) {
    let Surface {
        positions,
        triangles,
        weld,
        incident,
        held,
        floor,
    } = surface;
    let mut members = vec![Vec::new(); incident.len()];
    for (i, &g) in weld.iter().enumerate() {
        members[g].push(i);
    }
    for pass in 0..passes {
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
                    let limit = rest + (stretch_threshold(rest, *floor) - rest) * slack;
                    let (i, j) = (tri[a], tri[b]);
                    let p = |v: usize| pose.place(positions[v], &joints[v], &weights[v]);
                    let length = p(i).distance(p(j));
                    if length <= limit {
                        continue;
                    }
                    // Equal weights leave at most the bind edge under rigid
                    // joint transforms. Interpolate towards that midpoint.
                    let mix = (0.5 * (length - 0.92 * limit) / (length - rest)).min(0.5);
                    let pair = [(joints[i], weights[i]), (joints[j], weights[j])];
                    for (side, v) in [i, j].into_iter().enumerate() {
                        let g = weld[v];
                        if held[g] {
                            continue;
                        }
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
}
