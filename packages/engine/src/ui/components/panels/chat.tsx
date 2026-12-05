import { For, Icon, Input, Scroll, Show, Text, View, apiEvent, createVirtualizer, formatNumber, packClass, t, useWorld, type UiEvent } from "@origingame/engine/ui";
import { HintBar } from "../../controls/hint-bar";
import { ListWindow } from "../../controls/list";
import { Panel } from "../../controls/panel";
import { Tab, Tabs } from "../../controls/tabs";
import { EmptyState } from "../base/empty-state";
import "./general.en.strings.ts";

export interface ChatProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The channels, keyed rows of { id, label, unread }: unread the count the game keeps, raised beside the tab's name, 0 hides it; label also names the channel on each line. Empty shows no tabs. */
  channels: ReadonlyArray<{ id: string; label: string; unread: number }>;
  /** The id of the channel shown, its tab chosen. */
  channel: string;
  /** The shown channel's messages, oldest first: keyed rows of { id, kind, sender, time, text }: kind player, own (the player's) or system; time as the game formats it; text wraps, and a long word breaks. Any other kind reads as player; an own message is signed You whatever its sender. Empty says No messages yet. */
  messages: ReadonlyArray<{ id: string; kind: string; sender: string; time: string; text: string }>;
  /** The message being written, two-way: value={draft} shows it; the field reports every change through onDraft with the text trimmed to maxLength, and the game clears it after a send. */
  draft: string;
  /** The longest message the game takes, in characters; onDraft's text is cut to it. */
  maxLength: number;
  /** The game takes a message now; false or omitted (the default) disables the field and withdraws Send (muted, slow mode). */
  canSend?: boolean;
  /** A line over the field as the game words it (Slow mode: 3 s, You are muted); empty hides it. */
  notice: string;
  /** Drawn over the scene in play: no window, the channel tabs, the lines in stage type on a scrim that fades into the scene, and the field under them. Default false: a window. */
  overlay?: boolean;
  /** Fires on every change to the field; text is its content cut to maxLength characters. */
  onDraft?: (e: UiEvent, text: string) => void;
  /** Fires when the player picks a channel's tab; key is the channel's id. */
  onChooseTab?: (e: UiEvent, key?: string) => void;
  /** Fires while canSend when the player presses Enter in the field, or the Send hint: the event only; the game sends draft. */
  onSend?: (e: UiEvent) => void;
}

/**
 * Chat for the player: channel tabs with unread counts, the shown channel's
 * messages from players and the system, and a field to write and send one.
 * A chat window: the channel tabs in its strip with their unread counts
 * raised beside the names; the log in a well, each message one plain line,
 * the time, the channel, the sender's name in their colour (the player's
 * own in gold, signed You) and the words, which wrap under themselves;
 * system lines in muted kicker type. The foot band holds the notice in
 * warning ink, the sunk field and the Send key. The game owns channels,
 * messages, moderation and the clock; the panel reports choosetab, send and
 * onDraft. Only the messages near its view are made. As an overlay it
 * drops the window and sets the lines in stage type on a scrim over the
 * scene.
 *
 * Also known as: chat box, chat window, text chat, messaging, guild chat, channel chat.
 */
