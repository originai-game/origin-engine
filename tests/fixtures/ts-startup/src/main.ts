import { bool, defineResource, defineSystem, og, u32, type Result, type World } from "@origingame/engine";

function must<T>(r: Result<T>): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** og.SceneChanged events, and whether the last one's root and count of entities are what the world has. */
const Changes = defineResource("Changes", { count: u32(0), whole: bool(false) });

const Watch = defineSystem("Watch", { reads: [og.SceneChanged, og.Parent], writes: [Changes] }, (_q, _time, world) => {
  const log = must(world.resource(Changes));
  for (const changed of world.events(og.SceneChanged)) {
    log.count += 1;
    log.whole = world.children(changed.root).length === changed.entities;
  }
});

// Bootstrap owns startup. No duplicate clock, seed, scene or save settings.
export default og.game({
  resources: [Changes],
  systems: [Watch],
  commands: {
    change: (world, [scene = ""]) => { must(og.scene.change(world, scene)); },
    // An entity of the game's own, in no scene.
    boat: (world) => { must(world.spawn({ name: "boat" })); },
  },
  facts: (world: World) => {
    const log = must(world.resource(Changes));
    const has = (name: string) => (world.find(name) === null ? 0 : 1);
    return { changes: log.count, whole: log.whole, harbor: has("harbor-marker"), inland: has("inland-marker"), boat: has("boat") };
  },
});
