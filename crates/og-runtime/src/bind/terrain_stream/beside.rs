//! Which terrains stand beside each streamed one and what they add to its
//! tiles' horizons ([`og_render::BesideBuild`]), made away from the frame.
//!
//! What a tile ends with depends on the terrains drawn now, never on the
//! order they came in: each adds its own part to a maximum, and one that
//! goes, moves or is edited is taken out before it is read again.

use super::{Drawn, Key, Tiles};
use og_render::{Beside, BesideBuild, FieldTiles, FieldVersion};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Ticks a terrain's field stays as it is before the terrains beside it
/// read it again: a brush held down does not start them over each tick.
const REST: u64 = 15;

/// A terrain beside another: how it lies, and which field it was.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Near {
    at: Beside,
    field: FieldVersion,
    /// Its place in the streamer.
    index: usize,
}

/// What the terrains beside one gave a tile's horizon.
#[derive(Clone)]
pub(super) struct Shaded {
    /// Those it holds; `None` once the tile's own ground was edited, when
    /// all of them are read anew.
    pub by: Option<Arc<[Near]>>,
    pub horizon: Arc<[u32]>,
}

/// One tile's part being made.
pub(super) struct Shading {
    /// Its job on a worker.
    #[cfg(not(target_arch = "wasm32"))]
    pub sent: Option<(u64, Arc<()>)>,
    pub by: Arc<[Near]>,
    /// The tick a scripted run shows it at.
    pub due: u64,
    /// The work itself, where no thread took it.
    pub job: Option<Box<Job>>,
    pub done: Option<Arc<[u32]>>,
}

/// What makes a tile's part, on any thread.
pub(super) struct Job {
    field: FieldTiles,
    index: u32,
    made: Option<Arc<[u32]>>,
    gone: Vec<Beside>,
    /// The terrains to read, and whether each is in `made`.
    read: Vec<(FieldTiles, Beside, bool)>,
    build: Option<BesideBuild>,
    next: usize,
}

impl Job {
    /// One terrain more; answers the whole after the last.
    pub fn step(&mut self) -> Option<Arc<[u32]>> {
        let build = self.build.get_or_insert_with(|| {
            self.field
                .begin_beside(self.index, self.made.as_deref(), &self.gone)
        });
        if let Some((other, at, stays)) = self.read.get(self.next) {
            self.field.add_beside(build, other, at, *stays);
            self.next += 1;
            return None;
        }
        let build = self.build.take().expect("begun above");
        Some(self.field.finish_beside(build).into())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn run(mut self) -> Arc<[u32]> {
        loop {
            if let Some(horizon) = self.step() {
                return horizon;
            }
        }
    }

    /// The terrains it reads: what its time goes with.
    pub fn reads(&self) -> usize {
        self.read.len()
    }
}

/// A field as its neighbours know it, and the tick it last changed.
#[derive(Clone)]
struct Known {
    /// The field and its height range that those beside it hold.
    read: (FieldVersion, (f32, f32)),
    now: FieldVersion,
    changed: u64,
}

/// Where a terrain stood when the lists were made.
type Place = (usize, FieldVersion, glam::Mat4, (f32, f32), [bool; 2]);

/// The terrains beside each drawn one.
#[derive(Clone, Default)]
pub(super) struct Around {
    known: BTreeMap<usize, Known>,
    places: Vec<Place>,
    lists: BTreeMap<usize, Arc<[Near]>>,
}

impl Around {
    /// Brings the lists to the terrains `here` (drawn, and not waiting for
    /// their first tiles) at `tick`; at once, whatever was just edited, when `settle`.
    pub fn update(&mut self, here: &[&Drawn], tick: u64, settle: bool) {
        let field = |d: &Drawn| match &d.tiles {
            Tiles::Field(f) => Some(f.version().clone()),
            Tiles::Cooked(_) => None,
        };
        self.known.retain(|i, _| here.iter().any(|d| d.index == *i));
        let mut places: Vec<Place> = Vec::new();
        for d in here {
            let Some(now) = field(d) else { continue };
            let k = self.known.entry(d.index).or_insert_with(|| Known {
                read: (now.clone(), d.range),
                now: now.clone(),
                changed: 0,
            });
            if k.now != now {
                k.now = now;
                k.changed = tick;
            }
            if settle || rested(k, tick) {
                k.read = (k.now.clone(), d.range);
            }
            let t = d.terrain;
            let sees = [t.horizon_shadows, t.visible && t.cast_shadows];
            let (field, range) = k.read.clone();
            places.push((d.index, field, t.transform, range, sees));
        }
        if places == self.places {
            return;
        }
        let layout: BTreeMap<usize, _> = here.iter().map(|d| (d.index, d.tiles.layout())).collect();
        let mut lists = BTreeMap::new();
        for a in &places {
            // Data drawn twice has one set of tiles for both places.
            let twice = places.iter().filter(|p| p.0 == a.0).count() > 1;
            let near = |b: &Place| {
                let at = Beside::new((&layout[&a.0], a.2, a.3), (&layout[&b.0], b.2, b.3))?;
                (a.4[0] && !twice && b.4[1] && a.0 != b.0).then(|| Near {
                    at,
                    field: b.1.clone(),
                    index: b.0,
                })
            };
            let list: Arc<[Near]> = places.iter().filter_map(near).collect();
            // The same terrains keep the same list: a shift of the world's
            // origin moves them all alike.
            let list = match self.lists.get(&a.0) {
                Some(was) if **was == *list => was.clone(),
                _ => list,
            };
            lists.insert(a.0, list);
        }
        (self.places, self.lists) = (places, lists);
    }

    /// The terrains beside terrain `index`.
    pub fn of(&self, index: usize) -> Option<&Arc<[Near]>> {
        self.lists.get(&index)
    }

    /// Whether terrain `index` has not been edited for a while.
    pub fn rested(&self, index: usize, tick: u64) -> bool {
        self.known.get(&index).is_none_or(|k| rested(k, tick))
    }
}

fn rested(k: &Known, tick: u64) -> bool {
    k.changed == 0 || !(k.changed..k.changed + REST).contains(&tick)
}

/// Whether tile part `had` holds all of `list` and no other.
pub(super) fn current(had: Option<&Shaded>, list: &Arc<[Near]>) -> bool {
    match had {
        None => list.is_empty(),
        Some(s) => s.by.as_ref().is_some_and(|by| Arc::ptr_eq(by, list)),
    }
}

/// What brings tile `key`'s part from `had` to `list`.
pub(super) fn job(
    key: Key,
    fields: &BTreeMap<usize, FieldTiles>,
    had: Option<&Shaded>,
    list: &[Near],
) -> Option<Job> {
    let held = had.and_then(|s| Some((s.by.as_ref()?, s.horizon.clone())));
    let was: &[Near] = held.as_ref().map_or(&[], |h| h.0);
    let read = list
        .iter()
        .map(|n| Some((fields.get(&n.index)?.clone(), n.at, was.contains(n))))
        .collect::<Option<_>>()?;
    let gone = was.iter().filter(|n| !list.contains(n)).map(|n| n.at);
    Some(Job {
        field: fields.get(&key.0)?.clone(),
        index: key.1,
        gone: gone.collect(),
        read,
        made: held.map(|h| h.1),
        build: None,
        next: 0,
    })
}
