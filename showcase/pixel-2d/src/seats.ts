// Who plays. Seat 0's runner stands at the level's spawn point; the world
// asks for lockstep with two seats, so in a room of two peers (og.Lockstep
// running) seat 1's runner joins beside it on the tick lockstep starts, on
// both peers at once. Each seat's og.PlayerInput carries what its peer
// submitted (src/input.ts).
import { og, defineSystem, type World } from "@origingame/engine";
import { levelObjects } from "./level.ts";
import { equipRunner } from "./pickups.ts";
import { Runner, runnerOf, spawnRunner } from "./runner.ts";
import { Made } from "./restart.ts";
import { Kept, must } from "./state.ts";

const SEATS = 2;

export function startSeats(world: World): void {
  const lock = must(world.resource(og.Lockstep));
  lock.enabled = true;
  lock.players = SEATS;
  for (let player = 0; player < SEATS; player++) must(world.insert(must(world.spawn({ name: `seat-${player}` })), og.PlayerInput, { player }));
  const spawn = levelObjects(world, "spawn")[0];
  if (!spawn) throw new Error("the level has no spawn point");
  equipRunner(world, spawnRunner(world, 0, spawn.x, spawn.y));
}

/** The second runner joins when lockstep starts. */
export const JoinSeats = defineSystem(
  "JoinSeats",
  {
    reads: [og.Lockstep, og.ArtPixels],
    writes: [og.Transform],
    // What a runner is made of (src/runner.ts spawnRunner, src/pickups.ts equipRunner).
    access: {
      write: [
        Runner, Kept, Made, og.Parent, og.Sprite, og.Flipbook, og.AnimationGraph, og.Collider, og.PlatformerController, og.Health, og.Hurt,
        og.HurtVolume, og.HitVolume, og.Light2D, og.Ability, og.Container, og.Collector, og.Interactor,
      ],
    },
  },
  (_q, _t, world) => {
    if (!must(world.resource(og.Lockstep)).running) return;
    for (let seat = 1; seat < SEATS; seat++) {
      if (runnerOf(world, seat) !== null) continue;
      const first = runnerOf(world, 0);
      const at = first === null ? { x: 6, y: 5 } : must(world.get(first, og.Transform)).position;
      equipRunner(world, spawnRunner(world, seat, at.x - 1.2 * seat, at.y));
      og.assert.reachable("a second runner joins in lockstep");
    }
  },
);
