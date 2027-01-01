//! World-space and UI-node anchors, floating popup middleware (`placement`,
//! `autoFlip`, `shift`, `availableSize`, `matchTriggerWidth`), 4-sided
//! safe-area edge clamping, decluttering, and tutorial spotlight cutouts.

use super::ops::{Event, EventBit, Fired};
use super::paint::{affine, radii};
use super::{El, NONE, Tree};

/// What an anchored node sits on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnchorTarget {
    /// An entity, by its bits.
    Entity(u64),
    Point([f32; 3]),
    /// A UI node, by its `name` (an index into the tree's names): the
    /// tree places it from that node's box after layout; the host is
    /// never asked.
    Node(u32),
}

/// What the host sees of an anchored node's target ([`Tree::place_anchors`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sighting {
    /// Its surface point, CSS px, which may be off the surface; behind the
    /// camera, a point well off the surface the way the camera would turn
    /// to face it (what an edge-clamped node pins toward).
    pub at: [f32; 2],
    /// Its distance along the view axis: the nearer of two decluttering
    /// nodes of one priority keeps its place.
    pub depth: f32,
    pub behind: bool,
    /// Geometry stands between the eye and it. Asked only at the tick, of
    /// a node with `occlusion`.
    pub occluded: bool,
    /// The target's own world point, before the node's lift: what a
    /// pinned node keeps (`anchorPin`).
    pub world: [f32; 3],
}

/// What an anchored node does behind geometry (`occlusion`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Occlusion {
    #[default]
    None,
    /// Drawn at [`OCCLUDED_ALPHA`], still pressable.
    Fade,
    /// Hidden as off the screen is.
    Hide,
    /// Per-pixel GPU scene-depth occlusion (hard clip behind geometry).
    Depth,
    /// Per-pixel GPU scene-depth occlusion (dimmed silhouette at [`OCCLUDED_ALPHA`] behind geometry).
    DepthFade,
}

/// What an anchored node does over another (`declutter`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Declutter {
    #[default]
    None,
    /// Moved up (falling back downward if hitting top safe area) clear of
    /// what it overlaps (nameplates over a crowd).
    Stack,
    /// Hidden while it overlaps.
    Hide,
}

/// Which surface inset band an anchored node clamps within.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SafeArea {
    /// Device safe-area insets (`Tree::safe_insets`) + `clampMargin`.
    #[default]
    Safe,
    /// HUD band insets (`Tree::hud_insets`) + `clampMargin`.
    Hud,
    /// Raw viewport edges + `clampMargin` only.
    None,
}

/// Preferred side for a UI-node anchored popup (`anchorPlacement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacementSide {
    Top,
    Bottom,
    Left,
    Right,
    /// Logical inline start (`Left` in LTR, `Right` in RTL).
    Start,
    /// Logical inline end (`Right` in LTR, `Left` in RTL).
    End,
}

/// Cross-axis alignment along the chosen side (`anchorPlacement`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlacementAlign {
    Center,
    Start,
    End,
}

/// Floating UI placement (`<side>` or `<side>-<align>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) side: PlacementSide,
    pub(crate) align: PlacementAlign,
}

impl Placement {
    pub(crate) fn parse(s: &str) -> Option<Placement> {
        let s = s.trim();
        if s.is_empty() {
            return None;
        }
        let (side_str, align_str) = s.split_once('-').unwrap_or((s, ""));
        let side = match side_str {
            "top" => PlacementSide::Top,
            "bottom" => PlacementSide::Bottom,
            "left" => PlacementSide::Left,
            "right" => PlacementSide::Right,
            "start" => PlacementSide::Start,
            "end" => PlacementSide::End,
            _ => return None,
        };
        let align = match align_str {
            "" | "center" => PlacementAlign::Center,
            "start" => PlacementAlign::Start,
            "end" => PlacementAlign::End,
            _ => return None,
        };
        Some(Placement { side, align })
    }
}

/// An occluded node's opacity under `occlusion="fade"`.
pub(crate) const OCCLUDED_ALPHA: f32 = 0.35;

/// `clampMargin`'s default, CSS px.
pub(crate) const CLAMP_MARGIN: f32 = 24.0;

/// The space two decluttered nodes keep between them, CSS px.
const DECLUTTER_GAP: f32 = 2.0;
/// A flight's seconds when `flyTime` gives none.
pub(super) const FLY_TIME: f32 = 0.6;

/// An anchored node: its target, world offset and placement props as its
/// props set them, what the host last saw of its target, and its top left
/// on the surface and whether it shows as the tree last settled it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchor {
    /// `None`: in flow, its placement props kept for when it is anchored.
    pub(crate) target: Option<AnchorTarget>,
    pub(crate) lift: [f32; 3],
    pub(crate) occlusion: Occlusion,
    pub(crate) declutter: Declutter,
    /// Higher keeps its place over lower when decluttering.
    pub(crate) priority: f32,
    /// `clamp="edge"`: pinned inside the surface off it (or shifted for popups).
    pub(crate) clamp: bool,
    /// `clampMargin`: 4-sided insets `[top, right, bottom, left]`, CSS px.
    pub(crate) margin: [f32; 4],
    /// Which viewport inset band (`safe` / `hud` / `none`) adds to `margin`.
    pub(crate) safe_area: SafeArea,
    /// Floating placement for `AnchorTarget::Node` popups (`None` = legacy `lift`).
    pub(crate) placement: Option<Placement>,
    /// Main-axis gap between trigger and popup, CSS px (default 4).
    pub(crate) offset: f32,
    /// Flip to opposite side when preferred side overflows (`anchorFlip`).
    pub(crate) flip: bool,
    /// Match popup `min-width` to trigger's drawn width (`anchorMatchWidth`).
    pub(crate) match_width: bool,
    /// Constrain popup `max-width`/`max-height` to available space on the
    /// chosen side (`anchorConstrainSize`).
    pub(crate) constrain_size: bool,
    /// `scaleAt`: world distance where scale is 1.0 (0: disabled).
    pub(crate) scale_at: f32,
    /// `scaleMin` / `scaleMax`: distance-scaling clamp bounds.
    pub(crate) scale_min: f32,
    pub(crate) scale_max: f32,
    /// `maxDistance`: hide past this view-axis depth in world units (0: unlimited).
    pub(crate) max_distance: f32,
    /// `lod`: `[near, far]` thresholds in world units for `data-lod-{near,mid,far}`.
    pub(crate) lod: [f32; 2],
    /// `anchorPin`: it keeps the world point its target had when it was
    /// first seen, so it stays where a hit landed and outlives the entity.
    pub(crate) pin: bool,
    /// The point a pinned node keeps; `None` until its target is first seen.
    pub(crate) pinned: Option<[f32; 3]>,
    /// `flyTo`: the UI node it flies to from where it is anchored, by
    /// its `name` (an index into the tree's names).
    pub(crate) fly: Option<u32>,
    /// `flyTime`: the flight's seconds.
    pub(crate) fly_time: f32,
    /// `flyDelay`: seconds it rests where it is anchored first.
    pub(crate) fly_delay: f32,
    /// `flyArc`: CSS px its path rises above the straight line at the
    /// middle of the flight (negative dips).
    pub(crate) fly_arc: f32,
    /// The UI time it was first shown with somewhere to fly; `None` until
    /// then.
    pub(crate) fly_from: Option<f64>,
    /// Its `arrive` fired.
    pub(crate) arrived: bool,
    /// The last sighting, `None` when there was none (no camera, a dead
    /// entity).
    pub(crate) seen: Option<Sighting>,
    /// Pinned to the surface's edge: its side (0 top, 1 right, 2 bottom,
    /// 3 left).
    pub(crate) edge: Option<u8>,
    /// Continuous bearing angle (radians, 0 up, clockwise) from the clamped
    /// anchor's center toward its offscreen target; `None` while on-screen.
    pub(crate) edge_angle: Option<f32>,
    /// Resolved physical side after `autoFlip` for `Node` popups (0 top, 1 right, 2 bottom, 3 left).
    pub(crate) side: Option<u8>,
    /// Behind geometry at the last tick.
    pub(crate) occluded: bool,
    pub(crate) at: [f32; 2],
    pub(crate) shown: bool,
    /// Shown where the tick's end placed it ([`Tree::place_anchors`]).
    pub(crate) ticked: bool,
    /// Last distance scale applied at settle/paint, to detect scale-only changes.
    pub(crate) last_scale: f32,
    /// Last applied floating layout constraints `(min_w, max_w, max_h)`.
    pub(crate) last_constraints: [Option<f32>; 3],
    /// Physical 3D diegetic size `[width, height]` in world units (`height == 0` preserves aspect).
    pub(crate) world_size: Option<[f32; 2]>,
    /// World-space surface normal `[nx, ny, nz]` for a 3D diegetic panel (`None` billboards).
    pub(crate) world_normal: Option<[f32; 3]>,
    /// Resolved 3D diegetic plane projection for this frame.
    pub(crate) plane: Option<crate::view::WorldPlane>,
    /// Resolved screen-space affine `1 / z_view` for `Occlusion::Depth | DepthFade`.
    pub(crate) depth_inv_z: Option<[f32; 3]>,
}

