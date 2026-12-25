//! A primitive's clusters as a directed acyclic graph (Karis, Stubbe and
//! Wihlidal, "Nanite: A Deep Dive", 2021), so each part of a mesh is drawn
//! at the detail its own place on the screen asks for.
//!
//! The full mesh's clusters are put in groups of neighbours. A group's
//! triangles are simplified as one with every vertex it shares with another
//! group held in place, and cut into clusters again: those stand in for the
//! ones they were made from. The new clusters are grouped afresh, so what
//! was a border is inside a group the next time round, until nothing more
//! can be simplified.
//!
//! A group states one error and one sphere, which the clusters it made read
//! as their own and the clusters it was made from as their parents'
//! (`og_render_data::meshlet::selected`). A group's error is at least, and
//! its sphere holds, those of every group below it, so seen from anywhere a
//! group shows at least the error of what it was made from: the clusters
//! drawn cover the surface once, and two groups drawn at different detail
//! meet in the same vertices ([`Dag::check`]).

use super::primitive::{FVertex, clusterize, dropped_pieces, simplify_attributes};
use glam::Vec3;
use og_bundle::format::{ClusterRow, LodRow, NONE};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Clusters simplified together. More of them leave fewer vertices held at
/// the borders, fewer follow the distance more closely.
const GROUP_CLUSTERS: usize = 8;

/// The share of a group's triangles its simplification aims for.
const GROUP_SHARE: f64 = 0.5;

/// A group that keeps more than this share is left as it is, to be tried
/// again among other neighbours.
const GROUP_STALLED: f64 = 0.85;

/// The share a group may keep for an error below the most allowed: more, and
/// it is simplified again with a larger one.
const GROUP_ENOUGH: f64 = 0.6;

/// How much larger each error tried is than the one before, and than what
/// the group shows already.
const ERROR_STEP: f32 = 2.0;

/// The first error tried for a group of the full mesh, as a share of its
/// size.
const ERROR_START: f32 = 1.0 / 1024.0;

/// How many times what the simplifier says a group's error may be before
/// another way of simplifying it is tried.
const SAID: f32 = 4.0;

/// How far a group is lit from the full mesh, as a length: this share of the
/// side of a square as large as its area by how far that turned. A bevel
/// can lose its shade while no point of it moves a pixel, and that is what
/// shows; at 0.1 a tower's stones are drawn whole from near.
const SHADED: f32 = 0.07;

/// What the clusters of one simplified group are selected by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Group {
    pub error: f32,
    pub center: Vec3,
    pub radius: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct Node {
    pub indices: Vec<u32>,
    /// Bounds and normal cone (`clusterize`).
    pub bounds: ClusterRow,
    /// The group that made it: `None` for the full mesh's.
    pub made: Option<u32>,
    /// The group it was simplified in: `None` where simplifying ended.
    pub parent: Option<u32>,
    /// The round that made it: 0 for the full mesh's.
    pub round: u32,
    /// Its place among the clusters one view draws: its index in the full
    /// mesh's, or that of one it stands in for. Errors grow along those, so
    /// no cut draws two clusters in one place.
    pub slot: u32,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Dag {
    /// The full mesh's clusters first.
    pub nodes: Vec<Node>,
    pub groups: Vec<Group>,
}

/// Position identity: seams part vertices, not points.
fn point(p: [f32; 3]) -> [u32; 3] {
    p.map(|a| (a + 0.0).to_bits())
}

/// What parts a vertex from another at its point, but its normal.
type Wedge = ([u32; 3], [u32; 2], [u32; 4], [u32; 2]);

fn wedge(v: &FVertex) -> Wedge {
    let bits = |a: f32| (a + 0.0).to_bits();
    (point(v.p), v.uv.map(bits), v.c.map(bits), v.key)
}

/// Per edge between two points, how many more triangles walk it one way than
/// the other: 0 inside a surface.
fn edges(points: &[u32], indices: &[u32]) -> HashMap<(u32, u32), i32> {
    let mut out = HashMap::new();
    for t in indices.as_chunks::<3>().0 {
        let p = t.map(|i| points[i as usize]);
        for k in 0..3 {
            let (a, b) = (p[k], p[(k + 1) % 3]);
            if a < b {
                *out.entry((a, b)).or_insert(0) += 1;
            } else if b < a {
                *out.entry((b, a)).or_insert(0) -= 1;
            }
        }
    }
    out
}

/// The points where `after` does not close `before`'s outline: an edge of
/// the outline between two held points must stay, and what else changes
/// must run along the mesh's own open border.
fn opened(
    points: &[u32],
    before: &[u32],
    after: &[u32],
    held: impl Fn(u32) -> bool,
    border: &HashSet<u32>,
) -> BTreeSet<u32> {
    let (old, new) = (edges(points, before), edges(points, after));
    let mut out = BTreeSet::new();
    for &(a, b) in old.keys().chain(new.keys()) {
        let was = old.get(&(a, b)).copied();
        if was.unwrap_or(0) == new.get(&(a, b)).copied().unwrap_or(0) {
            continue;
        }
        let kept = was.is_some_and(|n| n != 0) && held(a) && held(b);
        if kept || !border.contains(&a) || !border.contains(&b) {
            out.extend([a, b]);
        }
    }
    out
}

/// A sphere about `spheres`.
fn around(spheres: impl Iterator<Item = (Vec3, f32)> + Clone) -> (Vec3, f32) {
    let (lo, hi) = spheres
        .clone()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), (c, r)| {
            (lo.min(c - r), hi.max(c + r))
        });
    let center = (lo + hi) * 0.5;
    let radius = spheres.fold(0.0f32, |m, (c, r)| m.max(c.distance(center) + r));
    // Past the rounding of the projection that compares it with those inside.
    (center, radius * 1.0001)
}

