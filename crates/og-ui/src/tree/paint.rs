//! Frame painting: quads, text runs, nine-slice images, lines, filter and
//! backdrop groups, decorations, gradients, and transforms.

use super::{Anchor, El, Kind, NONE, Shown, Textures, Tree, input, ops};
use crate::arena::Arena;
use crate::icons::{IconAtlas, IconCell};
use crate::record::{Decoration, Rgba, Text, TextShadows};
use og_draw::glyphs::Atlas;
use og_draw::paint::{Paint, PaintEffect, PaintGroup, PaintKind, PaintQuad};
use og_text::fonts::Collection;

/// Theme colour role `role` (`gold`, `icon-outline`) as a toned icon
/// paints it, resolved once a resolver (`cache` is cleared with it).
fn tone(
    classes: &ops::Classes,
    cache: &std::cell::RefCell<std::collections::HashMap<Box<str>, Rgba>>,
    role: &str,
) -> Rgba {
    if let Some(c) = cache.borrow().get(role) {
        return *c;
    }
    let c = classes.tone(role);
    cache.borrow_mut().insert(role.into(), c);
    c
}

/// A `<Line>`'s own props.
#[derive(Clone, Debug, Default)]
pub(crate) struct Line {
    /// x, y pairs: CSS px from the box's top left, or units of `view`.
    pub(crate) points: Vec<f32>,
    pub(crate) closed: bool,
    /// `viewBox` as SVG's min-x, min-y, width and height: the points'
    /// space, which is mapped onto the laid-out box as it paints; `None` px.
    pub(crate) view: Option<[f32; 4]>,
    /// `fit="contain"`: the view scales uniformly and is centred in the box
    /// (SVG's `meet`); otherwise it stretches to fill it.
    pub(crate) contain: bool,
}

impl Line {
    /// The points in the box's px, for a box `w` by `h`.
    fn mapped(&self, w: f32, h: f32) -> impl Iterator<Item = [f32; 2]> + '_ {
        let (s, o) = match self.view {
            Some([vx, vy, vw, vh]) if vw > 0.0 && vh > 0.0 => {
                let (sx, sy) = (w / vw, h / vh);
                let (s, pad) = if self.contain {
                    let k = sx.min(sy);
                    ([k, k], [(w - vw * k) / 2.0, (h - vh * k) / 2.0])
                } else {
                    ([sx, sy], [0.0, 0.0])
                };
                (s, [pad[0] - vx * s[0], pad[1] - vy * s[1]])
            }
            _ => ([1.0, 1.0], [0.0, 0.0]),
        };
        self.points
            .as_chunks::<2>()
            .0
            .iter()
            .map(move |&[x, y]| [o[0] + x * s[0], o[1] + y * s[1]])
    }
}

/// A `<Path>`'s own props: parsed SVG path, fill rule, optional `viewBox`, and fit mode.
#[derive(Clone, Debug, Default)]
pub(crate) struct PathProps {
    pub(crate) path: og_draw::ui::path::UiPath,
    pub(crate) view: Option<[f32; 4]>,
    pub(crate) contain: bool,
}

/// What an element's props set of its box image:
/// its source (TSX `src`, .svelte `<img texture>`) and the radial wipe
/// bound per tick, so a moving share never makes a class string.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ImageProps {
    /// The source: the texture handle as the game holds it, which
    /// [`Tree::set_textures`] resolves as it paints; NaN none.
    pub(crate) handle: f64,
    pub(crate) wipe: Option<f32>,
    pub(crate) wipe_start: Option<f32>,
    pub(crate) wipe_ccw: Option<bool>,
    pub(crate) wipe_round: Option<bool>,
    /// Direct `<View frame={{ ... }} />` nine-slice / three-slice override.
    pub(crate) frame: Option<crate::record::Slice>,
}

impl ImageProps {
    /// The box image `base` (its classes') with these props over it, the
    /// source's slot from `textures` (none: 0). `wipe` is already folded
    /// into `base.wipe` (and animated by `Motion`).
    fn over(
        &self,
        base: &crate::record::Slice,
        textures: Option<&Textures>,
    ) -> crate::record::Slice {
        let mut im = *base;
        if !self.handle.is_nan() {
            let (slot, sz) = textures.map_or((0, [0.0; 2]), |f| f(self.handle));
            im.texture = slot;
            if sz[0] > 0.0 && sz[1] > 0.0 {
                im.size = sz;
            }
        }
        im.wipe_start = self.wipe_start.unwrap_or(im.wipe_start);
        im.wipe_ccw = self.wipe_ccw.unwrap_or(im.wipe_ccw);
        im.wipe_round = self.wipe_round.unwrap_or(im.wipe_round);
        im
    }
}

impl Tree {
    /// What the root passes down.
    pub(super) fn top(&self) -> Shown {
        Shown {
            alpha: 1.0,
            ink: self.root.ink,
            text_shadows: self.root.text_shadows,
            text_stroke: self.root.text_stroke,
            text_outer_stroke: self.root.text_outer_stroke,
            out: false,
            touch: true,
            fill: None,
            slot: 0,
            pixelated: false,
        }
    }

    /// What element `e` inherits this frame: what the element it inherits
    /// from passes down, which a fixed one is not the arena child of; one
    /// not reached yet gives what its record folds to.
    fn inherited(&self, e: usize, top: Shown) -> Shown {
        match self.els[e].parent {
            NONE => Shown {
                text_shadows: self.root_of(e).text_shadows,
                ..top
            },
            p if !self.shown[p as usize].alpha.is_nan() => self.shown[p as usize],
            p => {
                let eff = &self.els[p as usize].eff;
                Shown {
                    alpha: eff.opacity,
                    ink: eff.ink,
                    text_shadows: eff.text_shadows,
                    text_stroke: eff.text_stroke,
                    text_outer_stroke: eff.text_outer_stroke,
                    out: false,
                    touch: true,
                    fill: None,
                    slot: NONE,
                    pixelated: false,
                }
            }
        }
    }

    /// What element `e` passes down this frame, inheriting `from`, as
    /// motion shows it (its slot not yet given).
    fn shown_of(&self, e: usize, from: &Shown) -> Shown {
        let el = &self.els[e];
        let r = &el.record;
        let s = self.motion.skin(el.node, &r.skin);
        let alpha = from.alpha
            * s.opacity
            * el.direct_xf.opacity
            * el.anchored().map_or(1.0, Anchor::alpha);
        let own_ink = if r.inked { s.ink } else { from.ink };
        let text_shadows = if r.shadowed {
            s.text_shadows
        } else {
            from.text_shadows
        };
        let text_stroke = {
            let mut st = from.text_stroke;
            if r.stroked {
                st.width = s.text_stroke.width;
            }
            if r.stroked_color || (r.stroked && st.color[3] == 0.0) {
                st.color = s.resolve_current(
                    crate::record::Skin::CURRENT_STROKE,
                    s.text_stroke.color,
                    own_ink,
                );
            }
            st
        };
        let text_outer_stroke = {
            let mut st = from.text_outer_stroke;
            if r.outer_stroked {
                st.width = s.text_outer_stroke.width;
            }
            if r.outer_stroked_color || (r.outer_stroked && st.color[3] == 0.0) {
                st.color = s.resolve_current(
                    crate::record::Skin::CURRENT_OUTER_STROKE,
                    s.text_outer_stroke.color,
                    own_ink,
                );
            }
            st
        };
        Shown {
            alpha,
            ink: own_ink,
            text_shadows,
            text_stroke,
            text_outer_stroke,
            out: from.out
                || self.motion.exiting(el.node)
                || self.leaving.iter().any(|l| l.0 == e as u32),
            touch: r.touch.unwrap_or(from.touch),
            fill: r.fill.unwrap_or(from.fill),
            slot: NONE,
            pixelated: from.pixelated || (s.surface & og_draw::paint::SURFACE_PIXELATED != 0),
        }
    }

    /// Whether element `e`, shown in skin `s`, fades no more than what it
    /// inherits: its opacity and its anchor's are 1.
    fn whole(&self, e: usize, s: &crate::record::Skin) -> bool {
        s.opacity == 1.0
            && self.els[e].direct_xf.opacity == 1.0
            && self.els[e].anchored().map_or(1.0, Anchor::alpha) == 1.0
    }

    /// Element `e`'s own transform in skin `s` as it draws: a `knob` node
    /// rides its on-screen control's knob, a scroll bar's thumb its
    /// scroller's offset, an anchored node scales with its distance, and an
    /// `edgeRotate` / `rotate-edge` node turns continuously toward its
    /// offscreen anchor target.
    fn own_transform(&self, e: u32, s: &crate::record::Skin) -> crate::record::Transform {
        let [kx, ky] = self.knob_of(e);
        let [hx, hy] = self.thumb_shift(e);
        let mut t = s.transform;
        let el = &self.els[e as usize];
        let dxf = el.direct_xf;
        t.translate = [
            t.translate[0] + kx + hx + dxf.tx,
            t.translate[1] + ky + hy + dxf.ty,
        ];
        t.scale = [t.scale[0] * dxf.scale_x, t.scale[1] * dxf.scale_y];
        t.rotate += dxf.rotate;
        if let Some((k, by)) = self.shrink_of(e) {
            t.scale = [t.scale[0] * k, t.scale[1] * k];
            t.translate[0] += by[0];
            t.translate[1] += by[1];
        }
        // GPU inverse FLIP (`transition-layout` / `glide-*`).
        if let Some([fdx, fdy, fsx, fsy]) = self.motion.flip_of(el.node) {
            t.translate[0] += fdx;
            t.translate[1] += fdy;
            t.scale[0] *= fsx;
            t.scale[1] *= fsy;
        }
        // Child scale compensation (`flip-correct`) prevents squashing inside morphing parents.
        if el.record.flip_correct
            && el.arena_parent != NONE
            && let Some([_, _, psx, psy]) =
                self.motion.flip_of(self.els[el.arena_parent as usize].node)
            && psx.abs() > 1e-3
            && psy.abs() > 1e-3
        {
            t.scale[0] /= psx;
            t.scale[1] /= psy;
        }
        // Interactive pointer 3D tilt (`tilt*`) and magnetic pull (`magnet*`).
        if !self.motion.reduced()
            && (el.record.tilt > 0.0 || el.record.magnet > 0.0)
            && let Some(per) = self.input.per(e)
        {
            let off = per.feel_offset;
            if off[0].abs() > 1e-4 || off[1].abs() > 1e-4 {
                if el.record.tilt > 0.0 {
                    t.rotate_x += (-off[1] * el.record.tilt).to_radians();
                    t.rotate_y += (off[0] * el.record.tilt).to_radians();
                    if t.perspective <= 0.0
                        && (el.arena_parent == NONE
                            || self.els[el.arena_parent as usize].record.perspective <= 0.0)
                    {
                        t.perspective = 700.0;
                    }
                }
                if el.record.magnet > 0.0 {
                    t.translate[0] += off[0] * el.record.magnet;
                    t.translate[1] += off[1] * el.record.magnet;
                }
            }
        }
        // UI-layer trauma shake on top-level elements.
        if el.arena_parent == NONE
            && let Some([sx, sy, srot]) = self.ui_trauma_offset()
        {
            t.translate[0] += sx;
            t.translate[1] += sy;
            t.rotate += srot;
        }
        if let Some(a) = el.anchored() {
            let ds = a.dist_scale();
            t.scale = [t.scale[0] * ds, t.scale[1] * ds];
        }
        let edge_offset = self
            .input
            .per(e)
            .and_then(|p| p.edge_rotate)
            .or_else(|| el.record.edge_rotate.then_some(0.0));
        if let Some(offset) = edge_offset
            && let Some(angle) = self.anchor_edge_angle(e)
        {
            t.rotate += angle + offset;
        }
        t
    }

    /// The layers the frame's shown elements ask for (a filter group's
    /// and a backdrop's each), as motion currently shows them: what a
    /// faded subtree's layer must leave them.
    fn asked_layers(&self) -> usize {
        let shows = |e: u32| {
            let el = &self.els[e as usize];
            !el.dead
                && el.hidden == 0
                && !el.record.hidden
                && el.record.layout.display() != taffy::Display::None
                && el.anchored().is_none_or(|a| a.shown && a.alpha() > 0.0)
        };
        let opaque = |e: u32| {
            let el = &self.els[e as usize];
            let s = self.motion.skin(el.node, &el.record.skin);
            s.opacity > 0.0 && el.anchored().is_none_or(|a| a.alpha() > 0.0)
        };
        let mut n = 0;
        for &e in &self.order {
            let el = &self.els[e as usize];
            let r = &el.record;
            let s = self.motion.skin(el.node, &r.skin);
            let filter = r.effect_count > 0
                || r.texture_mask.is_some()
                || el.material.is_some()
                || r.material.is_some()
                || s.blend == og_draw::paint::PaintBlend::Multiply as u8
                || og_draw::paint::PaintBlend::is_programmable(s.blend);
            let backdrop = (s.backdrop_blur > 0.0 || r.backdrop_filter.is_some()) && {
                let b = self.arena.box_of(el.node);
                b.w > 0.0 && b.h > 0.0
            };
            if !(filter || backdrop) {
                continue;
            }
            let mut a = e;
            while a != NONE && shows(a) {
                a = self.els[a as usize].arena_parent;
            }
            if a != NONE {
                continue;
            }
            let mut p = e;
            while p != NONE && opaque(p) {
                p = self.els[p as usize].parent;
            }
            if p == NONE {
                n += usize::from(filter) + usize::from(backdrop);
            }
        }
        n.min(og_draw::paint::GROUP_LAYERS)
    }

    /// Whether any visible arena descendant of `e` is world-anchored (and
    /// thus resets clip to `screen` rather than inheriting `e`'s clip).
    fn has_anchored_descendant(&self, e: usize) -> bool {
        for &c in &self.els[e].children {
            let ch = &self.els[c as usize];
            if ch.arena_parent != e as u32
                || ch.dead
                || ch.hidden != 0
                || ch.record.hidden
                || ch.record.layout.display() == taffy::Display::None
            {
                continue;
            }
            if ch.anchor.is_some() || self.has_anchored_descendant(c as usize) {
                return true;
            }
        }
        false
    }

