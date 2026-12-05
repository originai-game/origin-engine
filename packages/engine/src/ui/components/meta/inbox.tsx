import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import { Flourish } from "../hud/flourish";
import "./meta.en.strings.ts";

const RARITIES = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

export interface InboxProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty or omitted uses Inbox. */
  title?: string;
  /** The game's count or capacity wording, such as 2 unread · 8 / 50; empty or omitted hides it. */
  summary?: string;
  /** Keyed { id, subject, sender, date, preview, body, unread, hasAttachments, claimable, claimed, expired, canDelete } letters. Text is plain, not HTML. The game updates read/claim/delete facts after intents. subject, sender and date head the letter; body shows while it is open; unread seals it; hasAttachments gives it a gift mark and shows its attachments; claimable enables Claim and tags the letter Ready to claim; claimed or expired stamps it Claimed or Attachments expired in place of Claim; canDelete offers Delete. Empty says Your inbox is empty. Default []. */
  messages?: ReadonlyArray<{ id: string; subject: string; sender: string; date: string; preview: string; body: string; unread: boolean; hasAttachments: boolean; claimable: boolean; claimed: boolean; expired: boolean; canDelete: boolean }>;
  /** Keyed { id, message, name, icon, amount, rarity } rewards; message is the owning letter's id; rarity frames the item tile: common, uncommon, rare, epic, legendary or mythic (empty or any other word is common); amount on the tile's corner, empty hides it. Default []. */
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
  /** Fires when the player presses Claim on the open letter (enabled while claimable and not busy); key is the letter's id. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Claim all, to claim every letter's rewards at once. */
  onClaimAll?: (e: UiEvent) => void;
  /** Fires when the player presses Delete on the open letter (shown while canDelete); key is the letter's id. */
  onDelete?: (e: UiEvent, key?: string) => void;
  /** Fires when the player presses Retry under the error; no key. */
  onRetry?: (e: UiEvent, key?: string) => void;
}

/**
 * The player's mailbox: letters from the game and others, some carrying
 * rewards, to read, claim one by one or all at once, and delete.
 * A mailbox of letters and rewards: a big gold Claim all leads the header;
 * the letters stack as envelope cards (sealed and gold-edged while
 * unread, a gift mark when they carry rewards, the subject in the display
 * face); the open letter is a parchment card with its sender, body and its
 * attachments as large rarity-framed item tiles over a gold Claim, which
 * stamps Claimed once the game grants it.
 *
 * Also known as: mailbox, mail, messages, gift box, letters, reward mail.
 */
