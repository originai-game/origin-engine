// The night's work: out to the wreck, three men off the water, home between the
// harbour lights before the cold, the sea or the rocks take anyone.
import { defineSystem, og, vec3, type World } from "@origingame/engine";
import { MOUTH } from "../lib/coast.ts";
import { MASS } from "../lib/hull.ts";
import { BOAT, Boat, Slam } from "./boat.ts";
import { Mission, Survivor } from "./mission-state.ts";
import { must } from "./must.ts";
import { PEOPLE, survivorName } from "./people.ts";
import { LIGHTNING } from "./sea.ts";
import { screens } from "./ui.tsx";
import { WRECK_AT } from "./wreck.ts";

export const MISSION_TUNING = {
  /** How long the men last in the water (s). */
  cold: 240,
  /** Within this of the wreck the search begins (m), and lightning behind her shows where she lies. */
  near: 190,
  shows: 80,
  /** A blow slower than this does nothing; each m/s over it costs this much hull, less from what weighs less than she does. */
  blow: { from: 1.2, costs: 9 },
  /** Falling on the bow: the same. */
  slam: { from: 9, costs: 1.2 },
  capsized: 5,
} as const;

export function startMission(world: World): void {
  must(world.resource(Mission)).cold = MISSION_TUNING.cold;
}

function cue(world: World, id: string, volume: number): void {
  must(og.audio.playFeedback(world, must(og.load.sound(world, `base/sounds/${id}`)), { volume }));
}

/** Strikes behind the wreck as the boat sees her; Work lets the storm have its lightning back at the first. */
function showWreck(world: World, from: { x: number; z: number }): void {
  const x = WRECK_AT.x - from.x, z = WRECK_AT.z - from.z, d = Math.hypot(x, z) || 1;
  Object.assign(must(world.resource(og.WeatherState)), { lightningCenter: { x: WRECK_AT.x + (x / d) * 450, y: 0, z: WRECK_AT.z + (z / d) * 450 }, lightningRadius: 60 });
  must(world.resource(og.Weather)).lightning = 600;
}

export const Work = defineSystem(
  "Work",
  {
    reads: [Boat, Slam, og.CollisionStarted, og.LightningStrike, og.Transform, og.Velocity, og.RigidBody],
    writes: [Mission, Survivor, og.Weather, og.WeatherState, og.Audio, og.AudioSource, og.AudioSnapshot, og.PointerLock],
    after: ["Helm", "People"], state: "session", value: "playing",
  },
  (_q, time, world) => {
    if (time.dt === 0) return;
    const m = must(world.resource(Mission));
    if (m.phase === "over") return;
    const say = (line: string, seconds = 7) => {
      m.radio = line;
      m.radioUntil = m.clock + seconds;
      cue(world, "radio", 0.5);
    };
    const end = (ending: string) => {
      m.phase = "over";
      m.ending = ending;
      m.radio = "";
      screens.go(world, ending === "home" ? "won" : "lost");
    };
    if (m.clock === 0) say("start", 9);
    m.clock += time.dt;
    if (m.radio && m.clock > m.radioUntil) m.radio = "";
    if (world.events(og.LightningStrike).length) {
      must(world.resource(og.Weather)).lightning = LIGHTNING.rate;
      Object.assign(must(world.resource(og.WeatherState)), { lightningCenter: LIGHTNING.center, lightningRadius: LIGHTNING.radius });
    }

    const boat = world.find(BOAT)!;
    const t = must(world.get(boat, og.Transform));
    const v = must(world.get(boat, og.Velocity)).linear;
    const way = Math.hypot(v.x, v.z);

    // What the sea and the rocks do to her.
    for (const hit of world.events(og.CollisionStarted)) {
      if (hit.a !== boat && hit.b !== boat) continue;
      const speed = Math.abs(vec3.dot(hit.relativeVelocity, hit.normal));
      if (speed <= MISSION_TUNING.blow.from) continue;
      const other = world.get(hit.a === boat ? hit.b : hit.a, og.RigidBody);
      const weight = other.ok && other.value.kind === "dynamic" ? Math.min(1, other.value.mass / MASS) : 1;
      if (weight < 0.007) continue;
      m.hull -= (speed - MISSION_TUNING.blow.from) * MISSION_TUNING.blow.costs * weight;
      must(og.camera.shake(world, Math.min(1, speed * 0.15) * weight));
      cue(world, "strike", Math.min(1, speed * 0.15) * Math.sqrt(weight));
    }
    for (const slam of world.events(Slam)) m.hull -= Math.max(0, slam.speed - MISSION_TUNING.slam.from) * MISSION_TUNING.slam.costs;
    m.hull = Math.max(0, m.hull);
    m.over = vec3.applyQuaternion({ x: 0, y: 1, z: 0 }, t.quaternion).y < 0.25 ? m.over + time.dt : 0;
    if (m.hull <= 0) return end("holed");
    if (m.over > MISSION_TUNING.capsized) return end("capsized");

    const off = Math.hypot(WRECK_AT.x - t.position.x, WRECK_AT.z - t.position.z);
    if (m.phase === "out" && off < MISSION_TUNING.near) {
      m.phase = "rescue";
      say("near", 8);
      showWreck(world, t.position);
    }
    if (m.phase === "rescue" && !m.shown && off < MISSION_TUNING.shows) {
      m.shown = true;
      showWreck(world, t.position);
    }

    if (m.unlashed && !m.warned) {
      m.warned = true;
      say("container", 5);
      cue(world, "strike", 0.8);
    }

    if (m.phase !== "home") {
      m.cold -= time.dt;
      if (m.cold <= 0) return end("cold");
    }
    // The haul: she must lie close with little way on; it slips back when she does not.
    let haul = 0, aboard = 0;
    m.tooFast = false;
    let taken = false;
    for (let i = 0; i < PEOPLE.adrift.length; i++) {
      const e = world.find(survivorName(i))!;
      const s = must(world.get(e, Survivor));
      if (s.state > 0) {
        aboard += 1;
        continue;
      }
      const p = must(world.get(e, og.Transform)).position;
      const close = !taken && Math.hypot(p.x - t.position.x, p.z - t.position.z) < PEOPLE.reach;
      if (close && way > PEOPLE.way) m.tooFast = true;
      const held = close && way <= PEOPLE.way;
      if (held) taken = true;
      const next = Math.max(0, Math.min(1, s.haul + (held ? time.dt / PEOPLE.haul : -time.dt / 5)));
      if (next !== s.haul) must(world.set(e, Survivor, { haul: next }));
      haul = Math.max(haul, next);
    }
    m.haul = haul;
    if (aboard > m.aboard) {
      m.aboard = aboard;
      cue(world, "aboard", 0.7);
      if (aboard === PEOPLE.adrift.length) {
        m.phase = "home";
        m.founders = true;
        m.haul = 0;
        say("all", 9);
        showWreck(world, t.position);
      } else say(aboard === 1 ? "one" : "two", 5);
    }

    if (m.phase === "home" && t.position.z < MOUTH.z - 4 && Math.abs(t.position.x - MOUTH.x) < MOUTH.half) end("home");
  },
);

export function missionFacts(world: World) {
  const m = must(world.resource(Mission));
  return { unlashed: m.unlashed, phase: m.phase, aboard: m.aboard, hull: m.hull, cold: m.cold, ending: m.ending };
}
