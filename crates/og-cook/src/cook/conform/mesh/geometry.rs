//! Mesh conformance geometry, face budgets and outline hulls.

use super::*;

// ── geometry ─────────────────────────────────────────────────────────────

/// What conforming one primitive did, for the model's report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// Triangles before and after.
    pub faces: (usize, usize),
    /// Set by the conformance: normals (so the cook keeps them), vertex
    /// colours (so the primitive stores them).
    pub normals: bool,
    pub colors: bool,
    /// Voxelised: the edge used and the voxels.
    pub voxel: Option<(f32, usize)>,
    /// Voxelised past its share of the face budget: the triangles drawn
    /// and that share (the cubes keep the look's edge).
    pub voxel_over: Option<(usize, usize)>,
    /// Bevelled: hard edges and triangles added.
    pub bevel: Option<(usize, usize)>,
    /// Distinct vertex colours after baking.
    pub distinct: usize,
    /// Why a step was left out.
    pub skipped: Vec<String>,
}

pub(super) fn pos(v: &FVertex) -> Vec3 {
    Vec3::from(v.p)
}

pub(super) fn cross(v: &[FVertex], t: &[u32]) -> Vec3 {
    let [a, b, c] = [0, 1, 2].map(|k| pos(&v[t[k] as usize]));
    (b - a).cross(c - a)
}

fn pkey(p: [f32; 3]) -> [u32; 3] {
    // -0.0 and 0.0 are one position.
    p.map(|x| (x + 0.0).to_bits())
}

/// Every corner its own vertex (sources follow).
fn unweld(v: &mut Vec<FVertex>, idx: &mut Vec<u32>, src: &mut Vec<u32>) {
    *v = idx.iter().map(|&i| v[i as usize]).collect();
    *src = idx.iter().map(|&i| src[i as usize]).collect();
    *idx = (0..v.len() as u32).collect();
}

/// The facet of each triangle of an unwelded mesh (`ArtShape.facetAngle`)
/// and each facet's area-weighted normal (unnormalised). Faces grow into a
/// facet across shared edges, in index order, while each is within `deg`
/// of the facet's normal so far: measured against the facet and not the
/// neighbour, so a long gentle curve breaks into planes instead of
/// chaining into one.
fn facets(v: &[FVertex], idx: &[u32], deg: f32) -> (Vec<usize>, Vec<Vec3>) {
    let tris = idx.len() / 3;
    let face: Vec<Vec3> = (0..tris)
        .map(|f| cross(v, &idx[f * 3..f * 3 + 3]))
        .collect();
    let edge = |a: u32, b: u32| {
        let (ka, kb) = (pkey(v[a as usize].p), pkey(v[b as usize].p));
        if ka <= kb { (ka, kb) } else { (kb, ka) }
    };
    let mut by_edge: BTreeMap<([u32; 3], [u32; 3]), Vec<usize>> = BTreeMap::new();
    for f in 0..tris {
        let t = &idx[f * 3..f * 3 + 3];
        for k in 0..3 {
            by_edge
                .entry(edge(t[k], t[(k + 1) % 3]))
                .or_default()
                .push(f);
        }
    }
    let cos = deg.to_radians().cos();
    let mut of = vec![usize::MAX; tris];
    let mut normals = Vec::new();
    for seed in 0..tris {
        if of[seed] != usize::MAX {
            continue;
        }
        let id = normals.len();
        let mut sum = face[seed];
        of[seed] = id;
        let mut queue = std::collections::VecDeque::from([seed]);
        while let Some(f) = queue.pop_front() {
            let t = &idx[f * 3..f * 3 + 3];
            for k in 0..3 {
                for &g in &by_edge[&edge(t[k], t[(k + 1) % 3])] {
                    if of[g] == usize::MAX
                        && face[g].normalize_or_zero().dot(sum.normalize_or_zero()) >= cos
                    {
                        of[g] = id;
                        sum += face[g];
                        queue.push_back(g);
                    }
                }
            }
        }
        normals.push(sum);
    }
    (of, normals)
}

/// Only the vertices `idx` uses, in first-use order.
fn compact(v: &mut Vec<FVertex>, idx: &mut [u32], src: &mut Vec<u32>) {
    let mut at = vec![u32::MAX; v.len()];
    let (mut nv, mut ns) = (Vec::new(), Vec::new());
    for i in idx.iter_mut() {
        if at[*i as usize] == u32::MAX {
            at[*i as usize] = nv.len() as u32;
            nv.push(v[*i as usize]);
            ns.push(src[*i as usize]);
        }
        *i = at[*i as usize];
    }
    *v = nv;
    *src = ns;
}

/// `idx` over the first vertex at each position.
fn by_position(v: &[FVertex], idx: &[u32]) -> Vec<u32> {
    let mut first: BTreeMap<[u32; 3], u32> = BTreeMap::new();
    let rep: Vec<u32> = (0..v.len() as u32)
        .map(|i| *first.entry(pkey(v[i as usize].p)).or_insert(i))
        .collect();
    idx.iter().map(|&i| rep[i as usize]).collect()
}

/// Without `ArtShape.silhouette`, the most decimation may move a flat-shaded
/// model's surface: this fraction of its bounding radius (half its longest side).
pub const SHAPE_ERROR: f32 = 0.05;

/// Without `ArtShape.silhouette`, the tighter surface tolerance for smooth or
/// authored-normal models (0.5 % of bounding radius) so decimation preserves
/// curved panels and hard-surface silhouettes instead of collapsing them.
pub const SHAPE_ERROR_SMOOTH: f32 = 0.005;

/// Edge collapses towards `target` triangles (0: the error-bound floor).
/// Open/material borders stay locked; seams may collapse within the
/// attribute error instead of pinning every corner of a generated model.
fn simplified(
    v: &[FVertex],
    idx: &[u32],
    target: usize,
    error: f32,
    normals: Normals,
    locks: &[bool],
) -> Vec<u32> {
    let want = target * 3;
    let opts = meshopt::SimplifyOptions::LockBorder | meshopt::SimplifyOptions::ErrorAbsolute;
    crate::cook::model::simplify_attributes(
        v,
        idx,
        want,
        error,
        opts,
        locks,
        if normals == Normals::Flat { 0.0 } else { 0.5 },
    )
    .0
}

