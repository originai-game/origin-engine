import type { World } from "@origingame/engine";
import { For, Icon, Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { Button, CardReward, DamageNumbers } from "@origingame/engine/ui/components";
import { StatBar } from "@origingame/engine/ui/components/hud/stat-bar.tsx";
import { cardHud, type StatusBadgeView } from "./hud-state.ts";
import { sendCardUi } from "./kit.ts";

function StatusPills(props: { items: readonly StatusBadgeView[] }) {
  return (
    <Show when={props.items.length > 0}>
      <View class="flex-row flex-wrap items-center gap-1">
        <For each={props.items}>
          {(st) => (
            <View
              class={`flex-row items-center gap-0.5 px-1.5 py-0.5 rounded-control ${
                st().tone === "harm" ? "bg-danger text-fg" : "bg-accent text-fg-inverse"
              }`}
            >
              <Icon class="size-icon-xxs" name={st().icon} />
              <Text class="text-2xs font-bold whitespace-nowrap">
                {`${t(st().labelKey)} ${st().stacks}`}
              </Text>
            </View>
          )}
        </For>
      </View>
    </Show>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(cardHud(world));
  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <DamageNumbers hits={state().hits} />

      {/* Top-Start: Hero Vitals, Block & Statuses */}
      <HudDock slot="objectives" class="max-w-5xl">
        <View class="w-full p-2 gap-1 bg-layer-1 rounded-panel inset-ring-hairline inset-ring-border">
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1">
              <Icon class="size-icon-sm text-accent" name="person" />
              <Text class="text-caption font-bold whitespace-nowrap">
                {t("kit.card.hero.name")}
              </Text>
            </View>
            <View class="flex-row items-center gap-1.5">
              <Show when={state().heroBlock > 0}>
                <View class="flex-row items-center gap-0.5 px-1.5 py-0.5 rounded-control bg-layer-3">
                  <Icon class="size-icon-xxs text-accent" name="shield" />
                  <Text class="text-2xs font-bold whitespace-nowrap">
                    {`${state().heroBlock}`}
                  </Text>
                </View>
              </Show>
              <Text class="text-caption font-bold whitespace-nowrap">
                {`${state().heroHp}/${state().heroMaxHp}`}
              </Text>
            </View>
          </View>
          <StatBar
            name={t("kit.card.hero.name")}
            value={state().heroHp}
            max={state().heroMaxHp}
            kind="health"
            bare
          />
          <StatusPills items={state().heroStatuses} />
        </View>
      </HudDock>

      {/* Top-Center: Encounter & Turn Banner */}
      <HudDock slot="banner" class="max-w-pane-xs">
        <View class="flex-row items-center gap-2 px-3 py-1.5 bg-layer-1 rounded-panel inset-ring-hairline inset-ring-border">
          <Text class="text-caption font-bold whitespace-nowrap">
            {`${t("kit.card.encounter.title")} ${state().encounter}/${state().encounterCount}`}
          </Text>
          <Text class="text-caption text-fg-muted whitespace-nowrap">
            {`${t("kit.card.turn.label")} ${state().turn}`}
          </Text>
        </View>
      </HudDock>

      {/* Top-End: Enemy Vitals, Block, Statuses & Telegraphed Next Intent */}
      <HudDock slot="minimap" class="max-w-5xl">
        <View class="w-full p-2 gap-1 bg-layer-1 rounded-panel inset-ring-hairline inset-ring-border">
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1">
              <Icon class="size-icon-sm text-danger" name="skull" />
              <Text class="text-caption font-bold whitespace-nowrap">
                {t(state().enemyNameKey)}
              </Text>
            </View>
            <View class="flex-row items-center gap-1.5">
              <Show when={state().enemyBlock > 0}>
                <View class="flex-row items-center gap-0.5 px-1.5 py-0.5 rounded-control bg-layer-3">
                  <Icon class="size-icon-xxs text-accent" name="shield" />
                  <Text class="text-2xs font-bold whitespace-nowrap">
                    {`${state().enemyBlock}`}
                  </Text>
                </View>
              </Show>
              <Text class="text-caption font-bold whitespace-nowrap">
                {`${state().enemyHp}/${state().enemyMaxHp}`}
              </Text>
            </View>
          </View>
          <StatBar
            name={t(state().enemyNameKey)}
            value={state().enemyHp}
            max={state().enemyMaxHp}
            kind="health"
            bare
          />
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1 px-1.5 py-0.5 rounded-control bg-layer-2">
              <Icon
                class={`size-icon-xxs ${
                  state().intentKind === "defend" ? "text-accent" : "text-danger"
                }`}
                name={state().intentIcon}
              />
              <Text class="text-2xs font-semibold whitespace-nowrap">
                {`${t("kit.card.intent.label")}: ${t(state().intentKey)} ${state().intentValue}`}
              </Text>
            </View>
          </View>
          <StatusPills items={state().enemyStatuses} />
        </View>
      </HudDock>

      {/* Bottom Bar: Energy Orb, Piles, End Turn & Playable Card Hand */}
      <Show when={state().phase === "combat"}>
        <HudDock slot="abilities" zone="bottom-start" class="w-full items-center pointer-events-auto">
          {(slot) => (
            <View class="w-full max-w-pane-lg p-2 gap-1.5 bg-layer-1 rounded-panel inset-ring-hairline inset-ring-border">
              <View class="flex-row flex-wrap items-center justify-between gap-1.5">
                <View class="flex-row items-center gap-1.5">
                  <View class="flex-row items-center gap-1 px-2 py-1 rounded-control bg-accent text-fg-inverse">
                    <Icon class="size-icon-xs" name="bolt" />
                    <Text class="text-caption font-bold whitespace-nowrap">
                      {`${t("kit.card.energy")} ${state().energy}/${state().maxEnergy}`}
                    </Text>
                  </View>
                  <View class="flex-row items-center gap-2 px-2 py-1 rounded-control bg-layer-2">
                    <Text class="text-2xs font-semibold text-fg-muted whitespace-nowrap">
                      {`${t("kit.card.draw")} ${state().drawCount}`}
                    </Text>
                    <Text class="text-2xs font-semibold text-fg-muted whitespace-nowrap">
                      {`${t("kit.card.discard")} ${state().discardCount}`}
                    </Text>
                  </View>
                </View>
                <Button
                  variant="primary"
                  class="min-h-control-sm px-3"
                  onPress={() => sendCardUi(world, "end-turn", 0)}
                >
                  <Text class="text-caption font-bold whitespace-nowrap">
                    {`${t("kit.card.endTurn")} [E]`}
                  </Text>
                </Button>
              </View>

              <Show
                when={state().hand.length > 0}
                fallback={
                  <View class="w-full py-2 items-center justify-center">
                    <Text class="text-caption text-fg-muted">{t("kit.card.hand.empty")}</Text>
                  </View>
                }
              >
                <View
                  class="flex-row flex-wrap items-stretch justify-center gap-1.5"
                  role="listbox"
                  label={t("kit.card.hand.label")}
                >
                  <For each={state().hand}>
                    {(card) => (
                      <Button
                        variant="ghost"
                        disabled={!card().playable}
                        class={`flex-col items-stretch justify-between text-start rounded-card bg-layer-2 gap-1 ${
                          slot().compact ? "w-xxl p-1.5" : "w-3xl min-h-xxl p-2"
                        } ${
                          card().playable
                            ? "inset-ring-regular inset-ring-accent"
                            : "opacity-dim inset-ring-hairline inset-ring-border"
                        }`}
                        label={t(card().nameKey)}
                        onPress={() => sendCardUi(world, "play", card().handIndex)}
                      >
                        <View class="w-full flex-row items-center justify-between gap-1">
                          <View class="flex-row items-center gap-1">
                            <View class="px-1.5 py-0.5 rounded-control bg-accent text-fg-inverse">
                              <Text class="text-2xs font-bold whitespace-nowrap">
                                {`${card().cost}`}
                              </Text>
                            </View>
                            <Icon
                              class={`size-icon-xs ${
                                card().type === "attack"
                                  ? "text-danger"
                                  : card().type === "power"
                                    ? "text-gold"
                                    : "text-accent"
                              }`}
                              name={card().icon}
                            />
                          </View>
                          <Text class="text-2xs font-bold text-fg-muted whitespace-nowrap">
                            {`[${card().keyHint}]`}
                          </Text>
                        </View>
                        <Text class="w-full text-caption font-bold leading-tight">
                          {t(card().nameKey)}
                        </Text>
                        <Show when={!slot().compact}>
                          <Text class="w-full text-2xs text-fg-muted leading-tight">
                            {t(card().textKey)}
                          </Text>
                        </Show>
                      </Button>
                    )}
                  </For>
                </View>
              </Show>
            </View>
          )}
        </HudDock>
      </Show>

      {/* Center: 3-Choice Card Reward Draft Between Encounters */}
      <Show when={state().phase === "reward"}>
        <HudDock
          slot="prompt"
          fallbackZone="center"
          class="w-full max-w-pane-md pointer-events-auto"
          label={t("kit.card.reward.title")}
        >
          <View class="w-full p-3 bg-layer-1 rounded-panel inset-ring-regular inset-ring-border">
            <CardReward
              kicker={t("kit.card.reward.kicker")}
              title={t("kit.card.reward.title")}
              choices={state().rewardOffers.map((offer) => ({
                id: offer.id,
                relic: false,
                name: `[${offer.keyHint}] ${t(offer.nameKey)}`,
                cost: `${offer.cost}`,
                icon: offer.icon,
                art: 0,
                type: offer.type,
                typeLabel: t(offer.typeKey),
                rarity: offer.rarity,
                text: t(offer.textKey),
                enabled: true,
              }))}
              selected=""
              skipLabel={t("kit.card.reward.skip")}
              onPick={(_, key) => {
                const idx = state().rewardOffers.findIndex((o) => o.id === key);
                if (idx >= 0) sendCardUi(world, "pick-reward", idx);
              }}
              onSkip={() => sendCardUi(world, "skip-reward", 0)}
            />
          </View>
        </HudDock>
      </Show>
    </View>
  );
}
