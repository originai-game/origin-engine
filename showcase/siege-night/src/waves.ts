// The assault: the host waits in its camp until the captain takes the field,
// then comes on in companies, heavies among them, faster as the wave goes on.
// The night is held when the Bellbreaker falls, lost when the captain does or
// the bell is broken.
import { defineResource, defineSystem, math, og, u32, type World } from "@origingame/engine";
import { PASS, pass } from "../lib/ground.ts";
import { Horde, Raider, march, spawnRaider, startHorde } from "./horde.ts";
import { Muster } from "./muster.ts";
import { must } from "./must.ts";
import { NewNight } from "./session.ts";
import { Rampart } from "./walls.ts";
import { HELD_AFTER, Warlord } from "./warlord.ts";

/** Those who stand in the camp at the start, and all who come. */
const CAMP = 150;
export const WAVE = { total: 480, atOnce: 260 } as const;
const COMPANY = 14;
/** The heading of one who looks down the pass at the gate. */
const FACING = 1.0122;

export const enum Stage { Camp, Assault, Held, Lost }
export const Siege = defineResource("Siege", { stage: u32(Stage.Camp), since: u32(0), next: u32(0) });

const chance = (seed: number, salt: number) => { const v = math.sin(seed * 12.9898 + salt * 78.233) * 43758.5453; return v - Math.floor(v); };
/** One in nine is a heavy. */
const kindOf = (seed: number) => (seed % 9 === 4 ? 1 : 0);

export function startWaves(world: World): void {
  startHorde(world);
  for (let i = 0; i < CAMP; i++) {
    const row = Math.floor(i / 25), col = (i % 25) - 12;
    const p = pass(40 + row * 3.1 + chance(i, 2) * 1.6 + Math.abs(col) * 0.3, col * 1.6 + (chance(i, 1) - 0.5) * 1.1);
    spawnRaider(world, kindOf(i), p.x, p.z, FACING, i, true);
  }
}

export const Waves = defineSystem(
  "Waves",
  { reads: [og.Health, og.Input, og.Time, Warlord, Muster], writes: [NewNight, Siege, Horde, Rampart, Raider, og.Transform, og.Model, og.CrowdAnimation, og.NavAgent, og.Crowd, og.Vfx, og.PointLight, og.Parent, og.Mesh], after: ["HordeMind"], state: "session", value: "playing" },
  (_q, time, world) => {
    const siege = must(world.resource(Siege));
    const horde = must(world.resource(Horde));
    const tick = time.tick;
    if (siege.stage === Stage.Camp) {
      Object.assign(siege, { stage: Stage.Assault, since: tick, next: tick + 240 });
      march(world);
      og.assert.reachable("the assault begins");
      return;
    }
    if (siege.stage >= Stage.Held && og.input.isActionJustPressed(world, "retry")) world.emit(NewNight, { to: "playing" });
    if (siege.stage !== Stage.Assault || time.scaledDt === 0) return;
    const { fell } = must(world.get(world.find("warlord")!, Warlord));
    if (fell === 0 && horde.spawned < WAVE.total && tick >= siege.next && horde.alive + COMPANY <= WAVE.atOnce) {
      const lane = (chance(horde.spawned, 3) - 0.5) * 30;
      for (let i = 0; i < COMPANY && horde.spawned < WAVE.total; i++) {
        const s = horde.spawned;
        const p = pass(PASS.end - 16 + Math.floor(i / 7) * 2.2 + chance(s, 4), Math.max(-20, Math.min(20, lane + ((i % 7) - 3) * 1.5)));
        spawnRaider(world, kindOf(s), p.x, p.z, FACING, s, false);
      }
      siege.next = tick + 105;
    }
    const k = world.find("captain")!;
    const end = (stage: Stage) => Object.assign(siege, { stage, since: tick });
    if (must(world.get(k, og.Health)).dead || horde.bell <= 0) {
      end(Stage.Lost);
      og.assert.reachable("the night is lost");
    } else if (fell > 0 && tick - fell > HELD_AFTER) {
      end(Stage.Held);
      og.assert.reachable("the night is held");
    }
  },
);

export function waveFacts(world: World) {
  const s = must(world.resource(Siege));
  return { stage: s.stage, waveTotal: WAVE.total };
}
