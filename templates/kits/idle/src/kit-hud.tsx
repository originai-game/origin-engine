import type { World } from "@origingame/engine";
import { For, Icon, Show, Text, View, formatCompact, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { Button, IdleResources } from "@origingame/engine/ui/components";
import { HudMeter } from "./kit-hud-layout.tsx";
import { idleHud, sendIdleUi, type IdlePresentation } from "./hud-state.ts";

export function IdleHud(props: { world: World; state: () => IdlePresentation; class?: string }) {
  const s = props.state;
  const milestoneLabel = () =>
    s().endless
      ? t("kit.idle.endless", { tier: s().prestigeTier })
      : t("kit.idle.milestone", {
          current: formatCompact(Math.floor(Math.min(s().totalCoins, s().goal))),
          goal: formatCompact(s().goal),
        });
  const overdriveText = () => {
    if (s().overdriveActive) return t("kit.idle.overdriveActive", { sec: Math.max(1, s().overdriveLeftSec) });
    if (!s().overdriveReady && s().overdriveCoolSec > 0) return t("kit.idle.overdriveCool", { sec: s().overdriveCoolSec });
    return t("kit.idle.overdrive");
  };

  return (
    <View class={`@container text-fg ${props.class ?? ""}`}>
      <HudDock slot="resources" fallbackZone="top-start" class="max-w-pane-xs pointer-events-auto">
        <View class="@container w-full p-2.5 gap-y-2 bg-surface rounded-panel">
          <IdleResources
            currencies={[
              {
                id: "coins",
                icon: "coin",
                name: t("kit.idle.currency.coins"),
                amount: s().coins,
                value: formatCompact(Math.floor(s().coins)),
                rate: "",
                perSecond: s().productionRate,
                full: false,
              },
            ]}
          />
          <HudMeter
            label={milestoneLabel()}
            value={s().endless ? s().goal : Math.min(s().totalCoins, s().goal)}
            max={s().goal}
          />
        </View>
      </HudDock>

      <HudDock slot="purchase" fallbackZone="top-end" class="max-w-pane-xs pointer-events-auto">
        <View class="@container w-full p-2.5 gap-y-2 bg-surface rounded-panel">
          <View class="flex-row gap-x-1.5 w-full">
            <Button
              size="sm"
              variant={s().activeTab === "generators" ? "primary" : "neutral"}
              class="flex-1"
              onPress={() => sendIdleUi(props.world, "tab", "generators")}
            >
              <Text class="text-xs font-semibold">{t("kit.idle.tab.generators")}</Text>
            </Button>
            <Button
              size="sm"
              variant={s().activeTab === "upgrades" ? "primary" : "neutral"}
              class="flex-1"
              onPress={() => sendIdleUi(props.world, "tab", "upgrades")}
            >
              <Text class="text-xs font-semibold">{t("kit.idle.tab.upgrades")}</Text>
            </Button>
          </View>

          <Show
            when={s().activeTab === "generators"}
            fallback={
              <View class="gap-y-1.5 w-full">
                <For each={s().upgrades}>
                  {(u) => (
                    <Button
                      size="sm"
                      variant={u().affordable ? "primary" : "neutral"}
                      disabled={!u().affordable}
                      class="w-full justify-between"
                      onPress={() => sendIdleUi(props.world, "buy-upg", u().id)}
                    >
                      <View class="flex-row items-center gap-x-1.5 min-w-0">
                        <Icon name={u().icon} class="size-sm shrink-0" />
                        <Text class="text-xs font-semibold whitespace-nowrap text-ellipsis overflow-hidden">
                          {`[${u().key}] ${t(u().nameKey)}`}
                        </Text>
                      </View>
                      <Text class="text-xs font-bold shrink-0">
                        {u().maxed ? t("kit.idle.maxed") : `${t("kit.idle.level", { level: u().level })} · ${t("kit.idle.cost", { cost: formatCompact(u().cost) })}`}
                      </Text>
                    </Button>
                  )}
                </For>
              </View>
            }
          >
            <View class="gap-y-1.5 w-full">
              <For each={s().generators}>
                {(g) => (
                  <Button
                    size="sm"
                    variant={g().affordable ? "primary" : "neutral"}
                    disabled={!g().affordable}
                    class="w-full justify-between"
                    onPress={() => sendIdleUi(props.world, "buy-gen", g().id)}
                  >
                    <View class="flex-row items-center gap-x-1.5 min-w-0">
                      <Icon name={g().icon} class="size-sm shrink-0" />
                      <Text class="text-xs font-semibold whitespace-nowrap text-ellipsis overflow-hidden">
                        {`[${g().key}] ${t(g().nameKey)} ×${g().owned}`}
                      </Text>
                    </View>
                    <Text class="text-xs font-bold shrink-0">
                      {`${t("kit.idle.rate", { rate: g().rate })} · ${t("kit.idle.cost", { cost: formatCompact(g().cost) })}`}
                    </Text>
                  </Button>
                )}
              </For>
            </View>
          </Show>
        </View>
      </HudDock>

      <HudDock slot="actions" fallbackZone="bottom-center" class="pointer-events-auto">
        <View class="flex-row items-center gap-x-2 p-2 bg-surface rounded-panel">
          <Button
            size="md"
            variant="primary"
            onPress={() => sendIdleUi(props.world, "harvest")}
          >
            <Text class="text-sm font-bold">{`[Space] ${t("kit.idle.harvest", { power: formatCompact(Math.round(s().clickPower)) })}`}</Text>
          </Button>
          <Button
            size="md"
            variant={s().overdriveActive ? "warning" : s().overdriveReady ? "primary" : "neutral"}
            disabled={!s().overdriveReady}
            onPress={() => sendIdleUi(props.world, "overdrive")}
          >
            <Text class="text-sm font-bold">{`[Q] ${overdriveText()}`}</Text>
          </Button>
        </View>
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(idleHud(world));
  return <IdleHud world={world} state={state} />;
}
