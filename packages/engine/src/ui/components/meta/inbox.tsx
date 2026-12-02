import { For, Icon, Scroll, Show, Text, packClass, type UiEvent, View, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { ErrorState } from "../base/error-state";
import { Spinner } from "../base/spinner";
import "./meta.en.strings.ts";

export interface InboxProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** Heading; empty uses Inbox. */
  title?: string;
  /** The game's count or capacity wording, such as 2 unread · 8 / 50. */
  summary?: string;
  /** Keyed { id, subject, sender, date, preview, body, unread, hasAttachments, claimable, claimed, expired, canDelete } messages. Text is plain, not HTML. The game updates read/claim/delete facts after intents. Default []. */
  messages?: ReadonlyArray<{ id: string; subject: string; sender: string; date: string; preview: string; body: string; unread: boolean; hasAttachments: boolean; claimable: boolean; claimed: boolean; expired: boolean; canDelete: boolean }>;
  /** Keyed { id, message, name, icon, amount } rewards; message is the owning message id. Default []. */
  attachments?: ReadonlyArray<{ id: string; message: string; name: string; icon: string; amount: string }>;
  /** Selected message id, owned by the game; empty shows a choose-message prompt. */
  selected?: string;
  /** Loading messages; no message actions are available. Default false. */
  loading?: boolean;
  /** A claim/delete operation is pending; prevent duplicate mutations. Default false. */
  busy?: boolean;
  /** Loading failed; show recovery advice and retry. */
  error?: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
  /** The claim event, with the row's key where it comes from a row. */
  onClaim?: (e: UiEvent, key?: string) => void;
  /** The delete event, with the row's key where it comes from a row. */
  onDelete?: (e: UiEvent, key?: string) => void;
}

/**
 * A mail inbox: the messages with their sender, date and unread state, the
 * selected message's body and its attachments to claim, and Claim and
 * Delete. Loading, a pending claim and an error each have their state. The
 * game owns the messages and what a claim grants.
 */
