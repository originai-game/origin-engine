//! Gameplay actions over the input resources, end to end: keys injected
//! between ticks drive the actions a game defined, and action state is
//! world state, so a snapshot restored into a fresh world replays the rest
//! to the same states and hash.

use og_ecs::{World, WorldDesc};
use og_input::{
    ActionDesc, ActionKind, ActionMap, ActionState, Binding, InjectedInput, InputLayer, InputSink,
    KeyAction, Modifiers, SharedActions,
};
use std::sync::{Arc, Mutex};

struct Rig {
    world: World,
    layer: InputLayer,
    map: SharedActions,
}

impl Rig {
    fn new(actions: &[ActionDesc]) -> Rig {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        let mut layer = InputLayer::new();
        layer.attach(&mut world).unwrap();
        let map: SharedActions = Arc::new(Mutex::new(ActionMap::new()));
        og_input::install(&mut world, map.clone(), || None).unwrap();
        for a in actions {
            map.lock().unwrap().define(a.clone()).unwrap();
        }
        Rig { world, layer, map }
    }

    /// Delivers `events` between ticks, then runs one tick.
    fn tick(&mut self, events: &[InjectedInput]) {
        for e in events {
            assert!(self.layer.inject(&mut self.world, e), "refused: {e:?}");
        }
        self.world.step().unwrap();
        self.layer.end_tick(&mut self.world);
    }

    fn state(&self, name: &str) -> ActionState {
        self.map.lock().unwrap().state(name).unwrap()
    }
}

fn key(code: &str, action: KeyAction) -> InjectedInput {
    InjectedInput::Key {
        key: code.into(),
        action,
        modifiers: Modifiers::default(),
    }
}

fn down(code: &str) -> InjectedInput {
    key(code, KeyAction::Down)
}

fn up(code: &str) -> InjectedInput {
    key(code, KeyAction::Up)
}

fn action(name: &str, kind: ActionKind, bindings: Vec<Binding>) -> ActionDesc {
    ActionDesc {
        name: name.into(),
        kind,
        bindings,
        ..ActionDesc::default()
    }
}

#[test]
fn actions_are_world_state_and_replay() {
    let defs = [
        ActionDesc {
            hold_ms: 50.0,
            ..action("charge", ActionKind::Button, vec![Binding::control("KeyF")])
        },
        action(
            "move",
            ActionKind::Axis2,
            vec![Binding::plane("KeyW", "KeyS", "KeyA", "KeyD")],
        ),
    ];
    let steps: Vec<Vec<InjectedInput>> = vec![
        vec![down("KeyF"), down("KeyW")],
        vec![],
        vec![down("KeyA")],
        vec![],
        vec![up("KeyF")],
        vec![up("KeyW"), up("KeyA")],
    ];
    let mut a = Rig::new(&defs);
    let mut seen_a = Vec::new();
    for s in &steps[..2] {
        a.tick(s);
    }
    let snap = a.world.snapshot();
    let at_snap = a.world.world_hash();
    for s in &steps[2..] {
        a.tick(s);
        seen_a.push((a.state("charge"), a.state("move")));
    }
    // A fresh world restored from the snapshot: the actions and their
    // state (the hold under way) come with it.
    let mut b = Rig::new(&[]);
    b.world.restore(&snap).unwrap();
    // Restored, the block hashes as it was saved (every saved field,
    // the map's tick included, comes back).
    assert_eq!(b.world.world_hash(), at_snap);
    let mut seen_b = Vec::new();
    for s in &steps[2..] {
        b.tick(s);
        seen_b.push((b.state("charge"), b.state("move")));
    }
    assert_eq!(seen_a, seen_b);
    assert_eq!(a.world.world_hash(), b.world.world_hash());
    // The hold: 50 ms is three ticks at 60 Hz, reached on the fourth.
    assert!(seen_a[1].0.held, "{:?}", seen_a[1].0);
    assert!(!seen_a[0].0.held);
}

