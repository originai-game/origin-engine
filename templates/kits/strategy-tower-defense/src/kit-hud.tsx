import type { World } from "@origingame/engine";
import { Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Button,
  DamageNumbers,
  OverheadBars,
  Panel,
  StrategyClock,
  StrategyCommands,
  StrategyResources,
  StrategyTower,
  StrategyWave,
  TouchControls,
} from "@origingame/engine/ui/components";
import { kitForm } from "./kit-config.ts";
import { shellConfig } from "./shell-config.ts";
import { tdHud, type TdPresentation } from "./hud-state.ts";
import { sendTdUi } from "./kit.ts";

const IS_2D = kitForm === "2d";

const TARGET_OPTIONS = [
  { id: 0, key: "kit.td.target.first" },
  { id: 1, key: "kit.td.target.strongest" },
  { id: 2, key: "kit.td.target.closest" },
] as const;

export function StrategyTdHud(props: { world: World; state: () => TdPresentation; class?: string }) {
  const s = props.state;
  const padLabel = () => {
    const tower = s().selectedTower;
    return tower
      ? t("kit.td.pad.occupied", {
          n: s().selectedPad + 1,
          name: t(tower.nameKey),
          tier: tower.tier,
        })
      : t("kit.td.pad.empty", { n: s().selectedPad + 1 });
  };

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

      <HudDock slot="clock" fallbackZone="top-center" class="max-w-pane-xs">
        <View class="flex-row items-center gap-x-1.5">
          <StrategyClock
            label={t("kit.td.clock.label", { wave: s().wave, waves: s().waves })}
            time={s().matchTime}
            speed={s().gameSpeed === 2 ? "×2" : "×1"}
            paused={false}
          />
          <Button
            size="sm"
            variant={s().gameSpeed === 2 ? "primary" : "neutral"}
            class="min-h-control px-2.5"
            label={t("kit.td.speed.label")}
            onPress={() => sendTdUi(props.world, "toggle-speed")}
          >
            <Text class="text-xs font-bold tabular-nums whitespace-nowrap">
              {s().gameSpeed === 2 ? t("kit.td.speed.2x") : t("kit.td.speed.1x")}
            </Text>
          </Button>
        </View>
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
          enemies={s().waveEnemies.map((e) => ({
            id: e.id,
            name: t(e.nameKey),
            icon: e.icon,
            count: e.count,
            boss: e.boss,
            scouted: true,
          }))}
          canCallEarly={s().canCallEarly}
          reward={t("kit.td.bonus", { gold: s().earlyBonus })}
          onCallEarly={() => sendTdUi(props.world, "send-wave")}
        />
      </HudDock>

      <OverheadBars bars={s().creepBars} height={IS_2D ? 0.58 : 1.55} />
      <DamageNumbers hits={s().hits} />

      <Show when={s().selectedTower !== null && s().inspectorOpen}>
        <HudDock
          slot="tower"
          fallbackZone="bottom-start"
          asSheet
          label={t("kit.td.tower.inspect")}
          onClose={() => sendTdUi(props.world, "close-inspector")}
          class="w-pane-xs max-w-full"
        >
          <View class="w-full flex-col gap-y-1.5">
            <View class="w-full flex-row items-center justify-between gap-x-1.5 px-2.5 py-1.5 bg-surface rounded-control ring ring-rim">
              <Text class="text-xs font-semibold tracking-label uppercase text-fg-muted whitespace-nowrap">
                {t("kit.td.target.label")}
              </Text>
              <View class="flex-row items-center gap-x-1">
                {TARGET_OPTIONS.map((opt) => (
                  <Button
                    size="sm"
                    variant={s().selectedTower?.targeting === opt.id ? "primary" : "neutral"}
                    class="px-2 py-0.5"
                    label={t(opt.key)}
                    onPress={() => sendTdUi(props.world, "set-target", String(opt.id))}
                  >
                    <Text class="text-xs font-bold whitespace-nowrap">{t(opt.key)}</Text>
                  </Button>
                ))}
              </View>
            </View>
            <StrategyTower
              name={s().selectedTower ? t(s().selectedTower!.nameKey) : ""}
              icon={s().selectedTower?.glyph ?? "sword"}
              portrait={0}
              level={s().selectedTower?.tier ?? 1}
              stats={(s().selectedTower?.stats ?? []).map((st) => ({
                id: st.id,
                label: t(st.labelKey),
                value: st.value,
                next: st.next,
              }))}
              paths={
                s().selectedTower
                  ? [
                      {
                        id: "tier",
                        name: t(s().selectedTower!.upgradeNameKey),
                        icon: s().selectedTower!.glyph,
                        detail: t(s().selectedTower!.upgradeDescKey),
                        tier: s().selectedTower!.tier,
                        tiers: 2,
                        cost:
                          s().selectedTower!.upgradeCost > 0
                            ? t("kit.td.tower.cost", { cost: s().selectedTower!.upgradeCost })
                            : "",
                        state: s().selectedTower!.upgradeState,
                        reason: "",
                      },
                    ]
                  : []
              }
              sellText={
                s().selectedTower
                  ? t("kit.td.tower.refund", { gold: s().selectedTower!.sellRefund })
                  : ""
              }
              canSell={s().selectedTower !== null}
              onUpgrade={() => sendTdUi(props.world, "upgrade")}
              onSell={() => sendTdUi(props.world, "sell")}
            />
          </View>
        </HudDock>
      </Show>

      <HudDock slot="commands" fallbackZone="bottom-end" class="w-pane-xs max-w-full">
        <View class="w-full flex-col items-end gap-y-1">
          <Panel variant="tight" class="w-fit">
            <Text class="text-caption font-semibold text-fg whitespace-nowrap">{padLabel()}</Text>
          </Panel>
          <StrategyCommands
            class="w-full"
            focused={s().focusedCommand}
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
        {
          id: "speed",
          action: "kit.toggleSpeed",
          label: t("kit.td.touch.speed"),
          icon: "bolt",
          role: "quick",
        },
      ]}
      always={shellConfig.input === "touch"}
    />
  );
}
