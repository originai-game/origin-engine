//! The top level, in two trees under one root: what has stood still keeps a
//! tree of its own from frame to frame, in a slot among the bottom levels,
//! and the rest, a small one, is refitted and written every frame it changes.
//!
//! What stands is told from the instances alone: one whose transform, mesh
//! and look have not changed for [`SETTLED`] frames, or one of the
//! [`GiScene::standing`]. An instance the standing tree holds that moves,
//! changes or goes has its record struck out in that frame, and is traced
//! from the small tree where it is now, so every frame traces exactly what
//! was placed. The next standing tree is built a part a frame over
//! [`SPREAD`] frames beside the one in use.

use super::*;
use std::collections::hash_map::Entry;
use std::hash::{BuildHasherDefault, Hasher};

/// The frames an object stands still before the standing tree takes it.
const SETTLED: u32 = 60;
/// The frames the next standing tree is built over.
const SPREAD: u32 = 16;
/// The fewest that are worth one: fewer are as well built every frame.
const FEWEST: usize = 64;
/// It is begun at once when more than one in this many is not in it.
const LOOSE: usize = 16;
/// The deepest either tree is: the root joins them.
const DEPTH: usize = TLAS_MAX_DEPTH - 1;
/// The most emitters the probes sample, and the widest of them (m²): a wider one
/// their rays meet often enough.
const GLOWS: usize = 64;
const GLOW_AREA: f32 = 0.5;
/// color.wgsl's.
const LUMA: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
/// A record no ray meets: it takes every ray far off its level's box.
const STRUCK: [[f32; 4]; INSTANCE_STRIDE] = {
    let far = [0.0, 0.0, 0.0, 1e9];
    [far, far, far, [0.0; 4], [0.0; 4], [0.0; 4]]
};

/// Tells one placed instance from another.
fn key(p: &Placed) -> u64 {
    let mix = |h: u64, word: u64| og_core::hash::mix64(h.rotate_left(17) ^ word);
    let floats = |h: u64, v: &[f32]| {
        v.chunks(2).fold(h, |h, two| {
            let word = two.iter().fold(0, |w, f| w << 32 | u64::from(f.to_bits()));
            mix(h, word)
        })
    };
    let [kind, index, revision, fine] = match p.source {
        Source::Mesh(i, revision, detail) => [1, i as u64, revision, detail as u64],
        Source::Terrain(i, revision, samples) => [2, i as u64, revision, u64::from(samples)],
    };
    let mut h = [kind, index, revision, fine].into_iter().fold(0, mix);
    h = floats(h, &p.transform.to_cols_array());
    h = floats(h, &p.albedo.to_array());
    h = floats(h, &p.emissive.to_array());
    h = floats(
        h,
        &[
            p.foliage,
            p.coverage.unwrap_or(-1.0),
            f32::from(u8::from(p.two_sided)),
        ],
    );
    if let Some(m) = p.map {
        h = mix(h, m.texture.index() as u64 + 1);
        h = floats(h, &[m.uv.offset.x, m.uv.offset.y, m.uv.rotation]);
        h = floats(h, &[m.uv.scale.x, m.uv.scale.y]);
        h = floats(h, &m.albedo.to_array());
    }
    h
}

/// Hashes a [`key`] as itself: it is mixed already.
#[derive(Default)]
struct Itself(u64);

impl Hasher for Itself {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, _: &[u8]) {
        unreachable!("only keys are hashed")
    }

    fn write_u64(&mut self, key: u64) {
        self.0 = key;
    }
}

type ByKey<V> = std::collections::HashMap<u64, V, BuildHasherDefault<Itself>>;

/// The tree of what stands.
struct Standing {
    slot: Slot,
    bvh: Bvh,
    /// What its leaves name, in order, each once, and where each is.
    items: Vec<Placed>,
    index: ByKey<u32>,
    /// How many of the placed each item is now: none, it is struck out.
    claims: Vec<u32>,
    /// What each item's record was written with: its colours, or struck out.
    written: Vec<Option<u32>>,
}

impl Standing {
    fn words(bvh: &Bvh, items: usize) -> usize {
        2 * bvh.nodes.len() + INSTANCE_STRIDE * items
    }

    fn records(&self) -> usize {
        self.slot.offset + 2 * self.bvh.nodes.len()
    }
}

