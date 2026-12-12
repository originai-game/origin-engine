// The guardian's arena. A pressure plate at its mouth (an og.Toggle plate)
// wakes the golem: an og.Skeleton2D rig (content/golem) that idles and
// slams in turn. Its slam's "impact" event strikes whoever stands under the
// fist's box (og.anim.skeleton2dBoxes, then og.physics.overlap there); the
// runners' blades take its og.Health and each blow blends its hurt clip over
// what it plays, the blend tweened away. Broken, it falls apart, time
// slows for a moment, the door at the foot of the wall opens (og.tilemap.fill)
// and the vault beyond, a map made at run time (og.tilemap.create), grows
// to its full depth (og.tilemap.resize) as its floor is laid.
import { og, defineResource, defineSystem, f32, u32, type World } from "@origingame/engine";
import { burst, FxCue } from "./fx.ts";
import { freeOnRestart } from "./restart.ts";
import { levelEntity, levelObjects } from "./level.ts";
import { hurtRunner, Runner } from "./runner.ts";
import { BIT, GROUND, Kept, LAYER, PLACE, TEAM, must } from "./state.ts";

/** The guardian's state: 0 dormant, 1 idle, 2 slamming, 3 broken; its wait, its slams and blows, the slow-motion left, the vault's width. */
export const Guardian = defineResource("CavernGuardian", {
  state: u32(), wait: f32(), slams: u32(), blows: u32(), slowTicks: u32(), vaultWidth: u32(),
});
export const STATE = { dormant: 0, idle: 1, slam: 2, broken: 3 };
const HP = 6;
/** The door: the wall's columns and the rows cleared (content/tiles/level.ts). */
const DOOR = { x: PLACE.wall, width: 9, row: 14, rows: 3 };
const VAULT = { closed: 6, open: 16, height: 6 };

export function startArena(world: World): void {
  const golem = must(og.load.rig2d(world, "base/golem/golem"));
  const o = levelObjects(world, "guardian")[0]!;
  const e = must(world.spawn({ name: "guardian", position: { x: o.x, y: o.y, z: 0 } }));
  must(world.insert(e, og.Skeleton2D, { rig: golem.rig, clip: og.anim.clip(golem, "idle"), flipX: true, layer: LAYER.guardian, speed: 0 }));
  must(world.insert(e, og.Health, { value: HP, max: HP }));
  must(world.insert(e, og.Hurt, { invulnerableTicks: 12 }));
  must(world.insert(e, og.HurtVolume, { shape: "box", size: { x: 3, y: 4.5, z: 1 }, offset: { x: 0, y: 2.6, z: 0 }, team: TEAM.cavern }));
  must(world.insert(e, Kept, {}));
  og.assert.always(og.anim.clip(golem, "slam") >= 0 && og.anim.clip(golem, "break") >= 0, "the golem's rig has its slam and its break");
  const core = must(world.spawn({ name: "guardian/core", parent: e, position: { x: 0, y: 3, z: 0 } }));
  must(world.insert(core, og.Light2D, { color: { r: 1, g: 0.75, b: 0.3 }, intensity: 0, distance: 6, falloff: 1.6 }));
  must(world.insert(core, Kept, {}));
  // The plate at the arena's mouth: on while a runner stands on it.
  const plate = must(world.spawn({ name: "plate", position: { x: PLACE.arena, y: GROUND, z: 0 } }));
  must(world.insert(plate, og.Collider, { shape: "box", size: { x: 1.6, y: 0.6, z: 1 }, offset: { x: 0, y: 0.3, z: 0 }, sensor: true, layers: BIT.sensor, mask: BIT.runner }));
  must(world.insert(plate, og.Toggle, { plate: true }));
  must(world.insert(plate, og.Sprite, { width: 1.6, height: 0.15, anchor: { x: 0.5, y: 0 }, color: { r: 0.45, g: 0.4, b: 0.35 }, layer: LAYER.props }));
  // The vault behind the wall: a stone floor, narrow until the door opens.
  const vault = must(og.tilemap.create(world, {
    width: VAULT.closed, height: VAULT.height, tilePixelWidth: 64, tilePixelHeight: 64, tileSize: 1,
    tilesets: ["base/tiles/terrain-set"],
    layers: [{ name: "floor", terrain: "stone", collision: true }],
  }));
  freeOnRestart(world, { map: vault.map });
  const ve = must(world.spawn({ name: "vault", position: { x: PLACE.wall + DOOR.width, y: GROUND + VAULT.height - 1, z: 0 } }));
  must(world.insert(ve, og.Tilemap, { map: vault.map, layer: LAYER.level, collision: true }));
  must(world.resource(Guardian)).vaultWidth = VAULT.closed;
}

function play(world: World, clip: string, loop: boolean): void {
  const golem = must(og.load.rig2d(world, "base/golem/golem"));
  must(world.set(world.find("guardian")!, og.Skeleton2D, { clip: og.anim.clip(golem, clip), loop, time: 0, speed: 1 }));
}

/** The vault's floor: its bottom row of stone, and a back wall. */
function layVault(world: World, width: number): void {
  const vault = world.find("vault")!;
  must(og.tilemap.fill(world, { entity: vault, layer: "floor", x: 0, y: VAULT.height - 1, width, tiles: new Array(width).fill(1) }));
  must(og.tilemap.fill(world, { entity: vault, layer: "floor", x: width - 1, y: 0, width: 1, tiles: new Array(VAULT.height).fill(1) }));
}

