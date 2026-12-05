import { Icon, Show, Text, View, definePrimitive, packClass, type HostProps, type UiChild, type UiEvent } from "@origingame/engine/ui";

type Lit = { id: string; danger?: boolean | undefined; disabled?: boolean | undefined };
const lit = (s: { current: string | null }, p: { key: string; props: Lit }) => s.current === p.key && p.props.disabled !== true;
const danger = (_s: unknown, p: { props: Lit }) => (p.props.danger ? "danger" : undefined);

export interface MenuListOptions {
  /** The arrows wrap from the last entry to the first (a pause menu); the default (false) stops at the ends. */
  wrap?: boolean | undefined;
}

/**
 * A front-end menu's primitive: `Root` (role menu, one focus group whose
 * entries enter one after another when it shows, `List.cascade`) and
 * `Entry` (keyed by `id`: a press target dressed as a `menu` or
 * `menu-danger` Button plate, entering in its turn, `List.item`). The entry
 * the pointer or the focus is on is the current one (`data-current`),
 * which the list's bar stands behind.
 */
export const MenuListPrimitive = definePrimitive({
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
      // What it stands in is the pack's (`MenuList.frame`: a drawn panel, or nothing); a menu's column is bounded, so a pack's entry bars never stretch across the screen.
      pack: "frame",
      class: `@container/menu w-pane-md max-w-full gap-y-0.5 ${packClass("List", "cascade")}`,
      attrs: (_s, p) => ({ focusGroup: p.props.wrap ? "wrap" : "stop", focusMemory: true }),
    }),
    entry: slot<Lit>({
      role: "button",
      focus: "self",
      class: `group/entry flex-row items-center font-semibold transition-transform duration-control active:scale-press min-h-control gap-2 text-base ${packClass("List", "item")}`,
      variant: danger,
      variants: ["danger"],
      attrs: (s, p) => ({ name: p.key, current: lit(s, p) }),
      state: (s, p) => ({ current: lit(s, p) }),
      on: {
        focus: (_e, c) => {
          if (!c.props.disabled) c.api.take(c.key);
        },
        pointerMove: (_e, c) => {
          if (!c.props.disabled) c.api.take(c.key);
        },
      },
    }),
    // The bar behind the current entry and its leading cursor, present on that entry only, so the bar glides from the entry it leaves.
    indicator: slot<Lit>({ class: `glide-menu ${packClass("Cursor", "glide")}`, present: lit, variant: danger, variants: ["danger"] }),
    cursor: slot<Lit>({ class: "pointer-events-none", present: lit, variant: danger, variants: ["danger"] }),
  }),
});

export interface MenuListProps extends MenuListOptions, HostProps {
  /** What screen readers call it ("Main menu"). */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its `MenuEntry`s, and spacers between groups. */
  children?: any;
}

/**
 * Lets the player pick where to go from a main or pause menu (Continue, Settings, Quit), given its `MenuEntry`s; a bar follows the entry under the pointer or focus.
 * A front-end menu (a main menu's, a pause menu's), the
 * `MenuListPrimitive`: a column of `MenuEntry`s, theme pane-md wide unless the
 * document says otherwise, in what the pack stands it in (`MenuList.frame`). One bar stands behind the
 * current entry and glides to the next one as the pointer or the focus
 * moves (`MenuList.indicator`); the pack's cursor marks its leading edge
 * (`MenuList.cursor`). Every look and timing is the pack's.
 *
 * Also known as: main menu, pause menu, title menu, start menu, front end menu, game menu.
 */
export function MenuList(props: MenuListProps): UiChild {
  return <MenuListPrimitive.Root {...props} />;
}

export interface MenuEntryProps extends HostProps {
  /** Its key in the list, unique among its entries (newGame); also the node name the probe finds it by. */
  id: string;
  /** Its words. */
  label: string;
  /** A line under the words (where the last save stands); empty: none. */
  line?: string | undefined;
  /** A lesser entry (Credits, Quit to menu): no chevron. Default false. */
  minor?: boolean | undefined;
  /** It ends something (Quit game): the bar behind it is the danger's. Default false. */
  danger?: boolean | undefined;
  /** Its words' size: `lg` (a main menu's, the default) or `md` (a pause menu's). */
  size?: "md" | "lg" | undefined;
  /** It takes the focus once it shows (the first or the last-played entry). Default false. */
  autofocus?: boolean | undefined;
  /** It cannot be chosen: it refuses presses and the focus, and never takes the list's bar. Default false. */
  disabled?: boolean | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** It was chosen (a click, a tap, or confirm while focused), with the press event. */
  onPress?: ((e: UiEvent) => void) | undefined;
}

/**
 * One choice the player can pick in a main or pause menu, given its words, an optional line under them and what pressing it does.
 * One entry of a `MenuList`, which takes the list's bar while hovered or focused.
 *
 * Also known as: menu option, menu choice, menu button, main menu entry, pause menu option.
 */
export function MenuEntry(props: MenuEntryProps): UiChild {
  return (
    <MenuListPrimitive.Entry {...props}>
      <MenuListPrimitive.Indicator id={props.id} danger={props.danger} disabled={props.disabled} />
      <MenuListPrimitive.Cursor id={props.id} danger={props.danger} disabled={props.disabled} />
      <View class="relative @Layout.viewport transition-transform duration-control ease-out group-data-current/entry:translate-x-sm rtl:group-data-current/entry:-translate-x-sm">
        <Text class={`${packClass("MenuList", "label")} ${props.size === "md" ? packClass("MenuList", "label", "md") : ""}`}>{props.label}</Text>
        <Show when={props.line}>
          <Text class={`${packClass("MenuList", "line")} truncate`}>{props.line}</Text>
        </Show>
      </View>
      <Show when={!props.minor}>
        <Icon class={packClass("MenuList", "chevron")} name="chevronRight" />
      </Show>
    </MenuListPrimitive.Entry>
  );
}

const press = () => {};

/** The gallery mounts it on the pack's side veil over the key art, where a menu screen puts it. */
export const ground = "veil";

export const fixtures: Record<string, Partial<MenuListProps>> = {
  default: {
    label: "Main menu",
    children: () => [
      <MenuEntry id="continue" label="Continue" line="Chapter 2 · 1:24" autofocus onPress={press} />,
      <MenuEntry id="newGame" label="New game" onPress={press} />,
      <MenuEntry id="settings" label="Settings" onPress={press} />,
      <View class="mt-4" />,
      <MenuEntry id="quit" label="Quit game" minor danger onPress={press} />,
    ],
  },
};
