//! Where the snow lies in the GPU's buffers. Each object's is in pages of its
//! own, written when it changes: of all the snow round an eye that walks, a
//! frame changes little.

use super::geometry::{Draping, MAX_POINTS, Point};
use super::settle::{Bed, FULL};
use super::*;
use glam::{Mat3, Mat4};
use rustc_hash::FxHashMap;
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::Arc;

/// The points to a page (mesh_snow.wgsl `SNOW_PAGE`), and its indices: a
/// surface has about two triangles a point, its skirts included.
const PAGE: usize = 16;
const INDICES: usize = 6 * PAGE;
pub(super) const MAX_INDICES: usize = 6 * MAX_POINTS;
pub(super) const PAGES: usize = MAX_POINTS / PAGE;

/// How many points the pages of `points` have.
pub(super) fn paged(points: usize) -> usize {
    points.next_multiple_of(PAGE)
}

/// Which instance: its name ([`crate::SceneObjects::instance_keys`]), its mesh,
/// which a level fading into another does not share, and which of those alike
/// in both it is. Its place in the list is no name: when one object there
/// changes to a level of more parts, all behind it move on.
pub(super) type Name = (u64, u32, u32, u32);

/// The snow of one object, but for how much of it lies: what its pages hold.
#[derive(Clone)]
pub(super) struct Piece {
    pub snow: Snow,
    /// From where it lies to where it lay a frame ago.
    pub prev: Mat4,
    pub casts: bool,
}

#[derive(Clone)]
pub(super) enum Snow {
    /// Its points are where it lies.
    Draped(Arc<Draping>),
    InBed {
        bed: Arc<Bed>,
        /// The object's origin and turn since the snow settled, and the bed's
        /// corner from there.
        place: (Vec3, Mat3, Vec3),
        amount: f32,
    },
}

impl PartialEq for Piece {
    fn eq(&self, other: &Self) -> bool {
        (self.prev, self.casts) == (other.prev, other.casts)
            && match (&self.snow, &other.snow) {
                (Snow::Draped(a), Snow::Draped(b)) => Arc::ptr_eq(a, b),
                (
                    Snow::InBed { bed, place, amount },
                    Snow::InBed {
                        bed: other,
                        place: there,
                        amount: much,
                    },
                ) => Arc::ptr_eq(bed, other) && (place, amount) == (there, much),
                _ => false,
            }
    }
}

impl Piece {
    fn points(&self) -> Vec<Point> {
        let prev = self.prev;
        match &self.snow {
            Snow::Draped(d) if prev == Mat4::IDENTITY => d.points.clone(),
            Snow::Draped(d) => {
                let moved = d.points.iter().map(|&[p, n, was]| {
                    let at = prev.transform_point3(Vec3::from_slice(&was));
                    [p, n, at.extend(was[3]).to_array()]
                });
                moved.collect()
            }
            Snow::InBed {
                bed,
                place: (origin, turned, low),
                amount,
            } => {
                let laid = bed.points.iter().map(|&(at, n, depth)| {
                    let p = *origin + *turned * (*low + at);
                    let n = (*turned * n).normalize_or(Vec3::Y);
                    [
                        p.extend(*amount).to_array(),
                        n.extend(depth / FULL).to_array(),
                        prev.transform_point3(p).extend(2.0).to_array(),
                    ]
                });
                laid.collect()
            }
        }
    }

    fn indices(&self) -> &[u32] {
        match &self.snow {
            Snow::Draped(d) => &d.indices,
            Snow::InBed { bed, .. } => &bed.indices,
        }
    }
}

struct Slot {
    piece: Piece,
    points: Vec<u32>,
    indices: Vec<u32>,
    bounds: (Vec3, Vec3),
    /// Whether this frame's snow has it.
    used: bool,
}

/// A buffer in pages: what it holds, which are free, and which were written
/// since it was last uploaded.
struct Pages<T> {
    page: usize,
    held: Vec<T>,
    free: BTreeSet<u32>,
    written: BTreeSet<u32>,
}

impl<T: bytemuck::Pod> Pages<T> {
    fn new(page: usize, count: usize) -> Self {
        Self {
            page,
            held: vec![T::zeroed(); page * count],
            free: (0..count as u32).collect(),
            written: BTreeSet::new(),
        }
    }

    /// Writes `data` to free pages, from the first on or the `last` back.
    fn write(&mut self, data: &[T], last: bool) -> Vec<u32> {
        let chunks = data.chunks(self.page).map(|chunk| {
            let page = if last {
                self.free.pop_last()
            } else {
                self.free.pop_first()
            };
            let page = page.expect("there is room");
            let held = &mut self.held[page as usize * self.page..][..self.page];
            held[..chunk.len()].copy_from_slice(chunk);
            held[chunk.len()..].fill(T::zeroed());
            self.written.insert(page);
            page
        });
        chunks.collect()
    }

