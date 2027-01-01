//! Pre-tick touch control zone resolution (`UiTouchZone` -> 16B fixed-point
//! [`NormalizedVirtualAction`] + visual-only [`UiZoneFeedback`]).
//!
//! Preserves reverse stacking paint-order z-order and exclusive per-pointer
//! ownership (`Button`/`Stick`/`Pad` claim before `Look`; `Cancel` targets
//! never claim pointers; topmost `Cancel` target wins).

use og_core::glam::Vec2;
use og_input::{
    InputSurface, MAX_POINTERS, NormalizedVirtualAction, Pointers, quantize_look_q8, quantize_q15,
};
use og_ui_model::{
    UiCaptureRegion, UiInputSnapshot, UiTouchZone, UiZoneFeedback, UiZoneKind, finger_reach,
};

use super::focus::hit_capture_region;

/// What a pointer that comes down somewhere takes.
#[derive(Clone, Copy, Debug)]
pub(super) enum Taken<'a> {
    /// A touch control, by its place in the snapshot's zones.
    Zone(usize),
    /// Something of the interface that answers a pointer.
    Region(&'a UiCaptureRegion),
}

/// What a pointer that comes down at `at` takes: the topmost thing there, a
/// touch control or what the interface drew over it; else the nearest one too
/// small for the `finger` that meant it; else a camera's drag, which is unseen
/// and so leaves the pointer to whatever is drawn there. None: the world.
pub(super) fn take(snapshot: &UiInputSnapshot, at: Vec2, finger: bool) -> Option<Taken<'_>> {
    let zones = &snapshot.touch_zones;
    let over = hit_capture_region(snapshot, at.x, at.y);
    let held = |z: &UiTouchZone| !matches!(z.kind, UiZoneKind::Look | UiZoneKind::Cancel);
    let on = zones
        .iter()
        .rposition(|z| held(z) && z.contains(at.x, at.y))
        .filter(|&k| over.is_none_or(|r| k >= r.zones_below));
    if let Some(taken) = on.map(Taken::Zone).or(over.map(Taken::Region)) {
        return Some(taken);
    }
    let mut near = None::<(Taken<'_>, f32)>;
    if finger {
        // Back to front, so that the one on top has a tie.
        let controls = zones.iter().enumerate().filter(|(_, z)| held(z));
        let controls = controls.map(|(k, z)| (Taken::Zone(k), z.near(at.x, at.y)));
        let regions = snapshot.capture_regions.iter().rev();
        let regions = regions.map(|r| (Taken::Region(r), finger_reach(r.reach, at.x, at.y)));
        for (taken, far) in controls.chain(regions) {
            if let Some(far) = far
                && near.is_none_or(|(_, least)| far <= least)
            {
                near = Some((taken, far));
            }
        }
    }
    near.map(|(taken, _)| taken).or_else(|| {
        zones
            .iter()
            .rposition(|z| z.kind == UiZoneKind::Look && z.contains(at.x, at.y))
            .map(Taken::Zone)
    })
}

/// Host-boundary touch zone sampler (lives outside ECS and `og-input`).
#[derive(Clone, Debug, Default)]
pub struct TouchZoneRouter {
    /// Previous sampled pointer positions for `UiZoneKind::Look` drag deltas.
    look_pointers: Vec<(u32, Vec2)>,
}

