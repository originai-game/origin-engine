//! What a terrain is made of at a point: the layer og.terrain.sample names,
//! and what physics answers for a contact or query there: the surface tag,
//! and how the ground gives.

use super::*;
use og_core::bvh::{TraversalStack, slab, triangle};
use og_physics::{Ground, GroundKind, GroundPoint};

/// How far from a cliff's face (m) a point still touches it.
const REACH: f32 = 0.25;

fn band_weight(v: f32, lo: f32, hi: f32, fade: f32) -> f32 {
    let below = if fade > 0.0 {
        ((v - (lo - fade)) / fade).clamp(0.0, 1.0)
    } else if v >= lo {
        1.0
    } else {
        0.0
    };
    let above = if fade > 0.0 {
        (((hi + fade) - v) / fade).clamp(0.0, 1.0)
    } else if v <= hi {
        1.0
    } else {
        0.0
    };
    below * above
}

/// The layer that weighs most at `p` of the terrain's space, whose surface
/// there is `height` high and `slope` degrees steep: the control map's
/// heaviest channel where the terrain has one (the same before and after
/// its field is decoded), else the layers' altitude and slope rules.
pub(super) fn layer_at(
    l: &TerrainLayout,
    control: Option<&TerrainControl>,
    layers: &[TerrainLayer],
    p: Vec2,
    height: f32,
    slope: f32,
) -> u32 {
    if let Some(ctrl) = control
        && ctrl.width > 0
        && ctrl.height > 0
    {
        // The nearest texel, where the renderer lays it.
        let half = l.size * 0.5;
        let (per, first) = ctrl.placed(l.columns, l.rows, l.halo);
        let t = ((p.clamp(-half, half) + half) / l.cell() * per + first).round();
        let cx = (t.x.max(0.0) as u32).min(ctrl.width - 1);
        let cy = (t.y.max(0.0) as u32).min(ctrl.height - 1);
        let page_bytes = ctrl.width as usize * ctrl.height as usize * 4;
        let px = (cy as usize * ctrl.width as usize + cx as usize) * 4;
        let pages = ctrl.pages() as usize;
        let mut best = 0u32;
        let mut best_w = 0u8;
        for page in 0..pages {
            let base = page * page_bytes + px;
            if base + 4 > ctrl.rgba.len() {
                break;
            }
            for ch in 0..4usize {
                let idx = (page * 4 + ch) as u32;
                let w = ctrl.rgba[base + ch];
                if w > best_w {
                    best_w = w;
                    best = idx;
                }
            }
        }
        return best;
    }
    let mut best = 0u32;
    let mut best_w = -1.0f32;
    for (idx, l) in layers.iter().enumerate() {
        let w = band_weight(slope, l.slope[0], l.slope[1], l.slope_fade)
            * band_weight(height, l.altitude[0], l.altitude[1], l.altitude_fade);
        if w > best_w {
            best_w = w;
            best = idx as u32;
        }
    }
    best
}

/// A terrain's cliffs drawn with a layer of their own.
struct Cliffs {
    solid: SolidMesh,
    /// Each cliff's first vertex in `solid` and its layer.
    parts: Vec<(u32, Option<u32>)>,
}

impl Cliffs {
    /// The metres from `at` to the nearest face within [`REACH`] along
    /// `normal` either way, and the layer its cliff names.
    fn face(&self, at: Vec3, normal: Vec3) -> Option<(f32, Option<u32>)> {
        let mesh = &self.solid;
        let (from, dir) = (at + normal * REACH, -normal);
        let mut nearest: Option<(f32, u32)> = None;
        let mut stack = TraversalStack::with_root(0);
        while let Some(i) = stack.pop() {
            let node = mesh.nodes[i as usize];
            if slab(node.min, node.max, from, dir.recip(), 2.0 * REACH).is_none() {
                continue;
            }
            if node.count == 0 {
                stack.push(i + 1);
                stack.push(node.first);
                continue;
            }
            for j in node.first..node.first + node.count {
                let corners = mesh.indices[mesh.order[j as usize] as usize];
                let face = corners.map(|i| mesh.positions[i as usize]);
                if let Some((t, _, _)) = triangle(&face, from, dir) {
                    let away = (t - REACH).abs();
                    if away <= nearest.map_or(REACH, |(d, _)| d) {
                        nearest = Some((away, corners[0]));
                    }
                }
            }
        }
        let (away, vertex) = nearest?;
        let part = self.parts.partition_point(|&(first, _)| first <= vertex) - 1;
        Some((away, self.parts[part].1))
    }
}

