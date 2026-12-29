//! Paths: synchronous and time-sliced A* over polygons (both intra-tile edges
//! and cross-tile clipped `ExtLink` portals + off-mesh links), the funnel
//! through shared portals, and walking the surface (`move_along`).

use super::*;
use og_core::bytes::{ByteReader, ByteWriter};

/// Default total A* polygon expansions budgeted per tick across all sliced
/// navmesh queries in `og.nav`.
pub const NODE_BUDGET_PER_TICK: u32 = 4096;

/// Reusable A* scratch buffers for [`NavMesh::find_path_filtered_with_scratch`],
/// eliminating per-query `BTreeMap` and `BinaryHeap` allocations via generation stamps.
#[derive(Clone, Debug, Default)]
pub struct PathScratch {
    tile_offsets: Vec<usize>,
    g_stamp: Vec<u32>,
    closed_stamp: Vec<u32>,
    via_stamp: Vec<u32>,
    g_cost: Vec<f32>,
    parent: Vec<PolyRef>,
    entry_pos: Vec<Vec3>,
    via: Vec<(u32, bool)>,
    epoch: u32,
    open: BinaryHeap<Reverse<(u32, u32, PolyRef)>>,
}

impl PathScratch {
    fn prepare(&mut self, mesh: &NavMesh) {
        self.tile_offsets.clear();
        let mut total = 0usize;
        for tile in &mesh.tiles {
            self.tile_offsets.push(total);
            total += tile.polys.len();
        }
        if self.g_stamp.len() < total {
            self.g_stamp.resize(total, 0);
            self.closed_stamp.resize(total, 0);
            self.via_stamp.resize(total, 0);
            self.g_cost.resize(total, 0.0);
            self.parent.resize(total, NONE);
            self.entry_pos.resize(total, Vec3::ZERO);
            self.via.resize(total, (0, false));
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.g_stamp.fill(0);
            self.closed_stamp.fill(0);
            self.via_stamp.fill(0);
            self.epoch = 1;
        }
        self.open.clear();
    }

    #[inline]
    fn idx(&self, r: PolyRef) -> usize {
        let (_, t, p) = split_ref(r);
        self.tile_offsets[t] + p
    }
}

/// Progress status of a time-sliced A* path query ([`SlicedPathQuery`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlicedStatus {
    InProgress = 0,
    Complete = 1,
    Failed = 2,
}

impl SlicedStatus {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => SlicedStatus::Complete,
            2 => SlicedStatus::Failed,
            _ => SlicedStatus::InProgress,
        }
    }
}

/// Persistent, deterministic time-sliced A* pathfinding state (Detour
/// `initSlicedFindPath` / `updateSlicedFindPath` / `finalizeSlicedFindPath`).
/// Produces bit-identical [`MeshPath`] results to un-sliced A*, and serializes
/// cleanly into `og.nav` snapshots.
#[derive(Clone, Debug)]
pub struct SlicedPathQuery {
    pub start: Vec3,
    pub end: Vec3,
    pub start_ref: PolyRef,
    pub end_ref: PolyRef,
    pub start_pt: Vec3,
    pub end_pt: Vec3,
    pub filter: Filter,
    pub mesh_version: u64,
    pub status: SlicedStatus,
    pub seq: u32,
    pub expanded: u32,
    pub best_dist: f32,
    pub best_ref: PolyRef,
    pub found: bool,
    pub any_via: bool,
    open: BinaryHeap<Reverse<(u32, u32, PolyRef)>>,
    g_cost: BTreeMap<PolyRef, f32>,
    parent: BTreeMap<PolyRef, PolyRef>,
    entry_pos: BTreeMap<PolyRef, Vec3>,
    closed: BTreeSet<PolyRef>,
    via: BTreeMap<PolyRef, (u32, bool)>,
}