/// Simplifies to at most `target` triangles where it can within `error`
/// ([`simplified`]), keeping every surviving corner's source attributes.
fn decimate(
    v: &mut Vec<FVertex>,
    idx: &mut Vec<u32>,
    src: &mut Vec<u32>,
    target: usize,
    error: f32,
    normals: Normals,
    foliage: Option<&[[f32; 8]]>,
) {
    if idx.len() / 3 <= target {
        return;
    }
    let locks = foliage.map(|f| {
        let at: Vec<_> = src.iter().map(|&s| f[s as usize]).collect();
        crate::cook::model::foliage_locks(idx, &at)
    });
    let mut out = simplified(
        v,
        idx,
        target,
        error,
        normals,
        locks.as_deref().unwrap_or(&[]),
    );
    if out.len() < 3 || out.len() >= idx.len() {
        return;
    }
    compact(v, &mut out, src);
    *idx = out;
}

/// Which primitive a plan's target is for: its position and index
/// accessors (a primitive drawn from two meshes is one).
type PrimKey = (Option<usize>, Option<usize>);

fn prim_key(p: &gltf::Primitive) -> PrimKey {
    (
        p.get(&gltf::Semantic::Positions).map(|a| a.index()),
        p.indices().map(|a| a.index()),
    )
}

/// How a model meets its face budget, made once per model
/// (`GltfSource::conform_plan`): each primitive's target and the most its
/// surface may move.
#[derive(Debug, Default)]
pub(crate) struct Plan {
    /// Triangles per primitive; none: the model is within its budget.
    targets: BTreeMap<PrimKey, usize>,
    /// The error bound in metres and what set it.
    error: (f32, String),
    /// The triangles drawn at the error bound, when that is past the
    /// budget: then each primitive stops there.
    over: Option<usize>,
}

/// A primitive's error bound in its own units: `metres` over the scale of
/// the node that places it.
fn local_error(src: &GltfSource, p: &gltf::Primitive, metres: f32) -> f32 {
    let (s, _, _) = placement_of(src, p).to_scale_rotation_translation();
    let scale = s.abs().max_element();
    if scale > 0.0 { metres / scale } else { metres }
}

impl Plan {
    /// The budget shared over the model's primitives (each counted once
    /// per node drawing it): every primitive simplified as far as the
    /// error bound lets it (`floor`), then the budget's remainder handed
    /// out in proportion to what each has left, so the model lands at the
    /// budget, not below it; or, when even the floors are past it, at the
    /// floors.
    fn of(c: &Conform, src: &GltfSource) -> Plan {
        let metres = if c.silhouette > 0.0 {
            (c.silhouette, "ArtShape.silhouette".to_string())
        } else {
            let frac = if c.normals == Normals::Flat {
                SHAPE_ERROR
            } else {
                SHAPE_ERROR_SMOOTH
            };
            (
                frac * extent(src) / 2.0,
                format!("{:.1} % of its bounding radius", frac * 100.0),
            )
        };
        let mut plan = Plan {
            error: metres.clone(),
            ..Plan::default()
        };
        let (budget, _) = c.budget(src);
        let drawn = drawn_triangles(src);
        if budget == 0 || drawn <= budget as usize {
            return plan;
        }
        let mut uses = vec![0usize; src.doc.meshes().count()];
        if let Some(scene) = src.doc.default_scene().or_else(|| src.doc.scenes().next()) {
            let mut stack: Vec<gltf::Node> = scene.nodes().collect();
            while let Some(n) = stack.pop() {
                if let Some(m) = n.mesh() {
                    uses[m.index()] += 1;
                }
                stack.extend(n.children());
            }
        }
        // Per primitive: (times drawn, triangles, floor).
        let mut prims: BTreeMap<PrimKey, (usize, usize, usize)> = BTreeMap::new();
        let uv_plan = crate::cook::model::uv_plan(src);
        for m in src.doc.meshes() {
            for p in m
                .primitives()
                .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
            {
                let key = prim_key(&p);
                if let Some(e) = prims.get_mut(&key) {
                    e.0 += uses[m.index()].max(1);
                    continue;
                }
                let reader = p.reader(|b| Some(&src.buffers[b.index()].0[..]));
                let Some(pos) = reader.read_positions().map(|x| x.collect::<Vec<_>>()) else {
                    continue;
                };
                let uvs: Vec<[f32; 2]> = reader
                    .read_tex_coords(0)
                    .map(|u| u.into_f32().collect())
                    .unwrap_or_default();
                let normals: Vec<[f32; 3]> = reader
                    .read_normals()
                    .map(|n| n.collect())
                    .unwrap_or_default();
                let colors: Vec<[f32; 4]> = reader
                    .read_colors(0)
                    .map(|c| c.into_rgba_f32().collect())
                    .unwrap_or_default();
                let keys = crate::cook::model::vertex_keys(src, &p, pos.len());
                let uv = uv_plan.bake.get(&(m.index(), p.index()));
                let v: Vec<FVertex> = pos
                    .iter()
                    .enumerate()
                    .map(|(i, p)| FVertex {
                        p: *p,
                        n: normals.get(i).copied().unwrap_or([0.0, 0.0, 1.0]),
                        uv: {
                            let u = uvs.get(i).copied().unwrap_or([0.0; 2]);
                            uv.map_or(u, |t| t.apply(u))
                        },
                        c: colors.get(i).copied().unwrap_or([1.0; 4]),
                        t: [0.0; 4],
                        key: keys[i],
                    })
                    .collect();
                let mut idx: Vec<u32> = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..v.len() as u32).collect());
                idx.truncate(idx.len() / 3 * 3);
                if idx.iter().any(|&i| i as usize >= v.len()) {
                    continue;
                }
                let tris = idx.len() / 3;
                let foliage = crate::cook::model::read_foliage(src, &p, v.len())
                    .ok()
                    .flatten();
                let locks = foliage
                    .as_ref()
                    .map(|f| crate::cook::model::foliage_locks(&idx, f));
                // As in the LOD builder, leaf cards are indivisible. Their
                // coverage thins by whole leaves, never by edge collapse.
                let out = if crate::cook::model::leaf_cards(&p) {
                    idx.clone()
                } else {
                    simplified(
                        &v,
                        &idx,
                        0,
                        local_error(src, &p, metres.0),
                        c.normals,
                        locks.as_deref().unwrap_or(&[]),
                    )
                };
                let floor = if out.len() >= 3 {
                    (out.len() / 3).min(tris)
                } else {
                    tris
                };
                prims.insert(key, (uses[m.index()].max(1), tris, floor));
            }
        }
        let floors: usize = prims.values().map(|(u, _, f)| u * f).sum();
        let full: usize = prims.values().map(|(u, t, _)| u * t).sum();
        let budget = budget as usize;
        if floors >= budget {
            plan.over = Some(floors);
        }
        for (k, (_, t, f)) in prims {
            let share = if floors >= budget || full <= floors {
                0
            } else {
                ((t - f) as u64 * (budget - floors) as u64 / (full - floors) as u64) as usize
            };
            plan.targets.insert(k, f + share);
        }
        plan
    }

    fn get<'a>(c: &Conform, src: &'a GltfSource) -> &'a Plan {
        src.conform_plan.get_or_init(|| Plan::of(c, src))
    }
}

