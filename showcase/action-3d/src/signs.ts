// The knight's four signs (keys 1 to 4), each an og.Ability on its own
// recharge. Igni throws a cone of fire that burns the revenant; Aard a blast
// that staggers it and hurls the courtyard's props; Quen a shield that takes
// one blow whole and bursts; Yrden a circle that slows the revenant inside
// it and strikes it with lightning. A sign is drawn before it is loosed
// (og.Ability.castTicks): the knight's free hand comes up, and a blow or a
// swing of his own in that time breaks it off unspent.
import { defineResource, defineSystem, f32, og, u32, vec3, type Entity, type World } from "@origingame/engine";
import { SIGN_CAST_TICKS, SIGN_LOOSE_TICKS } from "../lib/moves.ts";
import { ignite } from "./afflictions.ts";
import { LAYER_PROPS } from "./courtyard.ts";
import { must } from "./must.ts";
import { Revenant, stagger } from "./revenant.ts";

export const SIGNS = {
  igni: { rechargeTicks: 300, range: 5.5, cone: 0.45, damage: 22 },
  aard: { rechargeTicks: 240, range: 6, cone: 0.6, damage: 6, staggerTicks: 70, shove: 6.5, throwSpeed: 9, lift: 3.5 },
  quen: { rechargeTicks: 600, ticks: 480, burstRange: 3.5, burstStagger: 50, graceTicks: 20 },
  yrden: { rechargeTicks: 720, ticks: 420, radius: 2.6, pace: 0.45, zapTicks: 45, zapDamage: 5 },
} as const;

/** The status Yrden puts on what stands in it; the revenant moves at SIGNS.yrden.pace under it. */
export const SNARED = "snared";
/** The status Quen is on the knight: while it lasts no blow reaches him. */
export const QUEN = "quen";

export const Signs = defineResource("Signs", {
  igni: u32(0), aard: u32(0), quen: u32(0), yrden: u32(0),
  burned: u32(0), blasted: u32(0), thrown: u32(0), quenBroken: u32(0),
  yrdenUntil: u32(0), yrdenX: f32(0), yrdenZ: f32(0), zaps: u32(0), nextZap: u32(0),
  /** The hand's gesture (the knight's graph plays it): 1 while a sign is drawn, 2 for `looseTicks` after one is loosed. */
  gesture: u32(0), looseTicks: u32(0),
});

const CASTS = [["igni", "Igni", "Digit1"], ["aard", "Aard", "Digit2"], ["quen", "Quen", "Digit3"], ["yrden", "Yrden", "Digit4"]] as const;

export function startSigns(world: World): void {
  const k = world.find("knight")!;
  for (const [name, label, key] of CASTS) {
    must(og.input.defineAction(world, { name, label, actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: key }] }));
    const a = must(world.spawn({ name: `knight/${name}`, parent: k, bare: true }));
    must(world.insert(a, og.Ability, { owner: k, action: name, maxCharges: 1, charges: 1, rechargeTicks: SIGNS[name].rechargeTicks, castTicks: SIGN_CAST_TICKS, interruptible: true, blockTag: "State" }));
  }
  // Where Yrden's lightning lands.
  must(world.spawn({ name: "revenant-0/heart", parent: world.find("revenant-0")!, position: { x: 0, y: 1.3, z: 0 } }));
}

const fx = (world: World, id: string) => must(og.load.vfx(world, `base/fx/${id}`));

/** The revenant, when it stands within `range` and `cone` of the knight's front. */
function foeAhead(world: World, k: Entity, range: number, cone: number): Entity | null {
  const t = must(world.get(k, og.Transform));
  // Looked from the chest: a candidate is judged by its collider's centre, which stands above the feet.
  const [foe] = must(og.play.candidates(world, { from: { x: t.position.x, y: t.position.y + 1.1, z: t.position.z }, forward: og.transform.forward(t.quaternion), range, cone, with: "Revenant", limit: 1 }));
  return foe?.entity ?? null;
}

