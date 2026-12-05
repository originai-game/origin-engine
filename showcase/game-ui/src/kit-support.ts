import { og, math } from "@origingame/engine";
import type { Color, Entity, Quaternion, Result, Vector3, World } from "@origingame/engine";

export function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export const clamp = (v: number, a: number, b: number) => Math.max(a, Math.min(b, v));

export const position = (world: World, e: Entity) => must(world.get(e, og.Transform)).position;

// ── Pure-Geometry VFX ────────────────────────────────────────────────────────

export type VfxEffect = "hit-spark" | "burst-ring" | "pickup-burst" | "slash-arc" | "beam-flash";

// Literal content IDs so static publish bundling retains every shared VFX asset.
const VFX_IDS: Readonly<Record<VfxEffect, string>> = {
  "hit-spark": "base/kit/vfx/hit-spark",
  "burst-ring": "base/kit/vfx/burst-ring",
  "pickup-burst": "base/kit/vfx/pickup-burst",
  "slash-arc": "base/kit/vfx/slash-arc",
  "beam-flash": "base/kit/vfx/beam-flash",
};

export interface SpawnVfxOptions {
  readonly scale?: number;
  readonly tint?: Color;
  readonly hue?: number;
  readonly quaternion?: Quaternion;
  /** Optional world-space endpoint (orients beam-flash from pos to `to` and sets its length param). */
  readonly to?: Vector3;
  readonly parent?: Entity;
  readonly params?: readonly number[];
  readonly delay?: number;
  readonly seed?: number;
  readonly emission?: number;
}

/**
 * Load every shared VFX once at startup (before the shell's reset snapshot):
 * the renderer makes a loaded effect's pipelines while the loading screen
 * shows (og.render.compile), not on the frame that first spawns one.
 */
export function warmKitVfx(world: World): void {
  for (const id of Object.values(VFX_IDS)) og.load.vfx(world, id);
}

/**
 * Spawn one of the shared pure-geometry VFX assets at `pos`.
 * Systems calling this must declare `og.Transform` and `og.Vfx` in `writes`
 * (plus `og.Parent` when passing `opts.parent`).
 */
export function spawnVfx(
  world: World,
  effect: VfxEffect,
  pos: Vector3,
  opts?: SpawnVfxOptions,
): Entity | null {
  const loaded = og.load.vfx(world, VFX_IDS[effect]);
  if (!loaded.ok) return null;
  let quaternion = opts?.quaternion;
  let params = opts?.params ? [...opts.params] : undefined;
  if (opts?.to) {
    const dx = opts.to.x - pos.x;
    const dy = opts.to.y - pos.y;
    const dz = opts.to.z - pos.z;
    const dist = math.sqrt(dx * dx + dy * dy + dz * dz);
    if (dist > 0.0001) {
      if (!quaternion) {
        const up = Math.abs(dy / dist) > 0.98 ? { x: 0, y: 0, z: 1 } : { x: 0, y: 1, z: 0 };
        quaternion = og.transform.lookAt(pos, opts.to, up);
      }
      if (!params) params = [dist];
    }
  }
  const spawned = og.vfx.spawn(world, {
    asset: loaded.value,
    position: pos,
    ...(quaternion ? { quaternion } : {}),
    ...(opts?.parent !== undefined ? { parent: opts.parent } : {}),
    ...(opts?.scale !== undefined ? { scale: opts.scale } : {}),
    ...(opts?.tint ? { tint: opts.tint } : {}),
    ...(opts?.hue !== undefined ? { hue: opts.hue } : {}),
    ...(opts?.emission !== undefined ? { emission: opts.emission } : {}),
    ...(params ? { params } : {}),
    ...(opts?.seed !== undefined ? { seed: opts.seed } : {}),
    ...(opts?.delay !== undefined ? { delay: opts.delay } : {}),
  });
  return spawned.ok ? spawned.value : null;
}
