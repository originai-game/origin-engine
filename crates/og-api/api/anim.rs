//! Skeletal animation over og-anim: glTF skins and clips (loaded with og.load.animation), blend-tree graphs with layered state machines, root motion, two-bone and FABRIK IK and blendshapes, evaluated by the engine's og.anim system after the game's systems and before physics.
//! Game code sets players, graph parameters and IK targets; og.anim writes the pose (world state, the `og.anim` state block), the joint palette, root motion into og.Transform and the fields marked written. Asset handles (og.load.animation, og.anim.graph): 0 is none.
//! Clips bind to nodes by name; assets are not world state.
#![og::module(
    anim,
    core(
        SkeletonAsset,
        ClipAsset,
        GraphAsset,
        CrowdMakeup,
        CrowdAnimation,
        Skeleton,
        BoneAttachment,
        AnimationPlayer,
        AnimationGraph,
        Flipbook,
        FlipbookEvent,
        graph,
        crowdMakeup,
        setParams,
        stride,
        gaitSpeed,
        turn,
        stateName,
        clip,
        libraryClip,
        playGroup,
        ClipInfo,
        Animation,
        GraphDesc,
        CrowdMakeupDesc,
        FlipbookInfo
    )
)]

/// A rig: a glTF's nodes in topological order with their rest transforms, and its skins (joints and inverse bind matrices).
#[og::handle]
pub struct SkeletonAsset;

/// An animation clip, resampled at the cook's rate, with its markers.
#[og::handle]
pub struct ClipAsset;

/// A structured blend-tree graph whose clip references were resolved to clip handles.
#[og::handle]
pub struct GraphAsset;

/// What a crowd is made of, from og.anim.crowdMakeup: og.CrowdAnimation.makeup.
#[og::handle]
pub struct CrowdMakeup;

/// A SkeletonAsset handle field.
#[og::column(array = Uint32Array, stride = 2, value = SkeletonAsset)]
pub struct SkeletonAsset;

/// A ClipAsset handle field.
#[og::column(array = Uint32Array, stride = 2, value = ClipAsset)]
pub struct ClipAsset;

/// A GraphAsset handle field.
#[og::column(array = Uint32Array, stride = 2, value = GraphAsset)]
pub struct GraphAsset;

/// A CrowdMakeup handle field.
#[og::column(array = Uint32Array, stride = 2, value = CrowdMakeup)]
pub struct CrowdMakeup;

/// What the root joint's motion does to the entity.
pub enum RootMotion {
    /// The root animates in place; the entity does not move. The root joint's horizontal (xz) travel is held at its rest place, so a travelling clip (a run, a swing on a rope) plays on the spot; its height and turns still animate.
    off,
    /// The root's horizontal (xz) travel and yaw move og.Transform.
    planar,
    /// The root's whole translation and rotation move og.Transform.
    full,
}

/// A RootMotion field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = RootMotion)]
pub struct RootMotion;

/// Where extracted root motion is applied.
pub enum RootMotionMode {
    /// Write the entity Transform directly.
    transform,
    /// Pass world displacement to CharacterController for collision-safe sweeping.
    controller,
    /// Only write rootDelta and rootYawDelta: the game moves the character by them.
    report,
}

/// A RootMotionMode field.
#[og::column(array = Uint32Array, stride = 1, value = RootMotionMode)]
pub struct RootMotionMode;

/// Who decides blendshape weights.
pub enum BlendshapeSource {
    /// Game code writes w0...w7.
    component,
    /// The playing clips' weight channels write them.
    clips,
}

/// A BlendshapeSource field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = BlendshapeSource)]
pub struct BlendshapeSource;

/// How an IK chain is solved.
pub enum IkSolver {
    /// Analytic two-bone (thigh, shin, foot), bending towards the pole.
    twoBone,
    /// FABRIK over `bones` bones, iteratively.
    fabrik,
}

/// An IkSolver field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = IkSolver)]
pub struct IkSolver;

/// What an IK chain's target and pole are relative to.
pub enum IkSpace {
    /// True world space (including all `og.Parent` transforms, matching FootLock, Hang and SpringBone).
    world,
    /// The skeleton's model space.
    model,
}

/// An IkSpace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = IkSpace)]
pub struct IkSpace;

/// A posed skeleton: the entity is drawn skinned by the joint palette og.anim writes each tick. The pose itself (every node's local transform) is world state kept by the `og.anim` state block.
#[og::component]
pub struct Skeleton {
    /// The skeleton asset (og.load.animation's `skeleton`); 0 is none.
    pub asset: SkeletonAsset,
    /// Which of the asset's skins the joint palette is for (glTF skin index).
    #[og::min(0)]
    pub skin: u32,
    /// Off holds XZ in place for controller-owned travel. Planar extracts XZ and yaw, including an in-place clip's recorded velocity. Full extracts the animated 3D motion.
    pub rootMotion: RootMotion,
    /// Apply extracted motion to Transform or to the CharacterController sweep, or only report it. Controller mode requires that component.
    pub rootMotionMode: RootMotionMode,
    /// Written: extracted world-space displacement this tick.
    #[og::unit(m)]
    #[og::readonly]
    pub rootDelta: Vector3,
    /// Written: extracted yaw this tick.
    #[og::unit(rad)]
    #[og::readonly]
    pub rootYawDelta: f32,
    /// The joint whose motion is extracted (an index into the skin's joints; 0 is its first joint, usually the hips).
    #[og::min(0)]
    pub rootJoint: u32,
    /// Written: the number of joints in the palette (0 until the first tick).
    #[og::readonly]
    pub jointCount: u32,
    /// Poses the skeleton every this many ticks (1: every tick), for crowds and distant characters: the game picks the period (by distance, importance or budget). Between posed ticks clip times, markers (og.AnimationEvent) and root motion still advance every tick and an og.Hang still places the Transform, while the pose, joint palette, blendshape weights and the IK, look-at, foot lock and spring bone results hold what the last posed tick left; spring bones and foot-lock releases then step by the time since it. Which ticks pose is fixed by the tick and the entity, spread across the period, so it replays and restores alike; a new skeleton, skin or blendshape mesh poses at once.
    #[og::min(1)]
    #[og::default(1)]
    pub updateEvery: u32,
}

/// An entity parented to an animated bone, as a child of a three.js Bone. Its og.Parent must name an entity with og.Skeleton. Its og.Transform is the offset in that bone's frame; the engine composes MatrixWorld as the parent's world matrix times the posed node's model matrix times that offset. Children use the normal parent chain. Dynamic rigid bodies cannot own an attached transform; use a kinematic body instead.
/// Update systems read the previous completed tick's final FootLock/IK/LookAt/spring pose, late ones (SystemDesc.phase) this tick's; never the interpolated draw. Before tick 1: rest bone frame, but no MatrixWorld; use getNodeMatrix.
/// What a person holds goes on `leftHand` or `rightHand`, and the fingers close on it (`grip`). Hands differ in size and in how they rest, so work its place out from the person's own: its handle runs across the palm towards the index finger, a fifth of the hand's width (index knuckle to little) short of the middle knuckle, and stands off the palm's bones, the way it faces, by three tenths of that width and half its own thickness. An imported person's bones rest along the world's axes, so what og.anim.humanoid gives is in the hand's frame as it is:
#[doc = r#"```ts
import { og, quat, vec3, type Entity, type PropSpot, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

/** Puts `thing` in a person's hand by its handle: og.procgen.prop's spot `grip`, or for a model of your own the handle's middle, its thickness, and a turn whose +y runs up it and +z the way it strikes. */
export function take(world: World, person: Entity, thing: Entity, handle: Pick<PropSpot, "position" | "quaternion" | "size">, side: "left" | "right" = "right"): void {
  const { asset, skin } = must(world.get(person, og.Skeleton));
  const { bones } = must(og.anim.humanoid(world, { skeleton: asset, skin }));
  const bone = (name: string) => bones.find((b) => b.bone === side + name)!;
  const hand = bone("Hand"), from = (name: string) => vec3.sub(bone(name).restPosition, hand.restPosition);
  const knuckle = from("MiddleProximal"), across = vec3.sub(from("IndexProximal"), from("LittleProximal"));
  const width = vec3.length(across), short = 1 - width / 5 / vec3.length(knuckle);
  const middle = vec3.add(vec3.scale(knuckle, short), vec3.scale(hand.palmNormal!, width * 0.3 + handle.size.x / 2));
  const turn = quat.multiply(og.transform.face({ x: 0, y: 0, z: 0 }, knuckle, across), quat.invert(handle.quaternion));
  must(world.insert(thing, og.Parent, { entity: person }));
  must(world.set(thing, og.Transform, { position: vec3.sub(middle, vec3.applyQuaternion(handle.position, turn)), quaternion: turn }));
  must(world.insert(thing, og.BoneAttachment, { bone: `${side}Hand` }));
}
```"#]
#[og::aliases(
    "attach to bone, bone socket, Unreal socket, Unity parent to bone, three.js bone.add"
)]
#[og::component]
pub struct BoneAttachment {
    /// A node index in Animation.nodes (used when `bone` is empty). Non-joint glTF socket helpers work here. Use Animation.nodes.indexOf(name); 0 selects the first node.
    #[og::min(0)]
    pub node: u32,
    /// Unified bone/node name in Animation.nodes (takes precedence over `node` when non-empty).
    pub bone: str<64>,
    /// Whether to inherit the bone's scale; defaults to false (orthonormalizes the bone basis to strip Mixamo/FBX 0.01 cm rig scale).
    pub inheritScale: bool,
    /// On a person's leftHand or rightHand: how far the fingers close on what hangs there, 1 until each meets its mesh, whatever the clip has them do; 0 leaves them to the clip, or at ease under one without finger tracks. The thing stays where og.Transform has it: only fingers move. One out of their reach (a watch, a tray on the palm) does not close them.
    #[og::min(0)]
    #[og::max(1)]
    #[og::default(1)]
    pub grip: f32,
}

/// Plays a clip on a model on the GPU, for crowds: on an entity with og.Model and no og.Skeleton (which og.anim would pose on the CPU), the model is drawn skinned by `clip` baked into joint palettes, shared by every entity playing that clip on that skeleton. Nothing reads the pose (no markers, root motion, IK, blendshapes or joint attachments).
/// On first draw or a clip cut, time is `offset` plus `speed` times world time. While drawn, speed changes apply from the start of the current tick without jumping, and offset changes shift playback by the difference. Only drawn ticks supply speed samples. Drawn only, never fed back; TAA takes its motion vectors from the frame before.
/// No two that share a model look quite alike: each has its own height, build, shade, stride, pace and place in a looping clip (`variation`).
#[og::aliases(
    "crowd, soldiers, army, troops, horde, villagers, townspeople, zombies, different soldiers in a crowd, crowd variety, individual variation, unlike people, identical clones, marching in step, animation offset per instance"
)]
#[og::component]
#[og::split(render3d)]
pub struct CrowdAnimation {
    /// The skeleton asset of the model (og.load.animation's `skeleton`); 0 draws nothing posed.
    pub skeleton: SkeletonAsset,
    /// Which of the skeleton's skins poses the model (glTF skin index).
    #[og::min(0)]
    pub skin: u32,
    /// The clip played (og.load.animation's `clips`); 0 holds the rest pose.
    pub clip: ClipAsset,
    /// On a clip switch, blend from the outgoing baked pose over this many seconds. Zero cuts immediately.
    #[og::unit(s)]
    #[og::min(0)]
    pub fade: f32,
    /// Seconds into the clip at the world's time 0.
    #[og::unit(s)]
    #[og::tunable]
    pub offset: f32,
    /// Playback rate (1 = as authored, negative plays backwards).
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Wrap at the end of the clip; otherwise hold its last frame.
    #[og::default(true)]
    pub r#loop: bool,
    /// Frames per second the clip is baked at (the GPU blends between them): more is smoother and costs more memory, `rate` × the clip's seconds × its joints × 64 bytes, once per clip.
    #[og::default(30)]
    #[og::min(1)]
    #[og::max(120)]
    pub rate: f32,
    /// The model-space radius, about impostorCenter, of a sphere that holds the whole cycle: distant copies draw as animated impostors of it. -1, the default: the engine takes the sphere from the clip's own bounds (impostorCenter is not read), for copies far enough away to draw one. 0: none, mesh LODs at every distance. Looping clips share an atlas per model, clip and bake settings, drawn when one atlas texel projects below a pixel. Fades, non-looping clips, models over eight parts and transparent, transmissive, dissolving or custom-shaded surfaces keep meshes.
    #[og::default(-1)]
    #[og::unit(m)]
    #[og::min(-1)]
    #[og::tunable]
    pub impostorRadius: f32,
    /// Centre of that sphere in model space where impostorRadius is above 0, for example (0, 1, 0) for a two-metre walker rooted at the feet.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub impostorCenter: Vector3,
    /// How far this one is drawn from the model and the clip as they are. At 1 it stands up to 2.5% taller or shorter and 4% broader or slimmer, is up to 8% darker with next to no change of hue, and in a looping clip strides up to 6% longer or shorter, at the pace that keeps its feet where they land, from its own place in the clip. A clip that does not loop keeps the time and speed it is given. 0 draws all alike, in step where `offset` agrees: robots on parade. Drawn only: colliders, hits and every other part of the simulation keep the size og.Transform gives.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub variation: f32,
    /// What this one is dealt a body, helmet, armour, weapon, colours and dirt from (og.anim.crowdMakeup), by `seed`. 0: og.Model's own model as it is.
    pub makeup: CrowdMakeup,
    /// Which individual this is: the same seed is the same one in every run. 0 takes the entity's own index, which a replay repeats; give a seed to one that is spawned again and must look the same.
    #[og::min(0)]
    pub seed: u32,
    /// Horizontal camera directions in the atlas.
    #[og::default(16)]
    #[og::min(4)]
    #[og::max(32)]
    #[og::tunable]
    pub impostorViews: u32,
    /// Evenly spaced animation samples per loop, independent of rate.
    #[og::default(16)]
    #[og::min(2)]
    #[og::max(32)]
    #[og::tunable]
    pub impostorFrames: u32,
    /// Pixels per tile side. Atlas area grows quadratically with this value.
    #[og::default(64)]
    #[og::min(16)]
    #[og::max(256)]
    #[og::tunable]
    pub impostorSize: u32,
    /// Camera elevation above the horizon in degrees. Zero uses 10 degrees.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(60)]
    #[og::tunable]
    pub impostorElevation: f32,
}

/// Plays one clip on a skeleton. Alone it poses the skeleton from its rest pose; with an og.AnimationGraph it plays over the graph's result with `weight`. Changing `clip` cross-fades from the previous one over `fade`; a clip change starts the new clip at 0 (or at `time` if the game wrote it in the same tick).
#[og::aliases("play animation, character animation, animate a model, play a clip, walk cycle, idle loop, Animator, AnimationPlayer, clip playback")]
#[og::component]
pub struct AnimationPlayer {
    /// The clip asset; 0 plays nothing.
    pub clip: ClipAsset,
    /// The playback position; written every tick, set it to seek (no markers fire across a seek).
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// Playback rate (1 = as authored, negative plays backwards).
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Wrap at the end of the clip; otherwise hold the last frame and set `finished`.
    #[og::default(true)]
    pub r#loop: bool,
    /// How much of the pose this player decides (0 = none, 1 = all).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Cross-fade duration when `clip` changes.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// Stepped playback: each pose is held for 1/stepFps seconds, the clip sampled at its time floored to that step (12 is stop motion "on twos", 8 on threes), the same on every tick rate; 0 samples every tick. `time`, markers and root motion stay continuous; a one-shot still ends on its last frame.
    #[og::min(0)]
    #[og::max(60)]
    #[og::tunable]
    pub stepFps: f32,
    /// Written: a non-looping clip reached its end.
    #[og::readonly]
    pub finished: bool,
}

/// Runs a blend-tree graph (og.anim.graph) on a skeleton: its layers' state machines pick motions by up to 32 named parameters (`params` + one-shot `triggers`, set by name with `og.anim.setParams`).
/// On an og.Flipbook or og.Skeleton2D entity a GraphDesc.sprite graph drives it instead. A flipbook shows the heaviest clip (an upper override layer at weight 0.5 or more wins) at its rate, cutting on frame ends and keeping the phase within a state or sync group; a 2D skeleton blends the two heaviest clips and cross-fades over a transition's `fade`. Additive layers and masks are skeleton-only.
/// Controller example for `src/main.ts`. Install both packs with `og apply --ops '[{"op":"installPack","kind":"anim","pack":"everyday"},{"op":"installPack","kind":"anim","pack":"quaternius-ual"}]'`. WASD walks, Shift runs, Space jumps at rest or in motion. `og.anim.stride` makes the graph of the everyday clips, on any person: stand, set off, walk, run, stop on either foot and turn on the spot. `og.anim.travel` steers it and answers how to move and turn the body: pass `acceleration` for a heavier or a snappier character. The mannequin and its jump come from the other pack. The controller owns travel and gravity, and holds the feet to steps and slopes (CharacterController.footLock). The stride keeps its phase under the jump layer. `air` switches to landing during descent at rest or on contact while running. `blend` restores the stride on descent. `floor` smooths the visual body's height on steps without moving its collider. Set `jumpSpeed` in m/s, `stepHeight` and `snapDistance` in metres.
#[doc = r#"```ts
import { defineSystem, og } from '@origingame/engine';

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw Error(r.reason);
  return r.value;
}

