import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../../controls/badge";
import { Button } from "../../controls/button";
import { Progress } from "../../controls/progress";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./meta.en.strings.ts";

export interface PassReward {
  id: string;
  tier: string;
  premium: boolean;
  name: string;
  icon: string;
  amount: string;
  detail: string;
  state: string;
}

interface TierColumn {
  tier: string;
  premium: PassReward | undefined;
  free: PassReward | undefined;
  reached: boolean;
  current: boolean;
}

function PassRewardTile(p: {
  reward: PassReward | undefined;
  premiumLane: boolean;
  unlocked: boolean;
  selected: boolean;
  disabled: boolean;
  onSelect: (id: string) => void;
  onClaim?: (e: UiEvent, key?: string) => void;
}) {
  const r = () => p.reward;
  const ready = () => {
    const item = r();
    return !!item && item.state === "available" && (!item.premium || p.unlocked);
  };
  const claimed = () => r()?.state === "claimed";

  return (
    <Show
      when={r()}
      fallback={
        <View class="w-card h-4xl items-center justify-center p-sm rounded-card bg-well/40 border border-border-muted/60">
          <Text class="text-xs text-fg-subtle text-center">{t("meta.pass.noReward")}</Text>
        </View>
      }
    >
      {(item) => (
        <View
          class={`@Layout.content relative w-card h-4xl items-center text-center p-sm gap-xs transition duration-control ${packClass("Plate", "frame", "tight")} ${p.selected ? "ring-regular ring-focus bg-surface-raised" : "hover:bg-surface-hover"}`}
          role="button"
          tabIndex={0}
          selected={p.selected}
          label={t("meta.pass.reward", {
            tier: item().tier,
            name: item().name,
            state: claimed() ? t("meta.claimed") : ready() ? t("meta.available") : t("meta.locked"),
          })}
          onPress={() => p.onSelect(item().id)}
        >
          <View class="relative items-center justify-center size-xl">
            <View
              class={`items-center justify-center size-xl ${packClass("Tile", "frame")} ${item().premium ? packClass("Tile", "rarity", "legendary") : packClass("Tile", "rarity", "rare")}`}
            >
              <Icon
                class={`size-icon-xl ${packClass("PassTrack", "reward-icon", claimed() ? "claimed" : undefined)}`}
                name={item().icon}
              />
            </View>
            <Show when={claimed()}>
              <View class="absolute -top-xxs -end-xxs size-icon-sm rounded-capsule bg-success text-success-fg items-center justify-center shadow-sm pointer-events-none">
                <Icon class="size-icon-xxs" name="check" />
              </View>
            </Show>
            <Show when={!claimed() && item().premium && !p.unlocked}>
              <View class="absolute -top-xxs -end-xxs size-icon-sm rounded-capsule bg-well border border-border text-fg-muted items-center justify-center pointer-events-none">
                <Icon class="size-icon-xxs" name="lock" />
              </View>
            </Show>
            <Show when={item().amount}>
              <View class={`absolute -bottom-xxs -end-xxs pointer-events-none ${packClass("Tile", "badge")}`}>
                <Text class={`${packClass("PassTrack", "reward-amount")} text-2xs whitespace-nowrap`}>
                  {item().amount}
                </Text>
              </View>
            </Show>
          </View>
          <Text class={`${packClass("PassTrack", "reward-name")} text-xs max-w-full line-clamp-2`}>
            {item().name}
          </Text>
          <Show
            when={claimed()}
            fallback={
              <Show
                when={ready()}
                fallback={
                  <Badge tone="neutral" variant="soft" class="mt-auto">
                    <Text class="whitespace-nowrap">{t("meta.locked")}</Text>
                  </Badge>
                }
              >
                <Button
                  variant="primary"
                  size="sm"
                  class="mt-auto w-full"
                  disabled={p.disabled}
                  onPress={(e) => {
                    p.onSelect(item().id);
                    p.onClaim?.(e, item().id);
                  }}
                >
                  <Text class="whitespace-nowrap">{t("meta.claim")}</Text>
                </Button>
              </Show>
            }
          >
            <Badge tone="success" variant="soft" class="mt-auto">
              <Icon class="size-icon-xxs" name="check" />
              <Text class="whitespace-nowrap">{t("meta.claimed")}</Text>
            </Badge>
          </Show>
        </View>
      )}
    </Show>
  );
}