impl El {
    /// Its anchor when it is out of flow on a target.
    pub(super) fn anchored(&self) -> Option<&Anchor> {
        self.anchor.as_deref().filter(|a| a.target.is_some())
    }
}

impl Anchor {
    pub(crate) fn new() -> Anchor {
        Anchor {
            target: None,
            lift: [0.0; 3],
            occlusion: Occlusion::None,
            declutter: Declutter::None,
            priority: 0.0,
            clamp: false,
            margin: [CLAMP_MARGIN; 4],
            safe_area: SafeArea::Safe,
            placement: None,
            offset: 4.0,
            flip: true,
            match_width: false,
            constrain_size: false,
            scale_at: 0.0,
            scale_min: 0.5,
            scale_max: 1.5,
            max_distance: 0.0,
            lod: [0.0; 2],
            pin: false,
            pinned: None,
            fly: None,
            fly_time: FLY_TIME,
            fly_delay: 0.0,
            fly_arc: 0.0,
            fly_from: None,
            arrived: false,
            seen: None,
            edge: None,
            edge_angle: None,
            side: None,
            occluded: false,
            at: [0.0; 2],
            shown: false,
            ticked: false,
            last_scale: 1.0,
            last_constraints: [None; 3],
            world_size: None,
            world_normal: None,
            plane: None,
            depth_inv_z: None,
        }
    }

    /// Combined 4-sided `[top, right, bottom, left]` clamping margins including
    /// the configured safe-area or HUD-band insets.
    pub(crate) fn effective_margins(&self, safe: [f32; 4], hud: [f32; 4]) -> [f32; 4] {
        let base = match self.safe_area {
            SafeArea::Safe => safe,
            SafeArea::Hud => hud,
            SafeArea::None => [0.0; 4],
        };
        [
            base[0] + self.margin[0],
            base[1] + self.margin[1],
            base[2] + self.margin[2],
            base[3] + self.margin[3],
        ]
    }

    /// Its opacity over what it inherits.
    pub(crate) fn alpha(&self) -> f32 {
        if self.occluded && self.occlusion == Occlusion::Fade {
            OCCLUDED_ALPHA
        } else {
            1.0
        }
    }

    /// Distance-based scale factor when `scale_at > 0` and a positive depth is known.
    pub(crate) fn dist_scale(&self) -> f32 {
        if self.scale_at > 0.0
            && let Some(s) = self.seen
            && s.depth > 1e-4
        {
            let lo = self.scale_min.max(0.01);
            let hi = self.scale_max.max(lo);
            (self.scale_at / s.depth).clamp(lo, hi)
        } else {
            1.0
        }
    }
}

impl Tree {
    /// Places each anchored node: `project` gives
    /// what the camera sees of its target lifted by its world offset, and
    /// whether geometry stands in front of it when the last argument asks
    /// (a node with `occlusion`); `None` (no camera, a dead entity) hides
    /// it, its subtree and its accessibility nodes, as a target off the
    /// screen or behind the camera does unless it is edge-clamped. Where
    /// it lands is settled after layout ([`Tree::present`]): clamped to
    /// the edge, then decluttered. Allocates nothing unless a node's
    /// `data-clamped`, `data-edge-*` or `data-occluded` changes.
    pub fn place_anchors(
        &mut self,
        project: impl FnMut(AnchorTarget, [f32; 3], bool) -> Option<Sighting>,
    ) {
        self.place(project, true);
    }

    /// [`Tree::place_anchors`] on a frame drawn between ticks, from the
    /// drawn camera and the targets' drawn places, so an anchored node
    /// stays on what it is anchored to as that moves. Only the nodes the
    /// tick's end showed move: a dead entity's stays hidden, and what
    /// occludes them is the tick's (it is never asked).
    pub fn follow_anchors(
        &mut self,
        project: impl FnMut(AnchorTarget, [f32; 3], bool) -> Option<Sighting>,
    ) {
        self.place(project, false);
    }

