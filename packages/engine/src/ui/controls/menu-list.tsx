import {
  Image,
  Show,
  Text,
  View,
  createContext,
  createSignal,
  provide,
  useContext,
  usePart,
  type HostProps,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";
import { StateFrames } from "./plate";

/** Shared focus-wrapping options for `MenuList`. */
export interface MenuListOptions {
  /** Wraps keyboard and gamepad focus from the last item back to the first. */
  wrap?: boolean | undefined;
}

/** Props accepted by `MenuList`. */
export interface MenuListProps extends MenuListOptions, HostProps {
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** The skin's part its entries are drawn with (default `menu-entry`). */
  part?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Props accepted by `MenuEntry`. */
export interface MenuEntryProps extends HostProps {
  /** Stable agent/probe identifier (`agentId`) and active-entry key. */
  id: string;
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Secondary descriptive line shown below the menu entry label. */
  line?: string | undefined;
  /** What is drawn in the row in place of its label and line: a card, a save's picture and date, a painted word. The label stays its name for a screen reader and a probe. */
  children?: UiChild;
  /** De-emphasizes this entry relative to primary menu entries. */
  minor?: boolean | undefined;
  /** Styles this entry as a destructive action. */
  danger?: boolean | undefined;
  /** The skin's part this entry is drawn with, in place of its list's. Its class and frame are the row, with a frame for each state, `data-lit` while it is the one the player is at (also `data-minor`, `data-danger`); its pieces are `label`, `line`, and `mark` (a picture, if it has one) and `rule`, which show on the lit row and slide with `glide-*`. */
  part?: string | undefined;
  /** Focuses this control automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the entry row. */
  class?: string | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

interface MenuListCtx {
  current: () => string | null;
  take: (id: string) => void;
  part: () => string | undefined;
}

const MenuListContext = createContext<MenuListCtx | null>(null);

/**
 * Keyboard- and gamepad-navigable vertical menu list with sliding focus highlight and wrapping navigation.
 *
 * Also known as: pause menu, title menu, main menu, options menu, vertical menu, results menu
 */
export function MenuList(props: MenuListProps): UiChild {
  const current = createSignal<string | null>(null);
  const ctx: MenuListCtx = {
    current,
    take: (id: string) => {
      if (current() !== id) current.set(id);
    },
    part: () => props.part,
  };

  return provide(MenuListContext, ctx, () => (
    <View
      {...(props as HostProps)}
      part={undefined}
      role="menu"
      focusGroup={props.wrap ? "wrap" : "stop"}
      focusMemory
      class={`flex-col w-80 max-w-full gap-1 ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  ));
}

/**
 * Interactive row inside a `MenuList`.
 *
 * Also known as: menu item, menu row, menu option
 */
export function MenuEntry(props: MenuEntryProps): UiChild {
  const ctx = useContext(MenuListContext);
  const look = usePart("menu-entry", () => props.part ?? ctx?.part());
  const isLit = () => ctx !== null && ctx.current() === props.id && props.disabled !== true;

  return (
    <View
      {...(props as HostProps)}
      part={undefined}
      frame={look().frame}
      feedback={look().feedback}
      role="button"
      agentId={props.id}
      name={props.id}
      label={props.label}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      current={isLit() || undefined}
      data-lit={isLit() || undefined}
      data-minor={props.minor || undefined}
      data-danger={props.danger || undefined}
      onFocus={(e) => {
        if (!props.disabled) ctx?.take(props.id);
        props.onFocus?.(e);
      }}
      onPointerMove={(e) => {
        if (!props.disabled) ctx?.take(props.id);
        props.onPointerMove?.(e);
      }}
      onPress={props.disabled ? undefined : props.onPress}
      focusCursor={ctx !== null}
      class={`group/part relative flex-row items-center min-h-11 py-2 disabled:opacity-35 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <Show when={isLit() && look().piece("mark")}>
        <Show when={look().image("mark")} fallback={<View class={`absolute pointer-events-none ${look().piece("mark")}`} />}>
          <Image hidden src={look().image("mark")!} class={`absolute pointer-events-none object-contain ${look().piece("mark")}`} />
        </Show>
      </Show>
      <Show when={isLit() && look().piece("rule")}>
        <View class={`absolute pointer-events-none ${look().piece("rule")}`} />
      </Show>
      <View class="relative flex-1 min-w-0 flex-col gap-y-1.5">
        <Show when={props.children === undefined} fallback={props.children}>
          <Text class={`text-trim ${look().piece("label")}`}>{props.label}</Text>
          <Show when={props.line}>
            <Text class={`truncate ${look().piece("line")}`}>{props.line}</Text>
          </Show>
        </Show>
      </View>
    </View>
  );
}
