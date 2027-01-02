//! Collapse only adjacent points in the same bind-space cell. Nearby sheets
//! must never share a proxy merely because they occupy the same cell.
use super::Weld;
use og_render::GarmentProxy;
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) fn build(w: &mut Weld, spacing: f32, pin: f32) {
    let rest = &w.bind_rest;
    let top = rest.iter().map(|p| p.y).fold(f32::MIN, f32::max);
    let free = |i: usize| w.rig.freedom[i] > 0. && (pin <= 0. || rest[i].y < top - pin);
    let mut graph = vec![Vec::new(); rest.len()];
    for tri in &w.rig.triangles {
        let ids = tri.map(|i| i as usize);
        if ids.iter().copied().any(free) {
            for i in ids {
                graph[i].extend(ids.into_iter().filter(|&j| j != i));
            }
        }
    }
    let mut group = vec![u32::MAX; rest.len()];
    let mut sources = Vec::new();
    let cell = |i: usize| ((rest[i] / spacing).floor().as_ivec3(), free(i));
    let mut stack = Vec::new();
    for i in 0..rest.len() {
        if graph[i].is_empty() || group[i] != u32::MAX {
            continue;
        }
        let id = sources.len() as u32;
        sources.push(i);
        group[i] = id;
        stack.push(i);
        while let Some(j) = stack.pop() {
            for &k in &graph[j] {
                if group[k] == u32::MAX && cell(k) == cell(i) {
                    group[k] = id;
                    stack.push(k);
                }
            }
        }
    }
    let mut triangles = Vec::new();
    let mut incident = vec![Vec::new(); sources.len()];
    let mut seen = BTreeSet::new();
    for tri in &w.rig.triangles {
        let ids = tri.map(|i| group[i as usize]);
        let mut key = ids;
        key.sort_unstable();
        if key[2] == u32::MAX || key[0] == key[1] || key[1] == key[2] || !seen.insert(key) {
            continue;
        }
        let [a, b, c] = ids.map(|j| rest[sources[j as usize]]);
        if (b - a).cross(c - a).length_squared() < 1e-20 {
            continue;
        }
        for j in ids {
            incident[j as usize].push(ids);
        }
        triangles.push(ids);
    }
    if triangles.is_empty() {
        for (p, freedom) in rest.iter().zip(&mut w.rig.freedom) {
            if pin > 0. && p.y >= top - pin {
                *freedom = 0.;
            }
        }
        return;
    }
    let bindings = group
        .iter()
        .enumerate()
        .map(|(i, &id)| {
            if id == u32::MAX || !free(i) {
                return ([0; 3], [0.; 3]);
            }
            let mut best = f32::INFINITY;
            let mut result = ([id; 3], [1., 0., 0.]);
            for &ids in &incident[id as usize] {
                let corners = ids.map(|j| rest[sources[j as usize]]);
                let (q, u, v) = og_core::bvh::closest_on_triangle(&corners, rest[i]);
                let d = q.distance_squared(rest[i]);
                if d < best {
                    best = d;
                    result = (ids, [1. - u - v, u, v]);
                }
            }
            result
        })
        .collect();
    let proxy = Arc::new(GarmentProxy {
        triangles: triangles.clone(),
        bindings,
        outward: None,
    });
    for draw in &mut w.draw {
        Arc::make_mut(draw).proxy = Some(proxy.clone());
    }
    w.rig.triangles = triangles;
    w.rig.freedom = sources
        .iter()
        .map(|&i| if free(i) { w.rig.freedom[i] } else { 0. })
        .collect();
    w.rig.rest = sources.iter().map(|&i| w.rig.rest[i]).collect();
    if !w.rig.warp.is_empty() {
        w.rig.warp = sources.iter().map(|&i| w.rig.warp[i]).collect();
    }
    if !w.rig.pieces.is_empty() {
        w.rig.pieces = sources.iter().map(|&i| w.rig.pieces[i]).collect();
    }
    w.normal = sources.iter().map(|&i| w.normal[i]).collect();
    w.skin = sources.iter().map(|&i| w.skin[i]).collect();
    if let Some(worn) = &mut w.worn {
        *worn = sources.iter().map(|&i| worn[i]).collect();
    }
    w.bind_rest = sources.iter().map(|&i| rest[i]).collect();
}
