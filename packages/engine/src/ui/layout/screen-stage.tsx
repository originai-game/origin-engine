import type { Texture, UiLayoutMeasure, UiScreenArrangement, UiScreenRule } from "@origingame/engine";
import { Show, View, createMemo, packClass, useLayout, type HostProps, type UiChild } from "@origingame/engine/ui";
import { Backdrop } from "../controls/backdrop";

export interface ScreenStageProps {
  /** Screen role key read from the active layout's `screens` table (e.g. `"main-menu"`, `"pause"`, `"settings"`). */
  screen: string;
  /** Override the resolved layout rule's spatial arrangement. */
  arrangement?: UiScreenArrangement | undefined;
  /** Override the resolved layout rule's primary column width measure. */
  measure?: UiLayoutMeasure | undefined;
  /** Override whether the secondary `aside` rail shows at the active breakpoint. */
  showAside?: boolean | undefined;
  /** Override whether the in-flow `footer` bar shows at the active breakpoint. */
  showFooter?: boolean | undefined;
  /** Key art texture drawn behind the stage (`0` draws the pack's `Screen.backdrop` when `keyArt` is passed). */
  keyArt?: Texture | 0 | undefined;
  /** Veil treatment drawn over key art or the paused game (`"none"`, `"full"`, `"side"`, `"foot"`). */
  veil?: "none" | "full" | "side" | "foot" | undefined;
  /** Draw a smoked glass backdrop wash behind the stage instead of a key-art veil. */
  glass?: boolean | undefined;
  /** Force a colour scheme on this screen (`"dark"` over key art or dimmed gameplay). */
  scheme?: "dark" | "light" | undefined;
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
  xs: "max-w-80",
  sm: "max-w-104",
  md: "max-w-136",
  lg: "max-w-192",
  xl: "max-w-256",
  full: "max-w-full",
};

const BODY_CLASS: Record<UiScreenArrangement, string> = {
  "rail-start": "flex-row items-center justify-start",
  "rail-end": "flex-row-reverse items-center justify-start",
  center: "flex-col items-center justify-center",
  split: "flex-row items-stretch justify-center",
  "bottom-stack": "flex-col items-stretch justify-end",
  sheet: "flex-col items-stretch justify-end",
};

const ASIDE_CLASS: Record<UiScreenArrangement, string> = {
  "rail-start": "grow shrink basis-0 min-w-0 min-h-0 flex-col items-end justify-end",
  "rail-end": "grow shrink basis-0 min-w-0 min-h-0 flex-col items-start justify-end",
  center: "w-full min-w-0 shrink-0 flex-col items-center",
  split: "grow shrink basis-0 min-w-0 min-h-0 flex-col",
  "bottom-stack": "w-full min-w-0 shrink-0 flex-col",
  sheet: "w-full min-w-0 shrink-0 flex-col",
};

/**
 * Responsive screen shell driven by the active UI layout (`useLayout().screens[screen]`).
 * Applies `p-hud` safe-area and ultrawide HUD-band padding on every breakpoint,
 * adapts its spatial arrangement (`rail-start`, `rail-end`, `center`, `split`,
 * `bottom-stack`, `sheet`), and keeps `header` and `footer` (`HintBar`, actions)
 * in normal document flow so overlays never collide with content.
 */
export function ScreenStage(props: ScreenStageProps) {
  const layout = useLayout();
  const rule = createMemo(() => layout().screens[props.screen] ?? DEFAULT_RULE);
  const arrangement = () => props.arrangement ?? rule().arrangement;
  const measure = () => props.measure ?? rule().measure;
  const hasAside = () => Boolean(props.aside) && (props.showAside ?? rule().showAside);
  const hasFooter = () => Boolean(props.footer) && (props.showFooter ?? rule().showFooter);
  const schemeClass = () => (props.scheme === "dark" ? "scheme-dark" : props.scheme === "light" ? "scheme-light" : "");

  const mainClass = () => {
    const arr = arrangement();
    const cap = MEASURE_CLASS[measure()];
    if (arr === "split" && hasAside()) {
      return `grow shrink basis-0 min-w-0 min-h-0 max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    if (arr === "bottom-stack") {
      return `w-full ${cap} mx-auto min-w-0 min-h-0 max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    if (arr === "sheet") {
      return `w-full min-w-0 min-h-0 max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
    }
    return `w-full ${cap} min-w-0 min-h-0 max-h-full flex-col ${packClass("Screen", "main")} ${props.mainClass ?? ""}`;
  };

  return (
    <View
      class={`absolute inset-0 overflow-hidden text-fg ${schemeClass()} ${packClass("Screen", "frame")} ${props.class ?? ""}`}
      data-screen={props.screen}
      data-arrangement={arrangement()}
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
        <View class="absolute inset-0 bg-glass" />
      </Show>
      <View class="absolute inset-0 p-hud">
        <View
          class={`relative size-full flex-col min-w-0 min-h-0 @container ${packClass("Screen", "stage")} ${props.stageClass ?? ""}`}
          style={{ padding: `${rule().padding}px`, gap: `${rule().gap}px` }}
        >
          <Show when={props.header}>
            <View class={`shrink-0 min-w-0 w-full ${packClass("Screen", "header")} ${props.headerClass ?? ""}`}>
              {props.header?.()}
            </View>
          </Show>
          <View
            class={`grow shrink basis-0 min-w-0 min-h-0 w-full ${BODY_CLASS[arrangement()]}`}
            style={{ gap: `${rule().gap}px` }}
          >
            <View class={mainClass()}>{props.children}</View>
            <Show when={hasAside()}>
              <View class={`${ASIDE_CLASS[arrangement()]} ${packClass("Screen", "aside")} ${props.asideClass ?? ""}`}>
                {props.aside?.()}
              </View>
            </Show>
          </View>
          <Show when={hasFooter()}>
            <View class={`shrink-0 min-w-0 w-full ${packClass("Screen", "footer")} ${props.footerClass ?? ""}`}>
              {props.footer?.()}
            </View>
          </Show>
        </View>
      </View>
    </View>
  );
}
