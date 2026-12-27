// GameDesc.ui's registration reads the world: a component's useRead of a
// story variable, a dialogue view, a flow's transcript or chart, an input
// glyph, a table row or how far loading is passes; a write is still refused.

import { afterEach, expect, it } from "bun:test";
import { abi, bindHost, boundHost, registeringUi, type HostBinding } from "../src/runtime/host.ts";
import { rt } from "../src/runtime/state.ts";
import { SHARED_TOTAL_BYTES } from "../src/runtime/frame-header.ts";
import { SYMBOLS } from "../src/generated/abi.ts";

let restore: (() => void) | null = null;
afterEach(() => {
  restore?.();
  restore = null;
});

function bindMock(): void {
  const prev = boundHost();
  const buffer = new ArrayBuffer(SHARED_TOTAL_BYTES);
  const any = Object.fromEntries(SYMBOLS.map((s) => [s, () => new Uint8Array(0)]));
  const host: HostBinding = {
    name: "test-mock",
    shared: () => ({ buffer, offset: 0 }),
    columns: () => null,
    abi: any as unknown as HostBinding["abi"],
  };
  rt.sharedWords = new Uint32Array(0);
  bindHost(host);
  restore = () => {
    rt.sharedWords = new Uint32Array(0);
    if (prev) bindHost(prev);
    else rt.host = null;
  };
}

it("GameDesc.ui registration reads story, flow, input glyphs, tables and loading, and is refused a write", () => {
  bindMock();
  const errors: string[] = [];
  registeringUi(errors, () => {
    const a = abi() as unknown as Record<string, (...args: unknown[]) => unknown>;
    for (const read of [
      "og_story_get", "og_story_view", "og_flow_history", "og_flow_chart",
      "og_input_glyph", "og_input_glyphs", "og_input_device",
      "og_table_get", "og_table_name", "og_table_row", "og_table_rows", "og_table_missing",
      "og_loading_status", "og_loading_idle",
    ]) {
      a[read](1, 1, "x");
    }
    a.og_story_set(1, "x", new Uint8Array(0));
  });
  expect(errors).toEqual([
    "GameDesc.ui may only register presentation data and read the world: og_story_set is not allowed",
  ]);
});
