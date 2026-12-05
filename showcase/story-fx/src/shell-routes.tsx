import type { UiChild } from "@origingame/engine/ui";

// Project-owned screens installed by og add screen. The shell mounts these
// routes on its menu layer; shell_show:<name> opens one through the same intent
// path as menu buttons. Replace a route's render function to supply live props.
export default {} as Record<string, () => UiChild>;
