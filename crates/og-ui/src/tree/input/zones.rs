//! On-screen touch control zones (`touchStick`, `touchPad`, `touchButton`,
//! `touchLook`, `touchCancel`) and read-only [`og_ui_model::UiInputSnapshot`]
//! export for `og-runtime`'s pre-tick `HostInputRouter`.

use super::*;
use og_ui_model::{
    Rect, UiCaptureRegion, UiInputSnapshot, UiLayer, UiTouchZone, UiZoneFeedback, UiZoneKind,
    hash_action_name,
};

impl Tree {
    /// Active on-screen touch zones after [`Tree::present`], in stacking paint
    /// order (back-to-front: later entries visually sit above earlier ones).
    /// Returns `None` when nothing changed since the previous call (zero alloc).
    pub fn take_zones(&mut self) -> Option<Vec<UiTouchZone>> {
        let mut k = 0;
        let mut changed = false;
        let mut was = std::mem::take(&mut self.input.zone_was);
        was.clear();
        was.extend_from_slice(&self.input.zone_from);
        if !self.input.zone_els.is_empty() {
            for i in 0..self.stacking.order.len() {
                let e = self.stacking.order[i] as usize;
                let Some(p) = self.input.per.get(e) else {
                    continue;
                };
                let Some((kind, action)) = &p.zone else {
                    continue;
                };
                let Some(&(x, y, true, _)) = self.abs.get(e) else {
                    self.input.per[e].zone_input = None;
                    continue;
                };
                let b = self.arena.box_of(self.els[e].node);
                // The ring its knob rides in sets how far a drag reaches: a
                // stick's ring, an aimed button's aim ring (0: the zone's).
                let ring = self.knob_ring(e as u32);
                let reach = if ring == NONE {
                    0.0
                } else {
                    let r = self.arena.box_of(self.els[ring as usize].node);
                    r.w.min(r.h) / 2.0
                };
                if self.els[e].dead
                    || self.disabled(e as u32)
                    || !self.reachable(e as u32)
                    || b.w <= 0.0
                    || b.h <= 0.0
                {
                    self.input.per[e].zone_input = None;
                    continue;
                }
                let synthetic = p.zone_input.map(|v| [v.x, v.y]);
                let (rect, scale) = self.shrunk_box(e as u32, Rect::new(x, y, b.w, b.h));
                let reach = reach * scale;
                let value = if p.zone_value == 0.0 {
                    1.0
                } else {
                    p.zone_value
                };
                let same = |z: &UiTouchZone| {
                    z.node_id == e as u32
                        && z.kind == *kind
                        && *z.action == **action
                        && z.floating == p.floating_stick
                        && z.synthetic_input == synthetic
                        && *z.aim_action == *p.aim
                        && z.rect == rect
                        && [z.dead_zone, z.reach, z.value] == [p.dead_zone, reach, value]
                };
                let next = || UiTouchZone {
                    node_id: e as u32,
                    action_hash: hash_action_name(action),
                    aim_action_hash: hash_action_name(&p.aim),
                    player: 0,
                    action: action.clone(),
                    aim_action: p.aim.clone(),
                    kind: *kind,
                    rect,
                    dead_zone: p.dead_zone,
                    reach,
                    value,
                    floating: p.floating_stick,
                    synthetic_input: synthetic,
                };
                match self.input.zone_from.get_mut(k) {
                    Some(f) => *f = e as u32,
                    None => self.input.zone_from.push(e as u32),
                }
                match self.input.zones.get_mut(k) {
                    Some(z) if same(z) => {}
                    Some(z) => {
                        *z = next();
                        changed = true;
                    }
                    None => {
                        self.input.zones.push(next());
                        changed = true;
                    }
                }
                k += 1;
            }
        }
        self.input.zone_from.truncate(k);
        for &e in &self.input.zone_els {
            if !self.input.zone_from.contains(&e)
                && let Some(p) = self.input.per.get_mut(e as usize)
            {
                p.zone_input = None;
            }
        }
        if self.input.zones.len() != k {
            self.input.zones.truncate(k);
            changed = true;
        }
        for &e in &was {
            if !self.input.zone_from.contains(&e) && !self.els[e as usize].dead {
                self.zone_state(e, false, [0.0; 2], [0.0; 2], [false; 2]);
            }
        }
        self.input.zone_was = was;
        self.refresh_data();
        changed.then(|| self.input.zones.clone())
    }

