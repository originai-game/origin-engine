// og.systems.interact (IDL `interact`): an og.Interactor focuses one
// og.Interactable among og.play.candidates by its own rule, uses it on a
// press of its action (og.input.consume) or once the action has been held on
// it for its holdTicks, and reports og.Interacted. Using an og.Door flips it
// (its leaf turns by `swing`, slides by `slide`; one open as it is spawned
// stands open at once),
// an og.Toggle flips, an og.Grab is picked up and the next press throws it,
// and an Interactable with `smartTag` toggles a smart-object slot claim.
// Entities are enumerated via `og.play.entitiesWith` (no 1024 cap).
//
// To change a rule, copy this file into the game and list the copies in
// GameDesc.systems instead of og.systems.interact.

import type { Entity, World } from "@origingame/engine";
import { calls, defineSystem, BUILTINS, type SystemToken, type Token } from "../runtime.ts";
import { sincos } from "../math.ts";
import { rotate } from "./cameras.ts";

const T = BUILTINS as unknown as Record<string, Token>;
const Interactable = T.Interactable!;
const Interactor = T.Interactor!;
const Interacted = T.Interacted!;
const Door = T.Door!;
const Toggle = T.Toggle!;
const Grab = T.Grab!;
const Transform = T.Transform!;
const RigidBody = T.RigidBody!;
const Velocity = T.Velocity!;
const Contact = T.Contact!;
const Camera = T.Camera!;

type V3 = { x: number; y: number; z: number };
type Q = { x: number; y: number; z: number; w: number };
type Rule = "nearest" | "centred" | "priority";
type W = { readonly id: number };

interface InteractorValue {
  action: string;
  range: number;
  cone: number;
  sight: boolean;
  sightMask: number;
  rule: Rule;
  aimMode?: "camera" | "entity" | "xy";
  eye: V3;
  focus: Entity;
  progress: number;
  holding: Entity;
}
interface InteractableValue {
  priority: number;
  holdTicks: number;
  disabled: boolean;
  smartTag: string;
}
interface DoorValue {
  open: boolean;
  toggle: Entity;
  mesh: number;
  link: number;
  swing: number;
  slide: number;
  leafTicks: number;
  ajar: number;
  linkOpen: boolean;
  linked: boolean;
  hung: boolean;
}
interface ToggleValue {
  on: boolean;
  plate: boolean;
}
interface GrabValue {
  carry: V3;
  throwSpeed: number;
  heldBy: Entity;
}
interface TransformValue {
  position: V3;
  quaternion: Q;
}
interface Candidate {
  entity: Entity;
  distance: number;
  angle: number;
  visible: boolean;
}
interface View {
  count: number;
  has(t: Token): boolean;
  entity(row: number): Entity;
  column(t: Token): Record<string, Float32Array | Uint32Array | Uint8Array>;
  release(): void;
}
type Got<V> = { ok: true; value: V } | { ok: false; reason?: string };

function get<V>(world: World, e: Entity, token: Token): V | null {
  if (!e) return null;
  const r = (world.get as (e: Entity, t: Token) => Got<V>)(e, token);
  return r.ok ? r.value : null;
}

function set(world: World, e: Entity, token: Token, value: object): void {
  const r = (world.set as (e: Entity, t: Token, v: object) => Got<unknown>)(e, token, value);
  if (!r.ok) throw new Error(`og.interact: ${r.reason}`);
}

function must<V>(r: unknown): V {
  const g = r as Got<V>;
  if (!g.ok) throw new Error(`og.interact: ${g.reason}`);
  return g.value;
}

function listEntities(world: World, component: string): readonly Entity[] {
  return must<Entity[]>(calls.play.entitiesWith(world as unknown as W, component));
}

const add = (a: V3, b: V3): V3 => ({ x: a.x + b.x, y: a.y + b.y, z: a.z + b.z });
const FORWARD: V3 = { x: 0, y: 0, z: 1 };
const IDENTITY: Q = { x: 0, y: 0, z: 0, w: 1 };

/** The focus by the interactor's rule: candidates come nearest first, equal distances in entity order. */
function choose(world: World, rule: Rule, found: readonly Candidate[], self: Entity): Entity {
  let best: Candidate | null = null;
  let bestPriority = 0;
  for (const c of found) {
    if (c.entity === self || !c.visible) continue;
    const it = get<InteractableValue>(world, c.entity, Interactable);
    if (!it || it.disabled) continue;
    const grab = get<GrabValue>(world, c.entity, Grab);
    if (grab && grab.heldBy) continue;
    if (!best) {
      best = c;
      bestPriority = it.priority;
      continue;
    }
    if (rule === "centred" ? c.angle < best.angle : rule === "priority" ? it.priority > bestPriority : false) {
      best = c;
      bestPriority = it.priority;
    }
  }
  return best ? best.entity : (0 as Entity);
}