    fn place(
        &mut self,
        mut project: impl FnMut(AnchorTarget, [f32; 3], bool) -> Option<Sighting>,
        tick: bool,
    ) {
        let els = &self.els;
        self.anchored
            .retain(|&e| !els[e as usize].dead && els[e as usize].anchored().is_some());
        let (w, h) = self.size;
        for k in 0..self.anchored.len() {
            let e = self.anchored[k];
            let el = &self.els[e as usize];
            let a = *el.anchor.as_deref().expect("an anchored node");
            if !tick && !a.ticked {
                continue;
            }
            let target = a.target.expect("an anchored node");
            if matches!(target, AnchorTarget::Node(_)) {
                continue;
            }
            let ask = tick && matches!(a.occlusion, Occlusion::Fade | Occlusion::Hide);
            let seen = match a.pinned.filter(|_| a.pin) {
                Some(p) => project(AnchorTarget::Point(p), a.lift, ask),
                None => project(target, a.lift, ask),
            };
            let pinned = a.pinned.or(seen.filter(|_| a.pin && tick).map(|s| s.world));
            let in_range = seen.is_some_and(|s| a.max_distance <= 0.0 || s.depth <= a.max_distance);
            let seen = seen.filter(|_| in_range);
            // Measure the drawn box for ALL world anchors (when laid out) so
            // unclamped anchors cull by bounding box rather than center point.
            let drawn = if self.paints > 0 {
                self.anchor_box(e)
            } else {
                [0.0; 4]
            };
            let [ox, oy, bw, bh] = drawn;
            let on = seen.is_some_and(|s| {
                if s.behind {
                    return false;
                }
                if bw > 0.0 && bh > 0.0 {
                    let x0 = s.at[0] + ox;
                    let y0 = s.at[1] + oy;
                    x0 + bw > 0.0 && x0 < w && y0 + bh > 0.0 && y0 < h
                } else {
                    s.at[0] >= 0.0 && s.at[1] >= 0.0 && s.at[0] <= w && s.at[1] <= h
                }
            });
            let eff_margins = a.effective_margins(self.safe_insets, self.hud_insets);
            let edge = seen
                .filter(|_| a.clamp)
                .and_then(|s| clamp_edge(s, drawn, eff_margins, w, h));
            let occluded = if tick {
                ask && edge.is_none() && seen.is_some_and(|s| s.occluded)
            } else {
                a.occluded
            };
            let visible_seen = seen.filter(|_| on || edge.is_some());
            let lod = a.lod;
            let (lod_near, lod_mid, lod_far) = match visible_seen {
                Some(s) if lod[0] > 0.0 && lod[1] > lod[0] => (
                    s.depth <= lod[0],
                    s.depth > lod[0] && s.depth <= lod[1],
                    s.depth > lod[1],
                ),
                Some(s) if lod[0] > 0.0 => (s.depth <= lod[0], false, s.depth > lod[0]),
                Some(s) if lod[1] > 0.0 => (false, s.depth <= lod[1], s.depth > lod[1]),
                _ => (false, false, false),
            };
            let a = self.els[e as usize].anchor.as_mut().expect("anchored");
            a.seen = visible_seen;
            a.pinned = pinned;
            a.edge = edge;
            a.occluded = occluded;
            if tick {
                a.ticked = a.seen.is_some();
            }
            self.mark(e, "clamped", edge.is_some());
            for (side, name) in ["edge-top", "edge-right", "edge-bottom", "edge-left"]
                .into_iter()
                .enumerate()
            {
                self.mark(e, name, edge == Some(side as u8));
            }
            self.mark(e, "occluded", occluded);
            self.mark(e, "lod-near", lod_near);
            self.mark(e, "lod-mid", lod_mid);
            self.mark(e, "lod-far", lod_far);
        }
        self.refresh_data();
    }

    /// Turns `e`'s engine-set `data-<name>` on or off. Returns `true` if changed.
    pub(super) fn mark(&mut self, e: u32, name: &str, on: bool) -> bool {
        let attrs = &mut self.els[e as usize].attrs;
        match (attrs.binary_search_by(|a| (**a).cmp(name)), on) {
            (Err(at), true) => attrs.insert(at, name.into()),
            (Ok(at), false) => drop(attrs.remove(at)),
            _ => return false,
        }
        self.mark_data_smart(e);
        true
    }

    /// Anchored `e`'s drawn box from its top left, as its transform
    /// (`-translate-x-1/2`, a scale) moves it: x and y offsets, width and
    /// height, CSS px.
    pub(super) fn anchor_box(&self, e: u32) -> [f32; 4] {
        let el = &self.els[e as usize];
        let b = self.arena.box_of(el.node);
        let mut t = self.motion.skin(el.node, &el.record.skin).transform;
        if let Some(a) = el.anchored() {
            let ds = a.dist_scale();
            t.scale = [t.scale[0] * ds, t.scale[1] * ds];
        }
        let [a, b2, c, d, tx, ty] = affine(&t, [0.0, 0.0, b.w, b.h]);
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for [x, y] in [[0.0, 0.0], [b.w, 0.0], [0.0, b.h], [b.w, b.h]] {
            let (sx, sy) = (a * x + c * y + tx, b2 * x + d * y + ty);
            r = [r[0].min(sx), r[1].min(sy), r[2].max(sx), r[3].max(sy)];
        }
        [r[0], r[1], r[2] - r[0], r[3] - r[1]]
    }

    /// Anchored `e`'s resting box from its top left (ignoring transient
    /// entrance/exit motion transforms), used for `AnchorTarget::Node`
    /// floating popups so `starting:scale-95` / `starting:translate-y-*`
    /// transitions animate smoothly into their settled position without
    /// cancellation or mid-entrance `autoFlip` jitter.
    fn resting_anchor_box(&self, e: u32) -> [f32; 4] {
        let el = &self.els[e as usize];
        let b = self.arena.box_of(el.node);
        let t = el.record.skin.transform;
        if t.is_identity() {
            return [0.0, 0.0, b.w, b.h];
        }
        let [a, b2, c, d, tx, ty] = affine(&t, [0.0, 0.0, b.w, b.h]);
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for [x, y] in [[0.0, 0.0], [b.w, 0.0], [0.0, b.h], [b.w, b.h]] {
            let (sx, sy) = (a * x + c * y + tx, b2 * x + d * y + ty);
            r = [r[0].min(sx), r[1].min(sy), r[2].max(sx), r[3].max(sy)];
        }
        [r[0], r[1], r[2] - r[0], r[3] - r[1]]
    }

