import { Color, defineComponent, str, u32 } from "@origingame/engine/schema";

/** A relic of the island (base/tables/relics): how many a satchel slot holds, its name and the glow it gives off. */
export const Relic = defineComponent("Relic", { maxStack: u32(), name: str(32), glow: Color() });