impl SlicedPathQuery {
    /// Serializes this sliced query deterministically into `w` (sorted heap).
    pub(crate) fn write(&self, w: &mut ByteWriter<'_>) {
        w.vec3(self.start);
        w.vec3(self.end);
        w.u64(self.start_ref);
        w.u64(self.end_ref);
        w.vec3(self.start_pt);
        w.vec3(self.end_pt);
        w.u32(self.filter.costs.len() as u32);
        for &c in &self.filter.costs {
            w.f32(c);
        }
        w.u64(self.filter.excluded);
        w.u64(self.mesh_version);
        w.u8(self.status as u8);
        w.u32(self.seq);
        w.u32(self.expanded);
        w.f32(self.best_dist);
        w.u64(self.best_ref);
        w.u8(u8::from(self.found)
            | (u8::from(self.any_via) << 1)
            | (u8::from(self.filter.doors) << 2));
        let mut open_sorted: Vec<(u32, u32, PolyRef)> = self.open.iter().map(|r| r.0).collect();
        open_sorted.sort_unstable();
        w.u32(open_sorted.len() as u32);
        for (f, seq, r) in open_sorted {
            w.u32(f);
            w.u32(seq);
            w.u64(r);
        }
        w.u32(self.g_cost.len() as u32);
        for (&r, &g) in &self.g_cost {
            w.u64(r);
            w.f32(g);
        }
        w.u32(self.parent.len() as u32);
        for (&r, &p) in &self.parent {
            w.u64(r);
            w.u64(p);
        }
        w.u32(self.entry_pos.len() as u32);
        for (&r, &pos) in &self.entry_pos {
            w.u64(r);
            w.vec3(pos);
        }
        w.u32(self.closed.len() as u32);
        for &r in &self.closed {
            w.u64(r);
        }
        w.u32(self.via.len() as u32);
        for (&r, &(id, rev)) in &self.via {
            w.u64(r);
            w.u32(id);
            w.u8(u8::from(rev));
        }
    }

    /// Reads a serialized sliced query from `r`.
    pub(crate) fn read(r: &mut ByteReader<'_>) -> og_core::Result<Self> {
        let start = r.vec3()?;
        let end = r.vec3()?;
        let start_ref = r.u64()?;
        let end_ref = r.u64()?;
        let start_pt = r.vec3()?;
        let end_pt = r.vec3()?;
        let n_costs = r.u32()? as usize;
        let mut costs = Vec::with_capacity(n_costs.min(256));
        for _ in 0..n_costs {
            costs.push(r.f32()?);
        }
        let excluded = r.u64()?;
        let mesh_version = r.u64()?;
        let status = SlicedStatus::from_u8(r.take(1)?[0]);
        let seq = r.u32()?;
        let expanded = r.u32()?;
        let best_dist = r.f32()?;
        let best_ref = r.u64()?;
        let flags = r.take(1)?[0];
        let found = flags & 1 != 0;
        let any_via = flags & 2 != 0;
        let n_open = r.u32()? as usize;
        let mut open = BinaryHeap::with_capacity(n_open.min(4096));
        for _ in 0..n_open {
            open.push(Reverse((r.u32()?, r.u32()?, r.u64()?)));
        }
        let mut g_cost = BTreeMap::new();
        for _ in 0..r.u32()? {
            g_cost.insert(r.u64()?, r.f32()?);
        }
        let mut parent = BTreeMap::new();
        for _ in 0..r.u32()? {
            parent.insert(r.u64()?, r.u64()?);
        }
        let mut entry_pos = BTreeMap::new();
        for _ in 0..r.u32()? {
            entry_pos.insert(r.u64()?, r.vec3()?);
        }
        let mut closed = BTreeSet::new();
        for _ in 0..r.u32()? {
            closed.insert(r.u64()?);
        }
        let mut via = BTreeMap::new();
        for _ in 0..r.u32()? {
            let pr = r.u64()?;
            let id = r.u32()?;
            let rev = r.take(1)?[0] != 0;
            via.insert(pr, (id, rev));
        }
        Ok(Self {
            start,
            end,
            start_ref,
            end_ref,
            start_pt,
            end_pt,
            filter: Filter {
                costs,
                excluded,
                doors: flags & 4 != 0,
            },
            mesh_version,
            status,
            seq,
            expanded,
            best_dist,
            best_ref,
            found,
            any_via,
            open,
            g_cost,
            parent,
            entry_pos,
            closed,
            via,
        })
    }
}

