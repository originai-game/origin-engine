import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import "./meta.en.strings.ts";

export interface PassReward {
  /** The reward's key, reported with claim. */
  id: string;
  /** The tier it belongs to, as the game labels it (1, 50): rewards of one tier share a column, in order of first appearance; the column whose tier equals level is the current one. */
  tier: string;
  /** On the premium lane, sealed with a lock until premiumUnlocked; false is the free lane. A tier holds one reward per lane; a second is ignored. */
  premium: boolean;
  /** Its name, under its tile and in the preview. */
  name: string;
  /** Its icon, large on its tile and in the preview. */
  icon: string;
  /** Its amount as the game words it (×5, 500, Look), on the tile's corner; empty hides it. */
  amount: string;
  /** A line about it in the preview; empty hides it. */
  detail: string;
  /** locked, available or claimed, as the game decides; available can be claimed on the free lane or with premiumUnlocked, and any other word reads as locked. A tier is reached (its rail lit) when either of its rewards is not locked. */
  state: string;
}

interface TierColumn {
  tier: string;
  premium: PassReward | undefined;
  free: PassReward | undefined;
  reached: boolean;
  current: boolean;
}

function RewardTile(p: {
  reward: PassReward | undefined;
  unlocked: boolean;
  selected: boolean;
  disabled: boolean;
  onSelect: (id: string) => void;
  onClaim?: ((e: UiEvent, key?: string) => void) | undefined;
}) {
  const lane = (premium: boolean) => (premium ? "premium" : "free");
  return (
    <Show when={p.reward} fallback={<View class={`w-art h-4xl ${packClass("PassTrack", "tile", "blank")}`} />}>
      {(item) => {
        const claimed = () => item().state === "claimed";
        const ready = () => item().state === "available" && (!item().premium || p.unlocked);
        const sealed = () => item().premium && !p.unlocked;
        const state = () => (claimed() ? t("meta.claimed") : ready() ? t("meta.available") : t("meta.locked"));
        return (
          <View
            class={`group/tile relative w-art h-4xl items-center text-center gap-xs p-xs ${packClass("PassTrack", "tile", lane(item().premium))} ${packClass("PassTrack", "tile-state", claimed() ? "claimed" : ready() ? "ready" : "locked")} ${p.selected ? packClass("PassTrack", "tile-selected") : ""}`}
            role="button"
            tabIndex={0}
            selected={p.selected}
            label={t("meta.pass.reward", { tier: item().tier, name: item().name, state: state() })}
            onPress={() => p.onSelect(item().id)}
            cue="stamp"
            cueKey={claimed() ? `${item().id}-claimed` : ""}
          >
            <View class="relative @Layout.fill w-full items-center justify-center">
              <Icon class={`size-icon-display ${packClass("PassTrack", "reward-icon", claimed() ? "claimed" : undefined)}`} name={item().icon} />
              <Show when={item().amount}>
                <Text class={`absolute bottom-0 end-0 ${packClass("PassTrack", "reward-amount")}`}>{item().amount}</Text>
              </Show>
              <Show when={sealed() && !claimed()}>
                <View class={`absolute top-0 end-0 size-md items-center justify-center ${packClass("PassTrack", "lock")}`}>
                  <Icon class="size-icon" name="lock" />
                </View>
              </Show>
              <Show when={claimed()}>
                <View class={`absolute inset-0 items-center justify-center pointer-events-none`}>
                  <View class={`px-sm py-xxs ${packClass("PassTrack", "stamp")}`}>
                    <Icon class="size-icon-lg" name="check" />
                  </View>
                </View>
              </Show>
            </View>
            <Show when={ready()} fallback={<Text class={`max-w-full line-clamp-2 ${packClass("PassTrack", "reward-name")}`}>{item().name}</Text>}>
              <Button
                variant="primary"
                size="sm"
                class="w-full"
                disabled={p.disabled}
                label={t("meta.pass.reward", { tier: item().tier, name: item().name, state: state() })}
                onPress={(e) => {
                  p.onSelect(item().id);
                  p.onClaim?.(e, item().id);
                }}
              >
                <Text class="whitespace-nowrap">{t("meta.claim")}</Text>
              </Button>
            </Show>
          </View>
        );
      }}
    </Show>
  );
}

