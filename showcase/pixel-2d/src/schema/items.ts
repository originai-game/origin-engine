// The item table's record (content/items.ts): how many of an item one slot holds and its name.
import { defineComponent, str, u32 } from "@origingame/engine/schema";

export const ItemRow = defineComponent("ItemRow", { maxStack: u32(), name: str(32) });
