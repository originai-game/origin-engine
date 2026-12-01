import type { World } from "@origingame/engine";
import { For, Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Button,
  RhythmChain,
  RhythmJudgement,
  RhythmScoreHud,
  RhythmSongProgress,
  StatBar,
} from "@origingame/engine/ui/components";
import { rhythmHud, type RhythmPresentation } from "./hud-state.ts";
import { sendRhythmUi } from "./kit.ts";

export function RhythmHud(props: { world: World; state: () => RhythmPresentation; class?: string }) {
  const s = props.state;
  const judgeLabel = () => (s().judgementKey ? t(s().judgementKey) : "");

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="vitals" fallbackZone="top-start" class="w-full max-w-pane-xs">
        <View class="@container w-full p-2 bg-surface rounded-panel flex-col gap-1.5">
          <StatBar
            name={t("kit.rhythm.life")}
            value={s().life}
            max={s().lifeMax}
            kind="health"
            icon="heart"
            showValue={false}
          />
          <StatBar
            name={s().feverActive ? t("kit.rhythm.feverActive") : t("kit.rhythm.fever")}
            value={s().fever}
            max={100}
            kind="mana"
            icon="bolt"
            showValue={false}
          />
          <View class="flex-row items-center justify-between gap-1">
            <RhythmChain
              multiplier={s().multiplier}
              step={s().chainStep}
              steps={s().chainSteps}
              hit={s().chainHit}
            />
            <Show when={s().feverReady}>
              <View class="pointer-events-auto">
                <Button
                  id="rhythm-fever-btn"
                  variant="primary"
                  size="sm"
                  label={t("kit.rhythm.feverReady")}
                  onPress={() => sendRhythmUi(props.world, "fever", 0)}
                >
                  <Text class="text-caption font-bold">{t("kit.rhythm.feverReady")}</Text>
                </Button>
              </View>
            </Show>
          </View>
        </View>
      </HudDock>

      <HudDock slot="progress" fallbackZone="top-center" class="w-full max-w-pane-sm">
        <View class="@container w-full">
          <RhythmSongProgress
            value={s().progress}
            elapsed={s().elapsedText}
            length={s().durationText}
          />
        </View>
      </HudDock>

      <HudDock slot="score" fallbackZone="top-end" class="max-w-pane-xs">
        <View class="@container">
          <RhythmScoreHud
            score={s().score}
            accuracy={s().accuracyText}
            grade={s().grade}
          />
        </View>
      </HudDock>

      <HudDock slot="judgement" fallbackZone="center" class="max-w-pane-xs pointer-events-none">
        <RhythmJudgement
          judgement={s().judgement}
          label={judgeLabel()}
          timing={s().timing}
          offset={s().offsetText}
          hit={s().judgeHit}
          combo={s().combo}
          broken={s().broken}
          mark={s().mark}
        />
      </HudDock>

      <HudDock slot="lanes" fallbackZone="bottom-center" class="w-full max-w-pane-sm pointer-events-auto">
        <View class="@container w-full flex-row items-center justify-center gap-2" role="group" label={t("kit.rhythm.songTitle")}>
          <For each={s().lanes} key={(lane) => lane.id}>
            {(lane) => (
              <Button
                id={`rhythm-lane-${lane().index}`}
                class="flex-1 min-w-0"
                size="md"
                variant={lane().held || lane().flashed ? "primary" : "neutral"}
                pressed={lane().held}
                label={t("kit.rhythm.lane", { n: lane().index + 1, key: lane().key })}
                onPress={() => sendRhythmUi(props.world, "tap-lane", lane().index)}
              >
                <Text class="text-base font-bold text-center">{lane().key}</Text>
              </Button>
            )}
          </For>
        </View>
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(rhythmHud(world));
  return <RhythmHud world={world} state={state} />;
}
