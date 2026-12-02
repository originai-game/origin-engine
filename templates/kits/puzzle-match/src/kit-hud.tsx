import type { World } from "@origingame/engine";
import { Show, Text, View, formatNumber, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Combo,
  DamageNumbers,
  Panel,
  PuzzleBoosters,
  PuzzleGoals,
} from "@origingame/engine/ui/components";
import { STAR_MAX_SCORE, TARGET_SCORE } from "./board.ts";
import {
  puzzleFxHud,
  puzzleHud,
  sendPuzzleUi,
  type PuzzleFxPresentation,
  type PuzzlePresentation,
} from "./hud-state.ts";

const GOAL_STARS = [
  { id: "s1", at: TARGET_SCORE / STAR_MAX_SCORE },
  { id: "s2", at: 0.82 },
  { id: "s3", at: 1 },
] as const;

export function PuzzleHud(props: {
  state: () => PuzzlePresentation;
  fx: () => PuzzleFxPresentation;
  onBooster: (id: string) => void;
  class?: string;
}) {
  const s = props.state;
  const fx = props.fx;
  const lowMoves = () => s().movesLeft <= 3;

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="goals" fallbackZone="top-center" class="w-pane-lg max-w-full">
        <PuzzleGoals
          class="w-full"
          counter="moves"
          moves={s().movesLeft}
          seconds={0}
          low={lowMoves()}
          score={s().score}
          progress={s().progress}
          stars={GOAL_STARS}
          goals={[
            {
              id: "ice",
              icon: "drop",
              label: t("kit.puzzle.goal.ice"),
              left: s().iceLeft,
              done: s().iceLeft === 0,
            },
            {
              id: "score",
              icon: "star",
              label: t("kit.puzzle.goal.score"),
              left: Math.max(0, s().target - s().score),
              done: s().score >= s().target,
            },
          ]}
        />
      </HudDock>

      <Show when={s().bestScore > 0}>
        <HudDock slot="best" fallbackZone="bottom-start" class="max-w-pane-xs">
          <Panel variant="tight" class="w-auto">
            <Text class="text-xs font-semibold tabular-nums text-fg-muted whitespace-nowrap">
              {t("kit.puzzle.best", { best: formatNumber(s().bestScore) })}
            </Text>
          </Panel>
        </HudDock>
      </Show>

      <HudDock slot="boosters" fallbackZone="bottom-center" class="max-w-pane-sm">
        <PuzzleBoosters
          armed={s().armedBooster}
          boosters={[
            {
              id: "hammer",
              icon: "bomb",
              name: t("kit.puzzle.booster.hammer"),
              count: s().hammerCount,
              available: s().canUseBooster && s().hammerCount > 0,
            },
            {
              id: "shuffle",
              icon: "swap",
              name: t("kit.puzzle.booster.shuffle"),
              count: s().shuffleCount,
              available: s().canUseBooster && s().shuffleCount > 0,
            },
          ]}
          onChoose={(_ev, key) => {
            if (key) props.onBooster(key);
          }}
        />
      </HudDock>

      <Show when={fx().comboCount > 0}>
        <HudDock slot="combo" fallbackZone="bottom-end" class="max-w-pane-xs">
          <Combo
            count={fx().comboCount}
            multiplier={fx().comboMultiplier}
            remaining={fx().comboRemaining}
            state={fx().comboState}
            label={t("kit.puzzle.combo")}
            hideWhenIdle={false}
          />
        </HudDock>
      </Show>

      <Show when={s().shuffled || s().armedBooster === "hammer"}>
        <HudDock slot="banner" fallbackZone="floating" class="items-center justify-center">
          <Panel variant="tight" class="w-auto items-center">
            <Text class="text-sm font-bold text-fg whitespace-nowrap" role="status">
              {s().shuffled ? t("kit.puzzle.shuffled") : t("kit.puzzle.armedHammer")}
            </Text>
          </Panel>
        </HudDock>
      </Show>

      <DamageNumbers hits={fx().hits} />
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(puzzleHud(world));
  const fx = useStore(puzzleFxHud(world));
  return <PuzzleHud state={state} fx={fx} onBooster={(id) => sendPuzzleUi(world, "booster", id)} />;
}
