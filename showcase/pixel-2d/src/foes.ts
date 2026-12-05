// The slimes on the path and the shrine's stone guardian: how they move,
// what the hero's blow does to them and what they do to the hero.
import { og, defineComponent, f32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { ATTACK, hurtHero } from "./hero.ts";
import { Assets, DOOR, GUARD, GuardianState, PLACE, Run, burst, must, position, place } from "./world.ts";

/** The arena wall's doorway: its stone cells cleared (og.tilemap.setTile on the terrain layer, which re-tiles round it). */
function openDoor(world: World): void {
  const level = world.find("level");
  const run = must(world.resource(Run));
  if (level === null) return;
  for (let x = DOOR.x0; x <= DOOR.x1; x++)
    for (let y = DOOR.row0; y <= DOOR.row1; y++) {
      must(og.tilemap.setTile(world, { entity: level, layer: "stone", x, y, tile: 0 }));
      run.door++;
    }
  og.assert.reachable("the arena wall opens");
}

export const Slime = defineComponent("Pixel2dSlime", {
  home: f32(),
  range: f32(2),
  dir: f32(1),
  hp: f32(2),
  /** Seconds since it burst; below 0 while alive. */
  dead: f32(-1),
  /** Seconds of knock-back left. */
  stagger: f32(),
});

const SLIME_SPEED = 1.3;

type Blow = { x: number; y: number; dir: number } | null;

export function stepSlimes(world: World, dt: number, blow: Blow, hero: { x: number; y: number }): void {
  const run = must(world.resource(Run));
  const a = must(world.resource(Assets));
  for (let i = 0; i < run.slimes; i++) {
    const e = world.find(`slime-${i}`);
    if (e === null) continue;
    const s = must(world.get(e, Slime));
    const p = position(world, e);
    if (s.dead >= 0) {
      const dead = s.dead + dt;
      must(world.set(e, Slime, { dead }));
      if (dead > 1.2) must(world.despawn(e));
      continue;
    }
    // The blow: in front of the hero, within reach, about its height.
    if (blow && (p.x - blow.x) * blow.dir > -0.3 && Math.abs(p.x - blow.x) < ATTACK.reach && Math.abs(p.y + 0.6 - blow.y) < 1.4) {
      run.hits++;
      const hp = s.hp - 1;
      burst(world, a.hit, p.x, p.y + 0.7);
      must(og.tween.flash(world, { entity: e, amount: 1, duration: 0.15 }));
      og.assert.reachable("slime struck");
      if (hp <= 0) {
        run.kills++;
        must(world.set(e, Slime, { hp, dead: 0 }));
        must(world.set(e, og.Flipbook, { clip: a.splat }));
        burst(world, a.poof, p.x, p.y);
        og.assert.reachable("slime burst");
        continue;
      }
      must(world.set(e, Slime, { hp, stagger: 0.35, dir: blow.dir }));
    }
    // Patrol, or reel back from a blow.
    let x = p.x;
    let dir = s.dir;
    let stagger = Math.max(0, s.stagger - dt);
    if (s.stagger > 0) x += dir * 5 * s.stagger * dt * 3;
    else {
      x += dir * SLIME_SPEED * dt;
      if (x > s.home + s.range) dir = -1;
      if (x < s.home - s.range) dir = 1;
    }
    place(world, e, x, p.y);
    must(world.set(e, Slime, { dir, stagger }));
    must(world.set(e, og.Sprite, { flipX: dir < 0 }));
    // Touching the hero hurts it.
    if (s.stagger <= 0 && Math.abs(hero.x - x) < 0.9 && hero.y - p.y < 1.2 && hero.y - p.y > -1.5) hurtHero(world, x);
  }
}

/** The guardian: wakes when the hero enters the arena, slams in turn, takes blows to its body, breaks apart. */
export function stepGuardian(world: World, dt: number, blow: Blow, hero: { x: number; y: number; grounded: boolean }): void {
  const g = must(world.resource(GuardianState));
  const run = must(world.resource(Run));
  const a = must(world.resource(Assets));
  const e = world.find("guardian");
  if (e === null) return;
  const gx = position(world, e).x;
  const gy = position(world, e).y;
  const core = world.find("guardian/core");
  g.t += dt;

  const to = (state: number, clip: number, loop: boolean) => {
    g.state = state;
    g.t = 0;
    must(world.set(e, og.Skeleton2D, { clip, loop, time: 0, speed: 1 }));
  };

  if (g.state === GUARD.dormant) {
    if (hero.x < PLACE.arena) return;
    run.awake = 1;
    g.wait = 1.6;
    to(GUARD.idle, a.gIdle, true);
    if (core !== null) must(world.set(core, og.Light2D, { intensity: 1.4 }));
    must(og.camera.shake(world, 0.3));
    og.assert.reachable("guardian woke");
    return;
  }
  if (g.state === GUARD.broken) return;

  // The slam's impact, on its rig event.
  for (const ev of world.events(og.Skeleton2DEvent)) {
    if (ev.entity !== e || ev.name !== "impact") continue;
    const fistX = gx - 2.4;
    run.slams++;
    burst(world, a.slam, fistX, gy);
    og.assert.reachable("guardian slammed");
    if (hero.grounded && Math.abs(hero.x - fistX) < 2.8) hurtHero(world, fistX, 2);
  }

  // A blow to its body.
  if (blow && blow.dir > 0 && gx - blow.x > 0 && gx - blow.x < ATTACK.reach + 2.6) {
    run.hits++;
    g.hp = Math.max(0, g.hp - 1);
    burst(world, a.hit, gx - 1.6, gy + 2.2);
    og.assert.reachable("guardian struck");
    if (g.hp === 0) {
      run.won = 1;
      to(GUARD.broken, a.gBreak, false);
      burst(world, a.victory, gx, gy);
      if (core !== null) must(world.set(core, og.Light2D, { intensity: 0 }));
      openDoor(world);
      og.assert.reachable("guardian broken");
      return;
    }
    // It flinches when it is idle; a slam goes on through the blow.
    if (g.state === GUARD.idle) {
      to(GUARD.hurt, a.gHurt, false);
      return;
    }
  }

  // Its slams keep their rhythm: the wait runs down through its flinches.
  if (g.state === GUARD.idle || g.state === GUARD.hurt) g.wait -= dt;
  if (g.state === GUARD.hurt && g.t > 0.36) to(GUARD.idle, a.gIdle, true);
  else if (g.state === GUARD.idle) {
    if (g.wait <= 0) to(GUARD.slam, a.gSlam, false);
  } else if (g.state === GUARD.slam && g.t > 1.5) {
    g.wait = 1.7;
    to(GUARD.idle, a.gIdle, true);
  }
}
