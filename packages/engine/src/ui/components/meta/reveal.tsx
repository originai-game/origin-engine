import { For, Icon, Scroll, Show, Text, View, createEffect, createSignal, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Flourish } from "../hud/flourish";
import "./meta.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"] as const);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r as never) ? r : "common");

function rarityLabel(tier: string): string {
  if (tier === "mythic") return t("meta.rarity.mythic");
  if (tier === "legendary") return t("meta.rarity.legendary");
  if (tier === "epic") return t("meta.rarity.epic");
  if (tier === "rare") return t("meta.rarity.rare");
  if (tier === "uncommon") return t("meta.rarity.uncommon");
  return t("meta.rarity.common");
}

function rarityBadgeTone(tier: string): BadgeTone {
  if (tier === "mythic") return "mythic";
  if (tier === "legendary") return "legendary";
  if (tier === "epic") return "epic";
  if (tier === "rare") return "info";
  if (tier === "uncommon") return "success";
  return "neutral";
}

export interface RevealProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Rewards. */
  title?: string;
  /** A small line over the title naming where the rewards come from (Expedition rewards); empty hides it. */
  kicker?: string;
  /** Optional explanation under the sealed prize. */
  body?: string;
  /** The sealed prize's icon or picture (a chest, a pouch); empty uses the bag. */
  icon?: string;
  /** Game-owned sealed/loading/revealing/revealed. No roll, timer or reward mutation runs here. Default "sealed". */
  state?: string;
  /** Keyed { id, name, icon, amount, rarity, fresh } rewards, shown only once revealed. Default []. */
  rewards?: ReadonlyArray<{ id: string; name: string; icon: string; amount: string; rarity: string; fresh: boolean }>;
  /** Offer skip / Reveal All while revealing; the game decides what skipping does. Default true. */
  canSkip?: boolean;
  /** Continue wording; empty uses Continue. */
  continueLabel?: string;
  /** Prevent opening, skipping, inspecting and continuing. Default false. */
  disabled?: boolean;
  /** A failed reveal with retry; rewards stay hidden until the game resolves it. */
  error?: string;
  /** The continue event, with the row's key where it comes from a row. */
  onContinue?: (e: UiEvent, key?: string) => void;
  /** The inspect event, with the row's key where it comes from a row. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** The open event, with the row's key where it comes from a row. */
  onOpen?: (e: UiEvent, key?: string) => void;
  /** The skip event, with the row's key where it comes from a row. */
  onSkip?: (e: UiEvent, key?: string) => void;
}

/**
 * Theatrical dark-spotlight reward reveal stage: additive Flourish rays paint
 * behind opaque dark-stage reward cards so rarity glows and labels stay crisp
 * on every theme (including light themes like candy/cartoon/pixel). Replaces
 * generic spinners with a dramatic anticipation pulse, staggered reveal cards,
 * prominent NEW badges, and a Reveal All control.
 */
