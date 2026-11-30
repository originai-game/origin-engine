import { og, type World } from "@origingame/engine";

export interface PlatformerPresentation {
  coins: number;
  coinGoal: number;
  jumps: number;
  ended: number;
}
export const platformerHud = (world: World) => og.ui.scope(world, "kit").writable<PlatformerPresentation>("platformer", {
  coins: 0, coinGoal: 3, jumps: 0, ended: 0,
});