const drive = defineSystem('Drive', {
  reads: [og.Input], writes: [og.Transform, og.AnimationGraph, og.Skeleton, og.CharacterController],
}, (_, time, w) => {
  const actor = w.find('walker')!;
  const motor = w.find('motor')!;
  const tr = must(w.get(motor, og.Transform));
  const down = (name: string) => Number(og.input.action(w, name)?.down === true);
  const x = down('left') - down('right'), z = down('forward') - down('back');
  const pace = (down('run') ? 3.6 : 1.4) / (Math.hypot(x, z) || 1);
  const { heading, velocity: move } = must(og.anim.travel(w, actor, {
    heading: og.transform.heading(tr.quaternion), velocity: { x: x * pace, y: 0, z: z * pace }, dt: time.scaledDt,
  }));
  must(w.set(motor, og.Transform, { quaternion: og.transform.fromHeading(heading) }));
  const speed = Math.hypot(move.x, move.z);
  // The stride's own five parameters come first.
  const [wasAir, weight = 0, previousY = tr.position.y] = must(w.get(actor, og.AnimationGraph)).params.slice(5);
  const body = must(w.get(motor, og.CharacterController));
  must(w.set(motor, og.CharacterController, { jump: down('jump') > 0, move }));
  const flying = !body.grounded && (body.velocity.y !== 0 || wasAir === 1);
  const run = Math.min(1, speed / 3.6);
  const descent = Math.min(1, Math.max(0, -body.velocity.y / Math.max(0.01, body.jumpSpeed)));
  // At rest, unfold the legs before contact. Don't restart launch if input
  // changes during the landing fade. A running stride already reaches down.
  const air = flying && (descent === 0 || (wasAir === 1 && (speed > 0 || descent < 0.5)));
  const limit = 1 - run * 0.28 - (0.6 + 0.05 * run) * descent;
  const blend = flying ? Math.min(limit, weight + time.scaledDt / 0.16)
    : Math.max(0, weight - time.scaledDt / 0.4);
  const y = tr.position.y;
  const floor = body.grounded && !wasAir ? previousY + (y - previousY) * Math.min(1, time.scaledDt * 10) : y;
  must(w.set(actor, og.Transform, { position: { x: 0, y: floor - y, z: 0 } }));
  must(og.anim.setParams(w, actor, { air, blend, floor }));
});

const follow = defineSystem('Follow', {
  phase: 'late', reads: [og.AnimationGraph], writes: [og.Camera, og.Transform],
}, (_, _time, w) => {
  // Physics moved the capsule after IK. Keep the pose at the height IK used.
  const actor = w.find('walker')!;
  const { x, y, z } = must(w.get(w.find('motor')!, og.Transform)).position;
  const floor = must(w.get(actor, og.AnimationGraph)).params[7]!;
  must(w.set(actor, og.Transform, { position: { x: 0, y: floor - y, z: 0 } }));
  const camera = must(w.resource(og.Camera));
  camera.position = { x: x + 3, y: floor + 1.3, z: z + 3 };
  camera.quaternion = og.transform.lookAt(camera.position, { x, y: floor + 1, z });
  camera.fov = 34;
});