export interface PassTrackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Season pass. */
  title?: string;
  /** The game's season name, a kicker over the title. */
  season?: string;
  /** The game's already formatted time remaining, after the season in the kicker; no clock runs here. */
  refresh?: string;
  /** The player's pass level as the game words it, on a hexagon beside the progress; empty hides it. */
  level?: string;
  /** Progress to the next tier, 0 to 1, supplied by the game. Default 0. */
  progress?: number;
  /** Progress words, such as 240 / 500 XP; empty uses a percent. */
  progressText?: string;
  /** The game owns the premium entitlement. Without it every premium reward reads Locked. Default false. */
  premiumUnlocked?: boolean;
  /** Optional upgrade action while premium is not unlocked (Get premium); no purchase logic. */
  upgradeLabel?: string;
  /** Keyed rewards in the game's order: { id, tier, premium, name, icon, amount, detail, state }. state locked/available/claimed. Default []. */
  rewards?: ReadonlyArray<PassReward>;
  /** Loading the track; no reward action is available. Default false. */
  loading?: boolean;
  /** A failure explanation with retry; empty is no error. */
  error?: string;
  /** Prevent claims and upgrades while the game processes an operation. Default false. */
  disabled?: boolean;
  /** The claim event, with the row's key where it comes from a row. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** Claim all currently available rewards at once. Falls back to calling onClaim for each ready reward. */
  onClaimAll?: (e: UiEvent) => void;
  /** The upgrade event, with the row's key where it comes from a row. */
  onUpgrade?: (e: UiEvent, key?: string) => void;
}

/**
 * A season pass: synchronized single horizontal scroll of vertical Tier columns
 * (Premium over Free with a shared tier-level progress rail between them),
 * Claim All action, fixed 0..100 XP progress bar, and a highlighted reward
 * preview pane.
 */