    /// Whether `e` and every visible arena descendant inside its group lie
    /// wholly outside `clip` (so opening a group layer would paint nothing).
    fn subtree_outside_clip(
        &self,
        e: usize,
        x: f32,
        y: f32,
        xf: u32,
        clip: [f32; 4],
        reach: f32,
    ) -> bool {
        if clip[0] >= clip[2] || clip[1] >= clip[3] {
            return true;
        }
        let el = &self.els[e];
        let r = &el.record;
        let s = self.motion.skin(el.node, &r.skin);
        let b = self.arena.box_of(el.node);
        let mut pad = reach + 1.0 + s.outline.width.max(0.0) + s.outline.offset.max(0.0);
        for sh in s.shadows[..usize::from(s.shadow_count)]
            .iter()
            .chain(r.extra_shadows.iter().map(|(sh, _)| sh))
            .filter(|sh| !sh.inset)
        {
            let off = sh.offset[0].abs().max(sh.offset[1].abs());
            pad = pad.max(reach + off + sh.spread.max(0.0) + 1.5 * sh.blur + 1.0);
        }
        let mut own = [x - pad, y - pad, x + b.w + pad, y + b.h + pad];
        if let Some(leaf) = el.leaf
            && let Some((_, run)) = self.arena.text_run(leaf).as_ref()
        {
            let lb = self.arena.box_of(leaf);
            let m = reach + run.size + el.eff.text_stroke.width.max(0.0) + 4.0;
            own = [
                own[0].min(x + lb.x - m),
                own[1].min(y + lb.y - m),
                own[2].max(x + lb.x + lb.w + m),
                own[3].max(y + lb.y + lb.h + m),
            ];
        }
        if !outside(own, &self.drawn.transforms, xf, clip) {
            return false;
        }
        let o = taffy::CoreStyle::overflow(&r.layout);
        let s_axes = self.scroll_axes(e as u32);
        let clips_both = (s_axes[0] || o.x != taffy::Overflow::Visible)
            && (s_axes[1] || o.y != taffy::Overflow::Visible);
        if clips_both {
            return !self.has_anchored_descendant(e);
        }
        for &c in &el.children {
            let ch = &self.els[c as usize];
            if ch.arena_parent != e as u32
                || ch.dead
                || ch.hidden != 0
                || ch.record.hidden
                || ch.record.layout.display() == taffy::Display::None
            {
                continue;
            }
            if ch.anchor.is_some() || ch.inline != NONE {
                return false;
            }
            let cs = self.motion.skin(ch.node, &ch.record.skin);
            if cs.opacity <= 0.0 {
                continue;
            }
            if !self.own_transform(c, cs).is_identity() {
                return false;
            }
            let cb = self.arena.box_of(ch.node);
            let [sx, sy] = self.moved_by(c);
            let [cx, cy] = self.sticky_at(c, [x - sx + cb.x, y - sy + cb.y], [cb.w, cb.h]);
            let cr = reach.max(reach_of(ch.record.effects()));
            if !self.subtree_outside_clip(c as usize, cx, cy, xf, clip, cr) {
                return false;
            }
        }
        true
    }

