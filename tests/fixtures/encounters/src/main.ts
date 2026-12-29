// The game: `begin:<mode>` starts one of the encounters, and
// `play:fight` plays it as a player would. The invariants are what no
// encounter may do, however it is played: stand still for good, or put an
// enemy in a wall or in the hero's sight.
import { bool, defineResource, defineSystem, f32, og, str, u32, type PlayAnswer, type World } from "@origingame/engine";
import { aim, controls, Dress, Foe, Hero, Minds, must, walk, WALL } from "./kit.ts";
import { isMode, Navs, prepare, start, type Mode } from "./modes.ts";
import { Item } from "./schema/items.ts";

const Run = defineResource("Run", { mode: str(16, ""), mark: f32(0), still: u32(0), ended: bool(false), won: bool(false), returns: u32(0) });
/** Nothing coming, falling, counting or moving for this long is a dead end. */
const DEAD_END = 3600;

function begin(world: World, mode: Mode): void {
  if (must(world.resource(Run)).mode !== "") return;
  must(world.resource(Run)).mode = mode;
  start(world, mode);
}

const Watch = defineSystem("Watch", {
  queries: { foes: { write: [Foe], all: [og.Transform] } }, reads: [og.Encounter, og.EncounterPacing, og.Goal, og.EncounterEnded, og.Respawned, og.Transform, og.Health], writes: [Run], after: ["og.encounter"],
}, (q, _time, world) => {
  const run = must(world.resource(Run));
  if (run.mode === "") return;
  const hero = must(world.get(world.find("hero")!, og.Transform)).position;
  for (const a of q.archetypes()) {
    const fresh = a.column(Foe).new, p = a.column(og.Transform).position;
    for (let i = 0; i < a.count; i++) {
      if (!fresh[i]) continue;
      fresh[i] = 0;
      const at = { x: p[3 * i]!, y: 1, z: p[3 * i + 2]! }, eye = { x: hero.x, y: 1.6, z: hero.z };
      const inWall = must(og.physics.overlap(world, { shape: { shape: "sphere", radius: 0.35 }, position: at, filter: { mask: WALL } })).length > 0;
      const far = Math.hypot(at.x - eye.x, at.z - eye.z);
      const seen = far < 18 && must(og.physics.castRay(world, { origin: eye, direction: { x: at.x - eye.x, y: at.y - eye.y, z: at.z - eye.z }, maxDistance: far, filter: { mask: WALL } })) === null;
      og.assert.always(!inWall && !seen && far > 5, "an enemy comes from a place to stand, out of sight", { at, hero, far, inWall, seen });
    }
    a.release();
  }
  for (const end of world.events(og.EncounterEnded)) Object.assign(run, { ended: true, won: end.won });
  run.returns += world.events(og.Respawned).length;
  const v = og.encounter.view(world, world.find("encounter")!)!;
  const cart = world.find("cart");
  const mark = Math.fround(v.wave * 1e3 + v.fallen + v.alive * 7 + v.goals.reduce((a, g) => a + g.count, 0) + run.returns + Math.round(cart === null ? 0 : must(world.get(cart, og.Transform)).position.x));
  Object.assign(run, mark === run.mark || run.ended ? { still: run.ended ? 0 : run.still + 1 } : { mark, still: 0 });
  og.assert.always(run.still < DEAD_END, "the encounter goes on", { mode: run.mode, held: v.held });
  if (run.ended) og.assert.reachable(run.won ? "an encounter is won" : "an encounter is lost");
});

/** Plays the mode that runs: shoots what it can hit, and goes where the goal is, or back from what is on it. */
function fight(world: World): PlayAnswer {
  const run = must(world.resource(Run));
  const hero = world.find("hero"), e = world.find("encounter");
  if (hero === null || e === null || run.ended) return { actions: {}, done: run.ended, failed: "" };
  const at = must(world.get(hero, og.Transform)).position;
  const foe = aim(world, at);
  const nav = must(world.get(e, og.EncounterSpawns)).nav;
  const foes = must(og.play.entitiesWith(world, "Foe"));
  let to = { x: 0, y: 0, z: 0 };
  if (run.mode === "escort") to = must(world.get(world.find("cart")!, og.Transform)).position;
  else if (run.mode === "crypt") {
    const next = must(og.play.entitiesWith(world, "og.Goal")).map((g) => must(world.get(g, og.Goal))).find((g) => g.state === "active")?.kind;
    const loot = world.find("loot");
    if (next === "collect" && loot !== null) to = must(world.get(loot, og.Transform)).position;
    else if (next === "reach") to = must(og.table.get(world, must(og.table.row(world, "base/crypt", "stair")), og.Spot)).position;
    else if (foe !== null || foes.length === 0) to = at;
    else to = must(world.get(foes[0]!, og.Transform)).position;
  }
  const step = walk(world, nav, at, to, run.mode === "crypt" ? 0.3 : 1.5);
  return { actions: { fire: foe !== null, ...(step ? { move: step } : {}) }, done: false, failed: "" };
}

export default og.game({
  tick: 60,
  seed: 1,
  resources: [Run, Navs],
  hooks: [Dress],
  systems: [...og.systems.combat, ...og.systems.inventory, ...og.systems.encounter, Hero, Minds, Watch],
  start(world) {
    controls(world);
    prepare(world);
    for (const table of ["base/yard", "base/crypt"]) must(og.table.load(world, table, og.Spot));
    must(og.table.load(world, "base/items", Item));
    must(og.story.load(world, "base/quest"));
    must(og.i18n.load(world, "base/strings/en"));
    must(world.saveCheckpoint("title"));
  },
  commands: {
    begin: (world, [mode]) => { if (isMode(mode)) begin(world, mode); else throw new Error("begin takes yard, crypt or escort"); },
  },
  play: { fight },
  explore: { actions: ["move", "fire"], ignore: ["Run.still", "Run.mark"] },
  facts(world) {
    const r = must(world.resource(Run));
    const e = world.find("encounter"), v = e === null ? null : og.encounter.view(world, e)!, hero = world.find("hero");
    return {
      mode: r.mode, ended: r.ended, won: r.won, over: r.ended ? 1 : 0, victory: r.won ? 1 : 0, returns: r.returns, still: r.still,
      quest: og.story.quest(world, "crypt")?.status ?? "",
      wave: v?.wave ?? 0, alive: v?.alive ?? 0, fallen: v?.fallen ?? 0, stress: v?.stress ?? 0, pace: v?.pace ?? 0, held: v?.held ?? "",
      goal: v?.goals.reduce((a, g) => a + g.progress, 0) ?? 0, moved: e === null ? 0 : must(world.get(e, og.Encounter)).moved,
      health: hero === null ? 0 : must(world.get(hero, og.Health)).value,
    };
  },
});
