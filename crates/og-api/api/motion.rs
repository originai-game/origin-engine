//! In development: generated gaits are not production quality yet (a run leans 25 to 35 degrees at every speed, and planted feet slide up to 0.4 m), so ship locomotion with og.anim (og.AnimationGraph or og.AnimationPlayer over the model's clips) and keep og.motion for trials.
//! Generated motion for humanoids: the engine's motion model moves a character between the game's goals, on the GPU. Give a humanoid og.Skeleton an og.MotionAgent, then queue goals (og.motion.walkTo, og.motion.jump, og.motion.pose, ...).
//! Presentation only: the generated pose replaces og.anim's joint palette when drawn, and nothing a tick reads depends on it. og.Transform is always the root. og.motion.status answers the goals by fixed rules; game logic never branches on og.motion.presentation. Until the weights are resident, og.anim's player or graph draws the agent.
//! Any skeleton family: og.motion.setFamily gives an agent og-motion-train's files instead of the engine's humanoid model, cooked from `.safetensors` under assets/ (`og-rig/1` a skeleton, `og-motion-clip/1` a clip, `og-lmm/1` a motion matching model run on the CPU at 30 Hz). Humanoids and quadrupeds share one runtime. The same goals move it; og.motion.steer picks its style or asks the model directly; og.motion.play plays a clip (one of another family skeleton is retargeted by joint names), and with `interrupt` cuts in at once; og.motion.layer plays clips over part of the body. Drawn on the entity's og.Skeleton by bone names, or, with no og.Skeleton or with preview, as lines between its joints (og.motion.skeleton answers the pose).
//! The drawn pose never jumps: a change of source (a clip cut short, a layer dropped, a new family) is inertialised, carrying the pose on from where it was heading. Feet are fitted to the physics ground under them (legs reach, hips drop, planted feet tilt with the slope). Agents far from the camera are drawn more cheaply (MotionSkeletonPose.tier); every agent's model still steps at 30 Hz, batched per model, so what is drawn never depends on the camera.
#![og::module(
    motion,
    split(motion),
    core(
        MotionAgent,
        pose,
        face,
        walkTo,
        jump,
        PoseGoalDesc,
        FaceGoalDesc,
        WalkGoalDesc,
        JumpGoalDesc
    )
)]

/// What a goal asks for.
pub enum MotionGoalKind {
    /// No goal: the character holds where its last goal left it.
    none,
    /// A library pose where the character stands, keeping its facing.
    pose,
    /// A library pose at a place, facing a heading.
    place,
    /// Turn to a heading where the character stands.
    face,
    /// Walk or run to a point, then take a pose.
    walkTo,
    /// Jump: prepare, take off, fly the simulation's ballistic arc, land and recover.
    jump,
    /// Play a clip of the agent's family (og.motion.play).
    play,
}

/// A MotionGoalKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = MotionGoalKind)]
pub struct MotionGoalKind;

/// Where the motion model runs.
pub enum MotionBackend {
    /// Nowhere yet: the weights are not resident (still loading, or failed: MotionCapabilities.reason says why); agents draw og.anim's pose.
    none,
    /// On the GPU beside the renderer (the default): a result is applied when it comes back.
    gpu,
    /// On the CPU across the lanes (the opt-in): each generation spread over the ticks before it is due.
    cpu,
}

/// A humanoid the motion model animates: the entity needs an og.Skeleton whose asset is a humanoid rig (og.anim.humanoid recognises its bone names, or `rig` names them). Goals queue with og.motion.pose, place, face and walkTo, between ticks or from a system that lists og.MotionAgent among its reads. The generated pose is drawn in place of og.anim's (presentation only); og.anim still poses the skeleton every tick for everything the simulation reads, and is what is drawn until the model is resident. A file.model human's collarbones follow its raised arms in the generated pose too, in the picture alone.
#[og::component]
pub struct MotionAgent {
    /// The humanoid map of the skeleton (og.load.rig); 0 detects the bones from their names, as og.anim.humanoid does.
    pub rig: Rig,
    /// og.motion moves og.Transform to the goals in the tick (walkTo, place, face) with fixed math, and the pose is re-rooted onto it; off, the game moves the Transform and the motion follows it, and only pose goals are taken.
    pub drive: bool,
    /// How fast a driven character turns to its heading.
    #[og::default(6)]
    #[og::min(0.1)]
    #[og::max(50)]
    #[og::unit(radps)]
    #[og::tunable]
    pub turnSpeed: f32,
    /// How much motion the model keeps generated ahead of what is drawn: more absorbs a slow GPU, less follows a changed goal sooner. Presentation only.
    #[og::default(0.6)]
    #[og::min(0.1)]
    #[og::max(4)]
    #[og::unit(s)]
    #[og::tunable]
    pub lookahead: f32,
}