impl TouchZoneRouter {
    /// Samples all active `zones` (in back-to-front stacking paint order)
    /// against `pointers`, `claimed` telling the one a held pointer that came
    /// down at a point has, and returns:
    /// 1. Deterministic 16B fixed-point [`NormalizedVirtualAction`]s for
    ///    `og-input::ActionMap` (zero per-frame heap string allocations);
    /// 2. Visual-only [`UiZoneFeedback`]s for `og-ui::Tree::apply_zone_feedback`.
    pub fn resolve(
        &mut self,
        zones: &[UiTouchZone],
        pointers: &Pointers,
        surface: InputSurface,
        claimed: impl Fn(u32, Vec2) -> Option<usize>,
    ) -> (Vec<NormalizedVirtualAction>, Vec<UiZoneFeedback>) {
        let mut owner = [None::<usize>; MAX_POINTERS];
        for id in 0..MAX_POINTERS as u32 {
            if pointers.down(id) {
                owner[id as usize] = claimed(id, pointers.start(id));
            }
        }

        let mut feedback: Vec<UiZoneFeedback> = Vec::with_capacity(zones.len());
        let mut just_pressed: Vec<bool> = Vec::with_capacity(zones.len());
        let mut mouse_device: Vec<bool> = Vec::with_capacity(zones.len());

        for (k, z) in zones.iter().enumerate() {
            let pointer = (0..MAX_POINTERS as u32).find(|&id| owner[id as usize] == Some(k));
            let (mut fb, pressed, is_mouse) = sample_one(z, pointer, pointers, surface);
            if z.kind == UiZoneKind::Look
                && let Some(id) = fb.pointer
            {
                let previous = if pointers.is_pressed(id) {
                    pointers.start(id)
                } else {
                    self.look_pointers
                        .iter()
                        .find(|p| p.0 == id)
                        .map_or(pointers.position(id), |p| p.1)
                };
                let delta = pointers.position(id) - previous;
                fb.value_norm = [delta.x, -delta.y];
            }
            feedback.push(fb);
            just_pressed.push(pressed);
            mouse_device.push(is_mouse);
        }

        // An aimed button's finger over a cancel target: the button shows it,
        // its aim reads nothing, and every cancel target shows `aiming` while
        // any aimed button is held. Topmost overlapping cancel target wins.
        let aiming = zones.iter().zip(&feedback).any(|(z, s)| {
            z.kind == UiZoneKind::Button
                && !z.aim_action.is_empty()
                && (s.pointer.is_some() || z.synthetic_input.is_some())
        });
        for k in 0..zones.len() {
            let z = &zones[k];
            let Some(id) = feedback[k].pointer else {
                continue;
            };
            if z.kind != UiZoneKind::Button || z.aim_action.is_empty() {
                continue;
            }
            let at = pointers.position(id);
            let over = zones
                .iter()
                .rposition(|c| c.kind == UiZoneKind::Cancel && c.contains(at.x, at.y));
            if let Some(c) = over {
                feedback[c].cancel = true;
                feedback[k].cancel = true;
                feedback[k].aim_norm = [0.0, 0.0];
            }
        }
        for (z, s) in zones.iter().zip(&mut feedback) {
            s.aiming = aiming && z.kind == UiZoneKind::Cancel;
        }

        self.look_pointers.clear();
        if zones.iter().any(|z| z.kind == UiZoneKind::Look) {
            self.look_pointers.extend(
                (0..MAX_POINTERS as u32)
                    .filter(|&id| pointers.down(id))
                    .map(|id| (id, pointers.position(id))),
            );
        }

        // Emit compact 16-byte NormalizedVirtualAction records (zero string alloc).
        let mut actions = Vec::new();
        for (k, (z, fb)) in zones.iter().zip(&feedback).enumerate() {
            if z.kind == UiZoneKind::Cancel {
                continue;
            }
            let active = fb.held || fb.pointer.is_some() || z.synthetic_input.is_some();
            if !active && !just_pressed[k] {
                continue;
            }
            let mut flags = 0u8;
            if active {
                flags |= NormalizedVirtualAction::FLAG_HELD;
            }
            if fb.cancel {
                flags |= NormalizedVirtualAction::FLAG_CANCELLED;
            }
            if just_pressed[k] {
                flags |= NormalizedVirtualAction::FLAG_JUST_PRESSED;
            }
            if mouse_device[k] {
                flags |= NormalizedVirtualAction::FLAG_MOUSE_DEVICE;
            }
            if z.action_hash != 0 {
                let (kind, x_q15, y_q15) = match z.kind {
                    UiZoneKind::Look => (
                        NormalizedVirtualAction::KIND_LOOK,
                        quantize_look_q8(fb.value_norm[0]),
                        quantize_look_q8(fb.value_norm[1]),
                    ),
                    UiZoneKind::Stick => (
                        NormalizedVirtualAction::KIND_STICK,
                        quantize_q15(fb.value_norm[0]),
                        quantize_q15(fb.value_norm[1]),
                    ),
                    UiZoneKind::Pad => (
                        NormalizedVirtualAction::KIND_PAD,
                        quantize_q15(fb.value_norm[0]),
                        quantize_q15(fb.value_norm[1]),
                    ),
                    UiZoneKind::Button => (
                        NormalizedVirtualAction::KIND_BUTTON,
                        quantize_q15(fb.value_norm[0]),
                        quantize_q15(fb.value_norm[1]),
                    ),
                    UiZoneKind::Cancel => unreachable!(),
                };
                actions.push(NormalizedVirtualAction {
                    action_hash: z.action_hash,
                    player: z.player,
                    kind,
                    flags,
                    _pad: 0,
                    x_q15,
                    y_q15,
                });
            }
            if z.kind == UiZoneKind::Button
                && z.aim_action_hash != 0
                && active
                && !fb.cancel
                && (fb.aim_norm[0] != 0.0 || fb.aim_norm[1] != 0.0)
            {
                let mut aim_flags =
                    NormalizedVirtualAction::FLAG_HELD | NormalizedVirtualAction::FLAG_AIMING;
                if mouse_device[k] {
                    aim_flags |= NormalizedVirtualAction::FLAG_MOUSE_DEVICE;
                }
                actions.push(NormalizedVirtualAction {
                    action_hash: z.aim_action_hash,
                    player: z.player,
                    kind: NormalizedVirtualAction::KIND_STICK,
                    flags: aim_flags,
                    _pad: 0,
                    x_q15: quantize_q15(fb.aim_norm[0]),
                    y_q15: quantize_q15(fb.aim_norm[1]),
                });
            }
        }

        (actions, feedback)
    }
}

