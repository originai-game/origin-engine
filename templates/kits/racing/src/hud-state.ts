import { og, type World } from "@origingame/engine";

export interface RacingPresentation {
  distance: number;
  finish: number;
  speed: number;
  damage: number;
  damageMax: number;
  ended: number;
}
export const racingHud = (world: World) => og.ui.scope(world, "kit").writable<RacingPresentation>("racing", {
  distance: 0, finish: 500, speed: 0, damage: 0, damageMax: 3, ended: 0,
});