export default og.game({ tick: 60, seed: 1, systems: [drive, follow], start(w) {
  for (const [name, control] of Object.entries({
    forward: 'KeyW', back: 'KeyS', left: 'KeyA', right: 'KeyD', run: 'ShiftLeft', jump: 'Space',
  })) must(og.input.defineAction(w, { name, bindings: [{ control }] }));
  const ground = must(w.spawn({ position: { x: 0, y: -0.25, z: 0 } }));
  must(w.insert(ground, og.Collider, { shape: 'box', size: { x: 100, y: 0.5, z: 100 } }));
  const sun = must(w.spawn({ quaternion: og.transform.lookAt(
    { x: 0, y: 0, z: 0 }, { x: -0.52, y: -0.85, z: -0.63 }) }));
  must(w.insert(sun, og.DirectionalLight, { intensity: 1.6, castShadow: true }));
  const id = 'base/anim/quaternius-ual/ual1-root-motion';
  const motor = must(w.spawn({ name: 'motor' }));
  const actor = must(w.instantiate(must(og.load.gltf(w, id)), { name: 'walker', parent: motor }));
  const anim = must(og.load.animation(w, id));
  must(w.insert(motor, og.Collider, { shape: 'capsule', radius: 0.34,
    height: 1.1, offset: { x: 0, y: 0.89, z: 0 } }));
  must(w.insert(motor, og.CharacterController, { stepHeight: 0.25, snapDistance: 0.3, jumpSpeed: 3.8 }));
  must(w.insert(actor, og.Skeleton, { asset: anim.skeleton }));
  const clip = (id: string) => must(og.anim.libraryClip(w, { id: `base/anim/everyday/${id}`, target: anim.skeleton }));
  const base = og.anim.stride({
    still: clip('walk#still'), start: clip('walk#start'), walk: clip('walk#walk'), run: clip('run#run'),
    stop: clip('walk#stop'), turnLeft: clip('walk#turnLeft'), turnRight: clip('walk#turnRight'),
  });
  const graph = must(og.anim.graph(w, {
    clips: [...base.clips!, ...anim.clips], params: [...base.params!, 'air', 'blend', 'floor'],
    motions: {
      ...base.motions,
      leap: { kind: 'clip', clip: 'Jump_Start', looping: false },
      float: { kind: 'clip', clip: 'Jump_Loop' },
      land: { kind: 'clip', clip: 'Jump_Land', looping: false },
    },
    layers: [...base.layers!, { name: 'jump', entry: 'land', weightParam: 'blend', states: [
      { name: 'leap', motion: 'leap', duration: 0.44 },
      { name: 'float', motion: 'float' },
      { name: 'land', motion: 'land' },
    ], transitions: [
      { from: 'land', to: 'leap', fade: 0, conditions: [{ param: 'air', op: 'eq', value: 1 }] },
      { to: 'land', fade: 0.17, conditions: [{ param: 'air', op: 'eq', value: 0 }] },
      { from: 'leap', to: 'float', fade: 0.1, exit: 0.65 },
    ] }],
  }));
  must(w.insert(actor, og.AnimationGraph, { asset: graph }));
} });
```"#]
#[og::aliases("character animation, animate a character, locomotion, blend idle walk and run, transition between animations, blend tree, animation state machine, Animator Controller, Mecanim, AnimationTree, Animation Blueprint")]
#[og::component]
pub struct AnimationGraph {
    /// The graph asset; 0 is none.
    pub asset: GraphAsset,
    /// How much of the pose the graph decides over the rest pose.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// A playback-rate multiplier for every layer.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Up to 32 named parameter values in the graph's declared `params` order.
    pub params: List<f32, 32>,
    /// Bitmask of pending one-shot trigger parameters (bit i = slot i); consumed automatically after evaluation.
    pub triggers: u32,
    /// Written: the base layer's current state (its index in the graph file).
    #[og::readonly]
    pub state: u32,
    /// Written: seconds since the base layer entered `state`.
    #[og::unit(s)]
    #[og::readonly]
    pub stateTime: f32,
}

/// Drive one glTF morph target from a joint after pose constraints. Put each driver on its own entity. Its smoothstep weight replaces just this mesh and target (including at zero), after og.Blendshapes and before og.LipSync. It also takes over a target the model weighs by its own pose, as a file.model human does at its joints. Remove or disable it to restore the base weight. Two active drivers for one slot are an error.
#[og::component]
pub struct PoseMorph {
    /// Entity carrying og.Skeleton.
    pub skeleton: Entity,
    /// glTF mesh index, not a primitive or a broadcast.
    pub mesh: u32,
    /// Zero-based morph target on this mesh.
    #[og::max(127)]
    pub target: u32,
    /// Index into Animation.nodes when bone is empty.
    pub joint: u32,
    /// Node name, taking precedence over joint.
    pub bone: str<64>,
    /// Unit axis in bind-local space. Measure signed twist about it (zero at the perpendicular half-turn singularity).
    #[og::default(1, 0, 0)]
    pub axis: Vector3,
    /// For ball joints, set a unit target direction in bind-local space to measure the angle between the rotated axis and this direction instead. Zero selects twist.
    pub direction: Vector3,
    /// Angle giving zero weight.
    #[og::unit(rad)]
    pub start: f32,
    /// Angle giving full weight. May be below start but not equal to it.
    #[og::unit(rad)]
    #[og::default(1)]
    pub full: f32,
    /// Release this target without removing the component.
    pub disabled: bool,
}

/// Morph-target weights of the skeleton entity's mesh, in the order of the glTF mesh's targets, up to 128 targets (w0...w7, then `influences`). With `source` clips the playing clips' weight channels write them; with `component` game code does. Under TAA a morphing mesh has motion vectors from its previous weights, so a talking face does not ghost.
#[og::aliases(
    "morph targets, shape keys, facial expression, face expression, smile, blend shapes, three.js morphTargetInfluences"
)]
#[og::component]
pub struct Blendshapes {
    /// Blink at irregular intervals on named eyelids (eyes_closed_l/r, eyeBlinkLeft/Right or blink). On by default, and in a posed model without this component too: insert it with autoBlink false for eyes that stay as they are posed, as a corpse's or a sleeper's. Like emotion and speech, this is a draw-only layer on matching shapes across all primitives, independent of the indexed weights' mesh.
    #[og::default(true)]
    pub autoBlink: bool,
    /// Signed expression: -1 frowns, 0 rests, 1 smiles. Uses named GNM or ARKit targets where present.
    #[og::min(-1)]
    #[og::max(1)]
    pub emotion: f32,
    /// Speech intensity for dialogue without audio. Set to zero at rest. Use og.LipSync.named for a voice instead.
    #[og::min(0)]
    #[og::max(1)]
    pub speech: f32,
    /// Who decides the weights: component (game code writes w0...w7) or clips (the animation writes them).
    pub source: BlendshapeSource,
    /// The glTF mesh index whose targets the weights drive (0 is the first mesh; -1 broadcasts to all morph meshes on the model).
    #[og::min(-1)]
    pub mesh: i32,
    /// Weight of target 0.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w0: f32,
    /// Weight of target 1.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w1: f32,
    /// Weight of target 2.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w2: f32,
    /// Weight of target 3.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w3: f32,
    /// Weight of target 4.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w4: f32,
    /// Weight of target 5.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w5: f32,
    /// Weight of target 6.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w6: f32,
    /// Weight of target 7.
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub w7: f32,
    /// Weights of targets 8 to 127, as three.js morphTargetInfluences past the first eight (w0...w7): influences[k] drives target 8 + k; past the list's length 0. A face rig's 52 ARKit shapes fit. Clips write it with `source` clips, as they write w0...w7.
    pub influences: List<f32, 120>,
}

/// An inverse-kinematics constraint on a skeleton, applied after its clips and graph: the chain of `bones` bones ending at joint `tip` turns so the tip reaches `target`. Put it on its own entity (a skeleton can have many chains); chains apply in query order.
#[og::aliases(
    "inverse kinematics, IK, reach, two-bone IK, FABRIK, CCD, hand IK, Unity Two Bone IK constraint"
)]
#[og::component]
pub struct IkChain {
    /// The entity with the og.Skeleton this chain bends.
    pub skeleton: Entity,
    /// The end joint (an index into the skin's joints, used when `bone` is empty): the foot or the hand.
    #[og::min(0)]
    pub tip: u32,
    /// Unified end bone/node name in Animation.nodes (takes precedence over `tip` when non-empty).
    pub bone: str<64>,
    /// How many bones above the tip turn (two-bone always uses 2).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(32)]
    pub bones: u32,
    /// twoBone (analytic, with a pole) or fabrik (iterative, any length).
    pub solver: IkSolver,
    /// In model space, measure target and nonzero pole from this posed bone's position without inheriting rotation or scale. Empty uses the model origin; ignored in world space.
    pub originBone: str<64>,
    /// In model space, turn +X towards this posed bone from the origin, keeping +Y upright. Target, pole and targetQuaternion turn together. Use the same pair of shoulders on both hands to hold a prop through a torso turn. Empty or vertically aligned keeps model axes. Ignored in world space.
    pub axisBone: str<64>,
    /// Where the tip should be, in `space` (true world space for `world`, including all `og.Parent` transforms).
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub target: Vector3,
    /// A point the middle joint bends towards (two-bone); the zero vector keeps the animated bend.
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub pole: Vector3,
    /// What `target` and `pole` are relative to: world (true world space including all `og.Parent` transforms) or model.
    pub space: IkSpace,
    /// How much of the solved rotation is applied (0 = the animated pose, 1 = fully solved).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// FABRIK iterations at most.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(64)]
    pub iterations: u32,
    /// The tip distance (model units) at which the target counts as reached.
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tolerance: f32,
    /// Written: the tip is within `tolerance` of the target after solving.
    #[og::readonly]
    pub reached: bool,
    /// Written: the tip's distance from the target after solving, in model units.
    #[og::unit(m)]
    #[og::readonly]
    pub error: f32,
    /// Optional target orientation for the tip bone in `space`; zero quaternion leaves tip orientation unchanged.
    pub targetQuaternion: Quaternion,
    /// How much of `targetQuaternion` is blended onto the tip bone, multiplied by `weight` (0 = unused, 1 = full orientation match when `weight` is 1 too, as far as the tip's joint limit lets it turn). At `weight` 0 the tip does not turn. To turn only the wrist of a posed hand, set `solver` fabrik, `space` model, `originBone` to the same bone as `bone`, `target` zero and `rotationWeight` 1, and ease the turn with `weight`: the hand stays where its clip puts it. The default twoBone can move the hand some centimetres there, as it bends the elbow as a plain hinge even when the target is already reached.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub rotationWeight: f32,
}

/// An aim constraint on a skeleton, applied after its clips, graph and IK chains: `joint` turns so its `axis` points at `target` and its `upAxis` leans towards `up` (three.js Object3D.lookAt: +Z at the target, +Y up). The direction is held within maxYaw and maxPitch of the animated forward; with `bones` above 1 the joint's parents share the turn. Put it on its own entity (a head, the eyes, a turret's barrel); constraints apply in query order, and og.JointLimit clamps the joints it turns.
#[og::aliases(
    "head look, aim constraint, head tracking, Unity LookAt constraint, Multi-Aim constraint, Unreal Look At node"
)]
#[og::component]
pub struct LookAt {
    /// Aim both leftEye and rightEye at target with small shared eye movements. Ignores joint, bone and bones. Missing eyes are skipped; use separate bone constraints for other names.
    pub eyes: bool,
    /// The entity with the og.Skeleton this constraint turns.
    pub skeleton: Entity,
    /// The joint that aims (an index into the skin's joints, used when `bone` is empty): the head, an eye.
    #[og::min(0)]
    pub joint: u32,
    /// Unified aiming bone/node name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: str<64>,
    /// How many joints share the turn: `joint` and its parents (3 spreads a look over neck, chest and spine), each parent taking an even share and `joint` the rest.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(8)]
    pub bones: u32,
    /// The point to look at, in `space`.
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub target: Vector3,
    /// What `target` and `up` are relative to: world (true world space including all `og.Parent` transforms) or model.
    pub space: IkSpace,
    /// The joint's forward, in its own frame: the axis turned onto the target.
    #[og::default(0, 0, 1)]
    pub axis: Vector3,
    /// The joint's up, in its own frame: yaw turns about it, pitch towards it, and it rolls towards `up`.
    #[og::default(0, 1, 0)]
    pub upAxis: Vector3,
    /// The up hint, a direction in `space` the joint's `upAxis` leans to (three.js Object3D.up); the zero vector keeps the animated roll.
    #[og::default(0, 1, 0)]
    pub up: Vector3,
    /// The largest turn about `upAxis`, left or right of the animated forward.
    #[og::default(3.1416)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub maxYaw: f32,
    /// The largest turn towards or away from `upAxis`, from the animated forward.
    #[og::default(1.5708)]
    #[og::min(0)]
    #[og::max(1.5708)]
    #[og::unit(rad)]
    #[og::tunable]
    pub maxPitch: f32,
    /// How much of the turn is applied (0 = the animated pose, 1 = aimed).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Written: the target lay outside maxYaw or maxPitch, so the joint aims at the nearest direction inside them.
    #[og::readonly]
    pub clamped: bool,
    /// Rear seam dead band in radians; zero disables hysteresis.
    #[og::min(0)]
    #[og::unit(rad)]
    #[og::tunable]
    pub flipHysteresis: f32,
    /// Written: retained rear seam side, -1 or 1; zero uninitialised.
    #[og::readonly]
    pub yawSide: f32,
}

/// Override a joint's allowed swing cone and twist range from rest. og.IkChain and og.LookAt infer humanoid limits from the bind pose (elbow 0…145°, knee 0…130°, shoulder swing 135°, wrist 80°, neck 50°; JOA/JARM 2022, https://jssf.jp/medical/download/parlance1_2.pdf and Norkin & White, Measurement of Joint Motion, table A.1). A hinge has `swing: 0` and bends about `axis` from `twistMin` to `twistMax` in radians. Put one override per joint on its own entity; the full default cone and twist range free that joint. FootLock uses only explicit limits. Playback never clamps captured clips; inspect them with `og inspect move`. `file.move` applies limits at cook time unless `limits: false`.
#[og::component]
pub struct JointLimit {
    /// The entity with the og.Skeleton whose joint this limits.
    pub skeleton: Entity,
    /// The limited joint (an index into the skin's joints).
    #[og::min(0)]
    pub joint: u32,
    /// The twist axis in the joint's rest frame: along the bone for a ball joint, along the hinge for a hinge.
    #[og::default(0, 1, 0)]
    pub axis: Vector3,
    /// The cone half-angle the axis may swing away from its rest direction (0 locks it: a hinge; pi is free).
    #[og::default(3.1416)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub swing: f32,
    /// The least twist about `axis` from rest (a hinge's bend one way).
    #[og::default(-3.1416)]
    #[og::min(-3.1416)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub twistMin: f32,
    /// The most twist about `axis` from rest (a hinge's bend the other way).
    #[og::default(3.1416)]
    #[og::min(-3.1416)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub twistMax: f32,
}

/// Hold a low sole point under the ankle or ball after blending and root motion: for a foot a game places itself, such as on a slope the clips do not know, or a creature's. A person walking on an og.anim.stride graph, or any humanoid whose base layer has a `gait: true` blend1d, needs none: its feet follow slopes and steps and keep their place while clips blend, at most 8 cm from where the clips put them, and the recorded clips do the rest. An og.FootLock on such a foot replaces that; `{skeleton: actor, bone, weight: 0}` leaves the foot to the clips. No per-step keys or masks. Horizontal drift alone cannot release a reachable planted foot. On lift-off the correction fades over `release`. Saved in the `og.anim` state block.
#[og::component]
pub struct FootLock {
    /// The entity with the og.Skeleton whose foot this holds.
    pub skeleton: Entity,
    /// The foot joint (an index into the skin's joints, used when `bone` is empty); the two bones above it are the leg that bends.
    #[og::min(0)]
    pub foot: u32,
    /// Unified foot bone/node name in Animation.nodes (takes precedence over `foot` when non-empty).
    pub bone: str<64>,
    /// How much of the lock is applied (0 = the animated foot, 1 = held).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Seconds the foot takes to rejoin its animation once lifted (0: at once).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub release: f32,
    /// Farther than this from where the animation puts the foot, the lock lets go (a leg cannot stretch).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// Sole speed relative to the support for clip contacts. Gait blends allow extra landing speed based on leg length and travel speed. With ground projection only horizontal speed counts and lifts above 0.6 m/s break contact.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxPlantSpeed: f32,
    /// Ground ray reach above and below the foot; zero disables grounding: the foot is held where the clip puts it. Uses physics colliders, excluding the skeleton owner.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundReach: f32,
    /// With groundReach, probe ahead of the toe and behind the heel for flat steps up to this rise. Set to the controller's stepHeight. Zero uses only the original support ray.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub stepHeight: f32,
    /// Maximum pelvis lowering towards the ground; zero disables it.
    #[og::default(0.12)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub pelvisDrop: f32,
    /// Ankle-to-sole distance in metres. Zero uses the humanoid rig's rest height.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ankleHeight: f32,
    /// Always ground the foot onto terrain even when the clip does not report a plant (useful for uneven idle/slopes).
    pub alwaysGround: bool,
    /// Written: the playing clips plant the foot this tick.
    #[og::readonly]
    pub planted: bool,
    /// Written: the foot is held at its lock this tick.
    #[og::readonly]
    pub locked: bool,
}

/// A legged skeleton that steps as its entity moves. For animals and creatures with many legs; a person walks by recorded clips, og.anim.stride and og.anim.travel. The game moves the entity (og.Transform or a controller); og.anim measures how fast it goes and turns, chooses walk, trot or gallop by that speed over the legs' length, plants each foot on the ground ahead (physics colliders, or the entity's own height without them), holds it there until its turn to step, leans the body along the slope and bends every leg down to its foot within its joints' og.JointLimit. No clip is played, so any length and number of legs steps as its size asks. Put it beside og.Skeleton, with one og.GaitLeg entity per leg; og.procgen.creature's `legs` and `bones` say what those and the limits need. After clips and og.Hang, before og.FootLock and og.IkChain.
#[og::aliases("procedural locomotion, procedural walk, quadruped gait, footfall, legged creature, spider walk, animal walk cycle, foot placement")]
#[og::component]
pub struct Gait {
    /// Its head's bone name in Animation.nodes. Its neck then makes up for the trunk's pitch and nods with its stride, and the head goes along with less than half of that; empty, both are carried along with the trunk.
    pub head: str<64>,
    /// How many bones above the head are its neck.
    #[og::max(16)]
    pub neck: u32,
    /// How much of all this replaces the pose: a bird gives its legs up as it takes off and takes them back to land. From 0 it starts afresh.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Written: where in the cycle it is (0..1); 0 as the hindmost left foot lands.
    #[og::readonly]
    pub phase: f32,
    /// Written: the pattern its feet fall in, blended: 0 walk, 1 trot, 2 gallop.
    #[og::readonly]
    pub pattern: f32,
    /// Written: the share of a cycle each foot stands.
    #[og::readonly]
    pub stand: f32,
    /// Written: the entity's world velocity, settled over a tenth of a second.
    #[og::unit(mps)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub velocity: Vector3,
    /// Written: how fast it turns about up.
    #[og::unit(radps)]
    #[og::readonly]
    pub turn: f32,
    /// Written: the ground's slope ahead (rad), its height off the entity's origin (model units) and its slope to the left (rad).
    #[og::worldspace(none)]
    #[og::readonly]
    pub lean: Vector3,
    /// Written: how far its body hangs below its rest height for its legs to reach (model units).
    #[og::readonly]
    pub sink: f32,
    /// Written: how fast that grows (model units a second).
    #[og::readonly]
    pub sinks: f32,
    /// Written: how fast its body comes to its height over the ground under it, beside going up and down with its slope (model units a second).
    #[og::readonly]
    pub climbs: f32,
    /// Written: where the entity was last posed.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub place: Vector3,
    /// Written: the way it faced there.
    #[og::unit(rad)]
    #[og::readonly]
    pub heading: f32,
    /// Written: it has been posed since it was placed.
    #[og::readonly]
    pub started: bool,
}

/// One leg of an og.Gait skeleton, on an entity of its own. A leg that lies behind the others at rest steps first; feet side by side are a pair.
#[og::component]
pub struct GaitLeg {
    /// The entity with the og.Skeleton and og.Gait it carries.
    pub skeleton: Entity,
    /// The joint that stands (an index into the skin's joints, used when `bone` is empty).
    #[og::min(0)]
    pub foot: u32,
    /// Its bone name in Animation.nodes (takes precedence over `foot` when non-empty).
    pub bone: str<64>,
    /// How many bones above it turn: a CreatureLeg's `bones` less the last. All but the first, unless an og.JointLimit says otherwise, fold only the way they are bent at rest.
    #[og::default(2)]
    #[og::min(2)]
    #[og::max(16)]
    pub bones: u32,
    /// The lowest point under the standing bone at rest, in model space (CreatureLeg.sole); zero is straight below its joint at height 0.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub sole: Vector3,
    /// Written: it stands.
    #[og::readonly]
    pub planted: bool,
    /// Written: where it stands, or stood before this step.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub at: Vector3,
    /// Written: how far through its step it is (0..1).
    #[og::readonly]
    pub swing: f32,
    /// Written: the way the body faced as it was put down.
    #[og::unit(rad)]
    #[og::readonly]
    pub heading: f32,
    /// Written: how far the leg falls short of its foot's place; above a hair it is out of reach or its og.JointLimit are too tight.
    #[og::unit(m)]
    #[og::readonly]
    pub error: f32,
}

/// Beats a chain of bones to and fro as its entity moves: a fish's spine, a wing, a fin, a fluke. The game moves the entity; og.anim measures how fast it goes, speeds up and turns, and beats as often as a tail or wing sweeping so far has to at that speed (`strouhal`). No clip is played: it adds to the pose. One entity per chain, several on one skeleton; chains that keep time together name one of them as `leader`. After clips and og.Gait, before og.FootLock and og.IkChain, within each joint's og.JointLimit.
#[og::aliases("procedural swimming, fish swim, undulation, tail beat, wing flap, flapping, flight animation, fin, eel, dolphin, insect wing")]
#[og::component]
pub struct Stroke {
    /// The entity with the og.Skeleton whose joints this turns.
    pub skeleton: Entity,
    /// The chain's last joint (an index into the skin's joints, used when `bone` is empty).
    #[og::min(0)]
    pub joint: u32,
    /// Its bone name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: str<64>,
    /// How many joints turn: that one and its parents (1 is the joint alone).
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(64)]
    pub bones: u32,
    /// Where what it moves ends, the edge of a tail fin or a wing's tip, in the last joint's frame; zero uses its child.
    #[og::unit(m)]
    pub tailOffset: Vector3,
    /// What the joints turn about, in the skeleton's model space at rest: up for a fish, across for a dolphin, along the body for a wing. A beat starts the way a positive turn about it goes.
    #[og::default(0, 1, 0)]
    pub axis: Vector3,
    /// How far its last bone turns either way from rest in a full beat.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::unit(rad)]
    #[og::tunable]
    pub swing: f32,
    /// The first bone's share of that; those between lie evenly between. Unused by one bone.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub root: f32,
    /// How many waves lie along it, each bone turning later than the one before: 0 beats stiffly as an oar, 0.6 a trout, 1.5 an eel.
    #[og::tunable]
    pub waves: f32,
    /// How far its end sweeps from side to side in a beat, times beats a second, over its speed: 0.2 to 0.4 in most that swim or fly. 0 beats at `idle` alone.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub strouhal: f32,
    /// Beats a second at rest: a hovering bird, a fin that holds its place.
    #[og::min(0)]
    #[og::unit(hz)]
    #[og::tunable]
    pub idle: f32,
    /// The most beats a second; 0 for no limit.
    #[og::min(0)]
    #[og::unit(hz)]
    #[og::tunable]
    pub most: f32,
    /// The share of `swing` it beats with at rest, growing (or, above 1, shrinking) to all of it at `cruise`.
    #[og::min(0)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub quiet: f32,
    /// The speed from which it swings in full; 0 for one and a half of its own lengths a second.
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub cruise: f32,
    /// It beats for the speed it will have so much later: harder as it speeds up, and it coasts as it slows down.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(s)]
    #[og::tunable]
    pub surge: f32,
    /// The most its end bends round into the curve the entity goes along; 0 stays straight.
    #[og::min(0)]
    #[og::unit(rad)]
    #[og::tunable]
    pub steer: f32,
    /// A bend held all the time, shared evenly by its joints: a folded wing, a fin laid flat.
    #[og::unit(rad)]
    #[og::tunable]
    pub bend: f32,
    /// A bend it takes on only as it swings back, most halfway: a wing drawn in on its way up.
    #[og::unit(rad)]
    #[og::tunable]
    pub fold: f32,
    /// Another og.Stroke entity, itself without one, whose beat and effort this keeps; 0 beats on its own.
    pub leader: Entity,
    /// How much of a beat it comes after its leader.
    #[og::tunable]
    pub lag: f32,
    /// How fast the water or air itself goes by: a fish that holds its place in a stream beats against it.
    #[og::unit(mps)]
    pub flow: Vector3,
    /// A move in one tick that is a placement and not its speed; zero counts every move.
    #[og::min(0)]
    #[og::unit(m)]
    pub teleportDistance: f32,
    /// How much of all this is added to the pose.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Where in its beat it is (0..1), written. Set it as you spawn it, or a school beats as one.
    pub phase: f32,
    /// Written: beats a second.
    #[og::unit(hz)]
    #[og::readonly]
    pub rate: f32,
    /// Written: the share of `swing` it beats with.
    #[og::unit(ratio)]
    #[og::readonly]
    pub effort: f32,
    /// Written: the speed it beats for.
    #[og::unit(mps)]
    #[og::readonly]
    pub speed: f32,
    /// Written: the entity's world velocity, settled over a tenth of a second.
    #[og::unit(mps)]
    #[og::worldspace(none)]
    #[og::readonly]
    pub velocity: Vector3,
    /// Written: how fast the entity turns about `axis`.
    #[og::unit(radps)]
    #[og::readonly]
    pub turn: f32,
    /// Written: where the entity was last posed.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub place: Vector3,
    /// Written: how it was turned there.
    #[og::readonly]
    pub lastQuaternion: Quaternion,
    /// Written: it has been posed since it was placed.
    #[og::readonly]
    pub started: bool,
}

/// Turns a row of bones (a wing's flight feathers, a tail's, a fin's rays, a bat's fingers) together with two others: the first keeps to `from` as it was at rest, the last to `to`, and those between share the turn, so a row spread at rest stacks as the wing folds. Each stays on its own parent. og.procgen.creature gives such bones to a CreatureBlades row with `bones`. After og.Stroke and before og.FootLock, og.IkChain and og.SpringBone.
#[og::aliases("feather fan, folding wing, flight feathers, wing fold, tail fan, spread feathers, bat wing, share rotation")]
#[og::component]
pub struct Fan {
    /// The entity with the og.Skeleton whose joints this turns.
    pub skeleton: Entity,
    /// The row's first joint (an index into the skin's joints, used when `bone` is empty).
    #[og::min(0)]
    pub joint: u32,
    /// Its bone name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: str<64>,
    /// How many: that one and those after it among the skin's joints.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(256)]
    pub bones: u32,
    /// The bone the first keeps to; empty is the skin's first joint.
    pub from: str<64>,
    /// The bone the last keeps to; empty is `from`.
    pub to: str<64>,
    /// What `spread` turns about, in the skeleton's model space at rest.
    #[og::default(0, 1, 0)]
    pub axis: Vector3,
    /// How much farther the last is turned than the first, half of it each way: a tail opened to land.
    #[og::unit(rad)]
    #[og::tunable]
    pub spread: f32,
    /// How much of this replaces the pose.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
}

/// Root-motion warping window: while `active` and the skeleton's clip/state playback time lies within `[startTime, endTime]`, scales and steers extracted root motion so the character arrives smoothly at `target` (and optionally `targetQuaternion`) by `endTime`. Put it on its own entity or on the skeleton entity.
#[og::aliases("motion warping, root motion warp, attack lunge, vault alignment, finisher align")]
#[og::component]
pub struct MotionWarp {
    /// The entity with the og.Skeleton whose root motion is warped.
    pub skeleton: Entity,
    /// Target world position to reach by `endTime`.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub target: Vector3,
    /// Target world orientation (used when `warpRotation` is true).
    pub targetQuaternion: Quaternion,
    /// Clip/state playback time in seconds where warping begins.
    #[og::unit(s)]
    #[og::min(0)]
    pub startTime: f32,
    /// Clip/state playback time in seconds where warping finishes.
    #[og::unit(s)]
    #[og::min(0)]
    pub endTime: f32,
    /// Whether this warp window is currently active.
    pub active: bool,
    /// Whether to also warp yaw rotation toward `targetQuaternion`.
    pub warpRotation: bool,
    /// Blend weight of the warp (0 = unwarped root motion, 1 = full warp).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
}

/// A hang on a rope: og.anim places the skeleton entity's og.Transform so the `grip` joint, as this tick's clips pose it, sits at `point`, its +Y running from the grip towards `anchor` by `lay` and its front (+Z) towards `facing`; then each of `limbs` (og.IkChain entities) gets its target on the rope, `reach` metres from the grip. After root motion, before og.FootLock and og.IkChain. One entity per hang; the game copies the rope's points in each tick.
#[og::aliases(
    "rope swing, hang from rope, grab ledge, hold bar, grip constraint, monkey bars, zipline"
)]
#[og::component]
pub struct Hang {
    /// The entity with the og.Skeleton that hangs; it needs an og.Transform.
    pub skeleton: Entity,
    /// The gripping joint (an index into the skin's joints): the hand on the rope.
    #[og::min(0)]
    pub grip: u32,
    /// Where the grip is held, in true world space (including all `og.Parent` transforms): the rope's end (og.physics.ropePoints' last).
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub point: Vector3,
    /// Where the rope is tied, in true world space: the body lies along the line from here through `point`.
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub anchor: Vector3,
    /// The way the body's front (+Z) turns, in true world space (0 -1 0: chest to the ground); the zero vector keeps the entity's.
    pub facing: Vector3,
    /// How far the body lies along the rope: 0 upright (its +Y up), 1 its +Y along the rope; ease it in and out as the swing starts and ends.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub lay: f32,
    /// How much of the hang is applied (0 = the entity's own Transform, 1 = hung).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// og.IkChain entities on the same skeleton whose targets the hang sets each tick on the rope, in world space: the free hand, the feet.
    pub limbs: List<Entity, 4>,
    /// Per limb, its target's distance along the rope from the grip, towards the anchor above 0 (the other hand higher up), below it under 0; past the list's length 0.
    #[og::unit(m)]
    pub reach: List<f32, 4>,
    /// Written: the hang placed the skeleton this tick.
    #[og::readonly]
    pub held: bool,
}

/// Where a spring bone's tails move.
pub enum SpringSpace {
    /// True world space (including all `og.Parent` transforms): the chain lags behind the entity's and its parents' motion.
    world,
    /// The skeleton's model space: only the animation moves the chain (a teleport or a vehicle carrying the entity does not).
    model,
}

/// A SpringSpace field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SpringSpace)]
pub struct SpringSpace;

/// A spring chain: joint and its parents swing towards animated tails under independent stiffness, drag, gravity and optional wind. tailOffset defines a leaf tail. Full Parent transforms, segment collision and JointLimit constrain the result. Applied after IK and look-at, top first. Tails and velocities are saved; a changed chain or detected teleport resets them.
#[og::component]
pub struct SpringBone {
    /// The entity with the og.Skeleton whose joints this swings.
    pub skeleton: Entity,
    /// The chain's last joint (an index into the skin's joints, used when `bone` is empty): the tip of a tail, an ear.
    #[og::min(0)]
    pub joint: u32,
    /// Unified chain-tip bone/node name in Animation.nodes (takes precedence over `joint` when non-empty).
    pub bone: str<64>,
    /// How many joints swing: `joint` and its parents (1 is the joint alone).
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub bones: u32,
    /// Restoring acceleration per metre of displacement; zero disables restoring force.
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Linear velocity decay per second, independent of stiffness; zero disables drag.
    #[og::min(0)]
    #[og::tunable]
    pub drag: f32,
    /// Explicit last joint tail in its local frame; zero uses its child.
    #[og::unit(m)]
    pub tailOffset: Vector3,
    /// Root displacement that resets the chain; zero disables teleport detection.
    #[og::min(0)]
    #[og::unit(m)]
    pub teleportDistance: f32,
    /// Maximum tail velocity; zero disables the cap.
    #[og::min(0)]
    #[og::unit(mps)]
    #[og::tunable]
    pub maxSpeed: f32,
    /// Coupling to world wind velocity; zero disables wind.
    #[og::min(0)]
    #[og::tunable]
    pub wind: f32,
    /// An acceleration on every tail, in `space` (three-vrm's gravityDir times gravityPower): (0, -9.8, 0) makes a chain droop.
    #[og::unit(mps2)]
    pub gravity: Vector3,
    /// World (including all Parent transforms, so the chain lags behind entity and parent motion) or model (only animation moves it).
    pub space: SpringSpace,
    /// How much of the swing is applied (0 = the animated pose, 1 = the spring's).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// Bone segment radius in joint-local metres, scaled with the joint and skeleton for spring and world collisions (0: a line).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The og.SpringCollider layers the tails are pushed out of, as bits: a collider on the same skeleton counts when its `layers` meet these.
    #[og::default(4294967295)]
    pub colliders: u32,
    /// World collider layers tested against each bone segment; zero disables world collision.
    pub worldColliders: u32,
    /// Written: the farthest a tail is from its animated place this tick.
    #[og::unit(m)]
    #[og::readonly]
    pub lag: f32,
}

/// The shape of a spring collider.
pub enum SpringColliderShape {
    /// A ball of `radius` about `offset`.
    sphere,
    /// A capsule of `radius` about the segment from `offset` to `tail`.
    capsule,
    /// A plane through offset with tail as its local normal.
    plane,
}

/// A SpringColliderShape field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = SpringColliderShape)]
pub struct SpringColliderShape;

/// A joint-local sphere, capsule or plane that keeps whole SpringBone segments out of the body. Matching layers are projected in query order, preserving bone length. Radius follows joint and skeleton scale; a plane uses tail as its normal. One entity per shape, placed from the pose when the chain swings.
#[og::component]
pub struct SpringCollider {
    /// The entity with the og.Skeleton whose spring bones this keeps out.
    pub skeleton: Entity,
    /// The joint the collider rides on (an index into the skin's joints).
    #[og::min(0)]
    pub joint: u32,
    /// Sphere about offset, capsule from offset to tail, or plane through offset.
    pub shape: SpringColliderShape,
    /// The sphere's centre, or the capsule's first end, in the joint's frame.
    #[og::unit(m)]
    pub offset: Vector3,
    /// Capsule endpoint or plane normal in the joint's frame; ignored by a sphere.
    #[og::unit(m)]
    pub tail: Vector3,
    /// The radius in the joint's local frame, scaled with the joint and skeleton.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The layers this collider is on, as bits (a spring bone's `colliders` picks them).
    #[og::default(1)]
    pub layers: u32,
}

/// A named marker of a clip that playback passed in the last tick (read in the tick after it fired, like every event). Cross-fades and blends fire every contributing clip's markers; each says where it came from (`state`, `layer`) and whether its clip weighed most of its layer (`dominant`), and the game decides which to act on.
#[og::event]
pub struct AnimationEvent {
    /// The skeleton entity.
    pub entity: Entity,
    /// The clip asset the marker belongs to.
    pub clip: ClipAsset,
    /// The marker's name (at most 63 bytes).
    pub name: String,
    /// The marker's time in the clip.
    #[og::unit(s)]
    pub time: f32,
    /// The clip's blend weight when it fired.
    pub weight: f32,
    /// The graph state that played the clip: its index in its layer in the graph file, as og.AnimationGraph.state numbers the base layer's; 0 for an og.AnimationPlayer's clip.
    pub state: u32,
    /// The graph layer that played it, in file order (0 is the base); 0 for a player's clip.
    pub layer: u32,
    /// Its clip weighed most of its layer this tick (a player's clips count as one layer). One clip per layer is dominant each tick, whether or not it fired; a tie goes to the state entered, then to the later clip of a blend.
    pub dominant: bool,
}

/// Recorded horizontal motion, scaled to this rig.
pub struct ClipPlacement {
    /// First hip heading in radians about +Y.
    pub startYaw: f32,
    /// Turn from the lead in radians.
    pub relativeYaw: f32,
    /// Hip offset in the lead's frame in metres.
    pub offset: Vector3,
    /// In-place travel in recording axes, metres per second at playback rate one.
    pub velocity: Vector3,
    /// Target to recording leg length ratio, one on the source.
    pub scale: f32,
}

/// One clip of a loaded animation.
pub struct ClipInfo {
    /// Its handle, what AnimationPlayer.clip takes.
    pub clip: ClipAsset,
    /// The glTF animation's name.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Its markers' names, in time order.
    pub markers: List<String>,
    /// Null without recorded placement. Use placement.velocity to match a controller to an in-place loop.
    pub placement: Option<ClipPlacement>,
}

/// What og.load.animation registered from a model's `#anim` blob.
pub struct Animation {
    /// The rig, what Skeleton.asset takes.
    pub skeleton: SkeletonAsset,
    /// Its clips, in glTF order.
    pub clips: List<ClipInfo>,
    /// The rig's node names, in topological order.
    pub nodes: List<String>,
    /// Each skin's joint count, in glTF order.
    pub skins: List<u32>,
    /// Each skin's joints, in glTF skin/joint order, as Animation.nodes indices (not original glTF node indices). skinJoints[skin].indexOf(node) gives the skin joint index for joint-based constraints and Skeleton.rootJoint; -1 means not a joint of that skin.
    pub skinJoints: List<List<u32>>,
    /// Morph targets across the model's meshes.
    pub morphTargets: u32,
}