    fn upload(&mut self, queue: &wgpu::Queue, buffer: &wgpu::Buffer) {
        let written = std::mem::take(&mut self.written);
        let mut pages = written.into_iter().map(|p| p as usize).peekable();
        while let Some(first) = pages.next() {
            let mut end = first + 1;
            while pages.next_if_eq(&end).is_some() {
                end += 1;
            }
            let data = &self.held[first * self.page..end * self.page];
            let at = first * self.page * size_of::<T>();
            crate::traffic::write_buffer(queue, buffer, at as u64, bytemuck::cast_slice(data));
        }
    }
}

struct Buffers {
    points: Pages<Point>,
    /// What casts a shadow from the first page on, and the rest from the last
    /// back: each is one draw. A free page between is of no triangles.
    indices: Pages<u32>,
}

#[derive(Default)]
pub(super) struct Laid {
    /// By the instance that carries it.
    slots: FxHashMap<Name, Slot>,
    /// (Made for the first snow.)
    buffers: Option<Buffers>,
    /// By page of points: how much of a bed lies, or how far from the eye a
    /// draped surface reaches (m).
    shares: Vec<f32>,
}

impl Laid {
    /// Has each instance carry this, and no other any: with how much of it
    /// lies ([`Self::shares`]).
    pub fn place(&mut self, mut pieces: Vec<(Name, Piece, f32)>) {
        // (A surface out of reach is draped with nothing.)
        pieces.retain(|(_, piece, _)| !piece.indices().is_empty());
        if pieces.is_empty() && self.slots.is_empty() {
            return;
        }
        let Buffers { points, indices } = self.buffers.get_or_insert_with(|| Buffers {
            points: Pages::new(PAGE, PAGES),
            indices: Pages::new(INDICES, PAGES),
        });
        self.shares.resize(PAGES, 0.0);
        let mut changed = Vec::new();
        for (k, piece, share) in pieces {
            match self.slots.get_mut(&k) {
                Some(slot) if slot.piece == piece => {
                    slot.used = true;
                    for &page in &slot.points {
                        self.shares[page as usize] = share;
                    }
                }
                _ => changed.push((k, piece, share)),
            }
        }
        // What is gone leaves first: the rest may need its room.
        self.slots.retain(|_, slot| {
            let used = std::mem::replace(&mut slot.used, false);
            if !used {
                points.free.extend(&slot.points);
                for &page in &slot.indices {
                    indices.held[page as usize * INDICES..][..INDICES].fill(0);
                }
                indices.written.extend(&slot.indices);
                indices.free.extend(&slot.indices);
            }
            used
        });
        for (k, piece, share) in changed {
            let at = piece.points();
            let faces = piece.indices();
            if at.len().div_ceil(PAGE) > points.free.len()
                || faces.len().div_ceil(INDICES) > indices.free.len()
            {
                continue;
            }
            let mut bounds = (Vec3::INFINITY, Vec3::NEG_INFINITY);
            for [p, ..] in &at {
                let p = Vec3::from_slice(p);
                bounds = (bounds.0.min(p), bounds.1.max(p));
            }
            let pages = points.write(&at, false);
            for &page in &pages {
                self.shares[page as usize] = share;
            }
            let of = |&i: &u32| pages[i as usize / PAGE] * PAGE as u32 + i % PAGE as u32;
            let faces: Vec<u32> = faces.iter().map(of).collect();
            let slot = Slot {
                indices: indices.write(&faces, !piece.casts),
                points: pages,
                piece,
                bounds,
                used: false,
            };
            self.slots.insert(k, slot);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The box of what casts a shadow.
    pub fn casters(&self) -> Option<(Vec3, Vec3)> {
        let casts = self.slots.values().filter(|slot| slot.piece.casts);
        casts
            .map(|slot| slot.bounds)
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// How many points there are, free ones between them too.
    pub fn points(&self) -> usize {
        let pages = self.slots.values().flat_map(|slot| &slot.points);
        pages.max().map_or(0, |&page| (page as usize + 1) * PAGE)
    }

    /// The indices of what casts a shadow, and of what does not.
    pub fn draws(&self) -> [Range<u32>; 2] {
        let pages = |casts| {
            let of = self.slots.values().filter(move |s| s.piece.casts == casts);
            of.flat_map(|slot| slot.indices.iter().copied())
        };
        let (page, all) = (INDICES as u32, MAX_INDICES as u32);
        let casting = pages(true).max().map_or(0, |last| (last + 1) * page);
        let still = pages(false).min().map_or(all, |first| first * page);
        [0..casting, still..all]
    }

    /// Writes what changed to buffers that hold the rest, or all of it to
    /// `new` ones.
    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        [at, faces, shares]: [&wgpu::Buffer; 3],
        new: bool,
    ) {
        let end = self.points().div_ceil(PAGE);
        let Some(Buffers { points, indices }) = &mut self.buffers else {
            return;
        };
        if new {
            for slot in self.slots.values() {
                points.written.extend(&slot.points);
                indices.written.extend(&slot.indices);
            }
        }
        points.upload(queue, at);
        indices.upload(queue, faces);
        let data = bytemuck::cast_slice(&self.shares[..end]);
        crate::traffic::write_buffer(queue, shares, 0, data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A strip of `n` points beside the line `z`.
    fn strip(n: usize, z: f32) -> Snow {
        let at = |i: usize| Vec3::new(i as f32, 0.0, z + (i % 2) as f32);
        let bed = Bed {
            points: (0..n).map(|i| (at(i), Vec3::Y, FULL)).collect(),
            indices: (2..n as u32).flat_map(|i| [i - 2, i - 1, i]).collect(),
        };
        Snow::InBed {
            bed: Arc::new(bed),
            place: (Vec3::ZERO, Mat3::IDENTITY, Vec3::ZERO),
            amount: 1.0,
        }
    }

    /// Each triangle a draw has: where its corners are, and their share.
    fn drawn(laid: &Laid, range: Range<u32>) -> Vec<([[f32; 3]; 3], f32)> {
        let Buffers { points, indices } = laid.buffers.as_ref().unwrap();
        let held = &indices.held[range.start as usize..range.end as usize];
        let faces = held.as_chunks::<3>().0.iter().filter(|f| f[0] != f[1]);
        let mut all: Vec<_> = faces
            .map(|f| {
                let at = f.map(|i| {
                    let p = points.held[i as usize][0];
                    [p[0], p[1], p[2]]
                });
                (at, laid.shares[f[0] as usize / PAGE])
            })
            .collect();
        all.sort_by(|a, b| a.partial_cmp(b).unwrap());
        all
    }

    #[test]
    fn what_changes_is_written_and_what_is_gone_is_drawn_no_more() {
        let piece = |snow: &Snow, casts| Piece {
            snow: snow.clone(),
            prev: Mat4::IDENTITY,
            casts,
        };
        let snow = [70, 5, 200, 33].map(|n| strip(n, n as f32));
        let check = |laid: &Laid, have: &[(usize, bool, f32)]| {
            for (casts, range) in [true, false].into_iter().zip(laid.draws()) {
                let mut want = Vec::new();
                for &(k, _, share) in have.iter().filter(|h| h.1 == casts) {
                    let (at, faces) = (piece(&snow[k], casts).points(), piece(&snow[k], casts));
                    let corner = |&i: &u32| {
                        let p = at[i as usize][0];
                        [p[0], p[1], p[2]]
                    };
                    let faces = faces.indices().as_chunks::<3>().0.iter();
                    want.extend(faces.map(|f| (f.each_ref().map(corner), share)));
                }
                want.sort_by(|a, b| a.partial_cmp(b).unwrap());
                assert!(drawn(laid, range) == want, "{have:?}");
            }
        };
        let mut laid = Laid::default();
        let mut written = |have: &[(usize, bool, f32)]| {
            let pieces = have
                .iter()
                .map(|&(k, c, share)| ((k as u64, 0, 0, 0), piece(&snow[k], c), share));
            laid.place(pieces.collect());
            check(&laid, have);
            let b = laid.buffers.as_mut().unwrap();
            let pages = [&mut b.points.written, &mut b.indices.written];
            pages.map(|w| std::mem::take(w).len())
        };
        let all = [
            (0, true, 1.0),
            (1, false, 0.5),
            (2, true, 1.0),
            (3, false, 1.0),
        ];
        assert_eq!(written(&all), [5 + 1 + 13 + 3, 3 + 1 + 7 + 1]);
        // How much of it lies changes no page, nor does the order.
        let mut thin = all.map(|(k, casts, share)| (k, casts, 0.5 * share));
        thin.reverse();
        assert_eq!(written(&thin), [0, 0]);
        // One goes, one casts no more; then that one's room is taken again.
        let fewer = [(0, false, 1.0), (1, false, 1.0), (3, false, 1.0)];
        assert_eq!(written(&fewer)[0], 5);
        assert_eq!(written(&all)[0], 5 + 13);
        assert_eq!(written(&[])[0], 0);
        laid.place(vec![((4, 0, 0, 0), piece(&strip(2, 0.0), true), 1.0)]);
        assert!(laid.is_empty() && laid.points() == 0 && laid.casters().is_none());
        let b = laid.buffers.as_ref().unwrap();
        assert!(b.indices.held.iter().all(|i| *i == 0));
        assert_eq!([b.points.free.len(), b.indices.free.len()], [PAGES; 2]);
    }
}
