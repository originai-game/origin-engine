// The farm is kept: at each dawn, and when asked, the world is saved to the
// platform's slot (world.snapshot, og.platform.saveSlot). At launch the
// slot is asked for; a farm found there is read through og.saveRecords (its
// day, without restoring it) and then taken up again with world.restore, so
// the farm survives a relaunch. Played alone: in a room the farm is the
// room's.
import { og, bool, defineResource, defineSystem, u32, type World } from "@origingame/engine";
import { Dawn, Daylight } from "./daylight.ts";
import { deliverPacks, Platform } from "./platform.ts";
import { must, type Command } from "./state.ts";

/** The slot the farm is kept in. */
const SLOT = "farm";

/** Saves made and answered, restores, and a save asked for. */
export const Keep = defineResource("FarmKeep", { saves: u32(), saved: u32(), restores: u32(), asked: u32(), ready: bool(false) });

const alone = (world: World) => og.platform.roomInfo(world).state === "none";

export function startSave(world: World): void {
  must(og.platform.loadSlot(world, { slot: SLOT }));
}

function save(world: World): number {
  const k = must(world.resource(Keep));
  const text = must(world.snapshot());
  const request = must(og.platform.saveSlot(world, { slot: SLOT, text, meta: { day: must(world.resource(Daylight)).day } }));
  k.saves += 1;
  return request;
}

/** Save at dawn or when asked; take up a found farm; count the restores. */
export const KeepFarm = defineSystem(
  "KeepFarm",
  { reads: [og.PlatformAnswered, og.PlatformNotice, og.WorldRestored, Dawn], writes: [Keep, Platform, og.PlatformGrants], access: { resources: [Daylight], write: [og.Container, og.ItemStack] } },
  (_q, _t, world) => {
    if (!alone(world)) return;
    const k = must(world.resource(Keep));
    const scope = og.ui.scope(world, "farm-purchases", { session: true });
    const pending = scope.writable<Record<number, string[]>>("pending", {});
    for (const _ of world.events(og.WorldRestored)) {
      k.ready = true;
      og.platform.entitlements(world);
      k.restores += 1;
      og.assert.reachable("the farm is taken up again from its slot", { day: must(world.resource(Daylight)).day });
    }
    for (const ev of world.events(og.PlatformAnswered)) {
      const r = og.platform.result(world, ev.request);
      if (r?.method === "slot.save") {
        const receipts = scope.get(pending)[ev.request];
        if (receipts) {
          const remaining = { ...scope.get(pending) };
          delete remaining[ev.request];
          must(pending.set(remaining));
          if (r.ok) for (const purchase of receipts) must(og.platform.consume(world, purchase));
        }
        if (!r.ok) continue;
        k.saved += 1;
        og.assert.reachable("the farm is saved to its slot");
      }
      if (r?.method !== "slot.load" || !r.ok || k.ready) continue;
      const { slot, text } = r.data as { slot: string; text: string | null };
      if (slot !== SLOT) continue;
      if (text === null) {
        k.ready = true;
        og.platform.entitlements(world);
      }
      if (typeof text !== "string") continue;
      const records = og.saveRecords(world, text, Daylight.name);
      if (!records.ok) continue;
      const day = (records.value[0]?.value as { day?: number } | undefined)?.day ?? 0;
      if (day < 1 || !world.restore(text).ok) continue;
      // The restored world carries the slot's numbers as saved; what was found is noted once it applies.
      return;
    }
    // A timeout is not an empty farm. Returning to the title retries the read.
    if (!k.ready) return;
    const receipts = deliverPacks(world);
    if (receipts.length || world.events(Dawn).length > 0 || k.asked > 0) {
      k.asked = 0;
      const request = save(world);
      if (receipts.length) must(pending.set({ ...scope.get(pending), [request]: receipts }));
    }
  },
);

export function saveFacts(world: World) {
  const k = must(world.resource(Keep));
  return { saves: k.saves, savesAnswered: k.saved, restores: k.restores };
}

export const saveCommands: Record<string, Command> = {
  save: { usage: "", doc: "Keep the farm in its slot now (it is kept at each dawn too).", run: (world) => void (must(world.resource(Keep)).asked = 1) },
};