    /// Applies floating layout constraints (`matchTriggerWidth` and
    /// `availableSize` max-width/max-height) onto an anchored popup's Taffy
    /// style when they change.
    fn apply_anchor_constraints(
        &mut self,
        e: u32,
        min_w: Option<f32>,
        max_w: Option<f32>,
        max_h: Option<f32>,
    ) {
        let next = [min_w, max_w, max_h];
        let prev = self.els[e as usize]
            .anchor
            .as_deref()
            .map_or([None; 3], |a| a.last_constraints);
        let close = |a: Option<f32>, b: Option<f32>| match (a, b) {
            (None, None) => true,
            (Some(x), Some(y)) => (x - y).abs() < 0.5,
            _ => false,
        };
        if close(prev[0], next[0]) && close(prev[1], next[1]) && close(prev[2], next[2]) {
            return;
        }
        if let Some(a) = self.els[e as usize].anchor.as_deref_mut() {
            a.last_constraints = next;
        }
        let el = &self.els[e as usize];
        let mut s = taffy::Style::from(&el.record.layout_in(self.safe_insets, self.hud_insets));
        s.position = taffy::Position::Absolute;
        if el.hidden > 0 {
            s.display = taffy::Display::None;
        }
        let raw_len = |v: taffy::LengthPercentageAuto| -> Option<f32> {
            let raw = v.into_raw();
            (raw.tag() == taffy::CompactLength::LENGTH_TAG).then(|| raw.value())
        };
        if let Some(mw) = min_w {
            let cur = raw_len(s.min_size.width).unwrap_or(0.0);
            s.min_size.width = taffy::LengthPercentageAuto::length(cur.max(mw));
        }
        if let Some(xw) = max_w {
            let cur = raw_len(s.max_size.width).unwrap_or(f32::INFINITY);
            s.max_size.width = taffy::LengthPercentageAuto::length(cur.min(xw).max(0.0));
        }
        if let Some(xh) = max_h {
            let cur = raw_len(s.max_size.height).unwrap_or(f32::INFINITY);
            s.max_size.height = taffy::LengthPercentageAuto::length(cur.min(xh).max(0.0));
        }
        self.arena
            .set_style(el.node, rune_taffy::CompactStyle::from(&s));
    }

