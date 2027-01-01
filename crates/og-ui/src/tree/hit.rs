//! Pointer hit testing, touch target expansion, and screen-space transform
//! helpers.

use super::ops::EventBit;
use super::{El, NONE, OpEvent, Tree};

pub(crate) use og_ui_model::TOUCH_TARGET;

impl Tree {
    /// Whether element `e` draws an opaque/painted surface or listens to
    /// pointer events directly, so presses landing on it should not punch
    /// through to underlying controls.
    fn blocks_hit(&self, e: usize) -> bool {
        let el = &self.els[e];
        el.clickable || el.listens != 0 || self.has_ground(e)
    }

    /// Whether element `e` draws a ground of its own: a fill, a picture, a
    /// border or a blur of what is behind it.
    pub(super) fn has_ground(&self, e: usize) -> bool {
        let el = &self.els[e];
        let s = self.motion.skin(el.node, &el.record.skin);
        let has_image = el.image.as_ref().is_some_and(|i| !i.handle.is_nan())
            || s.image.texture != 0
            || el.record.bg_tex.is_some();
        s.fill[3] > 0.0
            || s.gradient.is_some()
            || has_image
            || s.backdrop_blur > 0.0
            || el.record.backdrop_filter.is_some()
            || (s.border.iter().any(|&w| w > 0.0)
                && (s.border_color[3] > 0.0 || s.border_side[3] > 0.0))
    }

    /// Whether element `e` draws something itself: a ground, a text, a
    /// picture, a line.
    pub(super) fn draws(&self, e: usize) -> bool {
        use crate::a11y::Kind;
        self.has_ground(e)
            || match self.sem.get(self.els[e].node).kind {
                Kind::View | Kind::Scroll | Kind::Placeholder => false,
                Kind::Text => !self.els[e].text.is_empty(),
                _ => true,
            }
    }

    /// The element a press at (x, y) reaches: of the shown, enabled
    /// elements that answer a press and whose box, inside the clip their
    /// parent paints them in, holds the point, the last painted in its
    /// stacking context; NONE for none. Opaque surfaces and disabled
    /// controls occlude anything painted beneath them.
    pub(super) fn hit(&self, x: f32, y: f32) -> u32 {
        let e = self.hit_occluded(x, y);
        if e != NONE || !self.input.touch {
            return e;
        }
        let near = self.near_target(x, y);
        if near != NONE && self.els[near as usize].clickable {
            near
        } else {
            NONE
        }
    }

    /// The listener a finger that missed every control drags all the same: a
    /// slider's track is thinner than a finger ([`Tree::near_target`]).
    pub(super) fn near_drag(&self, x: f32, y: f32) -> u32 {
        if !self.input.touch || self.hit_occluded(x, y) != NONE {
            return NONE;
        }
        let near = self.near_target(x, y);
        if near != NONE && self.els[near as usize].listens & OpEvent::PointerDown.bit() != 0 {
            near
        } else {
            NONE
        }
    }

    /// Walks elements front-to-back in paint order: finds the topmost
    /// clickable hit, stopping if a disabled control or an opaque surface
    /// outside any clickable ancestor occludes `(x, y)`.
    fn hit_occluded(&self, x: f32, y: f32) -> u32 {
        for &raw in self.stacking.order.iter().rev() {
            let (e, el) = (raw as usize, &self.els[raw as usize]);
            if el.dead || self.shown.get(e).is_some_and(|s| s.out || !s.touch) {
                continue;
            }
            let Some(&(bx, by, shown, _)) = self.abs.get(e) else {
                continue;
            };
            if let Some(in_hole) = self
                .in_hole(raw, x, y)
                .filter(|_| shown && self.reachable(raw))
            {
                if in_hole {
                    continue;
                }
                return if el.clickable && !el.disabled {
                    raw
                } else {
                    NONE
                };
            }
            if !shown || !self.reachable(raw) {
                continue;
            }
            let all = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
            let [cx0, cy0, cx1, cy1] = match el.arena_parent {
                _ if el.anchored().is_some() => all,
                NONE => all,
                p => self.abs.get(p as usize).map_or(all, |a| a.3),
            };
            if x < cx0 || x >= cx1 || y < cy0 || y >= cy1 || !self.inside_rounds(e, x, y) {
                continue;
            }
            let b = self.arena.box_of(el.node);
            let inside = match self.on_span(raw, x, y) {
                Some(on) => on,
                None => match self.untransform(raw, x, y) {
                    Some((lx, ly)) => {
                        let skin = self.motion.skin(el.node, &el.record.skin);
                        lx >= bx
                            && lx < bx + b.w
                            && ly >= by
                            && ly < by + b.h
                            && og_draw::paint::shaped_box_distance(
                                [lx - bx - b.w * 0.5, ly - by - b.h * 0.5],
                                [b.w * 0.5, b.h * 0.5],
                                super::paint::radii(skin.radius, b.w, b.h),
                                skin.corner_shape,
                            ) <= 0.0
                    }
                    None => false,
                },
            };
            if !inside {
                continue;
            }
            if el.clickable {
                return if el.disabled { NONE } else { raw };
            }
            if self.blocks_hit(e) {
                // Children painted inside a clickable control (e.g. an icon or
                // label plate inside a Button) belong to that control.
                let mut a = el.parent;
                while a != NONE {
                    let ael = &self.els[a as usize];
                    if !ael.dead && ael.clickable {
                        return if ael.disabled { NONE } else { a };
                    }
                    a = ael.parent;
                }
                return NONE;
            }
        }
        NONE
    }

