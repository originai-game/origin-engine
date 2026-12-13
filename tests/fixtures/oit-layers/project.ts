// A test fixture, not a template: the linked-list transparency at and past
// its layers, over-bright light and smoke in front of and behind fires, for frame review on
// a GPU (src/scene.ts). Entries beside the default: src/msaa.ts (4x MSAA),
// src/weighted.ts (the weighted mode) and src/deep.ts (32 layers a pixel).
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "OIT layers fixture",
  "id": "oit-layers",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