/// A pose of the model's library where the character stands (og.motion.pose).
#[og::desc]
pub struct PoseGoalDesc {
    /// The library pose (og.motion.poses); empty is `idle`.
    pub pose: String,
    /// How long the goal is current.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}

/// A pose of the library at a place (og.motion.place): the character's hips over `position`, facing `heading`.
#[og::desc]
pub struct PlaceGoalDesc {
    /// The library pose; empty is `idle`.
    pub pose: String,
    /// Where the character stands (y is ignored: the ground is the Transform's).
    #[og::unit(m)]
    pub position: Vector3,
    /// Its facing: 0 looks down +Z, π/2 down +X.
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the goal is current; a driven character moves there in a straight line over it.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}

/// Turn to a heading where the character stands (og.motion.face).
#[og::desc]
pub struct FaceGoalDesc {
    /// The facing: 0 looks down +Z, π/2 down +X.
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the goal is current at least; a driven character's turn at turnSpeed may take longer.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}

/// Walk or run to a point (og.motion.walkTo); needs og.MotionAgent.drive.
#[og::desc]
pub struct WalkGoalDesc {
    /// Where to go (y is ignored).
    #[og::unit(m)]
    pub position: Vector3,
    /// How fast: the motion walks below 2.5 m/s and runs above.
    #[og::default(1.4)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::unit(mps)]
    pub speed: f32,
    /// The pose taken on arrival; empty is `idle`.
    pub pose: String,
    /// Facing after arrival; omitted keeps the travel heading. The goal ends only after this turn completes.
    #[og::unit(rad)]
    pub arrivalHeading: f32,
    /// Optional decoupled strafe facing heading held while walking toward `position`; omitted turns along travel direction.
    #[og::unit(rad)]
    pub facingHeading: f32,
    /// Braking near the target; 0 uses 3 m/s². A CharacterController owns ground height and collision when present; otherwise motion keeps the Transform's height.
    #[og::default(3)]
    #[og::min(0)]
    pub deceleration: f32,
    /// How fast the walk gains speed; 0 uses 4 m/s². It starts from the speed the last walk or jump left, braking only to the next walk's speed (less by the corner it turns).
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(mps2)]
    pub acceleration: f32,
}

/// A jump (og.motion.jump); needs og.MotionAgent.drive. The simulation owns its whole arc: after `prepare` it takes off in the tick, through an og.CharacterController's jump when there is one (landing where the controller reaches ground), else on the fixed ballistic arc of `height` back to the takeoff height. The goal ends `recover` seconds after the landing tick. The generated jump is drawn in place on that flight.
#[og::desc]
pub struct JumpGoalDesc {
    /// The apex over the takeoff height, with gravity og.Physics.gravity (times the controller's gravityScale).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(m)]
    pub height: f32,
    /// How far it travels across the ground while in the air, along `heading`; 0 jumps in place.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub distance: f32,
    /// The way it faces and travels: 0 looks down +Z, π/2 down +X; omitted keeps its facing when the jump starts. It turns there at turnSpeed while preparing.
    #[og::unit(rad)]
    pub heading: f32,
    /// Seconds of preparation (the crouch) before takeoff.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    pub prepare: f32,
    /// Seconds after the landing tick before the goal ends.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::unit(s)]
    pub recover: f32,
    /// The pose held after the jump; empty is `idle`.
    pub pose: String,
}

/// A timed look over locomotion: spine, neck and head share the turn, never the hips or legs. An omitted target releases the look over blend seconds.
#[og::desc]
pub struct LookAtDesc {
    /// World point to look at; omitted releases the current look.
    #[og::unit(m)]
    pub target: Vector3,
    /// Seconds held after blending in, before blending out.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds to enter and leave; 0 is immediate.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
    /// Maximum yaw from the animated forward.
    #[og::default(1.92)]
    #[og::min(0)]
    #[og::max(3.141593)]
    #[og::unit(rad)]
    pub maxYaw: f32,
    /// Maximum pitch from the animated forward.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1.570796)]
    #[og::unit(rad)]
    pub maxPitch: f32,
    /// Contribution of the look.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub weight: f32,
}

/// An authored humanoid reaction over locomotion: entry, a held interval and exit from a cooked file['motion-action'] TS declaration (source, clip, optional rig, holdStart and holdEnd, optional hand and handTarget). Timing and strength belong to the tick; the generated pose is presentation only.
#[og::desc]
pub struct ReactionDesc {
    /// The canonical motion-action content ID, such as base/actions/brace. Empty releases the current reaction.
    pub action: String,
    /// World direction the character reacts toward (toward the wind source for a brace); zero keeps the character's facing.
    pub direction: Vector3,
    /// Contribution of the authored reaction; 0 leaves locomotion unchanged.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub strength: f32,
    /// Seconds to hold between the action's holdStart and holdEnd, after its entry; then play its exit.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds to blend in and out; 0 is immediate.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
    /// Optional bone-name mask roots (e.g. `["spine"]`) restricting the reaction to those bone subtrees; empty applies full-body.
    pub mask: List<String>,
}

/// The files a skeleton family's agent is drawn from (og.motion.setFamily): asset ids of `.safetensors` under assets/, such as `motion/wolf.safetensors`.
#[og::desc]
pub struct MotionFamilyDesc {
    /// An `og-lmm/1` model that moves the agent between its goals. Empty: the agent stands in `rig`'s rest pose between clips.
    pub model: String,
    /// An `og-rig/1` skeleton family, for an agent without a model; with one, it must be the model's skeleton. Both empty: the agent goes back to the engine's humanoid model.
    pub rig: String,
    /// `joint=bone` pairs naming the og.Skeleton's bone for a joint of the family where the names differ (`FrontFoot.L=IKFrontLeg.L`); other joints find the bone of the same name, compared without case, punctuation or a `prefix:`.
    pub bones: List<String>,
    /// Also draw the family's skeleton as lines between its joints (development builds), over a mesh too. An agent without og.Skeleton is always drawn this way.
    pub preview: bool,
}

/// A family agent's physics body (og.motion.embody).
#[og::desc]
pub struct EmbodyDesc {
    /// The `og-embodied/2` asset id: a policy trained on a body, which the file describes (metadata `body`). Empty: the agent goes back to its family's model.
    pub policy: String,
    /// An `og-motor-skill/1` with feedback the body stands on while its goals ask no motion, such as `motion/stand.safetensors`: it starts standing, the policy takes over when the goals move (its speed coming back over 48 actions), and when they stop the policy brakes until the stand takes over. Empty: the policy keeps the body at a standstill.
    pub stand: String,
    /// A `soma-handoff/1` gate deciding when the braking body is caught enough for `stand` to take over; without it the stand takes over at once. Needs `stand`.
    pub handoff: String,
    /// An MJCF asset id, such as `motion/canine_scene.xml`: the body MuJoCo runs as it was trained, Z up with x forward and a free root, at the model's own timestep. Each body named `bone<index>` drives the family skeleton's joint of that index, the free root's body the skeleton's root, and the agent is drawn where MuJoCo has them. With it `policy` is a tracking policy exported as ONNX (`.onnx`) that follows `reference`; without a policy its servos hold the model's default pose. No `stand` or `handoff`. Native builds with MuJoCo 3.11.0 (`scripts/mujoco.sh`).
    pub body: String,
    /// With `body` and an ONNX `policy`: the reference motion it tracks, an `.npz` in mjlab's layout (`joint_pos`, `joint_vel`, `body_pos_w`, `body_quat_w`, `body_lin_vel_w`, `body_ang_vel_w`, `fps`, `starts`, `names`). Its clips play in order, each from its first frame, the next starting when one ends or the body falls, and the body is drawn moved as the reference moves it.
    /// Alternatively give a live `generator.npz` from og-motion-train: the policy tracks motion matched to og.motion.steer's first trajectory sample (x,z divided by 0.2 s for velocity, sine and cosine for facing, relative to the Transform). Without a sample it follows the agent's goals. The generator commits eight ticks ahead at 60 Hz.
    /// `recover` needs a generator with rise captures and a policy trained to get up. With a generator without rise captures, the player resets the body on the current reference after a fall.
    pub reference: String,
}

/// A trained skill an embodied agent performs (og.motion.perform).
#[og::desc]
pub struct PerformDesc {
    /// The `og-motor-skill/1` asset id, such as `motion/feline-jump.safetensors`. Empty: the skill playing stops and the policy takes the body back.
    pub skill: String,
}

/// A clip of the agent's family (og.motion.play).
#[og::desc]
pub struct PlayClipDesc {
    /// The `og-motion-clip/1` asset id, such as `motion/wolf-howl.safetensors`: the family's skeleton, or another retargeted by joint names.
    pub clip: String,
    /// The playback rate: 2 plays it in half its length.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(10)]
    pub speed: f32,
    /// Seconds to blend in from the pose before, and out to the model after.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
    /// Cut in now: the agent's current and queued goals are dropped (as og.motion.clear) and the clip starts this tick, the pose carried into it without a jump. Otherwise it waits for the goals before it.
    pub interrupt: bool,
}

/// A clip played over part of a family agent's body (og.motion.layer), on top of its goals' motion.
#[og::desc]
pub struct LayerDesc {
    /// The layer's name: another call with the same name replaces it in place.
    pub name: String,
    /// The `og-motion-clip/1` asset id; one of another family skeleton is retargeted by joint names. Empty: the named layer blends out over `blend` and is gone.
    pub clip: String,
    /// The joints that take the layer, each with its subtree (`Spine1`); a name written `-Neck` takes its subtree out again. Empty: every joint but the root.
    pub mask: List<String>,
    /// How much of the layer shows, 0 to 1.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub weight: f32,
    /// The playback rate.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(10)]
    pub speed: f32,
    /// Seconds to blend in, and out at its end.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
    /// Play it again from the start at its end until released.
    pub repeat: bool,
    /// Add each joint's turn from the clip's first frame to the motion beneath, rather than replacing it.
    pub additive: bool,
}

/// How an upright live biped selects its steps.
pub enum MotionGait {
    /// Choose by requested speed, keeping the current gait near the crossover.
    auto,
    /// Prefer walking captures, even at a running speed.
    walk,
    /// Prefer running captures, even at a walking speed.
    run,
}

/// What a skeleton family's model is asked each step besides its goals (og.motion.steer). An empty desc releases it.
#[og::desc]
pub struct SteerDesc {
    /// A style of the model (og.motion.info's styles, such as `graze`, `crouch`, `injured`) held at weight 1 in place of the goals' own (idle standing, loco moving, jump in a jump).
    pub style: String,
    /// The weight of every style channel, in the model's order; replaces `style`.
    pub styles: List<f32>,
    /// The trajectory asked for, in place of the one the goals and the Transform's motion make: 12 numbers, at +0.2, +0.4 and +0.6 s each the character's own x and z (m) and the sine and cosine of its turn. The model then integrates its own root (og.motion.skeleton's root), which the drawn pose follows.
    pub trajectory: List<f32>,
    /// Step selection on a moving live biped. Omitted resets to auto. Does not move the root or affect quadrupeds, clips, jumps, crouching or recovery.
    pub gait: MotionGait,
    /// Hold a crouch on a live generator with crouch captures. Release with false or an empty desc.
    pub crouch: bool,
    /// Request one jump on this control tick. Only upright live agents with jump captures can start one. Crouch takes precedence. Input during a jump or rise is not queued.
    pub jump: bool,
    /// With jump: true, target peak centre-of-mass rise above standing (0.18–0.38 m). Height alone asks for an in-place jump. Omit both targets for ordinary jump selection.
    #[og::unit(m)]
    pub jumpHeight: Option<f64>,
    /// With jump: true, target forward toe-midpoint travel (0–2.2 m). Zero means in place. Target jumps need both feet down and command and body speeds ≤0.30 m/s. No braking or queue. The open gap (0.60,1.10), conflicting goals and unavailable captures are refused; check presentation for the decision.
    #[og::unit(m)]
    pub jumpDistance: Option<f64>,
}

/// One of og-motion-train's files (og.motion.info).
pub struct MotionFileInfo {
    /// `og-rig/1`, `og-motion-clip/1` or `og-lmm/1`.
    pub format: String,
    /// The family, such as `canine` or `humanoid`.
    pub family: String,
    /// The skeleton's rig name, such as `quad34` or `soma30`.
    pub rig: String,
    /// The joints, root first.
    pub joints: List<String>,
    /// Each joint's parent index, -1 for the root.
    pub parents: List<i32>,
    /// The style channels, `idle` first.
    pub styles: List<String>,
    /// Contact channels per frame (feet and toes).
    pub contacts: u32,
    /// A clip's name (empty for the other formats).
    pub name: String,
    /// A clip's category, such as `walk` (empty for the other formats).
    pub category: String,
    /// A clip's frames (0 for the other formats).
    pub frames: u32,
    /// A clip's frame rate (0 for the other formats).
    #[og::unit(hz)]
    pub fps: f32,
    /// A clip's length (0 for the other formats).
    #[og::unit(s)]
    pub duration: f32,
}

/// A skeleton family agent's pose as presented (og.motion.skeleton): presentation, never simulation state.
pub struct MotionSkeletonPose {
    /// The family's joints, root first.
    pub joints: List<String>,
    /// Each joint's parent index, -1 for the root.
    pub parents: List<i32>,
    /// Each joint where it is drawn, in the world.
    #[og::unit(m)]
    pub positions: List<Vector3>,
    /// Each joint's rotation as drawn, in the world (the family's rest frames).
    pub quaternions: List<Quaternion>,
    /// Each joint in the model's own world: where its integrated root has taken it (equal to positions for a clip or a rig).
    #[og::unit(m)]
    pub modelPositions: List<Vector3>,
    /// The model's integrated root over the ground (y is 0).
    #[og::unit(m)]
    pub root: Vector3,
    /// The model's integrated heading: 0 looks down +Z, π/2 down +X.
    #[og::unit(rad)]
    pub heading: f32,
    /// The model's contact probabilities, or the clip's, in the family's contact order.
    pub contacts: List<f32>,
    /// Model steps taken since the agent's family was set (30 a second).
    pub steps: u32,
    /// The clip drawn, empty for none.
    pub clip: String,
    /// Bones of the og.Skeleton the family drives (0: none, drawn as lines).
    pub bones: u32,
    /// How the agent is drawn by its distance from the camera: 0 near (every tick, feet fitted and tilted with the ground), 1 middle (every second tick), 2 far (every fourth tick, the ground's height only). The model steps every tick at every tier.
    pub tier: u32,
    /// The layers shown (og.motion.layer), in order.
    pub layers: List<String>,
    /// The ground's height under each leg's foot over the Transform, m, in the family's leg order (empty: not fitted).
    #[og::unit(m)]
    pub ground: List<f32>,
    /// The largest joint's turn the drawn pose still owes a change of source, rad (0: settled).
    #[og::unit(rad)]
    pub inertia: f32,
}

/// An agent's goals, as the game set them: the current goal and how many wait. Deterministic: the same on every GPU, the model's progress never shows here.
pub struct MotionStatus {
    /// The current goal (none: the queue is empty and the character holds).
    pub goal: MotionGoalKind,
    /// The current goal's pose (walkTo's arrival pose), empty for none and face.
    pub pose: String,
    /// Where the current goal goes (pose and face: where the goal started; jump: its start plus its distance along its heading, on flat ground).
    #[og::unit(m)]
    pub target: Vector3,
    /// The heading the current goal faces (walkTo: towards its target).
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the current goal has been current.
    #[og::unit(s)]
    pub elapsed: f32,
    /// The current goal is a jump between its takeoff and its landing tick.
    pub airborne: bool,
    /// Goals waiting after the current one.
    pub queued: u32,
    /// Goals finished since the agent's first.
    pub completed: u32,
    /// A look is active, including its entry or release.
    pub looking: bool,
    /// A reaction is active, including its entry or release.
    pub reacting: bool,
}

/// Presentation progress, dependent on GPU timing, never simulation state.
pub enum MotionPresentationState {
    /// Waiting for the model or renderer.
    loading,
    /// Weights are resident; this agent has no generated palette yet.
    warming,
    /// Generated frames and their palette are ready for the current rendered frame; authored fallback never counts.
    ready,
    /// Loading, inference or this agent's retarget failed; reason explains why.
    failed,
}

/// Last explicit jump request consumed by a live body. Presentation only: never use this for gameplay decisions.
pub struct MotionJumpDecision {
    /// Request sequence within this family.
    pub serial: u32,
    /// Control tick of the decision.
    pub tick: f64,
    /// Requested height in metres, if specified.
    pub height: Option<f64>,
    /// Requested distance in metres, if specified.
    pub distance: Option<f64>,
    /// Empty if accepted, otherwise moving, busy, unsupportedStance, unsupported or unreachable.
    pub reason: String,
}

/// Most recently accepted target, retained across later rejections. Reference values do not guarantee the physical result.
pub struct MotionJumpAttempt {
    /// The accepted request.
    pub request: MotionJumpDecision,
    /// Zero-based capture row in the target table.
    pub row: u32,
    /// Locked world heading in radians.
    pub heading: f64,
    /// Captured centre-of-mass rise in metres.
    pub referenceHeight: f64,
    /// Captured toe-midpoint travel in metres.
    pub referenceDistance: f64,
    /// Measured centre-of-mass rise in metres, available after landing.
    pub actualHeight: Option<f64>,
    /// Measured toe-midpoint travel in metres, available after landing.
    pub actualDistance: Option<f64>,
    /// First unsupported control tick of the measured flight.
    pub takeoffTick: Option<f64>,
    /// First subsequent foot contact.
    pub landingTick: Option<f64>,
    /// The body fell or failed to complete a flight before release.
    pub interrupted: bool,
}

/// Presentation only, outside snapshots and hashes. Never use jump decisions or measurements for gameplay.
pub struct MotionPresentationStatus {
    /// The agent's presentation progress.
    pub state: MotionPresentationState,
    /// Why it is loading, warming or failed; empty when ready.
    pub reason: String,
    /// Last explicit target request, including refusals. Not a simulation event.
    pub jump: Option<MotionJumpDecision>,
    /// Last accepted target and measured flight. Not a simulation event.
    pub jumpAttempt: Option<MotionJumpAttempt>,
}

/// Where the motion model runs and what it knows. Presentation: a frame's answer, not the tick's; never branch the simulation on it.
pub struct MotionCapabilities {
    /// gpu (or cpu with the opt-in) once the weights are resident; none before, or when they failed.
    pub backend: MotionBackend,
    /// Why the backend is none: loading, the reason a load failed, or no GPU adapter (empty otherwise).
    pub reason: String,
    /// The size of cooked/motion/model.ogb, once read (0 before).
    #[og::unit(bytes)]
    pub modelBytes: f64,
}

/// Queue a library pose where the character stands, after its other goals.
#[og::aliases("emote, gesture, wave, wave hello, humanoid gesture, idle pose, play a pose")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or a pose the library lacks (og.motion.poses), or inside a system that does not read og.MotionAgent."
)]
pub fn pose(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The pose and how long it is current.
    desc: PoseGoalDesc,
) -> Result<Void> {
}

