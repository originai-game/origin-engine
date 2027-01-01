//! Scroll containers (`Scroll`), wheel scrolling, scroll clamping, sticky
//! positioning, descendant overflow extents, RTL/negative scroll offsets, and
//! focus scroll-into-view.

use super::*;

/// How many frames after its `data-overflow-*` went off a scroller's axis
/// coming back on counts as its gutter flipping its own overflow.
const OVERFLOW_FLIP_PAINTS: u64 = 4;

impl Tree {
    /// Sticky offsets do not change layout or scroll extents. The parent
    /// limits travel, even inside nested non-scrolling containers.
    pub(in crate::tree) fn sticky_at(&self, e: u32, at: [f32; 2], size: [f32; 2]) -> [f32; 2] {
        let el = &self.els[e as usize];
        if !el.record.sticky || el.arena_parent == NONE {
            return at;
        }
        let parent = el.arena_parent;
        let mut scroll = parent;
        while scroll != NONE && !self.scroller(scroll) {
            scroll = self.els[scroll as usize].arena_parent;
        }
        if scroll == NONE {
            return at;
        }
        let sb = self.arena.box_of(self.els[scroll as usize].node);
        let pb = self.arena.box_of(self.els[parent as usize].node);
        let (sx, sy, ..) = self.abs[scroll as usize];
        let (px, py, ..) = self.abs[parent as usize];
        let scroll_off = self.scroll_of(scroll);
        let (min_off, max_off) = if parent == scroll {
            self.scroll_bounds(scroll)
        } else {
            ([0.0; 2], [0.0; 2])
        };
        let inset = taffy::Style::from(&el.record.layout).inset;
        let starts = [inset.left, inset.top];
        let ends = [inset.right, inset.bottom];
        let mut out = at;
        for k in 0..2 {
            let span = [sb.w, sb.h][k];
            let view = [sx, sy][k];
            // When `parent == scroll`, `self.abs[parent]` has NOT subtracted
            // the scroller's own offset; shift the parent's content bounds by
            // `-scroll_off[k]` so direct children stick and unstick cleanly.
            let delta = if parent == scroll { scroll_off[k] } else { 0.0 };
            let from = [px, py][k] + pb.inset[k] + min_off[k] - delta;
            let to = [px + pb.w, py + pb.h][k] - pb.inset[k + 2] + max_off[k] - delta;
            if let Some(end) = ends[k].resolve_to_option(span, rune_taffy::calc::resolve) {
                out[k] = out[k]
                    .min(view + span - sb.inset[k + 2] - end - size[k])
                    .max(from);
            }
            if let Some(start) = starts[k].resolve_to_option(span, rune_taffy::calc::resolve) {
                out[k] = out[k]
                    .max(view + sb.inset[k] + start)
                    .min((to - size[k]).max(from));
            }
        }
        out
    }

    /// Scrollable offset range `(min_offset, max_offset)` for scroller `e`
    /// along X and Y, including overflowing descendants and negative/RTL
    /// overflow past the start edge (`min_offset <= [0, 0] <= max_offset`).
    pub(in crate::tree) fn scroll_bounds(&self, e: u32) -> ([f32; 2], [f32; 2]) {
        // Bounds move only when layout or a batch does: a wheel event or a
        // fling frame reads them several times between the two.
        if self.arena.is_dirty() {
            return self.find_scroll_bounds(e);
        }
        let rev = self.arena.rev();
        if let Some(&(at, min_off, max_off)) = self.scroll_bounds_memo.borrow().get(&e)
            && at == rev
        {
            return (min_off, max_off);
        }
        let (min_off, max_off) = self.find_scroll_bounds(e);
        self.scroll_bounds_memo
            .borrow_mut()
            .insert(e, (rev, min_off, max_off));
        (min_off, max_off)
    }