export function Chat(props: ChatProps) {
  const world = useWorld();
  const virtual = createVirtualizer({ count: () => props.messages.length, size: 32, overscan: 6, datasetKey: () => props.channel });
  const channelName = () => props.channels.find((c) => c.id === props.channel)?.label ?? "";
  const send = (e: UiEvent) => { if (props.canSend) props.onSend?.(e); };
  const stage = () => (props.overlay ? "stage" : undefined);
  const tabs = () => (
    <Tabs scrollable class="w-full" label={t("general.chat.channels")} value={props.channel} onValueChange={(value, details) => props.onChooseTab?.(details.event ?? apiEvent(world, "select"), value)}>
      <For each={props.channels} key={(c) => c.id}>
        {(c) => (
          <Tab value={c().id} badge={c().unread > 0 ? formatNumber(c().unread) : undefined} label={c().unread > 0 ? t("general.chat.unread", { channel: c().label, count: c().unread }) : c().label}>
            <Text class="whitespace-nowrap max-w-action truncate">{c().label}</Text>
          </Tab>
        )}
      </For>
    </Tabs>
  );
  const log = () => (
    <View class={`@Layout.fill w-full min-h-0 ${packClass("Chat", "log", stage())}`}>
      <Scroll class="w-full mask-scroll-y" contentClass="flex-col-reverse" role="log" label={t("general.chat.messages")} live="polite" onScroll={virtual.onScroll}>
        <Show when={props.messages.length} fallback={<EmptyState icon="chat" title={t("general.chat.empty")} />}>
          <View class="w-full px-md py-sm gap-y-1">
            <ListWindow each={props.messages} virtual={virtual} key={(m) => m.id}>
              {(m, _i, measure) => (
                <View class="w-full" onLayout={measure}>
                  <Show when={m().kind !== "system"} fallback={
                    <Text class={`w-full break-words ${packClass("Chat", "line", stage())}`}>
                      <Text class={packClass("Chat", "time", stage())}>{m().time}</Text>
                      {"\u2002"}
                      <Text class={packClass("Chat", "system", stage())}>{m().text}</Text>
                    </Text>
                  }>
                    <Text class={`w-full break-words ${packClass("Chat", "line", stage())}`}>
                      <Text class={packClass("Chat", "time", stage())}>{m().time}</Text>
                      {"\u2002"}
                      <Text class={packClass("Chat", "channel", stage())}>{channelName() ? `[${channelName()}]\u2002` : ""}</Text>
                      <Text class={packClass("Chat", "author", m().kind === "own" ? (props.overlay ? "stage-own" : "own") : stage())}>{`${m().kind === "own" ? t("general.chat.you") : m().sender}:`}</Text>
                      {" "}
                      {m().text}
                    </Text>
                  </Show>
                </View>
              )}
            </ListWindow>
          </View>
        </Show>
      </Scroll>
    </View>
  );
  const field = () => (
    <View class="flex-col w-full gap-y-2">
      <Show when={props.notice}>
        <View class={`flex-row items-center gap-x-2 ${packClass("Chat", "notice", stage())}`} role="status">
          <Icon class="size-icon-sm" name="hourglass" />
          <Text>{props.notice}</Text>
        </View>
      </Show>
      <View class="flex-row items-center w-full gap-x-3" onAction={{ submit: send }}>
        <Input
          class={`@Layout.fill ${packClass("Field", "frame")}`}
          label={t("general.chat.placeholder")}
          placeholder={t("general.chat.placeholder")}
          disabled={!props.canSend}
          value={props.draft}
          onChange={(e) => props.onDraft?.(e, e.value.slice(0, props.maxLength))}
          onKey={(e) => {
            if (e.key === "Enter") send(e);
          }}
        />
        <Show when={props.canSend}>
          <HintBar class="@Layout.content" stage={props.overlay === true} hints={[{ action: "confirm", label: t("general.chat.send"), onPress: send }]} />
        </Show>
      </View>
    </View>
  );
  return (
    <Show
      when={props.overlay}
      fallback={
        <Panel
          class={`@container/chat-body @Layout.fill w-full max-w-pane-md ${props.class ?? ""}`}
          variant="tight"
          icon="chat"
          title={t("general.chat.name")}
          label={t("general.chat.name")}
          strip={props.channels.length ? tabs : undefined}
          footer={() => <View class="w-full py-xs">{field()}</View>}
        >
          {log()}
        </Panel>
      }
    >
      <View class={`@container/chat-body @Layout.fill w-full max-w-pane-sm flex-col gap-y-2 ${props.class ?? ""}`} label={t("general.chat.name")}>
        <Show when={props.channels.length}><View class="@Surface.strip border-b-0 rounded-control px-xs">{tabs()}</View></Show>
        {log()}
        {field()}
      </View>
    </Show>
  );
}