export const SignCasting = defineSystem(
  "SignCasting",
  {
    reads: [og.AbilityUsed, og.HitEvent, og.Ability],
    writes: [Signs, og.Status, og.Parent, og.Vfx, og.Transform, og.Hurt, og.Health, og.Guard, og.Damaged, og.Parried, og.PoiseBroken, og.Died, og.RigidBody, og.Velocity, Revenant, og.AiAgent, og.PointLight, og.Modifier, og.NavAgent],
    after: ["og.combat"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    const s = must(world.resource(Signs));
    const k = world.find("knight")!;
    const foe = world.find("revenant-0");
    const at = must(world.get(k, og.Transform));
    const ahead = og.transform.forward(at.quaternion);
    const hand = { x: at.position.x + ahead.x * 0.55, y: at.position.y + 1.25, z: at.position.z + ahead.z * 0.55 };
    const strike = (target: Entity, amount: number) =>
      must(og.combat.damage(world, { target, amount, source: k, point: must(world.get(target, og.Transform)).position, normal: { x: -ahead.x, y: 0, z: -ahead.z } }));

    // The gesture: up while a sign is drawn, the thrust and the hand coming down once it is loosed.
    const drawing = CASTS.some(([name]) => must(world.get(world.find(`knight/${name}`)!, og.Ability)).castingTicks > 0);
    const loosed = [...world.events(og.AbilityUsed)].some((used) => CASTS.some(([name]) => used.ability === world.find(`knight/${name}`)));
    if (loosed) s.looseTicks = SIGN_LOOSE_TICKS;
    else if (time.scaledDt > 0 && s.looseTicks > 0) s.looseTicks -= 1;
    s.gesture = drawing ? 1 : s.looseTicks > 0 ? 2 : 0;

    for (const used of world.events(og.AbilityUsed)) {
      if (used.ability === world.find("knight/igni")) {
        s.igni += 1;
        must(og.vfx.spawn(world, { asset: fx(world, "igni"), position: hand, quaternion: at.quaternion, seed: world.tick, priority: 3 }));
        // What the fire leaves on the flagstones.
        must(og.vfx.spawn(world, { asset: must(og.load.vfx(world, "base/vfx/cinematic-realism/mark-burn")), position: { x: at.position.x + ahead.x * 2.6, y: at.position.y + 0.02, z: at.position.z + ahead.z * 2.6 }, scale: 2.4, seed: world.tick, delay: 0.25 }));
        const burned = foe === null ? null : foeAhead(world, k, SIGNS.igni.range, SIGNS.igni.cone);
        if (burned !== null) {
          strike(burned, SIGNS.igni.damage);
          ignite(world, burned);
          s.burned += 1;
          og.assert.reachable("igni sets the revenant alight");
        }
      } else if (used.ability === world.find("knight/aard")) {
        s.aard += 1;
        must(og.vfx.spawn(world, { asset: fx(world, "aard"), position: hand, quaternion: at.quaternion, seed: world.tick, priority: 3 }));
        const blasted = foe === null ? null : foeAhead(world, k, SIGNS.aard.range, SIGNS.aard.cone);
        if (blasted !== null) {
          strike(blasted, SIGNS.aard.damage);
          stagger(world, blasted, SIGNS.aard.staggerTicks);
          // Thrown back down the blast: og.nav slides it along the navmesh, braking as it goes.
          must(world.set(blasted, og.NavAgent, { pushVelocity: { x: ahead.x * SIGNS.aard.shove, y: 0, z: ahead.z * SIGNS.aard.shove } }));
          s.blasted += 1;
          og.assert.reachable("aard staggers the revenant");
        }
        // The props in the blast's path are thrown down it, whatever they weigh.
        const centre = { x: at.position.x + ahead.x * 3, y: at.position.y + 1, z: at.position.z + ahead.z * 3 };
        for (const e of must(og.physics.overlap(world, { shape: { shape: "sphere", radius: 3.2 }, position: centre, filter: { mask: LAYER_PROPS } }))) {
          if (!world.has(e, og.RigidBody)) continue;
          const mass = must(world.get(e, og.RigidBody)).mass;
          must(og.physics.applyImpulse(world, e, { x: ahead.x * SIGNS.aard.throwSpeed * mass, y: SIGNS.aard.lift * mass, z: ahead.z * SIGNS.aard.throwSpeed * mass }));
          s.thrown += 1;
          og.assert.reachable("aard throws a prop");
        }
      } else if (used.ability === world.find("knight/quen")) {
        s.quen += 1;
        const ward = must(world.spawn({ parent: k, bare: true }));
        must(world.insert(ward, og.Status, { kind: QUEN, stacking: "refresh", stacks: 1, ticks: SIGNS.quen.ticks }));
      } else if (used.ability === world.find("knight/yrden")) {
        s.yrden += 1;
        s.yrdenUntil = time.tick + SIGNS.yrden.ticks;
        s.yrdenX = at.position.x;
        s.yrdenZ = at.position.z;
        s.nextZap = time.tick + 20;
        const old = world.find("yrden");
        if (old !== null) must(world.despawn(old));
        const circle = must(world.spawn({ name: "yrden", position: { x: at.position.x, y: at.position.y + 0.02, z: at.position.z } }));
        must(world.insert(circle, og.Vfx, { asset: fx(world, "yrden"), seed: world.tick, startTick: world.tick, despawn: false }));
      }
    }

    // Quen holds: no blow reaches the knight, and the first that lands on the shell breaks it.
    const ward = og.abilities.statuses(world, k).find((st) => st.kind === QUEN);
    let warded = ward !== undefined;
    og.assert.always(!(warded && [...world.events(og.Damaged)].some((d) => d.target === k)), "no blow reaches a warded knight");
    if (ward !== undefined) {
      if (must(world.get(k, og.Hurt)).invulnerableUntil <= time.tick + 1) must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + 2 }));
      for (const hit of world.events(og.HitEvent)) {
        if (hit.target !== k || hit.hurt === 0 || !warded) continue;
        warded = false;
        s.quenBroken += 1;
        must(world.despawn(ward.status));
        must(world.set(k, og.Hurt, { invulnerableUntil: time.tick + SIGNS.quen.graceTicks }));
        must(og.vfx.spawn(world, { asset: fx(world, "quen-break"), position: at.position, seed: world.tick, priority: 3 }));
        og.assert.reachable("quen breaks on a blow");
        if (foe !== null && vec3.distance(at.position, must(world.get(foe, og.Transform)).position) <= SIGNS.quen.burstRange) {
          stagger(world, foe, SIGNS.quen.burstStagger);
          og.assert.reachable("quen's burst staggers the revenant");
        }
      }
    }
    // The shell lasts as the status does.
    const shell = world.find("knight/quen-shell");
    if (warded && shell === null) {
      const sh = must(world.spawn({ name: "knight/quen-shell", parent: k }));
      must(world.insert(sh, og.Vfx, { asset: fx(world, "quen"), seed: world.tick, startTick: world.tick, despawn: false }));
    } else if (!warded && shell !== null) must(world.despawn(shell));

    // Yrden holds: the revenant inside it is snared, and struck every so often.
    const circle = world.find("yrden");
    if (s.yrdenUntil > time.tick && foe !== null) {
      const p = must(world.get(foe, og.Transform)).position;
      const inside = vec3.distance({ x: p.x, y: 0, z: p.z }, { x: s.yrdenX, y: 0, z: s.yrdenZ }) <= SIGNS.yrden.radius && must(world.get(foe, og.Health)).value > 0;
      if (inside) {
        const snare = must(world.spawn({ parent: foe, bare: true }));
        must(world.insert(snare, og.Status, { kind: SNARED, stacking: "refresh", stacks: 1, ticks: 6 }));
        og.assert.reachable("yrden snares the revenant");
        if (time.tick >= s.nextZap && circle !== null) {
          s.nextZap = time.tick + SIGNS.yrden.zapTicks;
          s.zaps += 1;
          must(og.vfx.spawn(world, { asset: fx(world, "yrden-zap"), position: { x: s.yrdenX, y: at.position.y + 0.1, z: s.yrdenZ }, beamTarget: world.find("revenant-0/heart"), seed: world.tick, priority: 2 }));
          must(og.combat.damage(world, { target: foe, amount: SIGNS.yrden.zapDamage, source: k, point: p, bypassInvulnerability: true }));
          og.assert.reachable("yrden strikes the revenant");
        }
      }
    }
    if (s.yrdenUntil <= time.tick && circle !== null) must(world.despawn(circle));
    og.assert.always(s.quenBroken <= s.quen, "a Quen breaks at most once", { cast: s.quen, broken: s.quenBroken });
  },
);

export function signFacts(world: World) {
  const s = must(world.resource(Signs));
  const foe = world.find("revenant-0");
  return {
    igni: s.igni, aard: s.aard, quen: s.quen, yrden: s.yrden,
    igniBurned: s.burned, aardBlasted: s.blasted, aardThrown: s.thrown,
    quenUp: og.abilities.statuses(world, world.find("knight")!).some((st) => st.kind === QUEN) ? 1 : 0, quenBroken: s.quenBroken,
    yrdenUp: s.yrdenUntil > world.tick ? 1 : 0, yrdenZaps: s.zaps,
    foeSnared: foe !== null && og.abilities.statuses(world, foe).some((st) => st.kind === SNARED) ? 1 : 0,
  };
}