    fn find_scroll_bounds(&self, e: u32) -> ([f32; 2], [f32; 2]) {
        let node = self.els[e as usize].node;
        let b = self.arena.box_of(node);
        if self.input.per(e).is_some_and(|p| p.input && p.multiline) {
            let height = self.els[e as usize]
                .leaf
                .and_then(|l| self.texts.leaf(l))
                .map_or(0.0, |l| l.height());
            return (
                [0.0, 0.0],
                [
                    0.0,
                    (height - (b.h - b.inset[1] - b.inset[3]).max(0.0)).max(0.0),
                ],
            );
        }
        let inner_w = (b.w - b.inset[0] - b.inset[2]).max(0.0);
        let mut min_x = b.inset[0];
        let mut min_y = b.inset[1];
        let mut max_x = b.w - b.inset[2];
        let mut max_y = b.h - b.inset[3];

        // Walk direct children and unclipped descendants so overflow inside
        // intermediate wrappers (such as `<Scroll>`'s `@Layout.document`) is
        // accurately accounted for on both axes and in RTL.
        let mut stack: Vec<(Id, f32, f32, bool, bool, bool)> = Vec::new();
        for &c in self.arena.children(node) {
            if self.pinned_node(c) || !self.arena.shown(c) {
                continue;
            }
            stack.push((c, 0.0, 0.0, true, true, true));
        }
        while let Some((n, ox, oy, direct, track_x, track_y)) = stack.pop() {
            if !self.arena.shown(n) {
                continue;
            }
            let el_idx = self.el_of.get(n as usize).copied().unwrap_or(NONE);
            if el_idx != NONE {
                let el = &self.els[el_idx as usize];
                if el.dead || el.hidden > 0 || el.record.hidden || el.anchored().is_some() {
                    continue;
                }
            }
            let k = self.arena.box_of(n);
            let cx = ox + k.x;
            let cy = oy + k.y;
            let m = if direct {
                self.arena.margin_of(n, inner_w)
            } else {
                [0.0; 4]
            };
            if track_x {
                min_x = min_x.min(cx - m[0]);
                max_x = max_x.max(cx + k.w + m[2]);
            }
            if track_y {
                min_y = min_y.min(cy - m[1]);
                max_y = max_y.max(cy + k.h + m[3]);
            }
            // Stop descending along an axis once an intermediate node clips or scrolls it.
            let (child_x, child_y) = if el_idx != NONE {
                let el = &self.els[el_idx as usize];
                let o = taffy::CoreStyle::overflow(&el.record.layout);
                let sub_scroller = self.scroll_axes(el_idx) != [false; 2];
                (
                    track_x && !sub_scroller && o.x == taffy::Overflow::Visible,
                    track_y && !sub_scroller && o.y == taffy::Overflow::Visible,
                )
            } else {
                (track_x, track_y)
            };
            if child_x || child_y {
                for &gc in self.arena.children(n) {
                    if self.pinned_node(gc) || !self.arena.shown(gc) {
                        continue;
                    }
                    stack.push((gc, cx, cy, false, child_x, child_y));
                }
            }
        }
        let [x, y] = self.scroll_axes(e);
        let min_off = [
            if x {
                (min_x - b.inset[0]).min(0.0)
            } else {
                0.0
            },
            if y {
                (min_y - b.inset[1]).min(0.0)
            } else {
                0.0
            },
        ];
        let max_off = [
            if x {
                (max_x + b.inset[2] - b.w).max(0.0)
            } else {
                0.0
            },
            if y {
                (max_y + b.inset[3] - b.h).max(0.0)
            } else {
                0.0
            },
        ];
        (min_off, max_off)
    }

    /// Total scrollable travel along each axis (`max_offset - min_offset`).
    pub(in crate::tree) fn extent(&self, e: u32) -> [f32; 2] {
        let (min_off, max_off) = self.scroll_bounds(e);
        [
            (max_off[0] - min_off[0]).max(0.0),
            (max_off[1] - min_off[1]).max(0.0),
        ]
    }