/// The next one, part way built.
struct Making {
    items: Vec<Placed>,
    index: ByKey<u32>,
    boxes: Vec<Aabb>,
    build: Build,
    /// The items a frame goes over, and the frames left.
    share: usize,
    frames: u32,
}

#[derive(Default)]
pub(super) struct Top {
    /// How many of the placed, the first, are objects.
    objects: usize,
    /// The frames each object has stood.
    age: Vec<u32>,
    /// Poses before small movements began, until the field wakes again.
    anchors: FxHashMap<usize, Mat4>,
    /// One past each placed instance's item in the standing tree (0: none).
    at: Vec<u32>,
    /// Each placed instance's [`key`] when that was found.
    keys: Vec<u64>,
    standing: Option<Standing>,
    making: Option<Making>,
    /// The last layout of moving instances and its traversal cost at build time.
    loose: Bvh,
    built_cost: f32,
    /// The frames since the standing tree was made.
    since: u32,
    /// Whether it was due to be made again the frame before: a frame that
    /// finds it so has work of its own.
    due: bool,
}

impl GiScene {
    /// Whether the next standing tree is being built.
    pub fn making(&self) -> bool {
        self.top.making.is_some()
    }

    /// The world bounds of each of the placed `take` picks, but for one with
    /// nothing to hit.
    fn bounds(&self, take: impl Fn(usize) -> bool) -> impl Iterator<Item = (usize, Aabb)> {
        // Copies of one thing stand together.
        let mut last = None;
        let mut level = move |s: Source| match last {
            Some((source, bounds)) if source == s => bounds,
            _ => {
                let bounds = (self.levels[&s].bvh.nodes.first())
                    .map(|root| root.bounds)
                    .filter(|b| b.min.x <= b.max.x);
                last = Some((s, bounds));
                bounds
            }
        };
        (self.last_placed.iter().enumerate())
            .filter(move |&(i, _)| take(i))
            .filter_map(move |(i, p)| Some((i, transformed(&level(p.source)?, &p.transform))))
    }

    /// Where `s`'s bottom level is: its root and its first triangle.
    fn level_at(&self, s: Source) -> [u32; 2] {
        let root = self.slots[&s].offset;
        [root, root + 2 * self.levels[&s].bvh.nodes.len()].map(|at| at as u32)
    }

    /// How wide `p` shows, in square metres, where it is an emitter the probes
    /// sample: a closed one so small that few of their rays would meet it. Else 0.
    fn glow(&self, p: &Placed) -> f32 {
        if p.emissive == Vec3::ZERO {
            return 0.0;
        }
        let outline = self.outline(p);
        let inv = p.transform.inverse();
        let widest = [Vec3::X, Vec3::Y, Vec3::Z]
            .map(|d| outline.truncate().dot(inv.transform_vector3(d).abs()))
            .into_iter()
            .fold(0.0, f32::max);
        if widest < GLOW_AREA { widest } else { 0.0 }
    }

    /// Its level's outline, times what its transform makes of a volume: along
    /// `d` of the world it shows as much as that along `d` taken to its space.
    fn outline(&self, p: &Placed) -> Vec4 {
        let o = self.levels[&p.source].outline;
        (o.truncate() * p.transform.determinant().abs()).extend(o.w)
    }

    /// Lists the emitters the probes sample after the top level: the
    /// [`GLOWS`] that give the most light.
    fn list_glows(&mut self, loose: &[(usize, usize)]) {
        let standing = self.top.standing.as_ref().map_or(0, Standing::records);
        let held = (self.top.at.iter().enumerate())
            .filter(|&(_, &at)| at > 0)
            .map(|(i, &at)| (i, standing + INSTANCE_STRIDE * (at as usize - 1)));
        let mut found: Vec<(f32, usize, usize)> = held
            .chain(loose.iter().copied())
            .filter(|&(i, _)| self.last_placed[i].emissive != Vec3::ZERO)
            .map(|(i, record)| {
                let glow = Vec4::from(self.words[record + 5]);
                (glow.truncate().dot(LUMA) * glow.w, record, i)
            })
            .filter(|f| f.0 > 0.0)
            .collect();
        // (Copies in one place share a record.)
        found.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        found.dedup_by_key(|f| f.1);
        // Told from the light alone, a hair over what the shader makes of it.
        let least = found.get(GLOWS).map_or(0.0, |f| f.0 * 1.0001);
        found.truncate(GLOWS);
        found.retain(|f| f.0 > least * 1.0001);
        self.glows = self.words.len();
        self.words
            .push([f32::from_bits(found.len() as u32), least, 0.0, 0.0]);
        for (_, record, i) in found {
            let p = &self.last_placed[i];
            let bounds = self.levels[&p.source].bvh.nodes[0].bounds;
            let middle = p.transform.transform_point3(bounds.centre());
            let entry = [
                middle.extend(f32::from_bits(record as u32)),
                self.outline(p),
            ];
            self.words.extend(entry.map(|v| v.to_array()));
        }
    }