/** What using `target` does, after og.Interacted is sent. */
function use(world: World, who: Entity, target: Entity, holder: InteractorValue): void {
  (world.emit as (t: Token, v: object) => Got<unknown>)(Interacted, { interactor: who, target });
  const it = get<InteractableValue>(world, target, Interactable);
  if (it && it.smartTag) {
    const rel = calls.play.smartRelease(world as unknown as W, target, who) as Got<number>;
    if (rel.ok && rel.value === 0) {
      calls.play.smartClaim(world as unknown as W, target, who, -1, 0);
    }
  }
  const grab = get<GrabValue>(world, target, Grab);
  if (grab) {
    set(world, target, Grab, { heldBy: who });
    set(world, target, RigidBody, { kind: "kinematic" });
    holder.holding = target;
  }
  const toggle = get<ToggleValue>(world, target, Toggle);
  if (toggle && !toggle.plate) set(world, target, Toggle, { on: !toggle.on });
  const door = get<DoorValue>(world, target, Door);
  if (door && !door.toggle) set(world, target, Door, { open: !door.open });
}

function aimForward(world: World, q: Q, mode: string | undefined): V3 {
  if (mode === "xy") return rotate(q, { x: 1, y: 0, z: 0 });
  if (mode !== "entity") {
    const c = world.resource(Camera as never);
    if (c.ok) {
      const cam = c.value as unknown as { quaternion: Q; orthographic?: boolean };
      if (!cam.orthographic) {
        return rotate(cam.quaternion, { x: 0, y: 0, z: -1 });
      }
      return rotate(q, { x: 1, y: 0, z: 0 });
    }
  }
  return rotate(q, FORWARD);
}

/** One interactor's tick: its carried body, or its focus, hold and use. */
function stepInteractor(world: World, who: Entity): void {
  const me = get<InteractorValue>(world, who, Interactor);
  const pose = get<TransformValue>(world, who, Transform);
  if (!me || !pose) return;
  const q = pose.quaternion.w === 0 && pose.quaternion.x === 0 && pose.quaternion.y === 0 && pose.quaternion.z === 0 ? IDENTITY : pose.quaternion;
  const forward = aimForward(world, q, me.aimMode);
  const next: InteractorValue = { ...me };
  const grab = get<GrabValue>(world, me.holding, Grab);
  if (me.holding && (!grab || grab.heldBy !== who)) next.holding = 0 as Entity;
  if (next.holding) {
    next.focus = 0 as Entity;
    next.progress = 0;
    if (me.action && calls.input.consume(world as unknown as W, me.action)) {
      const dir = forward;
      const s = grab!.throwSpeed;
      set(world, me.holding, Grab, { heldBy: 0 as Entity });
      set(world, me.holding, RigidBody, { kind: "dynamic" });
      set(world, me.holding, Velocity, { linear: { x: dir.x * s, y: dir.y * s, z: dir.z * s }, angular: { x: 0, y: 0, z: 0 } });
      next.holding = 0 as Entity;
    } else {
      set(world, me.holding, Transform, { position: add(pose.position, rotate(q, grab!.carry)), quaternion: q });
      set(world, me.holding, Velocity, { linear: { x: 0, y: 0, z: 0 }, angular: { x: 0, y: 0, z: 0 } });
    }
  } else if (me.range > 0) {
    const found = must<Candidate[]>(
      calls.play.candidates(world as unknown as W, {
        from: add(pose.position, rotate(q, me.eye)),
        forward,
        range: me.range,
        cone: me.cone,
        with: "og.Interactable",
        sight: me.sight,
        filter: { mask: me.sightMask, exclude: who },
      }),
    );
    next.focus = choose(world, me.rule, found, who);
    if (next.focus !== me.focus) next.progress = 0;
    const it = get<InteractableValue>(world, next.focus, Interactable);
    if (it && me.action) {
      if (next.progress > 0) {
        next.progress = calls.input.isActionDown(world as unknown as W, me.action) ? next.progress + 1 : 0;
      } else if (calls.input.consume(world as unknown as W, me.action)) {
        next.progress = 1;
      }
      if (next.progress > 0 && next.progress >= it.holdTicks) {
        next.progress = 0;
        use(world, who, next.focus, next);
      }
    } else {
      next.progress = 0;
    }
  } else {
    next.focus = 0 as Entity;
    next.progress = 0;
  }
  if (next.focus !== me.focus || next.progress !== me.progress || next.holding !== me.holding) {
    set(world, who, Interactor, { focus: next.focus, progress: next.progress, holding: next.holding });
  }
}

