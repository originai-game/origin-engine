import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { GameTile } from "../base/game-tile";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import "./meta.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);
const rarityOf = (r: string | undefined) => (r && RARITIES.has(r) ? r : "common");

function rarityLabel(tier: string): string {
  if (tier === "mythic") return t("meta.rarity.mythic");
  if (tier === "legendary") return t("meta.rarity.legendary");
  if (tier === "epic") return t("meta.rarity.epic");
  if (tier === "rare") return t("meta.rarity.rare");
  if (tier === "uncommon") return t("meta.rarity.uncommon");
  return t("meta.rarity.common");
}

export interface RevealReward {
  /** The reward's key, reported with inspect; a new key pops in with its burst and sound. */
  id: string;
  /** Its name under its slot, clamped to two lines. */
  name: string;
  /** Its icon, large on its slot. */
  icon: string;
  /** The game's formatted amount (×3, 1,250); empty hides it. */
  amount: string;
  /** common, uncommon, rare, epic, legendary or mythic (any other word is common): its slot's rim, its burst and the word under it. */
  rarity: string;
  /** New to the player: a gold New kicker under its slot. */
  fresh: boolean;
}

export interface RevealProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses Rewards. */
  title?: string;
  /** A line over the title naming where the rewards come from (Expedition rewards); empty or omitted hides it. */
  kicker?: string;
  /** A line under the sealed prize (Open the chest to see what your party recovered); empty or omitted hides it. */
  body?: string;
  /** The sealed prize's icon (chest, crate, gift, lootBag); empty or omitted uses the chest. */
  icon?: string;
  /** The prize's rarity (common, uncommon, rare, epic, legendary, mythic): the emblem's rim and the colour of its light; empty, omitted or any other word is legendary. */
  rarity?: string;
  /**
   * The stage, which the game drives: sealed (the prize waits, Open), loading
   * (the game is fetching it), opening (the prize charges and bursts) or
   * revealed (the rewards the game passes arrive one after another). No roll,
   * timer or reward runs here. Any other word shows the prize with no button. Default "sealed".
   */
  state?: string;
  /** The rewards the game has revealed so far, in the order they arrive; a reward the game appends pops in with its burst and sound. More than six scroll; none once revealed says No rewards this time. Default []. */
  rewards?: ReadonlyArray<RevealReward>;
  /** The total as the game words it (Total value 3,400 gold), under the rewards once revealed; empty or omitted hides it. */
  total?: string;
  /** Offer Reveal all while opening or while rewards still arrive; the game decides what skipping does. Default true. */
  canSkip?: boolean;
  /** Every reward is out: Continue shows and Reveal all goes; it counts only once state is revealed. Default true. */
  complete?: boolean;
  /** Continue wording (Claim, Continue); empty or omitted uses Continue. */
  continueLabel?: string;
  /** Prevent opening, skipping, inspecting and continuing. Default false. */
  disabled?: boolean;
  /** Fires when the player presses Continue or `confirm` (once revealed and complete): the event only. */
  onContinue?: (e: UiEvent) => void;
  /** Fires when the player presses a revealed reward's slot; key is the reward's id. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Open or `confirm` while the state is sealed: the event only; the game moves the state on. */
  onOpen?: (e: UiEvent) => void;
  /** Fires when the player presses Reveal all or `details` (with canSkip while opening, or revealed but not complete): the event only. */
  onSkip?: (e: UiEvent) => void;
}

/**
 * Shows the player what they won from a chest, crate or gift as the game
 * reveals it: the sealed prize to open, then each reward with its rarity.
 * A reward ceremony staged on a dark scrim over the scene: a ruled title
 * capped with diamonds under its kicker; the sealed prize as a large
 * diamond emblem in its rarity's rim over gilt sweeps and its rarity's
 * light, breathing while it waits for the keyed gold Open; a charge while
 * the game opens it; then the rewards it passes arrive one after another
 * as rarity-rimmed slots (a burst, the reward sound and a pop for each)
 * with their names and rarity in its ink, a New kicker on a fresh one, the
 * game's total as a gold figure and the keyed Continue. The game drives
 * every stage through `state` and `rewards`; the component decides no
 * contents.
 *
 * Also known as: loot box, chest opening, gacha pull, unboxing, loot drop, reward ceremony.
 */
