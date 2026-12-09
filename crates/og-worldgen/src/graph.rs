//! The stage graph: named stages that read and write layers over a region,
//! evaluated lazily and cached per stage by a content key.
//!
//! A stage is a mechanism: it carries out its parameters and states what it
//! reads, writes and how far it reaches. The graph wires stages in the order
//! they are added (a node reads only earlier nodes), works out the halo each
//! node must compute so the stages after it see their reach, and runs only
//! the nodes whose key is not already in the store. A node's key covers its
//! kind, its parameters, the lattice, the region it computes, the seed and
//! the keys of everything it reads, so editing a late stage re-runs that
//! stage and nothing upstream of it.

use crate::region::{Field, Lattice, Region};
use og_core::hash::StableHasher;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

/// One output of a stage.
#[derive(Clone, Debug, PartialEq)]
pub enum Layer {
    /// A single number, such as a total river length in metres.
    Number(f64),
    /// One `f32` per sample: heights, flow, moisture, any mask.
    F32(Field<f32>),
    /// One `u32` per sample: counts, ids, downstream indices.
    U32(Field<u32>),
    /// One byte per sample or cell: masks such as terrain holes.
    U8(Field<u8>),
    /// Four bytes per sample: a control-map page of four layer weights.
    Rgba8(Field<[u8; 4]>),
    /// Triangles in the lattice's world frame (caves, ribbons, colliders).
    Mesh(Mesh),
    /// Records off the grid (rooms, doors, graph edges), row-major.
    Table(Table),
    /// Placed copies, 32 bytes each, about an origin in the lattice's
    /// world frame (`place.rs`). Like a mesh, never cropped: a stage
    /// writes the copies its region's interior owns.
    Instances(Arc<og_render_data::instances::InstanceSet>),
}

/// A triangle mesh in the lattice's world frame. The graph never crops a
/// mesh: a stage writes the triangles of its region's interior and reads
/// its halo only to make shared edges agree.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// World positions in metres.
    pub positions: Vec<[f64; 3]>,
    /// Unit normals, one per position.
    pub normals: Vec<[f32; 3]>,
    /// Three per triangle, counter-clockwise seen from the normal.
    pub indices: Vec<u32>,
}

/// Rows of `u32` cells under named columns: `data.len()` is
/// `columns.len()` times the row count. The stage that writes a table
/// states what each column holds (an id, an index into another table, an
/// `f32` as its bits).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub columns: Vec<String>,
    pub data: Vec<u32>,
}

impl Table {
    pub fn rows(&self) -> usize {
        self.data.len().checked_div(self.columns.len()).unwrap_or(0)
    }
}

impl Layer {
    /// The field's region, or None for a number.
    pub fn region(&self) -> Option<Region> {
        match self {
            Layer::Number(_) | Layer::Mesh(_) | Layer::Table(_) | Layer::Instances(_) => None,
            Layer::F32(f) => Some(f.region),
            Layer::U32(f) => Some(f.region),
            Layer::U8(f) => Some(f.region),
            Layer::Rgba8(f) => Some(f.region),
        }
    }

    /// The `f32` field, or an error naming what was expected.
    pub fn f32(&self) -> Result<&Field<f32>, String> {
        match self {
            Layer::F32(f) => Ok(f),
            _ => Err("expected an f32 field".into()),
        }
    }

    /// The number, or an error naming what was expected.
    pub fn number(&self) -> Result<f64, String> {
        match self {
            Layer::Number(v) => Ok(*v),
            _ => Err("expected a number".into()),
        }
    }