/// Queue a library pose at a place and heading; needs og.MotionAgent.drive (the mover takes the Transform there).
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, a pose the library lacks, or a position that is not finite, or inside a system that does not read og.MotionAgent."
)]
pub fn place(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The pose, place, heading and duration.
    desc: PlaceGoalDesc,
) -> Result<Void> {
}

/// Queue a turn to a heading where the character stands; needs og.MotionAgent.drive.
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, or inside a system that does not read og.MotionAgent."
)]
pub fn face(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The heading and the least time the goal is current.
    desc: FaceGoalDesc,
) -> Result<Void> {
}

/// Queue a walk (or a run, above 2.5 m/s) to a point; needs og.MotionAgent.drive. The mover travels in a straight line, gains speed at acceleration up to speed, brakes at deceleration to stop at the target (or to the speed the next queued walk or jump starts at), and turns at turnSpeed. With a CharacterController it writes the controller's move input before physics; collision and ground height remain the controller's. The goal ends on actual arrival and completion of arrivalHeading, when supplied.
#[og::aliases("walk to, move to, go to, locomotion goal, natural movement, Unreal MoveTo")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, or a position that is not finite, or inside a system that does not read og.MotionAgent."
)]
pub fn walkTo(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// Where, how fast, and the pose on arrival.
    desc: WalkGoalDesc,
) -> Result<Void> {
}

