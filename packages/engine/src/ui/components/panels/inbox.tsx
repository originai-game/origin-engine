import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Panel } from "../../controls/panel";
import { GameTile } from "../base/game-tile";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./meta.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface InboxProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses Inbox. */
  title?: string;
  /** The game's count or capacity wording, such as 2 unread · 8 / 50; empty or omitted hides it. */
  summary?: string;
  /** Keyed { id, subject, sender, date, preview, body, unread, hasAttachments, claimable, claimed, expired, canDelete } letters. Text is plain, not HTML. The game updates read/claim/delete facts after intents. subject, sender and date head the letter; body shows while it is open; unread marks its row with a diamond; hasAttachments gives its row a socket per reward and shows its attachments; claimable enables Claim and words the letter Ready to claim; claimed or expired words it Claimed or Attachments expired in place of Claim; canDelete offers Delete. Empty says Your inbox is empty. Default []. */
  messages?: ReadonlyArray<{ id: string; subject: string; sender: string; date: string; preview: string; body: string; unread: boolean; hasAttachments: boolean; claimable: boolean; claimed: boolean; expired: boolean; canDelete: boolean }>;
  /** Keyed { id, message, name, icon, amount, rarity } rewards; message is the owning letter's id; rarity rims the item's slot: common, uncommon, rare, epic, legendary or mythic (empty or any other word is common); amount on the slot's corner, empty hides it. Default []. */
  attachments?: ReadonlyArray<{ id: string; message: string; name: string; icon: string; amount: string; rarity?: string }>;
  /** Selected letter id, owned by the game: that letter is open beside the list; empty or omitted shows a choose-a-letter prompt. */
  selected?: string;
  /** How many letters hold rewards to claim, as the game counts them; above 0 shows Claim all (not while loading or with an error). Default 0. */
  claimableCount?: number;
  /** Loading letters: a spinner stands in and no actions are available. Default false. */
  loading?: boolean;
  /** A claim/delete operation is pending: the letters, Claim, Claim all and Delete are disabled so nothing is sent twice. Default false. */
  busy?: boolean;
  /** Loading failed: non-empty shows it as recovery advice with Retry in place of the letters; empty or omitted is no error. */
  error?: string;
  /** Fires when the player presses a letter in the list; key is the letter's id. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Claim, or uses the details action, on the open letter (while claimable and not busy); key is the letter's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Claim all, to claim every letter's rewards at once. */
  onClaimAll?: (e: UiEvent) => void;
  /** Fires when the player presses Delete on the open letter (shown while canDelete); key is the letter's id. */
  onDelete?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error: the event only. */
  onRetry?: (e: UiEvent) => void;
}

/**
 * The player's mailbox: letters from the game and others, some carrying
 * rewards, to read, claim one by one or all at once, and delete.
 * A mail window: the count on the band's kicker; the letters as rows, an
 * unread diamond, the sender as a kicker over the subject, the date, a
 * small socket for each reward it carries and its state in a word (Ready to
 * claim, Claimed, Attachments expired); the open letter in a well beside
 * them (under them when narrow) with its sender, subject, words and its
 * rewards as rarity-rimmed slots. The foot band holds Delete, Claim all and
 * the keyed Claim (the details action, X or pad Y); a claimed or expired
 * letter reads so in place of Claim. The game owns the letters and grants
 * the rewards.
 *
 * Also known as: mailbox, mail, messages, gift box, letters, reward mail.
 */
