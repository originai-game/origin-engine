import { og, type World } from "@origingame/engine";

export interface StrategyPresentation {
  gold: number;
  turn: number;
  lane: number;
  lanes: { id: string; front: number; reserves: number }[];
  ended: number;
}
export const strategyHud = (world: World) => og.ui.scope(world, "kit").writable<StrategyPresentation>("strategy", {
  gold: 6, turn: 0, lane: 1,
  lanes: [{ id: "North", front: 3, reserves: 0 }, { id: "Center", front: 3, reserves: 0 }, { id: "South", front: 3, reserves: 0 }],
  ended: 0,
});
