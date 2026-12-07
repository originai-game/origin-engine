//! Paint order is separate from parent-first geometry. An explicit z
//! establishes an atomic context, including z-0; auto descendants belong
//! to their nearest context. Each context paints its own box first, then
//! negative, auto/zero and positive members in stable document order.
//! Filters, transforms, masks, non-normal blend modes, `position: fixed`,
//! and `<Scroll>` containers establish stacking contexts as well, so filter
//! subtrees stay contiguous and scrollbar `z-10` tracks never leak outside
//! their scroller.

use super::{El, NONE, PaintGroup, PaintQuad};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Stacking {
    pub order: Vec<u32>,
    // (owning context, mount layer rank, z_index, document position, element).
    members: Vec<(u32, i32, i32, usize, u32)>,
    context: Vec<u32>,
    walk: Vec<u32>,
    ranges: Vec<Range<usize>>,
    over_ranges: Vec<Range<usize>>,
    pending_over: Vec<u32>,
    scratch: Vec<PaintQuad>,
    // Each quad's place after the reorder, for the groups.
    moved: Vec<u32>,
    changed: bool,
}

impl Stacking {
    pub fn begin(&mut self, els: &[El], structural: &[u32], motion: &crate::motion::Motion) {
        self.order.clear();
        let has_layers = structural.iter().any(|&e| effective_layer(els, e) > 0);
        if !has_layers
            && !structural
                .iter()
                .any(|&e| els[e as usize].record.z_index.is_some())
        {
            self.order.extend_from_slice(structural);
            self.changed = false;
            return;
        }
        self.context.clear();
        self.context.resize(els.len(), NONE);
        self.members.clear();
        for (position, &e) in structural.iter().enumerate() {
            let el = &els[e as usize];
            let owner = if el.arena_parent == NONE {
                NONE
            } else {
                self.context[el.arena_parent as usize]
            };
            let layer_rank = if el.arena_parent == NONE {
                i32::from(effective_layer(els, e))
            } else {
                0
            };
            let z_level = el.record.z_index.unwrap_or(0);
            self.members.push((owner, layer_rank, z_level, position, e));
            let animated = motion.skin(el.node, &el.record.skin);
            let creates_context = (has_layers && el.arena_parent == NONE)
                || el.record.z_index.is_some()
                || el.record.fixed
                || el.scroller
                || is_scroll_overflow(el)
                || creates_visual_context(el)
                || animated.opacity < 1.0
                || animated.blend != 0
                || animated.backdrop_blur > 0.0
                || !animated.transform.is_identity();
            self.context[e as usize] = if creates_context { e } else { owner };
        }
        // The document position breaks ties, so the nonallocating sort
        // is stable in the only sense the painter needs.
        self.members.sort_unstable();
        self.walk.clear();
        self.push_context(NONE);
        while let Some(e) = self.walk.pop() {
            self.order.push(e);
            self.push_context(e);
        }
        self.changed = self.order != structural;
        if self.changed {
            self.ranges.clear();
            self.ranges.resize(els.len(), 0..0);
            self.over_ranges.clear();
            self.over_ranges.resize(els.len(), 0..0);
        }
    }

    fn push_context(&mut self, owner: u32) {
        let start = self.members.partition_point(|m| m.0 < owner);
        let end = self.members.partition_point(|m| m.0 <= owner);
        self.walk
            .extend(self.members[start..end].iter().rev().map(|m| m.4));
    }

    /// Whether the paint order moves quads ([`Self::reorder`] runs).
    pub fn reorders(&self) -> bool {
        self.changed
    }

    pub fn painted(&mut self, e: usize, range: Range<usize>) {
        if self.changed {
            self.ranges[e] = range;
        }
    }

    pub fn painted_over(&mut self, e: usize, range: Range<usize>) {
        if self.changed {
            self.over_ranges[e] = range;
        }
    }

    /// Puts the quads in paint order, and each group's quads where they
    /// moved (a group's subtree is a context, so they stay one run).
    /// Post-children `Over` frame quads are flushed in LIFO ancestor order
    /// as soon as traversal leaves an ancestor's subtree.
    pub fn reorder(&mut self, els: &[El], quads: &mut Vec<PaintQuad>, groups: &mut [PaintGroup]) {
        if !self.changed {
            return;
        }
        self.scratch.clear();
        self.moved.clear();
        self.moved.resize(quads.len(), u32::MAX);
        self.pending_over.clear();
        for &e in &self.order {
            while self.pending_over.last().is_some_and(|&anc| {
                !super::paint::descends(els, e, anc)
                    || super::paint::escapes_over_frame(els, e, anc)
            }) {
                let anc = self.pending_over.pop().expect("pending_over");
                let range = self.over_ranges[anc as usize].clone();
                for (k, old) in range.clone().enumerate() {
                    self.moved[old] = (self.scratch.len() + k) as u32;
                }
                self.scratch.extend_from_slice(&quads[range]);
            }
            let range = self.ranges[e as usize].clone();
            for (k, old) in range.clone().enumerate() {
                self.moved[old] = (self.scratch.len() + k) as u32;
            }
            self.scratch.extend_from_slice(&quads[range]);
            if !self.over_ranges[e as usize].is_empty() {
                self.pending_over.push(e);
            }
        }
        while let Some(anc) = self.pending_over.pop() {
            let range = self.over_ranges[anc as usize].clone();
            for (k, old) in range.clone().enumerate() {
                self.moved[old] = (self.scratch.len() + k) as u32;
            }
            self.scratch.extend_from_slice(&quads[range]);
        }
        std::mem::swap(quads, &mut self.scratch);
        for g in groups {
            let at = self.moved[g.quad as usize];
            let len = g.end - g.quad;
            debug_assert!(
                self.moved[g.quad as usize..g.end as usize]
                    .iter()
                    .all(|&k| (at..at + len).contains(&k)),
                "a group's quads stay one run"
            );
            g.end = at + len;
            g.quad = at;
        }
    }
}

/// Effective mount layer rank for a viewport root or `position: fixed` node:
/// fixed nodes inherit their enclosing Portal/mount's layer if they don't
/// specify one of their own.
fn effective_layer(els: &[El], mut e: u32) -> u8 {
    let own = els[e as usize].layer;
    if own > 0 {
        return own;
    }
    if els[e as usize].arena_parent != NONE {
        return 0;
    }
    let mut p = els[e as usize].parent;
    while p != NONE {
        let pe = &els[p as usize];
        if pe.layer > 0 {
            return pe.layer;
        }
        e = p;
        p = pe.parent;
    }
    els[e as usize].layer
}

fn is_scroll_overflow(el: &El) -> bool {
    let o = taffy::CoreStyle::overflow(&el.record.layout);
    o.x == taffy::Overflow::Scroll || o.y == taffy::Overflow::Scroll
}

/// Whether `el` has visual properties (filters, opacity, backdrop, mask,
/// mix-blend, transform, material) that establish a CSS stacking context.
fn creates_visual_context(el: &El) -> bool {
    let r = &el.record;
    r.effect_count > 0
        || r.skin.opacity < 1.0
        || r.skin.backdrop_blur > 0.0
        || r.backdrop_filter.is_some()
        || r.filter.is_some()
        || r.mask.is_some()
        || r.skin.blend != 0
        || !r.skin.transform.is_identity()
        || el.material.is_some()
        || r.material.is_some()
}
