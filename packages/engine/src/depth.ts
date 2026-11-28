// The `custom` member of `debug` (IDL): a publish build's debug view is none.

import type { Custom } from "./generated/calls.ts";
import { abi } from "./runtime/host.ts";

export const debugCustom: Custom["debug"] = {
  // A publish build answers og_debug_view with "none".
  view: (world) => abi().og_debug_view(world.id) || "none",
};