    /// The same layer with `halo` samples about its interior: its halo cut
    /// when it has more, its edge samples repeated outward when it has fewer.
    pub(crate) fn crop(&self, halo: u32) -> Layer {
        fn cut<T: Copy>(f: &Field<T>, halo: u32) -> Field<T> {
            let skip = i64::from(f.region.halo) - i64::from(halo);
            let last = [f.region.columns() as i64 - 1, f.region.rows() as i64 - 1];
            Field::from_fn(f.region.with_halo(halo), |c, r| {
                f.at(
                    (c as i64 + skip).clamp(0, last[0]) as usize,
                    (r as i64 + skip).clamp(0, last[1]) as usize,
                )
            })
        }
        match self {
            Layer::Number(_) | Layer::Mesh(_) | Layer::Table(_) | Layer::Instances(_) => {
                self.clone()
            }
            Layer::F32(f) => Layer::F32(cut(f, halo)),
            Layer::U32(f) => Layer::U32(cut(f, halo)),
            Layer::U8(f) => Layer::U8(cut(f, halo)),
            Layer::Rgba8(f) => Layer::Rgba8(cut(f, halo)),
        }
    }
}

/// How far a stage reads around each sample it writes, in lattice samples:
/// a reach of `d` metres is `ceil(d / spacing)` for the smaller spacing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// Each output sample reads input samples at most this many samples away,
    /// so a tile with that much more halo computes its edge exactly.
    Local(u32),
    /// Each output sample may read any input sample (erosion, flow, rivers):
    /// the stage runs over the evaluation's region whatever reads it, and
    /// its edge is the region's edge: a reader reaching past it reads its
    /// edge samples repeated. Tiles agree only through a shared coarse map.
    Global,
}

/// What every stage of one evaluation shares.
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub lattice: &'a Lattice,
    /// The region this stage writes, its halo included.
    pub region: Region,
    /// The world's seed; a stage derives its own streams from it.
    pub seed: u32,
}

/// A stage kind. Implement it for a parameter struct; the struct is the
/// stage's descriptor, and `params` must feed every field that changes the
/// output into the hasher.
pub trait Stage: Send + Sync {
    /// The kind's name, as the descriptor and the preview name it.
    fn kind(&self) -> &'static str;
    /// The input slots, in the order `run` receives them.
    fn reads(&self) -> &'static [&'static str];
    /// The output slots, in the order `run` returns them.
    fn writes(&self) -> &'static [&'static str];
    /// How far it reads around each sample it writes.
    fn reach(&self) -> Reach {
        Reach::Local(0)
    }
    /// Every parameter that changes the output.
    fn params(&self, h: &mut StableHasher);
    /// The outputs over `cx.region`: a field over its samples, or over its
    /// cells (one fewer along each axis, same start and halo). A field input
    /// covers `cx.region` grown
    /// by the stage's reach (`Local(r)`: `r` more halo samples; `Global`:
    /// the same region).
    fn run(&self, cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String>;
}

/// One output of one node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Port {
    pub node: usize,
    pub slot: usize,
}

struct Node {
    stage: Arc<dyn Stage>,
    inputs: Vec<Port>,
}

/// Stages wired in the order they were added.
#[derive(Default)]
pub struct Graph {
    nodes: Vec<Node>,
}

/// Finished outputs by node key.
pub trait Store {
    fn get(&mut self, key: u64) -> Option<Vec<Layer>>;
    fn put(&mut self, key: u64, outputs: &[Layer]);
    /// A store over the same contents for another thread: what either
    /// keeps the other finds (a tiled terrain evaluates its tiles in
    /// parallel, one fork each).
    fn fork(&self) -> Box<dyn Store + Send>;
}

/// A store in memory, for one process (Tune, tests, the runtime); its
/// forks share it.
#[derive(Clone, Default)]
pub struct MemoryStore(Arc<Mutex<BTreeMap<u64, Vec<Layer>>>>);

impl Store for MemoryStore {
    fn get(&mut self, key: u64) -> Option<Vec<Layer>> {
        self.0.lock().expect("a store").get(&key).cloned()
    }
    fn put(&mut self, key: u64, outputs: &[Layer]) {
        self.0
            .lock()
            .expect("a store")
            .insert(key, outputs.to_vec());
    }
    fn fork(&self) -> Box<dyn Store + Send> {
        Box::new(self.clone())
    }
}

