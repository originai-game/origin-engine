import { defineComponent, u32 } from "@origingame/engine/schema";

export const Item = defineComponent("Item", { maxStack: u32(1) });