    pub(super) fn repaint(&mut self, fonts: &mut Collection, atlas: &mut Atlas, icons: &IconAtlas) {
        let (vw, vh) = self.size;
        let screen = [0.0, 0.0, vw, vh];
        self.follow_caret();
        self.unfinished = false;
        let p = &mut self.drawn;
        p.clear();
        (p.width, p.height) = (vw, vh);
        self.plots.clear();
        let scale = self.scale;
        self.order();
        self.stacking.begin(&self.els, &self.order, &self.motion);
        self.abs.clear();
        self.abs.resize(self.els.len(), (0.0, 0.0, false, [0.0; 4]));
        const ALL: [f32; 4] = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
        self.cuts.clear();
        self.cuts.resize(self.els.len(), ALL);
        self.rounds.clear();
        self.rounds.resize(self.els.len(), 0);
        self.shown.clear();
        let top = self.top();
        // NaN: not reached yet this frame.
        let unseen = Shown {
            alpha: f32::NAN,
            ..top
        };
        self.shown.resize(self.els.len(), unseen);
        self.placed.clear();
        self.placed.resize(self.els.len(), Placed::default());
        self.xfs.resize(self.els.len(), 0);
        self.masks.clear();
        self.masks.resize(self.els.len(), 0);
        self.filters.clear();
        self.filters.resize(self.els.len(), 0);
        self.blends.clear();
        self.blends.resize(self.els.len(), 0);
        // The nodes painting for the first time with a `sound` to play.
        let mut sounding: Vec<u32> = Vec::new();
        // The groups open while their subtrees paint, innermost last, and
        // the layers the paint may still draw.
        let mut open: Vec<Open> = Vec::new();
        // Deferred post-children `FrameLayer::Over` bezels, innermost last,
        // flushed strictly before enclosing `open` groups close.
        let mut over_frames: Vec<OverFrame> = Vec::new();
        // Zero-alloc stack of active `bg-clip-text` owners `(el_idx, grad_idx_plus_1, avg_rgb)`
        // so child `#text` nodes (`Kind::Label`) inherit their parent `<Text>`'s clipped gradient.
        let mut text_grads: [(u32, u32, [f32; 3]); 8] = [(0, 0, [0.0; 3]); 8];
        let mut text_grad_len: usize = 0;
        // The boxes of what the last filter group listed holds, each a
        // group it merged (`close_group`).
        let mut members: Vec<[f32; 4]> = Vec::new();
        self.has_char_fx = false;
        let mut room = Room {
            layers: 0,
            area: 0.0,
            limit: og_draw::paint::GROUP_SCREENS * vw * vh,
            asked: self.asked_layers(),
        };
        for k in 0..self.order.len() {
            let e = self.order[k] as usize;
            // What it is not under is painted: flush deferred Over bezels and
            // close enclosing groups in strict inner-to-outer LIFO order so an
            // element's Over bezel always stays inside its own PaintGroup.
            loop {
                let flush_over = over_frames.last().is_some_and(|f| {
                    !descends(&self.els, e as u32, f.e)
                        || escapes_over_frame(&self.els, e as u32, f.e)
                });
                let close_open = open
                    .last()
                    .is_some_and(|o| !descends(&self.els, e as u32, o.e));
                match (flush_over, close_open) {
                    (false, false) => break,
                    (true, false) => {
                        let f = over_frames.pop().expect("over_frames");
                        flush_over_frame(&mut self.drawn, &mut self.stacking, &f);
                    }
                    (false, true) => {
                        let o = open.pop().expect("open");
                        if close_group(
                            &mut self.drawn,
                            &o,
                            screen,
                            (!self.stacking.reorders()).then_some(&mut members),
                        ) {
                            room.refund();
                        }
                    }
                    (true, true) => {
                        let fe = over_frames.last().expect("over_frames").e;
                        let oe = open.last().expect("open").e;
                        if fe == oe || descends(&self.els, fe, oe) {
                            let f = over_frames.pop().expect("over_frames");
                            flush_over_frame(&mut self.drawn, &mut self.stacking, &f);
                        } else {
                            let o = open.pop().expect("open");
                            if close_group(
                                &mut self.drawn,
                                &o,
                                screen,
                                (!self.stacking.reorders()).then_some(&mut members),
                            ) {
                                room.refund();
                            }
                        }
                    }
                }
            }
            while text_grad_len > 0
                && !descends(&self.els, e as u32, text_grads[text_grad_len - 1].0)
            {
                text_grad_len -= 1;
            }
            let el = &self.els[e];
            // What motion shows: the box a layout transition slides, the
            // skin a transition or keyframes move.
            let b = self.arena.box_of(el.node);
            let (px, py, pv, pclip) = if let Some(a) = el.anchored() {
                // Local coordinates for all anchored elements: 2D anchors sit at
                // `(0, 0)` and carry `a.at` in their `Paint::transforms` slot (so
                // camera panning updates transforms in `retable()` without
                // regenerating any quads); 3D diegetic world panels center at
                // `(0, 0)` so `W(0, 0) > 0` holds at every tilt.
                let pv = el.arena_parent == NONE || self.abs[el.arena_parent as usize].2;
                let (ax, ay) = if a.plane.is_some() {
                    (-0.5 * b.w - b.x, -0.5 * b.h - b.y)
                } else {
                    (-b.x, -b.y)
                };
                (ax, ay, pv && a.shown, screen)
            } else if el.arena_parent == NONE {
                (0.0, 0.0, true, screen)
            } else {
                // A scroller's children move by its scroll.
                let [sx, sy] = self.moved_by(e as u32);
                let (px, py, pv, pclip) = self.abs[el.arena_parent as usize];
                (px - sx, py - sy, pv, pclip)
            };
            // `display: none` leaves a zero box at its parent's corner:
            // nothing of it or under it paints.
            let r = &el.record;
            let s = self.motion.skin(el.node, &r.skin);
            let from = self.inherited(e, top);
            let shown = self.shown_of(e, &from);
            self.shown[e] = shown;
            let Shown {
                alpha,
                ink: own_ink,
                text_shadows,
                text_stroke,
                text_outer_stroke,
                ..
            } = shown;
            // An icon, image, or inline `<View>` box in a paragraph is drawn
            // where its line put it, and not where a cut line dropped it.
            let at = match el.kind {
                Kind::Icon | Kind::Image | Kind::Box if el.inline != NONE => {
                    Some(self.inline_box(e as u32))
                }
                Kind::Text if el.inline != NONE && !el.ruby.is_empty() => {
                    Some(self.ruby_at(e as u32))
                }
                _ => None,
            };
            // It shows but for its opacity; a run in a paragraph is drawn
            // by the paragraph.
            let reach = pv
                && !el.dead
                && el.hidden == 0
                && !r.hidden
                && r.layout.display() != taffy::Display::None
                && at.is_none_or(|a| a.is_some())
                && !(el.inline != NONE && el.kind == Kind::Label);
            let visible = reach && alpha > 0.0;
            let (x, y) = match at.flatten() {
                Some([ix, iy]) => (ix, iy),
                None => (px + b.x, py + b.y),
            };
            let [x, y] = self.sticky_at(e as u32, [x, y], [b.w, b.h]);
            let clip = pclip;
            let pcut = match el.arena_parent {
                _ if el.anchor.is_some() => ALL,
                NONE => ALL,
                p => self.cuts[p as usize],
            };
            // What overflows a box that does not show it is cut to it per axis:
            // `overflow-x-hidden` clips only X and leaves Y unclipped, and vice versa.
            // A single-line `truncate` + `text-trim` box aligns its bottom edge to
            // the alphabetic baseline; clipping Y there slices off descenders (`g`/`y`/`p`).
            let o = taffy::CoreStyle::overflow(&r.layout);
            let s_axes = self.scroll_axes(e as u32);
            let trim_nowrap = el.eff.text.trim && el.eff.text.nowrap && el.eff.text.overflow != 0;
            let cut_x = s_axes[0] || o.x != taffy::Overflow::Visible;
            let cut_y = s_axes[1] || (o.y != taffy::Overflow::Visible && !trim_nowrap);
            let cuts = cut_x || cut_y;
            // CSS clips overflow at the padding box: what scrolls or runs
            // over never covers the box's own border (or a frame's `fill_inset`).
            let im = match &el.image {
                Some(props) => props.over(&s.image, self.textures.as_ref()),
                None => s.image,
            };
            let image = og_draw::TextureHandle::from_slot(im.texture);
            let pre_fi = scaled_fill_inset(&im, image.is_some(), b.w, b.h);
            let [bt, br, bb, bl] = [
                s.border[0].max(pre_fi[0]),
                s.border[1].max(pre_fi[1]),
                s.border[2].max(pre_fi[2]),
                s.border[3].max(pre_fi[3]),
            ];
            let cut_to = |c: [f32; 4], [x0, y0, x1, y1]: [f32; 4]| {
                [c[0].max(x0), c[1].max(y0), c[2].min(x1), c[3].min(y1)]
            };
            let padding = [x + bl, y + bt, x + b.w - br, y + b.h - bb];
            let axis_box = [
                if cut_x { padding[0] } else { f32::MIN },
                if cut_y { padding[1] } else { f32::MIN },
                if cut_x { padding[2] } else { f32::MAX },
                if cut_y { padding[3] } else { f32::MAX },
            ];
            let inner = if cuts { cut_to(clip, axis_box) } else { clip };
            self.abs[e] = (x, y, visible, inner);
            self.cuts[e] = if cuts { cut_to(pcut, axis_box) } else { pcut };
            // Portaled (`arena_parent == NONE`) and anchored overlays reset all
            // inherited clip/transform/mask/filter/blend state cleanly.
            let detached = el.arena_parent == NONE || el.anchor.is_some();
            let mut pround = if detached {
                0
            } else {
                self.rounds[el.arena_parent as usize]
            };
            let pxf = if detached {
                0
            } else {
                self.xfs[el.arena_parent as usize]
            };
            self.xfs[e] = pxf;
            self.masks[e] = if detached {
                0
            } else {
                self.masks[el.arena_parent as usize]
            };
            self.filters[e] = if detached {
                0
            } else {
                self.filters[el.arena_parent as usize]
            };
            self.blends[e] = if s.blend != 0 {
                s.blend
            } else if detached {
                0
            } else {
                self.blends[el.arena_parent as usize]
            };
            self.placed[e].reach = reach;
            if !visible {
                continue;
            }
            if !self.input.per[e].cue.is_empty() {
                sounding.push(e as u32);
            }
            // Its opacity's entry: what it inherits when it fades no more
            // than that, else one of its own (none at 1).
            let whole = self.whole(e, s);
            let owned = !(whole && from.slot != NONE) && alpha != 1.0;
            let outer_slot = match (owned, whole && from.slot != NONE) {
                (true, _) => {
                    self.drawn.alphas.push(alpha);
                    self.drawn.alphas.len() as u32 - 1
                }
                (false, true) => from.slot,
                (false, false) => 0,
            };
            let t = self.own_transform(e as u32, s);
            let parent_persp = if !detached {
                let p_el = &self.els[el.arena_parent as usize];
                let d = p_el.record.perspective;
                if d > 0.0 {
                    let pb = self.arena.box_of(p_el.node);
                    let (pax, pay, _, _) = self.abs[el.arena_parent as usize];
                    Some((d, [pax + 0.5 * pb.w, pay + 0.5 * pb.h]))
                } else {
                    None
                }
            } else {
                None
            };
            let persp = parent_persp.or_else(|| {
                (r.perspective > 0.0
                    && t.perspective == 0.0
                    && (t.rotate_x != 0.0 || t.rotate_y != 0.0 || t.translate_z != 0.0))
                    .then_some((r.perspective, [x + 0.5 * b.w, y + 0.5 * b.h]))
            });
            let anchor_base = el.anchored().map(|a| {
                a.plane
                    .map_or([1.0, 0.0, 0.0, 1.0, a.at[0], a.at[1], 0.0, 0.0], |pl| {
                        pl.homography
                    })
            });
            let xf = if let Some(base) = anchor_base {
                if self.drawn.transforms.is_empty() {
                    self.drawn.transforms.push(og_draw::paint::IDENTITY);
                }
                let m = compose(&base, &t, [x, y, b.w, b.h], scale, persp);
                self.drawn.transforms.push(m);
                self.drawn.transforms.len() as u32 - 1
            } else {
                transformed(
                    &mut self.drawn,
                    pxf,
                    &t,
                    [x, y, b.w, b.h],
                    scale,
                    el.has_direct_xf,
                    persp,
                )
            };
            self.xfs[e] = xf;
            if r.backface_hidden && xf != 0 {
                let m = self.drawn.transforms[xf as usize];
                let det = (m[0] * m[3] - m[1] * m[2])
                    + m[6] * (m[2] * m[5] - m[3] * m[4])
                    + m[7] * (m[1] * m[4] - m[0] * m[5]);
                let w_center = m[6] * (x + 0.5 * b.w) + m[7] * (y + 0.5 * b.h) + 1.0;
                if w_center <= 0.0 || det <= 0.0 {
                    self.abs[e].2 = false;
                    self.shown[e].out = true;
                    let qn = self.drawn.quads.len();
                    self.stacking.painted(e, qn..qn);
                    continue;
                }
            }
            // Radial wipe shared across solid fills, gradients, borders (arc gauges),
            // shadows, groups, and images.
            let wipe = [
                if im.wipe < 1.0 { 1.0 - im.wipe } else { 0.0 },
                im.wipe_start,
                f32::from(u8::from(im.wipe_ccw)),
                0.0,
            ];
            let wipe_round_flag = if im.wipe_round && wipe[0] > 0.0 {
                og_draw::paint::BORDER_WIPE_ROUND
            } else {
                0
            };
            let hole = self.hole(e as u32);
            // Its `blur-*`, `drop-shadow-*`, custom material, programmable blend
            // (`overlay`/`soft-light`/`color-dodge`), multi-child opacity, or
            // faded text with multi-layer shadows/stroke draw through an
            // offscreen layer. A node with `opacity < 1.0` and no overlapping
            // layers draws its quads at its opacity, which draws the same. The
            // asked-for layers come first (`GROUP_LAYERS` / `GROUP_SCREENS`); a
            // faded subtree takes a layer they leave, whatever its size.
            let material = el.material.as_ref().map(|b| b.1).or(r.material);
            let prog_blend = s.blend == og_draw::paint::PaintBlend::Multiply as u8
                || og_draw::paint::PaintBlend::is_programmable(s.blend);
            let has_visible_children = el.children.iter().any(|&c| {
                let ch = &self.els[c as usize];
                !ch.dead
                    && ch.hidden == 0
                    && !ch.record.hidden
                    && ch.record.layout.display() != taffy::Display::None
                    && !(ch.inline != NONE && ch.kind == Kind::Label)
            });
            let hard_group =
                r.effect_count > 0 || r.texture_mask.is_some() || material.is_some() || prog_blend;
            fn has_backdrop_descendant(els: &[El], root: usize) -> bool {
                for &c in &els[root].children {
                    let ch = &els[c as usize];
                    if ch.dead
                        || ch.hidden != 0
                        || ch.record.hidden
                        || ch.record.layout.display() == taffy::Display::None
                    {
                        continue;
                    }
                    if ch.record.skin.backdrop_blur > 0.0
                        || ch.record.backdrop_filter.is_some()
                        || has_backdrop_descendant(els, c as usize)
                    {
                        return true;
                    }
                }
                false
            }
            let layered_text = el.leaf.is_some()
                && !el.text.is_empty()
                && (text_shadows
                    .each()
                    .filter(|(l, _)| l.color[3] > 0.0)
                    .count()
                    > 1
                    || (text_stroke.width > 0.0 && text_stroke.color[3] > 0.0)
                    || (text_outer_stroke.width > 0.0 && text_outer_stroke.color[3] > 0.0));
            let subtree_opacity_group = !hard_group
                && s.opacity < 1.0
                && has_visible_children
                && !has_backdrop_descendant(&self.els, e);
            let text_opacity_group = !hard_group
                && !subtree_opacity_group
                && outer_slot != 0
                && layered_text
                && !has_backdrop_descendant(&self.els, e);
            let opacity_group = subtree_opacity_group || text_opacity_group;
            let group_clipped = (hard_group || opacity_group)
                && self.subtree_outside_clip(e, x, y, xf, clip, reach_of(r.effects()));
            let group_area = reached([x, y, b.w, b.h], r.effects(), screen);
            let group = if group_clipped {
                if hard_group {
                    room.skip();
                }
                false
            } else if hard_group {
                room.take(group_area)
            } else if opacity_group {
                room.fade()
            } else {
                false
            };
            let wants_backdrop = s.backdrop_blur > 0.0 || r.backdrop_filter.is_some();
            let backdrop_empty = b.w <= 0.0 || b.h <= 0.0;
            let backdrop_clipped = wants_backdrop
                && (backdrop_empty
                    || outside([x, y, x + b.w, y + b.h], &self.drawn.transforms, xf, clip));
            let has_backdrop = if !wants_backdrop {
                false
            } else if backdrop_clipped {
                if !backdrop_empty {
                    room.skip();
                }
                false
            } else {
                room.take(b.w * b.h)
            };
            // Each layer the budget refuses is reported, once a node.
            let refused = if hard_group && !group && !group_clipped {
                Some("its subtree material, blur and drop shadows")
            } else if subtree_opacity_group && !group && !group_clipped {
                Some(
                    "its subtree faded as one (each child fades on its own, overlaps showing through)",
                )
            } else if wants_backdrop && !has_backdrop && !backdrop_clipped {
                Some("its backdrop filter")
            } else {
                None
            };
            if let Some(what) = refused
                && !self.warned_layers.contains(&el.node)
            {
                self.warned_layers.push(el.node);
                let name = &self.input.per[e].name;
                self.warnings.push(format!(
                    "node {}{}{} draws without {what}: the frame's other filters, materials and backdrops already take {} layers or {} screens of them",
                    el.node,
                    if name.is_empty() { "" } else { " " },
                    name,
                    og_draw::paint::GROUP_LAYERS,
                    og_draw::paint::GROUP_SCREENS,
                ));
            }
            // Its group's composite takes its opacity, its mask and its
            // ancestors' colour filters (CSS's order: the filter, then the
            // mask, then opacity); inside the layer it and its subtree
            // draw as they are, their own colour filters first.
            let slot = if group {
                self.shown[e].alpha = 1.0;
                0
            } else {
                outer_slot
            };
            self.shown[e].slot = slot;
            // Its colours are drawn as they are: its opacity is its entry
            // of `alphas` (`slot`; its composite's and its backdrop's
            // `outer_slot`), which every quad it draws names.
            // A selected text's selection, and a paragraph's members' inks
            // and decorations, by ink ([`para`]).
            let selected = self.selected_in(e as u32);
            let span_looks: Vec<(Rgba, Decoration, u8)> =
                el.para.as_ref().map_or(Vec::new(), |para| {
                    para.members
                        .iter()
                        .map(|&m| {
                            let fx = self.effective_char_fx(m);
                            let m = &self.els[m as usize];
                            (m.eff.ink, m.eff.decoration, fx)
                        })
                        .collect()
                });
            let leaf_reveal = self.effective_reveal(e as u32);
            let leaf_char_fx = self.effective_char_fx(e as u32);
            // Compute dynamic scroll-fade mask parameters before mutably borrowing `self.drawn`.
            let scroll_fade = if r.mask.is_none() && r.mask_scroll != 0 {
                let ext = self.extent(e as u32);
                let off = self.scroll_of(e as u32);
                if (r.mask_scroll & 1) != 0 {
                    let (fs, fe) = if s_axes[1] {
                        if ext[1] > 1.0 {
                            (off[1] > 1.0, off[1] < ext[1] - 1.0)
                        } else {
                            (false, false)
                        }
                    } else {
                        (true, true)
                    };
                    (fs || fe).then_some((
                        std::f32::consts::PI,
                        (28.0 / b.h.max(1.0)).clamp(0.0, 0.22),
                        fs,
                        fe,
                    ))
                } else {
                    let (fs, fe) = if s_axes[0] {
                        if ext[0] > 1.0 {
                            (off[0].abs() > 1.0, off[0].abs() < ext[0] - 1.0)
                        } else {
                            (false, false)
                        }
                    } else {
                        (true, true)
                    };
                    (fs || fe).then_some((
                        std::f32::consts::FRAC_PI_2,
                        (28.0 / b.w.max(1.0)).clamp(0.0, 0.22),
                        fs,
                        fe,
                    ))
                }
            } else {
                None
            };
            let p = &mut self.drawn;
            let start = p.quads.len();
            // Its own mask (or dynamic `mask-scroll-y/x`) replaces an ancestor's over its subtree.
            let mut own_mask = false;
            if let Some(g) = &r.mask {
                let area = [x, y, b.w, b.h];
                let gi = p.shaped_gradient(paint_gradient(g, area), g.stops_in(own_ink));
                self.masks[e] = gi + 1;
                own_mask = true;
            } else if let Some((angle, band, fade_start, fade_end)) = scroll_fade {
                let area = [x, y, b.w, b.h];
                let mut stops = [(0.0f32, [1.0f32; 4]); 4];
                let mut n = 0usize;
                if fade_start {
                    stops[n] = (0.0, [1.0, 1.0, 1.0, 0.0]);
                    n += 1;
                    stops[n] = (band, [1.0, 1.0, 1.0, 1.0]);
                    n += 1;
                } else {
                    stops[n] = (0.0, [1.0, 1.0, 1.0, 1.0]);
                    n += 1;
                }
                if fade_end {
                    stops[n] = (1.0 - band, [1.0, 1.0, 1.0, 1.0]);
                    n += 1;
                    stops[n] = (1.0, [1.0, 1.0, 1.0, 0.0]);
                    n += 1;
                } else {
                    stops[n] = (1.0, [1.0, 1.0, 1.0, 1.0]);
                    n += 1;
                }
                let gi = p.shaped_gradient(
                    og_draw::paint::PaintGradient {
                        angle,
                        first: 0,
                        count: 0,
                        shape: og_draw::paint::GRADIENT_LINEAR,
                        center: [0.0; 2],
                        radii: [0.0; 2],
                        area,
                        xf: 0,
                    },
                    stops[..n].iter().copied(),
                );
                self.masks[e] = gi + 1;
                own_mask = true;
            }
            let (outer_mask, outer_filter, outer_blend) =
                (self.masks[e], self.filters[e], self.blends[e]);
            if group {
                (self.masks[e], self.filters[e], self.blends[e]) = (0, 0, 0);
            }
            // Its own filters, then its ancestors' over them (CSS's filter
            // on each of the nested groups).
            if let Some(own) = &r.filter {
                let m = match self.filters[e] {
                    0 => *own,
                    k => og_draw::paint::color_then(own, &p.filters[k as usize - 1]),
                };
                p.filters.push(m);
                self.filters[e] = p.filters.len() as u32;
            }
            // Under a transform that only moves it (or none), its box's
            // edges lie on device pixels: each edge rounded in its own
            // space, which such a transform moves by whole device pixels
            // (`transformed`), so two boxes that share an edge share its
            // pixel line, its fill, border, shadows, clip and text move by
            // whole pixels together, and a move changes its transform and
            // nothing it drew. Under any other its box is as laid out.
            let shift = moves_only(p, xf);
            let px = |v: f32| (v * scale).round() / scale;
            let px_width = |w: f32| {
                if w > 0.0 {
                    (w * scale).round().max(1.0) / scale
                } else {
                    0.0
                }
            };
            let [gx0, gy0, gx1, gy1] = match shift {
                Some(_) => [px(x), px(y), px(x + b.w), px(y + b.h)],
                None => [x, y, x + b.w, y + b.h],
            };
            let border = match shift {
                Some(_) => s.border.map(px_width),
                None => s.border,
            };
            let rect = [gx0, gy0, gx1 - gx0, gy1 - gy0];
            let fill_inset = scaled_fill_inset(&im, image.is_some(), rect[2], rect[3]);
            let fill_rect = [
                rect[0] + fill_inset[3],
                rect[1] + fill_inset[0],
                (rect[2] - fill_inset[1] - fill_inset[3]).max(0.0),
                (rect[3] - fill_inset[0] - fill_inset[2]).max(0.0),
            ];
            let [bt, br, bb, bl] = [
                border[0].max(fill_inset[0]),
                border[1].max(fill_inset[1]),
                border[2].max(fill_inset[2]),
                border[3].max(fill_inset[3]),
            ];
            let padding = [gx0 + bl, gy0 + bt, gx1 - br, gy1 - bb];
            if xf == 0 && cuts {
                let axis_box = [
                    if cut_x { padding[0] } else { f32::MIN },
                    if cut_y { padding[1] } else { f32::MIN },
                    if cut_x { padding[2] } else { f32::MAX },
                    if cut_y { padding[3] } else { f32::MAX },
                ];
                self.abs[e].3 = cut_to(clip, axis_box);
                self.cuts[e] = cut_to(pcut, axis_box);
            }
            if own_mask {
                p.gradients[outer_mask as usize - 1].xf = xf;
            }
            let corner = s.corner_shape;
            let cshape = corner & 0xf;
            let effective_r = if (2..=5).contains(&cshape) && s.radius.iter().all(|&v| v <= 0.0) {
                let d = if cshape == 5 { 4.0 } else { 8.0 };
                [d; 4]
            } else {
                s.radius
            };
            let surface = s.surface
                | if self.shown[e].pixelated {
                    og_draw::paint::SURFACE_PIXELATED
                } else {
                    0
                };
            if let Some(a) = el.anchored()
                && matches!(
                    a.occlusion,
                    super::Occlusion::Depth | super::Occlusion::DepthFade
                )
                && let Some(inv_z) = a.depth_inv_z
            {
                let occluded_alpha = if a.occlusion == super::Occlusion::DepthFade {
                    super::anchors::OCCLUDED_ALPHA
                } else {
                    0.0
                };
                p.rounds.push(og_draw::paint::PaintRound {
                    rect: [inv_z[0], inv_z[1], inv_z[2], 0.03],
                    radius: [occluded_alpha, 0.06, 0.0, 0.0],
                    xf: 0,
                    invert: og_draw::paint::ROUND_DEPTH,
                    parent: pround,
                    corner: 0,
                });
                pround = p.rounds.len() as u32;
            }
            self.rounds[e] = pround;
            let clip_poly = og_draw::paint::is_clip_shape(corner);
            if cuts || clip_poly {
                let outer = radii(effective_r, b.w, b.h);
                let inner = [
                    outer[0] - bt.max(bl),
                    outer[1] - bt.max(br),
                    outer[2] - bb.max(br),
                    outer[3] - bb.max(bl),
                ]
                .map(|k| k.max(0.0));
                let has_radius = cut_x && cut_y && inner.iter().any(|&k| k > 0.0);
                let rotated = cuts && xf != 0 && {
                    let [_, mb, mc, _, _, _, mg, mh] = p.transforms[xf as usize];
                    mb.abs() > 1e-5 || mc.abs() > 1e-5 || mg.abs() > 1e-7 || mh.abs() > 1e-7
                };
                if clip_poly || has_radius || rotated {
                    let big = 1.0e5;
                    let clip_rect = if clip_poly {
                        padding
                    } else {
                        [
                            if cut_x { padding[0] } else { gx0 - big },
                            if cut_y { padding[1] } else { gy0 - big },
                            if cut_x { padding[2] } else { gx1 + big },
                            if cut_y { padding[3] } else { gy1 + big },
                        ]
                    };
                    p.rounds.push(og_draw::paint::PaintRound {
                        rect: clip_rect,
                        radius: if clip_poly || has_radius {
                            inner
                        } else {
                            [0.0; 4]
                        },
                        xf,
                        invert: 0,
                        parent: pround,
                        corner: if clip_poly || has_radius {
                            u32::from(corner)
                        } else {
                            0
                        },
                    });
                    self.rounds[e] = p.rounds.len() as u32;
                }
            }
            // The clip it sets for what it holds is drawn through its
            // transform (an ancestor's or its own): per-axis aware so
            // single-axis overflow never clips the orthogonal axis.
            if xf != 0 && cuts {
                let m = p.transforms[xf as usize];
                let [ma, mb, mc, md, me, mf, mg, mh] = m;
                let rotated =
                    mb.abs() > 1e-5 || mc.abs() > 1e-5 || mg.abs() > 1e-7 || mh.abs() > 1e-7;
                if cut_x && cut_y {
                    if let Some(bound) = og_draw::paint::transform_bounds(&m, padding) {
                        self.abs[e].3 = cut_to(clip, bound);
                        self.cuts[e] = cut_to(pcut, bound);
                    }
                } else if !rotated {
                    let [x0, y0, x1, y1] = padding;
                    let sx0 = (ma * x0 + me).min(ma * x1 + me);
                    let sx1 = (ma * x0 + me).max(ma * x1 + me);
                    let sy0 = (md * y0 + mf).min(md * y1 + mf);
                    let sy1 = (md * y0 + mf).max(md * y1 + mf);
                    let bound = [
                        if cut_x { sx0 } else { f32::MIN },
                        if cut_y { sy0 } else { f32::MIN },
                        if cut_x { sx1 } else { f32::MAX },
                        if cut_y { sy1 } else { f32::MAX },
                    ];
                    self.abs[e].3 = cut_to(clip, bound);
                    self.cuts[e] = cut_to(pcut, bound);
                } else {
                    // Single-axis rotated clip is enforced exactly by the oriented `PaintRound`.
                    self.abs[e].3 = clip;
                    self.cuts[e] = pcut;
                }
            }
            let radius = radii(effective_r, rect[2], rect[3]);
            let fill_radius = radii(effective_r, fill_rect[2], fill_rect[3]);
            // Its backdrop filter: a filtered copy of what is under it,
            // drawn under its box, shaped as it is, when the frame's
            // offscreen layer budget took it (`room`).
            let mut backdrop = None;
            if has_backdrop {
                let first = p.effects.len() as u32;
                if s.backdrop_blur > 0.0 {
                    p.effects.push(PaintEffect::Blur(s.backdrop_blur));
                }
                if let Some(m) = &r.backdrop_filter {
                    p.filters.push(*m);
                    p.effects
                        .push(PaintEffect::Matrix(p.filters.len() as u32 - 1));
                }
                let at = p.quads.len() as u32;
                p.groups.push(PaintGroup {
                    quad: at,
                    end: at + 1,
                    first,
                    count: p.effects.len() as u32 - first,
                    xf,
                    backdrop: true,
                    material: None,
                });
                // Forward procedural surface shading (`surface-rim`, `surface-grain`, etc.)
                // onto transparent backdrop groups so frosted glass without an opaque fill
                // still receives edge highlights and film grain.
                let backdrop_surf =
                    if s.fill[3] <= 0.0 && s.gradient.is_none() && r.extra_gradients.is_empty() {
                        surface & 0x1ff
                    } else {
                        surface & og_draw::paint::SURFACE_PIXELATED
                    };
                p.quads.push(PaintQuad {
                    wipe,
                    blend: og_draw::paint::pack_quad_flags(0, corner, backdrop_surf),
                    alpha: outer_slot,
                    ..quad(
                        PaintKind::Group,
                        rect,
                        clip,
                        [1.0; 4],
                        radius,
                        [0.0; 4],
                        p.groups.len() as u32 - 1,
                        og_draw::paint::GROUP_SHAPED,
                    )
                });
                backdrop = Some(at as usize);
            }
            if group {
                let first = p.effects.len() as u32;
                p.effects
                    .extend(r.effects().iter().enumerate().map(|(k, &e)| match e {
                        PaintEffect::DropShadow {
                            offset,
                            sigma,
                            color,
                        } => PaintEffect::DropShadow {
                            offset,
                            sigma,
                            color: r.skin.resolve_current(
                                crate::record::Skin::CURRENT_EFFECT0 << k,
                                color,
                                own_ink,
                            ),
                        },
                        e => e,
                    }));
                if let Some((slot, uv)) = r.texture_mask
                    && let Some(texture) = og_draw::TextureHandle::from_slot(slot)
                {
                    p.effects.push(PaintEffect::TextureMask {
                        texture,
                        uv,
                        rect: [x, y, b.w, b.h],
                    });
                }
                open.push(Open {
                    e: e as u32,
                    quad: p.quads.len(),
                    first,
                    count: p.effects.len() as u32 - first,
                    xf,
                    material,
                    composite: PaintQuad {
                        mask: outer_mask,
                        filter: outer_filter,
                        round: pround,
                        blend: u32::from(outer_blend),
                        alpha: outer_slot,
                        ..quad(
                            PaintKind::Group,
                            [0.0; 4],
                            clip,
                            [1.0; 4],
                            [0.0; 4],
                            [0.0; 4],
                            0,
                            0,
                        )
                    },
                });
                // Written when its subtree has painted (`close_group`).
                p.quads.push(open.last().expect("pushed").composite);
            }
            let culls = !group
                && backdrop.is_none()
                && hole.is_none()
                && el.effect.is_none()
                && el.line.is_none()
                && el.path.is_none()
                && !self.input.per(e as u32).is_some_and(|f| f.input);
            // How far past its box it draws: its outer shadows, its outline
            // and a pixel of edge; its text's box grown by an em, its
            // outline and its shadows.
            let area = if culls {
                let mut out = 1.0 + s.outline.width.max(0.0) + s.outline.offset.max(0.0);
                let outer = s.shadows[..usize::from(s.shadow_count)]
                    .iter()
                    .chain(r.extra_shadows.iter().map(|(sh, _)| sh))
                    .filter(|sh| !sh.inset);
                for sh in outer {
                    let off = sh.offset[0].abs().max(sh.offset[1].abs());
                    out = out.max(off + sh.spread.max(0.0) + 1.5 * sh.blur + 1.0);
                }
                let mut area = [gx0 - out, gy0 - out, gx1 + out, gy1 + out];
                if let Some(leaf) = el.leaf
                    && let Some((_, run)) = self.arena.text_run(leaf).as_ref()
                {
                    let lb = self.arena.box_of(leaf);
                    let mut m =
                        run.size + text_stroke.width.max(0.0) + text_outer_stroke.width.max(0.0);
                    for (l, _) in text_shadows.each() {
                        let off = l.offset[0].abs().max(l.offset[1].abs());
                        m = m.max(run.size + off + l.blur);
                    }
                    area = [
                        area[0].min(x + lb.x - m),
                        area[1].min(y + lb.y - m),
                        area[2].max(x + lb.x + lb.w + m),
                        area[3].max(y + lb.y + lb.h + m),
                    ];
                }
                area
            } else {
                [0.0; 4]
            };
            let culled = culls && outside(area, &p.transforms, xf, clip);
            self.placed[e] = Placed {
                reach,
                shown: true,
                whole,
                owned,
                outer: outer_slot,
                group,
                faded: (s.opacity * el.direct_xf.opacity) < 1.0,
                plain: s.transform.is_identity(),
                own: !t.is_identity() || el.has_direct_xf || anchor_base.is_some(),
                xf,
                shift: shift.is_some() && !el.has_direct_xf && anchor_base.is_none(),
                rect: [x, y, b.w, b.h],
                persp,
                fixed: (xf != 0 && cuts) || !open.is_empty() || group_clipped || backdrop_clipped,
                culls,
                area,
                clip,
                culled,
            };
            // What it draws itself lies wholly outside its clip: none of
            // it is made. Its subtree is judged node by node (what
            // overflows it, a fixed or anchored one, may show), and a node
            // that opens a layer, draws a backdrop or a spotlight, or runs
            // particles or a line is always made.
            if culled {
                self.stacking.painted(e, start..start);
                continue;
            }
            let fill_color = s.resolve_current(crate::record::Skin::CURRENT_FILL, s.fill, own_ink);
            let border_color =
                s.resolve_current(crate::record::Skin::CURRENT_BORDER, s.border_color, own_ink);
            let border_side = s.resolve_current(
                crate::record::Skin::CURRENT_BORDER_SIDE,
                s.border_side,
                own_ink,
            );
            let outline_color = s.resolve_current(
                crate::record::Skin::CURRENT_OUTLINE,
                s.outline.color,
                own_ink,
            );
            let framed = image.is_some()
                && (im.slice != [0.0; 4] || im.mode != crate::pack::FrameMode::Nine);
            let shadow_rect = if fill_inset.iter().any(|&v| v > 0.0) {
                fill_rect
            } else {
                rect
            };
            let shadow_radius = if fill_inset.iter().any(|&v| v > 0.0) {
                fill_radius
            } else {
                radius
            };
            // Outer shadows under the box, the last listed lowest (unlimited capacity:
            // `extra_shadows` first in reverse, then the 4 motion-animated `s.shadows` in reverse).
            let corner_only = og_draw::paint::pack_quad_flags(
                0,
                corner,
                surface & og_draw::paint::SURFACE_PIXELATED,
            );
            let corner_surf = og_draw::paint::pack_quad_flags(0, corner, surface);
            let shadows = &s.shadows[..usize::from(s.shadow_count)];
            for &(sh, is_cur) in r.extra_shadows.iter().rev() {
                if sh.inset || !sh.shows() {
                    continue;
                }
                let col = if is_cur {
                    [own_ink[0], own_ink[1], own_ink[2], own_ink[3] * sh.color[3]]
                } else {
                    sh.color
                };
                if col[3] <= 0.0 {
                    continue;
                }
                let p4 = [sh.offset[0], sh.offset[1], sh.blur, sh.spread];
                p.quads.push(PaintQuad {
                    wipe,
                    blend: corner_only,
                    ..quad(
                        PaintKind::Shadow,
                        shadow_rect,
                        clip,
                        col,
                        shadow_radius,
                        p4,
                        0,
                        0,
                    )
                });
            }
            for (k, sh) in shadows.iter().enumerate().rev() {
                if sh.inset || !sh.shows() {
                    continue;
                }
                let col =
                    s.resolve_current(crate::record::Skin::CURRENT_SHADOW0 << k, sh.color, own_ink);
                if col[3] <= 0.0 {
                    continue;
                }
                let p4 = [sh.offset[0], sh.offset[1], sh.blur, sh.spread];
                p.quads.push(PaintQuad {
                    wipe,
                    blend: corner_only,
                    ..quad(
                        PaintKind::Shadow,
                        shadow_rect,
                        clip,
                        col,
                        shadow_radius,
                        p4,
                        0,
                        0,
                    )
                });
            }
            // A framed box's outline follows its frame, as a browser's
            // follows `border-radius`: the frame's silhouette in the
            // outline's colour, grown by its width (and a positive offset),
            // under the box. It is always outside, since the frame covers
            // what is inside.
            let o = &s.outline;
            // Under a move only, its widths are whole device pixels, as the
            // border's are.
            let (o_width, o_offset) = match shift {
                Some(_) => (px_width(o.width), px(o.offset)),
                None => (o.width, o.offset),
            };
            let grow = |out: f32| {
                [
                    rect[0] - out,
                    rect[1] - out,
                    rect[2] + 2.0 * out,
                    rect[3] + 2.0 * out,
                ]
            };
            if let Some(t) = image.filter(|_| framed && o.width > 0.0 && outline_color[3] > 0.0) {
                let grown = grow(o_width + o_offset.max(0.0));
                let width = if im.width == [0.0; 4] {
                    im.slice
                } else {
                    im.width
                };
                let h_sum = width[1] + width[3];
                let v_sum = width[0] + width[2];
                let fit_x = if h_sum > 0.0 {
                    (grown[2] / h_sum).min(1.0)
                } else {
                    1.0
                };
                let fit_y = if v_sum > 0.0 {
                    (grown[3] / v_sum).min(1.0)
                } else {
                    1.0
                };
                let fit = fit_x.min(fit_y).max(0.0);
                p.quads.push(PaintQuad {
                    uv: im.uv,
                    ..quad(
                        PaintKind::Image,
                        grown,
                        clip,
                        outline_color,
                        width.map(|w| w * fit),
                        im.slice,
                        t.to_bits(),
                        og_draw::paint::IMAGE_FILL | og_draw::paint::IMAGE_MASK,
                    )
                });
            }
            // `bg-clip-text`: clip background gradient to text glyphs (including child `#text` nodes)
            // instead of painting a box.
            let has_bg_grad = s.gradient.is_some() || !r.extra_gradients.is_empty();
            let own_text_grad = if r.bg_clip_text && has_bg_grad {
                s.gradient.as_ref().or(r.extra_gradients.first()).map(|g| {
                    let mut pg = paint_gradient(g, rect);
                    pg.xf = xf;
                    let mut avg = [0.0f32; 3];
                    let mut n = 0.0f32;
                    for (_, col) in g.stops_in(own_ink) {
                        avg[0] += col[0];
                        avg[1] += col[1];
                        avg[2] += col[2];
                        n += 1.0;
                    }
                    if n > 0.0 {
                        avg = avg.map(|v| v / n);
                    }
                    let gi = p.shaped_gradient(pg, g.stops_in(own_ink)) + 1;
                    if text_grad_len < text_grads.len() {
                        text_grads[text_grad_len] = (e as u32, gi, avg);
                        text_grad_len += 1;
                    }
                    (gi, avg)
                })
            } else {
                None
            };
            let text_grad = own_text_grad.or_else(|| {
                (text_grad_len > 0).then(|| {
                    (
                        text_grads[text_grad_len - 1].1,
                        text_grads[text_grad_len - 1].2,
                    )
                })
            });
            // Theme-aware tint for procedural surface marks (`surface-filigree`,
            // `surface-brackets`, `surface-ticks`), derived from the box's border colour
            // or border gradient when present.
            let mark_tint = if surface & og_draw::paint::SURFACE_MARKS != 0 {
                if let Some(bg) = &r.border_gradient {
                    let mut sum = [0.0f32; 4];
                    let mut n = 0.0f32;
                    for (_, col) in bg.stops_in(own_ink) {
                        if col[3] > 0.0 {
                            sum[0] += col[0];
                            sum[1] += col[1];
                            sum[2] += col[2];
                            sum[3] += col[3];
                            n += 1.0;
                        }
                    }
                    if n > 0.0 {
                        sum.map(|v| v / n)
                    } else {
                        [0.0; 4]
                    }
                } else if border_color[3] > 0.0 {
                    border_color
                } else if border_side[3] > 0.0 {
                    border_side
                } else {
                    [0.0; 4]
                }
            } else {
                [0.0; 4]
            };
            // When an opaque uniform border covers a curved/shaped edge (>= 1 device px),
            // inset the background fill by 0.45 device px on bordered edges so the fill
            // cannot bleed out through the border's 50%-coverage outer AA fringe.
            let has_border =
                s.border.iter().any(|&w| w > 0.0) && fill_rect[2] > 0.0 && fill_rect[3] > 0.0;
            let opaque_border = has_border
                && r.border_gradient.is_none()
                && !s.border_distinct
                && border_color[3] >= 0.99
                && (fill_radius.iter().any(|&v| v > 0.0) || cshape >= 2);
            let (bg_rect, bg_radius) = if opaque_border {
                let inv_s = 1.0 / scale.max(1.0);
                let half_px = 0.45 * inv_s;
                let it = if border[0] >= inv_s { half_px } else { 0.0 };
                let ir = if border[1] >= inv_s { half_px } else { 0.0 };
                let ib = if border[2] >= inv_s { half_px } else { 0.0 };
                let il = if border[3] >= inv_s { half_px } else { 0.0 };
                let r_box = [
                    fill_rect[0] + il,
                    fill_rect[1] + it,
                    (fill_rect[2] - il - ir).max(0.0),
                    (fill_rect[3] - it - ib).max(0.0),
                ];
                let r_rad = if (3..=5).contains(&cshape) {
                    fill_radius
                } else {
                    let shrink = if cshape == 2 { 0.58578644 } else { 1.0 };
                    [
                        (fill_radius[0] - it.max(il) * shrink).max(0.0),
                        (fill_radius[1] - it.max(ir) * shrink).max(0.0),
                        (fill_radius[2] - ib.max(ir) * shrink).max(0.0),
                        (fill_radius[3] - ib.max(il) * shrink).max(0.0),
                    ]
                };
                (r_box, r_rad)
            } else {
                (fill_rect, fill_radius)
            };
            // A fill-tinted image takes the fill's colour in its place.
            let fill_tints = image.is_some() && im.tint == crate::record::Tint::Fill;
            if let Some(([hx, hy, hw, hh], hr)) = hole.filter(|_| fill_color[3] > 0.0) {
                // A spotlight's ground covers the surface but its hole,
                // the lit node's border box rounded as it is: one quad
                // cut by the hole's round, inverted.
                p.rounds.push(og_draw::paint::PaintRound {
                    rect: [hx, hy, hx + hw, hy + hh],
                    radius: hr,
                    xf: 0,
                    invert: 1,
                    parent: pround,
                    corner: 0,
                });
                p.quads.push(PaintQuad {
                    round: p.rounds.len() as u32,
                    ..quad(
                        PaintKind::Solid,
                        screen,
                        screen,
                        fill_color,
                        [0.0; 4],
                        [0.0; 4],
                        0,
                        0,
                    )
                });
            } else if own_text_grad.is_none()
                && fill_color[3] > 0.0
                && !fill_tints
                && bg_rect[2] > 0.0
                && bg_rect[3] > 0.0
            {
                p.quads.push(PaintQuad {
                    uv: if has_bg_grad { [0.0; 4] } else { mark_tint },
                    wipe,
                    blend: if has_bg_grad {
                        corner_only
                    } else {
                        corner_surf
                    },
                    ..quad(
                        PaintKind::Solid,
                        bg_rect,
                        clip,
                        fill_color,
                        bg_radius,
                        [0.0; 4],
                        0,
                        0,
                    )
                });
            }
            if own_text_grad.is_none() && bg_rect[2] > 0.0 && bg_rect[3] > 0.0 {
                // Stacked background gradients: extra layers bottom-to-top, then `s.gradient` on top.
                for (idx, g) in r.extra_gradients.iter().enumerate().rev() {
                    let gi = p.shaped_gradient(paint_gradient(g, bg_rect), g.stops_in(own_ink));
                    let is_top = s.gradient.is_none() && idx == 0;
                    p.quads.push(PaintQuad {
                        uv: if is_top { mark_tint } else { [0.0; 4] },
                        wipe,
                        blend: if is_top { corner_surf } else { corner_only },
                        ..quad(
                            PaintKind::Gradient,
                            bg_rect,
                            clip,
                            [1.0; 4],
                            bg_radius,
                            [0.0; 4],
                            gi,
                            0,
                        )
                    });
                }
                if el.path.is_none()
                    && let Some(g) = &s.gradient
                {
                    let gi = p.shaped_gradient(paint_gradient(g, bg_rect), g.stops_in(own_ink));
                    p.quads.push(PaintQuad {
                        uv: mark_tint,
                        wipe,
                        blend: corner_surf,
                        ..quad(
                            PaintKind::Gradient,
                            bg_rect,
                            clip,
                            [1.0; 4],
                            bg_radius,
                            [0.0; 4],
                            gi,
                            0,
                        )
                    });
                }
            }
            // Layer 2: tiled or stretched raster material surface texture
            // (`bg-tex-<name>[/<opacity>]`) over base fills/gradients and under frames.
            let mut fill_box_round: Option<u32> = None;
            let mut ensure_fill_round = |p: &mut Paint| -> u32 {
                if let Some(id) = fill_box_round {
                    return id;
                }
                let id = if !clip_poly && fill_radius.iter().any(|&k| k > 0.0) {
                    p.rounds.push(og_draw::paint::PaintRound {
                        rect: [
                            fill_rect[0],
                            fill_rect[1],
                            fill_rect[0] + fill_rect[2],
                            fill_rect[1] + fill_rect[3],
                        ],
                        radius: fill_radius,
                        xf,
                        invert: 0,
                        parent: self.rounds[e],
                        corner: u32::from(corner),
                    });
                    p.rounds.len() as u32
                } else {
                    self.rounds[e]
                };
                fill_box_round = Some(id);
                id
            };
            let mut outer_box_round: Option<u32> = None;
            let mut ensure_outer_round = |p: &mut Paint| -> u32 {
                if let Some(id) = outer_box_round {
                    return id;
                }
                let id = if !clip_poly && radius.iter().any(|&k| k > 0.0) {
                    p.rounds.push(og_draw::paint::PaintRound {
                        rect: [gx0, gy0, gx1, gy1],
                        radius,
                        xf,
                        invert: 0,
                        parent: self.rounds[e],
                        corner: u32::from(corner),
                    });
                    p.rounds.len() as u32
                } else {
                    self.rounds[e]
                };
                outer_box_round = Some(id);
                id
            };
            if let Some(bg_tex) = r.bg_tex
                && fill_rect[2] > 0.0
                && fill_rect[3] > 0.0
                && let Some(t) = og_draw::TextureHandle::from_slot(bg_tex.texture)
            {
                let color = match bg_tex.tint {
                    crate::record::Tint::Own => [1.0, 1.0, 1.0, bg_tex.opacity],
                    crate::record::Tint::Ink => [
                        own_ink[0],
                        own_ink[1],
                        own_ink[2],
                        own_ink[3] * bg_tex.opacity,
                    ],
                    crate::record::Tint::Fill => [
                        fill_color[0],
                        fill_color[1],
                        fill_color[2],
                        fill_color[3] * bg_tex.opacity,
                    ],
                };
                let flags = og_draw::paint::IMAGE_FILL
                    | (u32::from(bg_tex.tile) * og_draw::paint::IMAGE_TILE)
                    | if surface & og_draw::paint::SURFACE_PIXELATED != 0 {
                        og_draw::paint::IMAGE_PIXELATED
                    } else {
                        0
                    };
                let tex_round = ensure_fill_round(p);
                p.quads.push(PaintQuad {
                    uv: bg_tex.uv,
                    wipe,
                    mask: 0,
                    filter: 0,
                    round: tex_round,
                    ..quad(
                        PaintKind::Image,
                        fill_rect,
                        clip,
                        color,
                        [0.0; 4],
                        [0.0; 4],
                        t.to_bits(),
                        flags,
                    )
                });
            }
            // Its frame/image: Under frames emit now; Over frames (e.g. hollow
            // bezels) defer onto `over_frames` and paint after all children.
            let glow_packed = og_draw::paint::pack_glow(s.glow);
            if let Some(t) = image {
                let color = match im.tint {
                    crate::record::Tint::Own => [1.0; 4],
                    crate::record::Tint::Ink => own_ink,
                    crate::record::Tint::Fill => fill_color,
                };
                // Any element with `rounded-*` (including framed circular badges
                // with `rounded-full`) clips its image cleanly to its shaped box.
                let img_round = ensure_outer_round(p);
                if im.layer == crate::pack::FrameLayer::Over {
                    over_frames.push(OverFrame {
                        e: e as u32,
                        tex_bits: t.to_bits(),
                        rect,
                        clip,
                        color,
                        im,
                        surface,
                        wipe,
                        img_round,
                        pround,
                        object: r.object,
                        xf,
                        mask: self.masks[e],
                        filter: self.filters[e],
                        blend: self.blends[e],
                        glow: glow_packed,
                        slot,
                    });
                } else {
                    emit_frame_quads(
                        p,
                        t.to_bits(),
                        rect,
                        clip,
                        color,
                        &im,
                        surface,
                        wipe,
                        img_round,
                        r.object,
                    );
                }
            }
            // Emit borders even on framed elements (on `fill_rect`), so rarity
            // `border-*` and `border-gradient-*` paint cleanly inside over-bezels.
            if has_border {
                if let Some(bg) = &r.border_gradient {
                    let gi = p.shaped_gradient(paint_gradient(bg, fill_rect), bg.stops_in(own_ink));
                    p.quads.push(PaintQuad {
                        wipe,
                        blend: corner_only,
                        ..quad(
                            PaintKind::Border,
                            fill_rect,
                            clip,
                            [1.0; 4],
                            fill_radius,
                            border,
                            gi,
                            og_draw::paint::BORDER_GRADIENT | wipe_round_flag,
                        )
                    });
                } else if s.border_distinct {
                    // Resolve all 4 independent side colours; use 4-colour stop table
                    // when 3+ distinct colours exist, else 2-colour fast path.
                    let resolved: [Rgba; 4] = std::array::from_fn(|k| {
                        let c = s.border_colors[k];
                        if s.border_current & (1 << k) != 0 {
                            [own_ink[0], own_ink[1], own_ink[2], own_ink[3] * c[3]]
                        } else {
                            c
                        }
                    });
                    if resolved.iter().any(|c| c[3] > 0.0)
                        || border_color[3] > 0.0
                        || border_side[3] > 0.0
                    {
                        let mut uniq: [Rgba; 4] = [[0.0; 4]; 4];
                        let mut ucount = 0usize;
                        for &c in &resolved {
                            if !uniq[..ucount].contains(&c) {
                                uniq[ucount] = c;
                                ucount += 1;
                            }
                        }
                        if ucount > 2 {
                            let first = p.stops.len() as u32;
                            for c in resolved {
                                p.stops.push(og_draw::paint::PaintStop {
                                    color: c,
                                    offset: 0.0,
                                    _pad: [0.0; 3],
                                });
                            }
                            p.quads.push(PaintQuad {
                                wipe,
                                blend: corner_only,
                                ..quad(
                                    PaintKind::Border,
                                    fill_rect,
                                    clip,
                                    resolved[0],
                                    fill_radius,
                                    border,
                                    first,
                                    og_draw::paint::BORDER_FOUR_COLORS | wipe_round_flag,
                                )
                            });
                        } else {
                            // Keep `s.border_sides` even when `border_side` is transparent
                            // (`border-t-transparent`) so transparent sides actually cut out!
                            let sides = s.border_sides;
                            p.quads.push(PaintQuad {
                                uv: border_side,
                                wipe,
                                blend: corner_only,
                                ..quad(
                                    PaintKind::Border,
                                    fill_rect,
                                    clip,
                                    border_color,
                                    fill_radius,
                                    border,
                                    0,
                                    u32::from(sides) | wipe_round_flag,
                                )
                            });
                        }
                    }
                } else if border_color[3] > 0.0 {
                    p.quads.push(PaintQuad {
                        wipe,
                        blend: corner_only,
                        ..quad(
                            PaintKind::Border,
                            fill_rect,
                            clip,
                            border_color,
                            fill_radius,
                            border,
                            0,
                            wipe_round_flag,
                        )
                    });
                }
            }
            // Inset shadows & `inset-ring-*` render inside the padding box AFTER borders
            // (CSS Backgrounds §7.1) so 1px top specular highlights (`shadow-panel`,
            // `shadow-plate`, `inset-shadow-lit`) are never occluded by a box's border.
            let (pad_rect, pad_radius) = if has_border {
                let pr = [
                    fill_rect[0] + border[3],
                    fill_rect[1] + border[0],
                    (fill_rect[2] - border[3] - border[1]).max(0.0),
                    (fill_rect[3] - border[0] - border[2]).max(0.0),
                ];
                let prad = if (3..=5).contains(&cshape) {
                    fill_radius
                } else {
                    let shrink = if cshape == 2 { 0.58578644 } else { 1.0 };
                    [
                        (fill_radius[0] - border[0].max(border[3]) * shrink).max(0.0),
                        (fill_radius[1] - border[0].max(border[1]) * shrink).max(0.0),
                        (fill_radius[2] - border[2].max(border[1]) * shrink).max(0.0),
                        (fill_radius[3] - border[2].max(border[3]) * shrink).max(0.0),
                    ]
                };
                (pr, prad)
            } else {
                (fill_rect, fill_radius)
            };
            if pad_rect[2] > 0.0 && pad_rect[3] > 0.0 {
                for &(sh, is_cur) in r.extra_shadows.iter().rev() {
                    if !sh.inset || !sh.shows() {
                        continue;
                    }
                    let col = if is_cur {
                        [own_ink[0], own_ink[1], own_ink[2], own_ink[3] * sh.color[3]]
                    } else {
                        sh.color
                    };
                    if col[3] <= 0.0 {
                        continue;
                    }
                    let p4 = [sh.offset[0], sh.offset[1], sh.blur, sh.spread];
                    p.quads.push(PaintQuad {
                        wipe,
                        blend: corner_only,
                        ..quad(
                            PaintKind::InsetShadow,
                            pad_rect,
                            clip,
                            col,
                            pad_radius,
                            p4,
                            0,
                            0,
                        )
                    });
                }
                for (k, sh) in shadows.iter().enumerate().rev() {
                    if !sh.inset || !sh.shows() {
                        continue;
                    }
                    let col = s.resolve_current(
                        crate::record::Skin::CURRENT_SHADOW0 << k,
                        sh.color,
                        own_ink,
                    );
                    if col[3] <= 0.0 {
                        continue;
                    }
                    let p4 = [sh.offset[0], sh.offset[1], sh.blur, sh.spread];
                    p.quads.push(PaintQuad {
                        wipe,
                        blend: corner_only,
                        ..quad(
                            PaintKind::InsetShadow,
                            pad_rect,
                            clip,
                            col,
                            pad_radius,
                            p4,
                            0,
                            0,
                        )
                    });
                }
            }
            if !framed && o.width > 0.0 && outline_color[3] > 0.0 {
                // The ring of the box grown by the offset and the width; its
                // corners follow the box's shape, as browsers draw them.
                let out = o_offset + o_width;
                let grown = grow(out);
                let rr = radius.map(|k| if k > 0.0 { (k + out).max(0.0) } else { 0.0 });
                p.quads.push(PaintQuad {
                    blend: corner_only,
                    ..quad(
                        PaintKind::Border,
                        grown,
                        clip,
                        outline_color,
                        rr,
                        [o_width; 4],
                        0,
                        0,
                    )
                });
            }
            let ink = own_ink;
            // An icon is painted in its fill, the ink unless `fill-*` says.
            let icon_ink = self.shown[e].fill.unwrap_or(ink);
            if let Some(line) = &el.line {
                // A line's stroke: its own colour, else the ink.
                let stroke = r.stroke.unwrap_or(ink);
                let n = line.points.len() / 2;
                if r.stroke_width > 0.0 && n >= 2 && stroke[3] > 0.0 {
                    let dashes = r
                        .stroke_dasharray
                        .as_deref()
                        .filter(|d| d.iter().any(|&v| v > 0.0));
                    if let Some(raw_dash) = dashes {
                        // CSS SVG stroke-dasharray: repeat an odd-length pattern once.
                        let pattern: Vec<f32> = if raw_dash.len() % 2 == 1 {
                            raw_dash
                                .iter()
                                .chain(raw_dash.iter())
                                .map(|&v| v.max(0.0))
                                .collect()
                        } else {
                            raw_dash.iter().map(|&v| v.max(0.0)).collect()
                        };
                        let mapped: Vec<[f32; 2]> = line.mapped(b.w, b.h).collect();
                        let seg_count = if line.closed { n } else { n - 1 };
                        let mut pat_idx = 0usize;
                        let mut pat_rem = pattern[0];
                        let mut on = true;
                        let mut run_pts: Vec<[f32; 2]> = Vec::new();
                        let flush = |pts: &mut Vec<[f32; 2]>, p: &mut Paint| {
                            if pts.len() >= 2 {
                                let first = p.points.len() as u32;
                                let cnt = pts.len() as u32;
                                p.points.append(pts);
                                p.quads.push(quad(
                                    PaintKind::Line,
                                    rect,
                                    clip,
                                    stroke,
                                    [0.0; 4],
                                    [r.stroke_width, 0.0, 0.0, 0.0],
                                    first,
                                    cnt,
                                ));
                            } else {
                                pts.clear();
                            }
                        };
                        for si in 0..seg_count {
                            let a = mapped[si];
                            let b_pt = mapped[(si + 1) % n];
                            let dx = b_pt[0] - a[0];
                            let dy = b_pt[1] - a[1];
                            let seg_len = (dx * dx + dy * dy).sqrt();
                            if seg_len <= 1e-5 {
                                continue;
                            }
                            let mut pos = 0.0f32;
                            let mut guard = 0usize;
                            while pos < seg_len - 1e-5 && guard < 4096 {
                                guard += 1;
                                if pat_rem <= 1e-5 {
                                    if on {
                                        flush(&mut run_pts, p);
                                    }
                                    pat_idx = (pat_idx + 1) % pattern.len();
                                    pat_rem = pattern[pat_idx];
                                    on = (pat_idx % 2) == 0;
                                    continue;
                                }
                                let step = pat_rem.min(seg_len - pos);
                                let t0 = pos / seg_len;
                                let t1 = (pos + step) / seg_len;
                                if on {
                                    let p0 = [a[0] + dx * t0, a[1] + dy * t0];
                                    let p1 = [a[0] + dx * t1, a[1] + dy * t1];
                                    if run_pts.is_empty() {
                                        run_pts.push(p0);
                                    }
                                    run_pts.push(p1);
                                }
                                pos += step;
                                pat_rem -= step;
                                if pat_rem <= 1e-5 {
                                    if on {
                                        flush(&mut run_pts, p);
                                    }
                                    pat_idx = (pat_idx + 1) % pattern.len();
                                    pat_rem = pattern[pat_idx];
                                    on = (pat_idx % 2) == 0;
                                }
                            }
                        }
                        flush(&mut run_pts, p);
                    } else {
                        let first = p.points.len() as u32;
                        p.points.extend(line.mapped(b.w, b.h));
                        p.quads.push(quad(
                            PaintKind::Line,
                            rect,
                            clip,
                            stroke,
                            [0.0; 4],
                            [r.stroke_width, f32::from(u8::from(line.closed)), 0.0, 0.0],
                            first,
                            n as u32,
                        ));
                    }
                }
            }
            if let Some(path_props) = &el.path {
                let has_grad = s.gradient.is_some();
                let fill = self.shown[e].fill.unwrap_or(ink);
                let has_fill = has_grad || fill[3] > 0.0;
                let stroke = r.stroke.unwrap_or([0.0; 4]);
                let has_stroke = stroke[3] > 0.0 && r.stroke_width > 0.0;
                if (has_fill || has_stroke) && b.w > 0.0 && b.h > 0.0 {
                    let mapped =
                        path_props
                            .path
                            .map_centered(path_props.view, path_props.contain, b.w, b.h);
                    let margin = (if has_stroke {
                        0.5 * r.stroke_width
                    } else {
                        0.0
                    }) + 2.0 / scale.max(1.0);
                    let tol = 0.05 / scale.max(1.0);
                    if let Some(pg) =
                        og_draw::ui::path::write(&mapped, margin, tol, &mut p.path_data)
                    {
                        let mut pflags = 0u32;
                        if pg.rule > 0.5 {
                            pflags |= og_draw::paint::PATH_EVEN_ODD;
                        }
                        let mut grad_idx = 0u32;
                        let mut q_color = fill;
                        if let Some(bg) = &s.gradient {
                            pflags |= og_draw::paint::PATH_FILL | og_draw::paint::PATH_GRADIENT;
                            grad_idx =
                                p.shaped_gradient(paint_gradient(bg, rect), bg.stops_in(own_ink));
                            q_color = [1.0; 4];
                        } else if fill[3] > 0.0 {
                            pflags |= og_draw::paint::PATH_FILL;
                        }
                        if has_stroke {
                            pflags |= og_draw::paint::PATH_STROKE;
                        }
                        let pad = if has_stroke {
                            0.5 * r.stroke_width + 1.0
                        } else {
                            1.0
                        };
                        let prect = [
                            rect[0] - pad,
                            rect[1] - pad,
                            rect[2] + 2.0 * pad,
                            rect[3] + 2.0 * pad,
                        ];
                        p.quads.push(PaintQuad {
                            uv: stroke,
                            wipe,
                            blend: corner_only,
                            ..quad(
                                PaintKind::Path,
                                prect,
                                clip,
                                q_color,
                                [r.stroke_width, 0.0, 0.0, 0.0],
                                pg.geo,
                                pflags,
                                grad_idx,
                            )
                        });
                    }
                }
            }
            if el.kind == Kind::Icon && !el.text.is_empty() {
                let size = b.w.min(b.h).max(1.0);
                let square = [x + (b.w - size) / 2.0, y + (b.h - size) / 2.0, size, size];
                match icons.find_drawn(&el.text) {
                    Some((IconCell::Face(face, index), _)) => {
                        // Its fields, in the glyph atlas: put back when the
                        // atlas dropped them, drawn nothing this frame when
                        // it has no room for them yet. A toned icon is a
                        // sticker: its silhouette's shadow and outline, then
                        // each tone in its colour role.
                        let mut layers: Vec<(u32, [f32; 4], Rgba, f32)> = Vec::new();
                        let [o, dx, dy] = face.tones.sticker.map(|v| v * size);
                        let at = |dx: f32, dy: f32| [square[0] + dx, square[1] + dy, size, size];
                        let role = |r: &str| tone(&self.classes, &self.tone_colors, r);
                        let has_sticker = o > 0.0 || dx != 0.0 || dy != 0.0;
                        match face.tones.of(index) {
                            Some(tones) => {
                                if has_sticker {
                                    layers.push((index, at(dx, dy), role("icon-shadow"), o));
                                    layers.push((index, square, role("icon-outline"), o));
                                }
                                for (g, r) in tones {
                                    let c = if r.is_empty() { icon_ink } else { role(r) };
                                    layers.push((*g, square, c, 0.0));
                                }
                            }
                            None => {
                                // Monochrome UI icons (close, chevrons, check, eye, etc.) draw
                                // cleanly without cartoon sticker outlines or drop shadows.
                                layers.push((index, square, icon_ink, 0.0));
                            }
                        }
                        for (glyph, at, color, grow) in layers {
                            if color[3] <= 0.0 {
                                continue;
                            }
                            if let Some((q, plot)) = face.quad(atlas, glyph, at) {
                                if !self.plots.contains(&plot) {
                                    self.plots.push(plot);
                                }
                                p.quads.push(PaintQuad {
                                    color,
                                    clip,
                                    p: [grow, 0.0, q.p[2], q.p[3]],
                                    ..q
                                });
                            }
                        }
                    }
                    // A texture grid's cell: a picture in its own colours, a
                    // mask in the ink.
                    Some((IconCell::Image(t, uv), picture)) => {
                        let color = if picture { [1.0; 4] } else { icon_ink };
                        let flags = og_draw::paint::IMAGE_FILL
                            | if surface & og_draw::paint::SURFACE_PIXELATED != 0 {
                                og_draw::paint::IMAGE_PIXELATED
                            } else {
                                0
                            };
                        p.quads.push(PaintQuad {
                            uv,
                            ..quad(
                                PaintKind::Image,
                                square,
                                clip,
                                color,
                                [0.0; 4],
                                [0.0; 4],
                                t.to_bits(),
                                flags,
                            )
                        });
                    }
                    None => {}
                }
            }
            // A glyph with the pack's art for its binding draws it in its
            // text's place: an ink mask one em square, centred on the
            // glyph's box (which holds that square, so it lays out as one).
            if let Some(t) = self
                .input
                .per(e as u32)
                .filter(|g| !g.glyph.is_empty())
                .and_then(|g| og_draw::TextureHandle::from_slot(g.art))
            {
                let size = el.eff.size * self.text_scale;
                let square = [x + (b.w - size) / 2.0, y + (b.h - size) / 2.0, size, size];
                p.quads.push(PaintQuad {
                    uv: [0.0, 0.0, 1.0, 1.0],
                    ..quad(
                        PaintKind::Image,
                        square,
                        clip,
                        ink,
                        [0.0; 4],
                        [0.0; 4],
                        t.to_bits(),
                        og_draw::paint::IMAGE_FILL
                            | if surface & og_draw::paint::SURFACE_PIXELATED != 0 {
                                og_draw::paint::IMAGE_PIXELATED
                            } else {
                                0
                            },
                    )
                });
            }
            // An `Input`'s own placeholder colour, else half its ink.
            let field = self.input.per(e as u32).filter(|f| f.input);
            // A one-line field scrolls horizontally, a multi-line field
            // vertically, clipped to its content box with room for the caret.
            let scroll = field.filter(|f| !f.multiline).map_or(0.0, |f| f.scroll_x);
            let scroll_y = field.filter(|f| f.multiline).map_or(0.0, |f| f.scroll_y);
            let clip = match field {
                Some(f) if !f.multiline => {
                    let [l, _, r, _] = self.arena.box_of(el.node).inset;
                    cut_to(clip, [x + l, y, x + b.w - r + 2.0, y + b.h])
                }
                Some(_) => {
                    let [l, t, r, bt_in] = self.arena.box_of(el.node).inset;
                    cut_to(clip, [x + l, y + t, x + b.w - r + 2.0, y + b.h - bt_in])
                }
                _ => clip,
            };
            let mut text_ink = ink;
            if field.is_some_and(|f| f.value.is_empty()) {
                text_ink = s.placeholder.unwrap_or_else(|| {
                    let mut c = ink;
                    c[3] *= 0.5;
                    c
                });
            }
            // What the leaf lays out is what draws: a rolling number's
            // place on its way, not yet its text.
            if let Some(leaf) = el.leaf
                && !el.text.is_empty()
                && let Some((drawn, run)) = self.arena.text_run(leaf).as_ref()
            {
                let run = *run;
                let lb = self.arena.box_of(leaf);
                // A transform that is more than a move draws distance
                // fields, laid where layout puts them; any other text is
                // hinted coverage, its pen whole device pixels from its
                // box's edge on them, so the two move as one.
                let sdf = shift.is_none();
                let (lx, ly) = match sdf {
                    true => (x + lb.x - scroll, y + lb.y - scroll_y),
                    false => (rect[0] + px(lb.x - scroll), rect[1] + px(lb.y - scroll_y)),
                };
                // `text-overflow` cuts at the box that set it.
                let mut width = lb.w;
                if run.ellipsis
                    && let Some(right) = overflow_edge(&self.els, &self.abs, &self.arena, e as u32)
                {
                    width = width.min(right - (x + lb.x)).max(0.0);
                }
                let sh = text_shadows;
                let st = text_stroke;
                let ost = text_outer_stroke;
                // A raster per distinct blur among the layers that draw.
                let mut blurs = [0.0f32; crate::record::TEXT_SHADOWS];
                let mut n_blurs = 0u8;
                for (l, _) in sh.each().filter(|(l, _)| l.color[3] > 0.0) {
                    if !blurs[..usize::from(n_blurs)].contains(&l.blur) {
                        blurs[usize::from(n_blurs)] = l.blur;
                        n_blurs += 1;
                    }
                }
                let pixel_grid = 0;
                let pix_flag = if shown.pixelated { 1.0 } else { 0.0 };
                let look = crate::text::Look {
                    scale,
                    field: sdf && !shown.pixelated,
                    shadows: blurs,
                    shadow_count: n_blurs,
                    stroke: if st.color[3] > 0.0 {
                        st.width.max(0.0)
                    } else {
                        0.0
                    },
                    outer_stroke: if ost.color[3] > 0.0 {
                        ost.width.max(0.0)
                    } else {
                        0.0
                    },
                    pixel_grid,
                    ink: [text_ink[0], text_ink[1], text_ink[2]]
                        .map(og_core::color::linear_to_srgb),
                };
                let fit_h = if !run.vertical && run.fit_min > 0.0 {
                    let parent_h = if el.kind == Kind::Label && el.arena_parent != NONE {
                        let pel = &self.els[el.arena_parent as usize];
                        let ps = taffy::Style::from(&pel.record.layout);
                        if !ps.size.height.is_auto() || !ps.max_size.height.is_auto() {
                            let pb = self.arena.box_of(pel.node);
                            (pb.h - pb.inset[1] - pb.inset[3]).max(0.0)
                        } else {
                            0.0
                        }
                    } else {
                        0.0
                    };
                    if parent_h > 0.0 { parent_h } else { lb.h }
                } else {
                    0.0
                };
                let text_avail = if run.vertical {
                    crate::arena::Avail::Width(lb.h)
                } else if fit_h > 0.0 {
                    crate::arena::Avail::Box(width, fit_h)
                } else {
                    crate::arena::Avail::Width(width)
                };
                let g = self.texts.paint(
                    fonts,
                    atlas,
                    leaf,
                    drawn,
                    &run,
                    text_avail,
                    &look,
                    &mut self.missing,
                );
                // A glyph the atlas had no room for draws next frame.
                self.paint |= g.incomplete;
                self.unfinished |= g.incomplete;
                for &plot in self.texts.plots(leaf) {
                    if !self.plots.contains(&plot) {
                        self.plots.push(plot);
                    }
                }
                let reduced = self.motion.reduced();
                let fx_time = self.time as f32;
                let any_fx =
                    !reduced && (leaf_char_fx != 0 || span_looks.iter().any(|&(_, _, f)| f != 0));
                if any_fx {
                    self.has_char_fx = true;
                }
                let fx_of = |i: u16| match i {
                    0 => leaf_char_fx,
                    i => span_looks
                        .get(usize::from(i) - 1)
                        .map_or(leaf_char_fx, |l| if l.2 != 0 { l.2 } else { leaf_char_fx }),
                };
                let g = self.texts.leaf(leaf).expect("painted");
                if let Some(f) = field
                    && self.input.focus_el() == e as u32
                {
                    if let Some((cs, ce)) = f.composing_display_range() {
                        let line_h = (1.0 * scale).round().max(1.0) / scale;
                        let ucolor = own_ink;
                        g.selection(cs..ce, |[sx, sy, w, h]| {
                            p.quads.push(quad(
                                PaintKind::Solid,
                                [lx + sx, ly + sy + h - line_h, w, line_h],
                                clip,
                                ucolor,
                                [0.; 4],
                                [0.; 4],
                                0,
                                0,
                            ));
                        });
                    } else if f.anchor != f.caret {
                        let (s0, s1) = f.selection_range();
                        let (d0, d1) = (f.display_offset(s0), f.display_offset(s1));
                        let color = s.selection.unwrap_or([0.1, 0.3, 0.8, 0.4]);
                        g.selection(d0..d1, |[sx, sy, w, h]| {
                            p.quads.push(quad(
                                PaintKind::Solid,
                                [lx + sx, ly + sy, w, h],
                                clip,
                                color,
                                [0.; 4],
                                [0.; 4],
                                0,
                                0,
                            ));
                        });
                    }
                }
                if let Some(range) = selected {
                    let color = s.selection.unwrap_or([0.1, 0.3, 0.8, 0.4]);
                    g.selection(range, |[sx, sy, w, h]| {
                        p.quads.push(quad(
                            PaintKind::Solid,
                            [lx + sx, ly + sy, w, h],
                            clip,
                            color,
                            [0.; 4],
                            [0.; 4],
                            0,
                            0,
                        ));
                    });
                }
                let placed = |q: &PaintQuad, dx: f32, dy: f32, color: Rgba| PaintQuad {
                    rect: [
                        q.rect[0] + lx + dx,
                        q.rect[1] + ly + dy,
                        q.rect[2],
                        q.rect[3],
                    ],
                    clip,
                    color,
                    wipe: [q.wipe[0], q.wipe[1], pix_flag, q.wipe[3]],
                    ..*q
                };
                let placed_shadow = |q: &PaintQuad, dx: f32, dy: f32, color: Rgba| PaintQuad {
                    rect: [
                        q.rect[0] + lx + dx,
                        q.rect[1] + ly + dy,
                        q.rect[2],
                        q.rect[3],
                    ],
                    clip,
                    color,
                    // `wipe[1] = 1.0` tells `og-ui-paint` to bypass text preblend on shadows/glows.
                    wipe: [q.wipe[0], 1.0, pix_flag, q.wipe[3]],
                    ..*q
                };
                let use_per_char = leaf_reveal.is_some() || any_fx;
                // 1. Shadows lowest, last layer first as CSS paints them.
                for (l, kind) in sh.each().rev().filter(|(l, _)| l.color[3] > 0.0) {
                    let Some(j) = look.blurs().iter().position(|&b| b == l.blur) else {
                        continue;
                    };
                    let c = TextShadows::color(l, kind, own_ink);
                    let [dx, dy] = l.offset.map(|d| match sdf {
                        true => d,
                        false => (d * scale).round() / scale,
                    });
                    if use_per_char {
                        for (q, &(ci, span_i)) in g.shadow[j].iter().zip(&g.shadow_meta[j]) {
                            let Some((cdx, cdy, am, _)) =
                                char_fx_eval(ci, leaf_reveal, fx_of(span_i), fx_time, reduced)
                            else {
                                continue;
                            };
                            let mut col = c;
                            col[3] *= am;
                            p.quads.push(placed_shadow(q, dx + cdx, dy + cdy, col));
                        }
                    } else {
                        p.quads
                            .extend(g.shadow[j].iter().map(|q| placed_shadow(q, dx, dy, c)));
                    }
                }
                // 2. Secondary outer outline (`text-stroke-outer-*`) behind inner stroke.
                if look.outer_stroke > 0.0 {
                    let c = ost.color;
                    if use_per_char {
                        for (q, &(ci, span_i)) in g.outer_stroke.iter().zip(&g.outer_stroke_meta) {
                            let Some((cdx, cdy, am, _)) =
                                char_fx_eval(ci, leaf_reveal, fx_of(span_i), fx_time, reduced)
                            else {
                                continue;
                            };
                            let mut col = c;
                            col[3] *= am;
                            p.quads.push(placed(q, cdx, cdy, col));
                        }
                    } else {
                        p.quads
                            .extend(g.outer_stroke.iter().map(|q| placed(q, 0.0, 0.0, c)));
                    }
                }
                // 3. Primary outline (`-webkit-text-stroke`) under the fill.
                if look.stroke > 0.0 {
                    let c = st.color;
                    if use_per_char {
                        for (q, &(ci, span_i)) in g.stroke.iter().zip(&g.stroke_meta) {
                            let Some((cdx, cdy, am, _)) =
                                char_fx_eval(ci, leaf_reveal, fx_of(span_i), fx_time, reduced)
                            else {
                                continue;
                            };
                            let mut col = c;
                            col[3] *= am;
                            p.quads.push(placed(q, cdx, cdy, col));
                        }
                    } else {
                        p.quads
                            .extend(g.stroke.iter().map(|q| placed(q, 0.0, 0.0, c)));
                    }
                }
                // 4. Fill glyphs in their span's ink (or clipped background gradient when `bg-clip-text`).
                let ink_of = |i: u16| match i {
                    0 => text_ink,
                    i => span_looks.get(usize::from(i) - 1).map_or(text_ink, |l| l.0),
                };
                if use_per_char {
                    for ((q, i), ci) in g
                        .fill
                        .iter()
                        .zip(g.fill_ink.iter().copied().chain(std::iter::repeat(0)))
                        .zip(g.fill_char.iter().copied().chain(std::iter::repeat(0)))
                    {
                        let Some((cdx, cdy, am, rb)) =
                            char_fx_eval(ci, leaf_reveal, fx_of(i), fx_time, reduced)
                        else {
                            continue;
                        };
                        let mut c = ink_of(i);
                        if let Some(rgb) = rb {
                            c[0] = rgb[0];
                            c[1] = rgb[1];
                            c[2] = rgb[2];
                        }
                        c[3] *= am;
                        let mut out = placed(q, cdx, cdy, c);
                        if let Some((tg, avg_rgb)) = text_grad {
                            out.color = [avg_rgb[0], avg_rgb[1], avg_rgb[2], am];
                            out.wipe[0] = tg as f32;
                        }
                        p.quads.push(out);
                    }
                } else {
                    p.quads.extend(
                        g.fill
                            .iter()
                            .zip(g.fill_ink.iter().copied().chain(std::iter::repeat(0)))
                            .map(|(q, i)| {
                                let c = ink_of(i);
                                let mut out = placed(q, 0.0, 0.0, c);
                                if let Some((tg, avg_rgb)) = text_grad {
                                    out.color = [avg_rgb[0], avg_rgb[1], avg_rgb[2], 1.0];
                                    out.wipe[0] = tg as f32;
                                }
                                out
                            }),
                    );
                }
                // A paragraph's lines are decorated span by span, each as
                // its run's style says, along the stretches its ink drew.
                let own = own_ink;
                // A stretch's decoration and ink: a paragraph's span by
                // span along its inks, any other text's line by line.
                let rich = !span_looks.is_empty();
                let look_of = |i: u16| match i {
                    0 => (el.eff.decoration, own),
                    i => span_looks
                        .get(usize::from(i) - 1)
                        .map_or((el.eff.decoration, own), |&(c, d, _)| (d, c)),
                };
                // A column's text has no decoration lines yet.
                let decorated = !run.vertical
                    && if rich {
                        g.inks.iter().any(|&(i, _)| look_of(i).0.line != 0)
                    } else {
                        el.eff.decoration.line != 0
                    };
                if decorated {
                    // The lines the primary font gives, each a whole
                    // number of device pixels thick, on one.
                    let face = self.texts.decorations(fonts, leaf);
                    let px = |v: f32| (v * scale).round().max(1.0) / scale;
                    use crate::record::Decoration as D;
                    let spans: Vec<(crate::record::Decoration, Rgba, [f32; 3])> = {
                        let g = self.texts.leaf(leaf).expect("painted");
                        if rich {
                            g.inks
                                .iter()
                                .filter_map(|&(i, l)| {
                                    let (d, c) = look_of(i);
                                    (d.line != 0).then_some((d, c, l))
                                })
                                .collect()
                        } else if el.eff.decoration.line != 0 {
                            g.lines
                                .iter()
                                .map(|&l| (el.eff.decoration, own, l))
                                .collect()
                        } else {
                            Vec::new()
                        }
                    };
                    for (d, ink, [x0, base, w]) in spans {
                        let c = if d.color[3] > 0.0 { d.color } else { ink };
                        let at = [
                            (D::UNDERLINE, face.underline),
                            (D::OVERLINE, [face.ascent, face.underline[1]]),
                            (D::LINE_THROUGH, face.through),
                        ];
                        for (bit, [above, thick]) in at {
                            if d.line & bit != 0 {
                                let th = px(if d.thickness > 0.0 {
                                    d.thickness
                                } else {
                                    thick
                                });
                                let top = if let (D::UNDERLINE, Some(offset)) = (bit, d.offset) {
                                    base + offset - th / 2.0
                                } else if bit == D::OVERLINE {
                                    base - above
                                } else {
                                    base - above - th / 2.0
                                };
                                let top = (top * scale).round() / scale;
                                if bit == D::UNDERLINE && d.skip_ink && w > 0.0 {
                                    let gap = (th * 1.25).max(1.5);
                                    let gaps = self.texts.underline_gaps(
                                        fonts,
                                        leaf,
                                        base,
                                        top - base,
                                        top + th - base,
                                        gap,
                                    );
                                    let mut cur = x0;
                                    let end = x0 + w;
                                    for (gl, gr) in gaps {
                                        let seg_end = gl.clamp(cur, end);
                                        if seg_end - cur >= 1.0 {
                                            decorate(
                                                p,
                                                [lx + cur, ly + top, seg_end - cur, th],
                                                clip,
                                                c,
                                                d.style,
                                            );
                                        }
                                        cur = cur.max(gr.min(end));
                                    }
                                    if end - cur >= 1.0 {
                                        decorate(
                                            p,
                                            [lx + cur, ly + top, end - cur, th],
                                            clip,
                                            c,
                                            d.style,
                                        );
                                    }
                                } else {
                                    let rect = [lx + x0, ly + top, w, th];
                                    decorate(p, rect, clip, c, d.style);
                                }
                            }
                        }
                    }
                }
            }
            // The focused `Input`'s caret: a bar its line's height before
            // the character it stands at, blinking at 1 Hz unless reduced
            // motion is active.
            if let Some(f) = field
                && self.input.focus_el() == e as u32
                && (f.anchor == f.caret || !f.composing.is_empty())
                && (self.effects.reduced
                    || !f.composing.is_empty()
                    || ((self.time - f.caret_at).max(0.0) % 1.0) < 0.53)
                && let Some([cx, top, bar, height]) =
                    input::caret_bar(el, f, &self.texts, &self.arena, scale, self.text_scale)
            {
                let rect = match shift {
                    Some(_) => [rect[0] + px(cx), rect[1] + px(top), bar, height],
                    None => [x + cx, y + top, bar, height],
                };
                p.quads.push(quad(
                    PaintKind::Solid,
                    rect,
                    clip,
                    s.caret.map_or(ink, |c| {
                        s.resolve_current(crate::record::Skin::CURRENT_CARET, c, own_ink)
                    }),
                    [0.0; 4],
                    [0.0; 4],
                    0,
                    0,
                ));
            }
            let glow = og_draw::paint::pack_glow(s.glow);
            if xf != 0 {
                for q in &mut self.drawn.quads[start..] {
                    q.xf = xf;
                }
            }
            // An `<Effect>`'s drawing over its box, under the node's
            // transform.
            if self.els[e].effect.is_some() {
                self.paint_effect(e, rect, ink, clip, xf);
            }
            // The rounded clip it is drawn in cuts what it drew but a
            // spotlight's shade, which its own hole cuts.
            if pround != 0 {
                for q in &mut self.drawn.quads[start..] {
                    if q.round == 0 {
                        q.round = pround;
                    }
                }
            }
            let (mask, filter) = (self.masks[e], self.filters[e]);
            if mask != 0 || filter != 0 {
                for q in &mut self.drawn.quads[start..] {
                    (q.mask, q.filter) = (mask, filter);
                }
            }
            let blend = self.blends[e];
            if blend != 0 {
                for (i, q) in self.drawn.quads[start..].iter_mut().enumerate() {
                    if Some(start + i) != backdrop && og_draw::paint::unpack_blend(q.blend) == 0 {
                        q.blend |= u32::from(blend) & og_draw::paint::BLEND_MASK;
                    }
                }
            }
            if glow != 0 {
                for (i, q) in self.drawn.quads[start..].iter_mut().enumerate() {
                    if Some(start + i) != backdrop
                        && q.kind != PaintKind::Shadow as u32
                        && q.kind != PaintKind::InsetShadow as u32
                        && q.kind != PaintKind::Group as u32
                        && og_draw::paint::unpack_glow(q.blend) == 0
                    {
                        q.blend |= (u32::from(glow) & 0x7f) << 25;
                    }
                }
            }
            // What it drew is at its opacity (a group's composite at its
            // own, `close_group` writes it).
            if slot != 0 {
                for q in &mut self.drawn.quads[start..] {
                    q.alpha = slot;
                }
            }
            // A backdrop takes its mask, its opacity, and its ancestors'
            // colour filters as what is under it would.
            if let Some(at) = backdrop {
                let q = &mut self.drawn.quads[at];
                (q.mask, q.filter, q.alpha) = (outer_mask, outer_filter, outer_slot);
            }
            self.stacking.painted(e, start..self.drawn.quads.len());
        }
        // Drain remaining deferred Over frames and open groups in strict
        // inner-to-outer LIFO order.
        loop {
            match (over_frames.last(), open.last()) {
                (None, None) => break,
                (Some(_), None) => {
                    let f = over_frames.pop().expect("over_frames");
                    flush_over_frame(&mut self.drawn, &mut self.stacking, &f);
                }
                (None, Some(_)) => {
                    let o = open.pop().expect("open");
                    if close_group(
                        &mut self.drawn,
                        &o,
                        screen,
                        (!self.stacking.reorders()).then_some(&mut members),
                    ) {
                        room.refund();
                    }
                }
                (Some(f), Some(o)) => {
                    if f.e == o.e || descends(&self.els, f.e, o.e) {
                        let f = over_frames.pop().expect("over_frames");
                        flush_over_frame(&mut self.drawn, &mut self.stacking, &f);
                    } else {
                        let o = open.pop().expect("open");
                        if close_group(
                            &mut self.drawn,
                            &o,
                            screen,
                            (!self.stacking.reorders()).then_some(&mut members),
                        ) {
                            room.refund();
                        }
                    }
                }
            }
        }
        self.stacking
            .reorder(&self.els, &mut self.drawn.quads, &mut self.drawn.groups);
        for e in sounding {
            let cue = std::mem::take(&mut self.input.per[e as usize].cue);
            self.sound(e, &cue);
        }
        self.painted_transforms.clone_from(&self.drawn.transforms);
        self.painted_rounds.clone_from(&self.drawn.rounds);
        let mut quads = std::mem::take(&mut self.drawn.quads);
        self.paint_virtual_cursor(&mut quads);
        self.drawn.quads = quads;
        // A screen transition's cover, over everything.
        if let Some((cover, reduced)) = self.cover {
            cover.paint(vw, vh, reduced, &mut self.drawn.quads);
        }
        self.drawn.generation += 1;
        self.serial += 1;
        self.quads_serial = self.serial;
        self.drawn.serial = self.serial;
        self.drawn.same_quads_as = None;
        self.retained.clone_from(&self.drawn);
    }
}

