import { bool, Color, defineComponent, f32, str, TableRow } from "@origingame/engine/schema";

/** A wayshrine of the island (base/tables/shrines): its name, where it stands, the relic that kindles it, where that relic lies (streamed in as the explorer nears it, or lying in the open) and its flame's colour. */
export const Wayshrine = defineComponent("Wayshrine", { name: str(32), x: f32(), z: f32(), relic: TableRow(), cacheX: f32(), cacheZ: f32(), streamed: bool(), flame: Color() });
