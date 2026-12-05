import { For, Icon, Input, Scroll, Show, Text, View, apiEvent, createVirtualizer, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import "./general.en.strings.ts";

export interface ChatProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The channels, keyed rows of { id, label, unread }: unread the count the game keeps, 0 hides its badge. Empty shows no tab bar. */
  channels: ReadonlyArray<{ id: string; label: string; unread: number }>;
  /** The id of the channel shown, its tab chosen. */
  channel: string;
  /** The shown channel's messages, oldest first: keyed rows of { id, kind, sender, time, text }: kind player, own (the player's) or system; time as the game formats it; text wraps, and a long word breaks. Any other kind reads as player; an own message is signed You whatever its sender. Empty says No messages yet. */
  messages: ReadonlyArray<{ id: string; kind: string; sender: string; time: string; text: string }>;
  /** The message being written, two-way: value={draft} shows it; the field reports every change through onDraft with the text trimmed to maxLength, and the game clears it after a send. */
  draft: string;
  /** The longest message the game takes, in characters; onDraft's text is cut to it. */
  maxLength: number;
  /** The game takes a message now; false or omitted (the default) disables the field and Send (muted, slow mode). */
  canSend?: boolean;
  /** A line over the field as the game words it (Slow mode: 3 s, You are muted); empty hides it. */
  notice: string;
  /** Fires on every change to the field; text is its content cut to maxLength characters. */
  onDraft?: (e: UiEvent, text: string) => void;
  /** Fires when the player picks a channel's tab; key is the channel's id. */
  onChooseTab?: (e: UiEvent, key?: string) => void;
  /** Fires while canSend when the player presses Send or Enter in the field: the event only; the game sends draft. */
  onSend?: (e: UiEvent) => void;
}

/**
 * Chat for the player: channel tabs with unread counts, the shown channel's
 * messages from players and the system, and a field to write and send one.
 * In-game chat: channel tabs on a plate bar with gold unread counts, a
 * dark log where each player's message sits beside a portrait socket with
 * the sender in their colour, the player's own messages as gold-edged
 * bubbles on the other side, and system lines as centred banners; the
 * notice on a warning strip, then the field and a gold Send. The game
 * owns channels, messages, moderation and the clock; the panel reports
 * choosetab, send and onDraft. Only the messages near its view are made.
 *
 * Also known as: chat box, chat window, text chat, messaging, guild chat, channel chat.
 */
