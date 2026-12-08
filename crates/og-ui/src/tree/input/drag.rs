//! Pointer and keyboard drag-and-drop (`draggable`, `dropTarget`, `dropAccept`).

use super::*;

/// A node being dragged, or a press on one not yet past the slop.
#[derive(Clone, Copy)]
pub(super) struct Drag {
    pub(super) src: u32,
    /// Where the press went down.
    pub(super) from: (f32, f32),
    /// UI clock time when the press went down (touch scroll vs drag disambiguation).
    pub(super) down_at: f64,
    /// Picked up: past the slop, or by a key.
    pub(super) live: bool,
    /// Carried by the keys (or an assistive technology): focus moves it.
    pub(super) keys: bool,
    /// Drop target currently under the carried node (`NONE` when none).
    pub(super) over: u32,
}

/// Minimum touch hold time (s) before a drag along an ancestor scroller's
/// active scroll axis activates instead of scrolling.
const TOUCH_DRAG_HOLD: f64 = 0.18;

/// How far a mouse press moves before it drags (a finger's is the pan's).
const DRAG_SLOP: f32 = 4.0;
/// Edge auto-scroll hot zone inside a scroller while dragging (CSS px).
const DRAG_EDGE_PX: f32 = 48.0;
/// Maximum per-frame auto-scroll speed near a scroller edge (CSS px).
const DRAG_EDGE_MAX_STEP: f32 = 10.0;

/// Whether a `dropAccept` pattern list matches `draggable` payload `data`.
/// Empty `accept` matches everything. Tokens (space or comma separated) match
/// exact strings, `"*"`, wildcard prefixes (`"item:*"`), colon prefixes
/// (`"card:"`), or tag prefixes followed by `:` or `/` (`"weapon"` matches
/// `"weapon"` and `"weapon:axe"`, not `"weaponry"`).
fn accepts_drag(accept: &str, data: &str) -> bool {
    if accept.is_empty() {
        return true;
    }
    accept
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|pat| !pat.is_empty())
        .any(|pat| {
            pat == "*"
                || pat == data
                || pat
                    .strip_suffix('*')
                    .is_some_and(|prefix| data.starts_with(prefix))
                || (pat.ends_with(':') && data.starts_with(pat))
                || data
                    .strip_prefix(pat)
                    .is_some_and(|rest| rest.starts_with(':') || rest.starts_with('/'))
        })
}

impl Tree {
    /// Whether drop target `target` accepts drag source `src` under its `dropAccept` filter.
    pub(in crate::tree) fn accepts_drop(&self, target: u32, src: u32) -> bool {
        let Some(tp) = self.input.per(target) else {
            return false;
        };
        if tp.drop_accept.is_empty() {
            return true;
        }
        let Some(sp) = self.input.per(src) else {
            return false;
        };
        accepts_drag(&tp.drop_accept, &sp.drag)
    }

    /// The `draggable` node `e` is in, itself first (NONE: none).
    pub(super) fn drag_up(&self, mut e: u32) -> u32 {
        while e != NONE {
            if self.input.per(e).is_some_and(|p| !p.drag.is_empty()) && !self.disabled(e) {
                return e;
            }
            e = self.els[e as usize].parent;
        }
        NONE
    }

    /// The `dropTarget` node `e` is in that accepts the active drag (if any),
    /// itself first (NONE: none).
    pub(super) fn drop_up(&self, mut e: u32) -> u32 {
        let active_src = self.input.drag.map(|d| d.src);
        while e != NONE {
            if self.input.per(e).is_some_and(|p| !p.drop.is_empty())
                && !self.disabled(e)
                && active_src.is_none_or(|src| self.accepts_drop(e, src))
            {
                return e;
            }
            e = self.els[e as usize].parent;
        }
        NONE
    }

    pub(super) fn drop_at(&self, x: f32, y: f32) -> u32 {
        self.drop_up(self.hit_where(x, y, |el| el.js != NONE))
    }

    pub(in crate::tree) fn centre(&self, e: u32) -> (f32, f32) {
        let Some(&(x, y, ..)) = self.abs.get(e as usize) else {
            return (0.0, 0.0);
        };
        let b = self.arena.box_of(self.els[e as usize].node);
        (x + b.w / 2.0, y + b.h / 2.0)
    }

    fn drag_box(&self, e: u32) -> Option<og_api::wire::UiRect> {
        let &(x, y, ..) = self.abs.get(e as usize)?;
        let b = self.arena.box_of(self.els[e as usize].node);
        Some(og_api::wire::UiRect {
            x,
            y,
            width: b.w,
            height: b.h,
        })
    }