/// Computes per-character typewriter reveal & kinetic `charFx` adjustment:
/// returns `None` when hidden by `revealChars`, else `Some((dx, dy, alpha_mul, rainbow_rgb))`.
fn char_fx_eval(
    char_idx: u32,
    reveal: Option<f32>,
    fx: u8,
    time: f32,
    reduced: bool,
) -> Option<(f32, f32, f32, Option<[f32; 3]>)> {
    let idx = char_idx as f32;
    let mut dx = 0.0f32;
    let mut dy = 0.0f32;
    let mut alpha = 1.0f32;
    let mut rainbow = None;
    if let Some(rev) = reveal {
        if idx >= rev {
            return None;
        }
        let age = rev - idx;
        if age < 1.0 {
            let t = age.clamp(0.0, 1.0);
            alpha *= t;
            if !reduced {
                dy += (1.0 - t) * 4.0;
            }
        }
    }
    if !reduced && fx != 0 {
        match fx {
            // 1 = wave
            1 => {
                dy += og_core::math::sin(time * 6.0 + idx * 0.55) * 3.5;
            }
            // 2 = shake (high-frequency deterministic pseudo-noise)
            2 => {
                let p = (time * 38.0).floor();
                let hx = og_core::math::sin(p * 12.9898 + idx * 78.233) * 43_758.547;
                let hy = og_core::math::sin(p * 93.9898 + idx * 67.345) * 28_461.123;
                dx += ((hx - hx.floor()) * 2.0 - 1.0) * 2.0;
                dy += ((hy - hy.floor()) * 2.0 - 1.0) * 2.0;
            }
            // 3 = jitter (stepped 15 Hz micro-jitter)
            3 => {
                let p = (time * 15.0).floor();
                let hx = og_core::math::sin(p * 17.13 + idx * 41.7) * 19_321.5;
                let hy = og_core::math::cos(p * 29.41 + idx * 53.1) * 15_731.9;
                dx += ((hx - hx.floor()) * 2.0 - 1.0) * 1.8;
                dy += ((hy - hy.floor()) * 2.0 - 1.0) * 1.8;
            }
            // 4 = pop (elastic lift on reveal frontier, or gentle beat)
            4 => {
                if let Some(rev) = reveal {
                    let age = (rev - idx).clamp(0.0, 2.5);
                    if age < 2.5 {
                        let env = og_core::math::exp(-age * 2.8);
                        dy -= env * og_core::math::sin(age * 4.5).abs() * 6.0;
                    }
                } else {
                    dy -= og_core::math::sin(time * 5.0 + idx * 0.45).max(0.0) * 3.0;
                }
            }
            // 5 = rainbow (smooth HSV -> linear RGB)
            5 => {
                let h = (time * 0.35 + idx * 0.08).rem_euclid(1.0);
                let h6 = h * 6.0;
                let f = h6 - h6.floor();
                let (r, g, b) = match (h6 as u32) % 6 {
                    0 => (1.0, 0.25 + f * 0.75, 0.25),
                    1 => (1.0 - f * 0.75, 1.0, 0.25),
                    2 => (0.25, 1.0, 0.25 + f * 0.75),
                    3 => (0.25, 1.0 - f * 0.75, 1.0),
                    4 => (0.25 + f * 0.75, 0.25, 1.0),
                    _ => (1.0, 0.25, 1.0 - f * 0.75),
                };
                rainbow = Some([
                    og_core::color::srgb_to_linear(r),
                    og_core::color::srgb_to_linear(g),
                    og_core::color::srgb_to_linear(b),
                ]);
            }
            _ => {}
        }
    }
    Some((dx, dy, alpha, rainbow))
}

