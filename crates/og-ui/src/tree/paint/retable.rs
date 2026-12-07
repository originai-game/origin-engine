//! A frame of motion alone: what moved is transforms and opacities, and a
//! paint names both by index ([`og_draw::paint::PaintQuad::xf`] and
//! [`og_draw::paint::PaintQuad::alpha`]), so their tables are written
//! again and every quad stays as the last full paint made it. Whatever
//! the move would draw otherwise (a text turning to fields, a clip under
//! a moved transform, a culled box coming into view, an element fading
//! in or out, a group's layer) paints afresh instead.

use super::*;

/// What the last full paint made of an element that motion alone may
/// change in place, and what it may not.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::tree) struct Placed {
    /// It shows but for its opacity, and it was drawn.
    pub(in crate::tree) reach: bool,
    pub(in crate::tree) shown: bool,
    /// It fades no more than what it inherits ([`Tree::whole`]); it has
    /// an opacity entry of its own; the entry what it draws over (its
    /// composite's) names; it opens a group, whose subtree draws at 1.
    pub(in crate::tree) whole: bool,
    pub(in crate::tree) owned: bool,
    pub(in crate::tree) outer: u32,
    pub(in crate::tree) group: bool,
    /// Its opacity is under 1 (it may fade as one, and stacks as a
    /// context); its skin's transform is the identity (it stacks in its
    /// parent's context); its own transform is not (it has an entry).
    pub(in crate::tree) faded: bool,
    pub(in crate::tree) plain: bool,
    pub(in crate::tree) own: bool,
    /// Its transform's entry, and whether that only moves.
    pub(in crate::tree) xf: u32,
    pub(in crate::tree) shift: bool,
    /// The box its transform turns about.
    pub(in crate::tree) rect: [f32; 4],
    /// Inherited or own CSS `perspective` `(distance, [cx, cy])` active for this transform.
    pub(in crate::tree) persp: Option<(f32, [f32; 2])>,
    /// Its transform reaches into what it drew: it cuts its children
    /// under it, or it is in a group, whose layer its quads place.
    pub(in crate::tree) fixed: bool,
    /// Whether it was culled to its clip, what of it was ([`outside`]),
    /// and whether it was.
    pub(in crate::tree) culls: bool,
    pub(in crate::tree) area: [f32; 4],
    pub(in crate::tree) clip: [f32; 4],
    pub(in crate::tree) culled: bool,
}

impl Tree {
    /// Writes this frame's transforms and opacities into the last full
    /// paint and hands it on, when that is all the frame changed: as
    /// the motion now shows them, every element's transform has the
    /// entry, the kind (a move or more) and the reach it had, and every
    /// element shows and fades as it did. False, changing nothing that
    /// paints, when the frame must paint afresh (which then makes the
    /// retained paint again).
    pub(in crate::tree) fn retable(&mut self) -> bool {
        // A spotlight's hole is where its node was drawn.
        if !self.ordered
            || !self.spotlights.is_empty()
            || self.serial == 0
            || self.placed.len() != self.els.len()
            || self.shown.len() != self.els.len()
            || self.painted_transforms.len() != self.retained.transforms.len()
        {
            return false;
        }
        let mut transforms = std::mem::take(&mut self.retained.transforms);
        let mut alphas = std::mem::take(&mut self.retained.alphas);
        let done = self.replace_tables(&mut transforms, &mut alphas);
        self.retained.transforms = transforms;
        self.retained.alphas = alphas;
        if !done {
            return false;
        }
        self.serial += 1;
        self.retained.generation += 1;
        self.retained.serial = self.serial;
        self.retained.same_quads_as = Some(self.quads_serial);
        // Zero-clone geometry sharing: `drawn_shared` shares `Arc<PaintGeometry>` directly.
        self.retained_shared.retable_into(
            &mut self.drawn_shared,
            &self.retained.transforms,
            &self.retained.alphas,
            self.retained.generation,
            self.retained.serial,
            self.quads_serial,
        );
        // On steady-state retable frames where `self.drawn` already holds `quads_serial`,
        // update ONLY transforms + alphas (0 PaintQuad clones, 0 allocations).
        let drawn_matches = (self.drawn.serial == self.quads_serial
            || self.drawn.same_quads_as == Some(self.quads_serial))
            && self.drawn.quads.len() == self.retained.quads.len();
        if drawn_matches {
            self.drawn.width = self.retained.width;
            self.drawn.height = self.retained.height;
            self.drawn.time = self.retained.time;
            self.drawn.transforms.clone_from(&self.retained.transforms);
            self.drawn.alphas.clone_from(&self.retained.alphas);
            self.drawn.generation = self.retained.generation;
            self.drawn.serial = self.retained.serial;
            self.drawn.same_quads_as = self.retained.same_quads_as;
        } else {
            self.drawn.clone_from(&self.retained);
        }
        self.painted_transforms
            .clone_from(&self.retained.transforms);
        true
    }