struct Simplified {
    members: Vec<u32>,
    nodes: Vec<Node>,
    /// Per new cluster, the full mesh's points nearest it.
    samples: Vec<Vec<u32>>,
    /// Those points' distances.
    distances: Vec<(u32, f32)>,
    /// Per new cluster, the full mesh's triangles nearest it.
    faces: Vec<Vec<u32>>,
    /// How far it shades from them, as a length ([`SHADED`]).
    shaded: f32,
}

/// A triangle of the full mesh as it is lit.
struct Lit {
    center: Vec3,
    area: f32,
    normal: Vec3,
}

impl Dag {
    /// `v`: the vertices as the runtime decodes them; `full`: the full
    /// mesh's triangles; `locks`: vertices that never move (empty: none);
    /// `max_error`: the most error, in the mesh's units, worth making;
    /// `shade`: the normals a group's corners take in place of their own
    /// ([`Dag::reshade`]). The answer is the same on any number of `threads`.
    pub(crate) fn build(
        v: &[FVertex],
        full: &[u32],
        locks: &[bool],
        max_error: f32,
        threads: usize,
        shade: &(impl Fn(&[u32]) -> Vec<Option<Vec3>> + Sync),
    ) -> Dag {
        let pos: Vec<[f32; 3]> = v.iter().map(|v| v.p).collect();
        // Per vertex, its point: the first vertex at its position.
        let mut first = HashMap::new();
        let points: Vec<u32> = (0..v.len() as u32)
            .map(|i| *first.entry(point(pos[i as usize])).or_insert(i))
            .collect();
        let border: HashSet<u32> = edges(&points, full)
            .into_iter()
            .filter(|(_, n)| *n != 0)
            .flat_map(|((a, b), _)| [a, b])
            .collect();
        // The vertices that differ in their normals alone.
        let mut alike: HashMap<_, Vec<u32>> = HashMap::new();
        for &i in full.iter().collect::<BTreeSet<_>>() {
            alike.entry(wedge(&v[i as usize])).or_default().push(i);
        }
        let mut dag = Dag::default();
        let mut samples: Vec<Vec<u32>> = Vec::new();
        let mut faces: Vec<Vec<u32>> = Vec::new();
        let mut lit: Vec<Lit> = Vec::with_capacity(full.len() / 3);
        let mut sampled = vec![false; v.len()];
        for (indices, bounds) in cut(&pos, full) {
            samples.push(
                indices
                    .iter()
                    .map(|&i| points[i as usize])
                    .filter(|&p| !std::mem::replace(&mut sampled[p as usize], true))
                    .collect(),
            );
            faces.push(
                (0..indices.len() as u32 / 3)
                    .map(|t| lit.len() as u32 + t)
                    .collect(),
            );
            lit.extend(indices.as_chunks::<3>().0.iter().map(|t| {
                let [a, b, c] = t.map(|i| Vec3::from(pos[i as usize]));
                Lit {
                    center: (a + b + c) / 3.0,
                    area: (b - a).cross(c - a).length() * 0.5,
                    normal: (t.iter().map(|&i| Vec3::from(v[i as usize].n)).sum::<Vec3>())
                        .normalize_or_zero(),
                }
            }));
            dag.nodes.push(Node {
                indices,
                bounds,
                made: None,
                parent: None,
                round: 0,
                slot: dag.nodes.len() as u32,
            });
        }
        let mut round = 0;
        let mut open: Vec<u32> = (0..dag.nodes.len() as u32).collect();
        let mut size = GROUP_CLUSTERS;
        let mut owner = vec![0u32; v.len()];
        // Per group, those below it; per point, the groups that replaced a
        // cluster drawing it.
        let mut below_of: Vec<HashSet<u32>> = Vec::new();
        let mut replaced: Vec<Vec<u32>> = vec![Vec::new(); v.len()];
        while open.len() > 1 {
            let grouped = partition(&dag.nodes, &open, &points, &pos, size);
            // A point two groups draw is held.
            const NONE: u32 = u32::MAX;
            const SHARED: u32 = u32::MAX - 1;
            owner.fill(NONE);
            for (g, members) in grouped.iter().enumerate() {
                for &m in members {
                    for &i in &dag.nodes[m as usize].indices {
                        let o = &mut owner[points[i as usize] as usize];
                        *o = match *o {
                            NONE => g as u32,
                            own if own == g as u32 => own,
                            _ => SHARED,
                        };
                    }
                }
            }
            // So is one that a cluster replaced before draws, unless the
            // group stands in for that cluster too: a view can draw it still.
            let simplify = |members: &Vec<u32>| {
                let within = below(&dag.nodes, &below_of, members);
                let held = |p: u32| {
                    owner[p as usize] == SHARED
                        || replaced[p as usize].iter().any(|g| !within.contains(g))
                };
                let from = (members.iter())
                    .filter_map(|&m| dag.nodes[m as usize].made)
                    .fold(0.0f32, |e, g| e.max(dag.groups[g as usize].error));
                simplify_group(
                    v, &pos, &points, &alike, &dag.nodes, &samples, members, locks, &held, &border,
                    from, max_error, &faces, &lit, shade,
                )
            };
            let made = crate::cook::each(&grouped, threads, simplify);
            // What this round's coarsest cut has dropped whole counts by its
            // size (`level_error`).
            let coarsest: Vec<u32> = grouped
                .iter()
                .zip(&made)
                .flat_map(|(members, s)| match s {
                    Some(s) => s.nodes.iter().collect::<Vec<_>>(),
                    None => members.iter().map(|&m| &dag.nodes[m as usize]).collect(),
                })
                .flat_map(|n| n.indices.iter().copied())
                .collect();
            let dropped = dropped_pieces(&pos, full, &coarsest);
            let under = |m: &u32| dag.nodes[*m as usize].made.map(|g| dag.groups[g as usize]);
            let error = |members: &[u32], s: &Simplified| {
                let own = s.distances.iter().fold(0.0f32, |worst, &(p, d)| {
                    let size = dropped.get(&pos[p as usize].map(f32::to_bits));
                    worst.max(d.min(size.copied().unwrap_or(f32::INFINITY)))
                });
                let shown = own.max(s.shaded);
                let shown = (members.iter().filter_map(under)).fold(shown, |e, g| e.max(g.error));
                (own, shown)
            };
            let made: Vec<Option<(Simplified, Group)>> = grouped
                .iter()
                .zip(made)
                .map(|(members, first)| {
                    let s = first?;
                    let (own, e) = error(members, &s);
                    // (More clusters than it replaces would have no slots.)
                    if own > max_error || s.nodes.len() > members.len() {
                        return None;
                    }
                    let (center, radius) = around(members.iter().map(|m| {
                        under(m).map_or_else(
                            || {
                                let b = &dag.nodes[*m as usize].bounds;
                                (Vec3::new(b.center_x, b.center_y, b.center_z), b.radius)
                            },
                            |g| (g.center, g.radius),
                        )
                    }));
                    let group = Group {
                        error: e,
                        center,
                        radius,
                    };
                    Some((s, group))
                })
                .collect();
            let mut next = Vec::new();
            let mut progress = false;
            round += 1;
            for (members, accepted) in grouped.iter().zip(made) {
                let Some((s, group)) = accepted else {
                    next.extend_from_slice(members);
                    continue;
                };
                progress = true;
                below_of.push(below(&dag.nodes, &below_of, members));
                let g = dag.groups.len() as u32;
                dag.groups.push(group);
                let mut slots = Vec::with_capacity(s.members.len());
                for m in s.members {
                    slots.push(dag.nodes[m as usize].slot);
                    for &i in &dag.nodes[m as usize].indices {
                        let r = &mut replaced[points[i as usize] as usize];
                        if r.last() != Some(&g) {
                            r.push(g);
                        }
                    }
                    dag.nodes[m as usize].parent = Some(g);
                    samples[m as usize] = Vec::new();
                    faces[m as usize] = Vec::new();
                }
                for (((node, at), lit), slot) in
                    s.nodes.into_iter().zip(s.samples).zip(s.faces).zip(slots)
                {
                    next.push(dag.nodes.len() as u32);
                    dag.nodes.push(Node {
                        made: Some(g),
                        round,
                        slot,
                        ..node
                    });
                    samples.push(at);
                    faces.push(lit);
                }
            }
            open = next;
            if progress {
                size = GROUP_CLUSTERS;
            } else if grouped.len() > 1 {
                round -= 1;
                // Held borders may be all that stands in the way.
                size *= 4;
            } else {
                break;
            }
        }
        dag
    }

