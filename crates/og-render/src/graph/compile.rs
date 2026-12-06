//! RenderGraph v2 DAG compilation: O(N) texture+buffer dependency ordering,
//! dead-pass culling, transient lifetime aliasing, and barrier synthesis.

use super::barrier::{self, PassBarriers};
use super::resources::{
    BufferAccess, GraphBuffer, GraphError, GraphTarget, PassKey, PassKind, TargetDesc,
};
use std::collections::{BinaryHeap, HashMap};

#[derive(Clone, Debug)]
struct TargetDecl {
    id: GraphTarget,
    transient: Option<TargetDesc>,
}

#[derive(Clone, Debug)]
struct PassDecl {
    key: PassKey,
    kind: PassKind,
    reads: Vec<GraphTarget>,
    writes: Vec<GraphTarget>,
    binds: Vec<GraphTarget>,
    buf_reads: Vec<(GraphBuffer, BufferAccess)>,
    buf_writes: Vec<(GraphBuffer, BufferAccess)>,
}

/// Fluent builder for declaring one pass's texture and buffer accesses.
pub struct PassBuilder<'a> {
    decl: &'a mut PassDecl,
}

impl<'a> PassBuilder<'a> {
    pub fn read(&mut self, target: GraphTarget) -> &mut Self {
        self.decl.reads.push(target);
        self
    }

    pub fn read_slice(&mut self, targets: &[GraphTarget]) -> &mut Self {
        self.decl.reads.extend_from_slice(targets);
        self
    }

    pub fn write(&mut self, target: GraphTarget) -> &mut Self {
        self.decl.writes.push(target);
        self
    }

    pub fn write_slice(&mut self, targets: &[GraphTarget]) -> &mut Self {
        self.decl.writes.extend_from_slice(targets);
        self
    }

    pub fn bind(&mut self, target: GraphTarget) -> &mut Self {
        self.decl.binds.push(target);
        self
    }

    pub fn bind_slice(&mut self, targets: &[GraphTarget]) -> &mut Self {
        self.decl.binds.extend_from_slice(targets);
        self
    }

    pub fn read_buf(&mut self, buffer: GraphBuffer, access: BufferAccess) -> &mut Self {
        self.decl.buf_reads.push((buffer, access));
        self
    }

    pub fn write_buf(&mut self, buffer: GraphBuffer, access: BufferAccess) -> &mut Self {
        self.decl.buf_writes.push((buffer, access));
        self
    }
}

/// A frame's passes, textures, and buffers before topological compilation.
#[derive(Clone, Debug, Default)]
pub struct RenderGraph {
    targets: Vec<TargetDecl>,
    target_index: HashMap<GraphTarget, usize>,
    buffers: Vec<GraphBuffer>,
    buffer_index: HashMap<GraphBuffer, usize>,
    passes: Vec<PassDecl>,
    pass_index: HashMap<PassKey, usize>,
    duplicate_target: Option<GraphTarget>,
    duplicate_buffer: Option<GraphBuffer>,
    duplicate_pass: Option<PassKey>,
}

impl RenderGraph {
    pub fn new() -> RenderGraph {
        RenderGraph::default()
    }

    /// Declares a frame-allocated transient texture target.
    pub fn transient(&mut self, id: GraphTarget, desc: TargetDesc) -> &mut Self {
        if self.target_index.contains_key(&id) {
            self.duplicate_target.get_or_insert(id);
            return self;
        }
        let idx = self.targets.len();
        self.targets.push(TargetDecl {
            id,
            transient: Some(desc),
        });
        self.target_index.insert(id, idx);
        self
    }

    /// Declares an externally owned (persistent/imported) texture target.
    pub fn import(&mut self, id: GraphTarget) -> &mut Self {
        if self.target_index.contains_key(&id) {
            self.duplicate_target.get_or_insert(id);
            return self;
        }
        let idx = self.targets.len();
        self.targets.push(TargetDecl {
            id,
            transient: None,
        });
        self.target_index.insert(id, idx);
        self
    }