    /// The axes op element `e` scrolls (x, y): both for a `Scroll`, else
    /// those its `overflow` is `auto` or `scroll` along, as in CSS.
    pub(in crate::tree) fn scroll_axes(&self, e: u32) -> [bool; 2] {
        let Some(p) = self.input.per(e) else {
            return [false; 2];
        };
        if self.els[e as usize].dead {
            return [false; 2];
        }
        if p.scroller {
            return [true; 2];
        }
        if p.spills != [false; 2] {
            return p.spills;
        }
        if p.input && p.multiline {
            return [false, true];
        }
        let o = taffy::CoreStyle::overflow(&self.els[e as usize].record.layout);
        [o.x, o.y].map(|o| o == taffy::Overflow::Scroll)
    }

    pub(super) fn scroller(&self, e: u32) -> bool {
        self.scroll_axes(e) != [false; 2]
    }

    /// How far op element `e`'s children are moved: its scroll.
    pub(in crate::tree) fn scroll_of(&self, e: u32) -> [f32; 2] {
        match e {
            NONE => [0.0; 2],
            e => self.input.per(e).map_or([0.0; 2], |p| {
                if p.input && p.multiline {
                    [0.0, p.scroll_y]
                } else {
                    p.scroll
                }
            }),
        }
    }

    /// Whether arena node `n` is a `pinned` element's.
    fn pinned_node(&self, n: Id) -> bool {
        self.input.pinned.contains(&n)
    }

    /// How far op element `e` is moved by the scroller it is in: its
    /// parent's scroll, none when it is `pinned`.
    pub(in crate::tree) fn moved_by(&self, e: u32) -> [f32; 2] {
        if self.input.per(e).is_some_and(|p| p.pinned) {
            return [0.0; 2];
        }
        self.scroll_of(self.els[e as usize].arena_parent)
    }

    /// Op element `e`'s scroll offset along `horizontal` (else down).
    pub(in crate::tree) fn scroll_at(&self, e: u32, horizontal: bool) -> f32 {
        self.scroll_of(e)[usize::from(!horizontal)]
    }

    /// Sets scroller `e`'s offset along an axis, within its `[min, max]`
    /// bounds (supporting negative RTL offsets); whether it moved.
    pub(in crate::tree) fn scroll_to(&mut self, e: u32, horizontal: bool, to: f32) -> bool {
        let k = usize::from(!horizontal);
        let (min_off, max_off) = self.scroll_bounds(e);
        self.scroll_to_clamped(e, horizontal, to, min_off[k], max_off[k])
    }

    fn scroll_to_clamped(&mut self, e: u32, horizontal: bool, to: f32, lo: f32, hi: f32) -> bool {
        let k = usize::from(!horizontal);
        let to = to.clamp(lo, hi);
        let p = &mut self.input.per[e as usize];
        if p.input && p.multiline {
            if k == 0 || p.scroll_y == to {
                return false;
            }
            p.scroll_y = to;
            p.scroll_caret = Some((p.caret, p.anchor, p.caret_at));
            self.paint = true;
            return true;
        }
        if p.scroll[k] == to {
            return false;
        }
        p.scroll[k] = to;
        self.paint = true;
        if !self.input.scrolled.contains(&e) {
            self.input.scrolled.push(e);
        }
        true
    }

    /// After a layout: apply any pending programmatic scroll requests, keep
    /// each scroller's offset within its bounds, and update `data-overflow-x`
    /// / `data-overflow-y` so scrollbars reserve gutter space only while that
    /// axis actually overflows.
    pub(in crate::tree) fn clamp_scrolls(&mut self) {
        self.order();
        for e in 0..self.input.per.len() as u32 {
            if self.scroller(e) {
                let (min_off, max_off) = self.scroll_bounds(e);
                let pending = std::mem::take(&mut self.els[e as usize].pending_scroll);
                let [cur_x, cur_y] = self.scroll_of(e);
                let target_x = pending[0].unwrap_or(cur_x);
                let target_y = pending[1].unwrap_or(cur_y);
                self.scroll_to_clamped(e, true, target_x, min_off[0], max_off[0]);
                self.scroll_to_clamped(e, false, target_y, min_off[1], max_off[1]);
                let b = self.arena.box_of(self.els[e as usize].node);
                let size = [b.w, b.h];
                for (k, name) in [(0, "overflow-x"), (1, "overflow-y")] {
                    let over = (max_off[k] - min_off[k]) > 0.5;
                    let was = self.els[e as usize]
                        .attrs
                        .binary_search_by(|a| (**a).cmp(name))
                        .is_ok();
                    let paints = self.paints;
                    let p = &mut self.input.per[e as usize];
                    if p.overflow_held[k].is_some_and(|s| s != size) {
                        p.overflow_held[k] = None;
                    }
                    if was && !over && p.overflow_held[k].is_none() {
                        p.overflow_off[k] = Some((size, paints));
                    }
                    // Off and back on within a few frames at the same box:
                    // the gutter flips its own overflow.
                    if !was
                        && over
                        && p.overflow_off[k]
                            .is_some_and(|(s, at)| s == size && paints <= at + OVERFLOW_FLIP_PAINTS)
                    {
                        p.overflow_held[k] = Some(size);
                    }
                    let on = over || p.overflow_held[k].is_some();
                    self.mark(e, name, on);
                }
            }
        }
        self.note_resized();
    }

