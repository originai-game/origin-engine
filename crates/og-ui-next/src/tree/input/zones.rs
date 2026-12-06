//! On-screen touch control zones (`touchStick`, `touchPad`, `touchButton`,
//! `touchLook`, `touchCancel`).

use super::*;

impl Tree {
    /// The on-screen controls' zones for og-input's action map
    /// ([`og_input::ActionMap::set_zones`]), after [`Tree::present`]: each
    /// shown, enabled control's box in surface px. `None` when none came,
    /// went, moved or changed since the last call; such a frame allocates
    /// nothing. A control that is no zone any more (disabled, hidden,
    /// gone) reads as let go: og-input no longer says so.
    pub fn take_zones(&mut self) -> Option<Vec<og_input::ControlZone>> {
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
                let same = |z: &og_input::ControlZone| {
                    z.kind == *kind
                        && *z.action == **action
                        && z.floating == p.floating_stick
                        && z.input == p.zone_input
                        && *z.aim == *p.aim
                        && [z.x, z.y, z.width, z.height, z.dead_zone, z.reach]
                            == [x, y, b.w, b.h, p.dead_zone, reach]
                };
                let next = || og_input::ControlZone {
                    action: action.to_string(),
                    kind: *kind,
                    x,
                    y,
                    width: b.w,
                    height: b.h,
                    dead_zone: p.dead_zone,
                    floating: p.floating_stick,
                    aim: p.aim.to_string(),
                    reach,
                    input: p.zone_input,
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

    /// What og-input read from each zone [`Tree::take_zones`] handed out,
    /// in that order (og-input's `ActionMap::zone_states`, surface px over
    /// `scale` tree units): a control held by any pointer is `active:`,
    /// its knob moves the nodes marked `knob` in it, as Unity's
    /// OnScreenStick draws from its control, and a held d-pad carries the
    /// way it reads as `data-dir-up|right|down|left` (two on a diagonal,
    /// none in its dead middle), which its classes read. An aimed button
    /// carries `data-aiming` while held and `data-cancel` while its finger
    /// is over a cancel target; a cancel target `data-aiming` while any
    /// aimed button is held and `data-cancel` while a finger is over it.
    pub fn zone_states<'a>(
        &mut self,
        states: impl IntoIterator<Item = &'a og_input::ZoneState>,
        scale: f32,
    ) {
        let mut states = states.into_iter();
        for k in 0..self.input.zone_from.len() {
            let e = self.input.zone_from[k];
            let zone = &self.input.zones[k];
            let (held, knob, value, centre, marks) = match states.next() {
                Some(s) => (
                    s.pointer.is_some() || zone.input.is_some(),
                    [s.knob.x / scale, s.knob.y / scale],
                    [s.value.x, s.value.y],
                    if s.pointer.is_some() && zone.floating {
                        // From where its ring rests to where the finger
                        // landed: the ring comes to the thumb.
                        let [rx, ry] = self.ring_centre(e);
                        [s.centre.x / scale - rx, s.centre.y / scale - ry]
                    } else {
                        [0.0; 2]
                    },
                    [
                        s.aiming
                            || ((s.pointer.is_some() || zone.input.is_some())
                                && !zone.aim.is_empty()),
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

    /// One control as og-input read it: whether a pointer holds it, its
    /// knob in tree units, the value it gives its action (y up) and its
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
        self.set_state(e, PRESSED, held);
        let node = self.els[e as usize].node;
        if matches!(
            self.input.per[e as usize].zone,
            Some((og_input::ZoneKind::Button, _))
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
        let pad = held && matches!(p.zone, Some((og_input::ZoneKind::Pad, _)));
        for (name, on) in [
            ("dir-up", value[1] > 0.0),
            ("dir-right", value[0] > 0.0),
            ("dir-down", value[1] < 0.0),
            ("dir-left", value[0] < 0.0),
        ] {
            self.mark(e, name, pad && on);
        }
    }

    /// The knob offset node `e` moves by at paint: its control's, when it
    /// is marked `knob`, held inside the ring it sits in (its parent's
    /// radius less the knob's, each half its box's smaller side; the
    /// control itself for a stick, an aimed button's aim ring): og-input
    /// keeps the finger's offset to the ring's edge, and the knob is drawn
    /// art.
    /// A floating stick itself moves its ring and subtree to the sampled
    /// centre at paint only; its laid-out activation box stays put.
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
    use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPropOp, UiTextOp};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn test_tree() -> Tree {
        let mut tree = Tree::new();
        tree.resize(400.0, 400.0);
        let (classes, _) = Classes::new(None).unwrap();
        let classes = Rc::new(RefCell::new(classes));
        tree.set_resolver(Box::new(move |c, s, states, data| {
            classes.borrow_mut().record_data(
                c,
                s,
                &Env {
                    window: [400.0, 400.0],
                    states,
                    ..Env::default()
                },
                data,
            )
        }));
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
        ])
        .unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
        let zones = tree.take_zones().expect("zones changed");
        let names: Vec<&str> = zones.iter().map(|z| z.action.as_str()).collect();
        assert_eq!(names, vec!["back", "front"]);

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
        let names: Vec<&str> = zones.iter().map(|z| z.action.as_str()).collect();
        assert_eq!(names, vec!["front", "back"]);
    }
}