#[inline]
fn f_key(x: f32) -> u32 {
    x.max(0.0).to_bits()
}

impl NavMesh {
    /// Iterates every polygon neighbour of `cur` in canonical order:
    /// 1. Intra-tile edges `0..poly.vert_count` (passing the full edge midpoint)
    /// 2. Cross-tile `ExtLink` chain (passing the clipped portal midpoint)
    fn for_each_poly_neighbor(&self, cur: PolyRef, mut f: impl FnMut(PolyRef, Vec3)) {
        let Some((tile, poly)) = self.poly(cur) else {
            return;
        };
        let (_, ti, _) = split_ref(cur);
        let n = poly.vert_count as usize;
        for e in 0..n {
            let nb = poly.neighbors[e];
            if nb != NO_NEIGHBOR {
                let a = tile.verts[poly.verts[e] as usize];
                let b = tile.verts[poly.verts[(e + 1) % n] as usize];
                f(self.poly_ref(ti, nb as usize), (a + b) * 0.5);
            }
        }
        let mut lidx = poly.first_link;
        while lidx != NO_LINK {
            let l = tile.links[lidx as usize];
            let e = l.edge as usize;
            let a = tile.verts[poly.verts[e] as usize];
            let b = tile.verts[poly.verts[(e + 1) % n] as usize];
            let s0 = l.bmin as f32 / 255.0;
            let s1 = l.bmax as f32 / 255.0;
            let mid = a.lerp(b, 0.5 * (s0 + s1));
            f(l.target, mid);
            lidx = l.next;
        }
    }

    /// The shortest polygon corridor from `start` to `end` (A* over
    /// polygons through portal midpoints), then the funnel's corners.
    /// `extent` is the search box for the end points' polygons.
    pub fn find_path(&self, start: Vec3, end: Vec3, extent: Vec3) -> Option<MeshPath> {
        self.find_path_filtered(start, end, extent, &Filter::default())
    }

    /// [`Self::find_path`] weighing each polygon's length by its area's
    /// cost in `filter`, through no polygon of an excluded area.
    pub fn find_path_filtered(
        &self,
        start: Vec3,
        end: Vec3,
        extent: Vec3,
        filter: &Filter,
    ) -> Option<MeshPath> {
        let mut scratch = PathScratch::default();
        self.find_path_filtered_with_scratch(start, end, extent, filter, &mut scratch)
    }

    /// [`Self::find_path_filtered`] reusing `scratch` across queries with zero
    /// `BTreeMap` allocations.
    pub fn find_path_filtered_with_scratch(
        &self,
        start: Vec3,
        end: Vec3,
        extent: Vec3,
        filter: &Filter,
        scratch: &mut PathScratch,
    ) -> Option<MeshPath> {
        let (sref, spt) = self.nearest(start, extent)?;
        let (eref, ept) = self.nearest(end, extent)?;
        match self.find_path_inner(sref, spt, eref, ept, filter, u32::MAX, scratch) {
            Ok(path) => Some(path),
            Err(_) => unreachable!("u32::MAX budget never exceeds"),
        }
    }

    /// Runs A* on flat generation-stamped `scratch` up to `max_iters` polygon
    /// expansions: returns `None` if endpoints are off-mesh, `Some(Ok(path))` if
    /// the search completed within budget (zero `BTreeMap`/`BinaryHeap` allocs),
    /// or `Some(Err(()))` when the search needs to spill to a time-sliced
    /// [`SlicedPathQuery`].
    pub fn find_path_bounded_with_scratch(
        &self,
        start: Vec3,
        end: Vec3,
        extent: Vec3,
        filter: &Filter,
        max_iters: u32,
        scratch: &mut PathScratch,
    ) -> Option<std::result::Result<MeshPath, ()>> {
        let (sref, spt) = self.nearest(start, extent)?;
        let (eref, ept) = self.nearest(end, extent)?;
        Some(self.find_path_inner(sref, spt, eref, ept, filter, max_iters, scratch))
    }

