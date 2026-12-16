import { defineScreenStack } from "@origingame/engine/ui/controls";

/** The screens: title, live ops, pause hold, and mission-cleared summary. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null },
    paused: { maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.5, 0.4], lowpass: [0, 900, 700] } },
    cleared: { world: "run", maps: ["menu"], mix: null },
  },
  pause: { from: "playing", open: "paused" },
});