    /// Hit the same enclosing rounded clips as the paint shader, in each clip's space.
    fn inside_rounds(&self, e: usize, x: f32, y: f32) -> bool {
        let mut next = self.rounds.get(e).copied().unwrap_or(0);
        while next != 0 {
            let Some(round) = self.painted_rounds.get(next as usize - 1) else {
                return false;
            };
            if round.invert == og_draw::paint::ROUND_DEPTH {
                next = round.parent;
                continue;
            }
            let Some((x, y)) = unmap(
                self.painted_transforms.get(round.xf as usize).copied(),
                x,
                y,
            ) else {
                return false;
            };
            let [l, t, r, b] = round.rect;
            let inside = og_draw::paint::shaped_box_distance(
                [x - (l + r) * 0.5, y - (t + b) * 0.5],
                [(r - l) * 0.5, (b - t) * 0.5],
                round.radius,
                round.corner as u8,
            ) <= 0.0;
            if inside == (round.invert != 0) {
                return false;
            }
            next = round.parent;
        }
        true
    }

    /// Inverse of element `e`'s last painted 2D affine transform, mapping
    /// surface coordinates `(x, y)` back into `e`'s pre-transform space.
    /// Returns `None` if the transform is singular (zero scale / collapsed).
    pub(super) fn untransform(&self, e: u32, x: f32, y: f32) -> Option<(f32, f32)> {
        unmap(self.painted_xf(e), x, y)
    }

    /// Element `e`'s last painted 2D affine transform, None when it has none.
    pub(super) fn painted_xf(&self, e: u32) -> Option<[f32; 8]> {
        let xf = self.xfs.get(e as usize).copied().unwrap_or(0);
        if xf == 0 {
            return None;
        }
        self.painted_transforms.get(xf as usize).copied()
    }

    /// Axis-aligned screen bounds `[x0, y0, x1, y1]` of element `e`'s box
    /// `(x, y, w, h)` after its painted transform (2D affine or 3D homography).
    pub(super) fn screen_bounds(&self, e: u32, x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
        let xf = self.xfs.get(e as usize).copied().unwrap_or(0);
        if xf == 0 {
            return [x, y, x + w, y + h];
        }
        let Some(m) = self.painted_transforms.get(xf as usize) else {
            return [x, y, x + w, y + h];
        };
        og_draw::paint::transform_bounds(m, [x, y, x + w, y + h]).unwrap_or([0.0; 4])
    }

    /// Whether a finger reaches element `e` past what it draws.
    pub(super) fn grows(&self, e: usize) -> bool {
        let el = &self.els[e];
        el.clickable || el.listens & OpEvent::PointerDown.bit() != 0
    }

    /// On a touch screen, a press that lands on no control goes to the
    /// nearest enabled one whose box, grown to [`TOUCH_TARGET`] square
    /// round its centre, holds the point (Material's minimum interactive
    /// size, Apple's 44 pt): a small control keeps its look and still
    /// takes a finger. The nearest box wins; at a tie, the one on top.
    fn near_target(&self, x: f32, y: f32) -> u32 {
        let (mut best, mut far) = (NONE, f32::MAX);
        for &e in self.stacking.order.iter().rev() {
            let (e, el) = (e as usize, &self.els[e as usize]);
            if !self.grows(e) || el.disabled || el.dead {
                continue;
            }
            if self.shown.get(e).is_some_and(|s| s.out || !s.touch) {
                continue;
            }
            let Some(&(bx, by, shown, _)) = self.abs.get(e) else {
                continue;
            };
            // The clip its parent paints it in, as `topmost` reads it.
            let all = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
            let clip = match el.arena_parent {
                _ if el.anchored().is_some() => all,
                NONE => all,
                p => self.abs.get(p as usize).map_or(all, |a| a.3),
            };
            if !shown || self.in_hole(e as u32, x, y).is_some() || !self.reachable(e as u32) {
                continue;
            }
            let b = self.arena.box_of(el.node);
            let [sx0, sy0, sx1, sy1] = self.screen_bounds(e as u32, bx, by, b.w, b.h);
            // What of it is drawn: a control scrolled out of view takes nothing.
            let [x0, y0, x1, y1] = [
                sx0.max(clip[0]),
                sy0.max(clip[1]),
                sx1.min(clip[2]),
                sy1.min(clip[3]),
            ];
            if x1 <= x0 || y1 <= y0 {
                continue;
            }
            let gx = ((TOUCH_TARGET - (x1 - x0)) / 2.0).max(0.0);
            let gy = ((TOUCH_TARGET - (y1 - y0)) / 2.0).max(0.0);
            if x < x0 - gx || x >= x1 + gx || y < y0 - gy || y >= y1 + gy {
                continue;
            }
            let (dx, dy) = ((x0 - x).max(x - x1).max(0.0), (y0 - y).max(y - y1).max(0.0));
            let d = dx * dx + dy * dy;
            if d < far {
                (best, far) = (e as u32, d);
            }
        }
        best
    }