    fn record(
        &self,
        p: &Placed,
        [root, first]: [u32; 2],
        colors: u32,
    ) -> [[f32; 4]; INSTANCE_STRIDE] {
        let inv = p.transform.inverse();
        // Leaves let past what crosses their cut-out, and what the larger
        // ones they were simplified to have too much of.
        let stops = p.coverage.map_or(1.0, |covered| {
            (covered * self.levels[&p.source].share).clamp(1e-3, 1.0)
        });
        let albedo = match p.map {
            Some(m) if colors != 0 => m.albedo,
            _ => p.albedo,
        };
        [
            inv.row(0).to_array(),
            inv.row(1).to_array(),
            inv.row(2).to_array(),
            [
                f32::from_bits(root),
                if p.two_sided { stops } else { -stops },
                f32::from_bits(colors),
                f32::from_bits(first),
            ],
            albedo.extend(p.foliage).to_array(),
            p.emissive.extend(self.glow(p)).to_array(),
        ]
    }

    /// The top level over `self.last_placed`, just changed, whose bottom
    /// levels all have their slots.
    pub(super) fn lay_top(&mut self) {
        self.top.anchors.clear();
        let n = self.last_placed.len();
        // The objects before stood first among what was placed.
        let ages: ByKey<u32> = (self.top.keys.iter().copied())
            .zip(self.top.age.iter().copied())
            .collect();
        self.top.objects = n - self.standing.min(n);
        self.top.keys.clear();
        self.top.keys.extend(self.last_placed.iter().map(key));
        self.top.age = (self.top.keys[..self.top.objects].iter())
            .map(|key| ages.get(key).map_or(0, |age| age.saturating_add(1)))
            .collect();
        self.claim();
        let free: usize = self.room.free.iter().map(|f| f.1).sum();
        if self.room.end > COMPACT_ABOVE && 2 * free > self.room.end {
            self.compact();
            self.claim();
        }
        self.finish_top();
    }

    /// The field woke: measure further travel from the poses it sees now.
    pub fn anchor(&mut self) {
        self.top.anchors.clear();
    }

    /// Follows `objects` where they are those of the frame before and only
    /// moved, if at all. Every change reaches the tree; only movement past
    /// `tolerance` wakes the entire field. None for a change of look or mesh.
    pub fn follow(&mut self, objects: &[Placed], tolerance: f32) -> Option<bool> {
        let was = &self.last_placed[..self.top.objects];
        let same = |(a, b): (&Placed, &Placed)| {
            let there = Placed {
                transform: b.transform,
                ..*a
            };
            there == *b && scale_of(&a.transform) == scale_of(&b.transform)
        };
        if was.len() != objects.len() || !was.iter().zip(objects).all(same) {
            return None;
        }
        let mut standing = self.top.standing.take();
        let mut moved = false;
        let mut wake = false;
        for (i, p) in objects.iter().enumerate() {
            if self.last_placed[i].transform == p.transform {
                self.top.age[i] = self.top.age[i].saturating_add(1);
                continue;
            }
            moved = true;
            if !wake {
                // Bound the displacement of every point, including the tip
                // of a turning object. Compare to the anchor, not last frame:
                // slow travel must add up, suspension jitter must not.
                let anchor = self
                    .top
                    .anchors
                    .entry(i)
                    .or_insert(self.last_placed[i].transform);
                let d = p.transform - *anchor;
                wake = self.levels[&p.source]
                    .bvh
                    .nodes
                    .first()
                    .is_some_and(|node| {
                        box_corners(&node.bounds).any(|corner| {
                            (d * corner.extend(1.0)).length_squared() >= tolerance * tolerance
                        })
                    });
            }
            self.last_placed[i] = *p;
            self.top.keys[i] = key(p);
            self.top.age[i] = 0;
            let at = std::mem::take(&mut self.top.at[i]) as usize;
            if let Some(s) = standing.as_mut().filter(|_| at > 0) {
                s.claims[at - 1] -= 1;
                if s.claims[at - 1] == 0 {
                    self.write_record(s, at - 1, None);
                }
            }
        }
        self.top.standing = standing;
        if moved || self.making() || self.due() {
            self.finish_top();
        }
        Some(wake)
    }

