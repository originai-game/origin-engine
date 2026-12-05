import { Icon, Portal, Scroll, Show, Text, View, createChange, createPopup, definePrimitive, packClass, type ChangeDetails, type HostProps, type Placement, type UiChild, type UiEvent } from "@origingame/engine/ui";
import { Button } from "./button";
import { InputGlyph } from "./input-glyph";
import { popupBounds } from "./popup-bounds";

export interface MenuOptions {
  /** Shown or not. Given, the game owns it: a press on the trigger reports `onOpenChange` with the next value; choosing an item, a press outside and `back` report false. Left out, the menu keeps its own. */
  open?: boolean | undefined;
  /** Whether it starts open when the menu keeps its own (no `open`). Default false. */
  defaultOpen?: boolean | undefined;
  /** Where it opens by its trigger (default `"bottom-start"`). */
  placement?: Placement | undefined;
  /** Opened by the secondary button (a right click), a finger held, Shift+F10 or the Menu key on its trigger, at the pointer (a context menu); the trigger's own presses keep working. */
  context?: boolean | undefined;
  /** It asks to open or close: the next value, and why (a trigger press, an item chosen, a press outside, `back`). */
  onOpenChange?: ((open: boolean, details: ChangeDetails) => void) | undefined;
}

/**
 * The menu's primitive (ui-sdk's `menuPrimitive` and `contextMenu`):
 * `Root` (the box its trigger sits in), `Trigger` (says it is expanded; a
 * press toggles it, or with `context` a right click, a held finger, Shift
 * +F10 or the Menu key opens it at the pointer), `Outside` (a press
 * outside closes it), `Point` (where a context menu anchors with real
 * `position: fixed`), `Content` (role menu, modal while open, mounted in a
 * conditional popover `<Portal>`) and `Item`.
 */
export const MenuPrimitive = definePrimitive({
  name: "Menu",
  options: { open: "boolean", defaultOpen: "boolean", placement: "string", context: "boolean", onOpenChange: "callback" },
  state: (o: MenuOptions) => ({ open: o.open ?? o.defaultOpen ?? false, point: null as [number, number] | null }),
  sync: (o) => (o.open === undefined ? {} : { open: o.open }),
  api: (ctx) => {
    const change = createChange(ctx);
    const popup = createPopup({
      id: ctx.id,
      open: () => ctx.store().open,
      setOpen: (open, why) => {
        if (!open) ctx.store.set({ point: null });
        return change("open", open, why);
      },
      placement: () => (ctx.store().point ? "bottom-start" : (ctx.options().placement ?? "bottom-start")),
      offset: () => 4,
      flip: () => true,
      shift: () => true,
    });
    const openAt = (e: UiEvent) => {
      ctx.store.set({ point: e.value === "key" ? null : [e.x, e.y] });
      popup.open({ reason: "trigger-press", event: e });
    };
    return { popup, bounds: popupBounds(), openAt, open: () => popup.open({ reason: "imperative" }), close: () => popup.close({ reason: "imperative" }) };
  },
  slots: (slot) => ({
    root: slot({ class: "relative self-start" }),
    trigger: slot<{ context?: boolean | undefined }>({
      class: "rounded-button",
      attrs: (s, p) => ({ name: p.api.popup.names.trigger, expanded: s.open }),
      on: {
        press: (e, c) => {
          if (!c.props.context) c.api.popup.toggle({ reason: "trigger-press", event: e });
        },
        contextMenu: (e, c) => {
          if (c.props.context) c.api.openAt(e);
        },
        longPress: (e, c) => {
          if (c.props.context) c.api.openAt(e);
        },
      },
    }),
    outside: slot({ pack: "backdrop", class: "pointer-events-auto", present: (s) => s.open, use: (api) => [api.popup.outside] }),
    point: slot({
      present: (s) => s.point !== null,
      class: "fixed size-0 pointer-events-none",
      attrs: (s, p) => ({ name: `${p.api.popup.names.content}-point`, style: { left: `${s.point?.[0] ?? 0}px`, top: `${s.point?.[1] ?? 0}px` } }),
    }),
    content: slot({
      pack: "frame",
      role: "menu",
      class: "@Layout.pane z-40 overflow-hidden pointer-events-auto",
      present: (s) => s.open,
      use: (api) => [api.popup.content, api.bounds],
      attrs: (s, p) => (s.point ? { anchor: `${p.api.popup.names.content}-point`, lift: [0, 0, 0] } : {}),
    }),
    item: slot<{ value?: string | undefined; checked?: boolean | undefined; radio?: boolean | undefined; danger?: boolean | undefined; closeOnSelect?: boolean | undefined; onSelect?: ((e: UiEvent) => void) | undefined }>({
      role: (_s, p) => (p.props.checked === undefined ? "menuitem" : p.props.radio ? "menuitemradio" : "menuitemcheckbox"),
      focus: "roving",
      class: "py-xs focus-visible:inset-ring-regular focus-visible:inset-ring-focus transition duration-instant active:scale-nudge",
      variant: (_s, p) => (p.props.danger ? "danger" : undefined),
      variants: ["danger"],
      attrs: (_s, p) => ({ checked: p.props.checked }),
      press: (e, c) => {
        c.props.onSelect?.(e);
        if (c.props.closeOnSelect !== false) c.api.popup.close({ reason: "item-press", event: e });
      },
    }),
  }),
  agent: { actions: ["open", "close"] },
});