    #[allow(clippy::too_many_arguments)]
    fn find_path_inner(
        &self,
        sref: PolyRef,
        spt: Vec3,
        eref: PolyRef,
        ept: Vec3,
        filter: &Filter,
        max_iters: u32,
        scratch: &mut PathScratch,
    ) -> std::result::Result<MeshPath, ()> {
        scratch.prepare(self);
        let epoch = scratch.epoch;
        let least = filter.least();
        let area_of = |r: PolyRef| self.poly(r).map_or(0, |(_, p)| p.area);
        let si = scratch.idx(sref);
        scratch.g_stamp[si] = epoch;
        scratch.g_cost[si] = 0.0;
        scratch.parent[si] = NONE;
        scratch.entry_pos[si] = spt;
        scratch
            .open
            .push(Reverse((f_key(spt.distance(ept) * least), 0, sref)));
        let mut seq = 0u32;
        let mut expanded = 0u32;
        let mut best_end = (spt.distance(ept), sref);
        let links = !self.link_from.is_empty();
        let mut any_via = false;
        let mut found = false;
        while let Some(Reverse((_, _, cur))) = scratch.open.pop() {
            let ci = scratch.idx(cur);
            if scratch.closed_stamp[ci] == epoch {
                continue;
            }
            if expanded >= max_iters {
                return Err(());
            }
            scratch.closed_stamp[ci] = epoch;
            expanded += 1;
            if cur == eref {
                found = true;
                break;
            }
            let gc = scratch.g_cost[ci];
            let pos = scratch.entry_pos[ci];
            let h = pos.distance(ept);
            if h < best_end.0 {
                best_end = (h, cur);
            }
            let Some((_, poly)) = self.poly(cur) else {
                continue;
            };
            let here = filter.cost(poly.area);
            self.for_each_poly_neighbor(cur, |nb, mid| {
                let Some((_, np)) = self.poly(nb) else {
                    return;
                };
                let ni = scratch.idx(nb);
                if scratch.closed_stamp[ni] == epoch {
                    return;
                }
                let there = np.area;
                if filter.excludes(there) {
                    return;
                }
                let ng = gc
                    + pos.distance(mid) * here
                    + if nb == eref {
                        mid.distance(ept) * filter.cost(there)
                    } else {
                        0.0
                    };
                if scratch.g_stamp[ni] != epoch || ng < scratch.g_cost[ni] {
                    scratch.g_stamp[ni] = epoch;
                    scratch.g_cost[ni] = ng;
                    scratch.parent[ni] = cur;
                    scratch.entry_pos[ni] = mid;
                    if links {
                        scratch.via_stamp[ni] = 0;
                    }
                    seq += 1;
                    scratch
                        .open
                        .push(Reverse((f_key(ng + mid.distance(ept) * least), seq, nb)));
                }
            });
            if links && let Some(out) = self.link_from.get(&cur) {
                for &(id, reverse) in out {
                    let l = &self.links[&id];
                    let (s, e) = self.link_ends[&id];
                    let nb = if reverse { s } else { e };
                    if self.poly(nb).is_none() {
                        continue;
                    }
                    let there = area_of(nb);
                    if !l.passes(filter) || nb == cur || filter.excludes(there) {
                        continue;
                    }
                    let ni = scratch.idx(nb);
                    if scratch.closed_stamp[ni] == epoch {
                        continue;
                    }
                    let (a, b) = if reverse {
                        (l.end, l.start)
                    } else {
                        (l.start, l.end)
                    };
                    let ng = gc
                        + pos.distance(a) * here
                        + l.path_cost() * filter.cost(l.area)
                        + if nb == eref {
                            b.distance(ept) * filter.cost(there)
                        } else {
                            0.0
                        };
                    if scratch.g_stamp[ni] != epoch || ng < scratch.g_cost[ni] {
                        scratch.g_stamp[ni] = epoch;
                        scratch.g_cost[ni] = ng;
                        scratch.parent[ni] = cur;
                        scratch.entry_pos[ni] = b;
                        scratch.via_stamp[ni] = epoch;
                        scratch.via[ni] = (id, reverse);
                        any_via = true;
                        seq += 1;
                        scratch
                            .open
                            .push(Reverse((f_key(ng + b.distance(ept) * least), seq, nb)));
                    }
                }
            }
        }
        let last = if found { eref } else { best_end.1 };
        let mut polys = vec![last];
        let mut at = last;
        loop {
            let p = scratch.parent[scratch.idx(at)];
            if p == NONE {
                break;
            }
            at = p;
            polys.push(at);
        }
        polys.reverse();
        let goal = if found {
            ept
        } else {
            let (tile, poly) = self.poly(last).expect("a live polygon");
            let (_, _, pi) = split_ref(last);
            Self::closest_on_idx(tile, pi, poly, ept)
        };
        let (points, crossed) = if !any_via {
            (self.funnel(&polys, spt, goal), Vec::new())
        } else {
            let mut points = Vec::new();
            let mut crossed = Vec::new();
            let (mut first, mut from) = (0usize, spt);
            for i in 1..polys.len() {
                let pi = scratch.idx(polys[i]);
                if scratch.via_stamp[pi] != epoch {
                    continue;
                }
                let (id, reverse) = scratch.via[pi];
                let l = &self.links[&id];
                let (a, b) = if reverse {
                    (l.end, l.start)
                } else {
                    (l.start, l.end)
                };
                points.extend(self.funnel(&polys[first..i], from, a));
                crossed.push(PathLink {
                    corner: points.len() as u32 - 1,
                    link: id,
                    reverse,
                });
                (first, from) = (i, b);
            }
            points.extend(self.funnel(&polys[first..], from, goal));
            (points, crossed)
        };
        Ok(MeshPath {
            points,
            links: crossed,
            polys,
            expanded,
            complete: found,
        })
    }

