import { Icon, Show, Text, View, definePrimitive, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";

type Lit = { id: string; danger?: boolean | undefined; disabled?: boolean | undefined };
const lit = (s: { current: string | null }, p: { key: string; props: Lit }) => s.current === p.key && p.props.disabled !== true;

export interface MenuListOptions {
  wrap?: boolean | undefined;
}

const MenuListPrimitive = definePrimitive({
  name: "MenuList",
  options: { wrap: "boolean" },
  state: (_o: MenuListOptions) => ({ current: null as string | null }),
  api: (ctx) => ({
    take: (id: string) => {
      if (ctx.store.peek().current !== id) ctx.store.set({ current: id });
    },
  }),
  slots: (slot) => ({
    root: slot<MenuListOptions>({
      role: "menu",
      class: "flex-col w-[320px] max-w-full gap-1",
      attrs: (_s, p) => ({ focusGroup: p.props.wrap ? "wrap" : "stop", focusMemory: true }),
    }),
    entry: slot<Lit>({
      role: "button",
      focus: "self",
      class: "group/entry relative flex-row items-center gap-3 min-h-11 px-4 py-2 rounded-md font-medium text-zinc-200 hover:text-zinc-50 data-current:text-zinc-50 disabled:opacity-35 transition duration-100",
      attrs: (s, p) => ({ name: p.key, current: lit(s, p) }),
      state: (s, p) => ({ current: lit(s, p) }),
      on: {
        focus: (_e, c) => { if (!c.props.disabled) c.api.take(c.key); },
        pointerMove: (_e, c) => { if (!c.props.disabled) c.api.take(c.key); },
      },
    }),
    indicator: slot<Lit>({
      class: (_s, p) => `absolute inset-0 rounded-md pointer-events-none glide-menu transition-layout duration-150 ease-out surface-rim ${p.props.danger ? "bg-red-500/20 border border-red-400/35" : "bg-white/10 border border-white/20"}`,
      present: lit,
    }),
    cursor: slot<Lit>({
      class: (_s, p) => `absolute start-0 inset-y-2 w-0.5 rounded-full pointer-events-none glide-menu-bar transition-layout duration-150 ease-out ${p.props.danger ? "bg-red-400" : "bg-white/90"}`,
      present: lit,
    }),
  }),
});

export interface MenuListProps extends MenuListOptions, HostProps {
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Child UI elements rendered inside this control. */
  children?: any;
}

/** Keyboard- and gamepad-navigable vertical menu list with wrapping focus. */
export function MenuList(props: MenuListProps): UiChild {
  return <MenuListPrimitive.Root {...props} />;
}

export interface MenuEntryProps extends HostProps {
  /** Stable agent/probe identifier (`agentId`). */
  id: string;
  /** Accessible label read by screen readers and probes. */
  label: string;
  /** Secondary descriptive line shown below the menu entry label. */
  line?: string | undefined;
  /** De-emphasizes this entry relative to primary menu entries. */
  minor?: boolean | undefined;
  /** Styles this entry as a destructive action. */
  danger?: boolean | undefined;
  /** Control size token (`sm`, `md`, `lg`). */
  size?: "md" | "lg" | undefined;
  /** Focuses this control automatically when mounted. */
  autofocus?: boolean | undefined;
  /** Disables interaction and applies disabled styling. */
  disabled?: boolean | undefined;
  /** Additional Tailwind utility classes applied to the root element. */
  class?: string | undefined;
  /** Fired when activated by pointer click, Enter, Space, or confirm action. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

/** Interactive row inside a `MenuList`. */
export function MenuEntry(props: MenuEntryProps): UiChild {
  return (
    <MenuListPrimitive.Entry {...props}>
      <MenuListPrimitive.Indicator id={props.id} danger={props.danger} disabled={props.disabled} />
      <MenuListPrimitive.Cursor id={props.id} danger={props.danger} disabled={props.disabled} />
      <View class="relative flex-1 min-w-0 flex-col">
        <Text class={`tracking-wide text-trim ${props.size === "md" ? "text-base" : "text-lg"} ${props.danger ? "text-red-300" : ""}`}>{props.label}</Text>
        <Show when={props.line}>
          <Text class="text-xs text-zinc-400 truncate">{props.line}</Text>
        </Show>
      </View>
      <Show when={!props.minor}>
        <Icon class="relative size-4 text-zinc-400 group-data-current/entry:text-zinc-50 transition duration-100" name="chevronRight" />
      </Show>
    </MenuListPrimitive.Entry>
  );
}
