import { bool, defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { Grotto } from "./grotto.ts";
import { RELICS, Satchel } from "./relics.ts";
import { Relic } from "./schema/relics.ts";
import { Wayshrine } from "./schema/shrines.ts";
import { Expedition, lightShrine, Shrine } from "./shrines.ts";

/** The slot the expedition's journal is kept in. */
const SLOT = "vaelen-journal";

/**
 * The expedition's journal: what survives a relaunch, a bit per wayshrine and per relic. It alone is saved
 * (a world.snapshot selection) and restored; the island itself is built afresh and the journal laid over it.
 */
export const Journal = defineResource("Journal", {
  discovered: u32(0),
  kindled: u32(0),
  gathered: u32(0),
  grotto: bool(false),
});

/** Progress in the current journey and the title's preview of the slot. */
export const Keeping = defineResource("Keeping", {
  saveRequest: u32(0),
  saves: u32(0),
  saved: u32(0),
  looked: bool(false),
  readFailed: bool(false),
  found: bool(false),
  foundKindled: u32(0),
  restores: u32(0),
});

// Platform requests outlive a world restore. Never rewind to the already answered launch read.
function journalSlot(world: World) {
  const scope = og.ui.scope(world, "journal", { session: true });
  const request = scope.writable<{ id: number; replacing: boolean }>("request", { id: 0, replacing: false });
  return { scope, request };
}

export function forgetJournal(world: World): void {
  const text = world.snapshot({ resources: [Journal] });
  const saved = text.ok && og.platform.saveSlot(world, { slot: SLOT, text: text.value, meta: { kindled: 0, discovered: 0 } });
  if (!saved || !saved.ok) return startJournal(world);
  journalSlot(world).request.set({ id: saved.value, replacing: true });
}

/** Asks the platform for the journal's slot; a found journal is restored as the island is entered. */
export function startJournal(world: World): void {
  const keeping = world.resource(Keeping);
  const request = og.platform.loadSlot(world, { slot: SLOT });
  if (!keeping.ok) return;
  journalSlot(world).request.set({ id: request.ok ? request.value : 0, replacing: false });
  keeping.value.readFailed = !request.ok;
}

function slotText(world: World, request: number): string | null | undefined {
  const result = og.platform.result(world, request);
  return result?.ok ? (result.data as { text?: string | null }).text : undefined;
}

function bits(n: number): number {
  let count = 0;
  for (let v = n; v !== 0; v &= v - 1) count += 1;
  return count;
}

/** The journal as the island stands: which wayshrines are found and kindled, and the grotto. */
function written(world: World): { discovered: number; kindled: number; grotto: boolean } {
  let discovered = 0;
  let kindled = 0;
  for (let i = 0; i < 32; i++) {
    const shrine = world.find(`shrine-${i}`);
    const s = shrine === null ? null : world.get(shrine, Shrine);
    if (s === null) break;
    if (s.ok && s.value.discovered) discovered |= 1 << i;
    if (s.ok && s.value.kindled) kindled |= 1 << i;
  }
  const grotto = world.resource(Grotto);
  return { discovered, kindled, grotto: grotto.ok && grotto.value.discovered };
}

/**
 * Keeps the journal: notes each relic gathered, saves the journal to its slot whenever it changes, reads a found
 * slot through world.openSave, restores it once play begins, and lays a restored journal over the fresh island.
 */
export const JournalKeeper = defineSystem(
  "JournalKeeper",
  {
    reads: [og.PlatformAnswered, og.WorldRestored, og.PickedUp, og.ItemStack, Wayshrine, Relic],
    writes: [Journal, Keeping, Expedition, Grotto, Satchel, Shrine, og.PointLight, og.Transform, og.Decal, og.ParticleSystem, og.Interactable, og.Container, og.ItemStack],
    after: ["RelicLedger"],
  },
  (_q, _time, world) => {
    const journal = world.resource(Journal);
    const keeping = world.resource(Keeping);
    if (!journal.ok || !keeping.ok) return;
    const k = keeping.value;

    for (const _ of world.events(og.WorldRestored)) {
      // A new journey restores the whole island, the journal's keeping with it: only a found journal is laid over it.
      if (!k.found) continue;
      k.restores += 1;
      layOver(world);
      og.assert.reachable("the journal is restored over the island", { kindled: journal.value.kindled });
    }

    const { scope, request } = journalSlot(world);
    for (const ev of world.events(og.PlatformAnswered)) {
      if (ev.request === k.saveRequest && ev.ok) k.saved += 1;
      const pending = scope.get(request);
      if (ev.request !== pending.id || k.looked) continue;
      if (pending.replacing) {
        if (ev.ok) k.looked = true;
        else startJournal(world);
        continue;
      }
      const text = slotText(world, ev.request);
      if (!ev.ok || text === undefined) {
        k.readFailed = true;
        continue;
      }
      if (text === null) {
        k.looked = true;
        continue;
      }
      const records = og.saveRecords(world, text, Journal.name);
      const saved = records.ok ? (records.value[0]?.value as { kindled?: number } | undefined) : undefined;
      if (!saved) {
        k.readFailed = true;
        continue;
      }
      k.looked = true;
      k.found = true;
      k.foundKindled = bits(saved.kindled ?? 0);
      og.assert.reachable("a saved journal is found", { kindled: k.foundKindled });
    }
    if (k.found && k.restores === 0 && world.state("session") === "playing") {
      const text = slotText(world, scope.get(request).id);
      const restored = text == null ? null : world.restore(text);
      og.assert.always(restored === null || restored.ok, "a found journal restores", { reason: restored?.ok === false ? restored.reason : "" });
      if (restored?.ok) return;
    }

    const relics = og.table.rows(world, RELICS);
    let gathered = journal.value.gathered;
    for (const picked of world.events(og.PickedUp)) {
      // The journal notes relics, one of a kind; shards are spent and stacked, not noted.
      const relic = og.table.get(world, picked.item, Relic);
      const index = relics.ok && relic.ok && relic.value.maxStack === 1 ? relics.value.indexOf(picked.item) : -1;
      if (index >= 0) gathered |= 1 << index;
    }
    // Nothing is written over the slot before it has been read, and a found journal restored.
    if (!k.looked || (k.found && k.restores === 0)) return;
    const now = { ...written(world), gathered };
    const j = journal.value;
    if (now.discovered === j.discovered && now.kindled === j.kindled && now.grotto === j.grotto && now.gathered === j.gathered) return;
    Object.assign(j, now);
    const text = world.snapshot({ resources: [Journal] });
    if (!text.ok) return;
    const saved = og.platform.saveSlot(world, { slot: SLOT, text: text.value, meta: { kindled: bits(j.kindled), discovered: bits(j.discovered) } });
    if (saved.ok) {
      k.saveRequest = saved.value;
      k.saves += 1;
    }
  },
);

/** The restored journal laid over the fresh island: wayshrines found and lit, gathered relics taken up, unspent ones in the satchel. */
function layOver(world: World): void {
  const journal = world.resource(Journal);
  const exp = world.resource(Expedition);
  const satchel = world.resource(Satchel);
  const grotto = world.resource(Grotto);
  if (!journal.ok || !exp.ok || !satchel.ok) return;
  const j = journal.value;
  exp.value.discoveredCount = bits(j.discovered);
  exp.value.kindledCount = bits(j.kindled);
  if (grotto.ok) grotto.value.discovered = j.grotto;
  for (let i = 0; i < exp.value.totalShrines; i++) {
    const shrine = world.find(`shrine-${i}`);
    if (shrine === null) continue;
    world.set(shrine, Shrine, { discovered: (j.discovered & (1 << i)) !== 0 });
    if ((j.kindled & (1 << i)) !== 0) lightShrine(world, shrine);
  }
  const rows = og.table.rows(world, RELICS);
  for (const [index, row] of (rows.ok ? rows.value : []).entries()) {
    if ((j.gathered & (1 << index)) === 0) continue;
    const name = og.table.name(world, row);
    const lying = name.ok ? world.find(`relic-${name.value.id}`) : null;
    if (lying !== null) world.despawn(lying);
    const spent = [...Array(exp.value.totalShrines).keys()].some((i) => {
      const shrine = world.find(`shrine-${i}`);
      const s = shrine === null ? null : world.get(shrine, Shrine);
      const data = s?.ok ? og.table.get(world, s.value.row, Wayshrine) : null;
      return (j.kindled & (1 << i)) !== 0 && data?.ok === true && data.value.relic === row;
    });
    if (!spent) og.inventory.add(world, satchel.value.satchel, row, 1);
  }
}

export function journalFacts(world: World) {
  const keeping = world.resource(Keeping);
  const k = keeping.ok ? keeping.value : null;
  return { journalSaves: k?.saves ?? 0, journalFound: k?.found ? 1 : 0, journalFoundKindled: k?.foundKindled ?? 0, journalRestores: k?.restores ?? 0 };
}

/** What the title's Continue line shows: the kindled wayshrines of a found journal, or null with none. */
export function foundJournal(world: World): { kindled: number } | null {
  const keeping = world.resource(Keeping);
  return keeping.ok && keeping.value.found ? { kindled: keeping.value.foundKindled } : null;
}
