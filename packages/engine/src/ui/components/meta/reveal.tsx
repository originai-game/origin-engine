import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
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
  /** Its name on the card, clamped to three lines. */
  name: string;
  /** Its icon, large on the card. */
  icon: string;
  /** The game's formatted amount (×3, 1,250); empty hides it. */
  amount: string;
  /** common, uncommon, rare, epic, legendary or mythic (any other word is common): its frame, glow, burst and the word on the card. */
  rarity: string;
  /** New to the player: a gold New banner. */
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
  /** The prize's rarity (common, uncommon, rare, epic, legendary, mythic): the medallion's frame and the colour of its light; empty, omitted or any other word is legendary. */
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
  /** A failed reveal: non-empty shows it with Retry in place of the stage and its buttons; rewards stay hidden until the game resolves it. Empty or omitted is no error. */
  error?: string;
  /** Fires when the player presses Continue (shown once revealed and complete); no key. */
  onContinue?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses a revealed reward's card; key is the reward's id. */
  onInspect?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Open while the state is sealed; no key: the game moves the state on. */
  onOpen?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Reveal all (shown with canSkip while opening, or revealed but not complete); no key. */
  onSkip?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * Shows the player what they won from a chest, crate or gift as the game
 * reveals it: the sealed prize to open, then each reward with its rarity.
 * A reward ceremony on a dark stage that reads over any theme: the sealed
 * prize as a large medallion centre-stage over a radial glow and turning
 * rays, breathing while it waits for a gold Open; a charge and burst while
 * the game opens it; then the rewards it passes arrive one after another
 * as tall cards in their rarity's frame and light (a burst, the reward
 * sound and a pop for each), the game's total under them and a gold
 * Continue. The game drives every stage through `state` and `rewards`;
 * the component decides no contents.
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

  const medallion = (size: string) => (
    <View class={`relative items-center justify-center ${size}`}>
      <View class={`absolute -inset-xxl ${packClass("Reveal", "rays")}`} />
      <View class={`absolute -inset-xl ${packClass("Reveal", "glow", prize())}`} />
      <View class={`relative size-full items-center justify-center ${packClass("Reveal", "emblem", prize())} ${opening() ? packClass("Reveal", "emblem-charge") : packClass("Reveal", "emblem-idle")}`}>
        <Icon class={`size-3/5 ${packClass("Reveal", "emblem-icon")}`} name={props.icon || "chest"} />
      </View>
    </View>
  );

  const rewardCard = (reward: () => RevealReward) => {
    const tier = () => rarityOf(reward().rarity);
    return (
      <View class={`w-5xl max-w-full @max-reflow/reveal-body:w-full ${packClass("List", "item")}`}>
        <Flourish kind="reveal" rarity={tier()} shots={[{ id: reward().id }]} class="w-full">
          <Button
            variant="ghost"
            class={`group/reward relative w-full p-0 ${packClass("Reveal", "reward")}`}
            disabled={props.disabled ?? false}
            label={t("meta.reveal.reward", { name: reward().name, rarity: rarityLabel(tier()) })}
            onPress={(e) => props.onInspect?.(e, reward().id)}
            sound="reward"
            cue="pop"
            cueKey={reward().id}
            data-rarity={tier()}
          >
            <View class={`relative w-full flex-col items-center text-center overflow-hidden normal-case tracking-normal ${packClass("Reveal", "card")} ${packClass("Card", "rarity", tier())}`}>
              <View class={`absolute inset-0 ${packClass("Reveal", "card-glow", tier())}`} />
              <View class="relative w-full aspect-square items-center justify-center">
                <Icon class={`size-3/5 ${packClass("Reveal", "reward-icon")}`} name={reward().icon} />
                <Show when={reward().amount}>
                  <Text class={`absolute bottom-xs end-sm ${packClass("Reveal", "reward-amount")}`}>{reward().amount}</Text>
                </Show>
              </View>
              <View class={`relative w-full items-center gap-xxs px-sm py-sm ${packClass("Reveal", "card-foot")}`}>
                <Text class={`max-w-full line-clamp-3 text-center ${packClass("Reveal", "reward-name")}`}>{reward().name}</Text>
                <Text class={`${packClass("Reveal", "reward-tier", tier())}`}>{rarityLabel(tier())}</Text>
              </View>
              <Show when={reward().fresh}>
                <View class={`absolute top-sm start-0 ps-sm pe-md py-xxs ${packClass("Reveal", "new")}`}>
                  <Text class="whitespace-nowrap">{t("meta.new")}</Text>
                </View>
              </Show>
            </View>
          </Button>
        </Flourish>
      </View>
    );
  };

  const grid = () => (
    <View
      class={`flex-row flex-wrap justify-center items-start w-full p-md gap-lg @max-reflow/reveal-body:@Layout.grid @max-reflow/reveal-body:grid-cols-2 @max-reflow/reveal-body:gap-md ${packClass("List", "cascade")}`}
      label={title()}
    >
      <For each={rewards()} key={(r) => r.id}>{(r) => rewardCard(r)}</For>
    </View>
  );

  return (
    <View
      class={`@container/reveal-body relative @Layout.fill w-full items-center gap-md p-lg overflow-hidden ${packClass("Reveal", "root")} ${props.class ?? ""}`}
      label={title()}
      busy={state() === "loading" || opening()}
    >
      <View class={`absolute inset-0 pointer-events-none ${packClass("Reveal", "stage")}`} />

      <View class="relative w-full items-center text-center gap-xxs">
        <Show when={props.kicker}>
          <Text class={packClass("Reveal", "kicker")}>{props.kicker}</Text>
        </Show>
        <Text class={packClass("Reveal", "title")}>{title()}</Text>
      </View>

      <Show
        when={!props.error}
        fallback={
          <View class="relative @Layout.fill items-center justify-center w-full">
            <ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} />
          </View>
        }
      >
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
              <View class="relative @Layout.fill items-center justify-center w-full">
                <EmptyState title={t("meta.reveal.empty")} icon={props.icon || "chest"} />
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
            <Button variant="primary" size="lg" class="min-w-6xl px-xl" disabled={props.disabled ?? false} label={t("meta.reveal.open")} onPress={(e) => props.onOpen?.(e)}>
              <Text class="whitespace-nowrap">{t("meta.reveal.open")}</Text>
            </Button>
          </Show>
          <Show when={(opening() || (revealed() && !complete())) && (props.canSkip ?? true)}>
            <Button size="lg" class="min-w-action px-xl" disabled={props.disabled ?? false} label={t("meta.reveal.revealAll")} onPress={(e) => props.onSkip?.(e)}>
              <Text class="whitespace-nowrap">{t("meta.reveal.revealAll")}</Text>
            </Button>
          </Show>
          <Show when={complete()}>
            <Button variant="primary" size="lg" class="min-w-6xl px-xl" disabled={props.disabled ?? false} label={props.continueLabel || t("meta.continue")} onPress={(e) => props.onContinue?.(e)}>
              <Text class="whitespace-nowrap">{props.continueLabel || t("meta.continue")}</Text>
            </Button>
          </Show>
        </View>
      </Show>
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
  error: { title: "Abbey chest", error: "Your rewards are saved. Reconnect to view them." },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {
  open: "Open the sealed rewards",
  skip: "Finish the reveal early",
  inspect: "Inspect a revealed reward by its key",
  continue: "Continue after the reveal",
  retry: "Retry the reveal",
} as const;
