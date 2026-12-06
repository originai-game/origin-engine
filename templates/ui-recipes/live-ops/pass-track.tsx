import { For, Icon, Scroll, Show, Text, View, createMemo, createSignal, formatNumber, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "@origingame/engine/ui/controls";
import { Panel } from "@origingame/engine/ui/controls";
import { Progress } from "@origingame/engine/ui/controls";
import { ErrorState } from "@origingame/engine/ui/game";
import { GameTile } from "@origingame/engine/ui/game";
import { Spinner } from "@origingame/engine/ui/game";
import "./meta.en.strings.ts";

export interface PassReward {
  /** The reward's key, reported with claim. */
  id: string;
  /** The tier it belongs to, as the game labels it (1, 50): rewards of one tier share a column, in order of first appearance; the column whose tier equals level is the current one. */
  tier: string;
  /** On the premium lane, sealed with a lock until premiumUnlocked; false is the free lane. A tier holds one reward per lane; a second is ignored. */
  premium: boolean;
  /** Its name, in its slot's label and the preview. */
  name: string;
  /** Its icon, on its slot and in the preview. */
  icon: string;
  /** Its amount as the game words it (×5, 500, Look), on the slot's corner; empty hides it. */
  amount: string;
  /** A line about it in the preview; empty hides it. */
  detail: string;
  /** locked, available or claimed, as the game decides; available can be claimed on the free lane or with premiumUnlocked, and any other word reads as locked. A tier is reached (its track lit) when either of its rewards is not locked. */
  state: string;
}

interface TierColumn {
  tier: string;
  premium: PassReward | undefined;
  free: PassReward | undefined;
  reached: boolean;
  current: boolean;
}

function RewardSlot(p: {
  reward: PassReward | undefined;
  unlocked: boolean;
  selected: boolean;
  onSelect: (id: string) => void;
}) {
  return (
    <View class="@Layout.content w-art items-center justify-center">
      <Show when={p.reward} fallback={<GameTile size="md" empty />}>
        {(item) => {
          const claimed = () => item().state === "claimed";
          const ready = () => item().state === "available" && (!item().premium || p.unlocked);
          const sealed = () => (item().premium && !p.unlocked) || (!ready() && !claimed());
          const state = () => (claimed() ? t("meta.claimed") : ready() ? t("meta.available") : t("meta.locked"));
          return (
            <View class="relative" cue="stamp" cueKey={claimed() ? `${item().id}-claimed` : ""}>
              <GameTile
                size="md"
                icon={item().icon}
                name={item().name}
                label={t("meta.pass.reward", { tier: item().tier, name: item().name, state: state() })}
                rarity={item().premium ? "legendary" : "common"}
                selected={p.selected}
                active={ready()}
                locked={sealed() && !claimed()}
                onPress={() => p.onSelect(item().id)}
              >
                <Show when={item().amount}>
                  <Text class={`absolute bottom-xxs end-xs ${packClass("PassTrack", "reward-amount")}`}>{item().amount}</Text>
                </Show>
              </GameTile>
              <Show when={claimed()}>
                <View class="absolute -top-xs -start-xs size-sm items-center justify-center pointer-events-none">
                  <View class={`size-icon-xs @Surface.mark`} />
                </View>
              </Show>
            </View>
          );
        }}
      </Show>
    </View>
  );
}

export interface PassTrackProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses Season pass. */
  title?: string;
  /** The game's season name, the kicker under the title; empty or omitted hides it. */
  season?: string;
  /** The game's already formatted time remaining, in the kicker after the season; no clock runs here. Empty or omitted hides it. */
  refresh?: string;
  /** The player's pass level as the game words it, a figure at the foot band's start; a tier whose label equals it is the current one. Empty hides it. */
  level?: string;
  /** Progress to the next tier, a 0..1 fraction (clamped), supplied by the game. Default 0. */
  progress?: number;
  /** Progress words, such as 240 / 500 XP; empty uses a percent. */
  progressText?: string;
  /** The game owns the premium entitlement. Without it every premium reward is sealed. Default false. */
  premiumUnlocked?: boolean;
  /** The upgrade action's words while premium is sealed (Get premium), on a button in the foot band and in a sealed reward's preview; no purchase logic. Empty or omitted hides it. */
  upgradeLabel?: string;
  /** Keyed rewards in the game's order. Empty says No active season. Default []. */
  rewards?: ReadonlyArray<PassReward>;
  /** Loading the track: a spinner stands in and no reward action is available. Default false. */
  loading?: boolean;
  /** A failure explanation, shown with Retry in place of the track; empty or omitted is no error. */
  error?: string;
  /** Disables Claim, Claim all and the upgrade while the game processes an operation. Default false. */
  disabled?: boolean;
  /** Fires when the player presses Claim in the preview, for an available reward on the free lane or with premiumUnlocked; key is the reward's id. Without onClaimAll, Claim all fires it once per such reward. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Claim all in the foot band or `confirm` (while any reward can be claimed), to claim every one at once; without it, Claim all reports claim for each. */
  onClaimAll?: (e: UiEvent) => void;
  /** Fires when the player presses the upgrade button (upgradeLabel), in the foot band or a sealed reward's preview: the event only. */
  onUpgrade?: (e: UiEvent) => void;
  /** Fires when the player presses Retry under the error: the event only. */
  onRetry?: (e: UiEvent) => void;
}