    /// Gives the corners each group made to `f` as one surface, to name
    /// other vertices at the same points.
    pub(crate) fn reshade(&mut self, mut f: impl FnMut(&mut [u32])) {
        // (A group's clusters are made together.)
        let made = self.nodes.partition_point(|n| n.made.is_none());
        for own in self.nodes[made..].chunk_by_mut(|a, b| a.made == b.made) {
            let mut corners: Vec<u32> = own.iter().flat_map(|n| &n.indices).copied().collect();
            f(&mut corners);
            let mut rest = &corners[..];
            for n in own {
                let (indices, after) = rest.split_at(n.indices.len());
                n.indices.copy_from_slice(indices);
                rest = after;
            }
        }
    }

    /// The triangles left where nothing simplifies further.
    pub(crate) fn coarsest(&self) -> usize {
        let left = self.nodes.iter().filter(|n| n.parent.is_none());
        left.map(|n| n.indices.len() / 3).sum()
    }

    /// Its blob rows and indices, the full mesh's first. `sphere` is about
    /// the whole mesh; `shares` are what a device without the meshlet path
    /// asks of each whole level, as shares of the full mesh's triangles
    /// (halving past the last).
    pub(crate) fn rows(
        &self,
        sphere: (Vec3, f32),
        shares: &[f32],
    ) -> (Vec<LodRow>, Vec<ClusterRow>, Vec<u32>) {
        // How many triangles a cut at each group's error draws.
        let mut steps: BTreeMap<u32, i64> = BTreeMap::new();
        let mut full = 0i64;
        for n in &self.nodes {
            let count = n.indices.len() as i64 / 3;
            // (Errors are not negative: their bits sort as they do.)
            let at = |g: u32| self.groups[g as usize].error.to_bits();
            match n.made {
                Some(g) => *steps.entry(at(g)).or_insert(0) += count,
                None => full += count,
            }
            if let Some(g) = n.parent {
                *steps.entry(at(g)).or_insert(0) -= count;
            }
        }
        let cuts: Vec<(f32, i64)> = (steps.into_iter())
            .scan(full, |left, (e, step)| {
                *left += step;
                Some((f32::from_bits(e), *left))
            })
            .collect();
        // Where each whole level is cut, while that leaves fewer triangles.
        let rounds = self.nodes.last().map_or(0, |n| n.round as usize);
        let mut errors = vec![0.0];
        let mut share = 1.0;
        while errors.len() <= rounds.min(og_render_data::lod::MAX_LOD_LEVELS - 1) {
            share = shares.get(errors.len()).copied().unwrap_or(share * 0.5);
            let above = errors[errors.len() - 1];
            let enough = |c: &&(f32, i64)| c.1 as f32 <= full as f32 * share;
            let mut coarser = cuts.iter().filter(|c| c.0 > above);
            // (None is enough: as far as it goes.)
            match coarser.clone().find(enough).or(coarser.next_back()) {
                Some(cut) => errors.push(cut.0),
                None => break,
            }
        }
        let last = errors.len() as u32 - 1;
        let mut lods: Vec<LodRow> = Vec::new();
        let mut clusters = Vec::with_capacity(self.nodes.len());
        let mut indices = Vec::new();
        for (k, error) in (0..).zip(errors) {
            let (index_first, cluster_first) = (indices.len() as u32, clusters.len() as u32);
            for n in self.nodes.iter().filter(|n| n.round.min(last) == k) {
                let of = |g: Option<u32>, none: f32| {
                    let whole = Group {
                        error: none,
                        center: sphere.0,
                        radius: sphere.1,
                    };
                    g.map_or(whole, |g| self.groups[g as usize])
                };
                let (own, parent) = (of(n.made, 0.0), of(n.parent, f32::MAX));
                clusters.push(ClusterRow {
                    index_first: indices.len() as u32,
                    error: own.error,
                    error_center_x: own.center.x,
                    error_center_y: own.center.y,
                    error_center_z: own.center.z,
                    error_radius: own.radius,
                    parent_error: parent.error,
                    parent_center_x: parent.center.x,
                    parent_center_y: parent.center.y,
                    parent_center_z: parent.center.z,
                    parent_radius: parent.radius,
                    slot: n.slot,
                    ..n.bounds
                });
                indices.extend_from_slice(&n.indices);
            }
            lods.push(LodRow {
                index_first,
                index_count: indices.len() as u32 - index_first,
                error,
                cluster_first,
                cluster_count: clusters.len() as u32 - cluster_first,
                material: NONE,
                leaf_scale: 1.0,
            });
        }
        (lods, clusters, indices)
    }

