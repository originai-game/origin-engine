import type { Asset, Entity, PrototypePart, og } from "@origingame/engine";
import { BUILTINS, calls } from "./runtime.ts";
import { refused } from "./runtime/result.ts";

const cover = BUILTINS as unknown as Pick<typeof og, "GroundCover" | "CoverMesh" | "CoverModel">;
const gltf = calls.load.gltf as unknown as typeof og.load.gltf;

export const mountPalette: typeof og.procgen.mountPalette = (world, instances, entries, transform = {}) => {
  const kinds = new Set<number>();
  for (const { kind, source } of entries) {
    if (!Number.isInteger(kind) || kind < 0 || kind > 65535 || kinds.has(kind)) {
      return refused(`mountPalette: expected a unique 16-bit kind, got ${kind}`);
    }
    if (typeof source !== "function" && !(typeof source === "string" && source.trim())) {
      return refused(`mountPalette: kind ${kind} needs a generator or cooked model ID`);
    }
    kinds.add(kind);
  }

  // Resolve the whole palette before spawning. A missing asset or a throwing
  // generator must not leave earlier kinds visible in the world.
  const parts: (readonly (PrototypePart | { model: Asset })[])[] = [];
  for (const { kind, source } of entries) {
    if (typeof source === "string") {
      const model = gltf(world, source);
      if (!model.ok) return model;
      parts.push([{ model: model.value }]);
    } else {
      const meshes = source(world, kind);
      if (!meshes.length) return refused(`mountPalette: kind ${kind} generated no parts`);
      parts.push(meshes);
    }
  }

  const entities: Entity[] = [];
  let mounted = false;
  try {
    for (const [i, { kind, sway = 0, colorVariation }] of entries.entries()) {
      for (const [j, part] of parts[i]!.entries()) {
        const name = transform.name ? `${transform.name}-${kind}-${j}` : "";
        const e = world.spawn({ ...transform, name });
        if (!e.ok) return e;
        entities.push(e.value);
        const sites = world.insert(e.value, cover.GroundCover, {
          instances, kind, ...(colorVariation === undefined ? {} : { colorVariation }),
        });
        if (!sites.ok) return sites;
        const form = "model" in part
          ? world.insert(e.value, cover.CoverModel, { model: part.model, sway })
          : world.insert(e.value, cover.CoverMesh, { ...part, sway });
        if (!form.ok) return form;
      }
    }
    mounted = true;
    return { ok: true, value: entities };
  } finally {
    if (!mounted) for (const entity of entities) world.despawn(entity);
  }
};
