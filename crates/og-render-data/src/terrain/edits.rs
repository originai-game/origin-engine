//! The edits made to one ground, whichever of its terrains are loaded.
//!
//! A ground is a grid of samples without end; a terrain lies on it from its
//! [`TerrainData::start`]. Every edit is kept in the grid's own whole
//! coordinates with the number it was made under, so what it does to a
//! sample depends on neither the terrain it was made through nor the ones
//! loaded then: a terrain made later takes the edits that touch it, in
//! order, and stands as if it had been there.

use super::edit::{self, Brush};
use super::{TerrainData, stamp};
use glam::{DVec2, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// A rectangle of the grid: its first column and row, and how many of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub start: [i32; 2],
    pub size: [u32; 2],
}

impl Rect {
    /// The samples of `d`, its halo's too.
    pub fn of(d: &TerrainData) -> Rect {
        let h = d.halo_samples();
        Rect {
            start: d.start.map(|v| v - h as i32),
            size: [d.columns + 2 * h, d.rows + 2 * h],
        }
    }

    fn end(&self, k: usize) -> i64 {
        i64::from(self.start[k]) + i64::from(self.size[k])
    }

    pub fn meets(&self, o: &Rect) -> bool {
        (0..2).all(|k| i64::from(self.start[k]) < o.end(k) && i64::from(o.start[k]) < self.end(k))
    }
}

/// One edit, in its ground's grid.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    Brush(Brush),
    /// A stamp's: each sample lowered to its value (NaN: not covered), or
    /// with `hole` each cell cut where its value is 1.
    Stamp {
        hole: bool,
        rect: Rect,
        values: Arc<[f32]>,
    },
    /// The hole map over a rectangle of cells, replaced whole.
    Holes {
        rect: Rect,
        cells: Arc<[u8]>,
    },
}

impl Edit {
    /// The samples it can change, on a grid of `cell` metres.
    pub fn rect(&self, cell: Vec2) -> Rect {
        match self {
            Edit::Brush(b) => {
                // A radius has no limit; past these no terrain has a sample.
                let on = |v: DVec2| v.clamp(DVec2::splat(-FAR), DVec2::splat(FAR));
                let r = f64::from(b.radius) / cell.as_dvec2();
                let start = on((b.center - r).floor()).as_ivec2();
                let size = on((b.center + r).ceil()).as_ivec2() - start + 1;
                Rect {
                    start: start.to_array(),
                    size: size.as_uvec2().to_array(),
                }
            }
            // A cell lies between its sample and the next.
            Edit::Stamp {
                hole: true, rect, ..
            }
            | Edit::Holes { rect, .. } => Rect {
                start: rect.start,
                size: rect.size.map(|n| n.saturating_add(1)),
            },
            Edit::Stamp { rect, .. } => *rect,
        }
    }

    /// The points a stamp or a hole map covers.
    pub fn covers(&self) -> u32 {
        match self {
            Edit::Brush(_) => 0,
            Edit::Stamp { hole, values, .. } => {
                let covered = |v: &&f32| if *hole { **v == 1.0 } else { !v.is_nan() };
                values.iter().filter(covered).count() as u32
            }
            Edit::Holes { cells, .. } => cells.len() as u32,
        }
    }

    /// Makes it on `d`, whose control map has `pages`; answers the samples,
    /// cells or texels of its own (not its halo's) it covered.
    pub fn apply(&self, d: &mut TerrainData, pages: usize) -> u32 {
        match self {
            Edit::Brush(b) => edit::apply(d, b, pages),
            Edit::Stamp { hole, rect, values } => stamp::apply(d, *hole, rect, values),
            Edit::Holes { rect, cells } => edit::set_holes(d, rect, cells),
        }
    }
}

/// Samples from the grid's first past which an edit's rectangle is not kept.
const FAR: f64 = (1 << 29) as f64;

/// Samples along a side of the squares [`Edits`] finds its edits by.
const BIN: i32 = 64;
/// The squares an edit is listed in at most: one over more is looked at
/// wherever edits are asked for, which costs less than listing it.
const MOST_BINS: u64 = 64;

/// A ground's edits by the number each was made under.
#[derive(Clone, Debug, Default)]
pub struct Edits {
    /// Metres between its samples along x and z.
    pub cell: Vec2,
    /// Layers of each of its terrains, what a paint brush's counts among.
    pub layers: usize,
    made: BTreeMap<u32, Edit>,
    bins: BTreeMap<[i32; 2], BTreeSet<u32>>,
    /// Those over more than [`MOST_BINS`].
    wide: BTreeSet<u32>,
}

/// The bins `r` lies in.
fn bins(r: &Rect) -> impl Iterator<Item = [i32; 2]> + use<> {
    let span = |k: usize| r.start[k].div_euclid(BIN)..=((r.end(k) - 1) as i32).div_euclid(BIN);
    let (xs, zs) = (span(0), span(1));
    zs.flat_map(move |z| xs.clone().map(move |x| [x, z]))
}

/// Whether `r` is over more than [`MOST_BINS`].
fn wide(r: &Rect) -> bool {
    let across = |k: usize| {
        let bin = i64::from(BIN);
        let last = (r.end(k) - 1).div_euclid(bin);
        (last - i64::from(r.start[k]).div_euclid(bin) + 1).max(0) as u64
    };
    across(0).saturating_mul(across(1)) > MOST_BINS
}

impl Edits {
    pub fn new(cell: Vec2, layers: usize) -> Edits {
        Edits {
            cell,
            layers,
            ..Edits::default()
        }
    }

    pub fn is_empty(&self) -> bool {
        self.made.is_empty()
    }

    /// Every edit, in the order made.
    pub fn iter(&self) -> impl DoubleEndedIterator<Item = (u32, &Edit)> {
        self.made.iter().map(|(n, e)| (*n, e))
    }

    pub fn insert(&mut self, number: u32, edit: Edit) {
        let rect = edit.rect(self.cell);
        if wide(&rect) {
            self.wide.insert(number);
        } else {
            for b in bins(&rect) {
                self.bins.entry(b).or_default().insert(number);
            }
        }
        self.made.insert(number, edit);
    }

    pub fn get(&self, number: u32) -> Option<&Edit> {
        self.made.get(&number)
    }

    pub fn remove(&mut self, number: u32) -> Option<Edit> {
        let edit = self.made.remove(&number)?;
        if self.wide.remove(&number) {
            return Some(edit);
        }
        for b in bins(&edit.rect(self.cell)) {
            if let Some(bin) = self.bins.get_mut(&b) {
                bin.remove(&number);
                if bin.is_empty() {
                    self.bins.remove(&b);
                }
            }
        }
        Some(edit)
    }

    /// The edits that can change a sample of `r`, in the order made. Reads
    /// the bins under `r` and the wide edits, however many lie elsewhere.
    pub fn over(&self, r: Rect) -> Vec<&Edit> {
        let near: BTreeSet<u32> = bins(&r)
            .filter_map(|b| self.bins.get(&b))
            .flatten()
            .chain(&self.wide)
            .copied()
            .collect();
        near.iter()
            .map(|n| &self.made[n])
            .filter(|e| e.rect(self.cell).meets(&r))
            .collect()
    }
}