/// Chamfers the hard edges by `radius`; answers (hard edges, triangles
/// added), or `None` without a hard edge.
pub(super) fn bevel(
    v: &mut Vec<FVertex>,
    idx: &mut Vec<u32>,
    src: &mut Vec<u32>,
    radius: f32,
    hard_angle: f32,
) -> Option<(usize, usize)> {
    let tris = idx.len() / 3;
    let shadow = by_position(v, idx);
    let id = |f: usize, k: usize| shadow[f * 3 + k % 3];
    let normal: Vec<Vec3> = (0..tris)
        .map(|f| cross(v, &idx[f * 3..f * 3 + 3]).normalize_or_zero())
        .collect();
    // Each undirected edge: its faces and the corner it starts at.
    let mut edges: BTreeMap<(u32, u32), Vec<(usize, usize)>> = BTreeMap::new();
    for f in 0..tris {
        for k in 0..3 {
            let (a, b) = (id(f, k), id(f, k + 1));
            if a != b {
                edges.entry((a.min(b), a.max(b))).or_default().push((f, k));
            }
        }
    }
    let cos = hard_angle.to_radians().cos();
    let hard_key = |a: u32, b: u32| -> bool {
        edges.get(&(a.min(b), a.max(b))).is_some_and(|e| {
            e.len() == 2
                && normal[e[0].0] != Vec3::ZERO
                && normal[e[1].0] != Vec3::ZERO
                && normal[e[0].0].dot(normal[e[1].0]) < cos
        })
    };
    let hard = |f: usize, k: usize| hard_key(id(f, k), id(f, k + 1));
    let hard_edges: Vec<(u32, u32)> = edges
        .keys()
        .copied()
        .filter(|&(a, b)| hard_key(a, b))
        .collect();
    if hard_edges.is_empty() {
        return None;
    }
    let p = |i: u32| pos(&v[i as usize]);
    let shortest = hard_edges
        .iter()
        .map(|&(a, b)| p(a).distance(p(b)))
        .fold(f32::MAX, f32::min);
    let r = radius.min(shortest * 0.25);
    // Each corner's inset point: away from its face's hard edges by r.
    let mut inset = vec![Vec3::ZERO; tris * 3];
    for f in 0..tris {
        for k in 0..3 {
            let c = |j: usize| pos(&v[idx[f * 3 + j % 3] as usize]);
            let (at, next, prev) = (c(k), c(k + 1), c(k + 2));
            let (un, up) = (next - at, prev - at);
            let (ln, lp) = (un.length(), up.length());
            let mut q = at;
            if ln > 0.0 && lp > 0.0 {
                let (un, up) = (un / ln, up / lp);
                let sin = un.cross(up).length();
                if sin > 1e-4 {
                    let s = r / sin;
                    if hard(f, k) {
                        q += up * s.min(lp * 0.45);
                    }
                    if hard(f, k + 2) {
                        q += un * s.min(ln * 0.45);
                    }
                }
            }
            inset[f * 3 + k] = q;
        }
    }
    // Faces meeting at a position across soft edges share one point (the
    // mean of their insets), so no crack opens between them.
    let mut at_pos: BTreeMap<u32, Vec<(usize, usize)>> = BTreeMap::new();
    for f in 0..tris {
        for k in 0..3 {
            at_pos.entry(id(f, k)).or_default().push((f, k));
        }
    }
    let mut group = vec![usize::MAX; tris * 3];
    let mut groups: Vec<(u32, Vec<usize>)> = Vec::new();
    for (&vid, corners) in &at_pos {
        let mut parent: Vec<usize> = (0..corners.len()).collect();
        fn root(p: &mut [usize], i: usize) -> usize {
            let mut i = i;
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        for (x, &(fx, kx)) in corners.iter().enumerate() {
            for (y, &(fy, ky)) in corners.iter().enumerate().skip(x + 1) {
                // Two faces at vid share a soft edge out of vid.
                let others = |f: usize, k: usize| [id(f, k + 1), id(f, k + 2)];
                let shared = others(fx, kx)
                    .into_iter()
                    .find(|o| others(fy, ky).contains(o));
                if let Some(o) = shared
                    && !hard_key(vid, o)
                {
                    let (rx, ry) = (root(&mut parent, x), root(&mut parent, y));
                    parent[rx.max(ry)] = rx.min(ry);
                }
            }
        }
        let mut seen: BTreeMap<usize, usize> = BTreeMap::new();
        for (x, &(f, k)) in corners.iter().enumerate() {
            let rt = root(&mut parent, x);
            let g = *seen.entry(rt).or_insert_with(|| {
                groups.push((vid, Vec::new()));
                groups.len() - 1
            });
            group[f * 3 + k] = g;
            groups[g].1.push(f * 3 + k);
        }
    }
    let point: Vec<Vec3> = groups
        .iter()
        .map(|(_, cs)| cs.iter().map(|&c| inset[c]).sum::<Vec3>() / cs.len() as f32)
        .collect();
    // The inset faces, every corner its own vertex.
    let mut nv: Vec<FVertex> = Vec::with_capacity(tris * 3 + hard_edges.len() * 4);
    let mut ns: Vec<u32> = Vec::new();
    let mut ni: Vec<u32> = Vec::new();
    let corner = |c: usize| -> (FVertex, u32) {
        let mut x = v[idx[c] as usize];
        x.p = point[group[c]].to_array();
        (x, src[idx[c] as usize])
    };
    for c in 0..tris * 3 {
        let (x, s) = corner(c);
        ni.push(nv.len() as u32);
        nv.push(x);
        ns.push(s);
    }
    let before = ni.len() / 3;
    let push_tri = |nv: &mut Vec<FVertex>,
                    ns: &mut Vec<u32>,
                    ni: &mut Vec<u32>,
                    t: [(FVertex, u32); 3],
                    up: Vec3| {
        let [a, b, c] = t.map(|x| Vec3::from(x.0.p));
        let n = (b - a).cross(c - a);
        if n.length_squared() < 1e-14 {
            return;
        }
        let order = if n.dot(up) < 0.0 {
            [0, 2, 1]
        } else {
            [0, 1, 2]
        };
        for o in order {
            ni.push(nv.len() as u32);
            nv.push(t[o].0);
            ns.push(t[o].1);
        }
    };
    // A quad across each hard edge.
    for &(a, b) in &hard_edges {
        let e = &edges[&(a, b)];
        let ((f1, k1), (f2, k2)) = (e[0], e[1]);
        let at = |f: usize, k: usize, of: u32| {
            if id(f, k) == of {
                f * 3 + k
            } else {
                f * 3 + (k + 1) % 3
            }
        };
        let (a1, b1, a2, b2) = (at(f1, k1, a), at(f1, k1, b), at(f2, k2, a), at(f2, k2, b));
        let up = normal[f1] + normal[f2];
        push_tri(
            &mut nv,
            &mut ns,
            &mut ni,
            [corner(a1), corner(b1), corner(b2)],
            up,
        );
        push_tri(
            &mut nv,
            &mut ns,
            &mut ni,
            [corner(a1), corner(b2), corner(a2)],
            up,
        );
    }
    // A fan closing each corner where three or more groups meet.
    for (&vid, corners) in &at_pos {
        let gs: Vec<usize> = {
            let mut g: Vec<usize> = corners.iter().map(|&(f, k)| group[f * 3 + k]).collect();
            g.sort_unstable();
            g.dedup();
            g
        };
        if gs.len() < 3 {
            continue;
        }
        let up = corners
            .iter()
            .map(|&(f, _)| normal[f])
            .sum::<Vec3>()
            .normalize_or_zero();
        if up == Vec3::ZERO {
            continue;
        }
        let centre = p(vid);
        let x = up.any_orthonormal_vector();
        let y = up.cross(x);
        let mut ring: Vec<(f32, usize)> = gs
            .iter()
            .map(|&g| {
                let d = point[g] - centre;
                (d.dot(y).atan2(d.dot(x)), g)
            })
            .collect();
        ring.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let first = |g: usize| corner(groups[g].1[0]);
        for w in 1..ring.len() - 1 {
            push_tri(
                &mut nv,
                &mut ns,
                &mut ni,
                [first(ring[0].1), first(ring[w].1), first(ring[w + 1].1)],
                up,
            );
        }
    }
    let added = ni.len() / 3 - before;
    *v = nv;
    *src = ns;
    *idx = ni;
    Some((hard_edges.len(), added))
}

/// Drops only truly degenerate (zero-area) triangles. For `Normals::Flat`,
/// also drops triangles that collapse or invert on the 16-bit quantized grid
/// so flat face normals never flip; for smooth/authored meshes, thin valid
/// triangles are kept so curved surfaces never develop black cracks/holes.
fn drop_degenerate(v: &mut Vec<FVertex>, idx: &mut Vec<u32>, src: &mut Vec<u32>, flat: bool) {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for x in v.iter() {
        lo = lo.min(pos(x));
        hi = hi.max(pos(x));
    }
    let scale = hi - lo;
    let quantized = |p: Vec3| {
        Vec3::from_array(std::array::from_fn(|a| {
            if scale[a] > 0.0 {
                lo[a] + (((p[a] - lo[a]) / scale[a]) * 65535.0).round() / 65535.0 * scale[a]
            } else {
                lo[a]
            }
        }))
    };
    let keep: Vec<bool> = v
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| {
            let [a, b, c] = t.each_ref().map(pos);
            let [da, db, dc] = [a, b, c].map(|p| p.as_dvec3());
            let area_n = (db - da).cross(dc - da);
            if area_n.length_squared() <= 0.0 {
                return false;
            }
            if flat {
                let [qa, qb, qc] = [a, b, c].map(|p| quantized(p).as_dvec3());
                (qb - qa).cross(qc - qa).dot(area_n) > 0.0
            } else {
                true
            }
        })
        .collect();
    if keep.iter().all(|&k| k) {
        return;
    }
    let mut k = keep.iter().flat_map(|&k| [k; 3]);
    v.retain(|_| k.next().unwrap_or(true));
    let mut k = keep.iter().flat_map(|&k| [k; 3]);
    src.retain(|_| k.next().unwrap_or(true));
    *idx = (0..v.len() as u32).collect();
}

