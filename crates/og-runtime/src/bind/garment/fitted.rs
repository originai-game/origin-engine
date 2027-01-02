//! Generated clothes already have a fitted skin, including corrections at
//! bent joints. Sample the free end as a periodic sheet, independently of
//! the cuts, turned edges and material seams in the drawing mesh.
use super::Weld;
use glam::Vec3;
use og_core::cloth::Piece;
use og_core::math::{atan2, sin_cos};
use og_render::GarmentProxy;
use std::{f32::consts::TAU, sync::Arc};

pub(super) fn build(
    w: &mut Weld,
    skeleton: &og_anim::SkeletonAsset,
    legs: bool,
    spacing: f32,
    pin: f32,
) {
    let rest = &w.bind_rest;
    let joints = &skeleton.skins[w.skin_index as usize].joints;
    let mut panels = [Vec::new(), Vec::new()];
    for (i, &(ids, weights)) in w.skin.iter().enumerate() {
        // Armour is no part of the sheet under it.
        if w.rig.pieces.get(i) == Some(&Piece::Plate) {
            continue;
        }
        if !legs
            && ids.into_iter().zip(weights).any(|(j, weight)| {
                weight > 0.
                    && joints.get(j as usize).is_some_and(|&n| {
                        let name = &skeleton.nodes[n as usize].name;
                        name.contains("Arm") || name.contains("Hand")
                    })
            })
        {
            continue;
        }
        panels[usize::from(legs && rest[i].x < 0.)].push(i);
    }
    let mut rig = og_physics::GarmentRig {
        fabric: w.rig.fabric,
        ..Default::default()
    };
    let mut normals = Vec::new();
    let mut skin = Vec::new();
    let mut bindings = vec![([0; 3], [0.; 3]); rest.len()];
    let mut outward = vec![Vec3::ZERO; rest.len()];
    let step = if spacing > 0. { spacing } else { 0.055 };
    for panel in panels.iter().filter(|p| !p.is_empty()) {
        let low = panel.iter().map(|&i| rest[i].y).fold(f32::MAX, f32::min);
        let high = panel.iter().map(|&i| rest[i].y).fold(f32::MIN, f32::max);
        let depth = ((high - low) * 0.4).min(0.24).min(high - low - pin);
        if depth <= 0. {
            continue;
        }
        let band = panel.iter().copied().filter(|&i| rest[i].y <= low + depth);
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for i in band.clone() {
            lo = lo.min(rest[i]);
            hi = hi.max(rest[i]);
        }
        let centre = (lo + hi) * 0.5;
        let radius = ((hi.x - lo.x) + (hi.z - lo.z)) * 0.25;
        let cols = (TAU * radius / step).round().clamp(8., 64.) as usize;
        let rows = (depth / step).round().clamp(2., 12.) as usize;
        let base = rig.rest.len() as u32;
        let index = |x: usize, y: usize| base + (y * cols + x % cols) as u32;
        let mut nearest = vec![(f32::MAX, 0); (rows + 1) * cols];
        for i in band.clone() {
            let p = rest[i] - centre;
            let x = (atan2(p.x, p.z) / TAU).rem_euclid(1.) * cols as f32;
            let y = ((rest[i].y - low) / depth) * rows as f32;
            let (a, b) = (x as usize, (y as usize).min(rows - 1));
            let (u, v) = (x - a as f32, y - b as f32);
            let (l, r, t, h) = (
                index(a, b),
                index(a + 1, b),
                index(a, b + 1),
                index(a + 1, b + 1),
            );
            bindings[i] = if u + v <= 1. {
                ([l, r, t], [1. - u - v, u, v])
            } else {
                ([h, t, r], [u + v - 1., 1. - u, 1. - v])
            };
            outward[i] = Vec3::new(p.x, 0., p.z).normalize_or_zero();
            for (k, dx, dy) in [
                (l, u, v),
                (r, 1. - u, v),
                (t, u, 1. - v),
                (h, 1. - u, 1. - v),
            ] {
                let best = &mut nearest[(k - base) as usize];
                let d = dx * dx + dy * dy;
                if d < best.0 {
                    *best = (d, i);
                }
            }
        }
        for y in 0..=rows {
            let height = y as f32 / rows as f32;
            for x in 0..cols {
                let (s, c) = sin_cos(TAU * x as f32 / cols as f32);
                let n = Vec3::new(s, 0., c);
                let axis = Vec3::new(centre.x, low + depth * height, centre.z);
                let (d, i) = nearest[y * cols + x];
                let i = if d < f32::MAX {
                    i
                } else {
                    let q = axis + n * radius;
                    band.clone()
                        .min_by(|&a, &b| {
                            rest[a]
                                .distance_squared(q)
                                .total_cmp(&rest[b].distance_squared(q))
                        })
                        .unwrap()
                };
                rig.rest
                    .push(axis + n * (rest[i] - axis).dot(n).max(radius * 0.5));
                rig.freedom.push((1. - height) * 0.18);
                rig.warp.push(w.rig.warp.get(i).copied().unwrap_or(Vec3::Y));
                let piece = w.rig.pieces.get(i).copied().unwrap_or_default();
                rig.pieces.push(piece);
                normals.push(n);
                skin.push(w.skin[i]);
                if y < rows {
                    let (l, r, t, h) = (
                        index(x, y),
                        index(x + 1, y),
                        index(x, y + 1),
                        index(x + 1, y + 1),
                    );
                    rig.triangles.extend([[l, r, t], [h, t, r]]);
                }
            }
        }
    }
    if rig.rest.is_empty() {
        rig.rest.push(rest[0]);
        rig.freedom.push(0.);
        rig.warp.push(Vec3::Y);
        rig.pieces.push(Default::default());
        skin.push(w.skin[0]);
        normals.push(w.normal[0]);
    }
    let proxy = Arc::new(GarmentProxy {
        triangles: rig.triangles.clone(),
        bindings,
        outward: Some(outward),
    });
    for draw in &mut w.draw {
        Arc::make_mut(draw).proxy = Some(proxy.clone());
    }
    w.bind_rest.clone_from(&rig.rest);
    w.rig = rig;
    w.normal = normals;
    w.skin = skin;
}