/// Queue a jump after the agent's other goals; needs og.MotionAgent.drive. Takeoff, height, flight and landing are the simulation's (the controller's with an og.CharacterController, a fixed ballistic arc without one), deterministic and in snapshots; the motion model only draws it. A jump cleared in the air without a controller holds where it is.
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, a pose the library lacks, or a height, distance, heading or time that is out of range or not finite, or inside a system that does not read og.MotionAgent."
)]
pub fn jump(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// Height, travel, preparation and recovery.
    desc: JumpGoalDesc,
) -> Result<Void> {
}

/// Drop the agent's goals, the current one included: the character holds where it is.
#[og::returns(
    "Refused for an entity without og.MotionAgent, or inside a system that does not read og.MotionAgent."
)]
pub fn clear(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<Void> {
}

/// Replace the timed look overlay without interrupting locomotion. Empty desc releases it. State is snapshotted and advances only on ticks; the turn is applied after generated motion or the animation fallback, on both hosts.
#[og::returns(
    "Refused for a missing agent, skeleton or mapped head/spine, or invalid inputs, or inside a system that does not read og.MotionAgent and og.Skeleton."
)]
pub fn lookAt(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and humanoid og.Skeleton.
    entity: Entity,
    /// Target, limits and timing.
    desc: LookAtDesc,
) -> Result<Void> {
}

