import {For, Icon, Input, Scroll, Show, Text, packClass, type UiEvent, View, createVirtualizer, formatNumber, t} from "@origingame/engine/ui";
import { Button } from "../../controls/button";
import { ListWindow } from "../../controls/list";
import { Tab, Tabs } from "../../controls/tabs";
import "./general.en.strings.ts";

export interface ChatProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The channels, keyed rows of { id, label, unread }: unread the count the game keeps, 0 hides its badge. Empty shows no tab row. */
  channels: ReadonlyArray<{ id: string; label: string; unread: number }>;
  /** The channel shown. */
  channel: string;
  /** The shown channel's messages, oldest first: keyed rows of { id, kind, sender, time, text }: kind player, own (the player's) or system; time as the game formats it; text wraps, and a long word breaks. */
  messages: ReadonlyArray<{ id: string; kind: string; sender: string; time: string; text: string }>;
  /** The message being written, two-way: value={draft} shows it; the field reports every change through onDraft with the text trimmed to maxLength, and the game clears it after a send. */
  draft: string;
  /** The longest message the game takes, in characters. */
  maxLength: number;
  /** The game takes a message now; false disables the field and Send (muted, slow mode). */
  canSend?: boolean;
  /** A line over the field as the game words it (Slow mode: 3 s, You are muted); empty hides it. */
  notice: string;
  /** The field's text changed (onDraft), trimmed to maxLength. */
  onDraft?: (e: UiEvent, text: string) => void;
  /** The choosetab event, with the row's key where it comes from a row. */
  onChooseTab?: (e: UiEvent, key?: string) => void;
  /** The send event, with the row's key where it comes from a row. */
  onSend?: (e: UiEvent, key?: string) => void;
}

/**
 * A chat panel: channel tabs with unread badges, the message log (system
 * lines, the player's own messages and others' with sender and time, long
 * text wrapping and long words breaking) and an input row. The game owns
 * the channels, the messages, moderation and the clock; the panel reports
 * choosetab (a channel's key), send
 * (the Send button) and onDraft (the field's text, trimmed to maxLength).
 * The log fills the height it is given and scrolls inside it, newest at
 * the foot; only the messages near its view are made.
 */