    /// Where each anchored node lands this frame, after layout:
    /// - UI-node popups (`AnchorTarget::Node`) run native Floating middleware
    ///   (`placement` + `autoFlip` + cross-axis `shift` + `availableSize` +
    ///   `matchTriggerWidth`) against the trigger's transformed screen bounds
    ///   (`drawn_box`) and 4-sided safe/HUD margins, never sliding over their
    ///   own trigger.
    /// - Edge-clamped world anchors pin inside 4-sided safe margins on the ray
    ///   from the safe box center toward the target.
    /// - Decluttering world anchors stack upward (falling back downward if
    ///   hitting the top safe inset) or hide when no space fits.
    pub(super) fn settle_anchors(&mut self) {
        let (w, h) = self.size;
        let rtl = self.rtl;
        let mut order = std::mem::take(&mut self.anchor_order);
        let mut placed = std::mem::take(&mut self.anchor_placed);
        order.clear();
        placed.clear();
        // A marker kept on the screen stays clear of the controls a thumb is
        // on. What only passes them is where its point is, under them.
        if self.anchored.iter().any(|&e| {
            let el = &self.els[e as usize];
            !el.dead
                && el
                    .anchored()
                    .is_some_and(|a| a.clamp && !matches!(a.target, Some(AnchorTarget::Node(_))))
        }) {
            placed.extend((self.input.zone_els.iter()).filter_map(|&z| self.touch_control_box(z)));
        }
        let controls = placed.len();
        // HUD bands and docks opt their occupied, visible boxes into the
        // same placement pass. Hidden descendants and empty bands reserve
        // nothing; no geometry is inferred from their decorative paint.
        placed.extend(self.els.iter().enumerate().filter_map(|(e, el)| {
            if el.dead
                || el.anchored().is_some()
                || !el.attrs.iter().any(|a| &**a == "anchor-obstacle")
            {
                return None;
            }
            self.drawn_box(e as u32)
                .filter(|r| r[2] > 0.0 && r[3] > 0.0)
        }));
        let keepouts = placed.len();
        order.extend(self.anchored.iter().copied().filter(|&e| {
            let el = &self.els[e as usize];
            !el.dead && el.anchored().is_some()
        }));

        // Refresh UI-node anchor trigger boxes from live transformed screen bounds.
        let mut trigger_boxes: Vec<(u32, Option<[f32; 4]>)> = Vec::new();
        for &e in &order {
            let Some(&Anchor {
                target: Some(AnchorTarget::Node(n)),
                lift,
                ..
            }) = self.els[e as usize].anchored()
            else {
                continue;
            };
            let tbox = self
                .named(&self.names[n as usize])
                .filter(|&t| t != e)
                .and_then(|t| self.drawn_box(t));
            trigger_boxes.push((e, tbox));
            let seen = tbox.map(|[x, y, bw, bh]| Sighting {
                at: [x + lift[0] * bw, y + lift[1] * bh],
                ..Sighting::default()
            });
            let a = self.els[e as usize].anchor.as_mut().expect("anchored");
            (a.seen, a.edge, a.occluded, a.ticked) = (seen, None, false, seen.is_some());
        }

        let key = |e: u32| {
            let a = self.els[e as usize].anchor.as_deref().expect("anchored");
            (a.priority, a.seen.map_or(f32::MAX, |s| s.depth))
        };
        order.sort_unstable_by(|&x, &y| {
            let ((px, dx), (py, dy)) = (key(x), key(y));
            py.total_cmp(&px).then(dx.total_cmp(&dy)).then(x.cmp(&y))
        });

        for &e in &order {
            let a = *self.els[e as usize].anchor.as_deref().expect("anchored");
            let [ox, oy, bw, bh] =
                if matches!(a.target, Some(AnchorTarget::Node(_))) && a.placement.is_some() {
                    self.resting_anchor_box(e)
                } else {
                    self.anchor_box(e)
                };
            let eff_margins = a.effective_margins(self.safe_insets, self.hud_insets);
            let [mt, mr, mb, ml] = eff_margins;
            let mut shown = a.seen.is_some() && !(a.occluded && a.occlusion == Occlusion::Hide);
            let mut at = a.seen.map_or(a.at, |s| s.at);
            let mut resolved_side: Option<u8> = None;

            let mut new_plane: Option<crate::view::WorldPlane> = None;
            if shown
                && a.edge.is_none()
                && !matches!(a.target, Some(AnchorTarget::Node(_)))
                && let (Some([wm, hm]), Some(view), Some(s)) =
                    (a.world_size, self.world_view, a.seen)
            {
                let node = self.els[e as usize].node;
                let b = self.arena.box_of(node);
                if b.w > 0.0 && b.h > 0.0 {
                    let hm_eff = if hm > 0.0 { hm } else { wm * (b.h / b.w) };
                    let center =
                        og_core::glam::Vec3::from(s.world) + og_core::glam::Vec3::from(a.lift);
                    new_plane = view.project_plane(
                        center,
                        a.world_normal.map(og_core::glam::Vec3::from),
                        [wm, hm_eff],
                        [b.w, b.h],
                        [w, h],
                    );
                }
                if new_plane.is_none() {
                    shown = false;
                }
            }
            if matches!(a.target, Some(AnchorTarget::Node(_))) {
                let tbox = trigger_boxes
                    .iter()
                    .find_map(|&(id, tb)| (id == e).then_some(tb))
                    .flatten();
                if shown && let (Some(placement), Some([tx, ty, tw, th])) = (a.placement, tbox) {
                    let left = ml;
                    let top = mt;
                    let right = (w - mr).max(left);
                    let bottom = (h - mb).max(top);
                    let offset = a.offset;

                    // Resolve logical Start/End to physical Left/Right.
                    let pref_side = match placement.side {
                        PlacementSide::Start => {
                            if rtl {
                                PlacementSide::Right
                            } else {
                                PlacementSide::Left
                            }
                        }
                        PlacementSide::End => {
                            if rtl {
                                PlacementSide::Left
                            } else {
                                PlacementSide::Right
                            }
                        }
                        other => other,
                    };

                    let avail_bottom = (bottom - (ty + th + offset)).max(0.0);
                    let avail_top = ((ty - offset) - top).max(0.0);
                    let avail_right = (right - (tx + tw + offset)).max(0.0);
                    let avail_left = ((tx - offset) - left).max(0.0);

                    // Native `autoFlip`: flip to opposite side if preferred side
                    // overflows and the opposite side has strictly more room.
                    let side = if a.flip {
                        match pref_side {
                            PlacementSide::Bottom
                                if bh > avail_bottom && avail_top > avail_bottom =>
                            {
                                PlacementSide::Top
                            }
                            PlacementSide::Top if bh > avail_top && avail_bottom > avail_top => {
                                PlacementSide::Bottom
                            }
                            PlacementSide::Right
                                if bw > avail_right && avail_left > avail_right =>
                            {
                                PlacementSide::Left
                            }
                            PlacementSide::Left if bw > avail_left && avail_right > avail_left => {
                                PlacementSide::Right
                            }
                            other => other,
                        }
                    } else {
                        pref_side
                    };

                    resolved_side = Some(match side {
                        PlacementSide::Top => 0,
                        PlacementSide::Right => 1,
                        PlacementSide::Bottom => 2,
                        PlacementSide::Left => 3,
                        _ => 2,
                    });

                    // Available size along chosen side (never encroaching on trigger).
                    let (avail_w, avail_h) = match side {
                        PlacementSide::Bottom => ((right - left).max(0.0), avail_bottom),
                        PlacementSide::Top => ((right - left).max(0.0), avail_top),
                        PlacementSide::Right => (avail_right, (bottom - top).max(0.0)),
                        PlacementSide::Left => (avail_left, (bottom - top).max(0.0)),
                        _ => ((right - left).max(0.0), (bottom - top).max(0.0)),
                    };

                    if a.match_width || a.constrain_size {
                        let min_w = a.match_width.then_some(tw.min(avail_w));
                        let max_w = a.constrain_size.then_some(avail_w);
                        let max_h = a.constrain_size.then_some(avail_h);
                        self.apply_anchor_constraints(e, min_w, max_w, max_h);
                    }

                    // Cross-axis alignment (RTL-aware for horizontal cross-axis) + shift.
                    let align_h = |align: PlacementAlign| -> f32 {
                        let physical = match align {
                            PlacementAlign::Start if rtl => PlacementAlign::End,
                            PlacementAlign::End if rtl => PlacementAlign::Start,
                            other => other,
                        };
                        match physical {
                            PlacementAlign::Start => tx,
                            PlacementAlign::End => tx + tw - bw,
                            PlacementAlign::Center => tx + (tw - bw) * 0.5,
                        }
                    };
                    let align_v = |align: PlacementAlign| -> f32 {
                        match align {
                            PlacementAlign::Start => ty,
                            PlacementAlign::End => ty + th - bh,
                            PlacementAlign::Center => ty + (th - bh) * 0.5,
                        }
                    };
                    let shift_axis = |pos: f32, size: f32, lo: f32, hi: f32| -> f32 {
                        if a.clamp {
                            pos.min(hi - size).max(lo)
                        } else {
                            pos
                        }
                    };

                    // Place on the chosen side; shift ONLY along the cross axis so
                    // popups NEVER slide back over their own trigger!
                    let (px, py) = match side {
                        PlacementSide::Bottom => (
                            shift_axis(align_h(placement.align), bw, left, right),
                            ty + th + offset,
                        ),
                        PlacementSide::Top => (
                            shift_axis(align_h(placement.align), bw, left, right),
                            ty - offset - bh,
                        ),
                        PlacementSide::Right => (
                            tx + tw + offset,
                            shift_axis(align_v(placement.align), bh, top, bottom),
                        ),
                        PlacementSide::Left => (
                            tx - offset - bw,
                            shift_axis(align_v(placement.align), bh, top, bottom),
                        ),
                        _ => (tx, ty + th + offset),
                    };
                    at = [px - ox, py - oy];
                } else if shown {
                    // Legacy lift-based UI-node anchor: honor CSS margins
                    // (e.g. `mt-4` breathing gap below a spotlight target),
                    // then apply 4-sided safe clamping when `clamp="edge"`.
                    let m = self.arena.margin_of(self.els[e as usize].node, w);
                    at[0] += m[0] - m[2];
                    at[1] += m[1] - m[3];
                    if a.clamp {
                        let shift = |x: f32, size: f32, lo: f32, hi: f32| x.min(hi - size).max(lo);
                        at = [
                            shift(at[0] + ox, bw, ml, w - mr) - ox,
                            shift(at[1] + oy, bh, mt, h - mb) - oy,
                        ];
                    }
                }
            } else if let Some(s) = a.seen.filter(|_| a.edge.is_some()) {
                at = clamped(s, [ox, oy, bw, bh], eff_margins, w, h);
            } else if shown && new_plane.is_none() && a.declutter != Declutter::None {
                let top_bound = self.safe_insets[0];
                let bottom_bound = (h - self.safe_insets[2]).max(top_bound);
                let orig = [at[0] + ox, at[1] + oy, bw, bh];
                let mut r = orig;
                // Pass 1: stack upward (respecting top safe area).
                for _ in keepouts..=placed.len() {
                    let Some(p) = placed[keepouts..]
                        .iter()
                        .find(|p| overlaps(p, &r, DECLUTTER_GAP))
                    else {
                        break;
                    };
                    if a.declutter == Declutter::Hide {
                        shown = false;
                        break;
                    }
                    r[1] = p[1] - DECLUTTER_GAP - bh;
                }
                let up_ok = shown
                    && r[1] >= top_bound
                    && !placed[keepouts..]
                        .iter()
                        .any(|p| overlaps(p, &r, DECLUTTER_GAP));
                if !up_ok && shown && a.declutter == Declutter::Stack {
                    // Pass 2: downward fallback when top safe area blocks stacking up.
                    let mut down = orig;
                    for _ in keepouts..=placed.len() {
                        let Some(p) = placed[keepouts..]
                            .iter()
                            .find(|p| overlaps(p, &down, DECLUTTER_GAP))
                        else {
                            break;
                        };
                        down[1] = p[1] + p[3] + DECLUTTER_GAP;
                    }
                    if down[1] + bh <= bottom_bound
                        && !placed[keepouts..]
                            .iter()
                            .any(|p| overlaps(p, &down, DECLUTTER_GAP))
                    {
                        r = down;
                    } else {
                        shown = false;
                    }
                } else if !up_ok {
                    shown = false;
                }
                if shown {
                    at[1] = r[1] - oy;
                }
            }

            if shown && new_plane.is_none() && !matches!(a.target, Some(AnchorTarget::Node(_))) {
                let count = if a.declutter == Declutter::None {
                    keepouts
                } else {
                    placed.len()
                };
                let from = if a.clamp { 0 } else { controls };
                let r = [at[0] + ox, at[1] + oy, bw, bh];
                if placed[from..keepouts]
                    .iter()
                    .any(|p| overlaps(p, &r, DECLUTTER_GAP))
                {
                    let [st, sr, sb, sl] = if a.clamp {
                        eff_margins
                    } else {
                        self.safe_insets
                    };
                    let bounds = [sl, st, w - sr, h - sb];
                    if let Some(r) = nearest_free(r, bounds, &placed[from..count]) {
                        at = [r[0] - ox, r[1] - oy];
                    } else {
                        shown = false;
                    }
                }
                if shown && a.declutter != Declutter::None {
                    placed.push([at[0] + ox, at[1] + oy, bw, bh]);
                }
            }

            // A flying node leaves where it is anchored for its `flyTo`
            // node: centre to centre, eased, over an arc. Reduced motion
            // keeps it where it is anchored and arrives on time.
            let mut flight = None;
            if shown
                && let Some(n) = a.fly
                && let Some([dx, dy, dw, dh]) = self
                    .named(&self.names[n as usize])
                    .filter(|&t| t != e)
                    .and_then(|t| self.drawn_box(t))
            {
                let from = a.fly_from.unwrap_or(self.time);
                let t = (((self.time - from) as f32 - a.fly_delay) / a.fly_time.max(1e-3))
                    .clamp(0.0, 1.0);
                let q = if self.effects.reduced {
                    t.floor()
                } else {
                    t * t * (3.0 - 2.0 * t)
                };
                let half = [ox + bw * 0.5, oy + bh * 0.5];
                let to = [dx + dw * 0.5, dy + dh * 0.5];
                at = [
                    at[0] + (to[0] - half[0] - at[0]) * q,
                    at[1] + (to[1] - half[1] - at[1]) * q - a.fly_arc * 4.0 * q * (1.0 - q),
                ];
                flight = Some((from, t >= 1.0, to));
            }

            let el = &mut self.els[e as usize];
            let a = el.anchor.as_deref_mut().expect("anchored");
            if let Some((from, landed, to)) = flight {
                a.fly_from = Some(from);
                if landed && !a.arrived {
                    a.arrived = true;
                    if el.listens & Event::Arrive.bit() != 0 {
                        self.events
                            .push(Fired::at(el.js, Event::Arrive, to[0], to[1]));
                    }
                }
            }
            let new_inv_z = if shown
                && a.edge.is_none()
                && matches!(a.occlusion, Occlusion::Depth | Occlusion::DepthFade)
            {
                new_plane.map(|pl| pl.inv_z).or_else(|| {
                    a.seen
                        .filter(|s| s.depth > 1e-4)
                        .map(|s| [0.0, 0.0, 1.0 / s.depth])
                })
            } else {
                None
            };
            let ds = a.dist_scale();
            let shown_changed = shown != a.shown;
            let depth_changed = a.depth_inv_z != new_inv_z;
            let plane_mode_changed = a.plane.is_some() != new_plane.is_some();
            if shown_changed
                || depth_changed
                || plane_mode_changed
                || at != a.at
                || (ds - a.last_scale).abs() > 1e-4
                || a.plane != new_plane
            {
                (a.shown, a.at, a.last_scale, a.plane, a.depth_inv_z) =
                    (shown, at, ds, new_plane, new_inv_z);
                self.sem.place(el.node, shown.then_some(at));
                if shown_changed || depth_changed || plane_mode_changed {
                    self.paint = true;
                } else {
                    self.anchor_xf_dirty = true;
                }
            }
            if resolved_side != a.side {
                a.side = resolved_side;
                for (side_idx, name) in ["side-top", "side-right", "side-bottom", "side-left"]
                    .into_iter()
                    .enumerate()
                {
                    self.mark(e, name, resolved_side == Some(side_idx as u8));
                }
            }
            // An obstacle may push a clamped label past its target. Its
            // arrow follows the final placement, not the pre-avoidance edge,
            // both for discrete `data-edge-*` states and continuous `edge_angle`.
            let a = self.els[e as usize]
                .anchor
                .as_deref_mut()
                .expect("anchored");
            if a.edge.is_some()
                && let Some(s) = a.seen
            {
                let dx = s.at[0] - (at[0] + ox + bw * 0.5);
                let dy = s.at[1] - (at[1] + oy + bh * 0.5);
                let edge = if dx.abs() > dy.abs() {
                    if dx > 0.0 { 1 } else { 3 }
                } else if dy > 0.0 {
                    2
                } else {
                    0
                };
                let angle = if dx != 0.0 || dy != 0.0 {
                    og_core::math::atan2(dx, -dy)
                } else {
                    0.0
                };
                let angle_changed = a.edge_angle.is_none_or(|prev| (prev - angle).abs() > 1e-4);
                a.edge = Some(edge);
                a.edge_angle = Some(angle);
                if angle_changed {
                    self.anchor_xf_dirty = true;
                }
                for (side, name) in ["edge-top", "edge-right", "edge-bottom", "edge-left"]
                    .into_iter()
                    .enumerate()
                {
                    self.mark(e, name, side == edge as usize);
                }
            } else if a.edge_angle.take().is_some() {
                self.anchor_xf_dirty = true;
            }
        }
        self.anchor_order = order;
        self.anchor_placed = placed;
    }

