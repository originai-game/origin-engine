import type { Texture, UiLayoutMeasure, UiScreenArrangement, UiScreenRule } from "@origingame/engine";
import { Show, View, createMemo, packClass, useLayout, type HostProps, type UiChild } from "@origingame/engine/ui";
import { Backdrop } from "../controls/backdrop";

export type ScreenMood = "neutral" | "victory" | "defeat" | "accent";

export interface ScreenStageProps {
  /** Screen role key read from the active layout's `screens` table (e.g. `"main-menu"`, `"pause"`, `"settings"`). */
  screen: string;
  /** Override the resolved layout rule's spatial arrangement. */
  arrangement?: UiScreenArrangement | undefined;
  /** Override the resolved layout rule's primary content column width measure. */
  measure?: UiLayoutMeasure | undefined;
  /** Override whether the secondary `aside` rail shows at the active breakpoint. */
  showAside?: boolean | undefined;
  /** Override whether the in-flow `footer` bar shows at the active breakpoint. */
  showFooter?: boolean | undefined;
  /** What the stage stands on: a key art texture, `0` for the pack's designed ground (`Screen.backdrop`), or `"scene"` for the running scene under the pack's grade (`Screen.scene`). Left out, nothing is drawn behind the stage. */
  keyArt?: Texture | 0 | "scene" | undefined;
  /** Veil treatment drawn over key art or the paused game (`"none"`, `"full"`, `"side"`, `"foot"`). */
  veil?: "none" | "full" | "side" | "foot" | undefined;
  /** Draw the pack's frosted wash (`Screen.glass`) behind the stage. */
  glass?: boolean | undefined;
  /** Atmospheric mood wash (`Screen.mood.*`) rendered behind stage content (`"neutral"`, `"victory"`, `"defeat"`, `"accent"`). */
  mood?: ScreenMood | undefined;
  /** Custom background layer rendered between key art and veil. */
  background?: (() => UiChild) | undefined;
  /** Optional in-flow top header region (Back button, title, page actions). */
  header?: (() => UiChild) | undefined;
  /** Optional secondary rail/pane rendered when `showAside` holds at the active breakpoint. */
  aside?: (() => UiChild) | undefined;
  /** Optional in-flow bottom footer bar (HintBar, version, primary actions) that never overlaps main content. */
  footer?: (() => UiChild) | undefined;
  /** Extra classes on the root screen frame. */
  class?: string | undefined;
  /** Extra classes on the inner stage wrapper (`Screen.stage`). */
  stageClass?: string | undefined;
  /** Extra classes on the primary content column (`Screen.main`). */
  mainClass?: string | undefined;
  /** Extra classes on the secondary rail (`Screen.aside`). */
  asideClass?: string | undefined;
  /** Extra classes on the header bar (`Screen.header`). */
  headerClass?: string | undefined;
  /** Extra classes on the footer bar (`Screen.footer`). */
  footerClass?: string | undefined;
  /** Named input actions handled on the root frame (`onAction`). */
  onAction?: HostProps["onAction"];
  /** Pointer press handler on the root frame (`onPress`). */
  onPress?: HostProps["onPress"];
  /** Sound event played when the screen opens. */
  sound?: HostProps["sound"];
  /** Focus the root frame on mount. */
  autofocus?: boolean | undefined;
  /** Semantic agent id forwarded to root. */
  id?: string | undefined;
  /** Accessibility role forwarded to root. */
  role?: HostProps["role"];
  /** Accessibility label forwarded to root. */
  label?: string | undefined;
  /** Primary screen content placed in `Screen.main`. */
  children?: UiChild;
}

const DEFAULT_RULE: UiScreenRule = {
  arrangement: "center",
  measure: "md",
  padding: 24,
  gap: 16,
  showAside: true,
  showFooter: true,
};

const MEASURE_CLASS: Record<UiLayoutMeasure, string> = {
  xs: "max-w-pane-xs",
  sm: "max-w-pane-sm",
  md: "max-w-pane-md",
  lg: "max-w-pane-lg",
  xl: "max-w-pane-xl",
  full: "max-w-full",
};

const BODY_CLASS: Record<UiScreenArrangement, string> = {
  "rail-start": "flex-row items-center justify-between portrait:flex-col portrait:items-stretch",
  "rail-end": "flex-row-reverse items-center justify-between portrait:flex-col portrait:items-stretch",
  center: "flex-col items-center justify-center-safe overflow-y-auto",
  split: "flex-row items-stretch justify-center",
  "bottom-stack": "flex-col items-stretch justify-end",
  sheet: "flex-col items-stretch justify-end",
};

const ASIDE_CLASS: Record<UiScreenArrangement, string> = {
  "rail-start": "@Layout.fill self-stretch min-w-0 flex-col items-end justify-end",
  "rail-end": "@Layout.fill self-stretch min-w-0 flex-col items-start justify-end",
  center: "w-full @Layout.content flex-col items-center",
  split: "@Layout.fill min-w-0 flex-col",
  "bottom-stack": "w-full @Layout.content flex-col",
  sheet: "w-full @Layout.content flex-col",
};

const CONTAINER_RE = /(?:^|\s)@container(?:\/|\s|$)/;