    // ── Time-sliced A* (Detour sliced findPath) ──────────────────────────

    /// Initialises a time-sliced A* query across ticks.
    pub fn init_sliced_find_path(
        &self,
        start: Vec3,
        end: Vec3,
        extent: Vec3,
        filter: Filter,
    ) -> Option<SlicedPathQuery> {
        let (sref, spt) = self.nearest(start, extent)?;
        let (eref, ept) = self.nearest(end, extent)?;
        let least = filter.least();
        let mut open = BinaryHeap::new();
        open.push(Reverse((f_key(spt.distance(ept) * least), 0, sref)));
        let mut g_cost = BTreeMap::new();
        g_cost.insert(sref, 0.0);
        let mut parent = BTreeMap::new();
        parent.insert(sref, NONE);
        let mut entry_pos = BTreeMap::new();
        entry_pos.insert(sref, spt);
        Some(SlicedPathQuery {
            start,
            end,
            start_ref: sref,
            end_ref: eref,
            start_pt: spt,
            end_pt: ept,
            filter,
            mesh_version: self.version,
            status: SlicedStatus::InProgress,
            seq: 0,
            expanded: 0,
            best_dist: spt.distance(ept),
            best_ref: sref,
            found: false,
            any_via: false,
            open,
            g_cost,
            parent,
            entry_pos,
            closed: BTreeSet::new(),
            via: BTreeMap::new(),
        })
    }

