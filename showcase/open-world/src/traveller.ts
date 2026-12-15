import { og, type Entity, type World } from "@origingame/engine";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** Navigation owns displacement. The graph poses only the child mesh. */
export function traveller(world: World, parent: Entity, name: string, size = 1, role: "guide" | "traveller" = "traveller"): Entity {
  const model = must(role === "guide" ? og.load.gltf(world, "base/models/guide") : og.load.gltf(world, "base/models/explorer"));
  const animation = must(role === "guide" ? og.load.animation(world, "base/models/guide") : og.load.animation(world, "base/models/explorer"));
  const graph = must(role === "guide" ? og.load.animgraph(world, "base/anim/guide") : og.load.animgraph(world, "base/anim/traveller"));
  const body = must(world.instantiate(model, { name, parent, scale: { x: size, y: size, z: size } }));
  must(world.insert(body, og.Skeleton, { asset: animation.skeleton, rootMotion: "off" }));
  must(world.insert(body, og.AnimationGraph, { asset: graph }));
  return body;
}