    /// Exports a read-only [`UiInputSnapshot`] in surface CSS pixels (scaled
    /// by `unit`) for `HostInputRouter` to consume before the next tick.
    pub fn export_input_snapshot(&self, unit: f32) -> UiInputSnapshot {
        let u = if unit > 0.0 && unit.is_finite() {
            unit
        } else {
            1.0
        };
        let editing = self.editing();
        let text_input_focused = editing.is_some();
        let text_input_composing = editing
            .and_then(|e| self.input.per(e))
            .is_some_and(|p| !p.composing.is_empty());
        let has_modal = !self.input.modals.is_empty();
        let modal_layer = has_modal.then_some(UiLayer::Modal);

        let mut capture_regions = Vec::new();
        let mut zones_below = self.input.zone_from.len();
        for &raw in self.stacking.order.iter().rev() {
            let e = raw as usize;
            if zones_below > 0 && self.input.zone_from[zones_below - 1] == raw {
                zones_below -= 1;
            }
            let el = &self.els[e];
            if el.dead || el.js == NONE || self.shown.get(e).is_some_and(|s| s.out || !s.touch) {
                continue;
            }
            // Interactive controls, scroll containers, pointer listeners, or active
            // modal roots capture pointers/wheel from the world underneath.
            let is_modal_root = self.input.modals.iter().any(|&(m, _)| m == raw);
            let pointer_bits = OpEvent::Press.bit()
                | OpEvent::Tap.bit()
                | OpEvent::PointerDown.bit()
                | OpEvent::LongPress.bit()
                | OpEvent::ContextMenu.bit()
                | OpEvent::Wheel.bit();
            let captures =
                el.clickable || el.scroller || (el.listens & pointer_bits != 0) || is_modal_root;
            if !captures {
                continue;
            }
            let Some(&(bx, by, shown, _)) = self.abs.get(e) else {
                continue;
            };
            if !shown || !self.reachable(raw) {
                continue;
            }
            let b = self.arena.box_of(el.node);
            if b.w <= 0.0 || b.h <= 0.0 {
                continue;
            }
            let all = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
            let [cx0, cy0, cx1, cy1] = match el.arena_parent {
                _ if el.anchored().is_some() => all,
                NONE => all,
                p => self.abs.get(p as usize).map_or(all, |a| a.3),
            };
            let skin = self.motion.skin(el.node, &el.record.skin);
            let radii = super::super::paint::radii(skin.radius, b.w, b.h);
            let scale_clip = |v: f32| if v.abs() > 1e20 { v } else { v * u };
            let inv_xf = match self.painted_xf(raw) {
                Some(xf) => match og_draw::paint::transform_inverse(&xf) {
                    Some(([ia, ib, ic, id, itx, ity, ig, ih], _)) => {
                        let inv_u = if u.abs() > 1e-6 { 1.0 / u } else { 1.0 };
                        [ia, ib, ic, id, itx * u, ity * u, ig * inv_u, ih * inv_u]
                    }
                    None => continue,
                },
                None => UiCaptureRegion::IDENTITY_INV_XF,
            };
            // Spotlight cutouts precede their owning shade/modal so clicks inside
            // the lit target pass through to the world underneath.
            if let Some(([hx, hy, hw, hh], hr)) = self.hole(raw) {
                capture_regions.push(UiCaptureRegion {
                    node_id: raw,
                    layer: if is_modal_root {
                        UiLayer::Modal
                    } else {
                        UiLayer::Hud
                    },
                    rect: [hx * u, hy * u, hw * u, hh * u],
                    clip: all,
                    inv_xf: UiCaptureRegion::IDENTITY_INV_XF,
                    radius: [hr[0] * u, hr[1] * u, hr[2] * u, hr[3] * u],
                    corner_shape: 0,
                    is_spotlight_hole: true,
                    reach: [0.0; 4],
                    zones_below,
                });
            }
            capture_regions.push(UiCaptureRegion {
                node_id: raw,
                layer: if is_modal_root {
                    UiLayer::Modal
                } else {
                    UiLayer::Hud
                },
                rect: [bx * u, by * u, b.w * u, b.h * u],
                clip: [
                    scale_clip(cx0),
                    scale_clip(cy0),
                    scale_clip(cx1),
                    scale_clip(cy1),
                ],
                inv_xf,
                radius: [radii[0] * u, radii[1] * u, radii[2] * u, radii[3] * u],
                corner_shape: skin.corner_shape,
                is_spotlight_hole: false,
                reach: if self.grows(e) && !el.disabled {
                    self.shows_in(raw).map(|v| v * u)
                } else {
                    [0.0; 4]
                },
                zones_below,
            });
        }

        let touch_zones = self
            .input
            .zones
            .iter()
            .map(|z| UiTouchZone {
                rect: Rect::new(
                    z.rect.x * u,
                    z.rect.y * u,
                    z.rect.width * u,
                    z.rect.height * u,
                ),
                reach: z.reach * u,
                ..z.clone()
            })
            .collect();

        UiInputSnapshot {
            unit: u,
            text_input_focused,
            text_input_composing,
            has_modal,
            modal_layer,
            capture_regions,
            touch_zones,
        }
    }

