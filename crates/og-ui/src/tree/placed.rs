//! `shrinkPlaced`: what of a layer placed by hand does not fit. Words and
//! controls that stand past its edge do not; a picture may reach over it, and
//! what moves across it is on its way, so the layer's size never follows it.

use super::paint::affine;
use super::{NONE, Tree};
use crate::motion::Keyframes;
use og_ui_model::UiZoneKind;
use taffy::{CoreStyle, LengthPercentageAuto};

/// What is moved again within this many seconds, and then again, is carried along.
/// What a `style` has just put somewhere may be: it counts after as long at rest.
const AGAIN: f64 = 0.25;

/// A box by its edges: left, top, right, bottom.
type Edges = [f32; 4];

/// Where its classes put a thing: its inset, and how it is shifted from there.
type Place = (taffy::Rect<LengthPercentageAuto>, [f32; 2], [f32; 2]);

/// Whether a `style` says where its element is.
pub(super) fn places(style: &str) -> bool {
    style.split(';').any(|rule| {
        let name = rule.split(':').next().unwrap_or("").trim();
        name.starts_with("inset")
            || matches!(
                name,
                "left" | "top" | "right" | "bottom" | "translate" | "transform"
            )
    })
}

/// Whether an inset hangs its element over the edge it is measured from.
fn hangs(v: LengthPercentageAuto) -> bool {
    let raw = v.into_raw();
    !v.is_auto() && !raw.has_calc() && raw.value() < 0.0
}

impl Tree {
    pub(super) fn place_of(&self, e: u32) -> Place {
        let r = &self.els[e as usize].record;
        let t = &r.skin.transform;
        (r.layout.inset(), t.translate, t.percent)
    }

    /// Notes that `e` was put elsewhere than it was.
    pub(super) fn moved(&mut self, e: u32) {
        let now = self.time;
        let p = &mut self.input.per[e as usize];
        // Once carried, always: a label that stops at the edge must not resize the rest.
        if p.moves < 2 {
            p.moves = if now - p.moved_at < AGAIN {
                p.moves + 1
            } else {
                0
            };
        }
        p.moved_at = now;
        if p.styled && !self.shrinkers.is_empty() {
            self.resting.push((e, now));
        }
    }

    /// Asks again what fits once what a `style` placed has come to rest.
    pub(super) fn rest(&mut self) {
        let now = self.time;
        let (els, arena) = (&self.els, &mut self.arena);
        self.resting.retain(|&(e, since)| {
            let waits = now - since < AGAIN;
            if !waits && !els[e as usize].dead {
                arena.remeasure_one(els[e as usize].node);
            }
            waits
        });
    }

    /// Whether words or controls in layer `top` stand past its box, across and down.
    pub(super) fn placed_over(&self, top: u32) -> [bool; 2] {
        let b = self.arena.box_of(self.els[top as usize].node);
        let mut over = [false; 2];
        if b.w <= 0.0 || b.h <= 0.0 {
            return over;
        }
        let out = |r: Edges| r[2] <= 0.0 || r[3] <= 0.0 || r[0] >= b.w || r[1] >= b.h;
        let past = |r: Edges| [r[0] < -0.5, r[1] < -0.5, r[2] > b.w + 0.5, r[3] > b.h + 0.5];
        let born = self.input.per[top as usize].moved_at;
        // Each with the edges it may not pass.
        let mut stack = vec![(top, [true; 4])];
        while let Some((parent, edges)) = stack.pop() {
            let node = self.els[parent as usize].node;
            for &n in self.arena.children(node) {
                let e = match self.el_of.get(n as usize) {
                    Some(&e) if e != NONE && self.arena.shown(n) => e,
                    _ => continue,
                };
                let el = &self.els[e as usize];
                if el.hidden > 0
                    || el.record.skin.opacity <= 0.0
                    || el.anchored().is_some()
                    || self.carried(e, born)
                {
                    continue;
                }
                let r = self.edges_in(e, top);
                let mut edges = edges;
                if CoreStyle::position(&el.record.layout) == taffy::Position::Absolute {
                    // Put outside whole, it waits there. What a piece that does not
                    // fit carries out with it is part of that piece.
                    if out(r) && (parent == top || past(self.edges_in(parent, top)) == [false; 4]) {
                        continue;
                    }
                    let inset = el.record.layout.inset();
                    for (edge, v) in
                        edges
                            .iter_mut()
                            .zip([inset.left, inset.top, inset.right, inset.bottom])
                    {
                        *edge &= !hangs(v);
                    }
                }
                let zone = self.input.per(e).and_then(|p| p.zone.as_ref());
                let holds = !el.text.is_empty()
                    || el.clickable
                    || zone.is_some_and(|(kind, _)| {
                        !matches!(kind, UiZoneKind::Look | UiZoneKind::Cancel)
                    });
                if holds {
                    for (k, p) in past(r).into_iter().enumerate() {
                        over[k % 2] |= p && edges[k];
                    }
                }
                let clips = {
                    let (o, s) = (CoreStyle::overflow(&el.record.layout), self.scroll_axes(e));
                    [
                        s[0] || o.x != taffy::Overflow::Visible,
                        s[1] || o.y != taffy::Overflow::Visible,
                    ]
                };
                for (k, edge) in edges.iter_mut().enumerate() {
                    *edge &= !clips[k % 2];
                }
                if edges != [false; 4] {
                    stack.push((e, edges));
                }
            }
        }
        over
    }

    /// Whether the game, or an animation that leaves its place, carries `e` along.
    /// What came with its layer, at `born`, needs no rest first: the two appear at their size.
    fn carried(&self, e: u32, born: f64) -> bool {
        let el = &self.els[e as usize];
        el.has_direct_xf
            || self.input.per(e).is_some_and(|p| {
                p.moves >= 2
                    || p.styled && self.time - p.moved_at < AGAIN && p.moved_at - born >= AGAIN
            })
            || el.record.motion.animate.is_some_and(|a| {
                matches!(
                    a.keyframes,
                    Keyframes::Float
                        | Keyframes::Toss(_)
                        | Keyframes::Shimmer
                        | Keyframes::Custom(_)
                )
            })
    }

    /// Where `e` is in `top`'s box once its own motion is over.
    fn edges_in(&self, e: u32, top: u32) -> Edges {
        let b = self.arena.box_of(self.els[e as usize].node);
        let mut r = [0.0, 0.0, b.w, b.h];
        let mut a = e;
        while a != top {
            let el = &self.els[a as usize];
            let b = self.arena.box_of(el.node);
            let t = el.record.skin.transform;
            if !t.is_identity() {
                let [m0, m1, m2, m3, x, y] = affine(&t, [0.0, 0.0, b.w, b.h]);
                let corners = [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])];
                r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
                for (px, py) in corners {
                    let (px, py) = (m0 * px + m2 * py + x, m1 * px + m3 * py + y);
                    r = [r[0].min(px), r[1].min(py), r[2].max(px), r[3].max(py)];
                }
            }
            r = [r[0] + b.x, r[1] + b.y, r[2] + b.x, r[3] + b.y];
            a = el.arena_parent;
        }
        r
    }
}
