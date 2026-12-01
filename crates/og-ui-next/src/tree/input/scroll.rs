//! Scroll containers (`Scroll`), wheel scrolling, scroll clamping, and
//! focus scroll-into-view.

use super::*;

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
        let inset = taffy::Style::from(&el.record.layout).inset;
        let starts = [inset.left, inset.top];
        let ends = [inset.right, inset.bottom];
        let mut out = at;
        for k in 0..2 {
            let span = [sb.w, sb.h][k];
            let view = [sx, sy][k];
            let from = [px, py][k] + pb.inset[k];
            let to = [px + pb.w, py + pb.h][k] - pb.inset[k + 2]
                + if parent == scroll {
                    self.extent(scroll)[k]
                } else {
                    0.0
                };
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

    /// How far a scroller's children may move it: what runs past its box,
    /// right and down.
    pub(in crate::tree) fn extent(&self, e: u32) -> [f32; 2] {
        let node = self.els[e as usize].node;
        let b = self.arena.box_of(node);
        if self.input.per(e).is_some_and(|p| p.input && p.multiline) {
            let height = self.els[e as usize]
                .leaf
                .and_then(|l| self.texts.leaf(l))
                .map_or(0.0, |l| l.height());
            return [
                0.0,
                (height - (b.h - b.inset[1] - b.inset[3]).max(0.0)).max(0.0),
            ];
        }
        let (mut right, mut bottom) = (0.0f32, 0.0f32);
        for &c in self.arena.children(node) {
            // What stays put (a built-in scroll bar) runs over nothing.
            if self.pinned_node(c) {
                continue;
            }
            let k = self.arena.box_of(c);
            let m = self
                .arena
                .margin_of(c, (b.w - b.inset[0] - b.inset[2]).max(0.0));
            right = right.max(k.x + k.w + m[2]);
            bottom = bottom.max(k.y + k.h + m[3]);
        }
        let [x, y] = self.scroll_axes(e);
        [
            if x {
                (right + b.inset[2] - b.w).max(0.0)
            } else {
                0.0
            },
            if y {
                (bottom + b.inset[3] - b.h).max(0.0)
            } else {
                0.0
            },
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

    /// Sets scroller `e`'s offset along an axis, within its extent;
    /// whether it moved.
    pub(in crate::tree) fn scroll_to(&mut self, e: u32, horizontal: bool, to: f32) -> bool {
        let k = usize::from(!horizontal);
        let to = to.clamp(0.0, self.extent(e)[k]);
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

    /// After a layout: each scroller's offset stays within its extent.
    pub(in crate::tree) fn clamp_scrolls(&mut self) {
        for e in 0..self.input.per.len() as u32 {
            if self.scroller(e) {
                let [x, y] = self.scroll_of(e);
                self.scroll_to(e, true, x);
                self.scroll_to(e, false, y);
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
                    let (at, max) = (self.scroll_at(e, h), self.extent(e)[usize::from(!h)]);
                    let d = delta(h);
                    (d > 0.0 && at < max) || (d < 0.0 && at > 0.0)
                },
            ),
        };
        self.input.chain = chain;
        if let Some(e) = target {
            if self.extent(e).iter().all(|&n| n > 0.0) {
                self.scroll_to(e, true, self.scroll_at(e, true) + dx);
                self.scroll_to(e, false, self.scroll_at(e, false) + dy);
            } else {
                let h = scroll_axis(self, e) == Some(true);
                self.scroll_to(e, h, self.scroll_at(e, h) + delta(h));
            }
            self.input.fling = None;
            self.input.latch = Some((e, horizontal, now));
        }
    }

    /// Scrolls the scrollers around op element `e` so its box shows, as
    /// focus moved by the keys does (CSS's `scrollIntoView` nearest).
    pub(super) fn reveal(&mut self, e: u32) {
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
                for (h, at, size, from, span) in [
                    (true, ex, b.w, sx + il, inner_w),
                    (false, ey, b.h, sy + it, inner_h),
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