export interface PassTrackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses Season pass. */
  title?: string;
  /** The game's season name, a line beside the title; empty or omitted hides it. */
  season?: string;
  /** The game's already formatted time remaining, beside the season; no clock runs here. Empty or omitted hides it. */
  refresh?: string;
  /** The player's pass level as the game words it, on a large hex badge; a tier whose label equals it is the current one. Empty hides it. */
  level?: string;
  /** Progress to the next tier, a 0..1 fraction (clamped), supplied by the game. Default 0. */
  progress?: number;
  /** Progress words, such as 240 / 500 XP; empty uses a percent. */
  progressText?: string;
  /** The game owns the premium entitlement. Without it every premium reward is sealed. Default false. */
  premiumUnlocked?: boolean;
  /** The upgrade action's words while premium is sealed (Get premium), on a button in the header and in a sealed reward's preview; no purchase logic. Empty or omitted hides it. */
  upgradeLabel?: string;
  /** Keyed rewards in the game's order. Empty says No active season. Default []. */
  rewards?: ReadonlyArray<PassReward>;
  /** Loading the track: a spinner stands in and no reward action is available. Default false. */
  loading?: boolean;
  /** A failure explanation, shown with Retry in place of the track; empty or omitted is no error. */
  error?: string;
  /** Disables Claim, Claim all and the upgrade while the game processes an operation. Default false. */
  disabled?: boolean;
  /** Fires when the player presses Claim on a tile or in the preview, for an available reward on the free lane or with premiumUnlocked; key is the reward's id. Without onClaimAll, Claim all fires it once per such reward. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Claim all (shown while any reward can be claimed), to claim every one at once; without it, Claim all reports claim for each. */
  onClaimAll?: (e: UiEvent) => void;
  /** Fires when the player presses the upgrade button (upgradeLabel), in the header or a sealed reward's preview; no key. */
  onUpgrade?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's season pass: their pass level and progress to the next tier,
 * each tier's free and premium rewards to claim, and the premium upgrade.
 * A season pass: the level on a large gold hex beside the XP bar and the
 * season's clock, then one horizontal track of tiers: a gold premium lane
 * (gilded, crowned, sealed with locks until the game unlocks it) over a
 * steel free lane, the tier numbers on a rail between them that lights up
 * to the current tier. Each reward is a tall tile with its icon large and
 * its amount big; a ready one carries a gold Claim, a claimed one wears a
 * stamp. A preview of the chosen reward sits at the end with the gold
 * Claim or Get premium; Claim all leads the header.
 *
 * Also known as: battle pass, reward track, tier rewards, premium pass, progression track, seasonal rewards.
 */