/** Moves a door's leaf a tick's share toward `open`, the first time all the way: about its own +y by `swing`, along its own +z by `slide`. */
function moveLeaf(world: World, e: Entity, d: DoorValue, open: boolean): void {
  if (!d.hung) set(world, e, Door, { hung: true });
  const left = (open ? 1 : 0) - d.ajar;
  if (left === 0 || (d.swing === 0 && d.slide === 0)) return;
  const pose = get<TransformValue>(world, e, Transform);
  if (!pose) return;
  const most = d.hung ? 1 / d.leafTicks : 1;
  // The last share lands on it whole.
  const ajar = Math.abs(left) <= most * 1.0001 ? (open ? 1 : 0) : d.ajar + (left > 0 ? most : -most);
  const [s, c] = sincos(((ajar - d.ajar) * d.swing) / 2);
  const q = pose.quaternion;
  const quaternion = { x: q.x * c - q.z * s, y: q.y * c + q.w * s, z: q.z * c + q.x * s, w: q.w * c - q.y * s };
  const position = add(pose.position, rotate(q, { x: 0, y: 0, z: (ajar - d.ajar) * d.slide }));
  set(world, e, Transform, { position, quaternion });
  set(world, e, Door, { ajar });
  if (!d.hung) calls.render.snap(world as unknown as W, e);
}

const inOrder = (a: Entity, b: Entity): number => ((a as number) >>> 0) - ((b as number) >>> 0);

/** The plates, and the doors with something to do, in entity order: a door that stands as its `open` has it costs a look at its columns and no more. */
function busy(views: readonly View[]): { plates: Entity[]; doors: Entity[] } {
  const plates: Entity[] = [];
  const doors: Entity[] = [];
  for (const a of views) {
    if (a.has(Toggle)) {
      const { plate } = a.column(Toggle);
      for (let i = 0; i < a.count; i++) if (plate![i]) plates.push(a.entity(i));
    }
    if (a.has(Door)) {
      const d = a.column(Door);
      for (let i = 0; i < a.count; i++) {
        const open = d.open![i]!;
        const follows = d.toggle![2 * i] !== 0 || d.toggle![2 * i + 1] !== 0;
        const links = (d.mesh![2 * i] !== 0 || d.mesh![2 * i + 1] !== 0) && (!d.linked![i] || d.linkOpen![i] !== open);
        const turns = !d.hung![i] || (d.ajar![i] !== open && (d.swing![i] !== 0 || d.slide![i] !== 0));
        if (follows || links || turns) doors.push(a.entity(i));
      }
    }
    a.release();
  }
  return { plates: plates.sort(inOrder), doors: doors.sort(inOrder) };
}

/** og.interact: each interactor in entity order, then plates, then doors and their links (unbounded). */
export const interactStep = defineSystem(
  "og.interact",
  {
    // Apart from each other, so none comes twice.
    queries: { doors: { all: [Door] }, toggles: { all: [Toggle], none: [Door] } },
    reads: [Interactable, Contact, Camera],
    writes: [Interactor, Toggle, Door, Grab, Transform, RigidBody, Velocity, Interacted],
  },
  (q: { archetypes(): readonly View[] }, _time: unknown, world: World) => {
    for (const e of listEntities(world, "og.Interactor")) stepInteractor(world, e);
    const { plates, doors } = busy(q.archetypes());
    for (const e of plates) {
      const t = get<ToggleValue>(world, e, Toggle)!;
      const on = must<Entity[]>(calls.physics.sensorContents(world as unknown as W, e)).length > 0;
      if (on !== t.on) set(world, e, Toggle, { on });
    }
    for (const e of doors) {
      const d = get<DoorValue>(world, e, Door)!;
      let open = d.open;
      const t = get<ToggleValue>(world, d.toggle, Toggle);
      if (t) open = t.on;
      const push = d.mesh !== 0 && (!d.linked || open !== d.linkOpen);
      if (push) must(calls.nav.setLinkOpen(world as unknown as W, d.mesh, d.link, open));
      if (open !== d.open || push) set(world, e, Door, push ? { open, linkOpen: open, linked: true } : { open });
      moveLeaf(world, e, d, open);
    }
  },
);

export const interact: readonly SystemToken[] = Object.freeze([interactStep]);
