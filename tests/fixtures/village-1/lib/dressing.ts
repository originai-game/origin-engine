import type { file } from "@origingame/engine/author";

type Scatter = Parameters<typeof file.scatter>[0];
/** One part of the valley's scatter, its kinds counted from 0 (content/scatter/valley.ts joins them). */
export interface Dressing {
  kinds: Scatter["kinds"][number][];
  points?: NonNullable<Scatter["points"]>[number][];
  layers?: NonNullable<Scatter["layers"]>[number][];
  stands?: NonNullable<Scatter["stands"]>[number][];
  roads?: NonNullable<Scatter["roads"]>;
}