    /// Applies visual-only touch zone feedback returned from `HostInputRouter`
    /// (in surface CSS pixels, divided by `scale` tree units).
    pub fn apply_zone_feedback(&mut self, states: &[UiZoneFeedback], scale: f32) {
        let mut iter = states.iter();
        for k in 0..self.input.zone_from.len() {
            let e = self.input.zone_from[k];
            let zone = &self.input.zones[k];
            // Its knob moves in its own space, before what shrinks it.
            let rest = self.ring_centre(e);
            let (rest, drawn) = self.shrunk_box(e, Rect::new(rest[0], rest[1], 0.0, 0.0));
            let scale = scale * drawn;
            let (held, knob, value, centre, marks) = match iter.next() {
                Some(s) => (
                    s.held || s.pointer.is_some() || zone.synthetic_input.is_some(),
                    [s.knob_css[0] / scale, s.knob_css[1] / scale],
                    s.value_norm,
                    if s.pointer.is_some() && zone.floating {
                        [
                            s.centre_css[0] / scale - rest.x / drawn,
                            s.centre_css[1] / scale - rest.y / drawn,
                        ]
                    } else {
                        [0.0; 2]
                    },
                    [
                        s.aiming
                            || ((s.pointer.is_some() || zone.synthetic_input.is_some())
                                && !zone.aim_action.is_empty()),
                        s.cancel,
                    ],
                ),
                None => (false, [0.0; 2], [0.0; 2], [0.0; 2], [false; 2]),
            };
            if self.els[e as usize].dead {
                continue;
            }
            self.zone_state(e, held, knob, value, marks);
            if self.input.per[e as usize].stick_centre != centre {
                self.input.per[e as usize].stick_centre = centre;
                self.paint = true;
            }
        }
        self.refresh_data();
    }

    /// The element the knob in control `e` rides inside (the knob's
    /// parent), NONE when it has no knob.
    fn knob_ring(&self, e: u32) -> u32 {
        for &c in &self.els[e as usize].children {
            if self.input.per(c).is_some_and(|p| p.rides_knob) {
                return self.els[c as usize].parent;
            }
            let r = self.knob_ring(c);
            if r != NONE {
                return r;
            }
        }
        NONE
    }

    /// Where control `e`'s knob ring rests, surface tree units: its laid
    /// out centre, else the control's.
    fn ring_centre(&self, e: u32) -> [f32; 2] {
        let ring = match self.knob_ring(e) {
            NONE => e,
            r => r,
        };
        let (x, y, _, _) = self.abs.get(ring as usize).copied().unwrap_or_default();
        let b = self.arena.box_of(self.els[ring as usize].node);
        [x + b.w / 2.0, y + b.h / 2.0]
    }

    /// One control as `HostInputRouter` read it: whether a pointer holds it,
    /// its knob in tree units, the value it gives its action (y up) and its
    /// aiming and cancel marks.
    fn zone_state(
        &mut self,
        e: u32,
        held: bool,
        knob: [f32; 2],
        value: [f32; 2],
        [aiming, cancel]: [bool; 2],
    ) {
        self.mark(e, "aiming", aiming);
        self.mark(e, "cancel", cancel);
        // A thumb came down on it: the engine is still, the skin may answer.
        if held && !self.input.per(e).is_some_and(|p| p.states & PRESSED != 0) {
            self.sound(e, "touch");
        }
        self.set_state(e, PRESSED, held);
        let node = self.els[e as usize].node;
        if matches!(
            self.input.per[e as usize].zone,
            Some((UiZoneKind::Button, _))
        ) {
            self.sem
                .prop(node, "pressed", if held { "true" } else { "false" });
        } else {
            self.sem
                .prop(node, "valueText", &format!("{} {}", value[0], value[1]));
        }
        let p = &mut self.input.per[e as usize];
        if !held && p.stick_centre != [0.0; 2] {
            p.stick_centre = [0.0; 2];
            self.paint = true;
        }
        if p.knob != knob {
            p.knob = knob;
            self.paint = true;
        }
        let pad = held && matches!(p.zone, Some((UiZoneKind::Pad, _)));
        for (name, on) in [
            ("dir-up", value[1] > 0.0),
            ("dir-right", value[0] > 0.0),
            ("dir-down", value[1] < 0.0),
            ("dir-left", value[0] < 0.0),
        ] {
            self.mark(e, name, pad && on);
        }
    }

