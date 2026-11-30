import type { UiChild } from "@origingame/engine/ui";
import { KitGameOverScreen, KitResultsScreen } from "./kit-routes.tsx";

// Project-owned screens installed by og add screen or a gameplay kit.
// The shell mounts these routes on its menu layer; shell_show:<name> opens one
// through the same intent path as menu buttons. Keep literal properties so
// `og add screen` can append additional screens cleanly.
export default {
  "results": () => <KitResultsScreen />,
  "game-over": () => <KitGameOverScreen />,
} as Record<string, () => UiChild>;
