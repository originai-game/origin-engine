import type { World } from "@origingame/engine";
import { Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  DamageNumbers,
  StrategyCommands,
  StrategyResources,
  StrategyWave,
  TouchControls,
} from "@origingame/engine/ui/components";
import { shellConfig } from "./shell-config.ts";
import { tdHud, type TdPresentation } from "./hud-state.ts";
import { sendTdUi } from "./kit.ts";

export function StrategyTdHud(props: { world: World; state: () => TdPresentation; class?: string }) {
  const s = props.state;
  const padLabel = () =>
    s().selectedTowerNameKey
      ? t("kit.td.pad.occupied", {
          n: s().selectedPad + 1,
          name: t(s().selectedTowerNameKey),
          tier: s().selectedTowerTier,
        })
      : t("kit.td.pad.empty", { n: s().selectedPad + 1 });

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <HudDock slot="resources" fallbackZone="top-start" class="max-w-pane-sm">
        <StrategyResources
          tier={t("kit.td.tier", { n: s().selectedPad + 1 })}
          resources={[
            {
              id: "gold",
              name: t("kit.td.gold"),
              icon: 0,
              glyph: "coin",
              amount: String(s().gold),
              cap: "",
              rate: "",
              trend: "gain",
              note: "",
              warn: s().gold < 50,
            },
            {
              id: "keep",
              name: t("kit.td.keep"),
              icon: 0,
              glyph: "heart",
              amount: String(s().keepHp),
              cap: String(s().keepMax),
              rate: "",
              trend: s().keepHp <= 3 ? "loss" : "none",
              note: "",
              warn: s().keepHp <= 3,
            },
            {
              id: "kills",
              name: t("kit.td.kills"),
              icon: 0,
              glyph: "skull",
              amount: String(s().kills),
              cap: "",
              rate: "",
              trend: "none",
              note: "",
              warn: false,
            },
          ]}
        />
      </HudDock>

      <HudDock slot="waves" fallbackZone="top-end" class="max-w-pane-xs">
        <StrategyWave
          wave={s().wave}
          waves={s().waves}
          name={t(s().waveNameKey)}
          icon={0}
          phase={s().phase}
          next={s().phase === "countdown" ? s().countdownSec : -1}
          nextTotal={s().countdownTotal}
          warnAt={3}
          finalWave={s().wave >= s().waves}
          enemies={[
            {
              id: "main",
              name: t(s().waveEnemyKey),
              icon: s().waveBoss ? "crown" : "skull",
              count: s().waveEnemyCount,
              boss: s().waveBoss,
              scouted: true,
            },
          ]}
          canCallEarly={s().canCallEarly}
          reward={t("kit.td.bonus", { gold: s().earlyBonus })}
          onCallEarly={() => sendTdUi(props.world, "send-wave")}
        />
      </HudDock>

      <DamageNumbers hits={s().hits} />

      <HudDock slot="commands" fallbackZone="bottom-end" class="w-pane-xs max-w-full">
        <View class="w-full flex-col items-end gap-y-1">
          <View class="px-2.5 py-1 bg-surface rounded-panel">
            <Text class="text-caption font-semibold text-fg whitespace-nowrap">{padLabel()}</Text>
          </View>
          <StrategyCommands
            class="w-full"
            focused=""
            commands={s().commands.map((c) => ({
              id: c.id,
              name: t(c.nameKey),
              icon: 0,
              glyph: c.glyph,
              key: c.key,
              action: "",
              enabled: c.enabled,
              affordable: c.affordable,
              cost: c.cost,
              costIcon: 0,
              cooldown: 0,
              time: "",
              active: c.active,
              detail: c.detailKey ? t(c.detailKey) : "",
              cooldownText: "",
              readyText: "",
              reason: c.reasonKey
                ? c.reasonKey === "kit.td.reason.gold"
                  ? t(c.reasonKey, { cost: c.reasonCost })
                  : t(c.reasonKey)
                : "",
            }))}
            onCommand={(_, id) => sendTdUi(props.world, id)}
          />
        </View>
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(tdHud(world));
  return <StrategyTdHud world={world} state={state} />;
}

export function renderKitTouch(world: World) {
  const state = useStore(tdHud(world));
  return (
    <TouchControls
      id="kit-touch"
      move="kit.pan"
      actions={[
        {
          id: "wave",
          action: "kit.sendWave",
          label: t("kit.td.touch.wave"),
          icon: "play",
          role: "primary",
          disabled: !state().canCallEarly,
        },
        {
          id: "nextPad",
          action: "kit.padNext",
          label: t("kit.td.touch.nextPad"),
          icon: "chevronRight",
          role: "quick",
        },
      ]}
      always={shellConfig.input === "touch"}
    />
  );
}
