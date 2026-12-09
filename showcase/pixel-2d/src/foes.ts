// The moss slimes: each hops back and forth along a path of its own
// (og.path, og.PathFollower) and hurts a runner it touches through an
// og.HitVolume, a new swing each second. A runner's blade strikes its
// og.HurtVolume; og.combat.damage takes its og.Health, and when it dies it
// splats and fades out on a tween before it is despawned.
import { og, defineComponent, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { texels } from "./art.ts";
import { burst, FxCue } from "./fx.ts";
import { levelObjects } from "./level.ts";
import { freeOnRestart } from "./restart.ts";
import { hurtRunner, Runner } from "./runner.ts";
import { Kept, LAYER, TEAM, must } from "./state.ts";

/** A slime (its path is its og.PathFollower's). */
export const Slime = defineComponent("CavernSlime", {});

/** Slimes struck down. */
export const Foes = defineResource("CavernFoes", { defeated: u32() });

const FADED = 7;

export function startFoes(world: World): void {
  const px = texels(world);
  const sheet = must(og.load.flipbook(world, "base/sprites/slime"));
  for (const o of levelObjects(world, "slime")) {
    const range = Number(o.properties["range"] ?? 3);
    const path = must(og.path.create(world, { points: [{ x: o.x - range, y: o.y, z: 0 }, { x: o.x + range, y: o.y, z: 0 }], kind: "linear", closed: true }));
    freeOnRestart(world, { path });
    // It starts where its spawn point lies on its path.
    const start = must(og.path.nearest(world, path, { x: o.x, y: o.y, z: 0 }));
    const e = must(world.spawn({ name: o.name, position: start.position }));
    must(world.insert(e, og.Sprite, { width: sheet.frameWidth / px, height: sheet.frameHeight / px, layer: LAYER.creatures }));
    must(world.insert(e, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "hop") }));
    must(world.insert(e, og.PathFollower, { path, speed: 2.1, distance: start.t * must(og.path.length(world, path)) }));
    must(world.insert(e, Slime, {}));
    must(world.insert(e, Kept, {}));
    must(world.insert(e, og.Health, { value: 2, max: 2 }));
    must(world.insert(e, og.Hurt, { invulnerableTicks: 14 }));
    must(world.insert(e, og.HurtVolume, { shape: "box", size: { x: 1.2, y: 0.9, z: 1 }, offset: { x: 0, y: 0.45, z: 0 }, team: TEAM.cavern }));
    must(world.insert(e, og.HitVolume, { shape: "box", size: { x: 0.9, y: 0.6, z: 1 }, offset: { x: 0, y: 0.35, z: 0 }, team: TEAM.cavern, active: true }));
  }
}

/** Slimes face their way along their paths, strike runners they touch, take the runners' blows and die. */
export const SlimeLife = defineSystem(
  "SlimeLife",
  {
    reads: [Slime, og.HitEvent, og.Died, og.TweenCompleted],
    writes: [og.PathFollower, og.HitVolume, og.Sprite, og.Flipbook, Foes, FxCue, og.Damaged, og.Died],
    access: { read: [Runner, og.Transform], write: [og.Health, og.Hurt, og.HurtVolume, og.PlatformerController] },
    state: "session",
    value: "playing",
  },
  (q, time, world) => {
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
      const e = a.entity(i);
      const f = must(world.get(e, og.PathFollower));
      if (!f.playing) continue;
      const path = f.path;
      const along = must(og.path.sample(world, path, f.distance / must(og.path.length(world, path))));
      must(world.set(e, og.Sprite, { flipX: along.tangent.x < 0 }));
      // A new swing each second, so a runner standing in it is struck again once its i-frames end.
      if (time.tick % 60 === 0) must(world.set(e, og.HitVolume, { swing: must(world.get(e, og.HitVolume)).swing + 1 }));
    }
    for (const hit of world.events(og.HitEvent)) {
      if (world.has(hit.owner, Slime) && world.has(hit.target, Runner)) {
        hurtRunner(world, hit.target, 1, must(world.get(hit.owner, og.Transform)).position);
      } else if (world.has(hit.target, Slime) && world.has(hit.owner, Runner)) {
        if (must(og.combat.damage(world, { target: hit.target, amount: 1, source: hit.owner, point: hit.point, normal: hit.normal }))) {
          burst(world, "hit", hit.point.x, hit.point.y);
          must(og.tween.flash(world, { entity: hit.target }));
          must(og.camera.punch(world, 0.25));
          og.assert.reachable("a slime is struck");
        }
      }
    }
    for (const died of world.events(og.Died)) {
      if (!world.has(died.entity, Slime)) continue;
      const sheet = must(og.load.flipbook(world, "base/sprites/slime"));
      must(world.set(died.entity, og.Flipbook, { clip: og.anim.clip(sheet, "splat"), time: 0 }));
      must(world.set(died.entity, og.HitVolume, { active: false }));
      must(world.set(died.entity, og.PathFollower, { playing: false }));
      must(world.remove(died.entity, og.HurtVolume));
      must(og.tween.to(world, { entity: died.entity, component: og.Sprite, field: "opacity", to: 0, delay: 0.35, duration: 0.4, tag: FADED }));
      must(world.resource(Foes)).defeated += 1;
      og.assert.reachable("a slime is struck down");
    }
    for (const done of world.events(og.TweenCompleted)) {
      if (done.tag === FADED && world.has(done.entity, Slime)) {
        const at = must(world.get(done.entity, og.Transform)).position;
        burst(world, "poof", at.x, at.y + 0.3);
        must(world.despawn(done.entity));
      }
    }
  },
);

export function foeFacts(world: World) {
  return { foesDefeated: must(world.resource(Foes)).defeated };
}