    /// Builds the standing tree on, takes it in when it is done, and writes
    /// the small one.
    fn finish_top(&mut self) {
        self.top.since = self.top.since.saturating_add(1);
        // With none in use there is nothing to trace meanwhile but every
        // instance in the small tree: as well built whole.
        let now = self.top.standing.is_none() && self.standing > 0;
        let due = !self.making() && self.due();
        if due && (now || self.top.due) {
            self.begin();
        }
        self.top.due = due;
        if self.make(now) {
            self.claim();
        }
        if !self.has_room() {
            // Laid out again over nothing that is struck out.
            (self.top.standing, self.top.making) = (None, None);
            self.compact();
            self.claim();
            if self.standing > 0 {
                self.begin();
                self.make(true);
                self.claim();
            }
        }
        self.pack_loose();
        self.join_dirty();
    }

    /// Whether the buffer has room for the small tree after the last slot.
    fn has_room(&self) -> bool {
        let loose = self.top.at.iter().filter(|&&at| at == 0).count();
        let most = match &self.top.standing {
            Some(_) => TOP_STRIDE * loose + 2,
            None => TOP_STRIDE * loose.max(1),
        };
        let most = most + 1 + 2 * GLOWS;
        (self.limit).is_none_or(|limit| self.room.end + most <= limit)
    }

    /// Whether the placed instance `i` has stood.
    fn settled(&self, i: usize) -> bool {
        self.top.age.get(i).is_none_or(|&age| age >= SETTLED)
    }

    /// Whether the standing tree is far enough from what stands to be made
    /// again.
    fn due(&self) -> bool {
        let loose = (self.bounds(|i| self.top.at[i] == 0 && self.settled(i))).count();
        let Some(s) = &self.top.standing else {
            return loose >= FEWEST;
        };
        let struck = || s.claims.iter().filter(|&&c| c == 0).count();
        loose * LOOSE > s.items.len()
            || self.top.since >= SETTLED && (loose > 0 || 2 * struck() > s.items.len())
    }

    fn begin(&mut self) {
        let n = self.last_placed.len();
        let mut index = ByKey::with_capacity_and_hasher(n, Default::default());
        let (mut items, mut boxes) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for (i, bounds) in self.bounds(|i| self.settled(i)) {
            if let Entry::Vacant(new) = index.entry(self.top.keys[i]) {
                new.insert(items.len() as u32);
                items.push(self.last_placed[i]);
                boxes.push(bounds);
            }
        }
        if items.is_empty() {
            self.top.standing = None;
            return;
        }
        let build = Build::new(&boxes, LEAF_INSTANCES, DEPTH);
        let levels = items.len().ilog2() as usize + 1;
        self.top.making = Some(Making {
            share: (items.len() * levels).div_ceil(SPREAD as usize - 1),
            frames: SPREAD,
            items,
            index,
            boxes,
            build,
        });
    }

    /// Builds a frame's share of the next standing tree, or all that is left
    /// (`now`); whether it took the place of the one before.
    fn make(&mut self, now: bool) -> bool {
        let Some(m) = &mut self.top.making else {
            return false;
        };
        m.frames -= 1;
        let mut gone_over = 0;
        while let Some(part) = m.build.left.last() {
            if !now && m.frames > 0 && gone_over >= m.share {
                return false;
            }
            gone_over += part.end - part.start;
            m.build.step(&m.boxes);
        }
        let Making {
            items,
            mut index,
            build,
            ..
        } = self.top.making.take().expect("made above");
        self.words.truncate(self.room.end);
        if let Some(old) = self.top.standing.take() {
            self.room.give_back(old.slot);
        }
        let mut bvh = build.bvh;
        let order = std::mem::take(&mut bvh.order);
        let items: Vec<Placed> = order.iter().map(|&i| items[i as usize]).collect();
        let mut leaf = vec![0; order.len()];
        for (k, &i) in order.iter().enumerate() {
            leaf[i as usize] = k as u32;
        }
        index.values_mut().for_each(|i| *i = leaf[*i as usize]);
        let slot = self.room.take(Standing::words(&bvh, items.len()));
        let mut standing = Standing {
            slot,
            index,
            claims: vec![0; items.len()],
            written: Vec::new(),
            bvh,
            items,
        };
        self.pack_standing(&mut standing);
        (self.dirty_ranges).push(slot.offset..slot.offset + slot.len);
        self.top.standing = Some(standing);
        self.top.since = 0;
        true
    }