    /// A wheel by (dx, dy) at (x, y). The nearest op element under it
    /// that listens hears it, with the deltas in `x` and `y`, and takes it
    /// unless a scroller is nearer (NSH's `wheel_listener`); else the
    /// innermost scroller along the wheel's axis that can move scrolls
    /// (NSH's `scroll_target`), and notches that keep coming stay on it
    /// (NSH's `latch_holds`).
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) {
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.order();
        self.chain_at(x, y);
        let chain = std::mem::take(&mut self.input.chain);
        let heard = nsh::wheel_listener(
            chain.iter().copied(),
            |&e| self.els[e as usize].listens & OpEvent::Wheel.bit() != 0,
            |&e| self.scroller(e),
        );
        if let Some((l, _)) = heard {
            self.fire(l, OpEvent::Wheel, dx, dy);
        }
        let taken = heard.is_some_and(|(_, takes)| takes);
        let horizontal = dx.abs() > dy.abs();
        let scroll_axis = |t: &Tree, e: u32| -> Option<bool> {
            if !t.scroller(e) {
                return None;
            }
            let [w, h] = t.extent(e);
            if horizontal && w > 0.0 {
                Some(true)
            } else if !horizontal && h > 0.0 {
                Some(false)
            } else if w > 0.0 {
                Some(true)
            } else {
                Some(false)
            }
        };
        let delta = |axis_h: bool| if axis_h && dx != 0.0 { dx } else { dy };
        let now = self.time * 1000.0;
        let latched = self
            .input
            .latch
            .filter(|&(e, h, last)| self.scroller(e) && nsh::latch_holds(h, last, horizontal, now));
        let target = match latched {
            Some((e, ..)) => Some(e),
            None if taken => None,
            None => nsh::scroll_target(
                chain
                    .iter()
                    .copied()
                    .filter(|&e| self.scroller(e))
                    .collect(),
                nsh_input::Points(dx),
                nsh_input::Points(dy),
                |&e| scroll_axis(self, e),
                |&e| {
                    let h = scroll_axis(self, e) == Some(true);
                    let k = usize::from(!h);
                    let (min_off, max_off) = self.scroll_bounds(e);
                    let at = self.scroll_at(e, h);
                    let d = delta(h);
                    (d > 0.0 && at < max_off[k]) || (d < 0.0 && at > min_off[k])
                },
            ),
        };
        self.input.chain = chain;
        if let Some(e) = target {
            let before = self.scroll_of(e);
            if self.extent(e).iter().all(|&n| n > 0.0) {
                self.scroll_to(e, true, self.scroll_at(e, true) + dx);
                self.scroll_to(e, false, self.scroll_at(e, false) + dy);
            } else {
                let h = scroll_axis(self, e) == Some(true);
                self.scroll_to(e, h, self.scroll_at(e, h) + delta(h));
            }
            let after = self.scroll_of(e);
            let moved = (after[0] - before[0]).abs() + (after[1] - before[1]).abs();
            if moved > 0.0 {
                self.input.scroll_detent += moved;
                if self.input.scroll_detent >= 72.0 {
                    self.input.scroll_detent = (self.input.scroll_detent - 72.0).min(71.0);
                    self.sound_with(e, "tick", None);
                }
            }
            self.input.fling = None;
            self.input.latch = Some((e, horizontal, now));
        }
    }

    /// Scrolls the nearest scroller around the focused element, or else the
    /// largest visible scroller in the top modal / tree (used by gamepad
    /// right-stick scrolling when no virtual cursor is active).
    pub fn scroll_focused_or_top(&mut self, dx: f32, dy: f32) -> bool {
        if dx == 0.0 && dy == 0.0 {
            return false;
        }
        self.order();
        let can_scroll = |t: &Tree, e: u32| -> bool {
            if !t.scroller(e) {
                return false;
            }
            let [w, h] = t.extent(e);
            (dx != 0.0 && w > 0.5) || (dy != 0.0 && h > 0.5)
        };
        let mut target = NONE;
        let mut cur = self.input.focus;
        while cur != NONE {
            if can_scroll(self, cur) {
                target = cur;
                break;
            }
            cur = self.els[cur as usize].parent;
        }
        if target == NONE {
            let modal = self.input.modals.last().map(|m| m.0);
            let mut best_area = -1.0f32;
            for &e in &self.order {
                if !can_scroll(self, e) {
                    continue;
                }
                let el = &self.els[e as usize];
                if el.dead
                    || !self.abs.get(e as usize).is_some_and(|a| a.2)
                    || self.shown.get(e as usize).is_some_and(|s| s.out)
                    || !self.reachable(e)
                {
                    continue;
                }
                if let Some(m) = modal
                    && !self.within(e, m)
                {
                    continue;
                }
                let b = self.arena.box_of(el.node);
                let area = b.w * b.h;
                if area > best_area {
                    best_area = area;
                    target = e;
                }
            }
        }
        if target == NONE {
            return false;
        }
        let before = self.scroll_of(target);
        if dx != 0.0 {
            let cur_x = self.scroll_at(target, true);
            self.scroll_to(target, true, cur_x + dx);
        }
        if dy != 0.0 {
            let cur_y = self.scroll_at(target, false);
            self.scroll_to(target, false, cur_y + dy);
        }
        let after = self.scroll_of(target);
        let moved = (after[0] - before[0]).abs() + (after[1] - before[1]).abs();
        if moved > 0.0 {
            self.input.scroll_detent += moved;
            if self.input.scroll_detent >= 72.0 {
                self.input.scroll_detent = (self.input.scroll_detent - 72.0).min(71.0);
                self.sound_with(target, "tick", None);
            }
            self.input.fling = None;
            true
        } else {
            false
        }
    }

    /// Keeps the `focusCursor` row in use whole in its scroller: when a finger
    /// takes one that is partly out of view, and when it grows, moves, or its
    /// scroller shrinks (larger text, a longer description under the list).
    /// Otherwise it stays where the player scrolled it.
    pub(in crate::tree) fn keep_row(&mut self) {
        // A press ends on what it began on: nothing moves under it.
        if self.input.held.is_some() {
            return;
        }
        let row = self.cursor_row(self.input.focus);
        let at = (row != NONE).then(|| self.place_in_scroller(row)).flatten();
        let now = at.map(|(_, place)| (row, place));
        let was = std::mem::replace(&mut self.input.row_kept, now);
        let panning = matches!(&self.input.finger, Some(f) if matches!(f.mode, Touch::Pan { .. }));
        let Some((s, place)) = at.filter(|_| was != now && !panning) else {
            return;
        };
        let scroll = self.scroll_at(s, false);
        let before = match was {
            Some((r, place)) if r == row => place,
            // The keys have brought theirs into view, and a mouse that only
            // passes over the rows scrolls none of them.
            _ if !self.input.touch => return,
            _ => place,
        };
        let shows = |[y, h, view]: [f32; 3]| y + h > scroll && y < scroll + view;
        if !shows(before) {
            return;
        }
        // Of a row taller than the list, the control itself.
        let [y, h, view] = match self.place_in_scroller(self.input.focus) {
            Some((of, control)) if of == s && place[1] > place[2] => control,
            _ => place,
        };
        if y >= scroll && y + h <= scroll + view {
            return;
        }
        let pad = ((view - h) / 2.0).clamp(0.0, 8.0);
        let to = if y < scroll {
            y - pad
        } else {
            (y + h + pad - view).min(y)
        };
        self.scroll_to(s, false, to);
    }

    /// The scroller around `e`, and `e`'s top and height in what it scrolls
    /// down and the height it shows, as last laid out.
    fn place_in_scroller(&self, e: u32) -> Option<(u32, [f32; 3])> {
        let own = self.arena.box_of(self.els[e as usize].node);
        let (mut y, mut s) = (own.y, self.els[e as usize].arena_parent);
        while s != NONE {
            let b = self.arena.box_of(self.els[s as usize].node);
            if self.scroll_axes(s)[1] {
                let [_, top, _, bottom] = b.inset;
                return Some((s, [y - top, own.h, (b.h - top - bottom).max(0.0)]));
            }
            y += b.y;
            s = self.els[s as usize].arena_parent;
        }
        None
    }

    /// Scrolls the scrollers around op element `e` so its box shows, as
    /// focus moved by the keys does (CSS's `scrollIntoView` nearest).
    pub(super) fn reveal(&mut self, e: u32) {
        self.order();
        let Some(&(mut ex, mut ey, ..)) = self.abs.get(e as usize) else {
            return;
        };
        let b = self.arena.box_of(self.els[e as usize].node);
        let mut s = self.els[e as usize].parent;
        while s != NONE {
            if self.scroller(s)
                && let Some(&(sx, sy, ..)) = self.abs.get(s as usize)
            {
                let sb = self.arena.box_of(self.els[s as usize].node);
                let [il, it, ir, ib] = sb.inset;
                let inner_w = (sb.w - il - ir).max(0.0);
                let inner_h = (sb.h - it - ib).max(0.0);
                // Keep focused items clear of sticky headers and give a small
                // breathing margin at the scroll edges.
                const REVEAL_PAD: f32 = 8.0;
                let mut sticky_top = 0.0f32;
                let mut stack = self.els[s as usize].children.clone();
                while let Some(c) = stack.pop() {
                    let cel = &self.els[c as usize];
                    if cel.dead || cel.hidden > 0 || cel.record.hidden {
                        continue;
                    }
                    if cel.record.sticky && !self.within(e, c) {
                        let inset = taffy::Style::from(&cel.record.layout).inset;
                        if let Some(top) =
                            inset.top.resolve_to_option(sb.h, rune_taffy::calc::resolve)
                        {
                            let cb = self.arena.box_of(cel.node);
                            sticky_top = sticky_top.max((top + cb.h).max(0.0));
                        }
                    } else if !self.scroller(c) {
                        stack.extend_from_slice(&cel.children);
                    }
                }
                let pad_x = REVEAL_PAD.min((inner_w - b.w).max(0.0) * 0.5);
                let top_clear = (sticky_top + REVEAL_PAD).min((inner_h - b.h).max(0.0));
                let bot_pad = REVEAL_PAD.min((inner_h - top_clear - b.h).max(0.0));
                for (h, at, size, from, span) in [
                    (
                        true,
                        ex,
                        b.w,
                        sx + il + pad_x,
                        (inner_w - 2.0 * pad_x).max(0.0),
                    ),
                    (
                        false,
                        ey,
                        b.h,
                        sy + it + top_clear,
                        (inner_h - top_clear - bot_pad).max(0.0),
                    ),
                ] {
                    let by = if at < from {
                        at - from
                    } else if at + size > from + span {
                        (at + size - from - span).min(at - from)
                    } else {
                        0.0
                    };
                    let old = self.scroll_at(s, h);
                    if by != 0.0 && self.scroll_to(s, h, old + by) {
                        let moved = self.scroll_at(s, h) - old;
                        if h {
                            ex -= moved;
                        } else {
                            ey -= moved;
                        }
                    }
                }
            }
            s = self.els[s as usize].parent;
        }
    }
}