export function PassTrack(props: PassTrackProps) {
  const selectedId = createSignal("");
  const progress = () => Math.min(Math.max(props.progress ?? 0, 0), 1);
  const percent = () => Math.round(progress() * 100);

  const readyRewards = createMemo(() => {
    const unlocked = props.premiumUnlocked ?? false;
    return (props.rewards ?? []).filter((r) => r.state === "available" && (!r.premium || unlocked));
  });

  const columns = createMemo<TierColumn[]>(() => {
    const map = new Map<string, { tier: string; premium?: PassReward; free?: PassReward }>();
    for (const r of props.rewards ?? []) {
      let col = map.get(r.tier);
      if (!col) {
        col = { tier: r.tier };
        map.set(r.tier, col);
      }
      if (r.premium) col.premium ??= r;
      else col.free ??= r;
    }
    return Array.from(map.values()).map((col) => ({
      tier: col.tier,
      premium: col.premium,
      free: col.free,
      reached: [col.free, col.premium].some((r) => r && r.state !== "locked"),
      current: col.tier === props.level,
    }));
  });

  const inspected = createMemo<PassReward | undefined>(() => {
    const list = props.rewards ?? [];
    const picked = list.find((r) => r.id === selectedId());
    return picked ?? readyRewards()[0] ?? list[0];
  });

  const claimAll = (e: UiEvent) => {
    if (props.onClaimAll) props.onClaimAll(e);
    else for (const r of readyRewards()) props.onClaim?.(e, r.id);
  };
  const blocked = () => (props.disabled ?? false) || (props.loading ?? false) || !!props.error;

  return (
    <View
      class={`@container/pass-track-body @Layout.fill w-full gap-md ${packClass("PassTrack", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`}
      label={props.title || t("meta.pass.title")}
      busy={props.loading ?? false}
    >
      <View class={`flex-row flex-wrap items-center w-full gap-lg pb-sm ${packClass("PassTrack", "header")}`}>
        <Show when={props.level}>
          <View class={`size-xxl items-center justify-center ${packClass("PassTrack", "level")}`} label={t("meta.pass.level", { level: props.level })} cue="beat" cueKey={props.level}>
            <Text>{props.level}</Text>
          </View>
        </Show>
        <View class="@Layout.fill min-w-0 gap-xs">
          <View class="flex-row flex-wrap items-baseline gap-x-md">
            <Text class={packClass("PassTrack", "title")}>{props.title || t("meta.pass.title")}</Text>
            <Show when={props.season || props.refresh}>
              <Text class={packClass("PassTrack", "kicker")}>
                {props.season && props.refresh ? t("meta.pass.kicker", { season: props.season, refresh: props.refresh }) : props.season || props.refresh}
              </Text>
            </Show>
          </View>
          <View class="flex-row items-center gap-md w-full max-w-pane-md" role="progressbar" label={t("meta.pass.progress")} valueMin={0} valueMax={100} valueNow={percent()} valueText={props.progressText || `${percent()}%`}>
            <View class={`@Layout.fill h-meter-lg overflow-hidden ${packClass("PassTrack", "xp-track")}`}>
              <View class={`h-full ${packClass("PassTrack", "xp-fill")}`} style={{ width: `${percent()}%` }} />
            </View>
            <Text class={`whitespace-nowrap ${packClass("PassTrack", "progress")} ${packClass("Count", "roll")}`}>{props.progressText || `${formatNumber(percent())}%`}</Text>
          </View>
        </View>
        <View class="flex-row flex-wrap items-center gap-sm @max-reflow/pass-track-body:w-full">
          <Show when={!(props.premiumUnlocked ?? false) && props.upgradeLabel}>
            <Button variant={readyRewards().length > 0 ? "neutral" : "primary"} size="lg" disabled={blocked()} onPress={(e) => props.onUpgrade?.(e)}>
              <Icon class="size-icon-lg" name="crown" />
              <Text class="whitespace-nowrap">{props.upgradeLabel}</Text>
            </Button>
          </Show>
          <Show when={readyRewards().length > 0 && !props.loading && !props.error}>
            <Flourish kind="highlight">
              <Button variant="primary" size="lg" disabled={blocked()} onPress={claimAll}>
                <Icon class="size-icon-lg" name="claimAll" />
                <Text class="whitespace-nowrap">{t("meta.pass.claimAll", { count: formatNumber(readyRewards().length) })}</Text>
              </Button>
            </Flourish>
          </Show>
        </View>
      </View>

      <Show when={!(props.loading ?? false)} fallback={
        <View class="@Layout.fill items-center justify-center gap-sm" role="status">
          <Spinner size="lg" name={t("meta.loading")} />
        </View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={(props.rewards ?? []).length} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState title={t("meta.pass.empty")} icon="pass" /></View>}>
            <View class="@Layout.fill flex-row @max-reflow/pass-track-body:flex-col w-full gap-md min-h-0">
              <View class="@Layout.fill min-w-0 flex-row gap-sm" role="group" label={t("meta.pass.rewards")}>
                <View class="@Layout.content flex-col gap-sm py-xs @max-reflow/pass-track-body:hidden">
                  <View class={`w-action h-4xl items-center justify-center gap-xs ${packClass("PassTrack", "lane-label", "premium")}`}>
                    <Icon class="size-icon-xxl" name={(props.premiumUnlocked ?? false) ? "crown" : "lock"} />
                    <Text>{t("meta.pass.premium")}</Text>
                  </View>
                  <View class="h-control" />
                  <View class={`w-action h-4xl items-center justify-center gap-xs ${packClass("PassTrack", "lane-label", "free")}`}>
                    <Icon class="size-icon-xxl" name="pass" />
                    <Text>{t("meta.pass.free")}</Text>
                  </View>
                </View>
                <Scroll class="@Layout.fill min-w-0 mask-scroll-x" contentClass="flex-row items-start py-xs pe-xl gap-0" label={t("meta.pass.rewards")}>
                  <For each={columns()} key={(c) => c.tier}>
                    {(col, idx) => (
                      <View class="@Layout.content flex-col items-center gap-sm px-xs">
                        <View class={`p-xxs ${packClass("PassTrack", "lane", "premium")}`}>
                          <RewardTile reward={col().premium} unlocked={props.premiumUnlocked ?? false} selected={!!col().premium && inspected()?.id === col().premium?.id} disabled={props.disabled ?? false} onSelect={(id) => selectedId.set(id)} onClaim={props.onClaim} />
                        </View>
                        <View class="relative flex-row items-center justify-center w-full h-control">
                          <View class={`@Layout.fill h-meter-thick ${idx() === 0 ? "opacity-0" : packClass("PassTrack", "rail", col().reached ? "reached" : undefined)}`} />
                          <View class={`@Layout.content size-control items-center justify-center ${packClass("PassTrack", "tier", col().current ? "current" : col().reached ? "reached" : undefined)}`} label={t("meta.pass.tier", { tier: col().tier })}>
                            <Text class="whitespace-nowrap">{col().tier}</Text>
                          </View>
                          <View class={`@Layout.fill h-meter-thick ${idx() === columns().length - 1 ? "opacity-0" : packClass("PassTrack", "rail", col().reached && !col().current ? "reached" : undefined)}`} />
                        </View>
                        <View class={`p-xxs ${packClass("PassTrack", "lane", "free")}`}>
                          <RewardTile reward={col().free} unlocked={true} selected={!!col().free && inspected()?.id === col().free?.id} disabled={props.disabled ?? false} onSelect={(id) => selectedId.set(id)} onClaim={props.onClaim} />
                        </View>
                      </View>
                    )}
                  </For>
                </Scroll>
              </View>

              <Show when={inspected()}>
                {(sel) => {
                  const ready = () => sel().state === "available" && (!sel().premium || (props.premiumUnlocked ?? false));
                  const claimed = () => sel().state === "claimed";
                  const sealed = () => sel().premium && !(props.premiumUnlocked ?? false);
                  return (
                    <View class={`w-pane-xs @max-reflow/pass-track-body:w-full @Layout.content items-center text-center p-md gap-md ${packClass("PassTrack", "preview", sel().premium ? "premium" : undefined)}`} label={t("meta.pass.preview")}>
                      <Text class={packClass("PassTrack", "preview-lane", sel().premium ? "premium" : undefined)}>
                        {`${sel().premium ? t("meta.pass.premium") : t("meta.pass.free")} · ${t("meta.pass.tier", { tier: sel().tier })}`}
                      </Text>
                      <View class={`size-4xl items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", sel().premium ? "legendary" : "rare")}`}>
                        <Icon class="size-xxl" name={sel().icon} />
                      </View>
                      <View class="items-center gap-xxs">
                        <Text class={packClass("PassTrack", "preview-name")}>{sel().name}</Text>
                        <Show when={sel().amount}>
                          <Text class={packClass("PassTrack", "preview-amount")}>{sel().amount}</Text>
                        </Show>
                        <Show when={sel().detail}>
                          <Text class={packClass("PassTrack", "reward-detail")}>{sel().detail}</Text>
                        </Show>
                      </View>
                      <View class="mt-auto w-full">
                        <Show when={claimed()}>
                          <View class={`self-center px-md py-xs ${packClass("PassTrack", "stamp")}`}>
                            <Text>{t("meta.claimed")}</Text>
                          </View>
                        </Show>
                        <Show when={!claimed() && ready()}>
                          <Button variant="primary" size="lg" class="w-full" disabled={props.disabled ?? false} onPress={(e) => props.onClaim?.(e, sel().id)}>
                            <Text>{t("meta.claim")}</Text>
                          </Button>
                        </Show>
                        <Show when={!claimed() && !ready()}>
                          <Show when={sealed() && props.upgradeLabel} fallback={
                            <Text class={packClass("PassTrack", "locked")}>{sealed() ? t("meta.pass.requiresPremium") : t("meta.locked")}</Text>
                          }>
                            <Button variant="primary" size="lg" class="w-full" disabled={props.disabled ?? false} onPress={(e) => props.onUpgrade?.(e)}>
                              <Icon class="size-icon-lg" name="crown" />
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
          </Show>
        </Show>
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
      { id: "shard", tier: "1", premium: true, name: "Ember shard", icon: "flame", amount: "×5", detail: "Forges seasonal ember gear.", state: "available" },
      { id: "cloak", tier: "2", premium: true, name: "Ashen Cloak", icon: "armor", amount: "Look", detail: "Woven from cindercloth.", state: "available" },
      { id: "flame", tier: "3", premium: true, name: "Phoenix flame", icon: "flame", amount: "×2", detail: "Restores full vigor once.", state: "available" },
      { id: "blade", tier: "4", premium: true, name: "Ember Blade", icon: "sword", amount: "Skin", detail: "Legendary weapon skin with ember trails.", state: "locked" },
      { id: "crown", tier: "5", premium: true, name: "Sun Crown", icon: "crown", amount: "×1", detail: "A gleaming crown of the first dawn.", state: "locked" },
      { id: "stones", tier: "6", premium: true, name: "Moonstones", icon: "gem", amount: "×20", detail: "Used for high-tier enchanting.", state: "locked" },
      { id: "gold", tier: "1", premium: false, name: "Gold", icon: "coins", amount: "500", detail: "Standard currency spent with merchants.", state: "claimed" },
      { id: "keys", tier: "2", premium: false, name: "Chest keys", icon: "key", amount: "×3", detail: "Opens sealed expedition chests.", state: "claimed" },
      { id: "potions", tier: "3", premium: false, name: "Potions", icon: "potion", amount: "×5", detail: "Restores health during tough fights.", state: "available" },
      { id: "xp", tier: "4", premium: false, name: "XP boost", icon: "xp", amount: "1h", detail: "Double experience for an hour.", state: "locked" },
      { id: "map", tier: "5", premium: false, name: "Shrine map", icon: "map", amount: "×1", detail: "Reveals hidden shrines across the valley.", state: "locked" },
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
      { id: "skin", tier: "49", premium: true, name: "Ember Wings", icon: "sparkles", amount: "Look", detail: "Trails of embers behind you.", state: "claimed" },
      { id: "chest49", tier: "49", premium: false, name: "Gold", icon: "coins", amount: "2,000", detail: "", state: "claimed" },
      { id: "watcher", tier: "50", premium: true, name: "Watcher of the Ninefold Gate", icon: "crown", amount: "×1", detail: "An exclusive outfit for completing this season’s premium track.", state: "available" },
      { id: "chest", tier: "50", premium: false, name: "Gold", icon: "coins", amount: "5,000", detail: "Seasonal completion treasury.", state: "available" },
    ],
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { claim: "Claim the available reward by stable key", upgrade: "Inspect the premium upgrade", retry: "Retry loading the track" } as const;