export const fixtures: Record<string, Partial<ChatProps>> = {
  default: { channels: [{ id: "world", label: "World", unread: 0 }, { id: "guild", label: "Guild", unread: 3 }, { id: "party", label: "Party", unread: 0 }], channel: "world", messages: [{ id: "m1", kind: "system", sender: "", time: "20:14", text: "Welcome to the World channel. Be kind." }, { id: "m2", kind: "player", sender: "Aerin", time: "20:15", text: "Anyone up for the raid tonight?" }, { id: "m3", kind: "own", sender: "Brenna", time: "20:16", text: "Count me in, I will bring potions." }, { id: "m4", kind: "player", sender: "Lys", time: "20:16", text: "Same here!" }, { id: "m5", kind: "player", sender: "Torvald", time: "20:17", text: "I can tank. Meet at the Abbey gate?" }, { id: "m6", kind: "system", sender: "", time: "20:18", text: "Maren found the Ember Blade!" }, { id: "m7", kind: "player", sender: "Maren", time: "20:18", text: "Finally!! Took me forty runs." }, { id: "m8", kind: "own", sender: "Brenna", time: "20:19", text: "Congrats! Bring it tonight." }], draft: "", maxLength: 200, canSend: true, notice: "" },
  empty: { channels: [{ id: "world", label: "World", unread: 0 }], channel: "world", messages: [], draft: "", maxLength: 200, canSend: true, notice: "" },
  disabled: { channels: [{ id: "world", label: "World", unread: 0 }], channel: "world", messages: [{ id: "m1", kind: "system", sender: "", time: "20:20", text: "You are muted for 5 minutes." }], draft: "", maxLength: 200, canSend: false, notice: "You are muted for 5 minutes." },
  overlay: { overlay: true, channels: [{ id: "world", label: "World", unread: 0 }, { id: "party", label: "Party", unread: 2 }], channel: "party", messages: [{ id: "m1", kind: "system", sender: "", time: "20:14", text: "Torvald joined the party." }, { id: "m2", kind: "player", sender: "Aerin", time: "20:15", text: "Pull the boss to the pillar, it breaks its shield." }, { id: "m3", kind: "own", sender: "Brenna", time: "20:16", text: "On my way, two potions left." }, { id: "m4", kind: "player", sender: "Torvald", time: "20:16", text: "Taunt in three." }], draft: "", maxLength: 200, canSend: true, notice: "" },
  overflow: { channels: [{ id: "world", label: "World", unread: 0 }, { id: "guild", label: "The Order of the Silver Dawn", unread: 128 }, { id: "party", label: "Party", unread: 9 }, { id: "trade", label: "Trade", unread: 0 }, { id: "whisper", label: "Whispers", unread: 1 }], channel: "guild", messages: [{ id: "m1", kind: "system", sender: "", time: "19:58", text: "Guild message of the day: the raid starts at nine, bring your best gear and enough food for three hours." }, { id: "m2", kind: "player", sender: "Maximilian the Unbreakable", time: "20:01", text: "Supercalifragilisticexpialidocious-wordthatdoesnotbreaknaturallyanywhereatallsoitmustbreak" }, { id: "m3", kind: "own", sender: "Brenna", time: "20:02", text: "A rather long message from me that wraps across several lines because I had a lot to say about the raid plan and the loot rules." }, { id: "m4", kind: "player", sender: "Lys", time: "20:03", text: "ok" }, { id: "m9", kind: "system", sender: "", time: "20:07", text: "Sela joined the guild." }, { id: "m10", kind: "player", sender: "Sela", time: "20:07", text: "Hello everyone!" }], draft: "A draft that is already fairly long and keeps going", maxLength: 200, canSend: true, notice: "Slow mode: one message every 3 s" },
};
