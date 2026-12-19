// The yard by the path: the well, the mailbox, the farm chest and the
// merchant (src/merchant.ts), each an og.Interactable a farmer's og.Interactor
// focuses as it nears them (og.systems.interact). The `use` press is the
// seat's one-tick order (src/input.ts), so a use lands on every peer on one
// tick: the well fills the can, the chest takes the bag's crops, and the
// mailbox and the merchant open their panels on the using player's screen
// (src/ui.tsx reads Yard).
import { og, defineResource, defineSystem, u32, type Entity, type World } from "@origingame/engine";
import { toolOf } from "./farmers.ts";
import { prop } from "./farm.ts";
import { Farmer, farmerOf } from "./farmers.ts";
import { makeChest, stowCrops } from "./goods.ts";
import { VERB, seatOrders } from "./input.ts";
import { SEATS, must } from "./state.ts";

/** What a seat used last (PLACE) and how many uses it has made, so a panel opens on each; what went into the chest. */
export const Yard = defineResource("FarmYard", { used0: u32(), used1: u32(), uses0: u32(), uses1: u32(), stowed: u32(), fills: u32() });

/** The yard's places. */
export const PLACE = { well: 1, mailbox: 2, chest: 3, merchant: 4 } as const;
type Place = keyof typeof PLACE;

/** How near a farmer must be to use a place, in tiles. */
const REACH = 2;

export function startYard(world: World): void {
  const spot = (e: Entity) => must(world.insert(e, og.Interactable, {}));
  spot(prop(world, "well", 25.4, 20.6, { shadow: 0.35, castShadow: true }, "well"));
  spot(prop(world, "mailbox", 24.8, 24.6, { shadow: 0.25 }, "mailbox"));
  const chest = prop(world, "chest", 28.4, 15.5, { shadow: 0.3, castShadow: true }, "chest");
  spot(chest);
  makeChest(world, chest);
}

/** The place an entity is, or null. */
function placeOf(world: World, e: Entity): Place | null {
  for (const name of Object.keys(PLACE) as Place[]) if (world.find(name) === e) return name;
  return null;
}

/** A farmer that joined looks about the yard; each seat's use acts on what it faces. */
export const UseYard = defineSystem(
  "UseYard",
  { reads: [og.Input, og.Gamepad], writes: [Yard], access: { resources: [og.Lockstep], read: [Farmer, og.PlayerInput, og.Transform], write: [og.Interactor, og.Ability, og.Container, og.ItemStack, og.ItemInstance] } },
  (_q, _t, world) => {
    for (let seat = 0; seat < SEATS; seat++) {
      const f = farmerOf(world, seat);
      if (f !== null && !world.has(f, og.Interactor)) must(world.insert(f, og.Interactor, { range: REACH, aimMode: "xy", rule: "nearest", eye: { x: 0, y: 0.3, z: 0 } }));
    }
    const yard = must(world.resource(Yard));
    for (const o of seatOrders(world, VERB.use)) {
      const farmer = farmerOf(world, o.player);
      if (farmer === null || !world.has(farmer, og.Interactor)) continue;
      const place = placeOf(world, must(world.get(farmer, og.Interactor)).focus);
      if (place === null) continue;
      if (place === "well") {
        const can = toolOf(world, o.player, "can");
        if (can !== null) must(world.set(can, og.Ability, { charges: must(world.get(can, og.Ability)).maxCharges }));
        yard.fills += 1;
        og.assert.reachable("the well fills a can", { seat: o.player });
      } else if (place === "chest") {
        yard.stowed += stowCrops(world, farmer, world.find("chest")!);
        og.assert.reachable("crops go in the farm chest", { seat: o.player });
      }
      if (o.player === 0) {
        yard.used0 = PLACE[place];
        yard.uses0 += 1;
      } else {
        yard.used1 = PLACE[place];
        yard.uses1 += 1;
      }
      og.assert.reachable(`a farmer uses the ${place}`);
    }
  },
);

export function yardFacts(world: World) {
  const y = must(world.resource(Yard));
  const f = farmerOf(world, 0);
  const focus = f !== null && world.has(f, og.Interactor) ? placeOf(world, must(world.get(f, og.Interactor)).focus) : null;
  return { used0: y.used0, used1: y.used1, stowed: y.stowed, fills: y.fills, focus0: focus === null ? 0 : PLACE[focus] };
}
