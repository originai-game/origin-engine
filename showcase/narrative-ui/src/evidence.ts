import { defineSystem, og, type World } from "@origingame/engine";
import { Archive, Evidence } from "./schema/evidence.ts";
import { Investigation, popcount } from "./state.ts";

/** The evidence table: every clue, artifact and note the folio can hold. */
export const EVIDENCE_TABLE = "base/tables/evidence";

export type EvidenceKind = "clue" | "artifact" | "note";

export interface EvidenceEntry {
  readonly id: string;
  readonly kind: EvidenceKind;
  readonly bit: number;
  readonly title: string;
  readonly body: string;
  readonly icon: string;
  /** The name key of the archive it was first traced to, or "". */
  readonly archive: string;
}

/** The table's rows of one kind, in authored order. */
function evidenceOf(world: World, kind: EvidenceKind): EvidenceEntry[] {
  const rows = og.table.rows(world, EVIDENCE_TABLE);
  if (!rows.ok) return [];
  const out: EvidenceEntry[] = [];
  for (const row of rows.value) {
    const value = og.table.get(world, row, Evidence);
    const name = og.table.name(world, row);
    if (!value.ok || !name.ok || value.value.kind !== kind) continue;
    const shelf = value.value.traces.length > 0 ? og.table.get(world, value.value.traces[0]!, Archive) : null;
    const archive = shelf && shelf.ok ? shelf.value.name : "";
    out.push({ id: name.value.id, kind, bit: value.value.bit, title: value.value.title, body: value.value.body, icon: value.value.icon, archive });
  }
  return out;
}

/** The mask of Investigation that holds a kind. */
function maskOf(inv: { clueMask: number; artifactMask: number; noteMask: number }, kind: EvidenceKind): number {
  return kind === "clue" ? inv.clueMask : kind === "artifact" ? inv.artifactMask : inv.noteMask;
}

/** What the folio holds of a kind. */
export function heldEvidence(world: World, kind: EvidenceKind): EvidenceEntry[] {
  const inv = world.resource(Investigation);
  if (!inv.ok) return [];
  const mask = maskOf(inv.value, kind);
  return evidenceOf(world, kind).filter((e) => (mask & e.bit) !== 0);
}

/** Loads the table and gives the inspector what the case starts with (its `carried` rows). */
export function startEvidence(world: World): void {
  const loaded = og.table.load(world, EVIDENCE_TABLE, Evidence);
  if (!loaded.ok) throw new Error(loaded.reason);
  const inv = world.resource(Investigation);
  if (!inv.ok) return;
  inv.value.clueMask = 0;
  inv.value.artifactMask = 0;
  inv.value.noteMask = 0;
  const rows = og.table.rows(world, EVIDENCE_TABLE);
  if (rows.ok) {
    for (const row of rows.value) {
      const e = og.table.get(world, row, Evidence);
      if (e.ok && e.value.carried !== 0) record(inv.value, e.value.kind as EvidenceKind, e.value.bit);
    }
  }
}

function record(inv: { clueMask: number; clueCount: number; artifactMask: number; artifactCount: number; noteMask: number }, kind: EvidenceKind, bit: number): boolean {
  const before = maskOf(inv, kind);
  if ((before & bit) !== 0) return false;
  if (kind === "clue") {
    inv.clueMask = (inv.clueMask | bit) >>> 0;
    inv.clueCount = popcount(inv.clueMask);
  } else if (kind === "artifact") {
    inv.artifactMask = (inv.artifactMask | bit) >>> 0;
    inv.artifactCount = popcount(inv.artifactMask);
  } else {
    inv.noteMask = (inv.noteMask | bit) >>> 0;
  }
  return true;
}

/** Folio facts for tests. */
export function evidenceFacts(world: World) {
  const inv = world.resource(Investigation);
  return {
    clueMask: inv.ok ? inv.value.clueMask : 0,
    clueCount: inv.ok ? inv.value.clueCount : 0,
    artifactMask: inv.ok ? inv.value.artifactMask : 0,
    artifactCount: inv.ok ? inv.value.artifactCount : 0,
    noteMask: inv.ok ? inv.value.noteMask : 0,
    evidenceRows: evidenceOf(world, "clue").length + evidenceOf(world, "artifact").length + evidenceOf(world, "note").length,
  };
}

/**
 * Files what the dialogue hands over (its `evidence` events name a table row) and what an
 * inspected hotspot reveals, and makes the reliquary glint when an artifact joins the folio.
 */
export const EvidenceLedger = defineSystem(
  "EvidenceLedger",
  { reads: [og.StoryEvent, og.FlowInspected], access: { resourcesWrite: [Investigation] }, writes: [og.Model, og.Mesh] },
  (_q, _time, world) => {
    const inv = world.resource(Investigation);
    if (!inv.ok) return;
    const found: string[] = [];
    for (const ev of world.events(og.StoryEvent)) if (ev.name === "evidence") found.push(ev.arg);
    for (const ev of world.events(og.FlowInspected)) if (ev.hotspot === "lamp") found.push("sanctum");
    for (const id of found) {
      const row = og.table.row(world, EVIDENCE_TABLE, id);
      og.assert.always(row.ok, "every evidence the story names is a table row", { id });
      if (!row.ok) continue;
      const e = og.table.get(world, row.value, Evidence);
      if (!e.ok) continue;
      const kind = e.value.kind as EvidenceKind;
      if (!record(inv.value, kind, e.value.bit)) continue;
      og.assert.each(kind, true, "evidence of every kind is filed");
      og.assert.reachable("evidence filed in the folio", { id });
      if (kind === "artifact") {
        const reliquary = world.find("vault-reliquary");
        if (reliquary !== null) og.tween.flash(world, { entity: reliquary, color: { r: 1, g: 0.8, b: 0.45 }, amount: 0.3, duration: 0.45 });
      }
    }
  },
);
