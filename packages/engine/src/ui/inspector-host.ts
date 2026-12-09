// The development inspector's panel on the game's UI (crates/og-runtime/src/
// author/inspector): at each platform pump, the values the runtime built since
// the last (og_engine_inspector_panel) go to the TSX panel a development bundle
// registered (src/ui/inspector.tsx), mounted at the `system` layer while the
// inspector is open and unmounted when it closes; the panel's events go back
// through og_engine_inspector_event.

import type { World } from "@origingame/engine";
import { abi } from "../runtime/host.ts";
import { PENDING_INSPECTOR, pendingBits } from "../runtime/frame-header.ts";
import { isFrameHeaderActive } from "../runtime/ui-sync.ts";
import { decodeWire, encodeWire } from "../runtime/wire.ts";
import { worldFor } from "../runtime/world.ts";
import { mount } from "./index.ts";
import { inspector } from "./rt.ts";
import { createSignal } from "./signals.ts";
import type { UiChild } from "./types.ts";

const panels = new Map<number, { set: (values: unknown) => void; unmount: () => void }>();

export function pumpInspector(engine: number): void {
  const Panel = inspector.panel;
  if (!Panel) return;
  if (isFrameHeaderActive() && (pendingBits() & PENDING_INSPECTOR) === 0) return;
  const update = decodeWire<{ changed: boolean; values: unknown }>(abi().og_engine_inspector_panel(engine));
  if (!update.changed) return;
  const open = panels.get(engine);
  if (update.values === null) {
    open?.unmount();
    panels.delete(engine);
    return;
  }
  const values = update.values;
  if (open) return open.set(values);
  const signal = createSignal<unknown>(values, { equals: false });
  const send = (e: unknown) => { abi().og_engine_inspector_event(engine, encodeWire(e)); };
  const props = { values: signal, send } as never;
  const unmount = mount(worldFor(engine) as unknown as World, Panel as (props: never) => UiChild, props, { layer: "system" });
  panels.set(engine, { set: (v) => signal.set(v), unmount });
}

export function disposeInspector(engine: number): void {
  const open = panels.get(engine);
  if (!open) return;
  panels.delete(engine);
  try { open.unmount(); } catch { /* engine is being torn down */ }
}
