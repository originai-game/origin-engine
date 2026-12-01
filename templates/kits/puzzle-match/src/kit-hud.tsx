import type { World } from "@origingame/engine";
import { Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { Combo, DamageNumbers, ProgressBar } from "@origingame/engine/ui/components";
import { puzzleHud, type PuzzlePresentation } from "./hud-state.ts";

export function PuzzleHud(props: { state: () => PuzzlePresentation; class?: string }) {
  const s = props.state;
  const lowMoves = () => s().movesLeft <= 3;
  const barTone = () => (s().score >= s().target ? "success" : s().comboCount >= 2 ? "info" : "primary");

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="moves" fallbackZone="top-start" class="max-w-pane-xs">
        <View
          class="@container px-3 py-2 bg-surface rounded-panel flex-row items-baseline gap-2"
          label={t("kit.puzzle.moves")}
        >
          <Text
            class="text-2xl font-bold tabular-nums text-fg data-low:text-danger"
            data-low={lowMoves()}
          >
            {s().movesLeft}
          </Text>
          <Text class="text-xs font-semibold uppercase text-fg-muted whitespace-nowrap">
            {t("kit.puzzle.moves")}
          </Text>
        </View>
      </HudDock>

      <HudDock slot="score" fallbackZone="top-center" class="w-full max-w-pane-sm">
        <ProgressBar
          value={s().progress}
          label={t("kit.puzzle.score")}
          valueText={t("kit.puzzle.scoreProgress", { score: s().score, target: s().target })}
          showValue={true}
          tone={barTone()}
        />
      </HudDock>

      <Show when={s().comboCount > 0}>
        <HudDock slot="combo" fallbackZone="bottom-end" class="max-w-pane-xs">
          <Combo
            count={s().comboCount}
            multiplier={s().comboMultiplier}
            remaining={s().comboRemaining}
            state={s().comboState}
            label={t("kit.puzzle.combo")}
            hideWhenIdle={false}
          />
        </HudDock>
      </Show>

      <Show when={s().shuffled}>
        <HudDock slot="shuffle" fallbackZone="floating" class="items-center justify-center">
          <View class="@container px-4 py-2 bg-surface rounded-panel" role="status">
            <Text class="text-sm font-bold text-fg whitespace-nowrap">
              {t("kit.puzzle.shuffled")}
            </Text>
          </View>
        </HudDock>
      </Show>

      <HudDock slot="hint" fallbackZone="bottom-center" class="max-w-pane-md">
        <View class="@container px-3 py-1.5 bg-surface rounded-panel">
          <Text class="text-xs text-fg-muted text-center">
            {t("kit.puzzle.hint")}
          </Text>
        </View>
      </HudDock>

      <DamageNumbers hits={s().hits} />
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(puzzleHud(world));
  return <PuzzleHud state={state} />;
}
