import { Show, Text, View, packClass, type UiChild } from "@origingame/engine/ui";
import { Button } from "../controls/button";
import { Divider } from "../controls/divider";
import { HintBar, type HintEntry } from "../controls/hint-bar";

export interface ScreenHeaderProps {
  /** Primary screen title. */
  title: string;
  /** Optional secondary subtitle under the title. */
  subtitle?: string | undefined;
  /** Optional small uppercase eyebrow label above the title. */
  eyebrow?: string | undefined;
  /** Trailing action controls (filters, search, currency, secondary buttons). */
  actions?: UiChild | (() => UiChild) | undefined;
  /** Draw a subtle divider line beneath the header. */
  divider?: boolean | undefined;
  /** Heading level for screen readers (default 1). */
  level?: number | undefined;
  /** Extra classes on the outer header container. */
  class?: string | undefined;
}

function renderSlot(slot: UiChild | (() => UiChild) | undefined): UiChild {
  return typeof slot === "function" ? slot() : slot;
}

/**
 * Canonical full-screen header: eyebrow/title/subtitle stack that truncates
 * safely, trailing action cluster, and optional divider. It carries no Back
 * control: a screen's way back is its `back` action, shown as a pressable
 * hint in its footer (`ScreenFooter` `hints`).
 */
export function ScreenHeader(props: ScreenHeaderProps): UiChild {
  return (
    <View class={`flex-col w-full gap-sm ${packClass("Screen", "header")} ${props.class ?? ""}`}>
      <View class="flex-row items-center gap-md w-full min-w-0">
        <View class="flex-col @Layout.viewport min-w-0 gap-xxs">
          <Show when={props.eyebrow}>
            <Text class={`truncate ${packClass("Screen", "kicker")}`}>
              {props.eyebrow}
            </Text>
          </Show>
          <Text
            class={`${packClass("Screen", "heading")} truncate`}
            role="heading"
            level={props.level ?? 1}
          >
            {props.title}
          </Text>
          <Show when={props.subtitle}>
            <Text class={`text-sm leading-snug truncate ${packClass("Screen", "quiet")}`}>{props.subtitle}</Text>
          </Show>
        </View>
        <Show when={props.actions !== undefined}>
          <View class="flex-row items-center gap-sm @Layout.content">
            {renderSlot(props.actions)}
          </View>
        </Show>
      </View>
      <Show when={props.divider}>
        <Divider />
      </Show>
    </View>
  );
}

export interface ScreenFooterProps {
  /** Input hints rendered via `HintBar` (on coarse touch pointers only the pressable ones show). A screen with a way back gives its `back` hint an `onPress`: that hint is the only Back control a pointer has. */
  hints?: ReadonlyArray<HintEntry> | undefined;
  /** Secondary metadata (version, build tag, count) on the leading/middle side. */
  meta?: UiChild | (() => UiChild) | undefined;
  /** Primary/secondary footer action buttons aligned to the trailing edge. */
  actions?: UiChild | (() => UiChild) | undefined;
  /** Row alignment: `"between"` (default), `"center"`, `"start"`, or `"end"`. Passing `justify-center` in `class` also centers the row. */
  align?: "between" | "center" | "start" | "end" | undefined;
  /** Draw a subtle divider line above the footer. */
  divider?: boolean | undefined;
  /** Extra classes on the outer footer container. */
  class?: string | undefined;
}

/**
 * A full-screen built-in's footer: its legend of input hints (`HintBar`
 * `stage`), optional metadata, and trailing actions, set on the stage's
 * footer band (`Screen.footer`).
 */
export function ScreenFooter(props: ScreenFooterProps): UiChild {
  const rowAlign = () => {
    if (props.align === "center" || props.class?.includes("justify-center")) return "justify-center";
    if (props.align === "start") return "justify-start";
    if (props.align === "end") return "justify-end";
    return "justify-between";
  };
  return (
    <View class={`flex-col w-full gap-sm ${packClass("Screen", "footer")} ${props.class ?? ""}`}>
      <Show when={props.divider}>
        <Divider />
      </Show>
      <View class={`flex-row flex-wrap items-center ${rowAlign()} gap-md w-full`}>
        <Show when={(props.hints?.length ?? 0) > 0 || props.meta !== undefined}>
          <View class="flex-row flex-wrap items-center gap-md @Layout.content">
            <Show when={(props.hints?.length ?? 0) > 0}>
              <HintBar hints={props.hints!} stage />
            </Show>
            <Show when={props.meta !== undefined}>
              <View class="flex-row items-center gap-sm @Layout.content">
                {renderSlot(props.meta)}
              </View>
            </Show>
          </View>
        </Show>
        <Show when={props.actions !== undefined}>
          <View class="flex-row flex-wrap items-center justify-end gap-sm ms-auto @Layout.content">
            {renderSlot(props.actions)}
          </View>
        </Show>
      </View>
    </View>
  );
}

const press = () => {};

export const fixtures: Record<string, Partial<ScreenHeaderProps>> = {
  default: {
    eyebrow: "Campaign",
    title: "Settings",
    subtitle: "Audio, graphics and controls",
    divider: true,
    actions: () => <Button variant="outline" size="sm" onPress={press}><Text>Reset</Text></Button>,
  },
};