/// Replace the authored reaction overlay without discarding locomotion goals. Empty desc releases it. A motion-action asset names a humanoid clip and rig, hold interval and optional head-local hand contact. The hand is solved after the look so it stays on the hood.
#[og::returns(
    "Refused for a missing agent, skeleton, action or required bones, an invalid hold interval, or invalid inputs, or inside a system that does not read og.MotionAgent and og.Skeleton."
)]
pub fn react(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and humanoid og.Skeleton.
    entity: Entity,
    /// Action, direction, strength and timing.
    desc: ReactionDesc,
) -> Result<Void> {
}

/// The agent's current goal and queue.
#[og::returns(
    "Refused for an entity without og.MotionAgent, or inside a system that does not read og.MotionAgent."
)]
pub fn status(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<MotionStatus> {
}

/// Where the model runs: gpu (or cpu with the opt-in) once its weights are resident, none before (loading) or when they failed to load. Asking starts the load when no agent has yet.
#[og::returns("Never refused.")]
pub fn capabilities(
    /// The world.
    world: World,
) -> MotionCapabilities {
}

/// Where the motion model runs: gpu (the default, beside the renderer, cheapest per character) or cpu (across the lanes, each generation spread over the ticks before it is due, for a few characters). A presentation setting of this engine, outside the world: a snapshot does not keep it. No tick waits for it; results apply when they come back. A change after the first agent loads the model again and every agent's generated motion starts again.
#[og::returns("Refused for none.")]
pub fn setBackend(
    /// The world.
    world: World,
    /// cpu or gpu.
    backend: MotionBackend,
) -> Result<Void> {
}

/// Presentation-only readiness on both hosts, for a host's cover or presentation hooks: ready once generated frames and their palette exist for the current rendered frame (authored fallback does not count), or failed with a reason. Calling this during a simulation tick is refused with `DeterminismViolation`.
#[og::returns("Refused with DeterminismViolation during a simulation tick, or for an entity without og.MotionAgent.")]
pub fn presentation(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<MotionPresentationStatus> {
}

/// Give an agent a skeleton family of og-motion-train's files in place of the engine's humanoid model, or (both files empty) take it back. Its goals stay; its model starts again from its idle where the Transform stands. The files are checked now, in the open bundle.
#[og::aliases("quadruped, animal motion, dog, horse, cat, motion matching, custom skeleton, generic rig, retarget motion")]
#[og::returns(
    "Refused for an entity without og.MotionAgent, a file the bundle lacks or that is not the format named, a rig whose skeleton is not the model's, a bones pair not written joint=bone, or inside a system that does not read og.MotionAgent."
)]
pub fn setFamily(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The model or rig, the bone pairs and the preview.
    desc: MotionFamilyDesc,
) -> Result<Void> {
}