struct OverFrame {
    e: u32,
    tex_bits: u32,
    rect: [f32; 4],
    clip: [f32; 4],
    color: Rgba,
    im: crate::record::Slice,
    surface: u16,
    wipe: [f32; 4],
    img_round: u32,
    pround: u32,
    object: Option<(
        nsh_tailwind::ResizeMode,
        nsh_tailwind::style::ObjectPosition,
    )>,
    xf: u32,
    mask: u32,
    filter: u32,
    blend: u8,
    glow: u8,
    slot: u32,
}

fn scaled_fill_inset(im: &crate::record::Slice, has_image: bool, w: f32, h: f32) -> [f32; 4] {
    if !has_image || !im.fill_inset.iter().any(|&v| v > 0.0) {
        return [0.0; 4];
    }
    let h_sum = im.fill_inset[1] + im.fill_inset[3];
    let v_sum = im.fill_inset[0] + im.fill_inset[2];
    let fit_x = if h_sum > 0.0 {
        (w / h_sum).min(1.0)
    } else {
        1.0
    };
    let fit_y = if v_sum > 0.0 {
        (h / v_sum).min(1.0)
    } else {
        1.0
    };
    let fit = fit_x.min(fit_y).max(0.0);
    im.fill_inset.map(|v| v * fit)
}

