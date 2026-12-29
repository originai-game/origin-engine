//! The records og.systems.interact carries out: an og.Interactor focuses one og.Interactable among og.play.candidates by its own rule (nearest, most centred, priority then nearest), uses it on a press of its action or after holding it, and reports og.Interacted. Using an og.Door opens or closes it and its navmesh link, an og.Toggle flips, an og.Grab is picked up and later thrown. Every number is the game's: a zero range focuses nothing.
#![og::module(interact, core(Interactable, Interactor, Interacted, Door, Toggle))]

/// How an og.Interactor picks its focus among the candidates in range, in its cone and in sight.
pub enum InteractRule {
    /// The nearest; equal distances in entity order.
    nearest,
    /// The smallest angle off its forward, then the nearest.
    centred,
    /// The highest og.Interactable.priority, then the nearest.
    priority,
}

/// An InteractRule field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = InteractRule)]
pub struct InteractRule;

/// Something an og.Interactor can focus and use: found by og.play.candidates at the centre of its colliders, else at its entity's position. With `holdTicks` the action must be held on it that long (a door to force, a body to search); released sooner, nothing happens.
#[og::aliases(
    "usable, interaction target, use prompt target, press E to interact, pickup, Unity interactable, Godot interactable area"
)]
#[og::component]
pub struct Interactable {
    /// Ranks it under InteractRule.priority: the highest is focused first.
    pub priority: u32,
    /// Ticks the action is held on it before it is used; 0 uses it on the press.
    #[og::min(0)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub holdTicks: u32,
    /// Never focused (a locked door, a lever used up).
    pub disabled: bool,
    /// Optional og.play smart-object affordance tag: when non-empty, using this interactable claims (or toggles release of) a smart-object slot on this entity.
    pub smartTag: str<32>,
}

/// How an og.Interactor chooses its forward look direction.
pub enum InteractAimMode {
    /// Use the active 3D camera forward when available (else entity forward).
    camera,
    /// Use the entity's own local +Z forward.
    entity,
    /// Use the entity's 2D XY forward (+X rotated by Transform.quaternion).
    xy,
}

/// An InteractAimMode field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = InteractAimMode)]
pub struct InteractAimMode;

/// Who interacts: each tick og.systems.interact looks from its og.Transform (a root entity's) plus `eye`, along its aim direction, for og.Interactable entities by og.play.candidates, focuses one by `rule`, and uses it on a press of `action` (og.input.consume) or once the action has been held on it for its holdTicks. While it carries an og.Grab it focuses nothing and the next press throws it.
#[og::aliases(
    "interaction focus, player interact, use key, look at target, interaction prompt source, hold to interact"
)]
#[og::component]
pub struct Interactor {
    /// The input action that uses the focus (og.input.defineAction's name); empty uses nothing.
    pub action: str<32>,
    /// How far it looks; 0 focuses nothing.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub range: f32,
    /// The half angle about its forward it looks within; 0, or π and more, takes every direction.
    #[og::min(0)]
    #[og::unit(rad)]
    #[og::tunable]
    pub cone: f32,
    /// Skip candidates a collider stands in front of (its own entity's excepted).
    pub sight: bool,
    /// The collider layers that block sight; 0 is every layer.
    pub sightMask: u32,
    /// How it picks among the candidates.
    pub rule: InteractRule,
    /// How it derives its forward look direction (camera, entity +Z, or 2D xy +X).
    pub aimMode: InteractAimMode,
    /// Where it looks from, in its own frame.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub eye: Vector3,
    /// Written: the og.Interactable focused this tick (0: none), what a prompt shows.
    #[og::readonly]
    pub focus: Entity,
    /// Written: ticks the action has been held on the focus (0: not holding), for a hold prompt's ring against og.Interactable.holdTicks.
    #[og::readonly]
    pub progress: u32,
    /// Written: the og.Grab it carries (0: none).
    #[og::readonly]
    pub holding: Entity,
}

/// An og.Interactor used an og.Interactable: sent by og.systems.interact the tick it was pressed, or the tick its hold was complete, before the door, toggle or grab it carries changes.
#[og::aliases("on interact, used, interaction event, picked up, lever pulled")]
#[og::event]
pub struct Interacted {
    /// The og.Interactor.
    pub interactor: Entity,
    /// The og.Interactable.
    pub target: Entity,
}

/// A door: using it (og.Interactable) flips `open`, or it follows an og.Toggle's `on`; with a navmesh link, og.nav.setLinkOpen opens and closes it with the door, so agents path through only while it is open. With a `swing` its leaf turns with it, with a `slide` it slides (a drawer); without either, moving the leaf is the game's, read from `open`.
#[og::aliases("door, gate, open close door, navmesh door, Unity NavMeshLink door, locked passage")]
#[og::component]
pub struct Door {
    /// Whether it is open; write it to open or close it from the game.
    pub open: bool,
    /// An og.Toggle (a lever, a pressure plate) whose `on` it follows; 0: using it flips it.
    pub toggle: Entity,
    /// The navmesh its link is on (og.nav.build, og.nav.load); 0: no link. The cook writes it in a scene one file.navmesh bakes, for each door with a `link` and no `mesh`; in a scene of several write which.
    pub mesh: Navigation,
    /// The link's id on `mesh` (og.nav.setLink, a baked `link` line).
    pub link: u32,
    /// How far the leaf turns about its own +y, its hinge, from shut to open; negative turns it the other way. The entity's pose as it is spawned is the shut one, open or not: one that is open then stands open from its first tick, without moving there. Change it only while shut.
    #[og::unit(rad)]
    pub swing: f32,
    /// How far the leaf slides along its own +z from shut to open: a drawer, a hatch. Change it only while shut.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub slide: f32,
    /// How long the leaf takes from shut to open.
    #[og::default(24)]
    #[og::min(1)]
    #[og::unit(ticks)]
    #[og::tunable]
    pub leafTicks: u32,
    /// Written: how far open the leaf stands now, 0 shut to 1.
    #[og::readonly]
    #[og::unit(ratio)]
    pub ajar: f32,
    /// Written: what og.nav.setLinkOpen was last told.
    #[og::readonly]
    pub linkOpen: bool,
    /// Written: the link has been set at least once (on the first run, to `open`).
    #[og::readonly]
    pub linked: bool,
    /// Written: the leaf has been stood where `open` has it (on the first run); from then on it moves.
    #[og::readonly]
    pub hung: bool,
}

/// Something on or off: using it (og.Interactable) flips `on`; a `plate` is on exactly while its entity's sensor collider holds anything (og.physics.sensorContents), and using it does nothing. An og.Door with this as its `toggle` follows it.
#[og::aliases("lever, switch, button, pressure plate, floor switch, on off")]
#[og::component]
pub struct Toggle {
    /// Whether it is on.
    pub on: bool,
    /// On while anything is inside its sensor (an og.Collider with `sensor` on its entity).
    pub plate: bool,
}

/// A body an og.Interactor picks up when it uses it: while carried it is made kinematic and moved each tick to `carry` in the carrier's frame; the carrier's next press throws it, dynamic again, along the carrier's forward at `throwSpeed`. Put it on a dynamic og.RigidBody.
#[og::aliases(
    "pick up, carry, throw object, hold item, grab physics object, Half-Life gravity gun"
)]
#[og::component]
pub struct Grab {
    /// Where it is carried, in the carrier's frame (forward +Z).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub carry: Vector3,
    /// The speed it leaves the carrier at; 0 drops it.
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub throwSpeed: f32,
    /// Written: the og.Interactor carrying it (0: none).
    #[og::readonly]
    pub heldBy: Entity,
}