export interface MenuProps extends MenuOptions {
  /** A stable id: the probe's `#id`, and with no `open` its own state is checkpointed. */
  id?: string | undefined;
  /** What screen readers call it ("Account"). */
  label?: string | undefined;
  /** Classes after the trigger wrapper's own, on its root. Restyle the popup through Menu.frame. */
  class?: string | undefined;
  /** What opens it: a control its presses go to (a `Button`, a hero's portrait). */
  trigger?: any;
  /** Its `MenuItem`s, `MenuSeparator`s and `MenuLabel`s, arranged freely. */
  children?: any;
}

/**
 * Lets the player pick one of several actions from a list that drops down from a control they press (a button, a hero's portrait), given its items.
 * A list of actions its trigger opens (NSH base's `Menu`; a dropdown menu
 * on a button), mounted into a conditional popover `<Portal>` only while open.
 *
 * Also known as: dropdown menu, action menu, popup menu, more menu, overflow menu, kebab menu.
 */
export function Menu(props: MenuProps): UiChild {
  const inst = MenuPrimitive.use(() => props);
  return inst.part("root", {
    id: props.id,
    class: props.class,
    get children() {
      return [
        inst.part("trigger", {
          context: props.context,
          get children() {
            return props.trigger;
          },
        }),
        <Show when={inst.state().open}>
          <Portal layer="popover">
            {() => [
              inst.part("outside"),
              inst.part("point"),
              inst.part("content", {
                label: props.label,
                get children() {
                  return <Scroll class="mask-scroll-y">{props.children}</Scroll>;
                },
              }),
            ]}
          </Portal>
        </Show>,
      ];
    },
  });
}

/**
 * Lets the player pick an action for the thing under the pointer, from a list opened by a right click, a held finger, Shift+F10 or the Menu key.
 * The same menu opened at the pointer: `Menu` with `context`, taking its props but `context` and `placement`.
 *
 * Also known as: right click menu, context actions, long press menu, secondary menu, item actions, popup menu.
 */
export function ContextMenu(props: Omit<MenuProps, "context" | "placement">): UiChild {
  return <Menu {...props} context />;
}

export interface MenuItemProps extends HostProps {
  /** It was chosen: a press, Enter or Space. The menu closes unless `closeOnSelect` is false. */
  onSelect?: ((e: UiEvent) => void) | undefined;
  /** It cannot be chosen: it refuses presses and the focus, and `disabled:` styles apply. Default false. */
  disabled?: boolean | undefined;
  /** Checkable: a setting it shows (`menuitemcheckbox`), or with `radio` one choice of a group (`menuitemradio`). The game owns the value; `checked:` styles apply. */
  checked?: boolean | undefined;
  /** With `checked`: one choice of a group (`menuitemradio`), marked by a dot instead of a check. Default false. */
  radio?: boolean | undefined;
  /** An action that destroys or cannot be undone: the pack's `Menu.item.danger`. */
  danger?: boolean | undefined;
  /** An icon name before its text. */
  icon?: string | undefined;
  /** The key that does it, as a keycap after its text. */
  shortcut?: string | undefined;
  /** False keeps the menu open once chosen, so a setting shows its new value at once. Default true: it closes. */
  closeOnSelect?: boolean | undefined;
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** What a screen reader calls it when its children have no words that say it. */
  label?: string | undefined;
  /** Classes of the document that uses it, after its own. */
  class?: string | undefined;
  /** Its text (and anything after it), between its icon and its shortcut. */
  children?: any;
}