/// UV charts may split a continuous surface, but coincident points that
/// deform independently must not shade each other as they move apart.
pub(in crate::cook) fn smooth_normals(v: &mut [FVertex], idx: &[u32]) {
    let key = |x: &FVertex| (pkey(x.p), x.key);
    let mut sum = BTreeMap::new();
    for tri in idx.as_chunks::<3>().0 {
        let area = cross(v, tri);
        for &i in tri {
            *sum.entry(key(&v[i as usize])).or_insert(Vec3::ZERO) += area;
        }
    }
    for &i in idx {
        let x = &mut v[i as usize];
        x.n = sum[&key(x)].normalize_or(Vec3::Y).to_array();
    }
}

/// Sets every corner's normal as the contract shades: corners unwelded
/// (faces too thin to have a normal dropped), the cook welds what came out
/// the same.
fn shade(v: &mut Vec<FVertex>, idx: &mut Vec<u32>, src: &mut Vec<u32>, normals: Normals) {
    unweld(v, idx, src);
    drop_degenerate(v, idx, src, normals == Normals::Flat);
    let set = |v: &mut [FVertex], i: usize, n: Vec3| {
        v[i].n = n.normalize_or(Vec3::Y).to_array();
    };
    match normals {
        Normals::Any => {}
        Normals::Flat => {
            for tri in idx.as_chunks::<3>().0 {
                let n = cross(v, tri);
                for &i in tri {
                    set(v, i as usize, n);
                }
            }
        }
        Normals::Smooth => smooth_normals(v, idx),
        Normals::Angle(deg) => {
            let face: Vec<_> = idx.as_chunks::<3>().0.iter().map(|t| cross(v, t)).collect();
            let cos = deg.to_radians().cos();
            let mut faces_at: BTreeMap<[u32; 3], Vec<usize>> = BTreeMap::new();
            for (i, x) in v.iter().enumerate() {
                faces_at.entry(pkey(x.p)).or_default().push(i / 3);
            }
            for i in 0..v.len() {
                let own = face[i / 3].normalize_or_zero();
                let n: Vec3 = faces_at[&pkey(v[i].p)]
                    .iter()
                    .map(|&f| face[f])
                    .filter(|n| n.normalize_or_zero().dot(own) >= cos - 1e-6)
                    .sum();
                set(v, i, n);
            }
        }
    }
}

