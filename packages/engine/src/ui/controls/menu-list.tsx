import {
  Icon,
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
}

const MenuListContext = createContext<MenuListCtx | null>(null);

const LIST_OWN_KEYS = new Set<PropertyKey>(["wrap", "class", "itemClass", "children"]);
const ENTRY_OWN_KEYS = new Set<PropertyKey>([
  "id",
  "label",
  "line",
  "minor",
  "danger",
  "size",
  "class",
  "onFocus",
  "onPointerMove",
  "onPress",
]);

/** Keyboard- and gamepad-navigable vertical menu list with sliding focus highlight and wrapping navigation. */
export function MenuList(props: MenuListProps): UiChild {
  const current = createSignal<string | null>(null);
  const ctx: MenuListCtx = {
    current,
    take: (id: string) => {
      if (current() !== id) current.set(id);
    },
    itemClass: () => props.itemClass,
  };

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !LIST_OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (LIST_OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  return provide(MenuListContext, ctx, () => (
    <View
      {...(hostProps as HostProps)}
      role="menu"
      focusGroup={props.wrap ? "wrap" : "stop"}
      focusMemory
      class={`flex-col w-80 max-w-full gap-1 ${props.class ?? ""}`}
    >
      {props.children}
    </View>
  ));
}

/** Interactive row inside a `MenuList`. */
export function MenuEntry(props: MenuEntryProps): UiChild {
  const ctx = useContext(MenuListContext);
  const isLit = () => ctx !== null && ctx.current() === props.id && props.disabled !== true;

  const hostProps = new Proxy(props as unknown as Record<string, unknown>, {
    ownKeys(target) {
      return Reflect.ownKeys(target).filter((k) => !ENTRY_OWN_KEYS.has(k));
    },
    getOwnPropertyDescriptor(target, k) {
      if (ENTRY_OWN_KEYS.has(k)) return undefined;
      return Reflect.getOwnPropertyDescriptor(target, k);
    },
  });

  return (
    <View
      {...(hostProps as HostProps)}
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
      class={`group/entry relative flex-row items-center gap-3 min-h-11 px-4 py-2 rounded-md font-medium text-zinc-200 hover:text-zinc-50 data-current:text-zinc-50 disabled:opacity-35 transition duration-100 ${ctx?.itemClass() ?? ""} ${props.class ?? ""}`}
    >
      <Show when={isLit()}>
        <View
          class={`absolute inset-0 rounded-md pointer-events-none glide-menu transition-layout duration-150 ease-out surface-rim ${
            props.danger ? "bg-red-500/20 border border-red-400/35" : "bg-white/10 border border-white/20"
          }`}
        />
        <View
          class={`absolute start-0 inset-y-2 w-0.5 rounded-full pointer-events-none glide-menu-bar transition-layout duration-150 ease-out ${
            props.danger ? "bg-red-400" : "bg-white/90"
          }`}
        />
      </Show>
      <View class="relative flex-1 min-w-0 flex-col">
        <Text class={`tracking-wide text-trim ${props.size === "md" ? "text-base" : "text-lg"} ${props.danger ? "text-red-300" : ""}`}>
          {props.label}
        </Text>
        <Show when={props.line}>
          <Text class="text-xs text-zinc-400 truncate">{props.line}</Text>
        </Show>
      </View>
      <Show when={!props.minor}>
        <Icon
          class="relative size-4 text-zinc-400 group-data-current/entry:text-zinc-50 transition duration-100"
          name="chevronRight"
        />
      </Show>
    </View>
  );
}