#[test]
fn floating_move_and_look_drag_replay_with_two_fingers() {
    use og_core::glam::Vec2;
    use og_input::{ControlZone, PointerAction, PointerButton, ZoneKind};

    let defs = [
        action("move", ActionKind::Axis2, vec![]),
        action("look", ActionKind::Axis2, vec![]),
    ];
    let zones = vec![
        ControlZone {
            action: "move".into(),
            width: 100.0,
            height: 100.0,
            floating: true,
            dead_zone: 0.2,
            ..Default::default()
        },
        ControlZone {
            action: "look".into(),
            kind: ZoneKind::Look,
            x: 200.0,
            width: 100.0,
            height: 100.0,
            ..Default::default()
        },
    ];
    let pointer = |id, action, x, y| InjectedInput::Pointer {
        id,
        action,
        x,
        y,
        button: PointerButton::Left,
        movement_x: 0.0,
        movement_y: 0.0,
    };
    let mut a = Rig::new(&defs);
    a.map.lock().unwrap().set_zones(zones.clone());
    a.tick(&[
        pointer(0, PointerAction::Down, 20.0, 30.0),
        pointer(1, PointerAction::Down, 240.0, 60.0),
    ]);
    assert_eq!(a.state("move").vector, Vec2::ZERO);
    assert_eq!(a.state("look").vector, Vec2::ZERO);
    a.tick(&[
        pointer(0, PointerAction::Move, 50.0, -10.0),
        pointer(1, PointerAction::Move, 253.0, 53.0),
    ]);
    assert!((a.state("move").vector - Vec2::new(0.6, 0.8)).length() < 1e-6);
    assert_eq!(a.state("look").vector, Vec2::new(13.0, 7.0));
    a.map
        .lock()
        .unwrap()
        .set_sensitivity(
            "look",
            og_input::Device::Touch,
            og_input::Sensitivity {
                scale: 2.0,
                invert_y: true,
                ..Default::default()
            },
        )
        .unwrap();
    let snap = a.world.snapshot();
    let at_snap = a.world.world_hash();
    let mut b = Rig::new(&[]);
    b.map.lock().unwrap().set_zones(zones);
    b.world.restore(&snap).unwrap();
    assert_eq!(b.world.world_hash(), at_snap);
    for (events, expected) in [
        (
            vec![pointer(1, PointerAction::Move, 248.0, 64.0)],
            Vec2::new(-10.0, 22.0),
        ),
        (vec![], Vec2::ZERO),
        (vec![pointer(1, PointerAction::Up, 248.0, 64.0)], Vec2::ZERO),
        // A new touch outside the pad must not acquire it by sliding in.
        (
            vec![pointer(1, PointerAction::Down, 180.0, 50.0)],
            Vec2::ZERO,
        ),
        (
            vec![pointer(1, PointerAction::Move, 250.0, 50.0)],
            Vec2::ZERO,
        ),
    ] {
        a.tick(&events);
        b.tick(&events);
        assert_eq!(a.state("look").vector, expected);
        assert_eq!(a.state("look"), b.state("look"));
        assert_eq!(a.state("move"), b.state("move"));
        assert_eq!(a.world.world_hash(), b.world.world_hash());
    }
    a.map.lock().unwrap().set_zones(vec![]);
    a.tick(&[]);
    assert_eq!(a.state("move").vector, Vec2::ZERO);
    assert_eq!(a.state("look").vector, Vec2::ZERO);
}