export function Chat(props: ChatProps) {
  const world = useWorld();
  const virtual = createVirtualizer({ count: () => props.messages.length, size: 64, overscan: 6, datasetKey: () => props.channel });
  return (
    <View class={`@container/chat-body @Layout.fill w-full max-w-pane-md gap-sm ${packClass("Chat", "root")} ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={t("general.chat.name")}>
      <Show when={props.channels.length}>
        <Tabs scrollable class="w-full" label={t("general.chat.channels")} value={props.channel} onValueChange={(value, details) => props.onChooseTab?.(details.event ?? apiEvent(world, "select"), value)}>
          <For each={props.channels} key={(c) => c.id}>
            {(c) => (
              <Tab value={c().id} label={c().unread > 0 ? t("general.chat.unread", { channel: c().label, count: c().unread }) : c().label}>
                <View class="flex-row items-center gap-xs">
                  <Text class={`whitespace-nowrap max-w-action truncate ${packClass("Chat", "channel")}`}>{c().label}</Text>
                  <Show when={c().unread > 0}>
                    <View class={`px-xs min-w-icon-lg items-center ${packClass("Chat", "unread")}`} cue="pop" cueKey={c().unread}>
                      <Text class="whitespace-nowrap">{formatNumber(c().unread)}</Text>
                    </View>
                  </Show>
                </View>
              </Tab>
            )}
          </For>
        </Tabs>
      </Show>
      <View class={`@Layout.fill w-full ${packClass("Chat", "log")}`}>
        <Scroll class="w-full mask-scroll-y" contentClass="flex-col-reverse" role="log" label={t("general.chat.messages")} live="polite" onScroll={virtual.onScroll}>
          <Show when={props.messages.length} fallback={<EmptyState icon="chat" title={t("general.chat.empty")} />}>
            <View class="w-full p-sm gap-sm">
              <ListWindow each={props.messages} virtual={virtual} key={(m) => m.id}>
                {(m, _i, measure) => (
                  <View class="w-full" onLayout={measure}>
                    <Show when={m().kind !== "system"} fallback={
                      <View class={`self-center flex-row items-center gap-sm px-md py-xs max-w-full ${packClass("Chat", "system")}`}>
                        <Icon class="size-icon-lg" name="megaphone" />
                        <Text class="text-center">{m().text}</Text>
                        <Text class={`whitespace-nowrap ${packClass("Chat", "time")}`}>{m().time}</Text>
                      </View>
                    }>
                      <View class={`w-full flex-row items-start gap-sm ${m().kind === "own" ? "flex-row-reverse" : ""}`}>
                        <View class={`@Layout.content size-lg items-center justify-center ${packClass("Avatar", "frame", "circle")} ${packClass("Chat", "portrait", m().kind === "own" ? "own" : undefined)}`}>
                          <Icon class="size-icon-xl" name="hero" />
                        </View>
                        <View class={`max-w-4/5 gap-xxs ${m().kind === "own" ? "items-end" : "items-start"}`}>
                          <View class="flex-row items-baseline gap-sm">
                            <Text class={`truncate ${packClass("Chat", "author", m().kind === "own" ? "own" : undefined)}`}>{m().kind === "own" ? t("general.chat.you") : m().sender}</Text>
                            <Text class={`whitespace-nowrap ${packClass("Chat", "time")}`}>{m().time}</Text>
                          </View>
                          <Text class={`px-md py-xs break-words ${packClass("Chat", "bubble", m().kind === "own" ? "own" : undefined)}`}>{m().text}</Text>
                        </View>
                      </View>
                    </Show>
                  </View>
                )}
              </ListWindow>
            </View>
          </Show>
        </Scroll>
      </View>
      <Show when={props.notice}>
        <View class={`flex-row items-center gap-sm px-md py-xs ${packClass("Chat", "notice")}`} role="status">
          <Icon class="size-icon-lg" name="hourglass" />
          <Text>{props.notice}</Text>
        </View>
      </Show>
      <View class="flex-row w-full gap-sm" onAction={{ submit: (e) => { if (props.canSend) props.onSend?.(e); } }}>
        <Input
          class={`@Layout.fill min-h-control-lg ${packClass("Field", "frame")}`}
          label={t("general.chat.placeholder")}
          placeholder={t("general.chat.placeholder")}
          disabled={!props.canSend}
          value={props.draft}
          onChange={(e) => props.onDraft?.(e, e.value.slice(0, props.maxLength))}
          onKey={(e) => {
            if (e.key === "Enter" && props.canSend) props.onSend?.(e);
          }}
        />
        <Button variant="primary" size="lg" label={t("general.chat.send")} disabled={!props.canSend} onPress={(e) => props.onSend?.(e)}>
          <Icon class="size-icon-lg" name="chat" />
          <Text class="@max-reflow/chat-body:hidden">{t("general.chat.send")}</Text>
        </Button>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ChatProps>> = {
  default: { channels: [{ id: "world", label: "World", unread: 0 }, { id: "guild", label: "Guild", unread: 3 }, { id: "party", label: "Party", unread: 0 }], channel: "world", messages: [{ id: "m1", kind: "system", sender: "", time: "20:14", text: "Welcome to the World channel. Be kind." }, { id: "m2", kind: "player", sender: "Aerin", time: "20:15", text: "Anyone up for the raid tonight?" }, { id: "m3", kind: "own", sender: "Brenna", time: "20:16", text: "Count me in, I will bring potions." }, { id: "m4", kind: "player", sender: "Lys", time: "20:16", text: "Same here!" }, { id: "m5", kind: "player", sender: "Torvald", time: "20:17", text: "I can tank. Meet at the Abbey gate?" }, { id: "m6", kind: "system", sender: "", time: "20:18", text: "Maren found the Ember Blade!" }, { id: "m7", kind: "player", sender: "Maren", time: "20:18", text: "Finally!! Took me forty runs." }, { id: "m8", kind: "own", sender: "Brenna", time: "20:19", text: "Congrats! Bring it tonight." }], draft: "", maxLength: 200, canSend: true, notice: "" },
  empty: { channels: [{ id: "world", label: "World", unread: 0 }], channel: "world", messages: [], draft: "", maxLength: 200, canSend: true, notice: "" },
  disabled: { channels: [{ id: "world", label: "World", unread: 0 }], channel: "world", messages: [{ id: "m1", kind: "system", sender: "", time: "20:20", text: "You are muted for 5 minutes." }], draft: "", maxLength: 200, canSend: false, notice: "You are muted for 5 minutes." },
  overflow: { channels: [{ id: "world", label: "World", unread: 0 }, { id: "guild", label: "The Order of the Silver Dawn", unread: 128 }, { id: "party", label: "Party", unread: 9 }, { id: "trade", label: "Trade", unread: 0 }, { id: "whisper", label: "Whispers", unread: 1 }], channel: "guild", messages: [{ id: "m1", kind: "system", sender: "", time: "19:58", text: "Guild message of the day: the raid starts at nine, bring your best gear and enough food for three hours." }, { id: "m2", kind: "player", sender: "Maximilian the Unbreakable", time: "20:01", text: "Supercalifragilisticexpialidocious-wordthatdoesnotbreaknaturallyanywhereatallsoitmustbreak" }, { id: "m3", kind: "own", sender: "Brenna", time: "20:02", text: "A rather long message from me that wraps across several lines because I had a lot to say about the raid plan and the loot rules." }, { id: "m4", kind: "player", sender: "Lys", time: "20:03", text: "ok" }, { id: "m9", kind: "system", sender: "", time: "20:07", text: "Sela joined the guild." }, { id: "m10", kind: "player", sender: "Sela", time: "20:07", text: "Hello everyone!" }], draft: "A draft that is already fairly long and keeps going", maxLength: 200, canSend: true, notice: "Slow mode: one message every 3 s" },
};