/// A store that keeps nothing, for one evaluation that computes every node.
pub struct NoStore;

impl Store for NoStore {
    fn get(&mut self, _: u64) -> Option<Vec<Layer>> {
        None
    }
    fn put(&mut self, _: u64, _: &[Layer]) {}
    fn fork(&self) -> Box<dyn Store + Send> {
        Box::new(NoStore)
    }
}

/// What one evaluation computed.
pub struct Evaluation {
    /// Each wanted port's layer over the asked region.
    pub layers: Vec<Layer>,
    /// The nodes that ran (the rest came from the store), in order.
    pub ran: Vec<usize>,
    /// Each node's key; 0 for nodes no wanted port needed.
    pub keys: Vec<u64>,
}

impl Graph {
    pub fn new() -> Graph {
        Graph::default()
    }

    /// Adds `stage` reading `inputs` (one per read slot, from earlier
    /// nodes) and answers its node index.
    pub fn add(&mut self, stage: impl Stage + 'static, inputs: &[Port]) -> Result<usize, String> {
        let at = self.nodes.len();
        if inputs.len() != stage.reads().len() {
            return Err(format!(
                "{}: reads {} inputs, given {}",
                stage.kind(),
                stage.reads().len(),
                inputs.len()
            ));
        }
        for p in inputs {
            let ok = p.node < at && p.slot < self.nodes[p.node].stage.writes().len();
            if !ok {
                return Err(format!(
                    "{}: input {p:?} is not an earlier node's output",
                    stage.kind()
                ));
            }
        }
        self.nodes.push(Node {
            stage: Arc::new(stage),
            inputs: inputs.to_vec(),
        });
        Ok(at)
    }

    /// The output of `node` named `slot`.
    pub fn port(&self, node: usize, slot: &str) -> Result<Port, String> {
        let stage = &self.nodes.get(node).ok_or("no such node")?.stage;
        let slot = stage
            .writes()
            .iter()
            .position(|s| *s == slot)
            .ok_or_else(|| format!("{} writes no {slot}", stage.kind()))?;
        Ok(Port { node, slot })
    }