    /// Fires a drag event on `e` when it listens.
    fn fire_drag(&mut self, e: u32, event: OpEvent, x: f32, y: f32, key: &str, value: Box<str>) {
        let el = &self.els[e as usize];
        if el.listens & event.bit() != 0 {
            let mut f = Fired::at(el.js, event, x, y);
            f.key = key.into();
            f.value = value;
            if matches!(event, OpEvent::DragStart | OpEvent::Drop) {
                f.bounds = self.drag_box(e);
            }
            self.events.push(f);
        }
    }

    fn data_of(&self, e: u32) -> Box<str> {
        self.input
            .per(e)
            .map_or_else(Box::default, |p| p.drag.clone())
    }

    fn target_id(&self, t: u32) -> Box<str> {
        match t {
            NONE => Box::default(),
            t => self
                .input
                .per(t)
                .map_or_else(Box::default, |p| p.drop.clone()),
        }
    }

    /// A carried node is over target `t` (NONE: none): its source hears
    /// `dragmove` with the target's id and `data-drop-over` tracks `t`.
    pub(super) fn drag_over(&mut self, t: u32, x: f32, y: f32) {
        let Some(d) = self.input.drag else { return };
        let src = d.src;
        if d.over != t {
            let prev = d.over;
            if let Some(drag) = &mut self.input.drag {
                drag.over = t;
            }
            if prev != NONE && !self.els[prev as usize].dead {
                self.mark(prev, "drop-over", false);
            }
            if t != NONE && !self.els[t as usize].dead {
                self.mark(t, "drop-over", true);
            }
        }
        let (data, id) = (self.data_of(src), self.target_id(t));
        self.fire_drag(src, OpEvent::DragMove, x, y, &data, id);
    }

    fn pick_up(&mut self, src: u32, x: f32, y: f32) {
        self.set_state(src, PRESSED, true);
        self.mark(src, "dragging", true);
        let data = self.data_of(src);
        self.fire_drag(src, OpEvent::DragStart, x, y, &data, Box::default());
        self.sound(src, "select");
    }

    /// Scrolls the enclosing scroller near `(x, y)` when dragging close to its
    /// inner edges so players can drag items across long lists and grids.
    fn drag_auto_scroll(&mut self, x: f32, y: f32) {
        let mut s = self.hit_where(x, y, |_| true);
        while s != NONE && !self.scroller(s) {
            s = self.els[s as usize].parent;
        }
        if s == NONE {
            return;
        }
        let Some(&(sx, sy, ..)) = self.abs.get(s as usize) else {
            return;
        };
        let sb = self.arena.box_of(self.els[s as usize].node);
        let [il, it, ir, ib] = sb.inset;
        let left = sx + il;
        let top = sy + it;
        let right = sx + sb.w - ir;
        let bottom = sy + sb.h - ib;
        let edge_delta = |pos: f32, lo: f32, hi: f32| -> f32 {
            let span = (hi - lo).max(0.0);
            let zone = DRAG_EDGE_PX.min(span * 0.35);
            if zone <= 1.0 {
                return 0.0;
            }
            if pos < lo + zone {
                let t = ((lo + zone - pos) / zone).clamp(0.0, 1.0);
                -t * DRAG_EDGE_MAX_STEP
            } else if pos > hi - zone {
                let t = ((pos - (hi - zone)) / zone).clamp(0.0, 1.0);
                t * DRAG_EDGE_MAX_STEP
            } else {
                0.0
            }
        };
        let dx = edge_delta(x, left, right);
        let dy = edge_delta(y, top, bottom);
        if dx != 0.0 {
            let cur = self.scroll_at(s, true);
            self.scroll_to(s, true, cur + dx);
        }
        if dy != 0.0 {
            let cur = self.scroll_at(s, false);
            self.scroll_to(s, false, cur + dy);
        }
    }

    /// Which scroll axes (`[x, y]`) have a scrollable ancestor with overflow above `e`.
    fn scrollable_ancestor_axes(&self, mut e: u32) -> [bool; 2] {
        let mut axes = [false; 2];
        while e != NONE {
            e = self.els[e as usize].parent;
            if e != NONE && self.scroller(e) {
                let ext = self.extent(e);
                axes[0] |= ext[0] > 0.0;
                axes[1] |= ext[1] > 0.0;
            }
        }
        axes
    }