    /// Whether every cut a view can select covers the surface once and
    /// closes: each group shows at least the error of every group below it
    /// from anywhere, and its triangles have the outline of those they
    /// stand in for, but along the mesh's own open border.
    #[cfg(test)]
    pub(crate) fn check(&self, v: &[FVertex]) -> Result<(), String> {
        let mut first = HashMap::new();
        let points: Vec<u32> = (0..v.len() as u32)
            .map(|i| *first.entry(point(v[i as usize].p)).or_insert(i))
            .collect();
        let of = |g: usize, parent: bool| {
            let at = move |n: &&Node| (if parent { n.parent } else { n.made }) == Some(g as u32);
            self.nodes.iter().filter(at)
        };
        let full: Vec<u32> = (self.nodes.iter().filter(|n| n.made.is_none()))
            .flat_map(|n| n.indices.iter().copied())
            .collect();
        let border: HashSet<u32> = edges(&points, &full)
            .into_iter()
            .filter(|(_, n)| *n != 0)
            .flat_map(|((a, b), _)| [a, b])
            .collect();
        let mut drawn: HashMap<u32, Vec<u32>> = HashMap::new();
        let mut above_of = vec![BTreeSet::new(); self.groups.len()];
        let mut below_of = above_of.clone();
        for (k, n) in self.nodes.iter().enumerate() {
            for &i in &n.indices {
                let at = drawn.entry(points[i as usize]).or_default();
                if at.last() != Some(&(k as u32)) {
                    at.push(k as u32);
                }
            }
            if let (Some(made), Some(parent)) = (n.made, n.parent) {
                above_of[made as usize].insert(parent);
                below_of[parent as usize].insert(made);
            }
        }
        for (g, group) in self.groups.iter().enumerate() {
            let below: Vec<&Node> = of(g, true).collect();
            let above: Vec<&Node> = of(g, false).collect();
            if below.is_empty() || above.is_empty() {
                return Err(format!("group {g} stands in for nothing"));
            }
            for lower in below.iter().filter_map(|n| n.made) {
                let l = self.groups[lower as usize];
                let inside = l.center.distance(group.center) + l.radius <= group.radius;
                if l.error > group.error || !inside {
                    return Err(format!(
                        "group {g} can show less than group {lower} below it"
                    ));
                }
            }
            let slots: HashSet<u32> = below.iter().map(|n| n.slot).collect();
            let taken: HashSet<u32> = above.iter().map(|n| n.slot).collect();
            if taken.len() < above.len() || !taken.is_subset(&slots) {
                return Err(format!("group {g} draws where another cluster does"));
            }
            let all = |nodes: &[&Node]| -> Vec<u32> {
                nodes
                    .iter()
                    .flat_map(|n| n.indices.iter().copied())
                    .collect()
            };
            let (before, after) = (all(&below), all(&above));
            // What any cluster neither above nor below the group draws can
            // be beside it.
            let mut kin = HashSet::from([g as u32]);
            for up in [true, false] {
                let mut stack = vec![g as u32];
                while let Some(k) = stack.pop() {
                    for &n in if up {
                        &above_of[k as usize]
                    } else {
                        &below_of[k as usize]
                    } {
                        if kin.insert(n) {
                            stack.push(n);
                        }
                    }
                }
            }
            let held = |p: u32| {
                drawn[&p].iter().any(|&n| {
                    let n = &self.nodes[n as usize];
                    !n.made.is_some_and(|g| kin.contains(&g))
                        && !n.parent.is_some_and(|g| kin.contains(&g))
                })
            };
            let gaps = opened(&points, &before, &after, held, &border);
            if !gaps.is_empty() {
                return Err(format!(
                    "group {g} opens the surface at {} points",
                    gaps.len()
                ));
            }
        }
        Ok(())
    }
}