/** Wake on the plate, slam in turn, take blows, break, open the way. */
export const GuardianLife = defineSystem(
  "GuardianLife",
  {
    reads: [og.Skeleton2DEvent, og.HitEvent, og.Died, og.Toggle],
    writes: [Guardian, og.Skeleton2D, og.Light2D, og.Tilemap, FxCue, og.Damaged, og.Died],
    access: { read: [Runner, og.Transform], write: [og.Health, og.Hurt, og.HurtVolume, og.PlatformerController] },
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const g = must(world.resource(Guardian));
    const e = world.find("guardian");
    if (e === null) return;
    const at = must(world.get(e, og.Transform)).position;
    const sk = must(world.get(e, og.Skeleton2D));
    if (g.slowTicks > 0 && --g.slowTicks === 0) must(og.time.setScale(world, 1));
    if (g.vaultWidth === VAULT.closed && sk.finished && g.state === STATE.broken) {
      // The vault grows to its depth once the golem has fallen apart.
      must(og.tilemap.resize(world, { map: must(world.get(world.find("vault")!, og.Tilemap)).map, width: VAULT.open, height: VAULT.height }));
      layVault(world, VAULT.open);
      g.vaultWidth = VAULT.open;
      og.assert.reachable("the vault opens to its depth");
    }
    if (g.state === STATE.broken) return;
    if (g.state === STATE.dormant) {
      const plate = world.find("plate");
      if (plate === null || !must(world.get(plate, og.Toggle)).on) return;
      g.state = STATE.idle;
      g.wait = 1.6;
      play(world, "idle", true);
      must(world.set(world.find("guardian/core")!, og.Light2D, { intensity: 1.4 }));
      must(og.camera.shake(world, 0.3));
      og.assert.reachable("the plate wakes the guardian");
      return;
    }
    for (const ev of world.events(og.Skeleton2DEvent)) {
      if (ev.entity !== e || ev.name !== "impact") continue;
      g.slams += 1;
      // The fist's box, posed by its bones: whoever stands under it is struck.
      const box = must(og.anim.skeleton2dBoxes(world, e)).find((b) => b.name === "fist");
      if (!box) continue;
      const xs = box.points.map((p) => p.x);
      const ys = box.points.map((p) => p.y);
      const cx = (Math.min(...xs) + Math.max(...xs)) / 2;
      const w = Math.max(...xs) - Math.min(...xs) + 1.5;
      burst(world, "slam", cx, GROUND);
      must(og.camera.shake(world, 0.6));
      for (const hit of must(og.physics.overlap(world, { shape: { shape: "box", size: { x: w, y: 2.5, z: 1 } }, position: { x: cx, y: GROUND + 1.25, z: 0 }, filter: { mask: BIT.runner } }))) {
        if (world.has(hit, Runner)) hurtRunner(world, hit, 2, { x: cx, y: GROUND });
      }
      og.assert.reachable("the guardian slams");
    }
    for (const hit of world.events(og.HitEvent)) {
      if (hit.target !== e || !world.has(hit.owner, Runner)) continue;
      if (!must(og.combat.damage(world, { target: e, amount: 1, source: hit.owner, point: hit.point }))) continue;
      g.blows += 1;
      burst(world, "hit", hit.point.x, hit.point.y);
      // The flinch: its hurt clip blended over the pose, then blended away.
      const golem = must(og.load.rig2d(world, "base/golem/golem"));
      must(world.set(e, og.Skeleton2D, { blendClip: og.anim.clip(golem, "hurt"), blendTime: 0, blend: 1 }));
      must(og.tween.to(world, { entity: e, component: og.Skeleton2D, field: "blend", to: 0, duration: 0.36, ease: "power1.in" }));
      og.assert.reachable("a blade strikes the guardian");
    }
    for (const died of world.events(og.Died)) {
      if (died.entity !== e) continue;
      g.state = STATE.broken;
      play(world, "break", false);
      must(world.remove(e, og.HurtVolume));
      must(world.set(world.find("guardian/core")!, og.Light2D, { intensity: 0 }));
      burst(world, "victory", at.x, at.y + 2);
      // A moment in slow motion as it breaks.
      must(og.time.setScale(world, 0.3));
      g.slowTicks = 45;
      // The door at the foot of the wall opens.
      must(og.tilemap.fill(world, { entity: levelEntity(world), layer: "stone", x: DOOR.x, y: DOOR.row, width: DOOR.width, tiles: new Array(DOOR.width * DOOR.rows).fill(0) }));
      og.assert.reachable("the guardian breaks and the door opens");
      return;
    }
    // Its slams keep their rhythm.
    g.wait -= time.scaledDt;
    if (g.state === STATE.idle && g.wait <= 0) {
      g.state = STATE.slam;
      play(world, "slam", false);
    } else if (g.state === STATE.slam && sk.finished) {
      g.state = STATE.idle;
      g.wait = 1.7;
      play(world, "idle", true);
    }
  },
);

export function arenaFacts(world: World) {
  const g = must(world.resource(Guardian));
  const e = world.find("guardian");
  const level = world.find("level");
  return {
    guardian: g.state,
    guardianHp: e === null ? 0 : must(world.get(e, og.Health)).value,
    slams: g.slams,
    blows: g.blows,
    doorOpen: level !== null && og.tilemap.getTile(world, level, "stone", DOOR.x + 4, DOOR.row + 2) < 0 ? 1 : 0,
    vaultWidth: g.vaultWidth,
    timeScale: must(world.resource(og.Time)).scale,
  };
}
