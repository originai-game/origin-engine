// The night as a good captain plays it, for the script step `play:night`, or
// `play:night:<seconds>` for a part of it, which another goes on from: he
// meets the host at the wall's foot until it is breached, goes back through
// the breach, and stands before the bell. He faces the thick of them, lets
// them lean on his shield and gives it back, spends the city's answers as
// they are ready, and gets out from under the Bellbreaker's blows.
import { math, og, type PlayFn, type World } from "@origingame/engine";
import { Act, Captain_ } from "./captain.ts";
import { Raider } from "./horde.ts";
import { must } from "./must.ts";
import { Rampart, WEAK } from "./walls.ts";
import { Act as Giant, Warlord } from "./warlord.ts";
import { Siege, Stage } from "./waves.ts";

const FIELD = { x: 9, z: -9 }, YARD = { x: -4, z: 15 };
interface Foe { dx: number; dz: number; d: number }

const wrap = (a: number) => math.atan2(math.sin(a), math.cos(a));
/** How many of `foes` lie between `from` and `to` metres off, within a cone about `heading`. */
const ahead = (foes: Foe[], heading: number, from: number, to: number, cone = 0.5) =>
  foes.filter((f) => f.d > from && f.d < to && (f.dx * math.sin(heading) + f.dz * math.cos(heading)) / (f.d || 1) > cone).length;

/** Where he makes for from (x, z): the field while the wall stands, then the yard by the nearest way in. */
function post(world: World, x: number, z: number): { x: number; z: number; on: boolean } {
  const wall = must(world.resource(Rampart));
  const ways = [...(wall.gateDown ? [0] : []), ...WEAK.filter((_, i) => (wall.open & (1 << i)) !== 0).map((b) => b.x)];
  if (ways.length === 0) return { ...(z < 0 ? FIELD : YARD), on: false };
  if (z > 5) return { ...YARD, on: false };
  const way = ways.sort((a, b) => Math.abs(a - x) - Math.abs(b - x))[0]!;
  return Math.abs(x - way) > 1.2 ? { x: way, z: -9, on: true } : { x: way, z: 8, on: true };
}

const night: PlayFn = (world, ticks, args) => {
  const { stage } = must(world.resource(Siege));
  if (stage >= Stage.Held || (args[0] !== undefined && ticks >= Number(args[0]) * 60)) return { actions: {}, done: true };
  const k = world.find("captain")!;
  const p = must(world.get(k, og.Transform)).position, c = must(world.get(k, Captain_)), hp = must(world.get(k, og.Health)).value;
  const view = must(world.get(k, og.OrbitCamera)).azimuth + Math.PI;
  const foes: Foe[] = [];
  for (const e of must(og.play.entitiesWith(world, "Raider"))) {
    if (must(world.get(e, Raider)).hp <= 0) continue;
    const q = must(world.get(e, og.Transform)).position, dx = q.x - p.x, dz = q.z - p.z, d = math.sqrt(dx * dx + dz * dz);
    if (d < 45) foes.push({ dx, dz, d });
  }
  const close = foes.filter((f) => f.d < 3.4).length;

  // The thick of them is where he looks, the giant when he is near.
  let face = view, most = -1;
  for (let i = 0; i < 16; i++) {
    const h = (i / 8) * Math.PI, n = 3 * ahead(foes, h, 0, 4) + ahead(foes, h, 0, 16) + (math.cos(h - view) > 0.7 ? 1.5 : 0);
    if (n > most) { most = n; face = h; }
  }
  const g = must(world.get(world.find("warlord")!, Warlord)), gp = must(world.get(world.find("warlord")!, og.Transform)).position;
  const gx = gp.x - p.x, gz = gp.z - p.z, far = g.came > 0 && g.fell === 0 ? math.sqrt(gx * gx + gz * gz) : 1e3;
  if (far < 12) face = math.atan2(gx, gz);

  const goal = post(world, p.x, p.z);
  let mx = goal.x - p.x, mz = goal.z - p.z, flee = false;
  const age = world.tick - g.since;
  if (g.act === Giant.Slam && age < 92 && far < 9.5) { flee = age > 25; [mx, mz] = [-gx, -gz]; }
  else if ((g.act === Giant.Wind || g.act === Giant.Charge) && far < 24) {
    // Aside of his path, whichever side he is on already.
    const side = gx * math.cos(g.heading) - gz * math.sin(g.heading) > 0 ? -1 : 1;
    flee = g.act === Giant.Charge && far < 14;
    [mx, mz] = [math.cos(g.heading) * side, -math.sin(g.heading) * side];
  } else if (!goal.on) {
    // Surrounded, he gives way from the most of them; hurt, he does so sooner.
    const crowd = foes.filter((f) => f.d < 6);
    if (crowd.length > (hp < 160 ? 4 : 12)) {
      const s = crowd.reduce((a, f) => ({ x: a.x - f.dx / (f.d + 0.5), z: a.z - f.dz / (f.d + 0.5) }), { x: mx * 0.25, z: mz * 0.25 });
      [mx, mz] = [s.x, s.z];
      flee = hp < 130 && crowd.length > 7;
    } else if (mx * mx + mz * mz < 6) [mx, mz] = [0, 0];
  }
  const size = math.sqrt(mx * mx + mz * mz), way = math.atan2(mx, mz) - view;
  const actions: Record<string, boolean | { x: number; y: number }> = {
    "rig.look": { x: Math.max(-1, Math.min(1, -wrap(face - view) * 1.6)), y: 0 },
    ...(size > 0.3 ? { "rig.move": { x: -math.sin(way), y: math.cos(way) } } : {}),
  };

  const press = ticks % 10 < 3;
  const ready = (name: string) => press && must(world.get(world.find(`captain/${name}`)!, og.Ability)).charges > 0;
  const on = math.cos(face - view) > 0.9;
  if (flee && ready("dash")) actions.dash = true;
  else if (flee) return { actions };
  else if (ready("tolls") && (hp < 200 || (far < 60 && world.tick - g.came > 300))) actions.tolls = true;
  else if (goal.on) { if (close > 2 && ready("dash")) actions.dash = true; }
  else if (c.act === Act.Set) {
    // He stands it until the weight is worth giving back, or the shield is nearly through.
    const stood = world.tick - c.since;
    actions.shield = c.shield > 28 && c.weight < 15 && stood < (c.weight >= 4 ? 130 : 100);
  } else if (ready("standard") && p.z > 0 && close > 3) actions.standard = true;
  else if (on && ready("pitch") && ahead(foes, view, 4, 15, 0.8) > 7) actions.pitch = true;
  else if (on && ready("barrage") && (far < 40 || ahead(foes, view, 9, 40, 0.8) > 11)) actions.barrage = true;
  else if (on && ready("volley") && (far < 40 || ahead(foes, view, 7, 40, 0.8) > 8)) actions.volley = true;
  else if (c.shield > 45 && ahead(foes, view, 0, 4) > 3) actions.shield = true;
  else if (g.act === Giant.Sweep && far < 7 && c.shield > 55) actions.shield = true;
  else if (close > 0 || far < 3.8) actions.shield = ticks % 16 < 3;
  return { actions };
};

export const plays = { night };