/// Draw a family agent as a simulated body its trained policy moves: the policy acts on an articulated body in physics (the body's own rate, 480 or 960 Hz; the policy at its control_hz) toward the speed and turn its goals move the Transform at, and the body is drawn where physics carries it, starting on the Transform, skinned on the og.Skeleton (each link's turn on the family joint it drives) or as lines. Presentation only, as the family's model: the goals still move the Transform, which the body follows by its commands alone and can fall behind. With `stand` it stands while the goals ask no motion, handed over by `handoff`. An empty policy takes it back.
#[og::aliases("physics character, active ragdoll, simulated character, physics animation, motor control, policy, reinforcement learning")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or a family, a policy the bundle lacks, that is not og-embodied/2 or that carries no body, a stand that is not an og-motor-skill/1 with feedback of the policy's family at a rate dividing the body's, a handoff that is not soma-handoff/1 or without a stand, or inside a system that does not read og.MotionAgent."
)]
pub fn embody(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and a family.
    entity: Entity,
    /// The policy.
    desc: EmbodyDesc,
) -> Result<Void> {
}

/// Have an embodied agent (og.motion.embody) perform a trained skill, now: its body's servos aim at the skill's targets, one row each action at the skill's control_hz, in place of its policy's, with the skill's feedback (`soma-ankle/1` keeps the centre of mass over the feet). Once the skill ends the policy takes the body back, unless the skill has feedback and the goals ask no motion, when its last row is held. Simulation state (saved and replayed), simulated by the presentation like the body.
#[og::aliases("jump skill, pounce, landing, motor skill, physics animation, trained move")]
#[og::returns(
    "Refused for an entity without og.MotionAgent, one not embodied, a skill the bundle lacks or that is not og-motor-skill/1, one of another family or acting at a rate that does not divide the body's, or inside a system that does not read og.MotionAgent."
)]
pub fn perform(
    /// The world.
    world: World,
    /// An embodied entity with an og.MotionAgent.
    entity: Entity,
    /// The skill.
    desc: PerformDesc,
) -> Result<Void> {
}