fn sample_one(
    z: &UiTouchZone,
    pointer: Option<u32>,
    pointers: &Pointers,
    surface: InputSurface,
) -> (UiZoneFeedback, bool, bool) {
    let centre0 = Vec2::from_array(z.centre());
    let mut fb = UiZoneFeedback {
        node_id: z.node_id,
        centre_css: centre0.to_array(),
        ..UiZoneFeedback::default()
    };
    let pointer = pointer.filter(|&id| pointers.down(id));
    if (pointer.is_none() && z.synthetic_input.is_none()) || z.kind == UiZoneKind::Cancel {
        return (fb, false, false);
    }
    let radius = if z.kind == UiZoneKind::Stick {
        z.effective_reach()
    } else {
        z.radius()
    };
    let mut centre = centre0;
    if let Some(id) = pointer
        && z.floating
        && z.kind == UiZoneKind::Stick
    {
        centre = pointers.start(id);
        fb.centre_css = centre.to_array();
    }
    let off = pointer.map_or_else(
        || {
            let aimed = z.kind == UiZoneKind::Button && !z.aim_action.is_empty();
            let scale = if aimed { z.effective_reach() } else { radius };
            z.synthetic_input
                .filter(|_| aimed || matches!(z.kind, UiZoneKind::Stick | UiZoneKind::Pad))
                .map_or(Vec2::ZERO, |raw| {
                    let v = Vec2::from_array(raw);
                    let v = v / v.abs().max_element().max(1.0);
                    Vec2::new(v.x, -v.y) * scale
                })
        },
        |id| pointers.position(id) - centre,
    );
    let d = Vec2::new(off.x, -off.y) / radius;
    let dz = |default: f32| {
        if z.dead_zone > 0.0 {
            z.dead_zone.min(0.95)
        } else {
            default
        }
    };
    let value = match z.kind {
        UiZoneKind::Button => Vec2::new(z.value, 0.0),
        UiZoneKind::Cancel => Vec2::ZERO,
        UiZoneKind::Look => {
            if pointer.is_none() {
                z.synthetic_input.map(Vec2::from_array).unwrap_or_default()
            } else {
                Vec2::ZERO
            }
        }
        UiZoneKind::Stick => {
            let len = d.length();
            let dz = dz(0.15);
            if len <= dz {
                Vec2::ZERO
            } else {
                d / len * ((len.min(1.0) - dz) / (1.0 - dz))
            }
        }
        UiZoneKind::Pad => {
            if d.length() <= dz(0.4) {
                Vec2::ZERO
            } else {
                const TAN_22_5: f32 = 0.414_213_57;
                let part = |a: f32, b: f32| {
                    if a.abs() > TAN_22_5 * b.abs() {
                        a.signum()
                    } else {
                        0.0
                    }
                };
                Vec2::new(part(d.x, d.y), part(d.y, d.x))
            }
        }
    };
    let pressed = pointer.is_some_and(|id| pointers.is_pressed(id));
    let is_mouse = pointer == Some(0) && !surface.is_coarse();
    fb.held = true;
    fb.pointer = pointer;
    let room = if z.kind == UiZoneKind::Button {
        z.effective_reach()
    } else {
        radius
    };
    let knob = if off.length() > room {
        off.normalize() * room
    } else {
        off
    };
    fb.knob_css = knob.to_array();
    if z.kind == UiZoneKind::Button && !z.aim_action.is_empty() {
        let a = Vec2::new(off.x, -off.y) / z.effective_reach();
        let (len, dz) = (a.length(), dz(0.15));
        fb.aim_norm = if len <= dz {
            [0.0, 0.0]
        } else {
            (a / len * ((len.min(1.0) - dz) / (1.0 - dz))).to_array()
        };
    }
    fb.value_norm = value.to_array();
    (fb, pressed, is_mouse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_ecs::{World, WorldDesc};
    use og_input::{
        ActionDesc, ActionKind, ActionMap, ActionState, InjectedInput, InputLayer, InputSink,
        PointerAction, PointerButton, SharedActions,
    };
    use og_ui_model::{Rect, hash_action_name};
    use std::sync::{Arc, Mutex};

    struct ZoneRig {
        world: World,
        layer: InputLayer,
        map: SharedActions,
        router: TouchZoneRouter,
        snapshot: UiInputSnapshot,
        feedback: Vec<UiZoneFeedback>,
    }

    impl ZoneRig {
        fn new(actions: &[ActionDesc], zones: Vec<UiTouchZone>) -> Self {
            let mut world = World::new(&WorldDesc::default()).unwrap();
            let mut layer = InputLayer::new();
            layer.attach(&mut world).unwrap();
            let map: SharedActions = Arc::new(Mutex::new(ActionMap::new()));
            og_input::install(&mut world, map.clone()).unwrap();
            for a in actions {
                map.lock().unwrap().define(a.clone()).unwrap();
            }
            Self {
                world,
                layer,
                map,
                router: TouchZoneRouter::default(),
                snapshot: UiInputSnapshot {
                    touch_zones: zones,
                    ..UiInputSnapshot::default()
                },
                feedback: Vec::new(),
            }
        }

        fn tick(&mut self, events: &[InjectedInput]) {
            for e in events {
                assert!(self.layer.inject(&mut self.world, e));
            }
            let pointers = *self.world.resource::<Pointers>().unwrap();
            let (virtual_actions, feedback) = self.router.resolve(
                &self.snapshot.touch_zones,
                &pointers,
                InputSurface::Coarse,
                |_, at| match take(&self.snapshot, at, true) {
                    Some(Taken::Zone(k)) => Some(k),
                    _ => None,
                },
            );
            self.feedback = feedback;
            self.map
                .lock()
                .unwrap()
                .set_virtual_actions(virtual_actions);
            self.world.step().unwrap();
            self.layer.end_tick(&mut self.world);
        }

        fn state(&self, name: &str) -> ActionState {
            self.map.lock().unwrap().state(name).unwrap()
        }
    }

    fn action(name: &str, kind: ActionKind) -> ActionDesc {
        ActionDesc {
            name: name.into(),
            kind,
            ..ActionDesc::default()
        }
    }

    fn zone(node_id: u32, action: &str, kind: UiZoneKind, rect: Rect) -> UiTouchZone {
        UiTouchZone {
            node_id,
            action_hash: hash_action_name(action),
            aim_action_hash: 0,
            player: 0,
            action: action.into(),
            aim_action: "".into(),
            kind,
            rect,
            dead_zone: 0.0,
            reach: 0.0,
            value: 1.0,
            floating: false,
            synthetic_input: None,
        }
    }

    fn pointer(id: u32, action: PointerAction, x: f32, y: f32) -> InjectedInput {
        InjectedInput::Pointer {
            id,
            action,
            x,
            y,
            button: PointerButton::Left,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        }
    }

    #[test]
    fn floating_stick_and_look_drag_work_with_two_fingers() {
        let defs = [
            action("move", ActionKind::Axis2),
            action("look", ActionKind::Axis2),
        ];
        let mut stick = zone(
            1,
            "move",
            UiZoneKind::Stick,
            Rect::new(0.0, 0.0, 100.0, 100.0),
        );
        stick.floating = true;
        stick.dead_zone = 0.2;
        let zones = vec![
            stick,
            zone(
                2,
                "look",
                UiZoneKind::Look,
                Rect::new(200.0, 0.0, 100.0, 100.0),
            ),
        ];
        let mut rig = ZoneRig::new(&defs, zones);
        rig.tick(&[
            pointer(0, PointerAction::Down, 20.0, 30.0),
            pointer(1, PointerAction::Down, 240.0, 60.0),
        ]);
        assert_eq!(rig.state("move").vector, Vec2::ZERO);
        assert_eq!(rig.state("look").vector, Vec2::ZERO);
        rig.tick(&[
            pointer(0, PointerAction::Move, 50.0, -10.0),
            pointer(1, PointerAction::Move, 253.0, 53.0),
        ]);
        assert!((rig.state("move").vector - Vec2::new(0.6, 0.8)).length() < 1e-3);
        assert_eq!(rig.state("look").vector, Vec2::new(13.0, 7.0));
    }

    #[test]
    fn two_buttons_drive_an_axis_both_ways_and_a_small_one_takes_the_finger_beside_it() {
        let mut less = zone(
            1,
            "steer",
            UiZoneKind::Button,
            Rect::new(100.0, 100.0, 30.0, 30.0),
        );
        less.value = -1.0;
        let more = zone(
            2,
            "steer",
            UiZoneKind::Button,
            Rect::new(136.0, 100.0, 30.0, 30.0),
        );
        let look = zone(
            3,
            "look",
            UiZoneKind::Look,
            Rect::new(0.0, 0.0, 400.0, 400.0),
        );
        let defs = [
            action("steer", ActionKind::Axis),
            action("look", ActionKind::Axis2),
        ];
        let mut rig = ZoneRig::new(&defs, vec![look, less, more]);
        // In each, in the gap nearer the first, nearer the second, and past
        // what 44 px reach.
        for (x, y, steer) in [
            (115.0, 115.0, -1.0),
            (151.0, 115.0, 1.0),
            (132.0, 115.0, -1.0),
            (134.0, 115.0, 1.0),
            (115.0, 94.0, -1.0),
            (115.0, 92.0, 0.0),
        ] {
            rig.tick(&[pointer(1, PointerAction::Down, x, y)]);
            assert_eq!(rig.state("steer").value, steer, "at {x}, {y}");
            rig.tick(&[pointer(1, PointerAction::Up, x, y)]);
        }
    }

    #[test]
    fn overlapping_touch_zones_honor_z_order_two_finger_look_and_topmost_cancel() {
        let defs = [
            action("back_btn", ActionKind::Button),
            action("front_btn", ActionKind::Button),
            action("look", ActionKind::Axis2),
            action("skill", ActionKind::Button),
            action("aim", ActionKind::Axis2),
        ];
        let mut skill = zone(
            4,
            "skill",
            UiZoneKind::Button,
            Rect::new(250.0, 250.0, 60.0, 60.0),
        );
        skill.aim_action = "aim".into();
        skill.aim_action_hash = hash_action_name("aim");
        skill.reach = 80.0;
        let zones = vec![
            zone(
                1,
                "look",
                UiZoneKind::Look,
                Rect::new(0.0, 0.0, 400.0, 400.0),
            ),
            zone(
                2,
                "back_btn",
                UiZoneKind::Button,
                Rect::new(50.0, 50.0, 100.0, 100.0),
            ),
            zone(
                3,
                "front_btn",
                UiZoneKind::Button,
                Rect::new(100.0, 50.0, 100.0, 100.0),
            ),
            skill,
            zone(
                5,
                "cancel_back",
                UiZoneKind::Cancel,
                Rect::new(200.0, 0.0, 100.0, 80.0),
            ),
            zone(
                6,
                "cancel_front",
                UiZoneKind::Cancel,
                Rect::new(200.0, 0.0, 100.0, 80.0),
            ),
        ];
        let mut rig = ZoneRig::new(&defs, zones);

        // 1. Overlapping buttons: press in overlap (120, 100) fires ONLY front_btn.
        rig.tick(&[pointer(1, PointerAction::Down, 120.0, 100.0)]);
        assert!(rig.state("front_btn").down);
        assert!(!rig.state("back_btn").down);
        assert_eq!(rig.state("look").vector, Vec2::ZERO);
        rig.tick(&[pointer(1, PointerAction::Up, 120.0, 100.0)]);

        // 2. Two-finger Look + Button without starving Look even when Button has lower id.
        rig.tick(&[
            pointer(2, PointerAction::Down, 20.0, 20.0),
            pointer(1, PointerAction::Down, 120.0, 100.0),
        ]);
        rig.tick(&[
            pointer(2, PointerAction::Move, 35.0, 10.0),
            pointer(1, PointerAction::Move, 125.0, 105.0),
        ]);
        assert!(rig.state("front_btn").down);
        assert_eq!(rig.state("look").vector, Vec2::new(15.0, 10.0));
        rig.tick(&[
            pointer(1, PointerAction::Up, 125.0, 105.0),
            pointer(2, PointerAction::Up, 35.0, 10.0),
        ]);

        // 3. Overlapping Cancel targets: topmost Cancel (index 5) claims cancel.
        rig.tick(&[pointer(1, PointerAction::Down, 280.0, 280.0)]);
        rig.tick(&[pointer(1, PointerAction::Move, 250.0, 40.0)]);
        assert!(!rig.feedback[4].cancel);
        assert!(rig.feedback[5].cancel);
        assert!(rig.feedback[3].cancel);
        rig.tick(&[pointer(1, PointerAction::Up, 250.0, 40.0)]);
        assert!(rig.state("skill").released && rig.state("skill").cancelled);
    }
}
