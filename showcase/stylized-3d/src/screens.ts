import { defineScreenStack } from "@origingame/engine/ui/controls";

/** Screen stack: title, active play, pause, slice-cleared results, and workshop capture mode. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    workshop: { world: "run", maps: [], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.5, 0.4], lowpass: [0, 900, 700] } },
    cleared: { maps: ["menu"], mix: { fade: 0.35, volume: [1, 0.72, 0.55], lowpass: [0, 0, 0] } },
  },
  pause: { from: "playing", open: "paused" },
});
