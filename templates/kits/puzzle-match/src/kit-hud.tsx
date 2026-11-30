import type { World } from "@origingame/engine";
import { For, Text, View } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { HudHint, HudOutcome, playingHud } from "./kit-hud-layout.tsx";
import { puzzleHud, type PuzzlePresentation } from "./hud-state.ts";

export function PuzzleHud(props: { state: () => PuzzlePresentation; class?: string }) {
  return <View class={`@container text-fg ${props.class ?? ""}`}>
    <HudDock slot="moves" fallbackZone="top-start" class="max-w-pane-xs"><View class="@container p-3 flex-row items-baseline gap-x-2 bg-surface rounded-panel" label="Move count">
      <Text class="text-4xl font-bold tabular-nums">{props.state().moves}</Text>
      <Text class="text-caption">MOVES</Text>
    </View></HudDock>
    <HudDock slot="objectives" class="max-w-pane-xs"><View class="@container p-3 gap-y-2 bg-surface rounded-panel" label="Warehouse objectives">
      <Text class="font-bold">CRATES ON GOALS · {props.state().goals.filter((goal) => goal.occupied).length} / {props.state().goals.length}</Text>
      <For each={props.state().goals} key={(goal) => goal.id}>{(goal) =>
        <View class="flex-row items-center gap-x-2">
          <View class="size-xs rounded-control bg-well data-done:bg-success" data-done={goal().occupied} />
          <Text class="text-caption">{goal().id} · {goal().occupied ? "Crate placed" : "Empty"}</Text>
        </View>
      }</For>
    </View></HudDock>
    <HudHint>WASD move and push · Put both gold crates on green goals. Crates cannot be pulled.</HudHint>
    <HudOutcome text={props.state().won ? `Warehouse cleared in ${props.state().moves} moves!` : ""} />
  </View>;
}

export function renderKitHud(world: World) {
  return playingHud(puzzleHud(world), (state) => <PuzzleHud state={state} />);
}
