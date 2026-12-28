// The scene beyond the Ash Gate streams in behind the duel and is let go when
// the knight falls (og.scene). After the revenant falls, the duel's time goes
// to the leaderboard and the warden's achievements unlock (og.platform), and
// the gate waits on its scene behind a loading stage (og.loading). Once it is
// in and the finisher's slow motion is over, the knight raises his sword
// (og.anim), the gate's glow swells (og.tween), and walking into the gate's
// threshold (a physics sensor) puts that scene in place.
import { defineResource, defineSystem, f32, og, u32, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { LAYER_BODIES } from "./courtyard.ts";
import { Shots } from "./camera.ts";
import { Arena } from "./duel.ts";
import { HERO_TUNING } from "./hero.ts";
import { Intro } from "./intro.ts";
import { must } from "./must.ts";
import { screens } from "./screens.ts";

/** 0 fighting, 1 the gate loading, 2 the gate open, 3 through it. */
export const Victory = defineResource("Victory", {
  stage: u32(0),
  duelTicks: u32(0),
  submitted: u32(0),
  answered: u32(0),
  achievements: u32(0),
  gateLoaded: f32(0),
  gateLift: f32(0),
  cheerTime: f32(0),
  streaming: u32(0),
});

const BOARD = "duel-time";
const CHEER_SECONDS = 2.5;

export function startVictory(world: World): void {
  const sill = must(world.spawn({ name: "gate-threshold", position: { x: 0, y: 1, z: -10.3 } }));
  must(world.insert(sill, og.RigidBody, { kind: "fixed" }));
  must(world.insert(sill, og.Collider, { shape: "box", size: { x: 3, y: 2, z: 1.2 }, sensor: true, enabled: false, mask: LAYER_BODIES }));
}

/** The best duel in ticks on this device (0 for none): shown, never simulated with. */
export function bestTicks(world: World): number {
  return Math.round(og.platform.best(world, BOARD, { lowerIsBetter: true }).best);
}

export const VictoryLap = defineSystem(
  "VictoryLap",
  {
    reads: [Arena, Shots, Intro, og.SensorEntered, og.Contact, og.PlatformAnswered, og.SceneChanged, og.Health],
    writes: [Victory, og.AudioSource, og.AudioSnapshot, og.PointerLock, og.CharacterController, og.Collider, og.AnimationGraph, og.PointLight, og.Transform],
    after: ["Duel", "Cinematography"],
    state: "session",
    value: "playing",
  },
  (_q, time, world) => {
    const v = must(world.resource(Victory));
    const arena = must(world.resource(Arena));
    const k = world.find("knight")!;
    if (!arena.victory) {
      if (!arena.defeat && must(world.resource(Intro)).done) v.duelTicks += 1;
      if (arena.defeat && v.streaming !== 0) {
        must(og.scene.release(world, "gate"));
        v.streaming = 0;
      } else if (!arena.defeat && v.streaming === 0) {
        must(og.scene.preload(world, "gate"));
        v.streaming = 1;
      }
      return;
    }
    for (const a of world.events(og.PlatformAnswered)) {
      v.answered += 1;
      if (a.ok) og.assert.reachable("the platform takes the duel's record");
    }
    if (v.stage === 0) {
      v.stage = 1;
      const seconds = Number((v.duelTicks / 60).toFixed(2));
      must(og.platform.leaderboardSubmit(world, { board: BOARD, score: seconds, order: "asc" }));
      og.platform.submitBest(world, BOARD, v.duelTicks, { lowerIsBetter: true });
      must(og.platform.achievementUnlock(world, "warden-slain"));
      v.achievements += 1;
      if (must(world.get(k, og.Health)).value >= HERO_TUNING.health) {
        must(og.platform.achievementUnlock(world, "untouched"));
        v.achievements += 1;
      }
      must(og.platform.telemetry(world, "duel_won", { seconds, flasks: 0 }));
      v.submitted += 1;
    }
    if (v.stage === 1) {
      const p = must(og.scene.progress(world, "gate"));
      v.gateLoaded = p.fraction;
      must(og.loading.stage(world, { id: "gate", fraction: p.fraction, label: "The Ash Gate" }));
      // The gate opens once it is loaded and the finisher's slow motion is over.
      if (p.ready && must(world.resource(Shots)).finisherTicks === 0) {
        must(og.loading.done(world));
        v.stage = 2;
        must(world.set(world.find("gate-threshold")!, og.Collider, { enabled: true }));
        const blocker = world.find("gate-portcullis-blocker");
        if (blocker !== null) must(world.set(blocker, og.Collider, { enabled: false }));
        sound(world, "hit-armor", 0.75);
        must(og.tween.to(world, { entity: world.find("ash-gate-glow")!, component: og.PointLight, field: "intensity", from: 18, to: 60, duration: 1.2, ease: "power1.inOut", repeat: -1, yoyo: true }));
      }
    }
    if (v.stage >= 2 && v.cheerTime < CHEER_SECONDS) {
      v.cheerTime = Math.min(CHEER_SECONDS, v.cheerTime + time.scaledDt);
      const cheer = Math.min(1, v.cheerTime / 0.4, (CHEER_SECONDS - v.cheerTime) / 0.5);
      must(og.anim.setParams(world, k, { cheer }));
      if (cheer === 1) og.assert.reachable("the knight cheers");
    }
    if (v.stage >= 2 && v.gateLift < 1) {
      v.gateLift = Math.min(1, v.gateLift + time.scaledDt / 1.8);
      const t = v.gateLift;
      const eased = t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
      const portcullis = world.find("gate-portcullis");
      if (portcullis !== null) must(world.set(portcullis, og.Transform, { position: { x: 0, y: eased * 3.6, z: -12.1 } }));
    }
    if (v.stage === 2) {
      const through = world.events(og.SensorEntered).some((s) => s.sensor === world.find("gate-threshold") && s.other === k);
      if (through) {
        og.assert.always(must(og.physics.sensorContents(world, world.find("gate-threshold")!)).includes(k), "the knight is in the threshold he entered");
        must(og.scene.change(world, "gate"));
        v.stage = 3;
      }
    }
    for (const _ of world.events(og.SceneChanged)) {
      og.assert.reachable("the knight passes the Ash Gate");
      screens.go(world, "reckoning");
      // His stride ends with play.
      must(world.set(k, og.CharacterController, { move: { x: 0, y: 0, z: 0 } }));
    }
    og.assert.always(time.tick >= v.duelTicks, "the duel's time never runs ahead of the world's");
  },
);

export function victoryFacts(world: World) {
  const v = must(world.resource(Victory));
  return { victoryStage: v.stage, duelTicks: v.duelTicks, bestTicks: bestTicks(world), achievements: v.achievements, platformAnswers: v.answered, scene: og.scene.current(world) ?? "" };
}