/// A node's matrix in the skeleton entity's frame, including node ancestors, as three.js Bone.matrixWorld relative to its SkinnedMesh; no entity/parent transforms. Update systems run before og.anim and see the previous completed animation tick's final FootLock/IK/LookAt/spring pose; late ones (SystemDesc.phase) see this tick's; never the interpolated draw. Rest before the first tick or after an asset change. Reads never advance animation; snapshot restore is immediate. Declare read access to og.Skeleton.
#[og::returns(
    "Refused for an invalid entity, missing og.Skeleton, unloaded asset or out-of-range node."
)]
pub fn getNodeMatrix(
    /// The world whose animation poses the entity.
    world: World,
    /// The entity with og.Skeleton.
    entity: Entity,
    /// An Animation.nodes index, not a skin joint index: skinJoints[skin][joint] converts one. Non-joint socket helpers work too.
    node: u32,
) -> Result<Matrix4> {
}

/// A named clip leaf or blend; the kind selects its fields.
#[og::union(tag = "kind")]
pub enum GraphMotion {
    /// A named clip leaf.
    clip(GraphClip),
    /// Linear interpolation between threshold children.
    blend1d(GraphBlend1d),
    /// Gradient-band interpolation between points.
    blend2d(GraphBlend2d),
}

/// How a graph layer combines poses.
pub enum GraphLayerMode {
    /// Replace the pose below by the layer weight.
    r#override,
    /// Add the difference from the motion's first frame.
    additive,
}

