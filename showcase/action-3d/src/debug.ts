// Developer tools: commands for the probe and scripts (`help` lists them) and
// overlays drawn once a developer turns og.debug on (`debug:on`; `debug:nav`
// draws its path): the revenant's sight cone and its state of mind.
import { defineSystem, math, og, type CommandDesc, type CommandHandler, type Entity, type World } from "@origingame/engine";
import { HELD } from "./bodies.ts";
import { retry } from "./checkpoint.ts";
import { must } from "./must.ts";

/** The overlays start hidden: a frame is the game's until a developer asks. */
export function startDebug(world: World): void {
  og.debug.setEnabled(world, false);
}

export const debugCommands: Record<string, CommandHandler> = {
  kill: (world, [who = "revenant-0"]) => {
    const e = world.find(who);
    if (e === null) throw new Error(`no entity named ${who}`);
    const hp = must(world.get(e, og.Health));
    must(og.combat.damage(world, { target: e, amount: hp.value, source: world.find("knight") ?? (0 as Entity), bypassInvulnerability: true }));
  },
  retry: (world) => retry(world),
  hold: (world, [who = "revenant-0"]) => {
    const e = world.find(who);
    if (e === null) throw new Error(`no entity named ${who}`);
    must(og.play.tagAdd(world, e, HELD));
  },
};

export const debugHelp: Record<string, CommandDesc> = {
  kill: { usage: "[entity]", doc: "Deal an entity (the revenant by default) its remaining health, from the knight." },
  retry: { usage: "", doc: "Rise again at the duel's checkpoint." },
  hold: { usage: "[entity]", doc: "Hold a fighter still as a cutscene does (the revenant by default): it neither thinks nor acts, for a script about the other one." },
};

const AMBER = { r: 1, g: 0.7, b: 0.2 };

export const DebugDraws = defineSystem(
  "DebugDraws",
  { reads: [og.Transform, og.Perception] },
  (_q, _time, world) => {
    const foe = world.find("revenant-0");
    if (!og.debug.enabled(world) || foe === null) return;
    const t = must(world.get(foe, og.Transform));
    const p = must(world.get(foe, og.Perception));
    const eye = { x: t.position.x, y: t.position.y + p.eyeHeight, z: t.position.z };
    const fwd = og.transform.forward(t.quaternion);
    const half = (p.fov / 2) * (Math.PI / 180);
    for (const side of [-1, 1]) {
      const c = math.cos(half * side);
      const s = math.sin(half * side);
      og.debug.line(world, eye, { x: eye.x + (fwd.x * c - fwd.z * s) * p.sight, y: eye.y, z: eye.z + (fwd.x * s + fwd.z * c) * p.sight }, { color: AMBER });
    }
    const mind = og.ai.describe(world, foe);
    if (mind) og.debug.text(world, { x: eye.x, y: eye.y + 0.7, z: eye.z }, `${mind.state} · ${mind.node}`, { color: AMBER });
  },
);
