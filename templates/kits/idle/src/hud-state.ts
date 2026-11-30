import { og, type World } from "@origingame/engine";

export interface IdlePresentation {
  coins: number;
  goal: number;
  generators: number;
  clicks: number;
  nextCost: number;
  won: boolean;
}
export const idleHud = (world: World) => og.ui.scope(world, "kit").writable<IdlePresentation>("idle", {
  coins: 0, goal: 100, generators: 0, clicks: 0, nextCost: 5, won: false,
});