    /// Packs it into its slot, every item struck out.
    fn pack_standing(&mut self, s: &mut Standing) {
        let mut packed = Vec::with_capacity(s.slot.len);
        pack_nodes(
            &s.bvh,
            s.slot.offset,
            s.records(),
            INSTANCE_STRIDE,
            &mut packed,
        );
        for _ in &s.items {
            packed.extend(STRUCK);
        }
        let span = s.slot.offset..s.slot.offset + s.slot.len;
        if self.words.len() < span.end {
            self.words.resize(span.end, [0.0; 4]);
        }
        self.words[span].copy_from_slice(&packed);
        s.written = vec![None; s.items.len()];
    }

    /// Gives it a slot after the bottom levels, laid out again.
    pub(super) fn compact_standing(&mut self) {
        if let Some(mut s) = self.top.standing.take() {
            s.slot = self.room.take(s.slot.len);
            self.pack_standing(&mut s);
            self.top.standing = Some(s);
        }
    }

    /// Finds the placed among the standing tree's items, and writes the
    /// records of those that came, went or found other colours.
    fn claim(&mut self) {
        self.top.at.clear();
        self.top.at.resize(self.last_placed.len(), 0);
        let Some(mut s) = self.top.standing.take() else {
            return;
        };
        s.claims.fill(0);
        let mut found = vec![None; s.items.len()];
        let mut last = None;
        for (i, key) in self.top.keys.iter().enumerate() {
            if let Some(&at) = s.index.get(key) {
                self.top.at[i] = at + 1;
                s.claims[at as usize] += 1;
                // Copies of one thing stand together.
                let source = self.last_placed[i].source;
                let level = match last {
                    Some((was, level)) if was == source => level,
                    _ => self.level_at(source),
                };
                last = Some((source, level));
                found[at as usize] = Some((level, self.colors.get(i).copied().unwrap_or(0)));
            }
        }
        for (k, &found) in found.iter().enumerate() {
            self.write_record(&mut s, k, found);
        }
        self.top.standing = Some(s);
    }

    /// Writes item `k`'s record where it is not as it was written: with where
    /// its level is and its colours, or struck out.
    fn write_record(&mut self, s: &mut Standing, k: usize, found: Option<([u32; 2], u32)>) {
        let state = found.map(|f| f.1);
        if s.written[k] == state {
            return;
        }
        s.written[k] = state;
        let record = found.map_or(STRUCK, |(level, colors)| {
            self.record(&s.items[k], level, colors)
        });
        let at = s.records() + INSTANCE_STRIDE * k;
        self.words[at..at + INSTANCE_STRIDE].copy_from_slice(&record);
        self.dirty_ranges.push(at..at + INSTANCE_STRIDE);
    }