export function Reveal(props: RevealProps) {
  const revealedIds = createSignal<Record<string, boolean>>({});
  const state = () => props.state ?? "sealed";

  // Reset per-item reveal state whenever returning to sealed or switching reward payloads.
  createEffect(() => {
    const curState = state();
    const list = props.rewards;
    if (curState === "sealed" || list !== undefined) {
      revealedIds.set({});
    }
  });

  const isAllRevealed = () => {
    if (state() !== "revealed") return false;
    const list = props.rewards ?? [];
    if (list.length === 0) return true;
    return true;
  };

  const handleRevealAll = (e: UiEvent) => {
    if (state() === "revealed") {
      const next: Record<string, boolean> = {};
      for (const r of props.rewards ?? []) next[r.id] = true;
      revealedIds.set(next);
    }
    props.onSkip?.(e);
  };

  const renderRewardGrid = () => (
    <View
      class="my-auto flex-row flex-wrap justify-center items-stretch w-full p-md gap-xl @max-reflow/reveal-body:@Layout.grid @max-reflow/reveal-body:grid-cols-2 @max-reflow/reveal-body:gap-md"
      label={props.title || t("meta.reveal.title")}
    >
      <Show
        when={(props.rewards ?? []).length}
        fallback={
          <View class="@Layout.fill">
            <EmptyState title={t("meta.reveal.empty")} icon="bag" />
          </View>
        }
      >
        <For each={props.rewards ?? []}>
          {(reward) => {
            const tier = () => rarityOf(reward().rarity);
            const tierText = () => rarityLabel(tier());
            const highRarity = () => tier() === "epic" || tier() === "legendary" || tier() === "mythic";
            const cardBody = () => (
              <Button
                variant="ghost"
                class={`group/reward relative w-full h-full p-0 hover:-translate-y-xxs transition duration-control ${packClass("Reveal", "reward")}`}
                disabled={props.disabled ?? false}
                label={t("meta.reveal.reward", { name: reward().name, rarity: tierText() })}
                onPress={(e) => props.onInspect?.(e, reward().id)}
                data-tier-uncommon={tier() === "uncommon"}
                data-tier-rare={tier() === "rare"}
                data-tier-epic={tier() === "epic"}
                data-tier-legendary={tier() === "legendary"}
                data-tier-mythic={tier() === "mythic"}
              >
                <View
                  class={`relative w-full h-full flex-col items-center text-center p-md gap-sm rounded-card bg-stage-surface border border-stage-border shadow-lg ${packClass("Tile", "rarity", tier())}`}
                >
                  <View class="relative justify-center items-center w-art max-w-full aspect-square rounded-control bg-stage-raised/85 overflow-hidden @max-reflow/reveal-body:w-xl">
                    <Icon class="size-icon-display text-stage-fg" name={reward().icon} />
                  </View>

                  <View class="w-full items-center gap-xs">
                    <View class="flex-row flex-wrap items-center justify-center gap-xs max-w-full">
                      <Badge tone={rarityBadgeTone(tier())} variant="solid" class="px-sm">
                        <Text class="text-2xs font-bold tracking-wide uppercase whitespace-nowrap">
                          {tierText()}
                        </Text>
                      </Badge>
                      <Show when={reward().amount}>
                        <Badge
                          tone="neutral"
                          variant="soft"
                          class={`tabular-nums ${packClass("Reveal", "reward-amount")}`}
                        >
                          <Text class="text-2xs font-bold tabular-nums whitespace-nowrap">{reward().amount}</Text>
                        </Badge>
                      </Show>
                    </View>
                    <Text class="text-sm font-semibold text-stage-fg max-w-full line-clamp-2 text-center leading-snug">
                      {reward().name}
                    </Text>
                  </View>

                  <Show when={reward().fresh}>
                    <Badge
                      tone="gold"
                      variant="solid"
                      class="absolute top-xs end-xs shadow-sm pointer-events-none"
                    >
                      <Text class="text-2xs font-bold uppercase tracking-wide whitespace-nowrap">
                        {t("meta.new")}
                      </Text>
                    </Badge>
                  </Show>
                </View>
              </Button>
            );
            return (
              <View class="w-5xl max-w-full @max-reflow/reveal-body:w-full">
                <Show
                  when={highRarity()}
                  fallback={cardBody()}
                >
                  <Flourish kind="reveal" rarity={tier()} shots={[{ id: reward().id }]} class="w-full h-full">
                    {cardBody()}
                  </Flourish>
                </Show>
              </View>
            );
          }}
        </For>
      </Show>
    </View>
  );

  return (
    <View
      class={`@container/reveal-body relative @Layout.fill w-full gap-md p-lg rounded-panel overflow-hidden ${packClass("Reveal", "root")} bg-stage text-stage-fg border border-stage-border shadow-xl ${props.class ?? ""}`}
      label={props.title || t("meta.reveal.title")}
      busy={state() === "loading" || state() === "revealing"}
    >
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("Reveal", "sheen")} pointer-events-none`} />
      <View class="absolute inset-0 bg-radial from-stage-raised/70 via-stage/40 to-stage pointer-events-none" />

      <View class={`relative min-h-control w-full items-center text-center py-xs px-lg gap-xxs border-b border-stage-border`}>
        <Show when={props.kicker}>
          <Text class="text-xs font-semibold tracking-kicker uppercase text-stage-muted">
            {props.kicker}
          </Text>
        </Show>
        <Text class="font-display text-xl font-bold leading-tight text-stage-fg">
          {props.title || t("meta.reveal.title")}
        </Text>
      </View>

      <Show
        when={props.error}
        fallback={
          <Show
            when={state() === "loading" || state() === "revealing"}
            fallback={
              <Show
                when={state() === "revealed"}
                fallback={
                  <View class="relative @Layout.fill justify-center items-center w-full py-xl gap-lg">
                    <Flourish kind="highlight" class="@Layout.content">
                      <View class={`size-3xl rounded-capsule bg-stage-surface border border-gold/60 shadow-glow items-center justify-center`}>
                        <Icon class="size-icon-display text-gold animate-pulse" name={props.icon || "bag"} />
                      </View>
                    </Flourish>
                    <Show when={props.body}>
                      <Text class="text-caption text-stage-muted self-center max-w-md text-center">
                        {props.body}
                      </Text>
                    </Show>
                  </View>
                }
              >
                <Show
                  when={(props.rewards ?? []).length > 6}
                  fallback={
                    <View class="relative @Layout.fill justify-center items-center w-full overflow-visible" sound="reward">
                      {renderRewardGrid()}
                    </View>
                  }
                >
                  <Scroll class="relative @Layout.fill mask-scroll-y" contentClass="min-h-full justify-center gap-md" sound="reward">
                    {renderRewardGrid()}
                  </Scroll>
                </Show>
              </Show>
            }
          >
            <View class="relative @Layout.fill items-center justify-center p-xl gap-lg" role="status">
              <View class="relative items-center justify-center">
                <View class="absolute size-4xl rounded-capsule border border-gold/40 animate-pulse pointer-events-none" />
                <View class="size-3xl rounded-capsule bg-stage-surface border border-gold shadow-glow items-center justify-center animate-beat">
                  <Icon class="size-icon-display text-gold animate-charge" name={props.icon || "bag"} />
                </View>
              </View>
              <View class="items-center gap-xs">
                <Text class="font-display text-lg font-bold text-stage-fg animate-pulse">
                  {state() === "loading" ? t("meta.loading") : t("meta.reveal.revealing")}
                </Text>
                <View class="w-5xl h-meter-thin rounded-capsule bg-stage-raised overflow-hidden">
                  <View class="w-2/3 h-full rounded-capsule bg-gold animate-shimmer" />
                </View>
              </View>
            </View>
          </Show>
        }
      >
        <ErrorState body={props.error ?? ""} />
      </Show>

      <Show when={!props.error}>
        <View class="relative flex-row items-center w-full justify-center gap-sm pt-xs">
          <Show
            when={state() === "sealed"}
            fallback={
              <Show
                when={state() === "revealing" && (props.canSkip ?? true)}
                fallback={
                  <Show when={isAllRevealed()}>
                    <Button
                      variant="primary"
                      size="lg"
                      class="min-w-action px-xl max-w-full @max-reflow/reveal-body:@Layout.action.intrinsic"
                      disabled={props.disabled ?? false}
                      label={props.continueLabel || t("meta.continue")}
                      onPress={(e) => props.onContinue?.(e)}
                    >
                      <Text class="whitespace-nowrap">{props.continueLabel || t("meta.continue")}</Text>
                    </Button>
                  </Show>
                }
              >
                <Button
                  variant="primary"
                  size="lg"
                  class="min-w-action px-xl max-w-full @max-reflow/reveal-body:@Layout.action.intrinsic"
                  disabled={props.disabled ?? false}
                  label={t("meta.reveal.revealAll")}
                  onPress={handleRevealAll}
                >
                  <Text class="whitespace-nowrap">{t("meta.reveal.revealAll")}</Text>
                </Button>
              </Show>
            }
          >
            <Button
              variant="primary"
              size="lg"
              class="min-w-action px-xl max-w-full @max-reflow/reveal-body:@Layout.action.intrinsic"
              disabled={props.disabled ?? false}
              label={t("meta.reveal.open")}
              onPress={(e) => props.onOpen?.(e)}
            >
              <Text class="whitespace-nowrap">{t("meta.reveal.open")}</Text>
            </Button>
          </Show>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<RevealProps>> = {
  default: { title: "Abbey chest", kicker: "Expedition rewards", body: "Open the chest to see what your party recovered.", icon: "bag", state: "sealed" },
  loading: { state: "loading" },
  revealing: { title: "Abbey chest", kicker: "Expedition rewards", state: "revealing", canSkip: true },
  revealed: {
    title: "Abbey chest",
    kicker: "Expedition rewards · 4 found",
    state: "revealed",
    rewards: [
      { id: "blade", name: "Ember Blade of the Ninefold Gate", icon: "sword", amount: "", rarity: "legendary", fresh: true },
      { id: "band", name: "Moonlit Band", icon: "gem", amount: "", rarity: "rare", fresh: true },
      { id: "draught", name: "Healing draught", icon: "potion", amount: "×3", rarity: "uncommon", fresh: false },
      { id: "gold", name: "Gold", icon: "coin", amount: "×1,250", rarity: "common", fresh: false },
    ],
  },
  empty: { state: "revealed", rewards: [] },
  error: { error: "Your rewards are saved. Reconnect to view them." },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {
  open: "Open the sealed rewards",
  skip: "Finish the reveal early",
  inspect: "Inspect a revealed reward by its key",
  continue: "Continue after the reveal",
  retry: "Retry the reveal",
} as const;