/// Compare a graph parameter to a number.
pub enum GraphComparison {
    /// Greater than.
    gt,
    /// Greater than or equal.
    ge,
    /// Less than.
    lt,
    /// Less than or equal.
    le,
    /// Equal.
    eq,
    /// Not equal.
    ne,
}

/// Which transitions may interrupt a cross-fade.
pub enum GraphInterrupt {
    /// Any eligible transition from the new state, including any-state transitions.
    any,
    /// Complete this fade first.
    none,
    /// Only transitions from the state being left.
    source,
    /// Only transitions from the new state itself.
    next,
}

/// A named clip leaf.
pub struct GraphClip {
    /// ClipInfo.name, or a sheet/2D rig clip name for sprite graphs.
    pub clip: String,
    /// Positive playback rate; omitted is one.
    #[og::optional]
    pub speed: f32,
    /// Loop playback; omitted is true.
    #[og::optional]
    pub looping: bool,
    /// Mirror a skeletal pose; omitted is false.
    #[og::optional]
    pub mirror: bool,
}

/// One child of a threshold blend.
pub struct GraphThreshold {
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// Parameter value at this child. Children sort by threshold.
    pub threshold: f32,
}

/// One child of a Cartesian blend.
pub struct GraphPoint {
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// The child's x and y parameter values.
    pub point: Array<f32, 2>,
}

/// Threshold interpolation, clamped at the ends.
pub struct GraphBlend1d {
    /// Declared parameter name.
    pub param: String,
    /// At least one child; forward motion references are allowed.
    pub children: List<GraphThreshold>,
}