/**
 * One action the player can choose in a `Menu`, or a setting they tick there, given its text, an optional icon and shortcut, and `onSelect`.
 * An item of a menu (NSH base's `MenuItem`): the pack draws it
 * (`Menu.item`, `Menu.item.danger`), the check before a checkable item's
 * text (`Menu.indicator`, shown by its `checked:` classes) and its hint
 * (`Menu.shortcut`).
 *
 * Also known as: menu entry, menu option, dropdown item, context menu item, menu action.
 */
export function MenuItem(props: MenuItemProps): UiChild {
  return (
    <MenuPrimitive.Item {...props}>
      <Show when={props.checked !== undefined}>
        <View class={packClass("Menu", "indicator")} checked={props.checked}>
          <Show when={props.radio} fallback={<Icon name="check" class="size-full" />}>
            <View class="size-dot-lg rounded-capsule bg-current" />
          </Show>
        </View>
      </Show>
      <Show when={props.icon}>
        <Icon name={props.icon!} class="size-icon-sm @Layout.content" />
      </Show>
      <View class="flex-row items-center @Layout.viewport gap-2">{props.children}</View>
      <Show when={props.shortcut}>
        <InputGlyph class={packClass("Menu", "shortcut")} keyLabel={props.shortcut} size="sm" />
      </Show>
    </MenuPrimitive.Item>
  );
}

export interface MenuSeparatorProps {
  /** Classes after its own (a margin). */
  class?: string | undefined;
}

/**
 * Shows the player where one group of a menu's items ends and the next begins.
 * A line between groups of a menu's items (`Menu.separator`), never a focus stop.
 *
 * Also known as: menu divider, menu rule, menu line, separator.
 */
export function MenuSeparator(props: MenuSeparatorProps): UiChild {
  return <View role="separator" class={`${packClass("Menu", "separator")} ${props.class ?? ""}`} />;
}

export interface MenuLabelProps {
  /** Classes after its own. */
  class?: string | undefined;
  /** Its words. */
  children?: any;
}

/**
 * Names a group of a menu's items for the player (Hero, Sort by), given its words.
 * A group's heading in a menu (`Menu.label`), never a focus stop.
 *
 * Also known as: menu heading, menu group title, menu section, menu header.
 */
export function MenuLabel(props: MenuLabelProps): UiChild {
  return <Text class={`${packClass("Menu", "label")} ${props.class ?? ""}`}>{props.children}</Text>;
}

const press = () => {};

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

const items = () => [
  <MenuLabel>Hero</MenuLabel>,
  <MenuItem icon="star" onSelect={press} shortcut="E"><Text>Equip</Text></MenuItem>,
  <MenuItem icon="gem" onSelect={press}><Text>Upgrade</Text></MenuItem>,
  <MenuItem icon="lock" disabled onSelect={press}><Text>Lock</Text></MenuItem>,
  <MenuItem checked={true} closeOnSelect={false} onSelect={press}><Text>Show stats</Text></MenuItem>,
  <MenuSeparator />,
  <MenuItem icon="close" danger onSelect={press}><Text>Dismiss</Text></MenuItem>,
];

export const fixtures: Record<string, Partial<MenuProps>> = {
  default: {
    open: true,
    label: "Hero actions",
    onOpenChange: press,
    trigger: () => <Button variant="outline" size="sm"><Text>Actions</Text><Icon name="chevronDown" class="size-icon-sm" /></Button>,
    children: items,
  },
  closed: {
    open: false,
    label: "Hero actions",
    onOpenChange: press,
    trigger: () => <Button variant="outline" size="sm"><Text>Actions</Text><Icon name="chevronDown" class="size-icon-sm" /></Button>,
    children: items,
  },
};