/// Queue a clip of the agent's family after its other goals (or, with `interrupt`, in their place now): a `play` goal as long as the clip at its speed. A clip of another family skeleton is retargeted by joint names. With og.MotionAgent.drive the mover carries the Transform from where the clip starts to where it ends (its root's travel and turn), and the clip is drawn along its own path between; without drive it is drawn in place on the Transform.
#[og::returns(
    "Refused for an entity without og.MotionAgent or a family, a clip the bundle lacks or whose root matches no joint of the family, or inside a system that does not read og.MotionAgent."
)]
pub fn play(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and a family.
    entity: Entity,
    /// The clip, its speed and its blend.
    desc: PlayClipDesc,
) -> Result<Void> {
}

/// Play a clip over part of a family agent's body, by name: masked to joints and their subtrees, in place of the motion beneath or added to it, once or repeating. Simulation state (saved and replayed), drawn by the presentation; an empty clip releases the named layer.
#[og::aliases("animation layer, upper body, partial body, additive animation, mask, wave while walking, overlay clip")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or a family, an empty name, a clip the bundle lacks or whose root matches no joint of the family, a mask naming no joint of the family, more than 8 layers, or inside a system that does not read og.MotionAgent."
)]
pub fn layer(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and a family.
    entity: Entity,
    /// The layer's name, clip, mask and timing.
    desc: LayerDesc,
) -> Result<Void> {
}