/// The groups below the one that `members` make, `of` each group so far.
fn below(nodes: &[Node], of: &[HashSet<u32>], members: &[u32]) -> HashSet<u32> {
    (members.iter())
        .filter_map(|&m| nodes[m as usize].made)
        .flat_map(|g| of[g as usize].iter().copied().chain([g]))
        .collect()
}

/// `indices` as clusters with their own index lists.
fn cut(pos: &[[f32; 3]], indices: &[u32]) -> Vec<(Vec<u32>, ClusterRow)> {
    let (ordered, rows) = clusterize(pos, indices);
    rows.into_iter()
        .map(|r| {
            let at = r.index_first as usize;
            let own = ordered[at..at + r.triangle_count as usize * 3].to_vec();
            (own, r)
        })
        .collect()
}

/// `open` in groups of about `size` neighbours.
fn partition(
    nodes: &[Node],
    open: &[u32],
    points: &[u32],
    pos: &[[f32; 3]],
    size: usize,
) -> Vec<Vec<u32>> {
    if open.len() <= size {
        return vec![open.to_vec()];
    }
    // Clusters either side of a seam share its points.
    let mut indices = Vec::new();
    let mut counts = Vec::new();
    for &n in open {
        let own = &nodes[n as usize].indices;
        indices.extend(own.iter().map(|&i| points[i as usize]));
        counts.push(own.len() as u32);
    }
    let adapter = meshopt::VertexDataAdapter::new(bytemuck::cast_slice(pos), 12, 0)
        .expect("three floats per position");
    let mut of = vec![0u32; open.len()];
    let n = meshopt::partition_clusters_with_positions(&mut of, &indices, &counts, &adapter, size);
    let mut out = vec![Vec::new(); n];
    for (&node, &g) in open.iter().zip(&of) {
        out[g as usize].push(node);
    }
    out.retain(|g| !g.is_empty());
    out
}