/**
 * The player's season pass: their pass level and progress to the next tier,
 * each tier's free and premium rewards to claim, and the premium upgrade.
 * A window whose band names the season and its clock: a reward track of
 * slots, the premium lane on a gilt band (its slots sealed with a lock
 * until the game unlocks it) over the free lane, the tier figures on a
 * framed track between them whose gold fill runs to the current tier. A
 * ready slot is lit, a claimed one quiet under a gilt mark, the chosen one
 * rimmed gilt and shown in a well at the end with its name, figure and the
 * gold Claim or the upgrade. The foot band carries the level and its meter
 * to the next tier at the start, the upgrade and the keyed Claim all at
 * the end.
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
  const lane = (premium: boolean) => (
    <View class={`flex-row items-center h-xxl px-xs gap-0 ${packClass("PassTrack", "lane", premium ? "premium" : "free")}`} focusGroup="stop">
      <For each={columns()} key={(c) => c.tier}>
        {(col) => {
          const r = () => (premium ? col().premium : col().free);
          return <RewardSlot reward={r()} unlocked={premium ? (props.premiumUnlocked ?? false) : true} selected={!!r() && inspected()?.id === r()?.id} onSelect={(id) => selectedId.set(id)} />;
        }}
      </For>
    </View>
  );

  return (
    <Panel
      onAction={readyRewards().length > 0 && !blocked() ? { confirm: claimAll } : undefined}
      class={`@container/pass-track-body @Layout.fill w-full ${props.class ?? ""}`}
      variant="flush"
      icon="pass"
      title={props.title || t("meta.pass.title")}
      subtitle={props.season && props.refresh ? t("meta.pass.kicker", { season: props.season, refresh: props.refresh }) : props.season || props.refresh || ""}
      busy={props.loading ?? false}
      footer={() => (
        <>
          <Show when={props.level}>
            <Text class={`whitespace-nowrap ${packClass("PassTrack", "level")}`} cue="beat" cueKey={props.level}>{t("meta.pass.level", { level: props.level })}</Text>
          </Show>
          <Progress class="w-pane-xs max-w-1/3" value={percent()} label={t("meta.pass.progress")} />
          <Text class={`whitespace-nowrap ${packClass("PassTrack", "progress")} ${packClass("Count", "roll")}`}>{props.progressText || `${formatNumber(percent())}%`}</Text>
          <View class="@Layout.fill" />
          <Show when={!(props.premiumUnlocked ?? false) && props.upgradeLabel}>
            <Button size="sm" leadingIcon="crown" disabled={blocked()} onPress={(e) => props.onUpgrade?.(e)}>
              <Text class="whitespace-nowrap">{props.upgradeLabel}</Text>
            </Button>
          </Show>
          <Show when={readyRewards().length > 0 && !props.loading && !props.error}>
            <Button variant="primary" size="sm" action="confirm" class={packClass("PassTrack", "claim-all")} disabled={blocked()} onPress={claimAll}>
              <Text class="whitespace-nowrap">{t("meta.pass.claimAll", { count: formatNumber(readyRewards().length) })}</Text>
            </Button>
          </Show>
        </>
      )}
    >
      <Show when={!(props.loading ?? false)} fallback={
        <View class="@Layout.fill min-h-5xl items-center justify-center gap-sm" role="status">
          <Spinner size="lg" name={t("meta.loading")} />
        </View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={(props.rewards ?? []).length} fallback={<View class="@Layout.fill min-h-5xl items-center justify-center"><Text class={packClass("PassTrack", "empty")}>{t("meta.pass.empty")}</Text></View>}>
            <View class="@Layout.fill flex-row @max-xxl/pass-track-body:flex-col w-full gap-md p-5 @max-xxl/pass-track-body:p-4 min-h-0">
              <View class="@Layout.fill min-w-0 flex-row gap-sm" role="group" label={t("meta.pass.rewards")}>
                <View class="@Layout.content flex-col justify-center gap-0 @max-reflow/pass-track-body:hidden">
                  <View class="w-action h-xxl items-center justify-center gap-xs">
                    <Icon class={`size-icon-xl ${packClass("PassTrack", "lane-icon", "premium")}`} name={(props.premiumUnlocked ?? false) ? "crown" : "lock"} />
                    <Text class={packClass("PassTrack", "lane-label", "premium")}>{t("meta.pass.premium")}</Text>
                  </View>
                  <View class="h-control" />
                  <View class="w-action h-xxl items-center justify-center gap-xs">
                    <Icon class={`size-icon-xl ${packClass("PassTrack", "lane-icon")}`} name="pass" />
                    <Text class={packClass("PassTrack", "lane-label")}>{t("meta.pass.free")}</Text>
                  </View>
                </View>
                <Scroll class="@Layout.fill min-w-0 mask-scroll-x" scrollbar={false} contentClass="flex-col items-start justify-center min-h-full pe-xl gap-0" label={t("meta.pass.rewards")}>
                  {lane(true)}
                  <View class="flex-row items-center h-control px-xs gap-0">
                    <For each={columns()} key={(c) => c.tier}>
                      {(col, idx) => (
                        <View class="@Layout.content relative flex-row items-center justify-center w-art h-control">
                          <View class={`@Layout.fill h-meter-thick ${idx() === 0 ? "opacity-0" : packClass("PassTrack", "rail", col().reached ? "reached" : undefined)}`} />
                          <View class={`@Layout.content min-w-md h-md px-xs items-center justify-center ${packClass("PassTrack", "tier", col().current ? "current" : col().reached ? "reached" : undefined)}`} label={t("meta.pass.tier", { tier: col().tier })}>
                            <Text class="whitespace-nowrap">{col().tier}</Text>
                          </View>
                          <View class={`@Layout.fill h-meter-thick ${idx() === columns().length - 1 ? "opacity-0" : packClass("PassTrack", "rail", col().reached && !col().current ? "reached" : undefined)}`} />
                        </View>
                      )}
                    </For>
                  </View>
                  {lane(false)}
                </Scroll>
              </View>

              <Show when={inspected()}>
                {(sel) => {
                  const ready = () => sel().state === "available" && (!sel().premium || (props.premiumUnlocked ?? false));
                  const claimed = () => sel().state === "claimed";
                  const sealed = () => sel().premium && !(props.premiumUnlocked ?? false);
                  return (
                    <View class={`w-pane-xs @max-xxl/pass-track-body:w-full @Layout.content items-center text-center p-md gap-sm @Surface.well`} label={t("meta.pass.preview")}>
                      <Text class={packClass("PassTrack", "preview-lane", sel().premium ? "premium" : undefined)}>
                        {`${sel().premium ? t("meta.pass.premium") : t("meta.pass.free")} · ${t("meta.pass.tier", { tier: sel().tier })}`}
                      </Text>
                      <GameTile size="lg" icon={sel().icon} name={sel().name} rarity={sel().premium ? "legendary" : "rare"} />
                      <View class="items-center gap-xxs">
                        <Text class={packClass("PassTrack", "preview-name")}>{sel().name}</Text>
                        <Show when={sel().amount}>
                          <Text class={packClass("PassTrack", "preview-amount")}>{sel().amount}</Text>
                        </Show>
                        <Show when={sel().detail}>
                          <Text class={packClass("PassTrack", "reward-detail")}>{sel().detail}</Text>
                        </Show>
                      </View>
                      <View class="mt-auto w-full items-center">
                        <Show when={claimed()}>
                          <View class="flex-row items-center gap-xs">
                            <View class={`size-icon-xs @Surface.mark`} />
                            <Text class={packClass("PassTrack", "locked")}>{t("meta.claimed")}</Text>
                          </View>
                        </Show>
                        <Show when={!claimed() && ready()}>
                          <Button variant="primary" size="md" class="w-full" disabled={props.disabled ?? false} onPress={(e) => props.onClaim?.(e, sel().id)}>
                            <Text>{t("meta.claim")}</Text>
                          </Button>
                        </Show>
                        <Show when={!claimed() && !ready()}>
                          <Show when={sealed() && props.upgradeLabel} fallback={
                            <Text class={packClass("PassTrack", "locked")}>{sealed() ? t("meta.pass.requiresPremium") : t("meta.locked")}</Text>
                          }>
                            <Button variant="primary" size="md" class="w-full" leadingIcon="crown" disabled={props.disabled ?? false} onPress={(e) => props.onUpgrade?.(e)}>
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
    </Panel>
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
export const actions = { confirm: "Claim" } as const;