/// Steer a family agent's model: a style in place of its goals' own, or the trajectory itself. Simulation state (saved and replayed), read only by the presentation. An empty desc releases it.
#[og::returns(
    "Refused for an entity without og.MotionAgent or a model, a style the model lacks, styles or a trajectory of the wrong length or not finite, or inside a system that does not read og.MotionAgent."
)]
pub fn steer(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and a model.
    entity: Entity,
    /// The style or the trajectory.
    desc: SteerDesc,
) -> Result<Void> {
}

/// What one of og-motion-train's files holds: its format, family, joints, styles and, for a clip, its length.
#[og::returns("Refused for an asset the bundle lacks or that is not a motion file.")]
pub fn info(
    /// The world.
    world: World,
    /// The asset id, such as `motion/wolf.safetensors`.
    path: String,
) -> Result<MotionFileInfo> {
}

/// A family agent's pose as presented at this frame. Calling this during a simulation tick is refused with `DeterminismViolation`, as og.motion.presentation is.
#[og::returns(
    "Refused with DeterminismViolation during a simulation tick, for an entity without og.MotionAgent or a family, or before the agent is first presented."
)]
pub fn skeleton(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent and a family.
    entity: Entity,
) -> Result<MotionSkeletonPose> {
}

/// The model's pose library, by name: idle, walk, run, jump, crouch, wave, cheer. Fixed by the engine's version, known before the weights are resident, so a goal's pose is checked the same everywhere.
#[og::returns("The names.")]
pub fn poses() -> List<String> {}