export function Inbox(props: InboxProps) {
  const messages = () => props.messages ?? [];
  const title = () => props.title || t("meta.inbox.title");
  const attachmentsOf = (id: string) => (props.attachments ?? []).filter((a) => a.message === id);
  const open = () => messages().find((m) => m.id === props.selected);
  const ready = () => !(props.loading ?? false) && !props.error;
  const claimable = () => { const m = open(); return m !== undefined && m.hasAttachments && m.claimable && !m.claimed && !m.expired; };
  const claim = (e: UiEvent) => { const m = open(); if (m && claimable() && !(props.busy ?? false)) props.onClaim?.(e, m.id); };
  const state = (m: NonNullable<InboxProps["messages"]>[number]) =>
    !m.hasAttachments ? undefined : m.claimed ? "claimed" : m.expired ? "expired" : m.claimable ? "ready" : undefined;
  const stateWords = (s: "claimed" | "expired" | "ready" | undefined) => (s === "claimed" ? t("meta.claimed") : s === "expired" ? t("meta.inbox.expired") : s === "ready" ? t("meta.available") : "");
  return (
    <Panel
      class={`@container/inbox-body @Layout.fill w-full max-w-full ${props.class ?? ""}`}
      icon="mail"
      title={title()}
      subtitle={props.summary ?? ""}
      busy={(props.loading ?? false) || (props.busy ?? false)}
      footer={ready() && messages().length ? () => (
        <View class="flex-row flex-wrap items-center justify-end gap-3 w-full">
          <Show when={open()?.canDelete}>
            <Button size="sm" variant="neutral" leadingIcon="close" disabled={props.busy ?? false} onPress={(e) => { const m = open(); if (m) props.onDelete?.(e, m.id); }}>
              <Text>{t("meta.inbox.delete")}</Text>
            </Button>
          </Show>
          <View class="@Layout.fill" />
          <Show when={(props.claimableCount ?? 0) > 0}>
            <Button variant="neutral" leadingIcon="claimAll" disabled={props.busy ?? false} onPress={(e) => props.onClaimAll?.(e)}>
              <Text class="whitespace-nowrap">{t("meta.inbox.claimAll", { count: props.claimableCount ?? 0 })}</Text>
            </Button>
          </Show>
          <Show when={open()?.hasAttachments && !open()?.claimed && !open()?.expired}>
            <Button variant="primary" action="details" disabled={(props.busy ?? false) || !claimable()} busy={props.busy ?? false} onPress={claim}>
              <Text>{t("meta.inbox.claim")}</Text>
            </Button>
          </Show>
        </View>
      ) : undefined}
    >
      <Show when={!(props.loading ?? false)} fallback={
        <View class="@Layout.fill items-center justify-center" role="status"><Spinner size="lg" name={t("meta.loading")} /></View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={messages().length} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState title={t("meta.inbox.empty")} icon="mail" /></View>}>
            <View class="@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.4fr)] grid-rows-1 gap-lg min-h-0 @max-xxl/inbox-body:grid-cols-1 @max-xxl/inbox-body:grid-rows-[minmax(0,1fr)_minmax(0,1.2fr)]" onAction={{ details: claim }}>
              <Scroll class="@Layout.viewport mask-scroll-y" contentClass={`w-full gap-y-1 p-xs ${packClass("List", "cascade")}`} role="list" label={t("meta.inbox.messages")}>
                <For each={messages()} key={(m) => m.id}>
                  {(m) => (
                    <View
                      class={`flex-row items-center gap-x-3 w-full min-h-row ${packClass("Inbox", "row")} ${packClass("Inbox", "row", m().id === props.selected ? "selected" : undefined)} ${packClass("List", "item")}`}
                      role="listitem"
                      tabIndex={0}
                      selected={m().id === props.selected}
                      disabled={props.busy ?? false}
                      label={`${m().subject}, ${m().sender}, ${m().unread ? t("meta.inbox.unread") : t("meta.inbox.read")}`}
                      onPress={(e) => props.onChoose?.(e, m().id)}
                    >
                      <View class={`@Layout.content size-dot-lg ${packClass("Inbox", "seal", m().unread ? "unread" : undefined)}`} aria-hidden="true" />
                      <View class="@Layout.fill min-w-0 gap-y-1.5">
                        <View class="flex-row items-center gap-x-2 w-full min-w-0">
                          <Text class={`@Layout.fill truncate ${packClass("Inbox", "sender")}`}>{m().sender}</Text>
                          <Text class={`@Layout.content whitespace-nowrap ${packClass("Inbox", "date")}`}>{m().date}</Text>
                        </View>
                        <Text class={`w-full truncate ${packClass("Inbox", "subject")} ${packClass("Inbox", "subject-ink", m().unread ? "unread" : undefined)}`}>{m().subject}</Text>
                        <Show when={m().hasAttachments}>
                          <View class="flex-row items-center gap-x-1.5 w-full min-w-0">
                            <For each={attachmentsOf(m().id).slice(0, 5)} key={(a) => a.id}>
                              {(a) => <View class={`@Layout.content size-icon-xxs ${packClass("Inbox", "socket")} ${packClass("Tile", "rarity", a().rarity && RARITIES.has(a().rarity!) ? a().rarity! : "common")}`} />}
                            </For>
                            <Show when={state(m())}>
                              <Text class={`@Layout.fill truncate ps-1 ${packClass("Inbox", "state", state(m()))}`}>{stateWords(state(m()))}</Text>
                            </Show>
                          </View>
                        </Show>
                      </View>
                    </View>
                  )}
                </For>
              </Scroll>
              <Scroll class={`@Layout.viewport mask-scroll-y ${packClass("Inbox", "letter")}`} contentClass="w-full gap-md p-lg">
                <Show when={open()} fallback={<EmptyState icon="mail" title={t("meta.inbox.select")} />}>
                  {(m) => (
                    <View class="w-full gap-md" label={m().subject}>
                      <View class="gap-y-2">
                        <Text class={packClass("Inbox", "detail-sender")}>{`${m().sender} · ${m().date}`}</Text>
                        <Text class={packClass("Inbox", "detail-subject")}>{m().subject}</Text>
                      </View>
                      <View class={`w-full ${packClass("Inbox", "rule")}`} />
                      <Text class={packClass("Inbox", "body")}>{m().body}</Text>
                      <Show when={m().hasAttachments}>
                        <View class="w-full gap-y-2 pt-sm" label={t("meta.inbox.attachments")}>
                          <View class="flex-row items-center gap-x-3 w-full">
                            <Text class={`@Layout.fill ${packClass("Inbox", "attachments-label")}`}>{t("meta.inbox.attachments")}</Text>
                            <Show when={m().claimed || m().expired}>
                              <View class={`flex-row items-center gap-x-2 ${packClass("Inbox", "stamp", m().expired ? "expired" : undefined)}`} cue="stamp" cueKey={`${m().id}-${m().claimed}`} sound={m().claimed ? "reward" : undefined}>
                                <View class={`size-dot-lg ${packClass("Inbox", "stamp-mark", m().expired ? "expired" : undefined)}`} />
                                <Text>{m().expired ? t("meta.inbox.expired") : t("meta.claimed")}</Text>
                              </View>
                            </Show>
                          </View>
                          <View class={`w-full ${packClass("Inbox", "rule")}`} />
                          <View class={`flex-row flex-wrap gap-md pt-xs ${packClass("List", "cascade")}`}>
                            <For each={attachmentsOf(m().id)} key={(a) => a.id}>
                              {(a) => (
                                <View class={`items-center gap-y-1.5 w-art ${packClass("List", "item")}`} label={`${a().name} ${a().amount}`}>
                                  <GameTile icon={a().icon} rarity={a().rarity && RARITIES.has(a().rarity!) ? a().rarity : "common"} disabled={m().claimed || m().expired}>
                                    <Show when={a().amount}>
                                      <Text class={`absolute bottom-xxs end-xs ${packClass("Inbox", "attachment-amount")}`}>{a().amount}</Text>
                                    </Show>
                                  </GameTile>
                                  <Text class={`max-w-full truncate text-center ${packClass("Inbox", "attachment-name")}`}>{a().name}</Text>
                                </View>
                              )}
                            </For>
                          </View>
                        </View>
                      </Show>
                    </View>
                  )}
                </Show>
              </Scroll>
            </View>
          </Show>
        </Show>
      </Show>
    </Panel>
  );
}