    /// Continuous offscreen bearing angle (radians, 0 up, clockwise) of `e` or
    /// its nearest edge-clamped anchored ancestor; `None` while on-screen.
    pub(super) fn anchor_edge_angle(&self, mut e: u32) -> Option<f32> {
        while e != NONE {
            let el = &self.els[e as usize];
            if let Some(a) = el.anchored() {
                return a.edge_angle;
            }
            e = el.parent;
        }
        None
    }

    /// The anchored nodes' world targets, for the host to ask which
    /// entities they need (a node anchored to a UI node is the tree's).
    pub fn anchor_targets(&self) -> impl Iterator<Item = AnchorTarget> + '_ {
        self.anchored
            .iter()
            .filter_map(|&e| self.els[e as usize].anchored().and_then(|a| a.target))
            .filter(|t| !matches!(t, AnchorTarget::Node(_)))
    }

    /// The index of `name` among the names node anchors target.
    pub(crate) fn name_index(&mut self, name: &str) -> u32 {
        match self.names.iter().position(|n| **n == *name) {
            Some(i) => i as u32,
            None => {
                self.names.push(name.into());
                self.names.len() as u32 - 1
            }
        }
    }

    /// Updates element `e`'s `name` prop and keeps `named_els` in sync for O(1) lookup.
    pub(super) fn set_el_name(&mut self, e: u32, next: &str) {
        let prev = self.input.per.get(e as usize).map(|p| p.name.clone());
        if prev.as_deref() == Some(next) {
            return;
        }
        if let Some(old) = prev
            && !old.is_empty()
            && let Some(list) = self.named_els.get_mut(&old)
        {
            list.retain(|&id| id != e);
            if list.is_empty() {
                self.named_els.remove(&old);
            }
        }
        if let Some(per) = self.input.per.get_mut(e as usize) {
            per.name = next.into();
        }
        if !next.is_empty() {
            let list = self.named_els.entry(next.into()).or_default();
            if let Err(pos) = list.binary_search(&e) {
                list.insert(pos, e);
            }
        }
    }

    /// Removes `e` from `named_els` when `e` is freed.
    pub(super) fn clear_el_name(&mut self, e: u32) {
        if let Some(old) = self.input.per.get(e as usize).map(|p| p.name.clone())
            && !old.is_empty()
            && let Some(list) = self.named_els.get_mut(&old)
        {
            list.retain(|&id| id != e);
            if list.is_empty() {
                self.named_els.remove(&old);
            }
        }
    }

    /// The live node `name` names: the last made of those that carry it (`O(1)`).
    pub(super) fn named(&self, name: &str) -> Option<u32> {
        if name.is_empty() {
            return None;
        }
        let list = self.named_els.get(name)?;
        list.iter()
            .rev()
            .copied()
            .find(|&e| self.els.get(e as usize).is_some_and(|el| !el.dead))
    }

    /// What on-screen control `z` draws, as a box on the screen: a zone wider
    /// than its stick, or one that draws nothing, is no more than its ink.
    /// None for a control that itself stands on a point of the world.
    fn touch_control_box(&self, z: u32) -> Option<[f32; 4]> {
        use og_ui_model::UiZoneKind::{Button, Pad, Stick};
        let (kind, _) = self.input.per(z)?.zone.as_ref()?;
        let mut up = z;
        while up != NONE {
            if self.els[up as usize].anchored().is_some() {
                return None;
            }
            up = self.els[up as usize].arena_parent;
        }
        matches!(kind, Stick | Pad | Button)
            .then(|| self.ink_box(z))
            .flatten()
    }

    /// The box round what `e` and everything in it draw.
    fn ink_box(&self, e: u32) -> Option<[f32; 4]> {
        let own = self.draws(e as usize).then(|| self.drawn_box(e)).flatten();
        let inner = self.els[e as usize].children.iter();
        own.into_iter()
            .chain(inner.filter_map(|&c| self.ink_box(c)))
            .filter(|r| r[2] > 0.0 && r[3] > 0.0)
            .reduce(|a, b| {
                let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
                let (x1, y1) = (
                    (a[0] + a[2]).max(b[0] + b[2]),
                    (a[1] + a[3]).max(b[1] + b[3]),
                );
                [x, y, x1 - x, y1 - y]
            })
    }

    /// `e`'s transformed screen-space bounding box `[x, y, w, h]`, composing
    /// its own and every ancestor's live `transform` (including motion) on
    /// top of its laid-out position BEFORE paint (zero 1-frame lag).
    pub(super) fn drawn_box(&self, e: u32) -> Option<[f32; 4]> {
        let size = |c: u32| {
            let n = self.els[c as usize].node;
            self.arena.box_of(n)
        };
        // Collect visible chain from root/anchor down to `e`.
        let mut chain: Vec<u32> = Vec::new();
        let mut c = e;
        loop {
            let el = &self.els[c as usize];
            if el.dead
                || el.hidden > 0
                || el.record.hidden
                || el.record.layout.display() == taffy::Display::None
            {
                return None;
            }
            if let Some(a) = el.anchored() {
                a.shown.then_some(())?;
                chain.push(c);
                break;
            }
            chain.push(c);
            if el.arena_parent == NONE {
                break;
            }
            c = el.arena_parent;
        }
        // Walk top-down accumulating layout origin and composed 2D affine.
        let mut m = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
        let mut has_xf = false;
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let mut last_b = size(e);
        for &node_e in chain.iter().rev() {
            let el = &self.els[node_e as usize];
            let b = size(node_e);
            if let Some(a) = el.anchored() {
                x = a.at[0];
                y = a.at[1];
            } else if el.arena_parent == NONE {
                x = b.x;
                y = b.y;
            } else {
                let [sx, sy] = self.moved_by(node_e);
                x += b.x - sx;
                y += b.y - sy;
            }
            let mut t = self.motion.skin(el.node, &el.record.skin).transform;
            if let Some(a) = el.anchored() {
                let ds = a.dist_scale();
                t.scale = [t.scale[0] * ds, t.scale[1] * ds];
            }
            if let Some((k, by)) = self.shrink_of(node_e) {
                t.scale = [t.scale[0] * k, t.scale[1] * k];
                t.translate = [t.translate[0] + by[0], t.translate[1] + by[1]];
            }
            if !t.is_identity() {
                let local = affine(&t, [x, y, b.w, b.h]);
                m = mul_affine(m, local);
                has_xf = true;
            }
            last_b = b;
        }
        if !has_xf {
            return Some([x, y, last_b.w, last_b.h]);
        }
        let [a, b2, c2, d, tx, ty] = m;
        let mut r = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for [px, py] in [
            [x, y],
            [x + last_b.w, y],
            [x, y + last_b.h],
            [x + last_b.w, y + last_b.h],
        ] {
            let (sx, sy) = (a * px + c2 * py + tx, b2 * px + d * py + ty);
            r = [r[0].min(sx), r[1].min(sy), r[2].max(sx), r[3].max(sy)];
        }
        Some([r[0], r[1], r[2] - r[0], r[3] - r[1]])
    }

    /// Turns each spotlight's `data-lit` on while the node it names shows,
    /// off otherwise: whether any changed.
    pub(super) fn mark_lit(&mut self) -> bool {
        let (els, per) = (&self.els, &self.input.per);
        self.spotlights.retain(|&e| {
            !els[e as usize].dead && per.get(e as usize).is_some_and(|p| !p.spotlight.is_empty())
        });
        let mut changed = false;
        for k in 0..self.spotlights.len() {
            let e = self.spotlights[k];
            let lit = self.hole(e).is_some();
            changed |= self.mark(e, "lit", lit);
        }
        changed
    }

    /// The box spotlight `e` lights (its `spotlight` node's), when it
    /// names one that shows, and that node's corner radii: the hole is its
    /// border box, rounded as it is.
    pub(super) fn hole(&self, e: u32) -> Option<([f32; 4], [f32; 4])> {
        let name = &self.input.per.get(e as usize)?.spotlight;
        let t = self.named(name).filter(|&t| t != e)?;
        let b = self.drawn_box(t)?;
        let node = self.els[t as usize].node;
        let skin = self.motion.skin(node, &self.els[t as usize].record.skin);
        Some((b, radii(skin.radius, b[2], b[3])))
    }

    /// Whether (x, y) is in spotlight `e`'s hole, the rounded box its
    /// shade is drawn around (a press in a corner outside the arc is the
    /// shade's); `None` when it lights nothing.
    pub(super) fn in_hole(&self, e: u32, x: f32, y: f32) -> Option<bool> {
        let ([hx, hy, hw, hh], r) = self.hole(e)?;
        let at = [x - hx - hw / 2.0, y - hy - hh / 2.0];
        Some(og_draw::paint::round_box_distance(at, [hw / 2.0, hh / 2.0], r) < 0.0)
    }
}

