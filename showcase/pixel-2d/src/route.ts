// The attract route: with no player, the hero plays the level by itself,
// the same way every run (it reads only the world). It runs right, jumps
// where the level asks, cuts down the slimes in its way and fights the
// guardian between its slams. The screens in project.ts and the tests
// follow it.
import { og } from "@origingame/engine";
import type { Entity, World } from "@origingame/engine";
import { Slime } from "./foes.ts";
import { GUARD, GuardianState, HeroState, PLACE, Run, must, position } from "./world.ts";

/** Where the route jumps, running right: the mound, a hop over the bridge, the ruins' step and ledge, the column, out of the dip. */
const JUMPS = [21.4, 38.2, 63.6, 70.4, 81.2, 95.2];
/** How far past a jump point the jump is held (a full jump). */
const HOLD = 2.2;

export function route(world: World, hero: Entity, _dt: number): { run: number; jump: boolean; attack: boolean } {
  const h = must(world.resource(HeroState));
  const p = position(world, hero);
  const pc = must(world.get(hero, og.PlatformerController));
  const ready = h.attack < 0;

  // A slime ahead in reach: stand and strike.
  const run = must(world.resource(Run));
  for (let i = 0; i < run.slimes; i++) {
    const s = world.find(`slime-${i}`);
    if (s === null) continue;
    const st = must(world.get(s, Slime));
    if (st.dead >= 0) continue;
    const sp = position(world, s);
    const dx = sp.x - p.x;
    if (dx > 0.3 && dx < 2.3 && Math.abs(sp.y - p.y) < 1.5) return { run: 0, jump: false, attack: ready };
  }

  // The guardian: in close to strike while it recovers, back out of reach before it slams.
  const g = must(world.resource(GuardianState));
  const guardian = world.find("guardian");
  if (guardian !== null && g.state !== GUARD.dormant && g.state !== GUARD.broken) {
    const gx = position(world, guardian).x;
    const safe = g.state === GUARD.slam ? g.t > 0.85 : g.wait > 0.75;
    const target = safe ? gx - 2.9 : gx - 7.2;
    const d = target - p.x;
    if (Math.abs(d) > 0.3) return { run: Math.sign(d), jump: false, attack: false };
    return { run: 0, jump: false, attack: safe && ready };
  }
  if (g.state === GUARD.broken) return { run: 0, jump: false, attack: false };

  // The rockfall across the path: stand at its face and strike until the way is clear.
  if (!run.rubbleCleared && p.x > PLACE.rubble - 2.8 && p.x < PLACE.rubble) return { run: 0, jump: false, attack: ready };

  const jump = JUMPS.some((x) => p.x >= x && p.x < x + HOLD) && (pc.grounded || pc.velocity.y > 0);
  return { run: 1, jump, attack: false };
}