    /// Advances a time-sliced A* query by at most `max_iters` polygon expansions.
    /// Fails safely if the navmesh version changed since initialisation.
    pub fn update_sliced_find_path(&self, q: &mut SlicedPathQuery, max_iters: u32) -> SlicedStatus {
        if q.status != SlicedStatus::InProgress {
            return q.status;
        }
        if !self.current(q.mesh_version, q.filter.doors) {
            q.status = SlicedStatus::Failed;
            return q.status;
        }
        let least = q.filter.least();
        let ept = q.end_pt;
        let eref = q.end_ref;
        let links = !self.link_from.is_empty();
        let mut iters = 0u32;
        while iters < max_iters {
            let Some(Reverse((_, _, cur))) = q.open.pop() else {
                q.status = SlicedStatus::Complete;
                return q.status;
            };
            if q.closed.contains(&cur) {
                continue;
            }
            q.closed.insert(cur);
            q.expanded += 1;
            iters += 1;
            if cur == eref {
                q.found = true;
                q.status = SlicedStatus::Complete;
                return q.status;
            }
            let gc = q.g_cost[&cur];
            let pos = q.entry_pos[&cur];
            let h = pos.distance(ept);
            if h < q.best_dist {
                q.best_dist = h;
                q.best_ref = cur;
            }
            let Some((_, poly)) = self.poly(cur) else {
                continue;
            };
            let here = q.filter.cost(poly.area);
            self.for_each_poly_neighbor(cur, |nb, mid| {
                let Some((_, np)) = self.poly(nb) else {
                    return;
                };
                if q.closed.contains(&nb) {
                    return;
                }
                let there = np.area;
                if q.filter.excludes(there) {
                    return;
                }
                let ng = gc
                    + pos.distance(mid) * here
                    + if nb == eref {
                        mid.distance(ept) * q.filter.cost(there)
                    } else {
                        0.0
                    };
                if q.g_cost.get(&nb).is_none_or(|&old| ng < old) {
                    q.g_cost.insert(nb, ng);
                    q.parent.insert(nb, cur);
                    q.entry_pos.insert(nb, mid);
                    if links {
                        q.via.remove(&nb);
                    }
                    q.seq += 1;
                    q.open
                        .push(Reverse((f_key(ng + mid.distance(ept) * least), q.seq, nb)));
                }
            });
            if links && let Some(out) = self.link_from.get(&cur) {
                for &(id, reverse) in out {
                    let l = &self.links[&id];
                    let (s, e) = self.link_ends[&id];
                    let nb = if reverse { s } else { e };
                    let Some((_, np)) = self.poly(nb) else {
                        continue;
                    };
                    let there = np.area;
                    if !l.passes(&q.filter)
                        || nb == cur
                        || q.filter.excludes(there)
                        || q.closed.contains(&nb)
                    {
                        continue;
                    }
                    let (a, b) = if reverse {
                        (l.end, l.start)
                    } else {
                        (l.start, l.end)
                    };
                    let ng = gc
                        + pos.distance(a) * here
                        + l.path_cost() * q.filter.cost(l.area)
                        + if nb == eref {
                            b.distance(ept) * q.filter.cost(there)
                        } else {
                            0.0
                        };
                    if q.g_cost.get(&nb).is_none_or(|&old| ng < old) {
                        q.g_cost.insert(nb, ng);
                        q.parent.insert(nb, cur);
                        q.entry_pos.insert(nb, b);
                        q.via.insert(nb, (id, reverse));
                        q.any_via = true;
                        q.seq += 1;
                        q.open
                            .push(Reverse((f_key(ng + b.distance(ept) * least), q.seq, nb)));
                    }
                }
            }
        }
        if q.open.is_empty() {
            q.status = SlicedStatus::Complete;
        }
        q.status
    }

    /// Finalises a completed [`SlicedPathQuery`] into its funnelled [`MeshPath`].
    pub fn finalize_sliced_find_path(&self, q: &SlicedPathQuery) -> Option<MeshPath> {
        if q.status != SlicedStatus::Complete || !self.current(q.mesh_version, q.filter.doors) {
            return None;
        }
        let last = if q.found { q.end_ref } else { q.best_ref };
        let mut polys = vec![last];
        let mut at = last;
        while let Some(&p) = q.parent.get(&at) {
            if p == NONE {
                break;
            }
            at = p;
            polys.push(at);
        }
        polys.reverse();
        let goal = if q.found {
            q.end_pt
        } else {
            let (tile, poly) = self.poly(last)?;
            let (_, _, pi) = split_ref(last);
            Self::closest_on_idx(tile, pi, poly, q.end_pt)
        };
        let (points, crossed) = if !q.any_via {
            (self.funnel(&polys, q.start_pt, goal), Vec::new())
        } else {
            let mut points = Vec::new();
            let mut crossed = Vec::new();
            let (mut first, mut from) = (0usize, q.start_pt);
            for i in 1..polys.len() {
                let Some(&(id, reverse)) = q.via.get(&polys[i]) else {
                    continue;
                };
                let l = &self.links[&id];
                let (a, b) = if reverse {
                    (l.end, l.start)
                } else {
                    (l.start, l.end)
                };
                points.extend(self.funnel(&polys[first..i], from, a));
                crossed.push(PathLink {
                    corner: points.len() as u32 - 1,
                    link: id,
                    reverse,
                });
                (first, from) = (i, b);
            }
            points.extend(self.funnel(&polys[first..], from, goal));
            (points, crossed)
        };
        Some(MeshPath {
            points,
            links: crossed,
            polys,
            expanded: q.expanded,
            complete: q.found,
        })
    }