export function Reveal(props: RevealProps) {
  const state = () => props.state ?? "sealed";
  const prize = () => (props.rarity && RARITIES.has(props.rarity) ? props.rarity : "legendary");
  const rewards = () => props.rewards ?? [];
  const opening = () => state() === "opening";
  const revealed = () => state() === "revealed";
  const complete = () => revealed() && (props.complete ?? true);
  const title = () => props.title || t("meta.reveal.title");
  const skippable = () => (opening() || (revealed() && !complete())) && (props.canSkip ?? true);
  const disabled = () => props.disabled ?? false;

  const medallion = (size: string) => (
    <View class={`relative items-center justify-center ${size}`}>
      <View class={`absolute -inset-xxl ${packClass("Reveal", "rays")}`} />
      <View class={`absolute -inset-xl ${packClass("Reveal", "glow", prize())}`} />
      <View class={`absolute inset-0 items-center justify-center ${opening() ? packClass("Reveal", "emblem-charge") : packClass("Reveal", "emblem-idle")}`}>
        <View class={`absolute inset-1/8 ${packClass("Reveal", "emblem")} ${packClass("Tile", "rarity", prize())}`} />
        <Icon class={`relative size-1/2 ${packClass("Reveal", "emblem-icon")}`} name={props.icon || "chest"} />
      </View>
    </View>
  );

  const rewardSlot = (reward: () => RevealReward) => {
    const tier = () => rarityOf(reward().rarity);
    return (
      <View class={`@Layout.content w-action items-center gap-1.5 ${packClass("List", "item")}`} data-rarity={tier()}>
        <View class="min-h-glyph-lg items-center justify-center">
          <Show when={reward().fresh}>
            <Text class={packClass("Reveal", "new")}>{t("meta.new")}</Text>
          </Show>
        </View>
        <Flourish kind="reveal" rarity={tier()} shots={[{ id: reward().id }]}>
          <View class="relative" sound="reward" cue="pop" cueKey={reward().id}>
            <GameTile
              size="lg"
              icon={reward().icon}
              name={reward().name}
              label={t("meta.reveal.reward", { name: reward().name, rarity: rarityLabel(tier()) })}
              rarity={tier()}
              disabled={disabled()}
              onPress={(e) => props.onInspect?.(e, reward().id)}
            >
              <Show when={reward().amount}>
                <Text class={`absolute bottom-xxs end-xs ${packClass("Reveal", "reward-amount")}`}>{reward().amount}</Text>
              </Show>
            </GameTile>
          </View>
        </Flourish>
        <View class="w-full items-center gap-0.5 pt-1">
          <Text class={`max-w-full line-clamp-2 text-center ${packClass("Reveal", "reward-name")}`}>{reward().name}</Text>
          <Text class={packClass("Reveal", "reward-tier", tier())}>{rarityLabel(tier())}</Text>
        </View>
      </View>
    );
  };

  const grid = () => (
    <View
      class={`flex-row flex-wrap justify-center items-start w-full p-md gap-x-lg gap-y-md ${packClass("List", "cascade")}`}
      label={title()}
    >
      <For each={rewards()} key={(r) => r.id}>{(r) => rewardSlot(r)}</For>
    </View>
  );

  return (
    <View
      class={`@container/reveal-body relative @Layout.fill w-full items-center gap-md p-lg overflow-hidden ${packClass("Reveal", "root")} ${props.class ?? ""}`}
      label={title()}
      busy={state() === "loading" || opening()}
      onAction={{
        confirm: (e) => {
          if (disabled()) return;
          if (state() === "sealed") props.onOpen?.(e);
          else if (complete()) props.onContinue?.(e);
        },
        details: (e) => { if (!disabled() && skippable()) props.onSkip?.(e); },
      }}
    >
      <View class={`absolute inset-0 pointer-events-none ${packClass("Reveal", "stage")}`} />

      <View class="relative w-full items-center text-center gap-sm">
        <Show when={props.kicker}>
          <Text class={packClass("Reveal", "kicker")}>{props.kicker}</Text>
        </Show>
        <View class="flex-row items-center justify-center gap-md w-full">
          <View class={`@Layout.fill max-w-3xl @Frame.ornament`} />
          <View class={`size-dot-lg @Layout.content @Surface.mark`} />
          <Text class={`min-w-0 ${packClass("Reveal", "title")}`}>{title()}</Text>
          <View class={`size-dot-lg @Layout.content @Surface.mark`} />
          <View class={`@Layout.fill max-w-3xl @Frame.ornament`} />
        </View>
      </View>

      <Show
        when={revealed()}
        fallback={
          <View class="relative @Layout.fill items-center justify-center w-full gap-xl" role={state() === "loading" ? "status" : undefined}>
            {medallion("size-6xl @max-reflow/reveal-body:size-4xl")}
            <Show
              when={state() === "loading"}
              fallback={
                <Show when={opening()} fallback={
                  <Show when={props.body}>
                    <Text class={`max-w-pane-sm text-center ${packClass("Reveal", "body")}`}>{props.body}</Text>
                  </Show>
                }>
                  <Text class={packClass("Reveal", "status")} sound="open">{t("meta.reveal.revealing")}</Text>
                </Show>
              }
            >
              <View class="flex-row items-center gap-sm">
                <Spinner size="sm" tone="stage" name={t("meta.loading")} />
                <Text class={packClass("Reveal", "status")}>{t("meta.loading")}</Text>
              </View>
            </Show>
          </View>
        }
      >
        <Show
          when={rewards().length}
          fallback={
            <View class="relative @Layout.fill items-center justify-center w-full gap-lg">
              {medallion("size-4xl")}
              <Text class={packClass("Reveal", "body")}>{t("meta.reveal.empty")}</Text>
            </View>
          }
        >
          <View class="relative @Layout.fill w-full items-center gap-md min-h-0">
            <View class="@Layout.content">{medallion("size-xxl")}</View>
            <Show when={rewards().length > 6} fallback={<View class="w-full @Layout.fill justify-center">{grid()}</View>}>
              <Scroll class="w-full @Layout.fill mask-scroll-y" contentClass="min-h-full justify-center">{grid()}</Scroll>
            </Show>
            <Show when={props.total}>
              <Text class={`${packClass("Reveal", "total")} ${packClass("Count", "roll")}`} cue="beat" cueKey={props.total}>{props.total}</Text>
            </Show>
          </View>
        </Show>
      </Show>

      <View class="relative flex-row flex-wrap items-center justify-center w-full gap-md pt-xs">
        <Show when={state() === "sealed"}>
          <Button variant="primary" size="lg" action="confirm" class="min-w-6xl px-xl" disabled={disabled()} label={t("meta.reveal.open")} onPress={(e) => props.onOpen?.(e)}>
            <Text class="whitespace-nowrap">{t("meta.reveal.open")}</Text>
          </Button>
        </Show>
        <Show when={skippable()}>
          <Button size="lg" action="details" class="min-w-action px-xl" disabled={disabled()} label={t("meta.reveal.revealAll")} onPress={(e) => props.onSkip?.(e)}>
            <Text class="whitespace-nowrap">{t("meta.reveal.revealAll")}</Text>
          </Button>
        </Show>
        <Show when={complete()}>
          <Button variant="primary" size="lg" action="confirm" class="min-w-6xl px-xl" disabled={disabled()} label={props.continueLabel || t("meta.continue")} onPress={(e) => props.onContinue?.(e)}>
            <Text class="whitespace-nowrap">{props.continueLabel || t("meta.continue")}</Text>
          </Button>
        </Show>
      </View>
    </View>
  );
}