#[allow(clippy::too_many_arguments)]
fn emit_frame_quads(
    p: &mut Paint,
    tex_bits: u32,
    rect: [f32; 4],
    clip: [f32; 4],
    color: Rgba,
    im: &crate::record::Slice,
    surface: u16,
    wipe: [f32; 4],
    img_round: u32,
    object: Option<(
        nsh_tailwind::ResizeMode,
        nsh_tailwind::style::ObjectPosition,
    )>,
) {
    let pixel_flag = if surface & og_draw::paint::SURFACE_PIXELATED != 0 {
        og_draw::paint::IMAGE_PIXELATED
    } else {
        0
    };
    match im.mode {
        crate::pack::FrameMode::Stretch => {
            let (img_rect, uv) = match object {
                Some(obj) => fitted(obj, rect, im.uv, im.size),
                None => (rect, im.uv),
            };
            p.quads.push(PaintQuad {
                uv,
                wipe,
                mask: 0,
                filter: 0,
                round: img_round,
                ..quad(
                    PaintKind::Image,
                    img_rect,
                    clip,
                    color,
                    [0.0; 4],
                    [0.0; 4],
                    tex_bits,
                    og_draw::paint::IMAGE_FILL | pixel_flag,
                )
            });
        }
        crate::pack::FrameMode::ThreeCenter
            if im.size[0] > 0.0 && im.size[1] > 0.0 && rect[2] > 0.0 && rect[3] > 0.0 =>
        {
            let [tex_w, tex_h] = im.size;
            let [u0, v0, u1, v1] = im.uv;
            let du = u1 - u0;
            let sl = im.slice[3].clamp(0.0, tex_w * 0.5);
            let sr = im.slice[1].clamp(0.0, tex_w * 0.5);
            let max_sc = (tex_w - sl - sr).max(0.0);
            let sc = im.center_width.clamp(0.0, max_sc);
            let scale_y = rect[3] / tex_h;
            let mut wl = if im.width[3] > 0.0 {
                im.width[3]
            } else {
                sl * scale_y
            };
            let mut wr = if im.width[1] > 0.0 {
                im.width[1]
            } else {
                sr * scale_y
            };
            let mut wc = sc * scale_y;
            let fixed_sum = wl + wc + wr;
            if fixed_sum > rect[2] && fixed_sum > 0.0 {
                let k = rect[2] / fixed_sum;
                wl *= k;
                wc *= k;
                wr *= k;
            }
            let arm_l = ((rect[2] - wc) * 0.5 - wl).max(0.0);
            let arm_r = ((rect[2] - wc) * 0.5 - wr).max(0.0);
            let u_of = |px: f32| u0 + du * (px / tex_w);
            let u_l = u_of(sl);
            let u_cl = u_of((tex_w - sc) * 0.5);
            let u_cr = u_of((tex_w + sc) * 0.5);
            let u_r = u_of(tex_w - sr);
            let base_flags = og_draw::paint::IMAGE_FILL | pixel_flag;
            let arm_flags = base_flags | (u32::from(im.tile) * og_draw::paint::IMAGE_TILE);
            let [x, y, w, h] = rect;
            let segs = [
                (x, wl, u0, u_l, base_flags),
                (x + wl, arm_l, u_l, u_cl, arm_flags),
                (x + wl + arm_l, wc, u_cl, u_cr, base_flags),
                (x + wl + arm_l + wc, arm_r, u_cr, u_r, arm_flags),
                (x + w - wr, wr, u_r, u1, base_flags),
            ];
            for (sx, sw, ua, ub, flags) in segs {
                if sw <= 0.01 || (ub - ua).abs() <= 1e-6 {
                    continue;
                }
                p.quads.push(PaintQuad {
                    uv: [ua, v0, ub, v1],
                    wipe,
                    mask: 0,
                    filter: 0,
                    round: img_round,
                    ..quad(
                        PaintKind::Image,
                        [sx, y, sw, h],
                        clip,
                        color,
                        [0.0; 4],
                        [0.0; 4],
                        tex_bits,
                        flags,
                    )
                });
            }
        }
        crate::pack::FrameMode::ThreeCenter => {
            // Fallback when texture dimensions are unknown: stretch single quad.
            p.quads.push(PaintQuad {
                uv: im.uv,
                wipe,
                mask: 0,
                filter: 0,
                round: img_round,
                ..quad(
                    PaintKind::Image,
                    rect,
                    clip,
                    color,
                    [0.0; 4],
                    [0.0; 4],
                    tex_bits,
                    og_draw::paint::IMAGE_FILL | pixel_flag,
                )
            });
        }
        crate::pack::FrameMode::Nine => {
            let width = if im.width == [0.0; 4] {
                im.slice
            } else {
                im.width
            };
            // CSS border-image: insets that together overrun the box shrink in
            // proportion until they fit, so corners never cross on tiny boxes.
            let h_sum = width[1] + width[3];
            let v_sum = width[0] + width[2];
            let fit_x = if h_sum > 0.0 {
                (rect[2] / h_sum).min(1.0)
            } else {
                1.0
            };
            let fit_y = if v_sum > 0.0 {
                (rect[3] / v_sum).min(1.0)
            } else {
                1.0
            };
            let width = width.map(|w| w * fit_x.min(fit_y).max(0.0));
            let flags = (u32::from(im.fill) * og_draw::paint::IMAGE_FILL)
                | (u32::from(im.tile) * og_draw::paint::IMAGE_TILE)
                | pixel_flag;
            let (img_rect, uv) = match object {
                Some(obj) if im.slice == [0.0; 4] => fitted(obj, rect, im.uv, im.size),
                _ => (rect, im.uv),
            };
            p.quads.push(PaintQuad {
                uv,
                wipe,
                mask: 0,
                filter: 0,
                round: img_round,
                ..quad(
                    PaintKind::Image,
                    img_rect,
                    clip,
                    color,
                    width,
                    im.slice,
                    tex_bits,
                    flags,
                )
            });
        }
    }
}