#[allow(clippy::too_many_arguments)]
fn simplify_group(
    v: &[FVertex],
    pos: &[[f32; 3]],
    points: &[u32],
    alike: &HashMap<Wedge, Vec<u32>>,
    nodes: &[Node],
    samples: &[Vec<u32>],
    members: &[u32],
    locks: &[bool],
    held: &impl Fn(u32) -> bool,
    border: &HashSet<u32>,
    from: f32,
    max_error: f32,
    faces: &[Vec<u32>],
    lit: &[Lit],
    shade: &impl Fn(&[u32]) -> Vec<Option<Vec3>>,
) -> Option<Simplified> {
    let merged: Vec<u32> = members
        .iter()
        .flat_map(|&m| nodes[m as usize].indices.iter().copied())
        .collect();
    let target = (merged.len() as f64 * GROUP_SHARE) as usize / 3 * 3;
    let (lo, hi) = (merged.iter().map(|&i| Vec3::from(pos[i as usize])))
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p), hi.max(p))
        });
    let extent = (hi - lo).max_element();
    if extent <= 0.0 {
        return None;
    }
    // From an error little over what the group shows already, up until it
    // loses enough, so there is something to draw at the distances between.
    let start = (from * ERROR_STEP).max(extent * ERROR_START);
    let reduce = |welded: bool, across: bool| -> Option<(Vec<u32>, f32)> {
        // The simplifier's cost is its vertices': the group's alone.
        let mut local = BTreeMap::new();
        let mut sources = Vec::new();
        let own: Vec<u32> = merged
            .iter()
            .map(|&i| {
                let i = if welded {
                    alike[&wedge(&v[i as usize])][0]
                } else {
                    i
                };
                *local.entry(i).or_insert_with(|| {
                    sources.push(i);
                    sources.len() as u32 - 1
                })
            })
            .collect();
        let vertices: Vec<FVertex> = sources.iter().map(|&i| v[i as usize]).collect();
        let adapter = meshopt::VertexDataAdapter::new(
            bytemuck::cast_slice(&vertices),
            std::mem::size_of::<FVertex>(),
            0,
        )
        .expect("positions lead the vertex");
        let mut stay: Vec<bool> = sources
            .iter()
            .map(|&i| held(points[i as usize]) || locks.get(i as usize).copied().unwrap_or(false))
            .collect();
        let none = meshopt::SimplifyOptions::None;
        let mut limit = start.min(max_error);
        loop {
            let bound = limit / extent;
            let indices = if across {
                simplify_attributes(&vertices, &own, target, bound, none, &stay, 0.0).0
            } else {
                meshopt::simplify_with_locks(&own, &adapter, &stay, target, bound, none, None)
            };
            let last = limit >= max_error;
            let enough = if last { GROUP_STALLED } else { GROUP_ENOUGH };
            if indices.is_empty() {
                return None;
            }
            if indices.len() as f64 > own.len() as f64 * enough {
                if last {
                    return None;
                }
                limit = (limit * ERROR_STEP).min(max_error);
                continue;
            }
            let reduced: Vec<u32> = indices.iter().map(|&i| sources[i as usize]).collect();
            // A collapse beside a non-manifold edge can open the surface:
            // its points are held too, and the group simplified again.
            let gaps = opened(points, &merged, &reduced, held, border);
            if gaps.is_empty() {
                return Some((reduced, limit));
            }
            let mut more = false;
            for (s, &i) in stay.iter_mut().zip(&sources) {
                let gap = gaps.contains(&points[i as usize]);
                more |= gap && !*s;
                *s |= gap;
            }
            if !more {
                return None;
            }
        }
    };
    // No way of simplifying is best everywhere, and what the simplifier
    // says of its error can be a twentieth of it (a thin tube's open end
    // slides along it): hard edges that do not hold it first, then ones
    // that do, then collapses across the seams, until one's error is what
    // it says; else the one whose is least.
    let mut best: Option<(Simplified, f32)> = None;
    for (welded, across) in [(true, false), (false, false), (true, true)] {
        let Some((mut reduced, limit)) = reduce(welded, across) else {
            continue;
        };
        if welded {
            // Each corner takes the normal nearest its new face again.
            for t in reduced.as_chunks_mut::<3>().0 {
                let [a, b, c] = t.map(|i| Vec3::from(pos[i as usize]));
                let face = (b - a).cross(c - a);
                for i in t {
                    let turn = |i: u32| Vec3::from(v[i as usize].n).dot(face);
                    *i = (alike[&wedge(&v[*i as usize])].iter().copied())
                        .reduce(|a, b| if turn(b) > turn(a) { b } else { a })
                        .expect("the vertex itself");
                }
            }
        }
        let s = measure(v, pos, points, samples, members, reduced, faces, lit, shade);
        let worst = s.distances.iter().map(|d| d.1).fold(0.0, f32::max);
        if best.as_ref().is_none_or(|b| worst < b.1) {
            best = Some((s, worst));
        }
        if worst <= limit * SAID {
            break;
        }
    }
    best.map(|b| b.0)
}

