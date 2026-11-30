import { defineComponent, u32 } from "@origingame/engine/schema";

export const CollectibleRow = defineComponent("CollectibleRow", {
  maxStack: u32(10),
  score: u32(100),
});