    /// The portal `(left, right)` from polygon `a` into its neighbour `b`,
    /// clipping cross-tile T-junction portals via [`ExtLink::bmin`]/[`ExtLink::bmax`].
    fn portal(&self, a: PolyRef, b: PolyRef) -> Option<(Vec3, Vec3)> {
        let (tile, poly) = self.poly(a)?;
        let (_, ta, _) = split_ref(a);
        let (_, tb, pb) = split_ref(b);
        let n = poly.vert_count as usize;
        if ta == tb {
            // Intra-tile neighbour: edge run (convex polygon => single edge).
            let e = (0..n).find(|&i| poly.neighbors[i] == pb as u16)?;
            let p = tile.verts[poly.verts[e] as usize];
            let q = tile.verts[poly.verts[(e + 1) % n] as usize];
            // Counter-clockwise polygons: walking out through p -> q, q is on the left.
            return Some((q, p));
        }
        // Cross-tile neighbour via ExtLink (supports T-junction clipped portals).
        let mut cur = poly.first_link;
        while cur != NO_LINK {
            let l = tile.links[cur as usize];
            if l.target == b {
                let e = l.edge as usize;
                let p = tile.verts[poly.verts[e] as usize];
                let q = tile.verts[poly.verts[(e + 1) % n] as usize];
                let s0 = l.bmin as f32 / 255.0;
                let s1 = l.bmax as f32 / 255.0;
                let cp = p.lerp(q, s0);
                let cq = p.lerp(q, s1);
                return Some((cq, cp));
            }
            cur = l.next;
        }
        None
    }

    /// The simple stupid funnel algorithm over the corridor's portals.
    pub fn funnel(&self, polys: &[PolyRef], start: Vec3, end: Vec3) -> Vec<Vec3> {
        let mut portals: Vec<(Vec3, Vec3)> = vec![(start, start)];
        for w in polys.windows(2) {
            if let Some(p) = self.portal(w[0], w[1]) {
                portals.push(p);
            }
        }
        portals.push((end, end));
        let tri = |a: Vec3, b: Vec3, c: Vec3| -> f32 {
            let (ax, az) = (b.x - a.x, b.z - a.z);
            let (bx, bz) = (c.x - a.x, c.z - a.z);
            bx * az - ax * bz
        };
        let same = |a: Vec3, b: Vec3| (a.x - b.x).abs() < 1e-6 && (a.z - b.z).abs() < 1e-6;
        let mut path = vec![start];
        let (mut apex, mut left, mut right) = (start, portals[0].0, portals[0].1);
        let (mut left_i, mut right_i) = (0usize, 0usize);
        let mut i = 1;
        let mut guard = portals.len() * 4 + 8;
        while i < portals.len() {
            guard -= 1;
            if guard == 0 {
                break;
            }
            let (pl, pr) = portals[i];
            if tri(apex, right, pr) <= 0.0 {
                if same(apex, right) || tri(apex, left, pr) >= 0.0 {
                    right = pr;
                    right_i = i;
                } else {
                    apex = left;
                    let apex_i = left_i;
                    if !same(*path.last().unwrap(), apex) {
                        path.push(apex);
                    }
                    right = apex;
                    right_i = apex_i;
                    i = apex_i + 1;
                    continue;
                }
            }
            if tri(apex, left, pl) >= 0.0 {
                if same(apex, left) || tri(apex, right, pl) <= 0.0 {
                    left = pl;
                    left_i = i;
                } else {
                    apex = right;
                    let apex_i = right_i;
                    if !same(*path.last().unwrap(), apex) {
                        path.push(apex);
                    }
                    left = apex;
                    left_i = apex_i;
                    i = apex_i + 1;
                    continue;
                }
            }
            i += 1;
        }
        if !same(*path.last().unwrap(), end) || path.len() == 1 {
            path.push(end);
        }
        path
    }

