import { og, type World } from "@origingame/engine";

export interface CardPresentation {
  total: number;
  dealer: number;
  draws: number;
  ended: number;
}
export const cardHud = (world: World) => og.ui.scope(world, "kit").writable<CardPresentation>("card", {
  total: 11, dealer: 10, draws: 0, ended: 0,
});