    /// The knob offset node `e` moves by at paint.
    pub(in crate::tree) fn knob_of(&self, e: u32) -> [f32; 2] {
        if let Some(p) = self.input.per(e)
            && p.floating_stick
        {
            return p.stick_centre;
        }
        if !self.input.per(e).is_some_and(|p| p.rides_knob) {
            return [0.0; 2];
        }
        let mut c = self.els[e as usize].parent;
        while c != NONE {
            if let Some(p) = self.input.per(c)
                && p.zone.is_some()
            {
                let radius = |el: u32| {
                    let b = self.arena.box_of(self.els[el as usize].node);
                    b.w.min(b.h) / 2.0
                };
                let ring = self.els[e as usize].parent;
                let room = (radius(ring) - radius(e)).max(0.0);
                let [x, y] = p.knob;
                let len = (x * x + y * y).sqrt();
                return if len > room {
                    [x / len * room, y / len * room]
                } else {
                    p.knob
                };
            }
            c = self.els[c as usize].parent;
        }
        [0.0; 2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classes::{Classes, Env};
    use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiListenOp, UiOp, UiPropOp, UiTextOp};

    fn test_tree() -> Tree {
        let mut tree = Tree::new();
        tree.resize(400.0, 400.0);
        let (classes, _) = Classes::new(None).unwrap();
        tree.set_resolver(Box::new(ClassesResolver::new(
            classes,
            Env {
                window: [400.0, 400.0],
                ..Env::default()
            },
        )));
        tree
    }

    #[test]
    fn take_zones_follows_stacking_paint_order_not_mutation_order() {
        let mut tree = test_tree();
        let mut fonts = Collection::new();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();

        // Node 1 is created/mutated FIRST with higher z-20; Node 2 is created
        // SECOND with lower z-10. Both overlap at the same box. Paint order
        // (back-to-front) must place z-10 ("back") before z-20 ("front").
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 1,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: "absolute left-0 top-0 w-24 h-24 z-20".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 1,
                name: "touchButton".into(),
                value: "front".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 1,
                before: u32::MAX,
            }),
            UiOp::Create(UiCreateOp {
                id: 2,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 2,
                text: "absolute left-0 top-0 w-24 h-24 z-10".into(),
            }),
            UiOp::SetProp(UiPropOp {
                id: 2,
                name: "touchButton".into(),
                value: "back".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 2,
                before: u32::MAX,
            }),
            // A button the interface draws between the two.
            UiOp::Create(UiCreateOp {
                id: 3,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 3,
                text: "absolute left-0 top-0 w-24 h-24 z-15".into(),
            }),
            UiOp::Listen(UiListenOp {
                id: 3,
                event: OpEvent::Press,
                on: true,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 3,
                before: u32::MAX,
            }),
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let zones = tree.take_zones().expect("zones changed");
        let names: Vec<&str> = zones.iter().map(|z| &*z.action).collect();
        assert_eq!(names, vec!["back", "front"]);
        let below = |tree: &Tree| {
            let regions = tree.export_input_snapshot(1.0).capture_regions;
            regions.iter().map(|r| r.zones_below).collect::<Vec<_>>()
        };
        assert_eq!(below(&tree), vec![1]);

        // Raising Node 2 above Node 1 (z-30 > z-20) flips emitted order cleanly.
        tree.apply(&[UiOp::SetClass(UiTextOp {
            id: 2,
            text: "absolute left-0 top-0 w-24 h-24 z-30".into(),
        })])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let zones = tree
            .take_zones()
            .expect("z-order change emits updated zones");
        let names: Vec<&str> = zones.iter().map(|z| &*z.action).collect();
        assert_eq!(names, vec!["front", "back"]);
        assert_eq!(below(&tree), vec![0]);
    }
}
