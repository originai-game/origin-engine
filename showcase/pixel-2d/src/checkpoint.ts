// The shrine is the checkpoint. A runner stepping into its sensor kindles
// it and what a checkpoint keeps is saved there (world.snapshot of the
// entities tagged Kept and the progress resources); a runner going down
// afterwards brings those back as they were (world.restore of the
// selection), its og.WorldRestored counted. Before the shrine is kindled a
// fallen runner stands up again at the level's start. The save is world
// state too: its text in chunks, an entity each, which the selection leaves.
import { og, defineComponent, defineResource, defineSystem, str, u32, type World } from "@origingame/engine";
import { texels } from "./art.ts";
import { ambient, burst, FxCue } from "./fx.ts";
import { levelObjects } from "./level.ts";
import { isDown, Runner, RunnerDown } from "./runner.ts";
import { Embers } from "./pickups.ts";
import { Foes } from "./foes.ts";
import { BIT, Kept, LAYER, must } from "./state.ts";

/** Whether the shrine burns, how many chunks its save fills, and how often a fallen runner came back. */
export const Shrine = defineResource("CavernShrine", { kindled: u32(), chunks: u32(), restores: u32(), respawns: u32() });

/** The most bytes a str field holds: the save is cut into pieces of this size. */
const CHUNK = 4096;

/** A piece of the shrine's save, in order. */
export const SaveChunk = defineComponent("CavernSaveChunk", { index: u32(), text: str(CHUNK) });

function writeSave(world: World, text: string): number {
  let n = 0;
  for (let at = 0; at < text.length; at += CHUNK, n++) {
    must(world.insert(must(world.spawn({ name: `save-${n}` })), SaveChunk, { index: n, text: text.slice(at, at + CHUNK) }));
  }
  return n;
}

function readSave(world: World, chunks: number): string {
  let text = "";
  for (let n = 0; n < chunks; n++) text += must(world.get(world.find(`save-${n}`)!, SaveChunk)).text;
  return text;
}

export function startCheckpoint(world: World): void {
  const o = levelObjects(world, "shrine")[0];
  if (!o) throw new Error("the level has no shrine");
  const px = texels(world);
  const sheet = must(og.load.flipbook(world, "base/sprites/props"));
  const shrine = must(world.spawn({ name: "shrine", position: { x: o.x, y: o.y, z: 0 } }));
  must(world.insert(shrine, og.Sprite, { width: sheet.frameWidth / px, height: sheet.frameHeight / px, layer: LAYER.props }));
  must(world.insert(shrine, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "shrine"), playing: false }));
  must(world.insert(shrine, og.Collider, { shape: "box", size: { x: 2, y: 3, z: 1 }, offset: { x: 0, y: 1.5, z: 0 }, sensor: true, layers: BIT.sensor, mask: BIT.runner }));
}

/** Kindle on entry, save; bring a fallen runner back. */
export const Checkpoint = defineSystem(
  "Checkpoint",
  {
    reads: [og.SensorEntered, RunnerDown, og.WorldRestored, Runner],
    writes: [Shrine, SaveChunk, FxCue, og.Transform, og.PlatformerController, og.Health, og.Light2D],
    state: "session",
    value: "playing",
  },
  (_q, _t, world) => {
    const shrine = must(world.resource(Shrine));
    for (const _ of world.events(og.WorldRestored)) {
      shrine.restores += 1;
      og.assert.reachable("the world comes back to the shrine");
    }
    let save = false;
    for (const ev of world.events(og.SensorEntered)) {
      if (shrine.kindled !== 0 || ev.sensor !== world.find("shrine") || !world.has(ev.other, Runner)) continue;
      shrine.kindled = 1;
      const at = must(world.get(ev.sensor, og.Transform)).position;
      burst(world, "shrine", at.x, at.y + 1.5);
      ambient(world, "shrine-glow", at.x, at.y + 1.5, LAYER.props + 1);
      og.assert.reachable("a runner kindles the shrine");
      save = true;
    }
    for (const down of world.events(RunnerDown)) {
      // Sent each tick it was down: the first one stood it up, or brought back the shrine's world without it.
      if (!world.alive(down.runner) || !isDown(world, down.runner)) continue;
      if (shrine.chunks > 0) {
        must(world.restore(readSave(world, shrine.chunks)));
        return;
      }
      const start = levelObjects(world, "spawn")[0]!;
      must(world.set(down.runner, og.Transform, { position: { x: start.x, y: start.y + 0.5, z: 0 } }));
      must(world.set(down.runner, og.PlatformerController, { velocityOp: "set", velocityArg: { x: 0, y: 0 } }));
      must(og.combat.heal(world, { target: down.runner, amount: 99, revive: true }));
      shrine.respawns += 1;
      og.assert.reachable("a fallen runner stands up at the start");
    }
    // The save is taken last, the chunks written after it, outside what it keeps.
    if (save) shrine.chunks = writeSave(world, must(world.snapshot({ with: [Kept], resources: [Embers, Foes] })));
  },
);

export function checkpointFacts(world: World) {
  const s = must(world.resource(Shrine));
  return { kindled: s.kindled, restores: s.restores, respawns: s.respawns };
}