/**
 * Responsive screen shell driven by the active UI layout (`useLayout().screens[screen]`).
 * Applies `p-hud` safe-area and ultrawide HUD-band padding on every breakpoint,
 * lets `Screen.body` fill the full HUD band while `measure` caps only `Screen.main`
 * (so `rail-start`, `rail-end` and `split` aside rails breathe freely), supports
 * frosted `glass`, atmospheric `mood` washes, bottom-sheet presentation, and
 * `justify-center-safe` short-viewport overflow safety.
 */
export function ScreenStage(props: ScreenStageProps) {
  const layout = useLayout();
  const rule = createMemo(() => layout().screens[props.screen] ?? DEFAULT_RULE);
  const arrangement = () => props.arrangement ?? rule().arrangement;
  const measure = () => props.measure ?? rule().measure;
  const hasAside = () => Boolean(props.aside) && (props.showAside ?? rule().showAside);
  const hasFooter = () => Boolean(props.footer) && (props.showFooter ?? rule().showFooter);
  const isTwoRegion = () => {
    const arr = arrangement();
    return arr === "rail-start" || arr === "rail-end" || arr === "split";
  };
  // Full HUD width for two-region layouts (`rail-start`, `rail-end`, `split`);
  // centered measure cap for single-column chrome (`center`, `bottom-stack`).
  const chromeWidth = () =>
    isTwoRegion() || arrangement() === "sheet"
      ? "w-full"
      : `w-full ${MEASURE_CLASS[measure()]} mx-auto`;
  const stageContainer = () => (props.stageClass && CONTAINER_RE.test(props.stageClass) ? "" : "@container");

  const mainClass = () => {
    const arr = arrangement();
    const cap = MEASURE_CLASS[measure()];
    if (arr === "split") {
      return hasAside()
        ? `@Layout.fill min-w-0 ${cap} max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`
        : `w-full ${cap} mx-auto @Layout.fill min-w-0 max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    if (arr === "rail-start" || arr === "rail-end") {
      return `w-full ${cap} @Layout.pane max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    if (arr === "bottom-stack") {
      return `w-full ${cap} mx-auto @Layout.pane max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    if (arr === "sheet") {
      return `w-full @Layout.pane max-h-11/12 flex-col transition duration-base ease-out starting:opacity-0 starting:translate-y-8 ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    return `w-full ${cap} mx-auto @Layout.pane max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
  };

  return (
    <View
      class={`absolute inset-0 overflow-hidden text-fg ${packClass("Screen", "frame")} ${props.class ?? ""}`}
      data-screen={props.screen}
      data-arrangement={arrangement()}
      data-mood={props.mood}
      agentId={props.id}
      role={props.role}
      label={props.label}
      sound={props.sound}
      autofocus={props.autofocus}
      onAction={props.onAction}
      onPress={props.onPress}
    >
      <Show when={props.keyArt !== undefined}>
        <Backdrop art={props.keyArt!} />
      </Show>
      <Show when={props.background}>
        <View class="absolute inset-0">{props.background?.()}</View>
      </Show>
      <Show when={props.veil !== undefined && props.veil !== "none"}>
        <Backdrop art={0} over veil={props.veil} />
      </Show>
      <Show when={props.glass}>
        <View class={`absolute inset-0 pointer-events-none ${packClass("Screen", "glass")}`} />
      </Show>
      <Show when={props.mood !== undefined}>
        <View class={`absolute inset-0 pointer-events-none transition-opacity duration-slow ease-out starting:opacity-0 ${packClass("Screen", "mood", props.mood)}`} />
      </Show>
      <View class="absolute inset-0 p-hud">
        <View
          class={`relative size-full flex-col @Layout.pane ${stageContainer()} ${packClass("Screen", "stage")} ${props.stageClass ?? ""}`}
          style={{ padding: rule().padding, gap: rule().gap }}
        >
          <Show when={props.header}>
            <View class={`@Layout.content ${chromeWidth()} ${packClass("Screen", "header")} ${props.headerClass ?? ""}`}>
              {props.header?.()}
            </View>
          </Show>
          <View
            class={`@Layout.fill w-full min-h-0 ${BODY_CLASS[arrangement()]} ${packClass("Screen", "body")}`}
            style={{ gap: rule().gap }}
          >
            <View class={mainClass()}>{props.children}</View>
            <Show when={hasAside()}>
              <View class={`${ASIDE_CLASS[arrangement()]} ${packClass("Screen", "aside")} ${props.asideClass ?? ""}`}>
                {props.aside?.()}
              </View>
            </Show>
          </View>
          <Show when={hasFooter()}>
            <View class={`@Layout.content ${chromeWidth()} ${props.footerClass ?? ""}`}>
              {props.footer?.()}
            </View>
          </Show>
        </View>
      </View>
    </View>
  );
}

/**
 * The held picture: the frame behind the screens that stand over a game they
 * hold (a pause menu and what opens from it), out of focus and drained of
 * colour (`Screen.hold`). Draw it once, under those screens and for as long
 * as any of them is up, not in each: the picture stays held while one screen
 * gives way to the next, and the frame carries one backdrop, not one a
 * screen. A screen that frosts the picture itself (`ScreenStage` `glass`)
 * needs none under it.
 */
export function ScreenHold(): UiChild {
  return (
    <View
      class={`absolute inset-0 pointer-events-none transition-opacity duration-control starting:opacity-0 exit:opacity-0 ${packClass("Screen", "hold")}`}
    />
  );
}
