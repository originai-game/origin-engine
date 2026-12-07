import { abi, words } from "./host.ts";
import { SCRATCH_LEN, setDirtyFieldMask } from "./frame-header.ts";
import { decodeComponentField, encodeComponentField } from "./record-bytes.ts";
import { type Result } from "./result.ts";
import { rt } from "./state.ts";
import { decodeWire } from "./wire.ts";
import type { ComponentLayout, PackedLayoutField } from "../../types/index.d.ts";

/** What `og_engine_component_id` answers for a name the world has not registered as a component. */
const NO_COMPONENT = 4294967295;

/** Component numbers by engine and name (`og_engine_component_id`), good for one layout epoch. */
const componentIds = new Map<number, Map<string, number>>();

/** A component's number in an engine's world; NO_COMPONENT while the world has not registered it. */
export function componentId(engine: number, name: string): number {
  let ids = componentIds.get(engine);
  if (!ids) componentIds.set(engine, (ids = new Map()));
  let id = ids.get(name);
  if (id === undefined) {
    id = abi().og_engine_component_id(engine, name);
    // An unregistered name is asked for again: a later use may register it.
    if (id !== NO_COMPONENT) ids.set(name, id);
  }
  return id;
}

// ── components as packed records ──────────────────────────────────────────
//
// world.get and world.set cross as the component's packed bytes in the
// shared buffer, read and written here field by field
// (runtime/record-bytes.ts), with the component named by its number. Only
// what the bytes answer exactly as the engine's wire codec does goes this way:
// every refusal, and every value the wire codec carries differently, is left to
// og_world_get and og_world_set, so a Result reads the same either way.

/** A component's packed layout in one engine (`og_engine_component_layout`). */
interface ComponentRecord {
  readonly id: number;
  readonly epoch: number;
  /** In the order world.get answers them: by name (matching Layout field indices for 64-bit mask). */
  readonly fields: readonly PackedLayoutField[];
  readonly byName: ReadonlyMap<string, { readonly index: number; readonly field: PackedLayoutField }>;
}

/** Per engine, per component: its record, or null for one only the wire codec reads (an ease field). */
const componentRecords = new Map<number, Map<string, ComponentRecord | null>>();

/** Layouts were declared again (a new engine, a reload): numbers and offsets may have moved. */
export function forgetComponents(): void {
  componentIds.clear();
  componentRecords.clear();
}

export function componentRecord(engine: number, name: string): ComponentRecord | null {
  let byName = componentRecords.get(engine);
  if (!byName) componentRecords.set(engine, (byName = new Map()));
  const known = byName.get(name);
  if (known !== undefined) return known;
  const answer = decodeWire<Result<ComponentLayout>>(abi().og_engine_component_layout(engine, name));
  // An unregistered name is asked for again: a later use may register it.
  if (!answer.ok) return null;
  const { epoch, id, size, fields } = answer.value;
  const read =
    fields.length <= 64 &&
    fields.every((f) => f.kind !== "ease" && f.name !== "__proto__") &&
    size <= SCRATCH_LEN;
  const byOffset = [...fields].sort((a, b) => a.offset - b.offset);
  const record = read
    ? {
        id,
        epoch,
        fields,
        byName: new Map(byOffset.map((field, index) => [field.name, { index, field }])),
      }
    : null;
  byName.set(name, record);
  return record;
}

/** The component the engine wrote to SCRATCH_OFFSET, as og_world_get's value; undefined when only the wire path reads it. */
export function decodeComponent(c: ComponentRecord): Record<string, unknown> | undefined {
  words();
  const out: Record<string, unknown> = {};
  const fields = c.fields;
  for (let i = 0; i < fields.length; i++) {
    const f = fields[i]!;
    const value = decodeComponentField(rt.scratchView, rt.scratchBytes, f);
    if (value === undefined) return undefined;
    out[f.name] = value;
  }
  return out;
}

/** Writes the fields `value` names to SCRATCH_OFFSET and sets the 64-bit dirty_field_mask in FrameHeader (zero OGWire). */
export function encodeComponent(c: ComponentRecord, value: Record<string, unknown>): boolean {
  words();
  let maskLo = 0;
  let maskHi = 0;
  for (const key in value) {
    const x = value[key];
    // An omitted field keeps its current value.
    if (x === undefined) continue;
    const entry = c.byName.get(key);
    if (!entry || !encodeComponentField(rt.scratchView, rt.scratchBytes, entry.field, x)) return false;
    if (entry.index < 32) maskLo = (maskLo | (1 << entry.index)) >>> 0;
    else maskHi = (maskHi | (1 << (entry.index - 32))) >>> 0;
  }
  setDirtyFieldMask(maskLo, maskHi);
  return true;
}