    /// Each shown element's opacity and transform as the motion now
    /// shows them, written into `alphas` and `transforms` (the last full
    /// paint's), in its order; and each element's [`Shown`]. False as soon
    /// as an element would be drawn otherwise than in place.
    fn replace_tables(&mut self, transforms: &mut [[f32; 8]], alphas: &mut [f32]) -> bool {
        let scale = self.scale;
        let top = self.top();
        let unseen = Shown {
            alpha: f32::NAN,
            ..top
        };
        self.shown.fill(unseen);
        for k in 0..self.order.len() {
            let e = self.order[k] as usize;
            let placed = self.placed[e];
            let from = self.inherited(e, top);
            let mut shown = self.shown_of(e, &from);
            if (placed.reach && shown.alpha > 0.0) != placed.shown {
                return false;
            }
            if !placed.shown {
                self.shown[e] = shown;
                continue;
            }
            let el = &self.els[e];
            let s = self.motion.skin(el.node, &el.record.skin);
            let whole = self.whole(e, s);
            let shared = whole && from.slot != NONE;
            let owned = !shared && shown.alpha != 1.0;
            if whole != placed.whole
                || owned != placed.owned
                || ((s.opacity * el.direct_xf.opacity) < 1.0) != placed.faded
                || s.transform.is_identity() != placed.plain
            {
                return false;
            }
            match (owned, shared) {
                (true, _) => alphas[placed.outer as usize] = shown.alpha,
                (false, true) if from.slot != placed.outer => return false,
                (false, false) if placed.outer != 0 => return false,
                _ => {}
            }
            if placed.group {
                shown.alpha = 1.0;
            }
            shown.slot = if placed.group { 0 } else { placed.outer };
            self.shown[e] = shown;
            let plane = el.anchored().and_then(|a| a.plane);
            let t = self.own_transform(e as u32, s);
            let has_own = !t.is_identity() || el.has_direct_xf || plane.is_some();
            if has_own != placed.own {
                return false;
            }
            let xf = placed.xf as usize;
            if placed.own {
                let detached = el.arena_parent == NONE || el.anchor.is_some();
                let parent = match detached {
                    true => 0,
                    false => self.xfs[el.arena_parent as usize] as usize,
                };
                let base = plane.map_or(transforms[parent], |pl| pl.homography);
                transforms[xf] = compose(&base, &t, placed.rect, scale, placed.persp);
            }
            // What its transform's move reaches: unless it was a move and
            // still is, and its box stays culled or not, it draws afresh.
            if transforms[xf] == self.painted_transforms[xf] {
                continue;
            }
            if placed.fixed
                || (!el.has_direct_xf && moves(&transforms[xf]) != placed.shift)
                || (placed.culls && outside(placed.area, transforms, xf as u32, placed.clip))
                    != placed.culled
            {
                return false;
            }
        }
        true
    }
}