/// Freeform Cartesian gradient-band interpolation.
pub struct GraphBlend2d {
    /// Declared x parameter name.
    pub x: String,
    /// Declared y parameter name.
    pub y: String,
    /// At least one child.
    pub children: List<GraphPoint>,
}

/// A state in a graph layer.
pub struct GraphState {
    /// Unique within the layer.
    pub name: String,
    /// A key in GraphDesc.motions.
    pub motion: String,
    /// Nonnegative playback multiplier; omitted is one.
    #[og::optional]
    pub speed: f32,
    /// Seconds per cycle before state and graph speed. Overrides clip lengths and clip speeds. Omit for natural timing. Exclusive with gait.
    #[og::optional]
    pub duration: f32,
    /// Advance by the blended stride distance. Use a flat blend1d of distinct looping clip motions (a single one may play once), strictly increasing nonnegative thresholds in m/s after clip speed, and actual horizontal travel speed as the parameter. Zero plays idle at its own rate.
    #[og::optional]
    pub gait: bool,
    /// Phase synchronization group; omitted means independent.
    #[og::optional]
    pub sync: String,
}

/// A transition's parameter comparison; all its conditions must hold.
pub struct GraphCondition {
    /// Declared parameter name.
    pub param: String,
    /// Comparison.
    pub op: GraphComparison,
    /// Finite comparison value.
    pub value: f32,
}

/// A prioritized transition; requires at least one condition or exit.
pub struct GraphTransition {
    /// Source state; omitted means any state except the target.
    #[og::optional]
    pub from: String,
    /// Target state.
    pub to: String,
    /// All must hold; omitted means no parameter conditions.
    #[og::optional]
    pub conditions: List<GraphCondition>,
    /// Minimum source phase in cycles, nonnegative.
    #[og::optional]
    pub exit: f32,
    /// Nonnegative cross-fade seconds; omitted is 0.2.
    #[og::optional]
    pub fade: f32,
    /// Fade interruption policy; omitted is any.
    #[og::optional]
    pub interrupt: GraphInterrupt,
    /// Use C1 cubic-Hermite inertialization instead of evaluating both states during `fade`; omitted is false.
    #[og::optional]
    pub inertialize: bool,
    /// Begin a person's target where its feet stand nearest to where they are, not at its start; the target state plays one clip or a `gait`. Omitted is false.
    #[og::optional]
    pub matchFeet: bool,
}

/// A named state machine. The first layer supplies root motion and AnimationGraph.state.
pub struct GraphLayer {
    /// Unique layer name.
    pub name: String,
    /// Pose combination; omitted is override.
    #[og::optional]
    pub mode: GraphLayerMode,
    /// Fixed weight in 0..1; omitted is one. Exclusive with weightParam.
    #[og::optional]
    pub weight: f32,
    /// Parameter-driven weight, clamped to 0..1 at playback.
    #[og::optional]
    pub weightParam: String,
    /// At least one state, in state-index order.
    pub states: List<GraphState>,
    /// Initial state name.
    pub entry: String,
    /// Priority order; first eligible transition fires.
    #[og::optional]
    pub transitions: List<GraphTransition>,
    /// Skeleton node names to subtree weights in 0..1; omitted means all joints.
    #[og::optional]
    pub mask: Map<f32>,
}

/// A blend-tree graph to register.
#[og::desc]
pub struct GraphDesc {
    /// At most 32 unique parameter names, in `AnimationGraph.params` slot order.
    pub params: List<String>,
    /// Named clip and blend motions; cycles are rejected.
    pub motions: Map<GraphMotion>,
    /// At least one layer, in playback order.
    pub layers: List<GraphLayer>,
    /// Clip leaves resolve by ClipInfo.name, usually og.load.animation's clips.
    pub clips: List<ClipInfo>,
    /// Resolve clip names on an entity's flipbook or 2D rig at playback instead; clips is not read.
    pub sprite: bool,
}

/// Register a typed blend-tree graph for AnimationGraph.asset. Clip motions resolve by name against clips. Free it with og.anim.destroyGraph.
#[og::returns("Refused for unknown names, cycles, invalid numbers or clip names clips lacks.")]
pub fn graph(
    /// The world whose animation owns the graph.
    world: World,
    /// Named motions, layers, parameters and the clips they may name.
    desc: GraphDesc,
) -> Result<GraphAsset> {
}

/// Free a graph og.anim.graph made. Its handle then names nothing and is never given to another graph; setParams and the other calls refuse it. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.AnimationGraph that names it then drives nothing, as with 0, until the game makes the graph again and names the new one. Call it between ticks, after despawning or re-pointing what it drives.
#[og::aliases("free animation graph, delete animator controller, unload blend tree")]
#[og::returns(
    "Refused for a graph og.anim.graph did not make (a loaded one goes with its bundle: og.load.release) or one destroyed, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroyGraph(
    /// The world whose animation owns the graph.
    world: World,
    /// The graph og.anim.graph answered.
    graph: GraphAsset,
) -> Result<Void> {
}

/// One body of a crowd: a skinned model.
pub struct CrowdBody {
    /// The model (og.load.gltf), with its own skeleton: a clip plays on it by name, its own clip of the name of og.CrowdAnimation.clip's, else that clip on its bones of the same names.
    pub model: Asset,
    /// How often it is dealt against the others; omitted is one.
    #[og::optional]
    pub weight: f32,
}

/// One thing a slot may hold: a helmet, a pauldron, a cloak, an axe.
pub struct CrowdPiece {
    /// The model (og.load.gltf). Without `bone` it is skinned to the body's own skeleton (the same joints and bind pose) and bends with it.
    pub model: Asset,
    /// The bone of the body it is fixed to, by name (Animation.nodes), as an og.BoneAttachment: a helmet to the head, a weapon to a hand.
    #[og::optional]
    pub bone: String,
    /// Its place in the bone's frame (m); omitted is the bone itself.
    #[og::optional]
    pub position: Vector3,
    /// Its turn in the bone's frame.
    #[og::optional]
    pub quaternion: Quaternion,
    /// Its size; omitted is one.
    #[og::optional]
    pub scale: f32,
    /// How often it is dealt against the slot's others that fit the body; omitted is one.
    #[og::optional]
    pub weight: f32,
    /// The bodies it fits, by their place in `bodies`; omitted is all. List a piece again with another place for a body of another size.
    #[og::optional]
    pub bodies: List<u32>,
    /// The body's materials it covers, by name, which are not drawn under it: the hair under a helmet, the axe a body was modelled with.
    #[og::optional]
    pub hides: List<String>,
}

/// One place on a body that differs from one of the crowd to the next: head, shoulders, back, right hand.
pub struct CrowdSlot {
    /// What it is, for messages.
    pub name: String,
    /// What it may hold: each of the crowd is dealt one that fits its body.
    pub pieces: List<CrowdPiece>,
    /// How often it holds nothing, against the pieces' weights; omitted is never.
    #[og::optional]
    pub none: f32,
}

/// The colours one material is dealt: skin tones, cloth dyes, hair, paint.
pub struct CrowdColour {
    /// The material's glTF name. All that has it on one body and its pieces takes the one colour.
    pub material: String,
    /// The colours (linear, 0 to 1 a channel), each multiplied with the material's own: paint what is to be coloured in a light grey.
    pub colours: List<Color>,
}

/// What a crowd is made of.
#[og::desc]
pub struct CrowdMakeupDesc {
    /// The bodies, one dealt to each: builds, faces, sexes, ages.
    pub bodies: List<CrowdBody>,
    /// What is put on them, a piece a slot.
    pub slots: List<CrowdSlot>,
    /// The colours dealt to materials by name.
    pub colours: List<CrowdColour>,
    /// The least and most a body's height is scaled by. The colliders do not follow.
    #[og::default(0.975, 1.025)]
    pub height: Vector2,
    /// The least and most its breadth is scaled by, over its height.
    #[og::default(0.96, 1.04)]
    pub girth: Vector2,
    /// The least and most mud on its feet and legs, 0 to 1: the more, the higher up it reaches.
    pub mud: Vector2,
    /// The least and most dust on all of it, 0 to 1.
    pub dust: Vector2,
}

/// Declare once what a crowd is made of, for og.CrowdAnimation.makeup: some bodies, and slots of helmets, armour, clothes and weapons, colours for skin and cloth, and ranges of height, build and dirt. Each member is dealt its own by og.CrowdAnimation.seed, the same in every run, and keeps it at every distance: its cards far off show what it wears near by. Hundreds of unlike soldiers or villagers come of a few models: four bodies, five helmets and five weapons are a hundred.
/// It is drawn in layers, one for its body and one for each piece it has on, and each layer with every other member's of the same model in one draw: what a frame costs grows with the models in the makeup, not with the ways they combine. Split a body's materials only where they need colours of their own: each coloured material is a layer more. Mud and dust turn on what og.Weathered draws with, for the whole frame.
/// og.Model still names a model: what is drawn until the bodies are loaded, and what bounds and picking read.
#[og::aliases(
    "crowd, soldiers, army, troops, horde, mob, villagers, townspeople, different soldiers in a crowd, crowd variety, random outfits, modular characters, mix and match armour, helmets, weapons for a crowd, skin tones, character randomizer, NPC variation"
)]
#[og::returns(
    "The makeup; the same desc again answers the same one. Refused without a body, for a model that is not loaded or has no skeleton, a bone or material a body lacks, or a skinned piece whose skeleton is not a body's."
)]
pub fn crowdMakeup(
    /// The world whose crowds it is for.
    world: World,
    /// Bodies, slots, colours and ranges.
    desc: CrowdMakeupDesc,
) -> Result<CrowdMakeup> {
}

/// Set named `AnimationGraph` parameters on an entity, resolving each name to its 0..32 slot in the entity's graph asset. Numbers write `f32`, booleans write `0`/`1`, and `"trigger"` arms the slot's one-shot trigger bit (auto-consumed after transition evaluation).
#[og::returns(
    "Refused for an invalid entity, missing og.AnimationGraph, unregistered graph or unknown parameter name."
)]
pub fn setParams(
    /// The world whose animation owns the entity.
    world: World,
    /// The entity with og.AnimationGraph.
    entity: Entity,
    /// Parameter names mapped to a number, boolean or `"trigger"`.
    params: Map<OneOf<f32, OneOf<bool, String>>>,
) -> Result<Void> {
}

/// The clips og.anim.stride walks a character with, each adapted to it with og.anim.libraryClip.
pub struct StrideClips {
    /// Standing loop.
    pub still: ClipInfo,
    /// From standing into the walk, with recorded placement velocity.
    pub start: ClipInfo,
    /// Walk cycle with recorded placement velocity.
    pub walk: ClipInfo,
    /// Run cycle with recorded placement velocity.
    pub run: ClipInfo,
    /// From the right foot's landing in the walk to standing, its travel taken out.
    pub stop: ClipInfo,
    /// Turning left on the spot and setting off, its turn and travel kept.
    pub turnLeft: ClipInfo,
    /// The same to the right.
    pub turnRight: ClipInfo,
}

/// The travel speeds at which the walk and the run play at their recorded rate, in rig metres per second.
pub struct StridePace {
    /// 1.4 when omitted.
    #[og::optional]
    pub walk: f32,
    /// 3.6 when omitted.
    #[og::optional]
    pub run: f32,
}

/// Build the base of an og.anim.graph that stands, sets off, walks, runs, stops on whichever foot is in front and turns on the spot. Steer it with og.anim.travel, which sets its parameters. Append action layers and parameters before registering the graph. Does not move the actor. For animals and creatures with more than two legs use og.Gait.
#[og::host(false)]
pub fn stride(
    /// The seven clips, such as the everyday pack's.
    clips: StrideClips,
    /// Speeds that suit the character; omitted suits an adult.
    #[og::optional]
    pace: StridePace,
) -> GraphDesc {
}

/// Where a character is to go this tick.
pub struct TravelInput {
    /// The heading it has, in radians, zero along +Z.
    pub heading: f32,
    /// The world velocity it is to reach, in m/s; zero stops it.
    pub velocity: Vector3,
    /// Scaled seconds this tick.
    pub dt: f32,
    /// Its greatest speed change in m/s²: lower for a heavier character. 8 when omitted.
    #[og::optional]
    pub acceleration: f32,
    /// Its uniform scale. 1 when omitted.
    #[og::optional]
    pub scale: f32,
}

/// What og.anim.travel answers: how the character moves this tick.
pub struct Travel {
    /// The heading to give it.
    pub heading: f32,
    /// The velocity to move it by, in m/s: og.CharacterController.move, or times dt on its Transform.
    pub velocity: Vector3,
}