export function Inbox(props: InboxProps) {
  return (
    <View class={`@container/inbox-body @Layout.fill gap-3 ${packClass("Inbox", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={props.title || t("meta.inbox.title")} busy={(props.loading ?? false) || (props.busy ?? false)}>
      <View class={`flex-row flex-wrap items-center min-h-control ${packClass("Inbox", "header")} py-1 px-4 gap-2`}>
        <Text class={`@Layout.fill ${packClass("Inbox", "title")}`}>
          {props.title || t("meta.inbox.title")}
        </Text>
        <Show when={props.summary}>
          <Badge tone="accent" variant="soft">
            {props.summary}
          </Badge>
        </Show>
      </View>
      <Show when={(props.loading ?? false)} fallback={
          <Show when={props.error} fallback={
              <Show when={!(props.messages ?? []).length} fallback={
                  <View class={`@Layout.fill @Layout.grid grid-cols-[minmax(0,1fr)_minmax(0,1.5fr)] gap-3 @max-reflow/inbox-body:grid-cols-1`}>
                    <Scroll class="@Layout.viewport mask-scroll-y p-0.5" contentClass={`gap-1.5 ${packClass("List", "cascade")}`} label={t("meta.inbox.messages")}>
                      <For each={(props.messages ?? [])}>
                        {(message) => (
                        <View class={packClass("List", "item")}>
                          <Button variant="ghost" class={`gap-1 ${packClass("Inbox", "message")} w-full text-start py-2 px-3 ${message().id === props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")}`} pressed={message().id === props.selected} disabled={(props.busy ?? false)} onPress={(e) => props.onChoose?.(e, message().id)}>
                            <View class="items-start w-full gap-1.5">
                              <Text class={`${packClass("Inbox", "sender")}`}>
                                {message().sender}
                              </Text>
                              <Text class={`${packClass("Inbox", "subject")} w-full line-clamp-1 text-ellipsis ${packClass("Inbox", "subject-ink", message().unread ? "unread" : undefined)}`} label={message().subject}>
                                {message().subject}
                              </Text>
                              <Text class={`${packClass("Inbox", "preview")}`}>
                                {message().preview}
                              </Text>
                              <View class="flex-row flex-wrap items-center gap-2">
                                <Text class={`${packClass("Inbox", "date")}`}>
                                  {message().date}
                                </Text>
                                <Badge tone={message().unread ? "gold" : "neutral"} variant="soft">
                                  {message().unread ? t("meta.inbox.unread") : t("meta.inbox.read")}
                                </Badge>
                                <Show when={message().hasAttachments}>
                                  <Icon class={`${packClass("Inbox", "attachment-mark")} size-icon-sm`} name="bag" />
                                </Show>
                              </View>
                            </View>
                          </Button>
                        </View>
                        )}
                      </For>
                    </Scroll>
                    <Scroll class={`@Layout.viewport mask-scroll-y py-3 px-4 ${packClass("Well", "frame")}`} contentClass="gap-2">
                      <Show when={!props.selected}>
                        <EmptyState icon="star" title={t("meta.inbox.select")} />
                      </Show>
                      <For each={(props.messages ?? [])}>
                        {(message) => (
                        <Show when={message().id === props.selected}>
                          <View class={`items-start gap-2`} label={message().subject}>
                            <Text class={`${packClass("Inbox", "detail-subject")} w-full line-clamp-1 text-ellipsis`}>
                              {message().subject}
                            </Text>
                            <View class="flex-row flex-wrap items-center gap-2">
                              <Text class={`${packClass("Inbox", "sender")}`}>
                                {message().sender}
                              </Text>
                              <Text class={`${packClass("Inbox", "date")}`}>
                                {message().date}
                              </Text>
                            </View>
                            <Text class={`${packClass("Inbox", "body")}`}>
                              {message().body}
                            </Text>
                            <Show when={message().hasAttachments}>
                              <View class={`w-full gap-1.5`} label={t("meta.inbox.attachments")}>
                                <Text class={packClass("Inbox", "attachments-label")}>
                                  {t("meta.inbox.attachments")}
                                </Text>
                                <View class="flex-row flex-wrap p-0 gap-1.5">
                                  <For each={(props.attachments ?? [])}>
                                    {(attachment) => (
                                    <Show when={attachment().message === message().id}>
                                      <View class={`flex-row items-center gap-2 ${packClass("Plate", "frame", "tag")}`}>
                                        <Icon class={`${packClass("Inbox", "attachment-icon")} size-icon-sm`} name={attachment().icon} />
                                        <View class={``}>
                                          <Text>{attachment().name}</Text>
                                        </View>
                                        <View class={`${packClass("Inbox", "attachment")}`}>
                                          <Text class={packClass("Inbox", "attachment-amount")}>{attachment().amount}</Text>
                                        </View>
                                      </View>
                                    </Show>
                                    )}
                                  </For>
                                </View>
                                <Badge tone={message().expired ? "danger" : message().claimed ? "success" : "neutral"} variant="soft" class="self-start">
                                  {message().expired ? t("meta.inbox.expired") : message().claimed ? t("meta.claimed") : t("meta.available")}
                                </Badge>
                              </View>
                            </Show>
                            <View class={`flex-row flex-wrap items-center gap-2 pt-1`}>
                              <Show when={message().hasAttachments}>
                                <Button variant="primary" class="" disabled={(props.busy ?? false) || !message().claimable || message().claimed || message().expired} onPress={(e) => props.onClaim?.(e, message().id)}>
                                  <Text class="whitespace-normal">{t("meta.inbox.claim")}</Text>
                                </Button>
                              </Show>
                              <Show when={message().canDelete}>
                                <Button variant="danger" class="" disabled={(props.busy ?? false)} onPress={(e) => props.onDelete?.(e, message().id)}>
                                  <Text class="whitespace-normal">{t("meta.inbox.delete")}</Text>
                                </Button>
                              </Show>
                            </View>
                          </View>
                        </Show>
                        )}
                      </For>
                    </Scroll>
                  </View>
              }>
                <EmptyState title={t("meta.inbox.empty")} icon="bag" />
              </Show>
          }>
            <ErrorState body={props.error ?? ''} />
          </Show>
      }>
        <View class="flex-row items-center p-4 gap-2" role="status">
          <Spinner name={t("meta.loading")} />
          <Text class="">{t("meta.loading")}</Text>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<InboxProps>> = {
  default: {"summary":"1 unread · 2 / 50","selected":"welcome","messages":[{"id":"welcome","subject":"Welcome to the expedition","sender":"Expedition Guild","date":"16 Nov","preview":"Supplies for your first journey.","body":"Welcome, adventurer. These supplies will help you reach the northern camp.\n\nGood luck on your first expedition.","unread":true,"hasAttachments":true,"claimable":true,"claimed":false,"expired":false,"canDelete":true},{"id":"notice","subject":"Scheduled maintenance","sender":"Game team","date":"15 Nov","preview":"Service resumes at 09:00 UTC.","body":"The world will be unavailable during maintenance. All progress is safe.","unread":false,"hasAttachments":false,"claimable":false,"claimed":false,"expired":false,"canDelete":true}],"attachments":[{"id":"gold","message":"welcome","name":"Gold","icon":"coin","amount":"500"},{"id":"potions","message":"welcome","name":"Health potions","icon":"potion","amount":"3"}]},
  empty: {},
  loading: {"loading":true},
  error: {"error":"Messages could not be loaded. Reconnect and try again."},
  expired: {"selected":"old","messages":[{"id":"old","subject":"Rewards from the previous season","sender":"Season team","date":"1 Oct","preview":"The claim window has closed.","body":"These attachments have expired. See you next season.","unread":false,"hasAttachments":true,"claimable":false,"claimed":false,"expired":true,"canDelete":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Read the message by stable key","claim":"Claim the selected message's attachments by stable message key","delete":"Request deleting the selected message by stable key","retry":"Retry loading messages"} as const;
