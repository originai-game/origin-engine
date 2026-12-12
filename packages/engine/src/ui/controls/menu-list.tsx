import {
  Show,
  Text,
  View,
  createContext,
  createSignal,
  provide,
  useContext,
  type HostProps,
  type UiChild,
  type UiEvent,
} from "@origingame/engine/ui";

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
  /** Additional Tailwind classes applied to every `MenuEntry` inside this list. */
  itemClass?: string | undefined;
  /** Draw the active row's decoration instead of the default cursor. Focus, selection and activation stay with MenuEntry. */
  marker?: (id: string) => UiChild;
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
  /** De-emphasizes this entry relative to primary menu entries. */
  minor?: boolean | undefined;
  /** Styles this entry as a destructive action. */
  danger?: boolean | undefined;
  /** Control size token (`md`, `lg`). */
  size?: "md" | "lg" | undefined;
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
  itemClass: () => string | undefined;
  marker: () => MenuListProps["marker"];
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
    itemClass: () => props.itemClass,
    marker: () => props.marker,
  };

  return provide(MenuListContext, ctx, () => (
    <View
      {...(props as HostProps)}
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
  const isLit = () => ctx !== null && ctx.current() === props.id && props.disabled !== true;

  return (
    <View
      {...(props as HostProps)}
      role="button"
      agentId={props.id}
      name={props.id}
      label={props.label}
      tabIndex={props.disabled ? undefined : (props.tabIndex ?? 0)}
      disabled={props.disabled}
      current={isLit() || undefined}
      data-current={isLit() || undefined}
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
      class={`group/entry relative flex-row items-center min-h-11 ps-7 pe-2 py-2 font-medium text-shadow-soft ${props.minor ? "text-fg-muted" : "text-fg"} hover:text-fg-strong data-current:text-accent-ink disabled:opacity-35 transition duration-100 ${ctx?.itemClass() ?? ""} ${props.class ?? ""}`}
    >
      <Show when={isLit()}>
        <Show when={!ctx?.marker()} fallback={<View class="absolute inset-0 justify-center items-start pointer-events-none">{ctx?.marker()?.(props.id)}</View>}>
          <View
            class={`absolute start-0 size-2.5 rotate-45 pointer-events-none glide-menu transition-layout duration-150 ease-out ${
              props.danger ? "bg-danger" : "bg-accent"
            }`}
          />
          <View
            class={`absolute start-7 bottom-0 end-0 h-px bg-gradient-to-r rtl:bg-gradient-to-l to-transparent pointer-events-none glide-menu-bar transition-layout duration-150 ease-out ${
              props.danger ? "from-danger" : "from-accent"
            }`}
          />
        </Show>
      </Show>
      <View class="relative flex-1 min-w-0 flex-col gap-y-1.5">
        <Text class={`tracking-wide text-trim ${props.size === "md" ? "text-base" : "text-lg"} ${props.danger ? "text-danger-soft" : ""}`}>
          {props.label}
        </Text>
        <Show when={props.line}>
          <Text class="text-xs text-fg-subtle truncate">{props.line}</Text>
        </Show>
      </View>
    </View>
  );
}
