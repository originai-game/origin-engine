// Ashfall Keep: the knight against the courtyard's revenants. The world is
// built once at start; the systems play while the shell shows the game.
import { og, type World } from "@origingame/engine";
import { buildCourtyard } from "./courtyard.ts";
import { Impact, buildImpacts } from "./impact.ts";
import { Knight, bleedStacks, buildKnight } from "./knight.ts";
import { Revenants, buildRevenants } from "./revenants.ts";
import { Fight, Revenant } from "./state.ts";
import { Rubble, Yard, buildYard, drill, yardFacts } from "./yard.ts";
import { must } from "./util.ts";

export const gameResources = [Fight];
export const gameSystems = [...og.systems.combat, ...og.systems.abilities, ...og.systems.interact, Knight, Revenants, Impact, Yard, Rubble, ...og.systems.cameras];

/** `duel`: the knight fights on his own, for the screens and as an attract demo. */
export const gameCommands = {
  duel: (world: World) => {
    must(world.resource(Fight)).autopilot = true;
  },
  drill,
};

export function buildGame(world: World): void {
  buildCourtyard(world);
  buildImpacts(world);
  buildKnight(world);
  buildRevenants(world);
  buildYard(world);
}

/** What the playtests read (`state:<name>`). */
export function facts(world: World) {
  const f = must(world.resource(Fight));
  const knight = world.find("knight")!;
  let standing = 0;
  let hunting = 0;
  for (let i = 0; ; i++) {
    const e = world.find(`revenant-${i}`);
    if (e === null) break;
    const r = must(world.get(e, Revenant));
    if (!r.dead) standing += 1;
    if (!r.dead && must(world.get(e, og.NavAgent)).status !== 0) hunting += 1;
  }
  return {
    swings: f.swings,
    hits: f.hits,
    heavyHits: f.heavyHits,
    kills: f.kills,
    standing,
    hunting,
    propHits: f.propHits,
    playerHits: f.playerHits,
    health: must(world.get(knight, og.Health)).value,
    dodges: f.dodges,
    roars: f.roars,
    strikes: f.strikes,
    reached: f.reached,
    settled: f.settled,
    restHeight: f.restHeight,
    steps: f.steps,
    hitStops: f.hitStops,
    firstHit: f.firstHit,
    firstHeavy: f.firstHeavy,
    firstKill: f.firstKill,
    firstStruck: f.firstStruck,
    firstDodge: f.firstDodge,
    seq: f.seq,
    starts: f.starts,
    refused: f.refused,
    spent: f.spent,
    shrugged: f.shrugged,
    dups: f.dups,
    markers: f.markers,
    dominantSteps: f.dominantSteps,
    chunks: f.chunks,
    used: f.used,
    rollCharges: must(world.get(world.find("roll")!, og.Ability)).charges,
    stamina: og.abilities.statValue(world, world.find("stamina"), 0),
    bleed: bleedStacks(world),
    ...yardFacts(world),
  };
}