    /// Declares an imported GPU buffer tracked for dependency ordering and
    /// `wgpu-flash` barrier synthesis.
    pub fn import_buffer(&mut self, id: GraphBuffer) -> &mut Self {
        if self.buffer_index.contains_key(&id) {
            self.duplicate_buffer.get_or_insert(id);
            return self;
        }
        let idx = self.buffers.len();
        self.buffers.push(id);
        self.buffer_index.insert(id, idx);
        self
    }

    /// Begins declaring a pass with explicit [`PassKind`].
    pub fn add_pass(&mut self, key: PassKey, kind: PassKind) -> PassBuilder<'_> {
        if self.pass_index.contains_key(&key) {
            self.duplicate_pass.get_or_insert(key);
        } else {
            self.pass_index.insert(key, self.passes.len());
        }
        self.passes.push(PassDecl {
            key,
            kind,
            reads: Vec::new(),
            writes: Vec::new(),
            binds: Vec::new(),
            buf_reads: Vec::new(),
            buf_writes: Vec::new(),
        });
        PassBuilder {
            decl: self.passes.last_mut().expect("just pushed"),
        }
    }

    /// Convenience helper for declaring a texture-only raster/compute pass.
    pub fn pass(
        &mut self,
        key: PassKey,
        kind: PassKind,
        reads: &[GraphTarget],
        writes: &[GraphTarget],
    ) -> PassBuilder<'_> {
        let mut b = self.add_pass(key, kind);
        b.read_slice(reads);
        b.write_slice(writes);
        b
    }

    pub fn pass_count(&self) -> usize {
        self.passes.len()
    }

    /// Compiles the graph without dead-pass culling.
    pub fn compile(&self) -> Result<GraphPlan, GraphError> {
        self.compile_with_roots(None)
    }

    /// Compiles the graph, pruning passes that cannot reach `roots` (while
    /// keeping side-effect passes that update persistent buffers/targets).
    pub fn compile_culled(&self, roots: &[GraphTarget]) -> Result<GraphPlan, GraphError> {
        self.compile_with_roots(Some(roots))
    }

    fn compile_with_roots(&self, roots: Option<&[GraphTarget]>) -> Result<GraphPlan, GraphError> {
        if let Some(t) = self.duplicate_target {
            return Err(GraphError::DuplicateTarget(t));
        }
        if let Some(b) = self.duplicate_buffer {
            return Err(GraphError::DuplicateBuffer(b));
        }
        if let Some(p) = self.duplicate_pass {
            return Err(GraphError::DuplicatePass(p));
        }

        let n = self.passes.len();
        let mut reads = Vec::with_capacity(n);
        let mut writes = Vec::with_capacity(n);
        let mut binds = Vec::with_capacity(n);
        let mut buf_reads = Vec::with_capacity(n);
        let mut buf_writes = Vec::with_capacity(n);

        for p in &self.passes {
            let resolve_tex = |t: &GraphTarget| {
                self.target_index
                    .get(t)
                    .copied()
                    .ok_or(GraphError::MissingTarget {
                        pass: p.key,
                        target: *t,
                    })
            };
            let resolve_buf = |b: &GraphBuffer| {
                self.buffer_index
                    .get(b)
                    .copied()
                    .ok_or(GraphError::MissingBuffer {
                        pass: p.key,
                        buffer: *b,
                    })
            };
            reads.push(
                p.reads
                    .iter()
                    .map(resolve_tex)
                    .collect::<Result<Vec<_>, _>>()?,
            );
            writes.push(
                p.writes
                    .iter()
                    .map(resolve_tex)
                    .collect::<Result<Vec<_>, _>>()?,
            );
            binds.push(
                p.binds
                    .iter()
                    .map(resolve_tex)
                    .collect::<Result<Vec<_>, _>>()?,
            );
            buf_reads.push(
                p.buf_reads
                    .iter()
                    .map(|(b, _)| resolve_buf(b))
                    .collect::<Result<Vec<_>, _>>()?,
            );
            buf_writes.push(
                p.buf_writes
                    .iter()
                    .map(|(b, _)| resolve_buf(b))
                    .collect::<Result<Vec<_>, _>>()?,
            );
        }

        let mut tex_writers: Vec<Vec<usize>> = vec![Vec::new(); self.targets.len()];
        for (p, ws) in writes.iter().enumerate() {
            for &t in ws {
                tex_writers[t].push(p);
            }
        }
        let mut buf_writers: Vec<Vec<usize>> = vec![Vec::new(); self.buffers.len()];
        for (p, ws) in buf_writes.iter().enumerate() {
            for &b in ws {
                buf_writers[b].push(p);
            }
        }

        let bound_tex_writer = |p: usize, t: usize| -> Result<Option<usize>, GraphError> {
            let w = &tex_writers[t];
            if let Some(&before) = w.iter().rev().find(|&&q| q < p) {
                return Ok(Some(before));
            }
            if let Some(&after) = w.iter().find(|&&q| q > p) {
                return Ok(Some(after));
            }
            if self.targets[t].transient.is_some() {
                return Err(GraphError::NeverWritten {
                    target: self.targets[t].id,
                    pass: self.passes[p].key,
                });
            }
            Ok(None)
        };

        let bound_buf_writer = |p: usize, b: usize| -> Option<usize> {
            let w = &buf_writers[b];
            w.iter()
                .rev()
                .find(|&&q| q < p)
                .or_else(|| w.iter().find(|&&q| q > p))
                .copied()
        };

        let mut edges: Vec<Vec<usize>> = vec![Vec::new(); n];
        let add = |from: usize, to: usize, edges: &mut Vec<Vec<usize>>| {
            if from != to && !edges[from].contains(&to) {
                edges[from].push(to);
            }
        };

        for p in 0..n {
            // Texture RAW / WAW / WAR edges
            for &t in &reads[p] {
                if let Some(w) = bound_tex_writer(p, t)? {
                    add(w, p, &mut edges);
                }
            }
            for &t in &writes[p] {
                let previous = tex_writers[t].iter().rev().find(|&&q| q < p).copied();
                if let Some(w) = previous {
                    add(w, p, &mut edges);
                }
                for (r, read) in reads.iter().enumerate().take(p) {
                    if read.contains(&t) && bound_tex_writer(r, t)? == previous {
                        add(r, p, &mut edges);
                    }
                }
            }
            // Buffer RAW / WAW / WAR edges
            for &b in &buf_reads[p] {
                if let Some(w) = bound_buf_writer(p, b) {
                    add(w, p, &mut edges);
                }
            }
            for &b in &buf_writes[p] {
                let previous = buf_writers[b].iter().rev().find(|&&q| q < p).copied();
                if let Some(w) = previous {
                    add(w, p, &mut edges);
                }
                for (r, read) in buf_reads.iter().enumerate().take(p) {
                    if read.contains(&b) && bound_buf_writer(r, b) == previous {
                        add(r, p, &mut edges);
                    }
                }
            }
        }

        // Kahn's topological sort preserving declaration order on ties.
        let mut indegree = vec![0usize; n];
        for e in &edges {
            for &to in e {
                indegree[to] += 1;
            }
        }
        let mut ready: BinaryHeap<std::cmp::Reverse<usize>> = (0..n)
            .filter(|&p| indegree[p] == 0)
            .map(std::cmp::Reverse)
            .collect();
        let mut order = Vec::with_capacity(n);
        while let Some(std::cmp::Reverse(p)) = ready.pop() {
            order.push(p);
            for &to in &edges[p] {
                indegree[to] -= 1;
                if indegree[to] == 0 {
                    ready.push(std::cmp::Reverse(to));
                }
            }
        }
        if order.len() < n {
            return Err(GraphError::Cycle(self.find_cycle(&edges, &indegree)));
        }

        // Dead-pass culling from root texture targets & persistent-side-effect passes.
        if let Some(roots) = roots {
            let mut reverse: Vec<Vec<usize>> = vec![Vec::new(); n];
            for (from, tos) in edges.iter().enumerate() {
                for &to in tos {
                    reverse[to].push(from);
                }
            }
            let mut live = vec![false; n];
            let mut stack = Vec::new();
            for p in 0..n {
                // Passes writing no texture (pure persistent/buffer compute passes)
                // are live roots unless pruned by PassDecisions/PreGraphPredicates.
                if writes[p].is_empty() && !live[p] {
                    live[p] = true;
                    stack.push(p);
                }
            }
            for root_id in roots {
                if let Some(&t) = self.target_index.get(root_id) {
                    for &w in &tex_writers[t] {
                        if !live[w] {
                            live[w] = true;
                            stack.push(w);
                        }
                    }
                }
            }
            while let Some(p) = stack.pop() {
                for &pred in &reverse[p] {
                    if !live[pred] {
                        live[pred] = true;
                        stack.push(pred);
                    }
                }
            }
            order.retain(|&p| live[p]);
        }

        // Lifetimes and physical slot aliasing for transient textures.
        let mut position: Vec<Option<usize>> = vec![None; n];
        for (i, &p) in order.iter().enumerate() {
            position[p] = Some(i);
        }
        let mut lifetimes: Vec<Option<(usize, usize)>> = vec![None; self.targets.len()];
        for (p, pos) in position.iter().enumerate() {
            let Some(at) = *pos else { continue };
            for &t in reads[p].iter().chain(&writes[p]).chain(&binds[p]) {
                if self.targets[t].transient.is_none() {
                    continue;
                }
                lifetimes[t] = Some(match lifetimes[t] {
                    Some((a, b)) => (a.min(at), b.max(at)),
                    None => (at, at),
                });
            }
        }
        let mut by_first: Vec<usize> = (0..self.targets.len())
            .filter(|&t| lifetimes[t].is_some())
            .collect();
        og_core::sort::sort_by_key(&mut by_first, |&t| (lifetimes[t].expect("filtered").0, t));
        let mut physical: Vec<(TargetDesc, usize)> = Vec::new();
        let mut slots = vec![None; self.targets.len()];
        for t in by_first {
            let (first, last) = lifetimes[t].expect("used");
            let desc = self.targets[t]
                .transient
                .expect("only transients have lifetimes");
            let slot = match physical
                .iter()
                .position(|&(d, end)| d == desc && end < first)
                .or_else(|| {
                    physical
                        .iter()
                        .position(|&(d, end)| d.compatible_with(desc) && end < first)
                }) {
                Some(s) => {
                    physical[s].0.usage |= desc.usage;
                    physical[s].1 = last;
                    s
                }
                None => {
                    physical.push((desc, last));
                    physical.len() - 1
                }
            };
            slots[t] = Some(slot);
        }

        // Automatically classify whether each pass touches any transient texture
        // (eliminates manual `binds_nothing` completely).
        let touches_transients: Vec<bool> = (0..n)
            .map(|p| {
                reads[p]
                    .iter()
                    .chain(&writes[p])
                    .chain(&binds[p])
                    .any(|&t| self.targets[t].transient.is_some())
            })
            .collect();

        // Synthesize explicit wgpu-flash barriers for every compiled pass.
        let pass_kinds: Vec<PassKind> = self.passes.iter().map(|p| p.kind).collect();
        let raw_buf_reads: Vec<Vec<(GraphBuffer, BufferAccess)>> =
            self.passes.iter().map(|p| p.buf_reads.clone()).collect();
        let raw_buf_writes: Vec<Vec<(GraphBuffer, BufferAccess)>> =
            self.passes.iter().map(|p| p.buf_writes.clone()).collect();
        let barriers = barrier::synthesize(&order, &pass_kinds, &raw_buf_reads, &raw_buf_writes);

        Ok(GraphPlan {
            pass_keys: self.passes.iter().map(|p| p.key).collect(),
            target_ids: self.targets.iter().map(|t| t.id).collect(),
            target_index: self.target_index.clone(),
            order,
            lifetimes,
            slots,
            physical: physical.into_iter().map(|(d, _)| d).collect(),
            touches_transients,
            barriers,
        })
    }

    fn find_cycle(&self, edges: &[Vec<usize>], indegree: &[usize]) -> Vec<PassKey> {
        let stuck: Vec<bool> = indegree.iter().map(|&d| d > 0).collect();
        let preds = |p: usize| (0..edges.len()).find(|&q| stuck[q] && edges[q].contains(&p));
        let start = (0..edges.len()).find(|&p| stuck[p]).expect("a stuck pass");
        let mut path = vec![start];
        let mut at = start;
        loop {
            let q = preds(at).expect("a stuck pass has a stuck predecessor");
            if let Some(i) = path.iter().position(|&p| p == q) {
                let mut cycle: Vec<usize> = path[i..].to_vec();
                cycle.reverse();
                let first = cycle[0];
                cycle.push(first);
                return cycle.iter().map(|&p| self.passes[p].key).collect();
            }
            path.push(q);
            at = q;
        }
    }
}

