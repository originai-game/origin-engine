import type { World } from "@origingame/engine";
import { Show, Text, View, formatCompact, t, useStore, useViewport } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Button,
  DamageNumbers,
  IdleGenerators,
  IdleOffline,
  IdlePrestige,
  IdlePurchases,
  IdleResources,
  Panel,
} from "@origingame/engine/ui/components";
import { HudMeter } from "./kit-hud-layout.tsx";
import { idleHud, sendIdleUi, type IdlePresentation } from "./hud-state.ts";

const BUY_AMOUNTS = [
  { id: "1", label: "" },
  { id: "10", label: "" },
  { id: "max", label: "" },
] as const;

export function IdleHud(props: { world: World; state: () => IdlePresentation; class?: string }) {
  const s = props.state;
  const viewport = useViewport();
  const isPhone = () => {
    const bp = viewport().breakpoint;
    return bp === "phonePortrait" || bp === "phoneLandscape";
  };

  const currencies = () => {
    const list = [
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
    ];
    if (s().stardust > 0 || s().prestigeCount > 0 || s().prestigeReady) {
      list.push({
        id: "stardust",
        icon: "star",
        name: t("kit.idle.currency.stardust"),
        amount: s().stardust,
        value: formatCompact(s().stardust),
        rate: `×${s().prestigeMulNow.toFixed(2)}`,
        perSecond: 0,
        full: s().prestigeReady,
      });
    }
    return list;
  };

  const meterLabel = () => {
    if (!s().endless) {
      return t("kit.idle.milestone", {
        current: formatCompact(Math.floor(Math.min(s().totalCoins, s().goal))),
        goal: formatCompact(s().goal),
      });
    }
    if (s().prestigeReady) {
      return t("kit.idle.prestigeReady", { gain: formatCompact(s().prestigeGain) });
    }
    return t("kit.idle.prestigeMeter", {
      current: formatCompact(Math.floor(Math.min(s().runCoins, s().prestigeGoal))),
      goal: formatCompact(s().prestigeGoal),
    });
  };

  const meterValue = () =>
    s().endless
      ? Math.min(s().runCoins, s().prestigeGoal)
      : Math.min(s().totalCoins, s().goal);

  const meterMax = () => (s().endless ? s().prestigeGoal : s().goal);

  const overdriveText = () => {
    if (s().overdriveActive) return t("kit.idle.overdriveActive", { sec: Math.max(1, s().overdriveLeftSec) });
    if (!s().overdriveReady && s().overdriveCoolSec > 0) return t("kit.idle.overdriveCool", { sec: s().overdriveCoolSec });
    return t("kit.idle.overdrive");
  };

  const liveGeneratorRows = () =>
    s().generators.map((g) => ({
      id: g.id,
      icon: g.icon,
      name: t(g.nameKey),
      owned: g.owned,
      rate: t("kit.idle.rate", { rate: formatCompact(g.liveRate) }),
      cycle: g.cycle,
      cycleText: g.cycle >= 0 ? `${g.cycleRemainingSec.toFixed(1)}s` : "",
      level: g.tier,
      boost: g.boost,
      auto: g.owned > 0,
      locked: false,
    }));

  const generatorPurchaseRows = () =>
    s().generators.map((g) => ({
      id: g.id,
      icon: g.icon,
      name: t(g.nameKey),
      effect: t(g.descKey, { rate: formatCompact(g.baseRate) }),
      level: g.owned,
      count: s().buyAmount === "1" ? "" : `×${g.buyCount}`,
      cost: formatCompact(g.cost),
      costIcon: "coin",
      affordable: g.affordable,
      maxed: false,
      locked: false,
    }));

  const upgradePurchaseRows = () =>
    s().upgrades.map((u) => ({
      id: u.id,
      icon: u.icon,
      name: t(u.nameKey),
      effect: t(u.descKey),
      level: u.level,
      count: u.maxed || u.locked || s().buyAmount === "1" ? "" : `×${u.buyCount}`,
      cost: u.maxed ? "" : formatCompact(u.cost),
      costIcon: "coin",
      affordable: u.affordable,
      maxed: u.maxed,
      locked: u.locked,
    }));

  const prestigeRows = () => [
    {
      id: "production",
      icon: "gear",
      label: t("kit.idle.prestige.prodBonus"),
      now: `×${s().prestigeMulNow.toFixed(2)}`,
      after: `×${s().prestigeMulAfter.toFixed(2)}`,
    },
    {
      id: "harvest",
      icon: "sword",
      label: t("kit.idle.prestige.clickBonus"),
      now: `×${s().prestigeMulNow.toFixed(2)}`,
      after: `×${s().prestigeMulAfter.toFixed(2)}`,
    },
  ];

  const renderWorkshopBody = (includeLiveTab: boolean) => {
    const active = () => (!includeLiveTab && s().activeTab === "live" ? "generators" : s().activeTab);
    return (
      <View class="flex-col w-full h-full min-h-0 gap-1.5">
        <View class="flex-row items-center w-full gap-1 p-1 bg-tile rounded-panel inset-ring-hairline inset-ring-border">
          <Show when={includeLiveTab}>
            <Button
              size="sm"
              variant={active() === "live" ? "primary" : "neutral"}
              class="flex-1 min-w-0"
              onPress={() => sendIdleUi(props.world, "tab", "live")}
            >
              <Text class="text-xs font-semibold truncate">{t("kit.idle.tab.live")}</Text>
            </Button>
          </Show>
          <Button
            size="sm"
            variant={active() === "generators" ? "primary" : "neutral"}
            class="flex-1 min-w-0"
            onPress={() => sendIdleUi(props.world, "tab", "generators")}
          >
            <Text class="text-xs font-semibold truncate">{t("kit.idle.tab.generators")}</Text>
          </Button>
          <Button
            size="sm"
            variant={active() === "upgrades" ? "primary" : "neutral"}
            class="flex-1 min-w-0"
            onPress={() => sendIdleUi(props.world, "tab", "upgrades")}
          >
            <Text class="text-xs font-semibold truncate">{t("kit.idle.tab.upgrades")}</Text>
          </Button>
          <Button
            size="sm"
            variant={active() === "prestige" ? "primary" : s().prestigeReady ? "warning" : "neutral"}
            class="flex-1 min-w-0"
            onPress={() => sendIdleUi(props.world, "tab", "prestige")}
          >
            <Text class="text-xs font-semibold truncate">{t("kit.idle.tab.prestige")}</Text>
          </Button>
          <Show when={includeLiveTab}>
            <Button
              size="sm"
              variant="ghost"
              onPress={() => sendIdleUi(props.world, "drawer", "close")}
            >
              <Text class="text-xs font-semibold">{t("kit.idle.close")}</Text>
            </Button>
          </Show>
        </View>

        <Show when={active() === "live"}>
          <IdleGenerators
            title=""
            generators={liveGeneratorRows()}
            selected={s().selectedGen}
            onChoose={(_e, key) => {
              if (key) sendIdleUi(props.world, "select-gen", key);
            }}
          />
        </Show>

        <Show when={active() === "generators"}>
          <IdlePurchases
            title={t("kit.idle.tab.generators")}
            amounts={BUY_AMOUNTS}
            amount={s().buyAmount}
            upgrades={generatorPurchaseRows()}
            onChooseamount={(_e, key) => {
              if (key) sendIdleUi(props.world, "buy-amount", key);
            }}
            onBuy={(_e, key) => {
              if (key) sendIdleUi(props.world, "buy-gen", key);
            }}
          />
        </Show>

        <Show when={active() === "upgrades"}>
          <IdlePurchases
            title={t("kit.idle.tab.upgrades")}
            amounts={BUY_AMOUNTS}
            amount={s().buyAmount}
            upgrades={upgradePurchaseRows()}
            onChooseamount={(_e, key) => {
              if (key) sendIdleUi(props.world, "buy-amount", key);
            }}
            onBuy={(_e, key) => {
              if (key) sendIdleUi(props.world, "buy-upg", key);
            }}
          />
        </Show>

        <Show when={active() === "prestige"}>
          <IdlePrestige
            title={t("kit.idle.prestige.title")}
            currency={t("kit.idle.currency.stardust")}
            icon="star"
            held={formatCompact(s().stardust)}
            gain={`+${formatCompact(s().prestigeGain)}`}
            rows={prestigeRows()}
            requirement={t("kit.idle.prestige.req", { goal: formatCompact(s().prestigeGoal) })}
            progress={s().prestigeGoal > 0 ? Math.min(1, s().runCoins / s().prestigeGoal) : 0}
            progressText={`${formatCompact(Math.floor(s().runCoins))} / ${formatCompact(s().prestigeGoal)}`}
            met={s().prestigeReady}
            confirming={s().prestigeConfirming}
            onRequest={() => sendIdleUi(props.world, "prestige-request")}
            onCancel={() => sendIdleUi(props.world, "prestige-cancel")}
            onConfirm={() => sendIdleUi(props.world, "prestige-confirm")}
          />
        </Show>
      </View>
    );
  };

  return (
    <View class={`absolute inset-0 pointer-events-none @container text-fg ${props.class ?? ""}`}>
      <DamageNumbers hits={s().hits} />

      <HudDock slot="resources" fallbackZone="top-start" class="w-full max-w-pane-xs pointer-events-auto">
        <Panel variant="tight" class="w-full" bodyClass="gap-1.5">
          <IdleResources currencies={currencies()} />
          <HudMeter label={meterLabel()} value={meterValue()} max={meterMax()} />
        </Panel>
      </HudDock>

      <Show when={!isPhone()}>
        <HudDock slot="generators" fallbackZone="center-start" class="w-pane-xs max-w-full max-h-full pointer-events-auto">
          <IdleGenerators
            title=""
            generators={liveGeneratorRows()}
            selected={s().selectedGen}
            onChoose={(_e, key) => {
              if (key) sendIdleUi(props.world, "select-gen", key);
            }}
          />
        </HudDock>

        <HudDock slot="purchase" fallbackZone="center-end" class="w-pane-sm max-w-full max-h-full pointer-events-auto">
          {renderWorkshopBody(false)}
        </HudDock>
      </Show>

      <Show when={isPhone() && s().drawerOpen && !s().offlineOpen}>
        <HudDock
          slot="workshop"
          zone="center"
          asSheet
          label={t("kit.idle.workshop")}
          onClose={() => sendIdleUi(props.world, "drawer", "close")}
          class="w-full max-w-pane-sm max-h-full pointer-events-auto"
        >
          {renderWorkshopBody(true)}
        </HudDock>
      </Show>

      <Show when={s().offlineOpen}>
        <HudDock
          slot="offline"
          zone="center"
          asSheet
          label={t("kit.idle.offline.title")}
          onClose={() => sendIdleUi(props.world, "offline-collect")}
          class="w-full max-w-pane-sm max-h-full pointer-events-auto"
        >
          <IdleOffline
            title=""
            away=""
            seconds={s().offlineSeconds}
            earned={[
              {
                id: "coins",
                icon: "coin",
                name: t("kit.idle.currency.coins"),
                amount: `+${formatCompact(s().offlineCoins)}`,
              },
            ]}
            canDouble={s().overdriveReady}
            doubleText={t("kit.idle.offline.doubleCost")}
            onCollect={() => sendIdleUi(props.world, "offline-collect")}
            onDouble={() => sendIdleUi(props.world, "offline-double")}
          />
        </HudDock>
      </Show>

      <HudDock slot="actions" fallbackZone="bottom-center" class="pointer-events-auto">
        <Panel variant="tight" bodyClass="flex-row items-center gap-2">
          <Button
            size="md"
            variant="primary"
            onPress={() => sendIdleUi(props.world, "harvest")}
          >
            <Text class="text-sm font-bold">
              {isPhone()
                ? t("kit.idle.harvest", { power: formatCompact(Math.round(s().clickPower)) })
                : `[Space] ${t("kit.idle.harvest", { power: formatCompact(Math.round(s().clickPower)) })}`}
            </Text>
          </Button>
          <Button
            size="md"
            variant={s().overdriveActive ? "warning" : s().overdriveReady ? "primary" : "neutral"}
            disabled={!s().overdriveReady}
            onPress={() => sendIdleUi(props.world, "overdrive")}
          >
            <Text class="text-sm font-bold">
              {isPhone() ? overdriveText() : `[Q] ${overdriveText()}`}
            </Text>
          </Button>
          <Show when={isPhone()}>
            <Button
              size="md"
              variant={s().prestigeReady ? "warning" : s().drawerOpen ? "primary" : "neutral"}
              onPress={() => sendIdleUi(props.world, "drawer", "toggle")}
            >
              <Text class="text-sm font-bold">{t("kit.idle.workshop")}</Text>
            </Button>
          </Show>
        </Panel>
      </HudDock>
    </View>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(idleHud(world));
  return <IdleHud world={world} state={state} />;
}
