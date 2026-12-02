import type { World } from "@origingame/engine";
import { For, Icon, Scroll, Show, Text, View, t, useStore, useViewport } from "@origingame/engine/ui";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import {
  Badge,
  Button,
  CardDeckList,
  CardFace,
  CardHand,
  CardPiles,
  CardReward,
  DamageNumbers,
  Panel,
} from "@origingame/engine/ui/components";
import { StatBar } from "@origingame/engine/ui/components/hud/stat-bar.tsx";
import { cardHits, cardHud, type StatusBadgeView } from "./hud-state.ts";
import { sendCardUi } from "./kit.ts";

function StatusPills(props: { items: readonly StatusBadgeView[] }) {
  return (
    <Show when={props.items.length > 0}>
      <View class="flex-row flex-wrap items-center gap-1">
        <For each={props.items}>
          {(st) => (
            <Badge
              tone={st().tone === "harm" ? "danger" : "accent"}
              variant="solid"
              class="gap-0.5 px-1.5 py-0.5"
            >
              <Icon class="size-icon-xxs" name={st().icon} />
              <Text class="text-2xs font-bold whitespace-nowrap">
                {`${t(st().labelKey)} ${st().stacks}`}
              </Text>
            </Badge>
          )}
        </For>
      </View>
    </Show>
  );
}

