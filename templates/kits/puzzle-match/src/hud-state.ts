import { og, type World } from "@origingame/engine";

export interface PuzzlePresentation {
  moves: number;
  goals: { id: string; occupied: boolean }[];
  won: boolean;
}
export const puzzleHud = (world: World) => og.ui.scope(world, "kit").writable<PuzzlePresentation>("puzzle", {
  moves: 0, goals: [{ id: "North goal", occupied: false }, { id: "South goal", occupied: false }], won: false,
});
