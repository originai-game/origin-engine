//! `shrinkTo`: an element whose content runs over its parent's box is drawn
//! smaller until it fits, no smaller than it says, and scrolls past that. It
//! is laid out as much larger as it is drawn smaller, so what wrapped for
//! want of width has it again.

use super::{NONE, Tree};
use og_text::fonts::Collection;
use og_ui_model::Rect;

/// The sizes tried are this far apart: a word that grows by a letter does not
/// resize the screen it is on.
const STEP: f32 = 0.05;

impl Tree {
    /// The scale `e` is drawn at when its content does not fit, and what puts
    /// its corner back on its parent's.
    pub(super) fn shrink_of(&self, e: u32) -> Option<(f32, [f32; 2])> {
        let p = self.input.per(e)?;
        let parent = self.els[e as usize].arena_parent;
        if p.shrink_to == 0.0 || p.shrunk >= 1.0 || parent == NONE {
            return None;
        }
        let b = self.arena.box_of(self.els[e as usize].node);
        let at = self.arena.box_of(self.els[parent as usize].node).inset;
        let k = p.shrunk;
        Some((
            k,
            [
                at[0] - b.x - (1.0 - k) * b.w / 2.0,
                at[1] - b.y - (1.0 - k) * b.h / 2.0,
            ],
        ))
    }

    /// The box `rect` of `e`'s, in layout space, as the `shrinkTo` elements round it
    /// draw it, and their scale. What only moves or squeezes it for show (a
    /// pressed button's) is left out.
    pub(super) fn shrunk_box(&self, e: u32, mut rect: Rect) -> (Rect, f32) {
        let mut scale = 1.0;
        if self.shrinkers.is_empty() {
            return (rect, scale);
        }
        let mut a = e;
        while a != NONE {
            if let Some((k, by)) = self.shrink_of(a) {
                let (x, y, ..) = self.abs.get(a as usize).copied().unwrap_or_default();
                let b = self.arena.box_of(self.els[a as usize].node);
                let (cx, cy) = (x + b.w / 2.0, y + b.h / 2.0);
                rect = Rect::new(
                    cx + (rect.x - cx) * k + by[0],
                    cy + (rect.y - cy) * k + by[1],
                    rect.width * k,
                    rect.height * k,
                );
                scale *= k;
            }
            a = self.els[a as usize].arena_parent;
        }
        (rect, scale)
    }

    /// Finds the largest size each `shrinkTo` element's content fits at. Runs
    /// after a layout and leaves a settled one. It starts from the size the
    /// element has: where words change and their room does not, that one and
    /// the next larger are all it lays out.
    pub(super) fn settle_shrinks(&mut self, fonts: &mut Collection) {
        if self.shrinkers.is_empty() {
            return;
        }
        // Which element each box is, which new ones need first.
        self.order();
        let (els, per) = (&self.els, &self.input.per);
        self.shrinkers
            .retain(|&e| !els[e as usize].dead && per[e as usize].shrink_to > 0.0);
        for i in 0..self.shrinkers.len() {
            let e = self.shrinkers[i];
            let p = &self.input.per[e as usize];
            let (least, placed) = (p.shrink_to, p.shrink_placed);
            let size = |step: i32| (1.0 - STEP * step as f32).max(least);
            let last = ((1.0 - least) / STEP - 1e-3).ceil() as i32;
            let had = (((1.0 - p.shrunk) / STEP).round() as i32).min(last);
            // The smallest size known to be too large, and the largest known to fit.
            let (mut over, mut fits) = (-1, last + 1);
            let (mut at, mut spills) = (had, [false; 2]);
            loop {
                self.shrink(fonts, e, size(at));
                let runs = if placed {
                    self.placed_over(e)
                } else {
                    self.runs_over(e)
                };
                if runs == [false; 2] {
                    fits = at;
                } else {
                    (over, spills) = (at, runs);
                }
                if fits - over == 1 {
                    break;
                }
                at = if at == had && had > 0 {
                    at + if over == at { 1 } else { -1 }
                } else {
                    (over + fits) / 2
                };
            }
            self.shrink(fonts, e, size(fits.min(last)));
            // A layer over the world never scrolls: it would take the world's presses.
            let spills = if fits > last && !placed {
                spills
            } else {
                [false; 2]
            };
            self.spill(e, spills);
        }
    }

    fn shrink(&mut self, fonts: &mut Collection, e: u32, to: f32) {
        let p = &mut self.input.per[e as usize];
        if p.shrunk == to {
            return;
        }
        p.shrunk = to;
        self.inherit(e);
        self.refresh_data();
        self.compose_paras();
        let (w, h) = self.size;
        let texts = &mut self.texts;
        self.arena.layout(w, h, &mut |id, t, run, avail| {
            texts.measure(fonts, id, t, run, avail)
        });
    }

    /// A screen that begins to scroll does so from its top and where its
    /// lines begin.
    fn spill(&mut self, e: u32, on: [bool; 2]) {
        let p = &mut self.input.per[e as usize];
        if p.spills == on {
            return;
        }
        p.spills = on;
        p.scroll = [0.0; 2];
        let start = if self.rtl { f32::MAX } else { f32::MIN };
        self.els[e as usize].pending_scroll = [on[0].then_some(start), on[1].then_some(f32::MIN)];
        self.paint = true;
    }

    /// Whether what `e` lays out in its flow runs past its box, across and down. What is
    /// `absolute` is placed by hand, and may lie over the edge on purpose.
    fn runs_over(&self, e: u32) -> [bool; 2] {
        let node = self.els[e as usize].node;
        let b = self.arena.box_of(node);
        if b.w <= 0.0 || b.h <= 0.0 || !self.arena.shown(node) {
            return [false; 2];
        }
        let mut over = [false; 2];
        let mut stack: Vec<(u32, f32, f32, [bool; 2])> = self
            .arena
            .children(node)
            .iter()
            .map(|&n| (n, 0.0, 0.0, [true; 2]))
            .collect();
        while let Some((n, ox, oy, axes)) = stack.pop() {
            if !self.arena.shown(n) {
                continue;
            }
            let mut inner = axes;
            if let Some(&i) = self.el_of.get(n as usize)
                && i != NONE
            {
                let el = &self.els[i as usize];
                if el.hidden > 0
                    || el.anchored().is_some()
                    || taffy::CoreStyle::position(&el.record.layout) == taffy::Position::Absolute
                {
                    continue;
                }
                let o = taffy::CoreStyle::overflow(&el.record.layout);
                let scrolls = self.scroll_axes(i);
                inner = [
                    axes[0] && !scrolls[0] && o.x == taffy::Overflow::Visible,
                    axes[1] && !scrolls[1] && o.y == taffy::Overflow::Visible,
                ];
            }
            let k = self.arena.box_of(n);
            let (x, y) = (ox + k.x, oy + k.y);
            over[0] |= axes[0] && (x < -0.5 || x + k.w > b.w + 0.5);
            over[1] |= axes[1] && (y < -0.5 || y + k.h > b.h + 0.5);
            if inner != [false; 2] {
                stack.extend(self.arena.children(n).iter().map(|&c| (c, x, y, inner)));
            }
        }
        over
    }
}
