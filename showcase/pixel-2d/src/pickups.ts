// Embers and the lever. An ember is an og.Pickup of the item table's
// "ember" row (content/items.ts), bobbing on a yoyo tween; a runner's
// og.Collector puts what it touches into its og.Container, as stacks under
// the runner the shrine's save keeps, and the count is read back with
// og.inventory. The lever by the lava pool is an
// og.Interactable og.Toggle a runner focuses through its og.Interactor and
// throws with its seat's use button; it sets the raft moving (src/platforms.ts).
import { og, defineResource, defineSystem, u32, type Entity, type World } from "@origingame/engine";
import { texels } from "./art.ts";
import { burst, FxCue } from "./fx.ts";
import { levelObjects } from "./level.ts";
import { Runner, seatInput } from "./runner.ts";
import { ItemRow } from "./schema/items.ts";
import { BUTTON, GROUND, Kept, LAYER, PLACE, must } from "./state.ts";

/** How many embers lie in the level at the start, how many were taken, and how often the lever was thrown. */
export const Embers = defineResource("CavernEmbers", { total: u32(), taken: u32(), throws: u32() });

const ember = (world: World) => must(og.table.row(world, "base/items", "ember"));

/** An ember lying at (x, y), bobbing. */
function dropEmber(world: World, name: string, x: number, y: number): Entity {
  const px = texels(world);
  const sheet = must(og.load.flipbook(world, "base/sprites/ember"));
  const e = must(world.spawn({ name, position: { x, y, z: 0 } }));
  must(world.insert(e, og.Sprite, { width: sheet.frameWidth / px, height: sheet.frameHeight / px, layer: LAYER.creatures, glow: 0.7 }));
  must(world.insert(e, og.Flipbook, { sheet: sheet.sheet, clip: 0, time: (x * 0.13) % 0.6 }));
  must(world.insert(e, og.Light2D, { color: { r: 1, g: 0.58, b: 0.22 }, intensity: 1, distance: 3.2, falloff: 1.6, castShadows: false }));
  must(world.insert(e, og.Collider, { shape: "sphere", radius: 0.45, sensor: true }));
  must(world.insert(e, og.ItemStack, { item: ember(world), count: 1 }));
  must(world.insert(e, og.Pickup, {}));
  must(world.insert(e, Kept, {}));
  must(og.tween.to(world, { entity: e, field: "position.y", to: 0.18, relative: true, duration: 0.9 + (x % 1) * 0.3, ease: "power1.inOut", yoyo: true, repeat: -1 }));
  return e;
}

/** A runner's bag and what it picks up and uses. */
export function equipRunner(world: World, runner: Entity): void {
  must(world.insert(runner, og.Container, { slots: 2, stack: "maxStack" }));
  must(world.insert(runner, og.Collector, {}));
  must(world.insert(runner, og.Interactor, { range: 2.5, aimMode: "xy", rule: "nearest", eye: { x: 0, y: 1, z: 0 } }));
}

export function startPickups(world: World): void {
  must(og.table.load(world, "base/items", ItemRow));
  const embers = levelObjects(world, "ember");
  for (const o of embers) dropEmber(world, o.name, o.x, o.y + 0.5);
  must(world.resource(Embers)).total = embers.length;
  const sheet = must(og.load.flipbook(world, "base/sprites/props"));
  const px = texels(world);
  const lever = must(world.spawn({ name: "lever", position: { x: PLACE.lavaStart - 1.5, y: GROUND, z: 0 } }));
  must(world.insert(lever, og.Sprite, { width: sheet.frameWidth / px, height: sheet.frameHeight / px, layer: LAYER.props }));
  must(world.insert(lever, og.Flipbook, { sheet: sheet.sheet, clip: og.anim.clip(sheet, "signpost"), playing: false }));
  must(world.insert(lever, og.Interactable, {}));
  must(world.insert(lever, og.Toggle, {}));
}

/** The embers a runner's bag holds. */
function embersHeld(world: World, runner: Entity): number {
  return og.inventory.count(world, runner, ember(world));
}

/** Embers picked up; the lever thrown by the runner focusing it when its seat presses use. */
export const Gather = defineSystem(
  "Gather",
  {
    reads: [Runner, og.Interactor, og.PickedUp],
    writes: [Embers, FxCue],
    access: { read: [og.PlayerInput, og.Container, og.ItemStack, og.Transform], write: [og.Toggle, og.Sprite, Kept] },
    state: "session",
    value: "playing",
  },
  (q, _t, world) => {
    const log = must(world.resource(Embers));
    for (const ev of world.events(og.PickedUp)) {
      log.taken += ev.count;
      const at = must(world.get(ev.collector, og.Transform)).position;
      burst(world, "pickup", at.x, at.y + 1.2);
      // The bag's stacks are entities of their own under the runner: the shrine's save keeps them too.
      for (const stack of world.children(ev.collector)) if (world.has(stack, og.ItemStack) && !world.has(stack, Kept)) must(world.insert(stack, Kept, {}));
      og.assert.reachable("a runner picks up an ember");
    }
    const runners: Entity[] = [];
    for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) runners.push(a.entity(i));
    let held = 0;
    for (const runner of runners) {
      held += embersHeld(world, runner);
      const focus = must(world.get(runner, og.Interactor)).focus;
      const use = (seatInput(world, must(world.get(runner, Runner)).seat).buttons & BUTTON.use) !== 0;
      if (focus === 0 || !use || !world.has(focus, og.Toggle)) continue;
      const on = !must(world.get(focus, og.Toggle)).on;
      must(world.set(focus, og.Toggle, { on }));
      must(world.set(focus, og.Sprite, { flipX: on }));
      log.throws += 1;
      og.assert.reachable("a runner throws the lever");
    }
    // A pickup's event arrives the tick after the bag took it.
    og.assert.always(held >= log.taken, "the runners' bags hold every ember taken");
  },
);

export function pickupFacts(world: World) {
  const log = must(world.resource(Embers));
  const lever = world.find("lever");
  return { embers: log.taken, totalEmbers: log.total, leverOn: lever !== null && must(world.get(lever, og.Toggle)).on ? 1 : 0, leverThrows: log.throws };
}