fn flush_over_frame(p: &mut Paint, stacking: &mut super::stacking::Stacking, f: &OverFrame) {
    let over_start = p.quads.len();
    emit_frame_quads(
        p,
        f.tex_bits,
        f.rect,
        f.clip,
        f.color,
        &f.im,
        f.surface,
        f.wipe,
        f.img_round,
        f.object,
    );
    for q in &mut p.quads[over_start..] {
        if f.xf != 0 {
            q.xf = f.xf;
        }
        if f.pround != 0 && q.round == 0 {
            q.round = f.pround;
        }
        if f.mask != 0 || f.filter != 0 {
            (q.mask, q.filter) = (f.mask, f.filter);
        }
        if f.blend != 0 && og_draw::paint::unpack_blend(q.blend) == 0 {
            q.blend |= u32::from(f.blend) & og_draw::paint::BLEND_MASK;
        }
        if f.glow != 0 && og_draw::paint::unpack_glow(q.blend) == 0 {
            q.blend |= (u32::from(f.glow) & 0x7f) << 25;
        }
        if f.slot != 0 {
            q.alpha = f.slot;
        }
    }
    stacking.painted_over(f.e as usize, over_start..p.quads.len());
}

mod geom;
mod retable;
use geom::*;
pub(super) use geom::{affine, descends, escapes_over_frame, radii};
pub(super) use retable::Placed;
