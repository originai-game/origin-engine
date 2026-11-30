import { og, type World } from "@origingame/engine";

export interface RhythmPresentation {
  elapsed: number;
  duration: number;
  hits: number;
  misses: number;
  total: number;
  nextKey: string;
  untilNext: number;
  lanes: { id: string; key: string; held: boolean }[];
  ended: number;
}
export const rhythmHud = (world: World) => og.ui.scope(world, "kit").writable<RhythmPresentation>("rhythm", {
  elapsed: 0, duration: 11.16, hits: 0, misses: 0, total: 16, nextKey: "A", untilNext: 2,
  lanes: ["A", "S", "W", "D"].map((key) => ({ id: key, key, held: false })), ended: 0,
});