/// A compiled [`RenderGraph`]: execution order, transient physical slots,
/// automatic `touches_transients` flags, and synthesized `wgpu-flash` barriers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphPlan {
    pass_keys: Vec<PassKey>,
    target_ids: Vec<GraphTarget>,
    target_index: HashMap<GraphTarget, usize>,
    order: Vec<usize>,
    lifetimes: Vec<Option<(usize, usize)>>,
    slots: Vec<Option<usize>>,
    physical: Vec<TargetDesc>,
    touches_transients: Vec<bool>,
    barriers: Vec<PassBarriers>,
}

impl GraphPlan {
    /// Pass declaration indices in compiled execution order.
    pub fn order(&self) -> &[usize] {
        &self.order
    }

    /// Pass keys in compiled execution order.
    pub fn ordered_keys(&self) -> Vec<PassKey> {
        self.order.iter().map(|&p| self.pass_keys[p]).collect()
    }

    /// Human-readable pass names in compiled execution order (for tooling/bisect).
    pub fn ordered_names(&self) -> Vec<String> {
        self.order
            .iter()
            .map(|&p| self.pass_keys[p].label())
            .collect()
    }

    /// Physical transient slot assigned to `target`, if realized.
    pub fn slot(&self, target: GraphTarget) -> Option<usize> {
        let &t = self.target_index.get(&target)?;
        self.slots[t]
    }