    /// [`Tree::hit`] over the elements `want` accepts; a press needs them
    /// enabled too. Behind an open modal, nothing answers.
    pub(super) fn hit_where(&self, x: f32, y: f32, want: impl Fn(&El) -> bool) -> u32 {
        self.topmost(x, y, |_, el| want(el), true)
    }

    /// The topmost shown element at (x, y) that `want` accepts; a disabled
    /// control counts only when `enabled` is false (its cursor shows).
    pub(super) fn topmost(
        &self,
        x: f32,
        y: f32,
        want: impl Fn(u32, &El) -> bool,
        enabled: bool,
    ) -> u32 {
        for &e in self.stacking.order.iter().rev() {
            let (e, el) = (e as usize, &self.els[e as usize]);
            // An element on its way out, or in one, answers nothing.
            if el.dead || self.shown.get(e).is_some_and(|s| s.out || !s.touch) {
                continue;
            }
            let Some(&(bx, by, shown, _)) = self.abs.get(e) else {
                continue;
            };
            // A spotlight takes the surface outside its hole, whatever its
            // box: the lit node under it takes its own presses, and what
            // else is under it none.
            if let Some(in_hole) = self
                .in_hole(e as u32, x, y)
                .filter(|_| shown && self.reachable(e as u32))
            {
                if in_hole {
                    continue;
                }
                let takes = want(e as u32, el) && !(enabled && el.clickable && el.disabled);
                return if takes { e as u32 } else { NONE };
            }
            if !want(e as u32, el) {
                continue;
            }
            let all = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
            let [cx0, cy0, cx1, cy1] = match el.arena_parent {
                _ if el.anchored().is_some() => all,
                NONE => all,
                p => self.abs.get(p as usize).map_or(all, |a| a.3),
            };
            if x < cx0 || x >= cx1 || y < cy0 || y >= cy1 {
                continue;
            }
            let b = self.arena.box_of(el.node);
            // A span in a paragraph is where its glyphs are.
            let inside = match self.on_span(e as u32, x, y) {
                Some(on) => on,
                None => match self.untransform(e as u32, x, y) {
                    Some((lx, ly)) => lx >= bx && lx < bx + b.w && ly >= by && ly < by + b.h,
                    None => false,
                },
            };
            if !shown || !inside || !self.reachable(e as u32) {
                continue;
            }
            if enabled && el.clickable && el.disabled {
                continue;
            }
            return e as u32;
        }
        NONE
    }

    /// The element the pointer is over: the topmost op node there, past the
    /// ones it means nothing to. A press goes through a box that draws
    /// nothing and hears nothing ([`Tree::hit`]), such as the root of a
    /// mount laid over another, so a hover does too.
    pub(super) fn under(&self, x: f32, y: f32) -> u32 {
        self.topmost(x, y, |e, el| el.js != NONE && self.minds(e), true)
    }

    /// Whether `e`, or an element it is in, is drawn, hears or is styled by
    /// the pointer, or can be carried.
    fn minds(&self, mut e: u32) -> bool {
        while e != NONE {
            let el = &self.els[e as usize];
            if self.blocks_hit(e as usize)
                || el.record.tilt > 0.0
                || el.record.magnet > 0.0
                || self.classes.tracked(el.class) != 0
                || self.classes.groups(el.class).next().is_some()
                || self.input.per(e).is_some_and(|p| !p.drag.is_empty())
            {
                return true;
            }
            e = el.parent;
        }
        false
    }

    /// The pointer this frame, at (x, y) on the tree's surface. The op
    /// nodes take it when it moved, a frame painted since (a box may have
    /// come under it), or a button changed.
    pub fn pointer(&mut self, x: f32, y: f32, pressed: bool, released: bool) {
        let was = std::mem::replace(&mut self.last_pointer, (x, y, self.paints));
        self.select_due(x, y);
        if self.has_ops() && (was != self.last_pointer || pressed || released) {
            let moved = (was.0, was.1) != (x, y);
            self.pointer_ops(x, y, moved, pressed, released);
            self.select_pointer(x, y, moved, pressed, released);
        }
    }
}

/// `(x, y)` mapped back through the inverse of transform `xf` (2D affine or
/// 3D projective homography); None when it is singular (zero scale / collapsed).
pub(super) fn unmap(xf: Option<[f32; 8]>, x: f32, y: f32) -> Option<(f32, f32)> {
    let Some(m) = xf else {
        return Some((x, y));
    };
    let (inv, _) = og_draw::paint::transform_inverse(&m)?;
    let [lx, ly] = og_draw::paint::transform_point(&inv, x, y)?;
    Some((lx, ly))
}