export function Inbox(props: InboxProps) {
  const messages = () => props.messages ?? [];
  const title = () => props.title || t("meta.inbox.title");
  const attachmentsOf = (id: string) => (props.attachments ?? []).filter((a) => a.message === id);
  return (
    <View class={`@container/inbox-body @Layout.fill w-full max-w-full gap-md ${packClass("Inbox", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={title()} busy={(props.loading ?? false) || (props.busy ?? false)}>
      <View class={`flex-row flex-wrap items-center w-full gap-md pb-sm ${packClass("Inbox", "header")}`}>
        <Icon class="size-icon-xxl" name="mail" />
        <Text class={packClass("Inbox", "title")}>{title()}</Text>
        <Show when={props.summary}>
          <Text class={packClass("Inbox", "summary")}>{props.summary}</Text>
        </Show>
        <View class="@Layout.fill" />
        <Show when={(props.claimableCount ?? 0) > 0 && !props.loading && !props.error}>
          <Flourish kind="highlight">
            <Button variant="primary" size="lg" disabled={props.busy ?? false} onPress={(e) => props.onClaimAll?.(e)}>
              <Icon class="size-icon-lg" name="claimAll" />
              <Text class="whitespace-nowrap">{t("meta.inbox.claimAll", { count: props.claimableCount ?? 0 })}</Text>
            </Button>
          </Flourish>
        </Show>
      </View>
      <Show when={!(props.loading ?? false)} fallback={
        <View class="@Layout.fill items-center justify-center" role="status"><Spinner size="lg" name={t("meta.loading")} /></View>
      }>
        <Show when={!props.error} fallback={<View class="@Layout.fill items-center justify-center"><ErrorState body={props.error ?? ""} onRetry={(e) => props.onRetry?.(e)} /></View>}>
          <Show when={messages().length} fallback={<View class="@Layout.fill items-center justify-center"><EmptyState title={t("meta.inbox.empty")} icon="mail" /></View>}>
            <View class="@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.6fr)] grid-rows-1 gap-md min-h-0 @max-reflow/inbox-body:grid-cols-1 @max-reflow/inbox-body:grid-rows-[auto_minmax(0,1fr)]">
              <Scroll class="@Layout.viewport mask-scroll-y" contentClass={`gap-sm p-xs ${packClass("List", "cascade")}`} label={t("meta.inbox.messages")}>
                <For each={messages()} key={(m) => m.id}>
                  {(m) => (
                    <View class={packClass("List", "item")}>
                      <Button
                        variant="ghost"
                        class={`relative w-full p-0 flex-col items-stretch text-start ${packClass("Inbox", "letter")} ${packClass("Inbox", "letter", m().id === props.selected ? "selected" : m().unread ? "unread" : undefined)}`}
                        pressed={m().id === props.selected}
                        disabled={props.busy ?? false}
                        label={`${m().subject}, ${m().sender}, ${m().unread ? t("meta.inbox.unread") : t("meta.inbox.read")}`}
                        onPress={(e) => props.onChoose?.(e, m().id)}
                      >
                        <View class="flex-row items-center w-full gap-md p-sm normal-case tracking-normal">
                          <View class={`@Layout.content size-xl items-center justify-center ${packClass("Inbox", "seal", m().unread ? "unread" : undefined)}`}>
                            <Icon class="size-icon-art" name={m().hasAttachments && !m().claimed && !m().expired ? "gift" : "mail"} />
                          </View>
                          <View class="@Layout.fill min-w-0 gap-xxs">
                            <Text class={`w-full truncate ${packClass("Inbox", "subject")} ${packClass("Inbox", "subject-ink", m().unread ? "unread" : undefined)}`}>{m().subject}</Text>
                            <Text class={`w-full truncate ${packClass("Inbox", "sender")}`}>{m().sender}</Text>
                          </View>
                          <View class="@Layout.content items-end gap-xxs">
                            <Text class={packClass("Inbox", "date")}>{m().date}</Text>
                            <Show when={m().hasAttachments && m().claimable && !m().claimed && !m().expired}>
                              <View class={`px-sm py-xxs ${packClass("Inbox", "reward-tag")}`}>
                                <Text class="whitespace-nowrap">{t("meta.available")}</Text>
                              </View>
                            </Show>
                          </View>
                        </View>
                      </Button>
                    </View>
                  )}
                </For>
              </Scroll>
              <Scroll class={`@Layout.viewport mask-scroll-y ${packClass("Inbox", "letter-open")}`} contentClass="gap-md p-lg">
                <Show when={messages().find((m) => m.id === props.selected)} fallback={<EmptyState icon="mail" title={t("meta.inbox.select")} />}>
                  {(m) => (
                    <View class="w-full gap-md" label={m().subject}>
                      <View class="gap-xxs">
                        <Text class={packClass("Inbox", "detail-subject")}>{m().subject}</Text>
                        <Text class={packClass("Inbox", "sender")}>{`${m().sender} · ${m().date}`}</Text>
                      </View>
                      <Text class={packClass("Inbox", "body")}>{m().body}</Text>
                      <Show when={m().hasAttachments}>
                        <View class={`w-full gap-md p-md ${packClass("Inbox", "attachments")}`} label={t("meta.inbox.attachments")}>
                          <Text class={packClass("Inbox", "attachments-label")}>{t("meta.inbox.attachments")}</Text>
                          <View class={`flex-row flex-wrap gap-md ${packClass("List", "cascade")}`}>
                            <For each={attachmentsOf(m().id)} key={(a) => a.id}>
                              {(a) => {
                                const tier = () => (a().rarity && RARITIES.has(a().rarity!) ? a().rarity! : "common");
                                return (
                                  <View class={`items-center gap-xs w-art ${packClass("List", "item")}`} label={`${a().name} ${a().amount}`}>
                                    <View class={`relative size-art items-center justify-center ${packClass("Tile", "frame")} ${packClass("Tile", "rarity", tier())} ${m().claimed || m().expired ? packClass("Inbox", "attachment", "spent") : ""}`}>
                                      <Icon class="size-icon-display" name={a().icon} />
                                      <Show when={a().amount}>
                                        <Text class={`absolute bottom-xxs end-xs ${packClass("Inbox", "attachment-amount")}`}>{a().amount}</Text>
                                      </Show>
                                    </View>
                                    <Text class={`max-w-full truncate text-center ${packClass("Inbox", "attachment-name")}`}>{a().name}</Text>
                                  </View>
                                );
                              }}
                            </For>
                          </View>
                          <Show when={m().claimed || m().expired} fallback={
                            <Button variant="primary" size="lg" class="w-full" disabled={(props.busy ?? false) || !m().claimable} busy={props.busy ?? false} onPress={(e) => props.onClaim?.(e, m().id)}>
                              <Icon class="size-icon-lg" name="gift" />
                              <Text>{t("meta.inbox.claim")}</Text>
                            </Button>
                          }>
                            <View class={`self-center px-lg py-xs ${packClass("Inbox", "stamp", m().expired ? "expired" : undefined)}`} cue="stamp" cueKey={`${m().id}-${m().claimed}`} sound={m().claimed ? "reward" : undefined}>
                              <Text>{m().expired ? t("meta.inbox.expired") : t("meta.claimed")}</Text>
                            </View>
                          </Show>
                        </View>
                      </Show>
                      <Show when={m().canDelete}>
                        <Button variant="ghost" class="self-end" disabled={props.busy ?? false} onPress={(e) => props.onDelete?.(e, m().id)}>
                          <Icon class="size-icon" name="close" />
                          <Text>{t("meta.inbox.delete")}</Text>
                        </Button>
                      </Show>
                    </View>
                  )}
                </Show>
              </Scroll>
            </View>
          </Show>
        </Show>
      </Show>
    </View>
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
export const actions = { choose: "Read the message by stable key", claim: "Claim the selected message's attachments by stable message key", claimAll: "Claim every attachment", delete: "Request deleting the selected message by stable key", retry: "Retry loading messages" } as const;