    /// The stage of `node`, for previews and the probe.
    pub fn stage(&self, node: usize) -> &dyn Stage {
        &*self.nodes[node].stage
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Evaluates the nodes `wanted` needs over `region`, reading finished
    /// nodes from `store` and putting the ones it ran there.
    pub fn eval(
        &self,
        lattice: &Lattice,
        region: Region,
        seed: u32,
        wanted: &[Port],
        store: &mut dyn Store,
    ) -> Result<Evaluation, String> {
        self.eval_observed(lattice, region, seed, wanted, store, &mut |_, _| {})
    }

    /// [`Graph::eval`], showing `observe` each needed node's outputs (over
    /// the region it computed) as soon as they are ready, in node order,
    /// whether it ran or came from the store: previews and timings read
    /// them there, so the graph keeps a node's outputs only until its last
    /// reader has run, unless a wanted port names it.
    pub fn eval_observed(
        &self,
        lattice: &Lattice,
        region: Region,
        seed: u32,
        wanted: &[Port],
        store: &mut dyn Store,
        observe: &mut dyn FnMut(usize, &[Layer]),
    ) -> Result<Evaluation, String> {
        // The halo each needed node computes: what its readers need plus
        // their reach, the most over all its readers. A global stage's
        // output depends on the region it runs over, so it runs over the
        // evaluation's region whatever reads it, and a reader reaching past
        // it reads its edge samples repeated: no later stage changes it.
        let n = self.nodes.len();
        let mut halo: Vec<Option<u32>> = vec![None; n];
        for p in wanted {
            let h = halo[p.node].get_or_insert(region.halo);
            *h = (*h).max(region.halo);
        }
        for i in (0..n).rev() {
            let Some(h) = halo[i] else { continue };
            let (h, grow) = match self.nodes[i].stage.reach() {
                Reach::Local(r) => (h, r),
                Reach::Global => (region.halo, 0),
            };
            halo[i] = Some(h);
            for p in &self.nodes[i].inputs {
                let need = h + grow;
                let slot = halo[p.node].get_or_insert(need);
                *slot = (*slot).max(need);
            }
        }
        // The last needed node that reads each node; wanted nodes live on.
        let mut last = vec![None; n];
        for i in 0..n {
            if halo[i].is_some() {
                for p in &self.nodes[i].inputs {
                    last[p.node] = Some(i);
                }
            }
        }
        for p in wanted {
            last[p.node] = Some(usize::MAX);
        }
        let mut keys = vec![0u64; n];
        let mut outputs: Vec<Option<Vec<Layer>>> = vec![None; n];
        let mut ran = Vec::new();
        for i in 0..n {
            let Some(h) = halo[i] else { continue };
            let node = &self.nodes[i];
            let stage = &*node.stage;
            let here = region.with_halo(h);
            let mut k = StableHasher::new();
            k.write_str(stage.kind());
            stage.params(&mut k);
            for v in [lattice.spacing[0].to_bits(), lattice.spacing[1].to_bits()] {
                k.write_u64(v);
            }
            k.write_u64(here.start[0] as u64);
            k.write_u64(here.start[1] as u64);
            k.write_u32(here.size[0]);
            k.write_u32(here.size[1]);
            k.write_u32(here.halo);
            k.write_u32(seed);
            for p in &node.inputs {
                k.write_u64(keys[p.node]);
                k.write_u32(p.slot as u32);
            }
            keys[i] = k.finish();
            if let Some(found) = store.get(keys[i]) {
                observe(i, &found);
                outputs[i] = Some(found);
                Self::release(&mut outputs, &last, &node.inputs, i);
                continue;
            }
            let grow = match stage.reach() {
                Reach::Local(r) => r,
                Reach::Global => 0,
            };
            let inputs: Vec<Cow<Layer>> = node
                .inputs
                .iter()
                .map(|p| {
                    let layer = &outputs[p.node].as_ref().expect("an earlier needed node")[p.slot];
                    match layer.region() {
                        Some(r) if r.halo != h + grow => Cow::Owned(layer.crop(h + grow)),
                        _ => Cow::Borrowed(layer),
                    }
                })
                .collect();
            let refs: Vec<&Layer> = inputs.iter().map(|l| &**l).collect();
            let cx = Context {
                lattice,
                region: here,
                seed,
            };
            let out = stage
                .run(&cx, &refs)
                .map_err(|e| format!("{}: {e}", stage.kind()))?;
            if out.len() != stage.writes().len()
                || out.iter().any(|l| {
                    l.region().is_some_and(|r| {
                        r != here
                            && r != Region {
                                size: [
                                    here.size[0].saturating_sub(1),
                                    here.size[1].saturating_sub(1),
                                ],
                                ..here
                            }
                    })
                })
            {
                return Err(format!(
                    "{}: must write {} layers over its region {here:?} or its cells",
                    stage.kind(),
                    stage.writes().len()
                ));
            }
            drop(inputs);
            store.put(keys[i], &out);
            observe(i, &out);
            outputs[i] = Some(out);
            Self::release(&mut outputs, &last, &node.inputs, i);
            ran.push(i);
        }
        let layers = wanted
            .iter()
            .map(|p| outputs[p.node].as_ref().expect("a wanted node")[p.slot].crop(region.halo))
            .collect();
        Ok(Evaluation { layers, ran, keys })
    }

    /// Drops the outputs of `inputs` whose last reader is node `at`.
    fn release(
        outputs: &mut [Option<Vec<Layer>>],
        last: &[Option<usize>],
        inputs: &[Port],
        at: usize,
    ) {
        for p in inputs {
            if last[p.node] == Some(at) {
                outputs[p.node] = None;
            }
        }
    }
}