    /// Realized transient targets and their physical texture slot index.
    pub(crate) fn transients(&self) -> impl Iterator<Item = (GraphTarget, usize)> + '_ {
        self.target_ids
            .iter()
            .copied()
            .zip(&self.slots)
            .filter_map(|(id, slot)| slot.map(|slot| (id, slot)))
    }

    /// First and last execution position using transient `target`.
    pub fn lifetime(&self, target: GraphTarget) -> Option<(usize, usize)> {
        let &t = self.target_index.get(&target)?;
        self.lifetimes[t]
    }

    /// Physical texture descriptions allocated for the frame.
    pub fn physical(&self) -> &[TargetDesc] {
        &self.physical
    }

    /// Whether pass `decl_index` reads, writes, or binds any transient target.
    pub fn touches_transients(&self, decl_index: usize) -> bool {
        self.touches_transients
            .get(decl_index)
            .copied()
            .unwrap_or(false)
    }

    /// Barriers synthesized for execution step `order_pos` (index into `order()`).
    pub fn barriers_at(&self, order_pos: usize) -> &PassBarriers {
        &self.barriers[order_pos]
    }

    /// Barriers synthesized for the pass identified by `key`, if present in the plan.
    pub fn barriers_for(&self, key: PassKey) -> Option<&PassBarriers> {
        let pos = self
            .order
            .iter()
            .position(|&idx| self.pass_keys[idx] == key)?;
        self.barriers.get(pos)
    }

    /// Execution position of `key` in `order()`, if live.
    pub fn position_of(&self, key: PassKey) -> Option<usize> {
        self.order
            .iter()
            .position(|&idx| self.pass_keys[idx] == key)
    }
}
