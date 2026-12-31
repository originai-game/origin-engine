// @origingame/engine: the runtime implementation of the generated
// declarations. Every export is typed by types/index.d.ts (the contract
// generated from crates/og-api/api/<module>.rs), so a runtime member that drifts
// from the IDL fails `bun run typecheck`.

import type * as Api from "@origingame/engine";
import { BUILTINS, calls, clip, environmentSunRotation, top, ui } from "./runtime.ts";
import { resetWorld, runAsset, runAssets, saveRecords } from "./runtime/world.ts";
import { checkCallAccess } from "./runtime/views.ts";
import { CALL_ACCESS } from "./generated/bindings.ts";
import { fitText } from "./runtime/record-bytes.ts";
import * as systems from "./systems/index.ts";
import { combatModule } from "./systems/combat.ts";
import { inventoryModule } from "./systems/inventory.ts";
import { abilitiesModule } from "./systems/abilities.ts";
import { rigModule } from "./systems/rig.ts";
import { encounterModule } from "./systems/encounter.ts";
import { best, submitBest } from "./best-score.ts";
import { consumables } from "./consumables.ts";
import { cue, defineCues } from "./audio-cues.ts";
import { spawnVfx } from "./vfx.ts";
import { formationSlots } from "./formation.ts";
import { gaitSpeed, playGroup, stride, travel, turn } from "./locomotion.ts";
import { gridFromBoxes, slideBox } from "./nav-boxes.ts";
import { assertModule } from "./assert.ts";
import { Path2, Shape } from "./geom.ts";
import { mountPalette } from "./prototype-palette.ts";
import { formatNotation } from "./ui/data/format.ts";

// Structured contract-violation error class & codes (3-tier error policy).
export { OgError, type ErrorCode } from "./runtime/error.ts";

// The math layer (IDL `math`): three.js's methods as pure functions over the plain structs.
export { vec3, vec2, quat, mat4, box3, sphere, plane, frustum, ray, color, math } from "./math.ts";

// Capacity-taking factories share the same implementation with pure schemas.
export { str, list } from "./schema.ts";
export * from "./generated/exports.ts";
export * from "./generated/vocabulary.ts";

// The package's own functions and og's namespaces are generated from the IDL
// (src/generated/calls.ts); what is added here is TypeScript the IDL declares
// `host false` (og.resetWorld, og.anim.clip, og.load.environmentSunRotation, og.assert's sites, og.Shape, og.combat, og.inventory, og.abilities, og.rig, og.encounter,
// og.platform.best and submitBest, og.audio.defineCues and cue, og.nav.gridFromBoxes and slideBox) and og.ui's
// TypeScript-side scope, memoized frame queries, and formatNumber.
export const { defineComponent, defineResource, defineEvent, defineSystem, defineHook } = top as unknown as Pick<
  typeof Api,
  "defineComponent" | "defineResource" | "defineEvent" | "defineSystem" | "defineHook"
>;

const graph = runAsset(calls.anim.graph, calls.anim.destroyGraph);
const sound = runAsset(calls.audio.createSynthSound, calls.audio.destroySound);
const grid = runAsset(calls.nav.gridFromTilemap, calls.nav.destroy);
const ground = runAsset(calls.nav.fromVoxels, calls.nav.destroy);
const lanes = runAsset(calls.traffic.roads, calls.traffic.destroy);
const town = runAsset(calls.town.open, calls.town.close);

/** og's namespaces, each function that lists reads or writes (the IDL's `reads` and `writes`) refusing at the call a system that lacks them. */
function listingAccess<T extends object>(namespaces: T): T {
  const out = { ...namespaces } as Record<string, Record<string, (...args: unknown[]) => unknown>>;
  for (const [module, name, reads, writes] of CALL_ACCESS) {
    const ns = out[module]!;
    const call = ns[name]!;
    out[module] = Object.freeze({
      ...ns,
      [name]: (...args: unknown[]) => {
        checkCallAccess(`og.${module}.${name}`, reads, writes);
        return call(...args);
      },
    });
  }
  return out as T;
}

export const og: typeof Api.og = Object.freeze(listingAccess({
  ...BUILTINS,
  ...calls,
  resetWorld,
  runAssets,
  fitText,
  saveRecords,
  Shape,
  Path2,
  procgen: Object.freeze({ ...calls.procgen, mountPalette }),
  anim: Object.freeze({ ...calls.anim, graph: graph.create, destroyGraph: graph.destroy, clip, gaitSpeed, playGroup, stride, travel, turn }),
  path: Object.freeze({ ...calls.path, ...runAsset(calls.path.create, calls.path.destroy) }),
  tilemap: Object.freeze({ ...calls.tilemap, ...runAsset(calls.tilemap.create, calls.tilemap.destroy) }),
  voxels: Object.freeze({ ...calls.voxels, ...runAsset(calls.voxels.create, calls.voxels.destroy) }),
  load: Object.freeze({ ...calls.load, environmentSunRotation }),
  vfx: Object.freeze({ ...calls.vfx, spawn: spawnVfx satisfies typeof Api.og.vfx.spawn }),
  platform: Object.freeze({ ...calls.platform, ...({ best, submitBest, consumables } satisfies Pick<typeof Api.og.platform, "best" | "submitBest" | "consumables">) }),
  audio: Object.freeze({ ...calls.audio, createSynthSound: sound.create, destroySound: sound.destroy, ...({ defineCues, cue } satisfies Pick<typeof Api.og.audio, "defineCues" | "cue">) }),
  nav: Object.freeze({ ...calls.nav, gridFromTilemap: grid.create, fromVoxels: ground.create, destroy: grid.destroy, formationSlots, ...({ gridFromBoxes, slideBox } satisfies Pick<typeof Api.og.nav, "gridFromBoxes" | "slideBox">) }),
  town: Object.freeze({ ...calls.town, open: town.create, close: town.destroy }),
  traffic: Object.freeze({ ...calls.traffic, roads: lanes.create, destroy: lanes.destroy }),
  assert: Object.freeze({ ...calls.assert, ...assertModule }),
  ui: Object.freeze({ ...ui, formatNumber: formatNotation }),
  combat: combatModule,
  inventory: inventoryModule,
  abilities: abilitiesModule satisfies typeof Api.og.abilities,
  rig: rigModule satisfies typeof Api.og.rig,
  encounter: encounterModule satisfies typeof Api.og.encounter,
  systems: Object.freeze({ ...systems }),
})) as unknown as typeof Api.og;