export function Chat(props: ChatProps) {
  const virtual = createVirtualizer({ count: () => props.messages.length, size: 48, overscan: 6 });
  return (
    <View class={`@container/chat-body @Layout.fill gap-2 disabled:text-fg-subtle ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={t("general.chat.name")}>
      <Show when={props.channels.length}>
        <View class="w-full pb-0.5">
          <Scroll class="w-full">
            <Tabs class="flex-row items-center gap-0.5" label={t("general.chat.channels")} value={props.channel} onValueChange={(value, details) => props.onChooseTab?.(details.event!, value)}>
              <For each={props.channels}>
                {(c) => (
                <Tab class="flex-row items-center justify-center gap-1 text-fg-muted transition duration-control min-h-control rounded-card bg-layer-2 py-0 px-3 selected:text-fg selected:bg-surface-hover selected:border-s-thick selected:border-hud-accent hover:bg-none hover:bg-surface-hover" value={c().id} label={c().unread > 0 ? t("general.chat.unread", { channel: c().label, count: c().unread }) : c().label}>
                  <View class="flex-row items-center gap-1">
                    <Text class="whitespace-nowrap max-w-xs text-ellipsis font-bold overflow-hidden ">
                      {c().label}
                    </Text>
                    <Show when={c().unread > 0}>
                      <Text class={`font-bold text-caption tabular-nums rounded-control bg-gold text-gold-fg transition duration-control min-w-icon-sm text-center py-0 px-0.5`}>
                        {formatNumber(c().unread)}
                      </Text>
                    </Show>
                  </View>
                </Tab>
                )}
              </For>
            </Tabs>
          </Scroll>
        </View>
      </Show>
      <View class={`@Layout.fill rounded-card bg-well shadow-sunk inset-ring-hairline inset-ring-border w-full py-1 px-0.5 gap-0`}>
        <Scroll class={`w-full`} contentClass="flex-col-reverse gap-0" role="log" label={t("general.chat.messages")} live="polite" onScroll={virtual.onScroll}>
          <Show when={props.messages.length} fallback={
              <Text class="text-center text-fg-muted p-4" role="status">{t("general.chat.empty")}</Text>
          }>
            <View class="w-full p-2 gap-1">
              <ListWindow each={props.messages} virtual={virtual} key={(m) => m.id}>
                {(m, _i, measure) => (
                <View class={`group/message w-full py-0.5 px-0 gap-0.5 data-kind-own:items-end`} data-kind-own={(m().kind) === 'own'} data-kind-system={(m().kind) === 'system'} onLayout={measure}>
                  <Show when={m().kind !== 'system'} fallback={
                      <View class="flex-row items-baseline w-full gap-2 group-data-kind-own/message:justify-end">
                        <Icon class="text-gold size-icon-sm" name="bolt" />
                        <Text class={`tracking-xs text-info whitespace-nowrap text-ellipsis font-bold overflow-hidden data-kind-system:text-fg-muted`} data-kind-system={true}>
                          {t("general.chat.system")}
                        </Text>
                        <Text class={`text-caption text-fg-subtle whitespace-nowrap tabular-nums`}>
                          {m().time}
                        </Text>
                      </View>
                  }>
                    <View class="flex-row items-baseline w-full gap-2 group-data-kind-own/message:justify-end">
                      <Text class={`tracking-xs text-info whitespace-nowrap text-ellipsis font-bold overflow-hidden data-kind-own:text-gold data-kind-system:text-fg-muted`} data-kind-own={(m().kind) === 'own'} data-kind-system={(m().kind) === 'system'}>
                        {m().kind === 'own' ? t("general.chat.you") : m().sender}
                      </Text>
                      <Text class={`text-caption text-fg-subtle whitespace-nowrap tabular-nums`}>
                        {m().time}
                      </Text>
                    </View>
                  </Show>
                  <Text class={`text-start text-fg group-data-kind-own/message:text-end group-data-kind-own/message:bg-none group-data-kind-own/message:bg-surface-hover group-data-kind-system/message:text-fg-muted group-data-kind-system/message:max-w-full group-data-kind-system/message:p-0 data-bubble:max-w-22/25 data-bubble:bg-layer-2 data-bubble:rounded-card data-bubble:nine-none data-bubble:py-1 data-bubble:px-2`} data-bubble={m().kind !== 'system'} data-kind-own={(m().kind) === 'own'} data-kind-system={(m().kind) === 'system'}>
                    {m().text}
                  </Text>
                </View>
                )}
              </ListWindow>
            </View>
          </Show>
        </Scroll>
      </View>
      <Show when={props.notice}>
        <Text class={`tracking-xs text-warn`} role="status">
          {props.notice}
        </Text>
      </Show>
      <View class={`flex-row w-full gap-1`} onAction={{ submit: (e) => { if (props.canSend) props.onSend?.(e); } }}>
        <Input
          class={`@Layout.fill min-h-control ${packClass("Field", "frame")}`}
          label={t("general.chat.placeholder")}
          placeholder={t("general.chat.placeholder")}
          disabled={!props.canSend}
          value={props.draft}
          onChange={(e) => props.onDraft?.(e, e.value.slice(0, props.maxLength))}
          onKey={(e) => {
            if (e.key === "Enter" && props.canSend) props.onSend?.(e);
          }}
        />
        <Button variant="primary" class={`min-h-control min-w-control`} label={t("general.chat.send")} disabled={!props.canSend} onPress={(e) => props.onSend?.(e)}>
          <View class="flex-row items-center gap-1">
            <Icon class="size-icon-sm " name="play" />
            <Text class="@max-reflow/chat-body:hidden ">{t("general.chat.send")}</Text>
          </View>
        </Button>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ChatProps>> = {
  default: {"channels":[{"id":"world","label":"World","unread":0},{"id":"guild","label":"Guild","unread":3},{"id":"party","label":"Party","unread":0}],"channel":"world","messages":[{"id":"m1","kind":"system","sender":"","time":"20:14","text":"Welcome to the World channel. Be kind."},{"id":"m2","kind":"player","sender":"Aerin","time":"20:15","text":"Anyone up for the raid tonight?"},{"id":"m3","kind":"own","sender":"Brenna","time":"20:16","text":"Count me in, I will bring potions."},{"id":"m4","kind":"player","sender":"Lys","time":"20:16","text":"Same here!"}],"draft":"","maxLength":200,"canSend":true,"notice":""},
  empty: {"channels":[{"id":"world","label":"World","unread":0}],"channel":"world","messages":[],"draft":"","maxLength":200,"canSend":true,"notice":""},
  disabled: {"channels":[{"id":"world","label":"World","unread":0}],"channel":"world","messages":[{"id":"m1","kind":"system","sender":"","time":"20:20","text":"You are muted for 5 minutes."}],"draft":"","maxLength":200,"canSend":false,"notice":"You are muted for 5 minutes."},
  overflow: {"channels":[{"id":"world","label":"World","unread":0},{"id":"guild","label":"The Order of the Silver Dawn","unread":128},{"id":"party","label":"Party","unread":9},{"id":"trade","label":"Trade","unread":0},{"id":"whisper","label":"Whispers","unread":1}],"channel":"guild","messages":[{"id":"m1","kind":"system","sender":"","time":"19:58","text":"Guild message of the day: the raid starts at nine, bring your best gear and enough food for three hours."},{"id":"m2","kind":"player","sender":"Maximilian the Unbreakable","time":"20:01","text":"Supercalifragilisticexpialidocious-wordthatdoesnotbreaknaturallyanywhereatallsoitmustbreak"},{"id":"m3","kind":"own","sender":"Brenna","time":"20:02","text":"A rather long message from me that wraps across several lines because I had a lot to say about the raid plan and the loot rules."},{"id":"m4","kind":"player","sender":"Lys","time":"20:03","text":"ok"},{"id":"m5","kind":"player","sender":"Aerin","time":"20:04","text":"See you there."},{"id":"m6","kind":"player","sender":"Idris","time":"20:05","text":"Who has the key?"},{"id":"m7","kind":"own","sender":"Brenna","time":"20:05","text":"I do."},{"id":"m8","kind":"player","sender":"Maren","time":"20:06","text":"Great, then we are set."},{"id":"m9","kind":"system","sender":"","time":"20:07","text":"Sela joined the guild."},{"id":"m10","kind":"player","sender":"Sela","time":"20:07","text":"Hello everyone!"}],"draft":"A draft that is already fairly long and keeps going","maxLength":200,"canSend":true,"notice":"Slow mode: one message every 3 s"},
};
