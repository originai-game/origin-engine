import { defineScreenStack } from "@origingame/engine/ui/controls";

/** The screens: the title over its own shot of the besieged wall, play, and the pause menu that holds the world. */
export const screens = defineScreenStack<string>({
  id: "ui",
  state: "session",
  initial: "title",
  screens: {
    title: { world: "run", maps: ["menu"], mix: null, camera: "cam/title" },
    playing: { world: "run", above: "hold", maps: ["session", "gameplay"], mix: null, lock: true, hud: true },
    paused: { hud: false, maps: ["menu"], mix: { fade: 0.25, volume: [1, 0.6, 0.4], lowpass: [0, 900, 700] } },
  },
  pause: { from: "playing", open: "paused" },
});