#[test]
fn aimed_button_aims_cancels_and_keeps_its_drag_from_the_look_pad() {
    use og_core::glam::Vec2;
    use og_input::{ControlZone, PointerAction, PointerButton, ZoneKind};

    let defs = [
        action("skill", ActionKind::Button, vec![]),
        action("aim", ActionKind::Axis2, vec![]),
        action("look", ActionKind::Axis2, vec![]),
    ];
    // A 40 px button aiming out to 100 px, a cancel target above it, and a
    // look pad under both.
    let zones = vec![
        ControlZone {
            action: "look".into(),
            kind: ZoneKind::Look,
            width: 400.0,
            height: 400.0,
            ..Default::default()
        },
        ControlZone {
            action: "skill".into(),
            kind: ZoneKind::Button,
            x: 180.0,
            y: 280.0,
            width: 40.0,
            height: 40.0,
            aim: "aim".into(),
            reach: 100.0,
            ..Default::default()
        },
        ControlZone {
            action: "cancel".into(),
            kind: ZoneKind::Cancel,
            x: 170.0,
            y: 20.0,
            width: 60.0,
            height: 60.0,
            ..Default::default()
        },
    ];
    let pointer = |action, x, y| InjectedInput::Pointer {
        id: 1,
        action,
        x,
        y,
        button: PointerButton::Left,
        movement_x: 0.0,
        movement_y: 0.0,
    };
    let mut a = Rig::new(&defs);
    a.map.lock().unwrap().set_zones(zones);
    a.tick(&[pointer(PointerAction::Down, 200.0, 300.0)]);
    assert!(a.state("skill").down);
    // 50 px right and 50 px up of the centre over a 100 px reach, past the
    // 0.15 dead zone; the look pad reads none of a drag begun on the button.
    a.tick(&[pointer(PointerAction::Move, 250.0, 250.0)]);
    let len = (0.5f32 * 0.5 * 2.0).sqrt();
    let want = Vec2::new(0.5, 0.5) / len * ((len - 0.15) / 0.85);
    assert!((a.state("aim").vector - want).length() < 1e-5);
    assert_eq!(a.state("look").vector, Vec2::ZERO);
    // Released away from the target: fired.
    a.tick(&[pointer(PointerAction::Up, 250.0, 250.0)]);
    assert!(a.state("skill").released && !a.state("skill").cancelled);
    // Dragged over the target: no aim, and the release is cancelled.
    a.tick(&[pointer(PointerAction::Down, 200.0, 300.0)]);
    a.tick(&[pointer(PointerAction::Move, 200.0, 50.0)]);
    assert_eq!(a.state("aim").vector, Vec2::ZERO);
    assert!(a.state("skill").down);
    a.tick(&[pointer(PointerAction::Up, 200.0, 50.0)]);
    assert!(a.state("skill").released && a.state("skill").cancelled);
    a.tick(&[]);
    assert!(!a.state("skill").cancelled);
}

