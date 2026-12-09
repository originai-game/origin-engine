// The archive's catalogue: the evidence and archives tables name each other's rows, the
// inspector's dossier holds evidence rows by handle, and the archivist's amendments
// re-catalogue the evidence (`revise`), are refused when forged (`forge`) and strike a row
// from the record (`strike`).
import { TableRow, defineComponent, defineResource, defineSystem, og, u32, type WireValue, type World } from "@origingame/engine";
import { EVIDENCE_TABLE } from "./evidence.ts";
import { Archive, Evidence } from "./schema/evidence.ts";

const ARCHIVES_TABLE = "base/tables/archives";

/** What the inspector's dossier holds: the lead (the vault key) and the proof it opens. */
export const Dossier = defineComponent("Dossier", { lead: TableRow(), proof: TableRow() });

/** What the catalogue reads back from the tables, and the amendments made to it. */
export const ArchiveRecord = defineResource("ArchiveRecord", {
  ledgerBearing: u32(),
  sanctumBearing: u32(),
  keyTraces: u32(),
  vaultHolds: u32(),
  iconOk: u32(),
  nameOk: u32(),
  sameHandle: u32(),
  revisions: u32(),
  forgeriesRefused: u32(),
  refusedField: u32(),
  missing: u32(),
});

/** The row handle of an id, or null when the table has no such row. */
function rowOf(world: World, table: string, id: string): TableRow | null {
  const r = og.table.row(world, table, id);
  return r.ok ? r.value : null;
}

/** The row handle of an id the table must hold. */
function mustRow(world: World, table: string, id: string): TableRow {
  const r = og.table.row(world, table, id);
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** Loads the archives table and puts the dossier on the desk. The evidence table loads first. */
export function startArchive(world: World): void {
  const loaded = og.table.load(world, ARCHIVES_TABLE, Archive);
  if (!loaded.ok) throw new Error(loaded.reason);
  const rec = world.resource(ArchiveRecord);
  if (rec.ok) rec.value.nameOk = og.i18n.t(world, "study.archive.vault") === "The Lower Vault" ? 1 : 0;
  const dossier = world.spawn({ name: "dossier" });
  if (!dossier.ok) return;
  world.insert(dossier.value, Dossier, { lead: mustRow(world, EVIDENCE_TABLE, "key"), proof: mustRow(world, EVIDENCE_TABLE, "sanctum") });
}

/** Follows the rows the dossier and the tables name, across both tables, every tick. */
export const ArchiveCatalogue = defineSystem(
  "ArchiveCatalogue",
  { reads: [Dossier], access: { resourcesWrite: [ArchiveRecord] } },
  (q, _t, world) => {
    const rec = world.resource(ArchiveRecord);
    if (!rec.ok) return;
    const f = rec.value;
    f.missing = og.table.missing(world).length;
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const dossier = world.get(a.entity(i), Dossier);
        if (!dossier.ok) continue;
        const key = og.table.get(world, dossier.value.lead, Evidence);
        if (!key.ok) continue;
        // The key opens the dossier's proof: one handle, one row.
        og.assert.always(key.value.opens === dossier.value.proof || f.missing > 0, "the vault key opens the dossier's proof", {});
        const proof = og.table.get(world, dossier.value.proof, Evidence);
        if (proof.ok) f.sanctumBearing = proof.value.bearing;
        f.keyTraces = key.value.traces.length;
        // evidence -> archives -> evidence: the shelf the key was traced to holds the key.
        const traced = key.value.traces[0];
        const shelf = traced === undefined ? null : og.table.get(world, traced, Archive);
        og.assert.always(shelf !== null && shelf.ok && shelf.value.holds === dossier.value.lead, "an archive names back the evidence traced to it", {});
      }
    }
    const ledger = og.table.get(world, mustRow(world, EVIDENCE_TABLE, "ledger"), Evidence);
    const vault = og.table.get(world, mustRow(world, ARCHIVES_TABLE, "vault"), Archive);
    if (!ledger.ok || !vault.ok) return;
    f.ledgerBearing = ledger.value.bearing;
    const held = og.table.get(world, vault.value.holds, Evidence);
    f.vaultHolds = held.ok ? held.value.bearing : 0;
    f.iconOk = ledger.value.icon === "base/ui/item-margin-ink" && ledger.value.kind === "clue" ? 1 : 0;
    og.assert.reachable("the archive tables are read", {});
  },
);

/** Every evidence row as table values, in reverse order, with new bearings; without `drop`. */
function amended(world: World, drop?: string): { rows: { id: string; values: { [field: string]: WireValue } }[] } {
  const rows = og.table.rows(world, EVIDENCE_TABLE);
  const out: { id: string; values: { [field: string]: WireValue } }[] = [];
  if (!rows.ok) return { rows: out };
  for (const row of rows.value) {
    const e = og.table.get(world, row, Evidence);
    const name = og.table.name(world, row);
    if (!e.ok || !name.ok || name.value.id === drop) continue;
    const v = e.value;
    const bearing = v.bearing === 0 ? 0 : v.bearing + (name.value.id === "ledger" ? 3 : 1);
    const opens = drop !== undefined && v.opens === rowOf(world, EVIDENCE_TABLE, drop) ? 0 : v.opens;
    out.unshift({ id: name.value.id, values: { kind: v.kind, bit: v.bit, carried: v.carried, title: v.title, body: v.body, icon: v.icon, bearing, opens, traces: [...v.traces] } });
  }
  return { rows: out };
}

/** The archivist's amendments to the evidence table. */
export const archiveCommands = {
  // Re-catalogued in another order with new bearings: every handle held still names its row.
  revise: (world: World) => {
    const before = rowOf(world, EVIDENCE_TABLE, "sanctum");
    const r = og.table.replace(world, EVIDENCE_TABLE, amended(world), Evidence);
    if (!r.ok) throw new Error(r.reason);
    const rec = world.resource(ArchiveRecord);
    if (!rec.ok) return;
    rec.value.sameHandle = rowOf(world, EVIDENCE_TABLE, "sanctum") === before ? 1 : 0;
    rec.value.revisions += 1;
  },
  // A forged entry (words in a number field): refused whole, naming the field; the catalogue stays.
  forge: (world: World) => {
    const r = og.table.replace(world, EVIDENCE_TABLE, { rows: [{ id: "ledger", values: { bearing: "damning" } }] }, Evidence);
    const rec = world.resource(ArchiveRecord);
    if (r.ok || !rec.ok) return;
    rec.value.forgeriesRefused += 1;
    rec.value.refusedField = r.reason.includes("bearing") ? 1 : 0;
  },
  // The sanctum's note struck from the record: the dossier's proof answers nothing and og.table.missing names it.
  strike: (world: World) => {
    const r = og.table.replace(world, EVIDENCE_TABLE, amended(world, "sanctum"), Evidence);
    if (!r.ok) throw new Error(r.reason);
  },
};

/** Catalogue facts for tests. */
export function archiveFacts(world: World) {
  const rec = world.resource(ArchiveRecord);
  if (!rec.ok) return {};
  const f = rec.value;
  return {
    ledgerBearing: f.ledgerBearing,
    sanctumBearing: f.sanctumBearing,
    keyTraces: f.keyTraces,
    vaultHolds: f.vaultHolds,
    iconOk: f.iconOk,
    nameOk: f.nameOk,
    sameHandle: f.sameHandle,
    revisions: f.revisions,
    forgeriesRefused: f.forgeriesRefused,
    refusedField: f.refusedField,
    evidenceMissing: f.missing,
  };
}