/// Compose two 2D affine matrices `m1 * m2`, each `[a, b, c, d, tx, ty]`.
fn mul_affine(m1: [f32; 6], m2: [f32; 6]) -> [f32; 6] {
    let [a1, b1, c1, d1, tx1, ty1] = m1;
    let [a2, b2, c2, d2, tx2, ty2] = m2;
    [
        a1 * a2 + c1 * b2,
        b1 * a2 + d1 * b2,
        a1 * c2 + c1 * d2,
        b1 * c2 + d1 * d2,
        a1 * tx2 + c1 * ty2 + tx1,
        b1 * tx2 + d1 * ty2 + ty1,
    ]
}

/// Whether `a` and `b` (x, y, w, h) come nearer than `gap`.
fn overlaps(a: &[f32; 4], b: &[f32; 4], gap: f32) -> bool {
    a[0] < b[0] + b[2] + gap
        && b[0] < a[0] + a[2] + gap
        && a[1] < b[1] + b[3] + gap
        && b[1] < a[1] + a[3] + gap
}

/// Nearest collision-free rectangle inside the safe bounds. A closest
/// point is either the original coordinate or on an obstacle's edge.
/// At each x, merge the forbidden y intervals instead of retesting every
/// Cartesian candidate against every obstacle: O(K² log K), not O(K³).
fn nearest_free(r: [f32; 4], bounds: [f32; 4], occupied: &[[f32; 4]]) -> Option<[f32; 4]> {
    let [x, y, w, h] = r;
    let [left, top, right, bottom] = bounds;
    if right - left < w || bottom - top < h {
        return None;
    }
    let xs = std::iter::once(x).chain(
        occupied
            .iter()
            .flat_map(|p| [p[0] - w - DECLUTTER_GAP, p[0] + p[2] + DECLUTTER_GAP]),
    );
    let mut best = None;
    let mut distance = f32::INFINITY;
    let mut blocked = Vec::with_capacity(occupied.len());
    for xx in xs {
        let xx = xx.clamp(left, right - w);
        blocked.clear();
        blocked.extend(
            occupied
                .iter()
                .filter(|p| xx < p[0] + p[2] + DECLUTTER_GAP && p[0] < xx + w + DECLUTTER_GAP)
                .map(|p| (p[1] - h - DECLUTTER_GAP, p[1] + p[3] + DECLUTTER_GAP)),
        );
        blocked.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut consider = |low: f32, high: f32| {
            if low > high {
                return;
            }
            let yy = y.clamp(low, high);
            let dx = xx - x;
            let dy = yy - y;
            let d = dx * dx + dy * dy;
            if d < distance {
                best = Some([xx, yy, w, h]);
                distance = d;
            }
        };
        let mut low = top;
        for &(start, end) in &blocked {
            if end <= low {
                continue;
            }
            consider(low, start.min(bottom - h));
            low = low.max(end);
            if low > bottom - h {
                break;
            }
        }
        consider(low, bottom - h);
    }
    best
}