export function PassTrack(props: PassTrackProps) {
  const selectedId = createSignal("");

  const clampedProgress = () => {
    const raw = props.progress ?? 0;
    return raw > 1 ? 1 : raw < 0 ? 0 : raw;
  };

  const progressPercent = () => Math.round(clampedProgress() * 100);

  const readyRewards = createMemo(() => {
    const unlocked = props.premiumUnlocked ?? false;
    return (props.rewards ?? []).filter((r) => r.state === "available" && (!r.premium || unlocked));
  });

  const tierColumns = createMemo<TierColumn[]>(() => {
    const map = new Map<string, { tier: string; premium?: PassReward; free?: PassReward }>();
    for (const r of props.rewards ?? []) {
      let col = map.get(r.tier);
      if (!col) {
        col = { tier: r.tier };
        map.set(r.tier, col);
      }
      if (r.premium) {
        if (!col.premium) col.premium = r;
      } else {
        if (!col.free) col.free = r;
      }
    }
    const levelNum = Number(props.level);
    const hasLevelNum = Number.isFinite(levelNum) && (props.level ?? "").trim() !== "";
    return Array.from(map.values()).map((col) => {
      const tNum = Number(col.tier);
      const reachedByState =
        col.free?.state === "claimed" ||
        col.free?.state === "available" ||
        col.premium?.state === "claimed" ||
        col.premium?.state === "available";
      const reached = hasLevelNum && Number.isFinite(tNum) ? tNum <= levelNum : reachedByState;
      const current = hasLevelNum && Number.isFinite(tNum) ? tNum === levelNum : false;
      return {
        tier: col.tier,
        premium: col.premium,
        free: col.free,
        reached,
        current,
      };
    });
  });

  const inspectedReward = createMemo<PassReward | undefined>(() => {
    const list = props.rewards ?? [];
    if (!list.length) return undefined;
    const picked = selectedId();
    if (picked) {
      const found = list.find((r) => r.id === picked);
      if (found) return found;
    }
    const ready = readyRewards();
    if (ready.length) return ready[0];
    const detailed = list.find((r) => r.detail.trim() !== "");
    if (detailed) return detailed;
    return list[0];
  });

  const handleClaimAll = (e: UiEvent) => {
    if (props.onClaimAll) {
      props.onClaimAll(e);
      return;
    }
    for (const r of readyRewards()) {
      props.onClaim?.(e, r.id);
    }
  };

  return (
    <View
      class={`@container/pass-track-body @Layout.fill w-full gap-md ${packClass("PassTrack", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("meta.pass.title")}
      busy={props.loading ?? false}
    >
      <View class={`absolute start-lg end-3/10 top-0 h-line ${packClass("PassTrack", "sheen")} pointer-events-none`} />
      <View class={`flex-row flex-wrap items-end min-h-control ${packClass("PassTrack", "header")} w-full py-xs px-lg gap-md`}>
        <View class="@Layout.viewport w-3xl gap-xxs @max-reflow/pass-track-body:@Layout.break">
          <Show when={props.season || props.refresh}>
            <Text class={packClass("PassTrack", "kicker")}>
              {props.season && props.refresh
                ? t("meta.pass.kicker", { season: props.season, refresh: props.refresh })
                : props.season || props.refresh}
            </Text>
          </Show>
          <Text class={packClass("PassTrack", "title")}>
            {props.title || t("meta.pass.title")}
          </Text>
        </View>
        <View class="flex-row flex-wrap items-center gap-sm @max-reflow/pass-track-body:w-full">
          <Show when={readyRewards().length > 0 && !(props.loading ?? false) && !props.error}>
            <Button
              variant="primary"
              size="sm"
              class="@max-reflow/pass-track-body:w-full"
              disabled={(props.disabled ?? false) || (props.loading ?? false) || !!props.error}
              onPress={handleClaimAll}
            >
              <Icon class="size-icon-xs" name="check" />
              <Text class="whitespace-nowrap">
                {t("meta.pass.claimAll", { count: formatNumber(readyRewards().length) })}
              </Text>
            </Button>
          </Show>
          <Show when={!(props.premiumUnlocked ?? false) && props.upgradeLabel}>
            <Button
              variant={readyRewards().length > 0 ? "outline" : "primary"}
              size="sm"
              class="max-w-full @max-reflow/pass-track-body:w-full"
              disabled={(props.disabled ?? false) || (props.loading ?? false) || !!props.error}
              onPress={(e) => props.onUpgrade?.(e)}
            >
              <Icon class="size-icon-xs text-gold" name="crown" />
              <Text class="whitespace-nowrap">{props.upgradeLabel}</Text>
            </Button>
          </Show>
        </View>
      </View>

      <Show
        when={props.loading ?? false}
        fallback={
          <Show
            when={props.error}
            fallback={
              <Show
                when={!(props.rewards ?? []).length}
                fallback={
                  <View class="@Layout.fill flex-col gap-md w-full px-lg pb-md">
                    <View class="flex-row items-center w-full gap-md">
                      <Show when={props.level}>
                        <View
                          class={`justify-center items-center ${packClass("PassTrack", "level")} gap-sm size-xl @Layout.content`}
                          label={t("meta.pass.level", { level: props.level })}
                        >
                          <Text>{props.level}</Text>
                        </View>
                      </Show>
                      <View class="@Layout.fill gap-xs">
                        <View class="flex-row items-baseline w-full flex-wrap gap-xs">
                          <Text class={`@Layout.fill ${packClass("PassTrack", "progress-label")}`}>
                            {t("meta.pass.progress")}
                          </Text>
                          <Text class={`${packClass("PassTrack", "progress")} whitespace-nowrap`}>
                            {props.progressText || `${formatNumber(progressPercent(), { decimals: 0 })}%`}
                          </Text>
                        </View>
                        <Progress
                          size="md"
                          value={progressPercent()}
                          label={t("meta.pass.progress")}
                        />
                      </View>
                    </View>

                    <View class="@Layout.fill flex-row @max-reflow/pass-track-body:flex-col w-full gap-md items-start">
                      <View class="@Layout.fill @Layout.viewport flex-row items-start gap-sm min-w-0" role="group" label={t("meta.pass.rewards")}>
                        <View class="self-start w-action @Layout.content flex-col py-xs gap-sm @max-reflow/pass-track-body:hidden">
                          <View class={`h-4xl justify-center ps-sm ${packClass("PassTrack", "premium")} gap-xxs`}>
                            <Text class="text-xs font-bold uppercase tracking-kicker">{t("meta.pass.premium")}</Text>
                            <Show when={!(props.premiumUnlocked ?? false)}>
                              <Text class={`${packClass("PassTrack", "locked")} text-2xs uppercase tracking-label`}>{t("meta.locked")}</Text>
                            </Show>
                          </View>
                          <View class="h-control items-center justify-center">
                            <Text class="text-xs font-bold uppercase tracking-kicker text-fg-subtle">
                              {t("meta.pass.tier", { tier: "" }).trim()}
                            </Text>
                          </View>
                          <View class={`h-4xl justify-center ps-sm ${packClass("PassTrack", "free")} gap-xxs`}>
                            <Text class="text-xs font-bold uppercase tracking-kicker">{t("meta.pass.free")}</Text>
                          </View>
                        </View>

                        <View class="relative @Layout.fill @Layout.viewport min-w-0">
                          <Scroll
                            class="w-full mask-scroll-x"
                            contentClass="flex-row items-start pe-xl ps-xxs py-xs gap-0"
                            label={t("meta.pass.rewards")}
                          >
                            <For each={tierColumns()} key={(col) => col.tier}>
                              {(col, idx) => (
                                <View class="@Layout.content flex-col items-center gap-sm">
                                  <View class="px-xs">
                                    <PassRewardTile
                                      reward={col().premium}
                                      premiumLane={true}
                                      unlocked={props.premiumUnlocked ?? false}
                                      selected={!!col().premium && inspectedReward()?.id === col().premium?.id}
                                      disabled={props.disabled ?? false}
                                      onSelect={(id) => selectedId.set(id)}
                                      {...(props.onClaim ? { onClaim: props.onClaim } : {})}
                                    />
                                  </View>

                                  <View class="relative flex-row items-center justify-center w-full h-control">
                                    <View
                                      class={`@Layout.fill h-meter-thin ${idx() === 0 ? "opacity-0" : col().reached ? "bg-gold" : "bg-track"}`}
                                    />
                                    <View
                                      class={`@Layout.content min-w-control-sm h-control-sm px-sm rounded-capsule items-center justify-center border ${
                                        col().current
                                          ? "bg-gold text-gold-fg border-gold shadow-glow-sm"
                                          : col().reached
                                            ? "bg-accent text-accent-fg border-accent"
                                            : "bg-well text-fg-muted border-border"
                                      }`}
                                    >
                                      <Text class="text-xs font-bold tabular-nums whitespace-nowrap">
                                        {col().tier}
                                      </Text>
                                    </View>
                                    <View
                                      class={`@Layout.fill h-meter-thin ${idx() === tierColumns().length - 1 ? "opacity-0" : col().reached && !col().current ? "bg-gold" : "bg-track"}`}
                                    />
                                  </View>

                                  <View class="px-xs">
                                    <PassRewardTile
                                      reward={col().free}
                                      premiumLane={false}
                                      unlocked={true}
                                      selected={!!col().free && inspectedReward()?.id === col().free?.id}
                                      disabled={props.disabled ?? false}
                                      onSelect={(id) => selectedId.set(id)}
                                      {...(props.onClaim ? { onClaim: props.onClaim } : {})}
                                    />
                                  </View>
                                </View>
                              )}
                            </For>
                          </Scroll>
                          <View class="absolute inset-y-0 end-0 w-lg bg-linear-to-r from-transparent to-surface pointer-events-none" />
                        </View>
                      </View>

                      <Show when={inspectedReward()}>
                        {(sel) => {
                          const isReady = () =>
                            sel().state === "available" && (!sel().premium || (props.premiumUnlocked ?? false));
                          const isClaimed = () => sel().state === "claimed";
                          const needsPremium = () => sel().premium && !(props.premiumUnlocked ?? false);
                          return (
                            <View
                              class={`w-pane-xs @max-reflow/pass-track-body:w-full @Layout.content flex-col p-md gap-md ${packClass("Well", "frame")} rounded-card`}
                              label={t("meta.pass.preview")}
                            >
                              <View class="flex-row items-center justify-between gap-xs">
                                <Badge tone={sel().premium ? "gold" : "neutral"} variant="solid">
                                  {sel().premium ? t("meta.pass.premium") : t("meta.pass.free")}
                                </Badge>
                                <Badge tone="neutral" variant="soft">
                                  {t("meta.pass.tier", { tier: sel().tier })}
                                </Badge>
                              </View>

                              <View class="items-center justify-center py-md">
                                <View
                                  class={`size-xxl items-center justify-center ${packClass("Tile", "frame")} ${sel().premium ? packClass("Tile", "rarity", "legendary") : packClass("Tile", "rarity", "rare")}`}
                                >
                                  <Icon class="size-icon-display text-fg" name={sel().icon} />
                                </View>
                              </View>

                              <View class="items-center text-center gap-xs">
                                <Text class="font-display text-lg font-bold text-fg">
                                  {sel().name}
                                </Text>
                                <Show when={sel().amount}>
                                  <Badge tone={sel().premium ? "gold" : "accent"} variant="soft">
                                    {sel().amount}
                                  </Badge>
                                </Show>
                                <Show when={sel().detail}>
                                  <Text class="text-caption text-fg-muted text-center">
                                    {sel().detail}
                                  </Text>
                                </Show>
                              </View>

                              <View class="mt-auto w-full gap-xs">
                                <Show when={isClaimed()}>
                                  <Badge tone="success" variant="soft" class="w-full justify-center py-xs">
                                    <Icon class="size-icon-xs" name="check" />
                                    <Text>{t("meta.claimed")}</Text>
                                  </Badge>
                                </Show>
                                <Show when={!isClaimed() && isReady()}>
                                  <Button
                                    variant="primary"
                                    size="md"
                                    class="w-full"
                                    disabled={props.disabled ?? false}
                                    onPress={(e) => props.onClaim?.(e, sel().id)}
                                  >
                                    <Text>{t("meta.claim")}</Text>
                                  </Button>
                                </Show>
                                <Show when={!isClaimed() && !isReady()}>
                                  <Show
                                    when={needsPremium() && props.upgradeLabel}
                                    fallback={
                                      <Badge tone="neutral" variant="soft" class="w-full justify-center py-xs">
                                        <Icon class="size-icon-xs" name="lock" />
                                        <Text>{needsPremium() ? t("meta.pass.requiresPremium") : t("meta.locked")}</Text>
                                      </Badge>
                                    }
                                  >
                                    <Button
                                      variant="primary"
                                      size="md"
                                      class="w-full"
                                      disabled={props.disabled ?? false}
                                      onPress={(e) => props.onUpgrade?.(e)}
                                    >
                                      <Icon class="size-icon-xs" name="crown" />
                                      <Text>{props.upgradeLabel}</Text>
                                    </Button>
                                  </Show>
                                </Show>
                              </View>
                            </View>
                          );
                        }}
                      </Show>
                    </View>
                  </View>
                }
              >
                <EmptyState title={t("meta.pass.empty")} icon="bag" />
              </Show>
            }
          >
            <ErrorState body={props.error ?? ""} />
          </Show>
        }
      >
        <View class="flex-row items-center p-lg gap-sm" role="status">
          <Spinner name={t("meta.loading")} />
          <Text>{t("meta.loading")}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<PassTrackProps>> = {
  default: {
    title: "",
    season: "Season of Embers",
    refresh: "Ends in 12 days",
    level: "3",
    progress: 0.48,
    progressText: "240 / 500 XP",
    premiumUnlocked: false,
    upgradeLabel: "Get premium",
    rewards: [
      { id: "shard", tier: "1", premium: true, name: "Ember shard", icon: "fire", amount: "×5", detail: "Forges seasonal ember gear.", state: "available" },
      { id: "cloak", tier: "2", premium: true, name: "Ashen Cloak", icon: "shield", amount: "Look", detail: "Woven from cindercloth.", state: "available" },
      { id: "flame", tier: "3", premium: true, name: "Phoenix flame", icon: "fire", amount: "×2", detail: "Restores full vigor once.", state: "available" },
      { id: "blade", tier: "4", premium: true, name: "Ember Blade", icon: "sword", amount: "Skin", detail: "Legendary weapon skin with ember trails.", state: "locked" },
      { id: "crown", tier: "5", premium: true, name: "Sun Crown", icon: "crown", amount: "×1", detail: "A gleaming crown of the first dawn.", state: "locked" },
      { id: "stones", tier: "6", premium: true, name: "Moonstones", icon: "gem", amount: "×20", detail: "Used for high-tier enchanting.", state: "locked" },
      { id: "gold", tier: "1", premium: false, name: "Gold", icon: "coin", amount: "500", detail: "Standard currency spent with merchants.", state: "claimed" },
      { id: "keys", tier: "2", premium: false, name: "Chest keys", icon: "key", amount: "×3", detail: "Opens sealed expedition chests.", state: "claimed" },
      { id: "potions", tier: "3", premium: false, name: "Potions", icon: "potion", amount: "×5", detail: "Restores health during tough fights.", state: "available" },
      { id: "leaf", tier: "4", premium: false, name: "Silverleaf", icon: "leaf", amount: "×10", detail: "Alchemical catalyst gathered at dusk.", state: "locked" },
      { id: "map", tier: "5", premium: false, name: "Scroll", icon: "map", amount: "×1", detail: "Reveals hidden shrines across the valley.", state: "locked" },
      { id: "gems", tier: "6", premium: false, name: "Gems", icon: "gem", amount: "100", detail: "Premium currency for store offers.", state: "locked" },
    ],
  },
  empty: { rewards: [] },
  loading: { loading: true },
  error: { error: "The season service is unavailable. Your progress is saved." },
  premium: {
    season: "Season of Embers",
    level: "50",
    premiumUnlocked: true,
    progress: 1,
    progressText: "Season complete",
    rewards: [
      { id: "skin", tier: "50", premium: true, name: "Watcher of the Ninefold Gate", icon: "crown", amount: "×1", detail: "An exclusive outfit for completing this season’s premium track.", state: "available" },
      { id: "chest", tier: "50", premium: false, name: "Gold", icon: "coin", amount: "5,000", detail: "Seasonal completion treasury.", state: "claimed" },
    ],
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { claim: "Claim the available reward by stable key", upgrade: "Inspect the premium upgrade", retry: "Retry loading the track" } as const;
