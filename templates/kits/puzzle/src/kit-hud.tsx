import type { UiReadable, World } from "@origingame/engine";
import { For, Text, View } from "@origingame/engine/ui";
import { HudHint, HudOutcome, mountPlayingHud } from "./kit-hud-layout.tsx";
import { puzzleHud, type PuzzlePresentation } from "./hud-state.ts";

export function PuzzleHud(props: { state: () => PuzzlePresentation }) {
  return <>
    <View class="absolute top-4 left-4 p-3 flex-row items-baseline gap-x-2 bg-surface rounded-panel" label="Move count">
      <Text class="text-4xl font-bold tabular-nums">{props.state().moves}</Text>
      <Text class="text-caption">MOVES</Text>
    </View>
    <View class="absolute top-4 right-4 p-3 gap-y-2 bg-surface rounded-panel" label="Warehouse objectives">
      <Text class="font-bold">CRATES ON GOALS · {props.state().goals.filter((goal) => goal.occupied).length} / {props.state().goals.length}</Text>
      <For each={props.state().goals} key={(goal) => goal.id}>{(goal) =>
        <View class="flex-row items-center gap-x-2">
          <View class="size-4 rounded-control bg-well data-done:bg-success" data-done={goal().occupied} />
          <Text class="text-caption">{goal().id} · {goal().occupied ? "Crate placed" : "Empty"}</Text>
        </View>
      }</For>
    </View>
    <HudHint>WASD move and push · Put both gold crates on green goals. Crates cannot be pulled.</HudHint>
    <HudOutcome text={props.state().won ? `Warehouse cleared in ${props.state().moves} moves!` : ""} />
  </>;
}

export function mountKitHud(world: World, shellView: UiReadable<string>) {
  mountPlayingHud(world, shellView, puzzleHud(world), (state) => <PuzzleHud state={state} />);
}