const letters: InboxProps["messages"] = [
  { id: "welcome", subject: "Welcome to the expedition", sender: "Expedition Guild", date: "16 Nov", preview: "Supplies for your first journey.", body: "Welcome, adventurer. These supplies will help you reach the northern camp.\n\nGood luck on your first expedition.", unread: true, hasAttachments: true, claimable: true, claimed: false, expired: false, canDelete: false },
  { id: "season", subject: "Season 4 ranked rewards", sender: "Arena Master", date: "15 Nov", preview: "You finished Gold II.", body: "You finished the season at Gold II. Your rewards are attached.", unread: true, hasAttachments: true, claimable: true, claimed: false, expired: false, canDelete: false },
  { id: "notice", subject: "Scheduled maintenance", sender: "Game team", date: "14 Nov", preview: "Service resumes at 09:00 UTC.", body: "The world will be unavailable during maintenance. All progress is safe.", unread: false, hasAttachments: false, claimable: false, claimed: false, expired: false, canDelete: true },
  { id: "gift", subject: "A gift from Lys", sender: "Lys", date: "12 Nov", preview: "For the raid!", body: "For the raid! Bring them back full.", unread: false, hasAttachments: true, claimable: false, claimed: true, expired: false, canDelete: true },
];

const gifts: InboxProps["attachments"] = [
  { id: "gold", message: "welcome", name: "Gold", icon: "coins", amount: "500", rarity: "common" },
  { id: "potions", message: "welcome", name: "Health potions", icon: "potion", amount: "×3", rarity: "uncommon" },
  { id: "chest", message: "welcome", name: "Starter chest", icon: "chest", amount: "×1", rarity: "epic" },
  { id: "gems", message: "season", name: "Gems", icon: "gem", amount: "300", rarity: "rare" },
  { id: "frame", message: "season", name: "Gold frame", icon: "medal", amount: "", rarity: "legendary" },
  { id: "flasks", message: "gift", name: "Mana flasks", icon: "potion", amount: "×5", rarity: "rare" },
];

export const fixtures: Record<string, Partial<InboxProps>> = {
  default: { summary: "2 unread · 4 / 50", selected: "welcome", claimableCount: 2, messages: letters, attachments: gifts },
  claimed: { summary: "4 / 50", selected: "gift", messages: letters, attachments: gifts },
  empty: {},
  loading: { loading: true },
  error: { error: "Messages could not be loaded. Reconnect and try again." },
  expired: { selected: "old", messages: [{ id: "old", subject: "Rewards from the previous season", sender: "Season team", date: "1 Oct", preview: "The claim window has closed.", body: "These attachments have expired. See you next season.", unread: false, hasAttachments: true, claimable: false, claimed: false, expired: true, canDelete: true }], attachments: [{ id: "x", message: "old", name: "Gems", icon: "gem", amount: "100", rarity: "rare" }] },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Read" } as const;