#[test]
fn taken_ownership_covers_stick_axes_axis2_dpad_and_triggers_across_map_switches() {
    use og_input::{Device, Gamepad, GamepadState};

    let ctx_action = |name: &str, ctx: &str, kind: ActionKind, binding: Binding| ActionDesc {
        name: name.into(),
        context: ctx.into(),
        kind,
        bindings: vec![binding],
        ..ActionDesc::default()
    };

    let defs = [
        // Stick Axis2 <-> overlapping Axis & half-axis
        ctx_action(
            "play_move",
            "play",
            ActionKind::Axis2,
            Binding::control("pad.leftXY"),
        ),
        ctx_action(
            "menu_steer",
            "menu",
            ActionKind::Axis,
            Binding::control("pad.leftX"),
        ),
        ctx_action(
            "menu_right",
            "menu",
            ActionKind::Button,
            Binding::control("pad.leftX+"),
        ),
        ctx_action(
            "menu_left",
            "menu",
            ActionKind::Button,
            Binding::control("pad.leftX-"),
        ),
        // Custom smaller deadzone stick axis
        ctx_action(
            "play_fine",
            "play",
            ActionKind::Axis,
            Binding {
                deadzone: 0.05,
                ..Binding::control("pad.rightX")
            },
        ),
        ctx_action(
            "menu_fine",
            "menu",
            ActionKind::Axis,
            Binding {
                deadzone: 0.05,
                ..Binding::control("pad.rightX")
            },
        ),
        // D-pad Axis2 <-> individual d-pad buttons
        ctx_action(
            "play_dpad",
            "play",
            ActionKind::Axis2,
            Binding::control("pad.dpad"),
        ),
        ctx_action(
            "menu_up",
            "menu",
            ActionKind::Button,
            Binding::control("pad.up"),
        ),
        ctx_action(
            "menu_down",
            "menu",
            ActionKind::Button,
            Binding::control("pad.down"),
        ),
        // Trigger
        ctx_action(
            "play_fire",
            "play",
            ActionKind::Button,
            Binding::control("pad.rightTrigger"),
        ),
        ctx_action(
            "menu_confirm",
            "menu",
            ActionKind::Button,
            Binding::control("pad.rightTrigger"),
        ),
    ];

    let mut rig = Rig::new(&defs);
    let set_pad = |rig: &mut Rig, buttons: u32, axes: [f32; 4], triggers: [f32; 2]| {
        assert!(
            rig.world
                .resource_mut::<Gamepad>()
                .unwrap()
                .apply(&GamepadState {
                    pad: 0,
                    connected: true,
                    buttons,
                    axes,
                    triggers,
                    device: Device::Xbox,
                })
        );
    };

    // 1. Both "play" (higher priority) and "menu" (lower priority) are live, so
    //    "menu" actions are not suppressed, only claimed/taken by "play".
    //    Hold left stick right (Axis2), right stick slightly past 0.05 custom
    //    deadzone, d-pad up (bit 12), and right trigger.
    rig.map
        .lock()
        .unwrap()
        .set_contexts(vec!["play".into(), "menu".into()]);
    set_pad(&mut rig, 1 << 12, [0.8, 0.0, 0.1, 0.0], [0.0, 0.9]);
    rig.tick(&[]);
    assert!(rig.state("play_move").vector.x > 0.5);
    assert!(rig.state("play_fine").value > 0.0);
    assert_eq!(rig.state("play_dpad").vector.y, 1.0);
    assert!(rig.state("play_fire").down);

    // 2. Pop "play" so only "menu" is live while still holding all four controls:
    //    every overlapping action in "menu" stays muted by `taken`, while
    //    pressing unrelated d-pad down (bit 13) fires immediately.
    rig.map.lock().unwrap().set_contexts(vec!["menu".into()]);
    set_pad(
        &mut rig,
        (1 << 12) | (1 << 13),
        [0.8, 0.0, 0.1, 0.0],
        [0.0, 0.9],
    );
    rig.tick(&[]);
    assert_eq!(rig.state("menu_steer").value, 0.0);
    assert!(!rig.state("menu_right").down);
    assert_eq!(rig.state("menu_fine").value, 0.0);
    assert!(!rig.state("menu_up").down);
    assert!(
        rig.state("menu_down").down,
        "unheld d-pad button must not be muted"
    );
    assert!(!rig.state("menu_confirm").down);

    // 3. Release all four controls: `taken` clears cleanly.
    set_pad(&mut rig, 0, [0.0; 4], [0.0; 2]);
    rig.tick(&[]);

    // 4. Re-engage them in "menu" (with "play" also behind so "play" is unsuppressed):
    //    all "menu" actions unlock cleanly.
    rig.map
        .lock()
        .unwrap()
        .set_contexts(vec!["menu".into(), "play".into()]);
    set_pad(&mut rig, 1 << 12, [0.8, 0.0, 0.1, 0.0], [0.0, 0.9]);
    rig.tick(&[]);
    assert!(rig.state("menu_steer").value > 0.5);
    assert!(rig.state("menu_right").down);
    assert!(rig.state("menu_fine").value > 0.0);
    assert!(rig.state("menu_up").down);
    assert!(rig.state("menu_confirm").down);

    // 5. Full stick axis decomposes into halves: holding menu_steer right (+),
    //    popping "menu" keeps play_move muted while right is held, but
    //    flipping directly to left (-) releases the positive half and unlocks play_move.
    rig.map.lock().unwrap().set_contexts(vec!["play".into()]);
    set_pad(&mut rig, 0, [0.8, 0.0, 0.0, 0.0], [0.0; 2]);
    rig.tick(&[]);
    assert_eq!(rig.state("play_move").vector.x, 0.0);

    set_pad(&mut rig, 0, [-0.8, 0.0, 0.0, 0.0], [0.0; 2]);
    rig.tick(&[]);
    assert!(rig.state("play_move").vector.x < -0.5);
}