export function renderKitHud(world: World) {
  const state = useStore(cardHud(world));
  const hits = useStore(cardHits(world));
  const viewport = useViewport();
  const isPhoneLandscape = () => viewport().breakpoint === "phoneLandscape";
  const isPhonePortrait = () => viewport().breakpoint === "phonePortrait";
  const isPhone = () => isPhoneLandscape() || isPhonePortrait();

  const openPileTitle = () => {
    const p = state().openPile;
    if (p === "draw") return t("kit.card.draw");
    if (p === "discard") return t("kit.card.discard");
    if (p === "exhaust") return t("kit.card.exhaust");
    return "";
  };

  const pileItems = () => [
    {
      id: "draw",
      kind: "draw",
      label: t("kit.card.draw"),
      icon: "bag",
      count: state().drawCount,
      enabled: state().drawCount > 0,
    },
    {
      id: "discard",
      kind: "discard",
      label: t("kit.card.discard"),
      icon: "back",
      count: state().discardCount,
      enabled: state().discardCount > 0,
    },
    {
      id: "exhaust",
      kind: "exhaust",
      label: t("kit.card.exhaust"),
      icon: "fire",
      count: state().exhaustCount,
      enabled: state().exhaustCount > 0,
    },
  ];

  const openPileByKey = (key?: string) => {
    const idx = key === "draw" ? 1 : key === "discard" ? 2 : key === "exhaust" ? 3 : 0;
    if (idx > 0) sendCardUi(world, "open-pile", idx);
  };

  return (
    <View class="absolute inset-0 pointer-events-none @container text-fg">
      <DamageNumbers hits={hits()} />

      {/* Top-Start: Hero Vitals, Block, Relic & Statuses */}
      <HudDock slot="objectives" class="max-w-5xl">
        <Panel variant="tight" class="w-full" bodyClass="gap-1">
          <View class="flex-row items-center justify-between gap-2">
            <View class="flex-row items-center gap-1 min-w-0">
              <Icon class="size-icon-sm text-accent shrink-0" name="person" />
              <Text class="text-caption font-bold whitespace-nowrap truncate">
                {t("kit.card.hero.name")}
              </Text>
            </View>
            <View class="flex-row items-center gap-1.5 shrink-0">
              <Show when={state().heroBlock > 0}>
                <Badge tone="info" variant="soft" class="gap-0.5 px-1.5 py-0.5">
                  <Icon class="size-icon-xxs text-accent" name="shield" />
                  <Text class="text-2xs font-bold whitespace-nowrap tabular-nums">
                    {`${state().heroBlock}`}
                  </Text>
                </Badge>
              </Show>
              <Text class="text-caption font-bold whitespace-nowrap tabular-nums">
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
          <Show when={state().relicNameKey !== "" || state().heroStatuses.length > 0}>
            <View class="flex-row flex-wrap items-center gap-1">
              <Show when={state().relicNameKey !== ""}>
                <Badge tone="gold" variant="soft" class="gap-0.5 px-1.5 py-0.5">
                  <Icon class="size-icon-xxs text-gold" name={state().relicIcon} />
                  <Text class="text-2xs font-bold whitespace-nowrap">
                    {t(state().relicNameKey)}
                  </Text>
                </Badge>
              </Show>
              <StatusPills items={state().heroStatuses} />
            </View>
          </Show>
        </Panel>
      </HudDock>

      {/* Top-Center: Encounter, Turn & Enemy-Turn Beat Banner */}
      <HudDock slot="banner" class="max-w-pane-xs">
        <Panel variant="plate" class="px-3 py-1" bodyClass="flex-row items-center gap-2">
          <Text class="text-caption font-bold whitespace-nowrap">
            {`${t("kit.card.encounter.title")} ${state().encounter}/${state().encounterCount}`}
          </Text>
          <Text class="text-caption text-fg-muted whitespace-nowrap">
            {`${t("kit.card.turn.label")} ${state().turn}`}
          </Text>
          <Show when={state().enemyTurn}>
            <Badge tone="danger" variant="solid" class="px-1.5 py-0.5">
              <Text class="text-2xs font-bold whitespace-nowrap">
                {t("kit.card.turn.enemy")}
              </Text>
            </Badge>
          </Show>
        </Panel>
      </HudDock>

      {/* Top-End: Enemy Vitals, Multi-Enemy Target Picker & Telegraphed Intents */}
      <HudDock slot="minimap" class="max-w-5xl pointer-events-auto">
        <Panel variant="tight" class="w-full" bodyClass="gap-1.5">
          <For each={state().enemies}>
            {(enemy) => (
              <View
                class={`w-full gap-1 rounded-control p-1 ${
                  state().enemies.length > 1 && enemy().targeted
                    ? "bg-layer-2 inset-ring-regular inset-ring-accent"
                    : enemy().alive
                      ? ""
                      : "opacity-dim"
                }`}
                onPress={
                  state().enemies.length > 1 && enemy().alive
                    ? () => sendCardUi(world, "target", enemy().slotIndex)
                    : undefined
                }
              >
                <View class="flex-row items-center justify-between gap-2">
                  <View class="flex-row items-center gap-1 min-w-0">
                    <Icon class="size-icon-sm text-danger shrink-0" name="skull" />
                    <Text class="text-caption font-bold whitespace-nowrap truncate">
                      {t(enemy().nameKey)}
                    </Text>
                    <Show when={state().enemies.length > 1 && enemy().targeted}>
                      <Badge tone="accent" variant="solid" class="px-1 py-0">
                        <Text class="text-2xs font-bold whitespace-nowrap">
                          {t("kit.card.enemy.target")}
                        </Text>
                      </Badge>
                    </Show>
                  </View>
                  <View class="flex-row items-center gap-1.5 shrink-0">
                    <Show when={enemy().alive && enemy().block > 0}>
                      <Badge tone="info" variant="soft" class="gap-0.5 px-1.5 py-0.5">
                        <Icon class="size-icon-xxs text-accent" name="shield" />
                        <Text class="text-2xs font-bold whitespace-nowrap tabular-nums">
                          {`${enemy().block}`}
                        </Text>
                      </Badge>
                    </Show>
                    <Text class="text-caption font-bold whitespace-nowrap tabular-nums">
                      {enemy().alive ? `${enemy().hp}/${enemy().maxHp}` : t("kit.card.enemy.defeated")}
                    </Text>
                  </View>
                </View>
                <Show when={enemy().alive}>
                  <StatBar
                    name={t(enemy().nameKey)}
                    value={enemy().hp}
                    max={enemy().maxHp}
                    kind="health"
                    bare
                  />
                  <View class="flex-row flex-wrap items-center justify-between gap-1">
                    <Badge
                      tone={enemy().intentKind === "defend" ? "info" : "danger"}
                      variant="soft"
                      class="gap-1 px-1.5 py-0.5"
                    >
                      <Icon class="size-icon-xxs" name={enemy().intentIcon} />
                      <Text class="text-2xs font-semibold whitespace-nowrap">
                        {`${t("kit.card.intent.label")}: ${t(enemy().intentKey)} ${enemy().intentValue}`}
                      </Text>
                    </Badge>
                    <StatusPills items={enemy().statuses} />
                  </View>
                </Show>
              </View>
            )}
          </For>
        </Panel>
      </HudDock>

      {/* Bottom-Start (Desktop / Wide: full CardPiles; PhoneLandscape: compact pile chips balancing the 3-col grid) */}
      <Show when={state().phase === "combat" && !isPhonePortrait()}>
        <HudDock
          slot="piles"
          zone="bottom-start"
          fallbackZone="bottom-start"
          class="pointer-events-auto"
        >
          <Panel variant="tight" bodyClass="gap-0">
            <Show
              when={!isPhoneLandscape()}
              fallback={
                <View class="flex-row items-center gap-1">
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={state().drawCount === 0}
                    class="px-1.5 min-h-control-sm"
                    label={t("kit.card.draw")}
                    onPress={() => openPileByKey("draw")}
                  >
                    <Icon class="size-icon-xxs" name="bag" />
                    <Text class="text-2xs font-bold tabular-nums">{`${state().drawCount}`}</Text>
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={state().discardCount === 0}
                    class="px-1.5 min-h-control-sm"
                    label={t("kit.card.discard")}
                    onPress={() => openPileByKey("discard")}
                  >
                    <Icon class="size-icon-xxs text-danger" name="back" />
                    <Text class="text-2xs font-bold tabular-nums">{`${state().discardCount}`}</Text>
                  </Button>
                  <Show when={state().exhaustCount > 0}>
                    <Button
                      variant="ghost"
                      size="sm"
                      class="px-1.5 min-h-control-sm"
                      label={t("kit.card.exhaust")}
                      onPress={() => openPileByKey("exhaust")}
                    >
                      <Icon class="size-icon-xxs text-gold" name="fire" />
                      <Text class="text-2xs font-bold tabular-nums">{`${state().exhaustCount}`}</Text>
                    </Button>
                  </Show>
                </View>
              }
            >
              <CardPiles
                class="flex-nowrap gap-1"
                label={t("kit.card.piles.label")}
                piles={pileItems()}
                onOpen={(_, key) => openPileByKey(key)}
              />
            </Show>
          </Panel>
        </HudDock>
      </Show>

      {/* Bottom-Center: Centered CardHand with built-in CardFace (compact small CardFace strip on short phoneLandscape) */}
      <Show when={state().phase === "combat"}>
        <HudDock
          slot="abilities"
          zone="bottom-center"
          fallbackZone="bottom-center"
          class={`pointer-events-auto items-center ${
            isPhonePortrait()
              ? "w-full max-w-full"
              : isPhoneLandscape()
                ? "max-w-pane-sm"
                : "max-w-pane-lg"
          }`}
        >
          {(slot) => (
            <Show
              when={!isPhoneLandscape()}
              fallback={
                <Scroll
                  class="w-full mask-scroll-x"
                  contentClass="flex-row items-end justify-center gap-1.5 px-2 py-1"
                  role="listbox"
                  label={t("kit.card.hand.label")}
                >
                  <For each={state().hand}>
                    {(card) => (
                      <View
                        class={`w-xxl aspect-32/45 shrink-0 rounded-card transition duration-control ${
                          card().id === state().selectedCard
                            ? "ring-regular ring-accent shadow-glow-sm -translate-y-xs"
                            : ""
                        }`}
                        role="option"
                        tabIndex={0}
                        selected={card().id === state().selectedCard}
                        label={t(card().nameKey)}
                        onPress={() => sendCardUi(world, "play", card().handIndex)}
                      >
                        <CardFace
                          size="small"
                          name={`[${card().keyHint}] ${t(card().nameKey)}`}
                          cost={`${card().cost}`}
                          icon={card().icon}
                          art={0}
                          type={card().type}
                          typeLabel={t(card().typeKey)}
                          rarity={card().rarity}
                          text={t(card().textKey, { dmg: card().effectiveDamage })}
                          dim={!card().playable}
                          lockReason={!card().playable && card().reasonKey ? t(card().reasonKey) : undefined}
                        />
                      </View>
                    )}
                  </For>
                </Scroll>
              }
            >
              <CardHand
                label={t("kit.card.hand.label")}
                selected={state().selectedCard}
                fan={slot().compact || isPhone() ? 0 : 4}
                cards={state().hand.map((card) => ({
                  id: card.id,
                  name: `[${card.keyHint}] ${t(card.nameKey)}`,
                  cost: `${card.cost}`,
                  icon: card.icon,
                  art: 0,
                  type: card.type,
                  typeLabel: t(card.typeKey),
                  rarity: card.rarity,
                  text: t(card.textKey, { dmg: card.effectiveDamage }),
                  playable: card.playable,
                  reason: card.reasonKey ? t(card.reasonKey) : "",
                  at: card.at,
                }))}
                onSelect={(_, key) => {
                  const idx = state().hand.findIndex((c) => c.id === key);
                  if (idx >= 0) sendCardUi(world, "select", idx);
                }}
                onPlay={(_, key) => {
                  const idx = state().hand.findIndex((c) => c.id === key);
                  if (idx >= 0) sendCardUi(world, "play", idx);
                }}
              />
            </Show>
          )}
        </HudDock>
      </Show>

      {/* Bottom-End: Energy Orb, End Turn (+ compact pile chips on phone) */}
      <Show when={state().phase === "combat"}>
        <HudDock
          slot="turn"
          zone="bottom-end"
          fallbackZone="bottom-end"
          class={`pointer-events-auto ${isPhonePortrait() ? "w-full" : ""}`}
        >
          <Panel
            variant="tight"
            class={isPhonePortrait() ? "w-full" : ""}
            bodyClass={`flex-row items-center gap-2 ${isPhonePortrait() ? "justify-between" : ""}`}
          >
            <Show when={isPhonePortrait()}>
              <View class="flex-row items-center gap-1">
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={state().drawCount === 0}
                  class="px-1.5 min-h-control-sm"
                  label={t("kit.card.draw")}
                  onPress={() => openPileByKey("draw")}
                >
                  <Icon class="size-icon-xxs" name="bag" />
                  <Text class="text-2xs font-bold tabular-nums">{`${state().drawCount}`}</Text>
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={state().discardCount === 0}
                  class="px-1.5 min-h-control-sm"
                  label={t("kit.card.discard")}
                  onPress={() => openPileByKey("discard")}
                >
                  <Icon class="size-icon-xxs text-danger" name="back" />
                  <Text class="text-2xs font-bold tabular-nums">{`${state().discardCount}`}</Text>
                </Button>
                <Show when={state().exhaustCount > 0}>
                  <Button
                    variant="ghost"
                    size="sm"
                    class="px-1.5 min-h-control-sm"
                    label={t("kit.card.exhaust")}
                    onPress={() => openPileByKey("exhaust")}
                  >
                    <Icon class="size-icon-xxs text-gold" name="fire" />
                    <Text class="text-2xs font-bold tabular-nums">{`${state().exhaustCount}`}</Text>
                  </Button>
                </Show>
              </View>
            </Show>
            <View class="flex-row items-center gap-2">
              <Badge tone="accent" variant="solid" class="gap-1 px-2 py-1">
                <Icon class="size-icon-xs" name="bolt" />
                <Text class="text-caption font-bold whitespace-nowrap tabular-nums">
                  {`${state().energy}/${state().maxEnergy}`}
                </Text>
              </Badge>
              <Button
                variant="primary"
                disabled={state().enemyTurn}
                class="min-h-control-sm px-2.5"
                onPress={() => sendCardUi(world, "end-turn", 0)}
              >
                <Text class="text-caption font-bold whitespace-nowrap">
                  {isPhone() ? t("kit.card.endTurn") : `${t("kit.card.endTurn")} [E]`}
                </Text>
              </Button>
            </View>
          </Panel>
        </HudDock>
      </Show>

      {/* Center / Sheet: Pile Inspector (Draw / Discard / Exhaust) */}
      <Show when={state().phase === "combat" && state().openPile !== ""}>
        <HudDock
          slot="prompt"
          fallbackZone="center"
          asSheet={true}
          class="w-full max-w-pane-sm pointer-events-auto"
          label={openPileTitle()}
          onClose={() => sendCardUi(world, "close-pile", 0)}
        >
          <CardDeckList
            title={openPileTitle()}
            total={state().pileEntries.reduce((sum, e) => sum + e.copies, 0)}
            limit={0}
            selected=""
            confirmLabel={t("kit.card.piles.close")}
            canConfirm={true}
            entries={state().pileEntries.map((e) => ({
              id: e.id,
              name: t(e.nameKey),
              cost: e.cost,
              type: e.type,
              rarity: e.rarity,
              copies: e.copies,
              canAdd: false,
              canRemove: false,
            }))}
            onConfirm={() => sendCardUi(world, "close-pile", 0)}
          />
        </HudDock>
      </Show>

      {/* Center / Sheet: 3-Choice Card Reward Draft Between Encounters */}
      <Show when={state().phase === "reward"}>
        <HudDock
          slot="prompt"
          fallbackZone="center"
          asSheet={true}
          class="w-full max-w-pane-md pointer-events-auto"
          label={t("kit.card.reward.title")}
          onClose={() => sendCardUi(world, "skip-reward", 0)}
        >
          <Panel variant="tight" class="w-full">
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
                text: t(offer.textKey, { dmg: offer.effectiveDamage }),
                enabled: true,
              }))}
              selected={state().selectedCard}
              skipLabel={t("kit.card.reward.skip")}
              onPick={(_, key) => {
                const idx = state().rewardOffers.findIndex((o) => o.id === key);
                if (idx >= 0) sendCardUi(world, "pick-reward", idx);
              }}
              onSkip={() => sendCardUi(world, "skip-reward", 0)}
            />
          </Panel>
        </HudDock>
      </Show>

      {/* Center / Sheet: Campfire Rest or Relic Forge Between Encounters */}
      <Show when={state().phase === "campfire"}>
        <HudDock
          slot="prompt"
          fallbackZone="center"
          asSheet={true}
          class="w-full max-w-pane-md pointer-events-auto"
          label={t("kit.card.campfire.title")}
          onClose={() => sendCardUi(world, "skip-campfire", 0)}
        >
          <Panel variant="tight" class="w-full">
            <CardReward
              kicker={t("kit.card.campfire.kicker")}
              title={t("kit.card.campfire.title")}
              choices={state().campfireOffers.map((offer) => ({
                id: offer.id,
                relic: true,
                name: `[${offer.keyHint}] ${t(offer.nameKey)}`,
                cost: "",
                icon: offer.icon,
                art: 0,
                type: "relic",
                typeLabel: t(offer.typeKey),
                rarity: offer.rarity,
                text: t(offer.textKey),
                enabled: true,
              }))}
              selected={state().selectedCard}
              skipLabel={t("kit.card.campfire.skip")}
              onPick={(_, key) => {
                const idx = state().campfireOffers.findIndex((o) => o.id === key);
                if (idx >= 0) sendCardUi(world, "pick-campfire", idx);
              }}
              onSkip={() => sendCardUi(world, "skip-campfire", 0)}
            />
          </Panel>
        </HudDock>
      </Show>
    </View>
  );
}