    /// Packs the tree of what the standing one does not hold after the last
    /// slot, under a root that joins the two.
    fn pack_loose(&mut self) {
        self.static_len = self.room.end;
        self.words.resize(self.static_len, [0.0; 4]);
        let mut boxes = Vec::new();
        let mut keep = Vec::new();
        for (i, bounds) in self.bounds(|i| self.top.at[i] == 0) {
            boxes.push(bounds);
            keep.push(i);
        }
        let held = self.top.at.iter().filter(|&&at| at > 0).count();
        self.instances = held + keep.len();
        self.tlas_dirty = true;
        let standing = self.top.standing.as_ref().map(|s| s.slot.offset);
        self.root = self.static_len;
        if keep.is_empty() {
            match standing {
                Some(root) => self.root = root,
                // An empty node, which no ray is traced to.
                None => (self.words).resize(self.static_len + 2, [0.0; 4]),
            }
            self.list_glows(&[]);
            return;
        }
        // A tree is a permutation of slots, not identities. Even when two
        // objects trade slots, refitting every leaf and then every parent
        // encloses exactly this frame's geometry. Repartition when motion
        // raises the surface-area cost by a fifth over the original build.
        let tree = &mut self.top.loose;
        if tree.order.len() == boxes.len() {
            refit(&mut tree.nodes, |bounds, range| {
                for &item in &tree.order[range] {
                    bounds.union(&boxes[item as usize]);
                }
            });
        }
        let cost = |tree: &Bvh| -> f32 {
            tree.nodes
                .iter()
                .map(|n| n.bounds.area() * n.count.max(1) as f32)
                .sum()
        };
        if tree.order.len() != boxes.len() || cost(tree) > 1.2 * self.top.built_cost {
            *tree = build(&boxes, LEAF_INSTANCES, DEPTH);
            self.top.built_cost = cost(tree);
        }
        let tree = &self.top.loose;
        // Its root beside the standing one's, their parent before them.
        let at = self.root + if standing.is_some() { 4 } else { 0 };
        self.words.resize(at, [0.0; 4]);
        if let Some(other) = standing {
            let mut bounds = tree.nodes[0].bounds;
            for corner in [self.words[other], self.words[other + 1]] {
                bounds.grow(Vec4::from(corner).truncate());
            }
            let link = f32::from_bits(self.root as u32 + 2);
            self.words[self.root] = bounds.min.extend(link).to_array();
            self.words[self.root + 1] = bounds.max.extend(f32::from_bits(0)).to_array();
            self.words.copy_within(other..other + 2, self.root + 2);
        }
        let records = at + 2 * tree.nodes.len();
        pack_nodes(tree, at, records, INSTANCE_STRIDE, &mut self.words);
        let mut loose = Vec::with_capacity(keep.len());
        for &k in &tree.order {
            let i = keep[k as usize];
            loose.push((i, self.words.len()));
            let colors = self.colors.get(i).copied().unwrap_or(0);
            let p = &self.last_placed[i];
            let record = self.record(p, self.level_at(p.source), colors);
            self.words.extend(record);
        }
        self.list_glows(&loose);
    }