/// The primitive as voxels of `edge` (its own units, the grid aligned to
/// the origin); `None` when it has no surface. A surface point fills the
/// cell half an edge inside it (against its triangle's normal), so the
/// voxels' faces lie within half an edge of the surface on either side:
/// a ground at y = 0 keeps its top at 0 and feet on it stay on it, where
/// the cell the point itself lay in put every upward face a whole cell
/// above it (a cell's edge doubled past the face budget, it rose over
/// what stood on it). `mirrored`: the vertices were placed by a mirroring
/// node, which turns their winding, so the inside is on the other side.
fn voxelise(
    v: &[FVertex],
    idx: &[u32],
    mirrored: bool,
    surface: &Surface,
    edge: f32,
    palette: &[[u8; 3]],
    max_colors: u32,
) -> Option<(Vec<FVertex>, Vec<u32>, usize)> {
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &i in idx {
        lo = lo.min(pos(&v[i as usize]));
        hi = hi.max(pos(&v[i as usize]));
    }
    if lo.x > hi.x {
        return None;
    }
    let cell = |p: Vec3| (p / edge).floor().as_ivec3();
    let (c0, c1) = (cell(lo - edge * 0.5), cell(hi + edge * 0.5));
    let dims = (c1 - c0 + 1).max(glam::IVec3::ONE);
    if dims.max_element() > 256 {
        return None;
    }
    let (sx, sy, sz) = (dims.x as usize, dims.y as usize, dims.z as usize);
    let at = |c: glam::IVec3| {
        let d = c - c0;
        d.x as usize + sx * (d.y as usize + sy * d.z as usize)
    };
    // The surface: points over every triangle a third of an edge apart.
    let mut sum: Vec<[f32; 5]> = vec![[0.0; 5]; sx * sy * sz];
    for t in idx.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| &v[t[k] as usize]);
        let longest = pos(a)
            .distance(pos(b))
            .max(pos(b).distance(pos(c)))
            .max(pos(c).distance(pos(a)));
        let n = ((longest / (edge / 3.0)).ceil() as usize).clamp(1, 4096);
        let inward = (pos(b) - pos(a)).cross(pos(c) - pos(a)).normalize_or_zero()
            * if mirrored { edge * 0.5 } else { edge * -0.5 };
        for i in 0..=n {
            for j in 0..=n - i {
                let (wa, wb) = (i as f32 / n as f32, j as f32 / n as f32);
                let wc = 1.0 - wa - wb;
                let p = pos(a) * wa + pos(b) * wb + pos(c) * wc;
                let uv = [0, 1].map(|k| a.uv[k] * wa + b.uv[k] * wb + c.uv[k] * wc);
                let col = [0, 1, 2, 3].map(|k| a.c[k] * wa + b.c[k] * wb + c.c[k] * wc);
                let s = surface.at(uv, col);
                let e = &mut sum[at(cell(p + inward).clamp(c0, c1))];
                for k in 0..4 {
                    e[k] += s[k];
                }
                e[4] += 1.0;
            }
        }
    }
    // The outside: flood-filled from a border one cell wide round the grid.
    let (px, py, pz) = (sx + 2, sy + 2, sz + 2);
    let pidx = |x: usize, y: usize, z: usize| x + px * (y + py * z);
    let mut outside = vec![false; px * py * pz];
    let solid_surface = |x: usize, y: usize, z: usize| {
        (1..=sx).contains(&x)
            && (1..=sy).contains(&y)
            && (1..=sz).contains(&z)
            && sum[(x - 1) + sx * ((y - 1) + sy * (z - 1))][4] > 0.0
    };
    let mut stack = vec![(0usize, 0usize, 0usize)];
    outside[0] = true;
    while let Some((x, y, z)) = stack.pop() {
        let mut go = |x: usize, y: usize, z: usize| {
            if !outside[pidx(x, y, z)] && !solid_surface(x, y, z) {
                outside[pidx(x, y, z)] = true;
                stack.push((x, y, z));
            }
        };
        if x > 0 {
            go(x - 1, y, z);
        }
        if x + 1 < px {
            go(x + 1, y, z);
        }
        if y > 0 {
            go(x, y - 1, z);
        }
        if y + 1 < py {
            go(x, y + 1, z);
        }
        if z > 0 {
            go(x, y, z - 1);
        }
        if z + 1 < pz {
            go(x, y, z + 1);
        }
    }
    // The surface cells' colours, held to the palette or cut, then indexed.
    let surface_cells: Vec<usize> = (0..sum.len()).filter(|&i| sum[i][4] > 0.0).collect();
    let mut colors: Vec<[f32; 4]> = surface_cells
        .iter()
        .map(|&i| {
            let s = sum[i];
            [s[0] / s[4], s[1] / s[4], s[2] / s[4], 1.0]
        })
        .collect();
    let max = if max_colors > 0 {
        max_colors.min(255)
    } else {
        255
    };
    reduce(&mut colors, palette, max);
    if !palette.is_empty() && palette.len() > 255 {
        reduce(&mut colors, &[], 255);
    }
    let key = |c: &[f32; 4]| [to_srgb(c[0]), to_srgb(c[1]), to_srgb(c[2])];
    let mut index: BTreeMap<[u8; 3], u8> = BTreeMap::new();
    for c in &colors {
        let n = index.len() as u8 + 1;
        index.entry(key(c)).or_insert(n);
    }
    let mut table = vec![[0f32; 3]; 256];
    for (k, &i) in &index {
        table[i as usize] = k.map(to_linear);
    }
    let mut grid = vec![0u8; sum.len()];
    for (n, &i) in surface_cells.iter().enumerate() {
        grid[i] = index[&key(&colors[n])];
    }
    let mut model = VoxModel {
        size: [sx as u32, sy as u32, sz as u32],
        voxels: Vec::new(),
    };
    for z in 0..sz {
        for y in 0..sy {
            for x in 0..sx {
                let i = x + sx * (y + sy * z);
                let inside = !outside[pidx(x + 1, y + 1, z + 1)];
                let c = if grid[i] != 0 {
                    grid[i]
                } else if inside {
                    1
                } else {
                    continue;
                };
                model.voxels.push([x as u8, y as u8, z as u8, c]);
            }
        }
    }
    let count = model.voxels.len();
    let mut out_v = Vec::new();
    let mut out_i = Vec::new();
    for q in mesh_model(&model) {
        let base = out_v.len() as u32;
        let col = table[q.color as usize];
        for c in q.corners {
            out_v.push(FVertex {
                p: [0, 1, 2].map(|a| (c0[a] as f32 + c[a]) * edge),
                n: q.normal,
                uv: [0.0; 2],
                c: [col[0], col[1], col[2], 1.0],
                t: [0.0; 4],
                key: [0, 0],
            });
        }
        out_i.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    Some((out_v, out_i, count))
}