#[test]
fn overlapping_touch_zones_honor_z_order_two_finger_look_and_topmost_cancel() {
    use og_core::glam::Vec2;
    use og_input::{ControlZone, PointerAction, PointerButton, ZoneKind};

    let defs = [
        action("back_btn", ActionKind::Button, vec![]),
        action("front_btn", ActionKind::Button, vec![]),
        action("look", ActionKind::Axis2, vec![]),
        action("skill", ActionKind::Button, vec![]),
        action("aim", ActionKind::Axis2, vec![]),
    ];
    // Back-to-front paint order:
    // 0: full-screen Look pad
    // 1: back_btn [50..150, 50..150]
    // 2: front_btn [100..200, 50..150] (overlaps back_btn on [100..150, 50..150])
    // 3: aimed skill button [250..310, 250..310]
    // 4: bottom cancel target [200..300, 0..80]
    // 5: top cancel target [200..300, 0..80]
    let zones = vec![
        ControlZone {
            action: "look".into(),
            kind: ZoneKind::Look,
            width: 400.0,
            height: 400.0,
            ..Default::default()
        },
        ControlZone {
            action: "back_btn".into(),
            kind: ZoneKind::Button,
            x: 50.0,
            y: 50.0,
            width: 100.0,
            height: 100.0,
            ..Default::default()
        },
        ControlZone {
            action: "front_btn".into(),
            kind: ZoneKind::Button,
            x: 100.0,
            y: 50.0,
            width: 100.0,
            height: 100.0,
            ..Default::default()
        },
        ControlZone {
            action: "skill".into(),
            kind: ZoneKind::Button,
            x: 250.0,
            y: 250.0,
            width: 60.0,
            height: 60.0,
            aim: "aim".into(),
            reach: 80.0,
            ..Default::default()
        },
        ControlZone {
            action: "cancel_back".into(),
            kind: ZoneKind::Cancel,
            x: 200.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
            ..Default::default()
        },
        ControlZone {
            action: "cancel_front".into(),
            kind: ZoneKind::Cancel,
            x: 200.0,
            y: 0.0,
            width: 100.0,
            height: 80.0,
            ..Default::default()
        },
    ];
    let pointer = |id, action, x, y| InjectedInput::Pointer {
        id,
        action,
        x,
        y,
        button: PointerButton::Left,
        movement_x: 0.0,
        movement_y: 0.0,
    };

    let mut rig = Rig::new(&defs);
    rig.map.lock().unwrap().set_zones(zones);

    // 1. Overlapping buttons: press in the overlap (120, 100) fires ONLY front_btn.
    rig.tick(&[pointer(1, PointerAction::Down, 120.0, 100.0)]);
    assert!(rig.state("front_btn").down);
    assert!(!rig.state("back_btn").down);
    assert_eq!(rig.state("look").vector, Vec2::ZERO);
    rig.tick(&[pointer(1, PointerAction::Up, 120.0, 100.0)]);

    // 2. Two-finger Look + Button without starving Look even when the Button
    //    finger has a LOWER pointer id (1) than the Look finger (2).
    rig.tick(&[
        pointer(2, PointerAction::Down, 20.0, 20.0),
        pointer(1, PointerAction::Down, 120.0, 100.0),
    ]);
    assert!(rig.state("front_btn").down);
    assert!(!rig.state("back_btn").down);

    rig.tick(&[
        pointer(2, PointerAction::Move, 35.0, 10.0),
        pointer(1, PointerAction::Move, 125.0, 105.0),
    ]);
    assert!(rig.state("front_btn").down);
    assert_eq!(
        rig.state("look").vector,
        Vec2::new(15.0, 10.0),
        "Button finger (id=1) must not starve Look finger (id=2)"
    );
    rig.tick(&[
        pointer(1, PointerAction::Up, 125.0, 105.0),
        pointer(2, PointerAction::Up, 35.0, 10.0),
    ]);

    // 3. Overlapping Cancel targets: dragging aimed skill finger into overlap
    //    marks ONLY the topmost Cancel zone (index 5), not index 4.
    rig.tick(&[pointer(1, PointerAction::Down, 280.0, 280.0)]);
    rig.tick(&[pointer(1, PointerAction::Move, 250.0, 40.0)]);
    {
        let map = rig.map.lock().unwrap();
        let states: Vec<_> = map.zone_states().copied().collect();
        assert!(
            !states[4].cancel,
            "bottom cancel target must not claim cancel"
        );
        assert!(states[5].cancel, "topmost cancel target must claim cancel");
        assert!(states[3].cancel);
    }
    rig.tick(&[pointer(1, PointerAction::Up, 250.0, 40.0)]);
    assert!(rig.state("skill").released && rig.state("skill").cancelled);
}