    /// Sorts the spans written and joins those that touch or nearly do.
    fn join_dirty(&mut self) {
        let end = self.static_len;
        self.dirty_ranges.retain_mut(|r| {
            r.end = r.end.min(end);
            r.start < r.end
        });
        self.dirty_ranges.sort_by_key(|r| r.start);
        self.dirty_ranges.dedup_by(|next, kept| {
            let joins = next.start <= kept.end + 8 * INSTANCE_STRIDE;
            if joins {
                kept.end = kept.end.max(next.end);
            }
            joins
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-triangle mesh a metre across, facing up.
    fn sheet(_: Source) -> Arc<Level> {
        let up = [Vec3::ZERO, Vec3::Z, Vec3::X].map(|p| corner(p - 0.25, Vec3::ONE));
        Arc::new(Level::new(vec![up]))
    }

    fn at(x: f32, z: f32) -> Placed {
        Placed {
            source: Source::Mesh(0, 0, 0),
            transform: Mat4::from_translation(Vec3::new(x, 0.0, z)),
            albedo: Vec3::ONE,
            map: None,
            foliage: 0.0,
            coverage: None,
            emissive: Vec3::ZERO,
            two_sided: false,
        }
    }

    /// Every instance a ray straight down could meet, by walking the words
    /// from the root as gi_trace.wgsl does: where each stands.
    fn traced(words: &[[f32; 4]], root: usize) -> Vec<[i32; 2]> {
        let mut out = Vec::new();
        let mut left = vec![(root, 0)];
        while let Some((node, depth)) = left.pop() {
            assert!(depth <= TLAS_MAX_DEPTH);
            let (link, count) = (words[node][3].to_bits(), words[node + 1][3].to_bits());
            if count == 0 {
                left.extend([link, link + 2].map(|n| (n as usize, depth + 1)));
                continue;
            }
            for i in 0..count {
                let rec = (link + INSTANCE_STRIDE as u32 * i) as usize;
                let [x, y, z] = [0, 1, 2].map(|k| -words[rec + k][3]);
                if y.abs() < 1e8 {
                    // Inside the box that led to it.
                    assert!(words[node][0] <= x && x <= words[node + 1][0]);
                    assert!(words[node][2] <= z && z <= words[node + 1][2]);
                    out.push([x, z].map(|v| v.round() as i32));
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// The buffer as the GPU holds it, given only what each frame says it
    /// wrote.
    #[derive(Default)]
    struct Gpu(Vec<[f32; 4]>);

    impl Gpu {
        fn check(&mut self, scene: &mut GiScene, placed: &[Placed]) {
            let words = &scene.words;
            if self.0.len() < words.len() || scene.static_dirty {
                self.0 = words.clone();
            }
            let tail = scene.tlas_dirty.then_some(scene.static_len..words.len());
            for span in scene.dirty_ranges.drain(..).chain(tail) {
                self.0[span.clone()].copy_from_slice(&words[span]);
            }
            (scene.static_dirty, scene.tlas_dirty) = (false, false);
            let mut want: Vec<[i32; 2]> = (placed.iter())
                .map(|p| [p.transform.w_axis.x, p.transform.w_axis.z].map(|v| v.round() as i32))
                .collect();
            want.sort_unstable();
            assert_eq!(traced(&self.0, scene.root), want);
        }
    }

    #[test]
    fn small_motion_reaches_rays_and_accumulated_travel_wakes_probes() {
        let mut scene = GiScene::default();
        scene.update(&[at(0.0, 0.0)], sheet);
        for (x, wake) in [
            (0.006, false),
            (-0.006, false),
            (0.006, false),
            (0.012, true),
        ] {
            let p = at(x, 0.0);
            assert_eq!(scene.follow(&[p], 0.01), Some(wake));
            let rec = scene.words[scene.root][3].to_bits() as usize;
            assert_eq!(-scene.words[rec][3], x);
        }
        scene.anchor();
        let mut p = at(0.012, 0.0);
        p.transform *= Mat4::from_rotation_y(0.001);
        assert_eq!(scene.follow(&[p], 0.01), Some(false));
        p.transform *= Mat4::from_rotation_y(0.1);
        assert_eq!(scene.follow(&[p], 0.01), Some(true));
        p.emissive = Vec3::ONE;
        assert_eq!(scene.follow(&[p], 0.01), None);
    }

    #[test]
    fn every_frame_traces_what_is_placed_while_the_standing_tree_is_kept_and_made_again() {
        let mut scene = GiScene::default();
        let mut gpu = Gpu::default();
        let ground = |from: i32| -> Vec<Placed> {
            (0..400)
                .map(|i| at((from + i / 20) as f32 * 3.0, (i % 20) as f32 * 3.0))
                .collect()
        };
        let truck = |frame: usize| at(-500.0 - frame as f32, 7.0);
        let crate_at = |frame: usize| at(-20.0, if frame < 100 { 9.0 } else { 90.0 });
        let mut standing = ground(0);
        let mut slots = FxHashSet::default();
        let mut kept = 0;
        for frame in 0..400 {
            // Several moving leaves, in a different order than their slots.
            let objects = [
                truck(frame),
                crate_at(frame),
                truck(frame + 9),
                truck(frame + 3),
            ];
            // The camera takes others among those traced, a row at a time.
            let row = frame / 40;
            let changed = frame % 40 == 0;
            if changed {
                standing = ground(row as i32);
            }
            let placed = [&objects[..], &standing[..]].concat();
            if changed || scene.follow(&objects, 0.01).is_none() {
                scene.standing = standing.len();
                scene.update(&placed, sheet);
            }
            // The few that move are all that is written most frames.
            let written: usize = scene.dirty_ranges.iter().map(Range::len).sum();
            kept += usize::from(written == 0);
            slots.insert(scene.top.standing.as_ref().map(|s| s.items.len()));
            gpu.check(&mut scene, &placed);
        }
        assert!(kept > 300, "{kept}");
        // The crate stood long enough to join, twice, and left in between.
        assert!(slots.contains(&Some(401)) && slots.contains(&Some(400)));
    }

    #[test]
    fn a_buffer_with_no_room_for_what_was_struck_out_is_laid_out_again() {
        let mut scene = GiScene::default();
        let mut gpu = Gpu::default();
        for frame in 0..30 {
            let mut placed: Vec<Placed> = (0..200)
                .map(|i| at((i + 100 * frame) as f32 * 2.0, 0.0))
                .collect();
            let limit = sheet(placed[0].source).words() + TOP_STRIDE * placed.len();
            scene.standing = placed.len();
            assert!(!scene.fit(&mut placed, limit, Vec3::ZERO, &|s| move || sheet(s)));
            scene.update(&placed, sheet);
            assert!(scene.words.len() <= limit);
            gpu.check(&mut scene, &placed);
        }
    }
}
