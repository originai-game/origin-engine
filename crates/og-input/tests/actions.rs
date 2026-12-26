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
        og_input::install(&mut world, map.clone()).unwrap();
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
        subtick_q15: 0,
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
fn normalized_virtual_actions_drive_stick_look_aim_and_cancel() {
    use og_core::glam::Vec2;
    use og_input::{NormalizedVirtualAction, hash_action_name, quantize_look_q8, quantize_q15};

    let defs = [
        action("move", ActionKind::Axis2, vec![]),
        action("look", ActionKind::Axis2, vec![]),
        action("skill", ActionKind::Button, vec![]),
        action("aim", ActionKind::Axis2, vec![]),
    ];
    let mut rig = Rig::new(&defs);
    rig.map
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

    // Stick + Look + Aimed skill button routed as 16B fixed-point virtual actions.
    rig.map.lock().unwrap().set_virtual_actions(vec![
        NormalizedVirtualAction {
            action_hash: hash_action_name("move"),
            player: 0,
            kind: NormalizedVirtualAction::KIND_STICK,
            flags: NormalizedVirtualAction::FLAG_HELD,
            _pad: 0,
            x_q15: quantize_q15(0.6),
            y_q15: quantize_q15(0.8),
        },
        NormalizedVirtualAction {
            action_hash: hash_action_name("look"),
            player: 0,
            kind: NormalizedVirtualAction::KIND_LOOK,
            flags: NormalizedVirtualAction::FLAG_HELD,
            _pad: 0,
            x_q15: quantize_look_q8(-5.0),
            y_q15: quantize_look_q8(-11.0),
        },
        NormalizedVirtualAction {
            action_hash: hash_action_name("skill"),
            player: 0,
            kind: NormalizedVirtualAction::KIND_BUTTON,
            flags: NormalizedVirtualAction::FLAG_HELD
                | NormalizedVirtualAction::FLAG_JUST_PRESSED
                | NormalizedVirtualAction::FLAG_CANCELLED,
            _pad: 0,
            x_q15: quantize_q15(1.0),
            y_q15: 0,
        },
        NormalizedVirtualAction {
            action_hash: hash_action_name("aim"),
            player: 0,
            kind: NormalizedVirtualAction::KIND_STICK,
            flags: NormalizedVirtualAction::FLAG_HELD | NormalizedVirtualAction::FLAG_AIMING,
            _pad: 0,
            x_q15: quantize_q15(0.5),
            y_q15: quantize_q15(0.5),
        },
    ]);
    rig.tick(&[]);
    assert!((rig.state("move").vector - Vec2::new(0.6, 0.8)).length() < 1e-3);
    assert_eq!(rig.state("look").vector, Vec2::new(-10.0, 22.0));
    assert!(rig.state("skill").down && rig.state("skill").pressed);
    assert!((rig.state("aim").vector - Vec2::new(0.5, 0.5)).length() < 1e-3);

    // Releasing after FLAG_CANCELLED yields a cancelled release.
    rig.map.lock().unwrap().set_virtual_actions(vec![]);
    rig.tick(&[]);
    assert!(rig.state("skill").released && rig.state("skill").cancelled);
    rig.tick(&[]);
    assert!(!rig.state("skill").cancelled);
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

/// Hands hold what gives an action its value, whatever it is bound to: the
/// game reads back what was asked for, dead zones and half axes included.
#[test]
fn hands_hold_the_controls_that_give_each_action_its_value() {
    use og_core::glam::Vec2;
    let action = |name: &str, kind, bindings: Vec<Binding>| ActionDesc {
        name: name.into(),
        kind,
        bindings,
        ..ActionDesc::default()
    };
    let mut rig = Rig::new(&[
        action(
            "gas",
            ActionKind::Axis,
            vec![
                Binding::control("KeyW"),
                Binding::control("pad.rightTrigger"),
            ],
        ),
        action(
            "steer",
            ActionKind::Axis,
            vec![Binding::axis("KeyA", "KeyD"), Binding::control("pad.leftX")],
        ),
        action(
            "walk",
            ActionKind::Axis2,
            vec![Binding::plane("KeyI", "KeyK", "KeyJ", "KeyL")],
        ),
        action(
            "look",
            ActionKind::Axis2,
            vec![Binding::control("pad.rightXY")],
        ),
        action("jump", ActionKind::Button, vec![Binding::control("Space")]),
        action("aim", ActionKind::Axis2, vec![Binding::control("mouse.xy")]),
    ]);
    let mut hands = og_input::Hands::default();
    let mut hold = |rig: &mut Rig, values: &[(&str, f32, f32)]| {
        let values: Vec<(String, Vec2)> = (values.iter())
            .map(|(n, x, y)| ((*n).to_owned(), Vec2::new(*x, *y)))
            .collect();
        let input = hands.hold(&rig.map.lock().unwrap(), &values);
        input.map(|events| rig.tick(&events))
    };
    let near = |a: Vec2, b: Vec2| (a - b).length() < 1e-3;

    hold(
        &mut rig,
        &[
            ("gas", 0.4, 0.0),
            ("steer", -0.25, 0.0),
            ("walk", -0.9, 0.8),
            ("look", 0.3, -0.6),
            ("jump", 1.0, 0.0),
        ],
    )
    .unwrap();
    assert!((rig.state("gas").value - 0.4).abs() < 1e-3);
    assert!((rig.state("steer").value + 0.25).abs() < 1e-3);
    let walk = rig.state("walk").vector;
    assert!(walk.x < -0.5 && walk.y > 0.5, "{walk}");
    let look = rig.state("look").vector;
    assert!(near(look, Vec2::new(0.3, -0.6)), "{look}");
    assert!(rig.state("jump").down);

    // What is left out is let go, and nothing else.
    hold(&mut rig, &[("steer", 1.0, 0.0), ("walk", 0.0, -1.0)]).unwrap();
    assert_eq!(rig.state("gas").value, 0.0);
    assert!((rig.state("steer").value - 1.0).abs() < 1e-3);
    assert_eq!(rig.state("walk").vector, Vec2::new(0.0, -1.0));
    assert!(!rig.state("jump").down);

    // Asked for before its context is live, it is held from when it is.
    let context = |rig: &Rig, live: &str| {
        rig.map.lock().unwrap().set_contexts(vec![live.to_owned()]);
    };
    context(&rig, "menu");
    hold(&mut rig, &[("steer", 0.5, 0.0)]).unwrap();
    assert_eq!(rig.state("steer").value, 0.0);
    context(&rig, "gameplay");
    hold(&mut rig, &[("steer", 0.5, 0.0)]).unwrap();
    hold(&mut rig, &[("steer", 0.5, 0.0)]).unwrap();
    assert!((rig.state("steer").value - 0.5).abs() < 1e-3);

    let refused = hold(&mut rig, &[("gass", 1.0, 0.0)]).unwrap_err();
    assert!(
        refused.contains("no action 'gass'") && refused.contains("steer"),
        "{refused}"
    );
    let refused = hold(&mut rig, &[("aim", 1.0, 0.0)]).unwrap_err();
    assert!(refused.contains("has no key"), "{refused}");
}