/// The clusters of `reduced`, which stands in for `members`, and how far the
/// full mesh's points that those stood for are from it.
#[allow(clippy::too_many_arguments)]
fn measure(
    v: &[FVertex],
    pos: &[[f32; 3]],
    points: &[u32],
    samples: &[Vec<u32>],
    members: &[u32],
    reduced: Vec<u32>,
    faces: &[Vec<u32>],
    lit: &[Lit],
    shade: &impl Fn(&[u32]) -> Vec<Option<Vec3>>,
) -> Simplified {
    let made: Vec<Node> = cut(pos, &reduced)
        .into_iter()
        .map(|(indices, bounds)| Node {
            indices,
            bounds,
            made: None,
            parent: None,
            round: 0,
            slot: 0,
        })
        .collect();
    let mut on = HashMap::new();
    // Per triangle, its cluster and its corners.
    let mut of = Vec::with_capacity(reduced.len() / 3);
    let mut corners = Vec::with_capacity(reduced.len() / 3);
    for (k, n) in made.iter().enumerate() {
        for t in n.indices.as_chunks::<3>().0 {
            for &i in t {
                on.entry(points[i as usize]).or_insert(k);
            }
            of.push(k);
            corners.push(t.map(|i| Vec3::from(pos[i as usize])));
        }
    }
    let surface = og_bake::bvh::Bvh::new(corners);
    let mut at = vec![Vec::new(); made.len()];
    let mut distances = Vec::new();
    for &p in members.iter().flat_map(|&m| &samples[m as usize]) {
        if let Some(&k) = on.get(&p) {
            at[k].push(p);
            continue;
        }
        let nearest = surface.nearest(Vec3::from(pos[p as usize]), f32::INFINITY);
        let (k, distance) = nearest.map_or((0, f32::INFINITY), |n| {
            (of[n.triangle as usize], n.distance)
        });
        at[k].push(p);
        distances.push((p, distance));
    }
    let shown: Vec<u32> = made
        .iter()
        .flat_map(|n| n.indices.iter().copied())
        .collect();
    let normals: Vec<Vec3> = (shade(&shown).into_iter().zip(&shown))
        .map(|(n, &i)| n.unwrap_or(Vec3::from(v[i as usize].n)))
        .collect();
    let mut nearest = vec![Vec::new(); made.len()];
    let mut turned = 0.0;
    for &f in members.iter().flat_map(|&m| &faces[m as usize]) {
        let from = &lit[f as usize];
        let Some(n) = surface.nearest(from.center, f32::INFINITY) else {
            continue;
        };
        let at = n.triangle as usize;
        let [a, b, c] = [0, 1, 2].map(|k| normals[at * 3 + k]);
        let normal = (a * (1.0 - n.u - n.v) + b * n.u + c * n.v).normalize_or_zero();
        turned += normal.distance_squared(from.normal) * from.area;
        nearest[of[at]].push(f);
    }
    Simplified {
        members: members.to_vec(),
        nodes: made,
        samples: at,
        distances,
        faces: nearest,
        shaded: turned.sqrt() * SHADED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bumpy ball whose UVs part along a meridian.
    fn ball() -> (Vec<FVertex>, Vec<u32>) {
        let (nu, nv) = (128u32, 64u32);
        let mut v = Vec::new();
        for j in 0..=nv {
            for i in 0..=nu {
                let t = j as f32 / nv as f32 * std::f32::consts::PI;
                let f = (i % nu) as f32 / nu as f32 * std::f32::consts::TAU;
                let ring = if j == 0 || j == nv { 0.0 } else { t.sin() };
                let n = Vec3::new(ring * f.cos(), t.cos(), ring * f.sin());
                v.push(FVertex {
                    p: (n * (1.0 + 0.04 * (9.0 * f).sin() * ring * (7.0 * t).sin())).to_array(),
                    n: n.to_array(),
                    uv: [i as f32 / nu as f32, j as f32 / nv as f32],
                    c: [1.0; 4],
                    ..Default::default()
                });
            }
        }
        let mut full = Vec::new();
        for j in 0..nv {
            for i in 0..nu {
                let a = j * (nu + 1) + i;
                let c = a + nu + 1;
                if j > 0 {
                    full.extend([a, a + 1, c]);
                }
                if j + 1 < nv {
                    full.extend([a + 1, c + 1, c]);
                }
            }
        }
        (v, full)
    }

    fn volume(v: &[FVertex], indices: &[u32]) -> f32 {
        let at = |i: u32| Vec3::from(v[i as usize].p);
        (indices.as_chunks::<3>().0.iter())
            .map(|&[a, b, c]| at(a).dot(at(b).cross(at(c))) / 6.0)
            .sum()
    }

    #[test]
    fn a_cut_seen_from_anywhere_covers_the_surface_once_without_a_crack() {
        let (v, full) = ball();
        let dag = Dag::build(&v, &full, &[], 0.1, 2, &|c| vec![None; c.len()]);
        dag.check(&v).unwrap();
        let mut first = HashMap::new();
        let points: Vec<u32> = (0..v.len() as u32)
            .map(|i| *first.entry(point(v[i as usize].p)).or_insert(i))
            .collect();
        let whole = volume(&v, &full);
        let mut mixed = 0;
        for k in 0..64 {
            let away = 1.1 * 1.12f32.powi(k);
            let a = k as f32 * 2.4;
            let eye = Vec3::new(a.sin(), (k % 7) as f32 * 0.3 - 0.9, a.cos()).normalize() * away;
            // A pixel covers a four-hundredth of the distance.
            let shows = |g: u32| {
                let g = dag.groups[g as usize];
                let d = g.center.distance(eye) - g.radius;
                g.error > 0.0 && (d <= 0.0 || g.error * 400.0 >= d)
            };
            let drawn: Vec<&Node> = (dag.nodes.iter())
                .filter(|n| !n.made.is_some_and(shows) && n.parent.is_none_or(shows))
                .collect();
            let cut: Vec<u32> = drawn
                .iter()
                .flat_map(|n| n.indices.iter().copied())
                .collect();
            assert!(
                edges(&points, &cut).values().all(|&n| n == 0),
                "a crack from {eye}"
            );
            let part = volume(&v, &cut) / whole;
            assert!((0.9..1.1).contains(&part), "{part} of the ball from {eye}");
            let full = drawn.iter().any(|n| n.made.is_none());
            mixed += usize::from(full && drawn.iter().any(|n| n.made.is_some()));
        }
        assert!(
            mixed > 4,
            "{mixed} cuts met the full mesh beside a coarser part"
        );
        assert!(dag.nodes.last().is_some_and(|n| n.parent.is_none()));
    }

    #[test]
    fn a_broken_dag_does_not_pass() {
        let (v, full) = ball();
        let dag = Dag::build(&v, &full, &[], 0.1, 2, &|c| vec![None; c.len()]);
        let made = dag.nodes.iter().position(|n| n.made.is_some()).unwrap();
        let mut hole = dag.clone();
        hole.nodes[made].indices.truncate(3);
        assert!(hole.check(&v).unwrap_err().contains("opens"));
        let above = dag
            .nodes
            .iter()
            .find(|n| n.made.is_some() && n.parent.is_some())
            .unwrap();
        let (lower, upper) = (above.made.unwrap() as usize, above.parent.unwrap() as usize);
        let mut nearer = dag.clone();
        nearer.groups[upper].error = dag.groups[lower].error * 0.5;
        assert!(nearer.check(&v).unwrap_err().contains("less than"));
        let mut aside = dag.clone();
        aside.groups[upper].center += Vec3::X;
        assert!(aside.check(&v).unwrap_err().contains("less than"));
    }
}