/// An edge-clamped node's ray from the 4-sided safe area center toward its
/// sighting's box center, returning `(center, dir, tx, ty)` where `tx`/`ty`
/// are the positive ray fractions to the safe inner box edges.
fn clamp_line(
    s: Sighting,
    drawn: [f32; 4],
    margins: [f32; 4],
    w: f32,
    h: f32,
) -> ([f32; 2], [f32; 2], f32, f32) {
    let [ox, oy, bw, bh] = drawn;
    let [mt, mr, mb, ml] = margins;
    let left = ml + bw * 0.5;
    let right = (w - mr - bw * 0.5).max(left);
    let top = mt + bh * 0.5;
    let bottom = (h - mb - bh * 0.5).max(top);
    let c = [(left + right) * 0.5, (top + bottom) * 0.5];
    let hx = (right - left) * 0.5;
    let hy = (bottom - top) * 0.5;
    let mut d = [
        s.at[0] + ox + bw * 0.5 - c[0],
        s.at[1] + oy + bh * 0.5 - c[1],
    ];
    if d == [0.0, 0.0] {
        d = [0.0, 1.0];
    }
    let room = |half: f32, run: f32| {
        if run == 0.0 {
            f32::INFINITY
        } else {
            half.max(0.0) / run.abs()
        }
    };
    (c, d, room(hx, d[0]), room(hy, d[1]))
}

/// The side of the surface (0 top, 1 right, 2 bottom, 3 left) an
/// edge-clamped node with 4-sided margins `[t, r, b, l]` pins to, or `None`
/// while its drawn box stays inside the margins.
fn clamp_edge(s: Sighting, drawn: [f32; 4], margins: [f32; 4], w: f32, h: f32) -> Option<u8> {
    let (_, d, tx, ty) = clamp_line(s, drawn, margins, w, h);
    if !s.behind && tx >= 1.0 && ty >= 1.0 {
        return None;
    }
    Some(match tx < ty {
        true if d[0] > 0.0 => 1,
        true => 3,
        false if d[1] > 0.0 => 2,
        false => 0,
    })
}

/// An edge-clamped node's top left: its box centre on the line from the
/// 4-sided safe area centre toward its target, where the line leaves the
/// margins (as a waypoint pins in Unreal's and Unity's HUD guides).
fn clamped(s: Sighting, drawn: [f32; 4], margins: [f32; 4], w: f32, h: f32) -> [f32; 2] {
    let (c, d, tx, ty) = clamp_line(s, drawn, margins, w, h);
    let t = if s.behind {
        tx.min(ty)
    } else {
        tx.min(ty).min(1.0)
    };
    let [ox, oy, bw, bh] = drawn;
    [
        c[0] + d[0] * t - ox - bw / 2.0,
        c[1] + d[1] * t - oy - bh / 2.0,
    ]
}