const rewards: ReadonlyArray<RevealReward> = [
  { id: "blade", name: "Ember Blade of the Ninefold Gate", icon: "sword", amount: "", rarity: "legendary", fresh: true },
  { id: "band", name: "Moonlit Band", icon: "gem", amount: "", rarity: "epic", fresh: true },
  { id: "draught", name: "Healing draught", icon: "potion", amount: "×3", rarity: "rare", fresh: false },
  { id: "keys", name: "Chest keys", icon: "key", amount: "×2", rarity: "uncommon", fresh: false },
  { id: "gold", name: "Gold", icon: "coin", amount: "1,250", rarity: "common", fresh: false },
];

export const fixtures: Record<string, Partial<RevealProps>> = {
  default: { title: "Abbey chest", kicker: "Expedition rewards · 5 found", icon: "chestOpen", state: "revealed", rewards, total: "Total value 3,400 gold", complete: true, continueLabel: "Claim" },
  sealed: { title: "Abbey chest", kicker: "Expedition rewards", body: "Open the chest to see what your party recovered.", icon: "chest", rarity: "legendary", state: "sealed" },
  loading: { title: "Abbey chest", icon: "chest", state: "loading" },
  opening: { title: "Abbey chest", kicker: "Expedition rewards", icon: "chestOpen", rarity: "epic", state: "opening", canSkip: true },
  arriving: { title: "Abbey chest", kicker: "Expedition rewards", icon: "chestOpen", state: "revealed", rewards: rewards.slice(0, 2), complete: false, canSkip: true },
  empty: { title: "Abbey chest", icon: "chestOpen", state: "revealed", rewards: [] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Continue","details":"Reveal all"} as const;