/// The model-space transform of the first node of the default scene that
/// draws `prim`'s mesh (identity when none does): voxels sit on one grid
/// across the model's parts, not one per part.
fn placement_of(src: &GltfSource, prim: &gltf::Primitive) -> glam::Mat4 {
    use glam::{Mat4, Quat};
    let key = |p: &gltf::Primitive| {
        (
            p.get(&gltf::Semantic::Positions).map(|a| a.index()),
            p.indices().map(|a| a.index()),
        )
    };
    let Some(mesh) = src
        .doc
        .meshes()
        .find(|m| m.primitives().any(|p| key(&p) == key(prim)))
    else {
        return Mat4::IDENTITY;
    };
    let Some(scene) = src.doc.default_scene().or_else(|| src.doc.scenes().next()) else {
        return Mat4::IDENTITY;
    };
    let mut stack: Vec<(gltf::Node, Mat4)> = scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
    stack.reverse();
    while let Some((node, parent)) = stack.pop() {
        let (t, r, s) = node.transform().decomposed();
        let world = parent
            * Mat4::from_scale_rotation_translation(
                Vec3::from(s),
                Quat::from_array(r),
                Vec3::from(t),
            );
        if node.mesh().is_some_and(|m| m.index() == mesh.index()) {
            // A skinned mesh is placed by its bind pose (model.rs `skin_binds`).
            return crate::cook::model::skin_binds(src)
                .get(&node.index())
                .copied()
                .unwrap_or(world);
        }
        let mut children: Vec<_> = node.children().map(|c| (c, world)).collect();
        children.reverse();
        stack.extend(children);
    }
    Mat4::IDENTITY
}

/// The triangles a model draws (each primitive times the default scene's
/// nodes that draw its mesh, at least once): the face budget's measure.
pub(in crate::cook) fn drawn_triangles(src: &GltfSource) -> usize {
    let mut uses = vec![0usize; src.doc.meshes().count()];
    if let Some(scene) = src.doc.default_scene().or_else(|| src.doc.scenes().next()) {
        let mut stack: Vec<gltf::Node> = scene.nodes().collect();
        while let Some(n) = stack.pop() {
            if let Some(m) = n.mesh() {
                uses[m.index()] += 1;
            }
            stack.extend(n.children());
        }
    }
    src.doc
        .meshes()
        .map(|m| {
            uses[m.index()].max(1)
                * m.primitives()
                    .filter(|p| p.mode() == gltf::mesh::Mode::Triangles)
                    .map(|p| triangles_of(p))
                    .sum::<usize>()
        })
        .sum()
}

fn triangles_of(p: gltf::Primitive) -> usize {
    p.indices()
        .map(|a| a.count())
        .or_else(|| p.get(&gltf::Semantic::Positions).map(|a| a.count()))
        .unwrap_or(0)
        / 3
}

