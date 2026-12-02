import type { World } from "@origingame/engine";
import { For, Show, Text, View, t, useStore, useViewport } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Button,
  Panel,
  RhythmChain,
  RhythmGauge,
  RhythmJudgement,
  RhythmScoreHud,
  RhythmSongPlate,
  RhythmSongProgress,
  RhythmTiming,
} from "@origingame/engine/ui/components";
import { rhythmHud, type RhythmPresentation } from "./hud-state.ts";
import { sendRhythmUi } from "./kit.ts";

export function RhythmHud(props: { world: World; state: () => RhythmPresentation; class?: string }) {
  const s = props.state;
  const viewport = useViewport();
  const judgeLabel = () => (s().judgementKey ? t(s().judgementKey) : "");
  const isCompactHeight = () => viewport().breakpoint === "phoneLandscape";
  const isNarrow = () => viewport().breakpoint === "phonePortrait";

  // Deduplicate pointerDown (zero-latency tap/hold) from subsequent Button onPress click.
  const activePointers = [false, false, false, false];
  const handledByPointer = [false, false, false, false];

  const onLaneDown = (lane: number) => {
    activePointers[lane] = true;
    handledByPointer[lane] = true;
    sendRhythmUi(props.world, "lane-down", lane);
  };
  const onLaneUp = (lane: number) => {
    if (!activePointers[lane]) return;
    activePointers[lane] = false;
    sendRhythmUi(props.world, "lane-up", lane);
  };
  const onLanePress = (lane: number) => {
    if (handledByPointer[lane]) {
      handledByPointer[lane] = false;
      return;
    }
    sendRhythmUi(props.world, "tap-lane", lane);
  };

  const timingCounts = () => [
    { id: "perfect", judgement: "perfect", label: t("kit.rhythm.judge.perfect"), count: s().counts.perfect },
    { id: "great", judgement: "great", label: t("kit.rhythm.judge.great"), count: s().counts.great },
    { id: "good", judgement: "good", label: t("kit.rhythm.judge.good"), count: s().counts.good },
    { id: "miss", judgement: "miss", label: t("kit.rhythm.judge.miss"), count: s().counts.miss },
  ];

  const gaugeHeightClass = () => (isCompactHeight() ? "h-28 max-h-full" : isNarrow() ? "h-32 max-h-full" : "h-44 max-h-full");

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="song" fallbackZone="top-start" class="max-w-pane-xs">
        <RhythmSongPlate
          title={t("kit.rhythm.songTitle")}
          artist={t("kit.rhythm.artist")}
          bpm="120"
          jacket={0}
          tier="normal"
          chart={t("kit.rhythm.chartName")}
          rating={6}
          modifiers={s().feverActive ? [{ id: "fever", label: t("kit.rhythm.feverActive") }] : []}
        />
      </HudDock>

      <HudDock slot="progress" fallbackZone="top-center" class="w-full max-w-pane-sm">
        <RhythmSongProgress
          value={s().progress}
          elapsed={s().elapsedText}
          length={s().durationText}
        />
      </HudDock>

      <HudDock slot="score" fallbackZone="top-end" class="max-w-pane-xs">
        <RhythmScoreHud
          score={s().score}
          accuracy={s().accuracyText}
          grade={s().grade}
          best={s().bestScore}
        />
      </HudDock>

      <HudDock slot="gauges" fallbackZone="floating" class="pointer-events-none">
        <View class="size-full flex-row items-center justify-between pointer-events-none">
          <View class={gaugeHeightClass()}>
            <RhythmGauge
              kind="life"
              side="start"
              value={s().life / Math.max(1, s().lifeMax)}
              danger={s().life > 0 && s().life <= 30}
              failed={s().life === 0}
              ready={false}
              key=""
            />
          </View>
          <View class="flex-col items-center gap-1.5 max-h-full pointer-events-none">
            <View class={gaugeHeightClass()}>
              <RhythmGauge
                kind="fever"
                side="end"
                value={s().fever / 100}
                danger={false}
                failed={false}
                ready={s().feverReady || s().feverActive}
                key={s().feverKey}
              />
            </View>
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

      <HudDock slot="timing" fallbackZone="bottom-start" class="max-w-pane-xs">
        <Show when={!isCompactHeight()}>
          <RhythmTiming
            counts={timingCounts()}
            hits={s().timingHits}
          />
        </Show>
      </HudDock>

      <HudDock slot="lanes" fallbackZone="bottom-center" class="w-full max-w-pane-sm pointer-events-auto">
        <Panel
          variant="tight"
          class="w-full"
          bodyClass="flex-row items-center justify-center gap-2"
        >
          <For each={s().lanes} key={(lane) => lane.id}>
            {(lane) => (
              <View
                class="flex-1 min-w-0"
                onPointerDown={() => onLaneDown(lane().index)}
                onPointerUp={() => onLaneUp(lane().index)}
                onPointerLeave={() => onLaneUp(lane().index)}
              >
                <Button
                  id={`rhythm-lane-${lane().index}`}
                  class="w-full min-w-0"
                  size={isCompactHeight() ? "sm" : "md"}
                  variant={lane().held || lane().flashed ? "primary" : "neutral"}
                  pressed={lane().held}
                  label={t("kit.rhythm.lane", { n: lane().index + 1, key: lane().key })}
                  onPress={() => onLanePress(lane().index)}
                >
                  <Text class="text-base font-bold text-center">{lane().key}</Text>
                </Button>
              </View>
            )}
          </For>
        </Panel>
      </HudDock>

      <HudDock slot="chain" fallbackZone="bottom-end" class="max-w-pane-xs">
        <RhythmChain
          multiplier={s().multiplier}
          step={s().chainStep}
          steps={s().chainSteps}
          hit={s().chainHit}
        />
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(rhythmHud(world));
  return <RhythmHud world={world} state={state} />;
}