    /// The pointer moved while a press holds a `draggable`: past the slop
    /// it picks it up (the press then clicks nothing); once carried, each
    /// move reports the target under it and edge-scrolls enclosing scrollers.
    pub(super) fn drag_moved(&mut self, x: f32, y: f32) {
        let Some(d) = self.input.drag else { return };
        if d.keys {
            return;
        }
        if !d.live {
            if self.input.touch
                && self
                    .input
                    .finger
                    .as_ref()
                    .is_some_and(|f| matches!(f.mode, Touch::Pan { .. }))
            {
                self.input.drag = None;
                return;
            }
            let slop = if self.input.touch {
                TOUCH_SLOP
            } else {
                DRAG_SLOP
            };
            let (dx, dy) = (x - d.from.0, y - d.from.1);
            if dx * dx + dy * dy <= slop * slop {
                return;
            }
            if self.input.touch {
                let [sx, sy] = self.scrollable_ancestor_axes(d.src);
                let along_scroll =
                    (dx.abs() >= dy.abs() && sx) || (dy.abs() > dx.abs() && sy);
                if along_scroll && (self.time - d.down_at) < TOUCH_DRAG_HOLD {
                    return;
                }
            }
            self.cancel_press();
            if let Some(d) = &mut self.input.drag {
                d.live = true;
            }
            self.pick_up(d.src, x, y);
        }
        self.drag_auto_scroll(x, y);
        let t = self.drop_at(x, y);
        self.drag_over(t, x, y);
    }

    /// Puts the carried node down on target `t` (NONE: back where it
    /// was): the target hears `drop` with the node's data, the node
    /// `dragend` with the target's id ("" when put back).
    pub(super) fn put_down(&mut self, t: u32, x: f32, y: f32) {
        let Some(d) = self.input.drag.take() else {
            return;
        };
        let src = d.src;
        if !self.els[src as usize].dead {
            self.set_state(src, PRESSED, false);
            self.mark(src, "dragging", false);
        }
        if d.over != NONE && !self.els[d.over as usize].dead {
            self.mark(d.over, "drop-over", false);
        }
        let (data, id) = (self.data_of(src), self.target_id(t));
        if t != NONE {
            self.fire_drag(t, OpEvent::Drop, x, y, &data, Box::default());
            self.sound(t, "confirm");
        } else {
            self.sound(src, "cancel");
        }
        self.fire_drag(src, OpEvent::DragEnd, x, y, &data, id);
        // Drop targets are focus stops only while a node is carried.
        if d.keys && self.input.focus != NONE && !self.focusable(self.input.focus) {
            self.focus(src);
        }
    }

    /// Confirm or explicit grab on `e`: with a node carried by the keys, puts
    /// it down on the target `e` is in (else back); else walks up to the
    /// nearest `draggable` ancestor and picks it up when `explicit_grab` is
    /// true or `e` itself is not clickable (so clickable cards/tiles keep
    /// their primary press on Enter/Confirm and pick up via Shift+Enter or
    /// `grab`/`pickUp`).
    pub(super) fn carry_or_grab(&mut self, e: u32, explicit_grab: bool) -> bool {
        if e == NONE {
            return false;
        }
        match self.input.drag {
            Some(d) if d.live && d.keys => {
                let t = self.drop_up(e);
                let (x, y) = self.centre(e);
                self.put_down(t, x, y);
                true
            }
            Some(_) => false,
            None => {
                let src = self.drag_up(e);
                if src != NONE && (explicit_grab || !self.els[e as usize].clickable) {
                    self.input.drag = Some(Drag {
                        src,
                        from: self.centre(src),
                        down_at: self.time,
                        live: true,
                        keys: true,
                        over: NONE,
                    });
                    let (x, y) = self.centre(src);
                    self.pick_up(src, x, y);
                    true
                } else {
                    false
                }
            }
        }
    }

    /// Confirm (a key, the action or an assistive technology) on `e`.
    pub(super) fn carry(&mut self, e: u32) -> bool {
        self.carry_or_grab(e, false)
    }

    /// `e` is freed: a drag of it ends without events.
    pub(in crate::tree) fn forget_drag(&mut self, e: u32) {
        if let Some(d) = self.input.drag {
            if d.src == e {
                self.input.drag = None;
                if d.over != NONE && d.over != e && !self.els[d.over as usize].dead {
                    self.mark(d.over, "drop-over", false);
                }
            } else if d.over == e
                && let Some(drag) = &mut self.input.drag
            {
                drag.over = NONE;
            }
        }
    }
}
