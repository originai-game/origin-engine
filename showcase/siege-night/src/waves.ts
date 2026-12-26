// The assault: the host waits in its camp until the captain takes the field,
// then comes on in companies, heavies among them, faster as the wave goes on.
// The night is held when the last of them falls, lost when the captain does
// or the bell is broken.
import { defineResource, defineSystem, math, og, u32, type World } from "@origingame/engine";
import { Horde, Raider, march, spawnRaider } from "./horde.ts";
import { must } from "./must.ts";
import { Rampart } from "./walls.ts";

/** Those who stand in the camp at the start, and all who come. */
const CAMP = 150;
export const WAVE = { total: 320, atOnce: 260 } as const;
const COMPANY = 14;

export const enum Stage { Camp, Assault, Held, Lost }
export const Siege = defineResource("Siege", { stage: u32(Stage.Camp), since: u32(0), next: u32(0) });

const chance = (seed: number, salt: number) => { const v = math.sin(seed * 12.9898 + salt * 78.233) * 43758.5453; return v - Math.floor(v); };
/** One in nine is a heavy. */
const kindOf = (seed: number) => (seed % 9 === 4 ? 1 : 0);

export function startWaves(world: World): void {
  for (let i = 0; i < CAMP; i++) {
    const row = Math.floor(i / 25), col = (i % 25) - 12;
    spawnRaider(world, kindOf(i), col * 1.9 + (chance(i, 1) - 0.5) * 1.3, -44 - row * 3.1 - chance(i, 2) * 1.6 - Math.abs(col) * 0.35, 0, i, true);
  }
}

export const Waves = defineSystem(
  "Waves",
  { reads: [og.Health, og.Time], writes: [Siege, Horde, Rampart, Raider, og.Transform, og.Model, og.CrowdAnimation, og.NavAgent, og.Crowd, og.Vfx, og.PointLight, og.Parent], after: ["HordeMind"], state: "session", value: "playing" },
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
    if (siege.stage !== Stage.Assault || time.scaledDt === 0) return;
    if (horde.spawned < WAVE.total && tick >= siege.next && horde.alive + COMPANY <= WAVE.atOnce) {
      const lane = (chance(horde.spawned, 3) - 0.5) * 44;
      for (let i = 0; i < COMPANY && horde.spawned < WAVE.total; i++) {
        const s = horde.spawned;
        spawnRaider(world, kindOf(s), Math.max(-34, Math.min(34, lane + ((i % 7) - 3) * 1.5)), -96 - Math.floor(i / 7) * 2.2 - chance(s, 4), 0, s, false);
      }
      siege.next = tick + 105;
    }
    const k = world.find("captain")!;
    const end = (stage: Stage) => Object.assign(siege, { stage, since: tick });
    if (must(world.get(k, og.Health)).dead || horde.bell <= 0) {
      end(Stage.Lost);
      og.assert.reachable("the night is lost");
    } else if (horde.spawned >= WAVE.total && horde.alive === 0) {
      end(Stage.Held);
      og.assert.reachable("the night is held");
    }
  },
);

export function waveFacts(world: World) {
  const s = must(world.resource(Siege));
  return { stage: s.stage, waveTotal: WAVE.total };
}