/// Steer a character on an og.anim.stride graph that faces the way it goes. Call it once a tick for the entity with the og.AnimationGraph, and move and turn the character, or the capsule it is a child of, by the answer. It speeds the body and its stride up together, brakes, picks the foot a stop ends on, and from standing plays the recorded turn when the way lies more than 45 degrees off. While that turn plays, the recording moves the body. For one that strafes or keeps facing a target, set the graph's `speed` with og.anim.gaitSpeed instead.
#[og::aliases("walk a character, character locomotion, move a character with animation, turn in place, stop walking, player movement animation")]
#[og::host(false)]
#[og::returns("How to move the character. Refused without an og.Skeleton and an og.AnimationGraph of og.anim.stride, or for a skeleton that is no person's.")]
pub fn travel(
    /// The world of the character.
    world: World,
    /// The entity with og.Skeleton and og.AnimationGraph.
    actor: Entity,
    /// Its heading and where it is to go.
    step: TravelInput,
) -> Result<Travel> {
}

/// Advance horizontal speed in rig metres per second. Start at zero and feed the result back each tick. For og.anim.stride, use this speed for both travel along the requested direction (multiply by scale) and the graph's `speed`. If physics constrains travel, drive the graph with resolved XZ speed divided by scale. A large acceleration permits instant starts but can slide the feet. Does not move the actor.
#[og::aliases("locomotion, foot sliding, walk run blend")]
#[og::host(false)]
pub fn gaitSpeed(
    /// Last blend speed.
    previous: f32,
    /// Target world velocity in m/s.
    velocity: Vector3,
    /// Scaled seconds this tick.
    dt: f32,
    /// Maximum speed change in world m/s². Defaults to 8 (0 to 3.6 m/s in 0.45 s).
    #[og::optional]
    acceleration: f32,
    /// Positive uniform character scale, one for an unscaled actor.
    #[og::optional]
    scale: f32,
) -> f32 {
}

/// Smoothly face a heading along the shortest arc. Independent of the locomotion direction so an actor can strafe or lock onto a target.
#[og::host(false)]
pub fn turn(
    /// Current local rotation.
    current: Quaternion,
    /// Desired local heading in radians, zero along +Z.
    heading: f32,
    /// Scaled seconds this tick.
    dt: f32,
    /// Exponential response in inverse seconds, e.g. 16.
    response: f32,
) -> Quaternion {
}

/// The base layer's current state name for an entity's `og.AnimationGraph`, or null when the entity has no loaded graph or active state.
#[og::returns("The state's name in the graph, or null.")]
pub fn stateName(
    /// The world whose animation owns the entity.
    world: World,
    /// The entity with og.AnimationGraph.
    entity: Entity,
) -> Result<Option<String>> {
}

/// Morph target index for `name` on `skeleton` (from glTF `extras.targetNames`), or null when unknown.
#[og::returns("Zero-based morph target index for og.Blendshapes, or null if not found.")]
pub fn morphIndex(
    /// The world whose animation owns the skeleton.
    world: World,
    /// Loaded skeleton asset handle.
    skeleton: SkeletonAsset,
    /// Morph target name (e.g. `"jawOpen"`, `"blink"`).
    name: String,
) -> Option<u32> {
}

/// One standard humanoid bone of a skeleton. The bones, by VRM 1.0 name: hips, spine, chest, upperChest, neck, head, then leftShoulder, leftUpperArm, leftLowerArm, leftHand, the right arm, leftUpperLeg, leftLowerLeg, leftFoot, leftToes and the right leg, then each hand's fingers: leftThumbMetacarpal, leftThumbProximal, leftThumbDistal, leftIndexProximal, leftIndexIntermediate, leftIndexDistal, the same for Middle, Ring and Little, and the right hand's.
pub struct HumanBone {
    /// The standard bone, by its VRM 1.0 name (listed above).
    pub bone: String,
    /// The skeleton node that is that bone.
    pub node: String,
    /// Index in Animation.nodes, usable even for an unskinned socket.
    pub nodeIndex: u32,
    /// Index in the selected skin, null for a node outside its joints.
    pub joint: Option<u32>,
    /// custom, embedded, topology or the naming scheme that identified this role.
    pub source: String,
    /// Rest joint in model space (metres, Y up), including transforms above the hips.
    pub restPosition: Vector3,
    /// Model-space rest rotation: none for an imported person, whose bones rest along the world's axes, unless its file constrains or shears them.
    pub restQuaternion: Quaternion,
    /// Rest vector to the next mapped role in metres. Its length is the segment length. Null at tips.
    pub segment: Option<Vector3>,
    /// Unit normal from wrist-to-middle crossed with little-to-index, mirrored on the right. Null without a reliable hand plane.
    pub palmNormal: Option<Vector3>,
    /// For feet, ankle height above the ground at rest, in metres.
    pub footHeight: Option<f32>,
    /// Whether any vertex in the selected skin takes positive weight from this joint.
    pub weighted: bool,
}

/// Which node of a skeleton is each standard humanoid bone (what retargeting maps).
pub struct Humanoid {
    /// The primary source: vrm for embedded roles or VRM names, mixamo, unity, rigify, ue, blender, soma or tripo for other names, topology for rest-pose inference, custom for explicit roles, none when nothing matched. An imported person's bones already have the standard names, so it is vrm.
    pub scheme: String,
    /// The bones found, in the standard order (hips first).
    pub bones: List<HumanBone>,
    /// Standard roles with no matching node, in standard order.
    pub missing: List<String>,
    /// Missing hips, spine, head or major arm and leg joints. Optional chest, neck, shoulders, toes and fingers do not block basic locomotion.
    pub missingCore: List<String>,
    /// Mapped roles outside their nearest mapped ancestor's chain or with a collapsed segment. Helpers between roles are allowed.
    pub invalidChains: List<String>,
    /// Horizontal facing from the thighs (upper arms if unavailable), null if indeterminate. A canonical rig faces +Z, left +X.
    pub forward: Option<Vector3>,
}

/// The skeleton to look at.
#[og::desc]
pub struct HumanoidDesc {
    /// The skeleton (og.load.animation's `skeleton`).
    pub skeleton: SkeletonAsset,
    /// Skin for joint indices, as on og.Skeleton. Zero also allows node-only rigs.
    pub skin: u32,
}

/// The standard humanoid bones of a skeleton, as retargeting sees them. A person's file is converted as it imports: whatever it called its bones, they have the names above, stand with the world's axes at rest and play every library clip. When the import finds the wrong bones, or not enough, name them in a file.rig and set it as that import's animation.rig (`og cook --report rig.md` drafts one).
#[og::returns(
    "Refused for an unregistered skeleton."
)]
pub fn humanoid(
    /// The world whose animation owns the skeleton.
    world: World,
    /// The skeleton and skin.
    desc: HumanoidDesc,
) -> Result<Humanoid> {
}

/// A single animation from a cooked library, adapted to a loaded character.
#[og::desc]
pub struct LibraryClipDesc {
    /// Exact `<model>#<clip>` from an imported model or the shipped pack.
    pub id: String,
    /// The character's og.load.animation skeleton.
    pub target: SkeletonAsset,
}

/// For whole-body actions search the asset library first, then `og api find --kind animation` for the shipped pack. Use file.move for uncovered gestures, hands and props. Adapts a clip to target with og.anim.retarget's cache and rig detection. Set Skeleton.rootMotion to planar and rootJoint to the hips for travel.
#[og::returns("A ClipInfo for AnimationPlayer or a graph. Refused for missing assets, absent or ambiguous clip names, or incompatible skeletons.")]
pub fn libraryClip(
    /// The world that owns both models.
    world: World,
    /// Library clip ID and target skeleton.
    desc: LibraryClipDesc,
) -> Result<ClipInfo> {
}

/// One actor with a Skeleton and Transform in the group's space.
pub struct ActionActor {
    /// The actor entity.
    pub actor: Entity,
    /// Library `<model>#<clip>` for this part of the recording.
    pub id: String,
}

/// One recording played by one or more actors.
pub struct GroupAction {
    /// Lead first, then partners from the same recording.
    pub actors: List<ActionActor>,
    /// Ground point under the lead's hips in the actors' shared parent space.
    pub position: Vector3,
    /// Turn the entire recording about +Y in radians. Zero keeps its original heading.
    pub heading: f32,
    /// Repeat all clips. Defaults to false.
    #[og::optional]
    pub r#loop: bool,
}

/// Place partners with similar leg lengths hip to hip at the lead's scale, enable planar root motion and start their AnimationPlayers together. Keeps each Skeleton's rootMotionMode. Call before ticking, with library clips that carry placement.
#[og::host(false)]
#[og::returns("Clips in actor order. Refused for duplicate actors, missing placement or missing hip joints.")]
pub fn playGroup(
    /// World containing the actors.
    world: World,
    /// Actors and placement.
    action: GroupAction,
) -> Result<List<ClipInfo>> {
}

/// A clip made for one skeleton, to play on another (other proportions or rest pose).
#[og::desc]
pub struct RetargetDesc {
    /// The clip, made for `source`.
    pub clip: ClipAsset,
    /// The skeleton the clip was made for (og.load.animation's `skeleton`: a character's, or an animation library's).
    pub source: SkeletonAsset,
    /// The skeleton that will play it.
    pub target: SkeletonAsset,
    /// For quadrupeds and other non-human rigs, exact source=target joint pairs (e.g. FrontFoot.L=IKFrontLeg.L). Other joints match by name ignoring namespaces, case and punctuation. When neither skeleton has hips, this matching is automatic. Keep both rigs Y up facing +Z. Root travel and detached paws scale by rest root height.
    pub bones: List<String>,
}

/// A new clip for `target` from a clip of `source`: a source facing another way is first turned to face as the target does, then each animated humanoid bone turns as the source's does from its rest pose (after a rest correction, which leaves the collarbones their own slope; fingers from their hand), bone lengths stay the target's, and the hips travel the source's distance scaled by the leg ratio (root motion kept, hip height scaled). No joint is solved, so legs bend as recorded; the og.FootLock every person has holds a planted shoe while clips blend. A hand the clip has no finger channels for plays relaxed, on any clip. Twist bones share a limb's twist. Same name, duration and markers.
#[og::returns(
    "The new clip (what AnimationPlayer.clip takes). Refused for an unregistered clip or skeleton, unmatched root, incompatible humanoid maps or invalid joint pairs."
)]
pub fn retarget(
    /// The world whose animation owns the skeletons and the clip.
    world: World,
    /// The clip and the two skeletons.
    desc: RetargetDesc,
) -> Result<ClipInfo> {
}

/// A clip to play on the other side of the skeleton it was made for.
#[og::desc]
pub struct MirrorDesc {
    /// The clip, made for `skeleton`.
    pub clip: ClipAsset,
    /// The skeleton the clip was made for (og.load.animation's `skeleton`); its left and right nodes are paired by name, the side tokens every rig naming scheme writes swapped (LeftArm and RightArm, thigh.L and thigh.R, J_Bip_L_ and J_Bip_R_, calf_l and calf_r).
    pub skeleton: SkeletonAsset,
}

/// A new clip that plays `clip` on the other side: every frame reflected in the skeleton's x = 0 plane, each node taking its counterpart's motion (a left swing becomes the right's), rotations moved in model space so left and right bone frames need not mirror each other, root motion's sideways travel and turns flipped. Assumes a symmetric rest pose; a sided node without a counterpart keeps its rest pose. Same name, duration and markers. Mirroring twice gives the clip back.
#[og::returns(
    "The new clip (what AnimationPlayer.clip takes). Refused for an unregistered clip or skeleton."
)]
pub fn mirror(
    /// The world whose animation owns the skeleton and the clip.
    world: World,
    /// The clip and its skeleton.
    desc: MirrorDesc,
) -> Result<ClipInfo> {
}

/// A sprite sheet's native frames and clips, including checked file.vfx2d recipe output, from og.load.flipbook.
#[og::handle]
pub struct FlipbookSheet;

/// A FlipbookSheet handle field.
#[og::column(array = Uint32Array, stride = 2, value = FlipbookSheet)]
pub struct FlipbookSheet;

/// How a flipbook clip runs past its last frame.
pub enum FlipMode {
    /// Back to the first frame.
    r#loop,
    /// Back and forth, without repeating the end frames.
    pingPong,
    /// Hold the last frame and set Flipbook.finished.
    once,
}