/// What `t`'s ground is made of for physics, as its layers, paint and
/// heights are now; `None`: every layer is hard ground without dust or a
/// surface tag, or nothing collides with it.
fn kind(t: &LoadedTerrain) -> Result<Option<GroundKind>, String> {
    let Some(field) = t.field.clone().filter(|_| t.collision) else {
        return Ok(None);
    };
    let soft = t.layers.iter().any(|l| l.soft.depth > 0.0);
    if !soft && (t.layers.iter()).all(|l| l.surface_tag == 0 && l.soft.dust == 0.0) {
        return Ok(None);
    }
    let (layout, layers) = (t.layout, t.layers.clone());
    let control = t.control()?.cloned();
    let cliffs = (t.cliffs.iter().any(|c| c.layer.is_some()))
        .then(|| t.solid().cloned())
        .flatten()
        .map(|solid| {
            let mut first = 0;
            let parts = t.cliffs.iter().map(|c| {
                let part = (first, c.layer);
                first += c.positions.len() as u32;
                part
            });
            Cliffs {
                parts: parts.collect(),
                solid,
            }
        });
    let at = Arc::new(move |g: &GroundPoint| {
        let p = g.at.xz();
        let (height, own) = (field.height(p), field.normal(p));
        let normal = (g.rotation * (own / g.scale)).normalize_or(Vec3::Y);
        // On a cliff when its face is nearer than the ground is.
        let layer = cliffs
            .as_ref()
            .and_then(|c| {
                let out = (g.rotation.conjugate() * g.normal * g.scale).normalize_or(Vec3::Y);
                let (away, layer) = c.face(g.at, out)?;
                layer.filter(|_| away < (g.at.y - height).abs() * own.y)
            })
            .unwrap_or_else(|| {
                let slope = og_core::math::acos(normal.y.clamp(-1.0, 1.0)).to_degrees();
                layer_at(&layout, control.as_ref(), &layers, p, height, slope)
            });
        (layers.get(layer as usize)).map_or(Ground::default(), |l| Ground {
            tag: l.surface_tag,
            soft: l.soft,
        })
    });
    let dusty = t.layers.iter().any(|l| l.soft.dust > 0.0);
    Ok(Some(GroundKind { at, soft, dusty }))
}

/// Tells physics what terrain `i`'s ground is made of now.
pub(super) fn set(eng: &Engine, i: usize) -> Result<(), String> {
    let kind = kind(&eng.render.borrow().terrain.loaded[i])?;
    if let Some(physics) = &eng.state.borrow().physics {
        physics.set_ground(GEOMETRY_BASE + i as u64, kind);
    }
    Ok(())
}

/// What every terrain with more to it than hard ground is made of, by
/// geometry handle: for a hot reload's new physics.
#[cfg(not(feature = "publish"))]
pub(crate) fn all(eng: &Engine) -> Result<Vec<(u64, GroundKind)>, String> {
    let rs = eng.render.borrow();
    let mut out = Vec::new();
    for (i, t) in rs.terrain.loaded.iter() {
        if let Some(kind) = kind(t)? {
            out.push((GEOMETRY_BASE + i as u64, kind));
        }
    }
    Ok(out)
}