    /// Moves from `start` (on polygon `from`) towards `end` along the
    /// surface: across linked edges (intra-tile and cross-tile `ExtLink`) into
    /// neighbours, sliding along walls. The polygon reached and the point, on
    /// its `DetailMesh` surface.
    pub fn move_along(&self, from: PolyRef, start: Vec3, end: Vec3) -> (PolyRef, Vec3) {
        let mut cur = from;
        let mut a = Self::xz(start);
        let mut b = Self::xz(end);
        let mut slid = false;
        let mut prev = NONE;
        for _ in 0..24 {
            let Some((tile, poly)) = self.poly(cur) else {
                break;
            };
            let (_, ti, pi) = split_ref(cur);
            if Self::inside(tile, poly, b) {
                let y = Self::height_at_idx(tile, pi, poly, b);
                return (cur, Vec3::new(b.x, y, b.y));
            }
            let n = poly.vert_count as usize;
            let d = b - a;
            let mut exit: Option<(bool, f32, usize, PolyRef)> = None;
            for e in 0..n {
                let p = Self::xz(tile.verts[poly.verts[e] as usize]);
                let q = Self::xz(tile.verts[poly.verts[(e + 1) % n] as usize]);
                let edge = q - p;
                let side_b = edge.perp_dot(b - p);
                if side_b >= 0.0 {
                    continue;
                }
                let den = edge.perp_dot(d);
                let t = if den.abs() > 1e-12 {
                    -edge.perp_dot(a - p) / den
                } else {
                    0.0
                };
                let t = t.clamp(0.0, 1.0);
                let hit = a + d * t;
                let len2 = edge.length_squared();
                let s = if len2 > 0.0 {
                    (hit - p).dot(edge) / len2
                } else {
                    0.0
                };
                let on = (-1e-4..=1.0 + 1e-4).contains(&s);
                let link = self.edge_target(ti, tile, poly, e, s);
                let better = match exit {
                    None => true,
                    Some((bon, ..)) if on != bon => on,
                    // Where a wall ends at a way through, the way through.
                    Some((_, bt, _, blink))
                        if (link == NONE) != (blink == NONE)
                            && (t - bt).abs() * d.length() < 1e-4 =>
                    {
                        link != NONE
                    }
                    Some((_, bt, ..)) => t < bt,
                };
                if better {
                    exit = Some((on, t, e, link));
                }
            }
            let Some((_, t, e, link)) = exit else { break };
            let hit = a + d * t;
            if link != NONE && link != prev {
                prev = cur;
                cur = link;
                a = hit;
                continue;
            }
            if slid {
                let y = Self::height_at_idx(tile, pi, poly, hit);
                return (cur, Vec3::new(hit.x, y, hit.y));
            }
            // A wall: keep the motion along it.
            let p = Self::xz(tile.verts[poly.verts[e] as usize]);
            let q = Self::xz(tile.verts[poly.verts[(e + 1) % n] as usize]);
            let along = (q - p).normalize_or_zero();
            let rest = (b - hit).dot(along);
            // Nudge inside by a hair so the next test starts in this polygon.
            let inward = Vec2::new(-along.y, along.x) * 1e-4;
            a = hit + inward;
            b = hit + along * rest + inward;
            prev = NONE;
            slid = true;
        }
        let Some((tile, poly)) = self.poly(cur) else {
            return (from, start);
        };
        let (_, _, pi) = split_ref(cur);
        let c = Self::closest_on_idx(tile, pi, poly, Vec3::new(a.x, start.y, a.y));
        (cur, c)
    }
}