/// Plays a clip of a flipbook sheet on the entity's og.Sprite: extraction draws the sprite with the sheet's texture and the current frame's region and pivot, or the frame's layer of an `array true` sheet's texture array. Played by og.flipbook by scaled time (Time.scaledDt), after the game's systems.
/// Changing clip restarts at the clip's first frame (or at `time`, written in the same tick); writing a different time is a seek. Frame events are og.FlipbookEvent; the playback position is world state (the og.flipbook state block). A sprite graph on the entity writes clip, time and speed.
#[og::component]
pub struct Flipbook {
    /// The sheet (og.load.flipbook's `sheet`); 0 is none.
    pub sheet: FlipbookSheet,
    /// The clip: an index into FlipbookInfo.clips (og.anim.clip finds one by name).
    #[og::min(0)]
    pub clip: u32,
    /// The playback rate: 1 as authored, 2 twice as fast, 0 holds the frame.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Whether time advances.
    #[og::default(true)]
    pub playing: bool,
    /// Written: the clip frame shown (an index into the clip's frames).
    #[og::readonly]
    pub frame: u32,
    /// Seconds into the current cycle; written every tick, set it to seek (no events fire across a seek).
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// Written: a `once` clip reached and holds its last frame.
    #[og::readonly]
    pub finished: bool,
    /// Written: cycles completed by a looping or ping-pong clip.
    #[og::readonly]
    pub loops: u32,
}

/// A flipbook entered a frame its clip names in an `event` line (`event 2 "step"`): footsteps, the frame a hit lands, a pickup's sparkle. Read in the tick after, like every event; a clip started at 0 fires its first frame's events.
#[og::event]
pub struct FlipbookEvent {
    /// The entity with the og.Flipbook.
    pub entity: Entity,
    /// The clip index.
    pub clip: u32,
    /// The clip frame entered.
    pub frame: u32,
    /// The event's name (at most 63 bytes).
    pub name: String,
}

/// One clip of a loaded flipbook sheet.
pub struct FlipbookClipInfo {
    /// Its index, what Flipbook.clip takes.
    pub clip: u32,
    /// Its name in the sheet.
    pub name: String,
    /// How many frames.
    pub frames: u32,
    /// Seconds of one cycle (a ping-pong cycle goes there and back).
    #[og::unit(s)]
    pub duration: f32,
    /// How it runs past its end.
    pub mode: FlipMode,
    /// Its events' names, in frame order.
    pub events: List<String>,
}

/// What og.load.flipbook registered.
pub struct FlipbookInfo {
    /// What Flipbook.sheet takes.
    pub sheet: FlipbookSheet,
    /// The sheet's texture (loaded with it; sampled nearest unless the sheet says `filter linear`); 0 for an `array true` sheet.
    pub texture: Texture,
    /// An `array true` sheet's texture array (its frames as layers, loaded with it); 0 otherwise.
    pub array: TextureArray,
    /// Its clips, in sheet order.
    pub clips: List<FlipbookClipInfo>,
    /// Frames in the sheet.
    pub frames: u32,
    /// The first frame's width in pixels.
    pub frameWidth: u32,
    /// The first frame's height in pixels.
    pub frameHeight: u32,
}

/// The index of a flipbook clip by name, for Flipbook.clip: `og.anim.clip(hero, "walk_down")`. -1 when the sheet has no such clip.
#[og::host(false)]
pub fn clip(
    /// What og.load.flipbook answered.
    info: FlipbookInfo,
    /// The clip's name.
    name: String,
) -> i32 {
}

/// A loaded model's clip by name, for AnimationPlayer.clip: `og.anim.clip(og.load.animation(world, "models/slime.glb").value, "chase")`, the same lookup as a flipbook's (Animation.clips by ClipInfo.name). A skinned glTF's clips are its animations' names; an animated `.vox`'s are `frames` or its `voxClip` names. 0 (plays nothing) when the model has no such clip.
#[og::host(false)]
pub fn clip(
    /// What og.load.animation answered.
    info: Animation,
    /// The clip's name.
    name: String,
) -> ClipAsset {
}

/// The index of a 2D rig's clip by name, for Skeleton2D.clip: `og.anim.clip(og.load.rig2d(world, "base/rigs/hero").value, "walk")`. -1 when the rig has no such clip.
#[og::host(false)]
pub fn clip(
    /// What og.load.rig2d or og.anim.rig2dInfo answered.
    info: Rig2DInfo,
    /// The clip's name.
    name: String,
) -> i32 {
}

/// A native 2D rig from a checked file.rig2d TS declaration: bones, slots, attachments, constraints, skins, child armatures and clips, loaded by canonical content ID through og.load.rig2d.
#[og::handle]
pub struct Rig2D;

/// A Rig2D handle field.
#[og::column(array = Uint32Array, stride = 2, value = Rig2D)]
pub struct Rig2D;

/// Plays a clip of a 2D rig at the entity: og.skeleton2d advances it by Time.scaledDt after the game's systems and fires og.Skeleton2DEvent; its slots draw in order as sprite-batch triangles at `layer`, lit as a sprite there is. `unit` rig pixels make a world unit, +y up; the entity's og.Transform places, turns (about z) and scales it.
/// Changing `clip` restarts at 0 (or at `time` written that tick); another time is a seek, firing no events. The pose follows these fields, the Transform and its og.IkTarget2D; the playback position is world state (the og.skeleton2d state block).
#[og::component]
pub struct Skeleton2D {
    /// The rig (og.load.rig2d's `rig`); 0 is none.
    pub rig: Rig2D,
    /// The clip: an index into Rig2DInfo.clips (og.anim.clip finds one by name).
    #[og::min(0)]
    pub clip: u32,
    /// Seconds into the clip; written every tick, set it to seek.
    #[og::min(0)]
    #[og::unit(s)]
    pub time: f32,
    /// The playback rate: 1 as authored, 2 twice as fast, negative backwards.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub speed: f32,
    /// Wrap at the clip's end; otherwise hold the last pose and set `finished`. Rig2DInfo.clips says what the rig's author meant.
    #[og::default(true)]
    pub r#loop: bool,
    /// Mirror the rig left to right about the entity's position (a character facing left).
    pub flipX: bool,
    /// The sprite layer it draws in, sorted with the sprites there (after them when they share the layer).
    pub layer: i32,
    /// The skin it wears: an index into Rig2DInfo.skins (0 is the rig's default). A skin shows its own attachment wherever the setup pose or a clip shows the default's; a slot the skin leaves alone shows the default's. Change it any tick: the pose is drawn from it.
    #[og::min(0)]
    pub skin: u32,
    /// Written: a clip that does not loop reached its end (or its start, played backwards).
    #[og::readonly]
    pub finished: bool,
    /// A second clip blended over `clip` by `blend`: an index into Rig2DInfo.clips. Bone offsets from the setup pose (turns the short way), slot colours and mesh deforms mix by `blend`; attachments, draw order and IK bends come from the heavier clip. Only `clip`'s events fire.
    #[og::min(0)]
    pub blendClip: u32,
    /// Seconds into blendClip; advanced with `time` (by `speed`, wrapping when `loop`), set it to seek.
    #[og::min(0)]
    #[og::unit(s)]
    pub blendTime: f32,
    /// How much of the pose blendClip decides: 0 none (the default), 1 all of it. An og.AnimationGraph writes clip, blendClip, their times and blend each tick.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub blend: f32,
}

/// A 2D skeleton's clip, or the clip a child armature in one of its slots plays, passed one of its events (`event 0.2 "step"` in the rig) in the last tick: footsteps, the frame a swing lands. Read in the tick after, like every event; a clip started at 0 fires its events at 0, a looping clip fires each once per pass.
#[og::event]
pub struct Skeleton2DEvent {
    /// The entity with the og.Skeleton2D.
    pub entity: Entity,
    /// The clip index.
    pub clip: u32,
    /// The event's name (at most 63 bytes).
    pub name: String,
    /// The event's time in the clip.
    #[og::unit(s)]
    pub time: f32,
    /// Empty for the skeleton's own clip; for an event of a child armature shown in one of its slots, that armature's name (`clip` and `time` are then the child's clip and its time): a flame's crackle apart from the keeper's footsteps (at most 63 bytes).
    pub armature: String,
}

/// Moves one IK constraint of a 2D skeleton (Rig2DInfo.constraints) to a point: a foot planted on the ground under it, a hand on a ledge, a tail's tip. A constraint is a chain of any length: one bone points at the target, two are solved exactly (bending the way the rig says), three or more by FABRIK from the animated pose, curling the way the rig says. Put it on its own entity, one per constraint; og.skeleton2d writes `reached` and `error`, and the drawn pose solves the same way.
#[og::component]
pub struct IkTarget2D {
    /// The entity with the og.Skeleton2D.
    pub skeleton: Entity,
    /// The constraint: an index into Rig2DInfo.constraints.
    #[og::min(0)]
    pub constraint: u32,
    /// Where the chain's tip should be, in the frame the skeleton entity's og.Transform is written in (the world for an entity without a parent).
    #[og::unit(m)]
    #[og::worldspace(hook)]
    pub target: Vector2,
    /// How much of the solve applies (0 is the animated pose, 1 fully solved), times the constraint's own weight (its `weight` line, or its clip's IK keys).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
    /// The distance at which the target counts as reached.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::unit(m)]
    pub tolerance: f32,
    /// Written: the tip is within `tolerance` of the target after solving.
    #[og::readonly]
    pub reached: bool,
    /// Written: the tip's distance from the target after solving (for a one-bone constraint, how far the target lies off the bone's line).
    #[og::unit(m)]
    #[og::readonly]
    pub error: f32,
}

/// One clip of a loaded 2D rig.
pub struct Rig2DClipInfo {
    /// Its index, what Skeleton2D.clip takes.
    pub clip: u32,
    /// Its name in the rig.
    pub name: String,
    /// Its length.
    #[og::unit(s)]
    pub duration: f32,
    /// Whether the rig's author meant it to loop (its `loop` line): copy it into Skeleton2D.loop.
    pub r#loop: bool,
    /// Its events' names, in time order.
    pub events: List<String>,
}

/// What og.load.rig2d registered, or og.anim.rig2dInfo reads back from a handle.
pub struct Rig2DInfo {
    /// What Skeleton2D.rig takes.
    pub rig: Rig2D,
    /// The rig's texture (loaded with it).
    pub texture: Texture,
    /// Pixels of the rig per world unit.
    pub unit: f32,
    /// The bones' names, parents first.
    pub bones: List<String>,
    /// The slots' names, in draw order.
    pub slots: List<String>,
    /// The IK constraints' names: an index here is IkTarget2D.constraint.
    pub constraints: List<String>,
    /// Its skins' names, `default` (the rig's own attachments) first: an index here is Skeleton2D.skin.
    pub skins: List<String>,
    /// Its clips, in file order.
    pub clips: List<Rig2DClipInfo>,
}

/// What a loaded 2D rig holds: its bones, slots, IK constraints and clips, by the handle Skeleton2D.rig keeps (og.load.rig2d answers the same on load).
#[og::returns("Refused for a handle og.load.rig2d did not answer.")]
pub fn rig2dInfo(
    /// The world whose animation owns the rig.
    world: World,
    /// The rig.
    rig: Rig2D,
) -> Result<Rig2DInfo> {
}

/// A bounding box a 2D skeleton's pose shows: a `box` attachment of its rig (or of a child armature in one of its slots) while its slot shows it.
pub struct Skeleton2DBox {
    /// The slot showing it (`slot/child-slot` inside a child armature).
    pub slot: String,
    /// The box's name in the rig.
    pub name: String,
    /// Its polygon, moved by its bones (IK included), in the frame the skeleton entity's og.Transform is written in (the world for an entity without a parent).
    pub points: List<Vector2>,
}

/// The bounding boxes an og.Skeleton2D's pose showed when og.skeleton2d last ran (after the game's systems, so a system reads the previous tick's): hurt and hit boxes a clip switches on and off with its slots' attachments, to test against points or other shapes. Empty for a rig without boxes or when no slot shows one. They are part of the og.skeleton2d state block, so a restored snapshot answers what it saved.
#[og::returns(
    "Refused for an entity og.skeleton2d has not posed: no og.Skeleton2D with a loaded rig, or before its first tick."
)]
pub fn skeleton2dBoxes(
    /// The world whose animation poses the skeleton.
    world: World,
    /// The entity with the og.Skeleton2D.
    entity: Entity,
) -> Result<List<Skeleton2DBox>> {
}