/// Conforms one primitive's vertices (`v`, before welding), triangles and
/// source vertices to the contract. The cook keeps normals and colours
/// the answer says were set.
pub(in crate::cook) fn primitive(
    c: &Conform,
    src: &GltfSource,
    prim: &gltf::Primitive,
    v: &mut Vec<FVertex>,
    idx: &mut Vec<u32>,
    sources: &mut Vec<u32>,
) -> Changes {
    let mut ch = Changes {
        faces: (idx.len() / 3, idx.len() / 3),
        ..Changes::default()
    };
    let skinned = v.iter().any(|x| x.key != [0, 0]);
    let surface = Surface::of(src, prim);
    let (budget, _) = c.budget(src);
    let plan = Plan::get(c, src);
    let target = (budget > 0).then(|| {
        plan.targets
            .get(&prim_key(prim))
            .copied()
            .unwrap_or(usize::MAX)
    });
    let error = local_error(src, prim, plan.error.0);
    let foliage = crate::cook::model::read_foliage(src, prim, v.len())
        .ok()
        .flatten();
    let target = target.filter(|_| !crate::cook::model::leaf_cards(prim));
    if c.voxel > 0.0 && skinned {
        ch.skipped
            .push("not voxelised: it is skinned or morphed".into());
    }
    if c.voxel > 0.0 && !skinned {
        // Voxelised in model space, then brought back under the node:
        // positions by the placement's inverse, normals by that inverse's
        // inverse transpose, the placement's transpose.
        let place = placement_of(src, prim);
        let inverse = place.inverse();
        let normal_back = glam::Mat3::from_mat4(place).transpose();
        let mirrored = glam::Mat3::from_mat4(place).determinant() < 0.0;
        let placed: Vec<FVertex> = v
            .iter()
            .map(|x| FVertex {
                p: place.transform_point3(pos(x)).to_array(),
                ..*x
            })
            .collect();
        // The plan is made from the source's triangles, so a model within its
        // budget before voxelising has no target: its voxels still answer to
        // the budget, this primitive's share of it by source triangles.
        let voxel_target = target.map(|t| {
            if t != usize::MAX {
                t
            } else {
                (budget as usize * (idx.len() / 3))
                    .div_ceil(drawn_triangles(src).max(1))
                    .max(1)
            }
        });
        // The cubes keep the look's edge whatever the budget: the greedy
        // mesher already merges every coplanar face of one colour, and a
        // doubled edge turned a rolling meadow into steps 1.6 m high (walls,
        // not ground). Past the budget the model is drawn as voxelised and
        // the cook warns, as decimation does when the budget would cost the
        // shape. Only the 256-cell grid makes the edge coarser.
        let mut edge = c.voxel;
        for _ in 0..5 {
            match voxelise(
                &placed,
                idx,
                mirrored,
                &surface,
                edge,
                &c.palette,
                c.max_colors,
            ) {
                Some((nv, ni, count)) => {
                    ch.voxel_over = voxel_target
                        .filter(|&t| ni.len() / 3 > t)
                        .map(|t| (ni.len() / 3, t));
                    ch.distinct = nv
                        .iter()
                        .map(|x| x.c.map(f32::to_bits))
                        .collect::<std::collections::BTreeSet<_>>()
                        .len();
                    *sources = vec![0; nv.len()];
                    *v = nv
                        .into_iter()
                        .map(|x| FVertex {
                            p: inverse.transform_point3(pos(&x)).to_array(),
                            n: (normal_back * Vec3::from(x.n))
                                .normalize_or(Vec3::Y)
                                .to_array(),
                            ..x
                        })
                        .collect();
                    *idx = ni;
                    // Under a mirrored node the way back turns the winding:
                    // the mesh's own is counter-clockwise from outside, and
                    // the renderer takes a mirrored node's as clockwise.
                    if place.determinant() < 0.0 {
                        for t in idx.as_chunks_mut::<3>().0 {
                            t.swap(1, 2);
                        }
                    }
                    ch.voxel = Some((edge, count));
                    ch.normals = true;
                    ch.colors = true;
                    break;
                }
                // Past the 256-cell grid: coarser.
                None => edge *= 2.0,
            }
        }
        if ch.voxel.is_some() {
            ch.faces.1 = idx.len() / 3;
            return ch;
        }
        ch.skipped
            .push("not voxelised: wider than 256 voxels of 16 times the edge".into());
    }
    if let Some(t) = target.filter(|&t| t != usize::MAX) {
        decimate(v, idx, sources, t, error, c.normals, foliage.as_deref());
    }
    if c.bevel > 0.0 {
        let hard = match c.normals {
            Normals::Angle(a) => a,
            _ => 30.0,
        };
        let before = (v.clone(), idx.clone(), sources.clone());
        if let Some(b) = bevel(v, idx, sources, c.bevel, hard) {
            ch.bevel = Some(b);
            // The chamfers count against the budget: simplify the mesh
            // under them and bevel again.
            if let Some(t) = target.filter(|&t| t != usize::MAX)
                && idx.len() / 3 > t
            {
                (*v, *idx, *sources) = before;
                decimate(
                    v,
                    idx,
                    sources,
                    t.saturating_sub(b.1).max(t / 2),
                    error,
                    c.normals,
                    foliage.as_deref(),
                );
                ch.bevel = bevel(v, idx, sources, c.bevel, hard);
                if idx.len() / 3 > t {
                    decimate(v, idx, sources, t, error, c.normals, foliage.as_deref());
                    ch.skipped
                        .push("the chamfers were simplified to stay within the budget".into());
                }
            }
            if c.normals == Normals::Any {
                // The chamfers' own faces need normals: each its face's.
                shade(v, idx, sources, Normals::Angle(hard));
                ch.normals = true;
            }
        }
    }
    if c.bakes() {
        let flat = c.normals == Normals::Flat;
        if flat {
            unweld(v, idx, sources);
        }
        let mut colors: Vec<[f32; 4]> = if flat {
            let mut face: Vec<[f32; 4]> = v
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| surface.over([&t[0], &t[1], &t[2]]))
                .collect();
            if c.facet_angle > 0.0 {
                // A facet is one colour: its faces' mean, by area.
                let (of, normals) = facets(v, idx, c.facet_angle);
                let mut sum = vec![[0f32; 5]; normals.len()];
                for (f, m) in face.iter().enumerate() {
                    let a = cross(v, &idx[f * 3..f * 3 + 3]).length();
                    for k in 0..4 {
                        sum[of[f]][k] += m[k] * a;
                    }
                    sum[of[f]][4] += a;
                }
                for (f, m) in face.iter_mut().enumerate() {
                    let s = sum[of[f]];
                    if s[4] > 0.0 {
                        *m = [0, 1, 2, 3].map(|k| s[k] / s[4]);
                    }
                }
            }
            face.into_iter().flat_map(|m| [m; 3]).collect()
        } else {
            v.iter().map(|x| surface.at(x.uv, x.c)).collect()
        };
        ch.distinct = reduce(&mut colors, &c.palette, c.max_colors);
        for (x, col) in v.iter_mut().zip(colors) {
            x.c = col;
        }
        ch.colors = true;
    }
    if c.normals != Normals::Any {
        shade(v, idx, sources, c.normals);
        if c.normals == Normals::Flat && c.facet_angle > 0.0 {
            // Every face of a facet takes the facet's normal.
            let (of, normals) = facets(v, idx, c.facet_angle);
            for (i, x) in v.iter_mut().enumerate() {
                x.n = normals[of[i / 3]].normalize_or(Vec3::Y).to_array();
            }
        }
        ch.normals = true;
    }
    ch.faces.1 = idx.len() / 3;
    ch
}

/// The report's lines for a model's conformed primitives.
pub(in crate::cook) fn notes(c: &Conform, src: &GltfSource, changes: &[Changes]) -> Vec<String> {
    if changes.is_empty() {
        return Vec::new();
    }
    let (before, after): (usize, usize) = changes
        .iter()
        .fold((0, 0), |(a, b), x| (a + x.faces.0, b + x.faces.1));
    let changed = c.line.is_some()
        || src.segments.is_some()
        || changes.iter().any(|x| {
            x.faces.0 != x.faces.1
                || x.normals
                || x.colors
                || x.voxel.is_some()
                || x.bevel.is_some()
        });
    if !changed {
        return vec![format!("conform: {UNCHANGED}")];
    }
    let mut what = vec![format!("{before} → {after} triangles")];
    if let Some((detail, written)) = src.segments {
        what.push(format!(
            "built at {:.0} % of its segments for the budget ({written} drawn as written)",
            detail * 100.0
        ));
    }
    let (budget, name) = c.budget(src);
    let mut warning = None;
    if budget > 0 {
        let drawn = drawn_triangles(src);
        let plan = Plan::get(c, src);
        what.push(format!(
            "ArtShape.{name} {budget} ({drawn} drawn before{})",
            match plan.over {
                Some(_) => ", over budget",
                None if drawn > budget as usize => ", decimated",
                None => ", within",
            }
        ));
        if let Some(floor) = plan.over {
            warning = Some(format!(
                "conform: warning: over budget: ArtShape.{name} {budget} is not met without losing the shape: simplified as far as {} ({:.3} m) lets it, {floor} triangles drawn (ArtShape.silhouette sets the bound; a lighter source meets it)",
                plan.error.1, plan.error.0
            ));
        }
    }
    let over: Vec<(usize, usize)> = changes.iter().filter_map(|x| x.voxel_over).collect();
    if !over.is_empty() {
        let (drawn, share) = over.iter().fold((0, 0), |(a, b), &(d, s)| (a + d, b + s));
        let edge = changes
            .iter()
            .filter_map(|x| x.voxel)
            .map(|x| x.0)
            .fold(c.voxel, f32::max);
        warning = Some(format!(
            "conform: warning: over budget: ArtShape.{name} {budget}: its voxels of {edge} m draw {drawn} triangles where its share is {share}; the cubes keep their edge (a larger ArtShape.voxel, fewer colours or a smaller model meets it)"
        ));
    }
    if c.normals != Normals::Any {
        what.push(format!("normals {:?}", c.normals).to_lowercase());
    }
    let voxels: usize = changes.iter().filter_map(|x| x.voxel).map(|x| x.1).sum();
    if let Some(edge) = changes
        .iter()
        .filter_map(|x| x.voxel)
        .map(|x| x.0)
        .reduce(f32::max)
    {
        what.push(format!(
            "voxelised at {edge} m ({voxels} voxels{})",
            if edge > c.voxel {
                format!(", ArtShape.voxel {} coarsened to fit", c.voxel)
            } else {
                String::new()
            }
        ));
    }
    let (edges, added) = changes
        .iter()
        .filter_map(|x| x.bevel)
        .fold((0, 0), |(a, b), x| (a + x.0, b + x.1));
    if edges > 0 {
        what.push(format!(
            "bevel {} m on {edges} hard edges (+{added} triangles)",
            c.bevel
        ));
    }
    if c.bakes() {
        what.push(format!(
            "vertex colours baked, {} distinct ({}), materials drawn white without a base colour texture",
            changes.iter().map(|x| x.distinct).max().unwrap_or(0),
            if c.palette.is_empty() {
                format!("ArtPalette.maxColors {}", c.max_colors)
            } else {
                format!("on ArtPalette.colors' {}", c.palette.len())
            }
        ));
    }
    if let Some(l) = &c.line {
        what.push(format!("outline hull data for ArtLine width {}", l.width));
    }
    let mut out = vec![format!("conform: {}", what.join("; "))];
    out.extend(warning);
    let mut skipped: Vec<&String> = changes.iter().flat_map(|x| &x.skipped).collect();
    skipped.sort();
    skipped.dedup();
    out.extend(skipped.into_iter().map(|s| format!("conform: {s}")));
    out
}

/// Per cooked vertex, the area-weighted normal over every corner at its
/// position: the direction the outline hull extrudes along.
pub(in crate::cook) fn hull_normals(pos: &[[f32; 3]], idx: &[u32]) -> Vec<[f32; 3]> {
    let mut sum: BTreeMap<[u32; 3], Vec3> = BTreeMap::new();
    for t in idx.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|k| Vec3::from(pos[t[k] as usize]));
        let n = (b - a).cross(c - a);
        for &i in t {
            *sum.entry(pkey(pos[i as usize])).or_insert(Vec3::ZERO) += n;
        }
    }
    pos.iter()
        .map(|p| {
            sum.get(&pkey(*p))
                .copied()
                .unwrap_or(Vec3::Y)
                .normalize_or(Vec3::Y)
                .to_array()
        })
        .collect()
}

/// The `outline` section's header (the module docs give the layout).
pub(in crate::cook) fn hull_header(l: &Line, primitives: usize) -> Vec<u8> {
    let words: [u32; 8] = [
        1,
        l.width.to_bits(),
        l.color[0].to_bits(),
        l.color[1].to_bits(),
        l.color[2].to_bits(),
        l.place,
        l.distance.to_bits(),
        primitives as u32,
    ];
    words.iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vert(p: [f32; 3], uv: [f32; 2]) -> FVertex {
        FVertex {
            p,
            n: [0.0, 1.0, 0.0],
            uv,
            c: [1.0; 4],
            t: [0.0; 4],
            key: [0, 0],
        }
    }

    #[test]
    fn shade_smooth_crosses_uv_seams() {
        // Two triangles sharing edge (0,0,0)-(0,0,1) at a 90° fold, but with
        // disjoint UV coordinates (simulating an xatlas UV island seam).
        let mut v = vec![
            vert([0.0, 0.0, 0.0], [0.0, 0.0]),
            vert([0.0, 0.0, 1.0], [0.0, 0.5]),
            vert([1.0, 0.0, 0.0], [0.5, 0.0]),
            vert([0.0, 0.0, 0.0], [0.9, 0.9]),
            vert([0.0, 1.0, 0.0], [0.9, 1.0]),
            vert([0.0, 0.0, 1.0], [1.0, 0.9]),
        ];
        let mut idx = vec![0, 1, 2, 3, 4, 5];
        let mut src = vec![0, 1, 2, 3, 4, 5];
        shade(&mut v, &mut idx, &mut src, Normals::Smooth);
        assert_eq!(idx.len(), 6);
        let n0 = Vec3::from(v[0].n);
        let n3 = Vec3::from(v[3].n);
        assert!(
            n0.dot(n3) > 0.999,
            "smooth shading must cross UV seams: got {n0:?} vs {n3:?}"
        );
        v[3].key = [1, 0];
        smooth_normals(&mut v, &idx);
        assert_eq!(v[0].n, Vec3::Y.to_array());
        assert_eq!(v[3].n, Vec3::X.to_array());
        assert_eq!(v[1].n, v[5].n);
    }

    #[test]
    fn shade_smooth_keeps_thin_valid_triangles() {
        // A large bounding box [0, 10] with a thin valid triangle whose
        // thickness is sub-step on the u16 quantization grid. Smooth shading
        // must keep it intact rather than punching a hole in the surface.
        let mut v = vec![
            vert([0.0, 0.0, 0.0], [0.0, 0.0]),
            vert([10.0, 0.0, 0.0], [1.0, 0.0]),
            vert([10.0, 10.0, 0.0], [1.0, 1.0]),
            vert([1.0, 1.0, 0.0], [0.1, 0.1]),
            vert([1.0 + 1e-4, 1.0, 0.0], [0.1, 0.1]),
            vert([1.0, 1.0 + 1e-4, 0.0], [0.1, 0.1]),
        ];
        let mut idx = vec![0, 1, 2, 3, 4, 5];
        let mut src = vec![0, 1, 2, 3, 4, 5];
        shade(&mut v, &mut idx, &mut src, Normals::Smooth);
        assert_eq!(
            idx.len(),
            6,
            "smooth shading must not drop thin valid faces"
        );
    }
}
