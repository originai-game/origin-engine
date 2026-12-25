import {
  Icon,
  Portal,
  Show,
  Text,
  View,
  createContext,
  createSignal,
  provide,
  untrack,
  useContext,
  useViewport,
  type UiChild,
  type UiEvent,
  usePart,
} from "@origingame/engine/ui";
import { StateFrames, useLit } from "./plate";

/** Props accepted by `ContextMenu`. */
export interface ContextMenuProps {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes for the context menu. */
  label?: string | undefined;
  /** Disables opening the context menu. */
  disabled?: boolean | undefined;
  /** Menu items (`ContextMenuItem`, `ContextMenuSeparator`, `ContextMenuLabel`) rendered when open. */
  menu: UiChild | (() => UiChild);
  /** Fired when the menu opens or closes. */
  onOpenChange?: ((open: boolean) => void) | undefined;
  /** The skin's part it is drawn with (default `menu`), which every menu shares: its class and frame are the ground behind the rows. */
  part?: string | undefined;
  /** The part of every `ContextMenuItem` in it (default `menu-item`). */
  itemPart?: string | undefined;
  /** Additional Tailwind utility classes applied to the trigger wrapper. */
  class?: string | undefined;
  /** Target UI element that opens the menu on right-click or ContextMenu / Shift+F10 key. */
  children?: any;
}

/** Props accepted by `ContextMenuItem`. */
export interface ContextMenuItemProps {
  /** Stable agent/probe identifier (`agentId`). */
  id?: string | undefined;
  /** Accessible label read by screen readers and probes. */
  label?: string | undefined;
  /** Optional leading icon name. */
  icon?: string | undefined;
  /** Optional trailing shortcut caption. */
  shortcut?: string | undefined;
  /** Styles this item as a destructive action. */
  danger?: boolean | undefined;
  /** Disables activating this item. */
  disabled?: boolean | undefined;
  /** Fired when the item is chosen. */
  onSelect?: ((e: UiEvent) => void) | undefined;
  /** The skin's part it is drawn with (default its menu's `itemPart`, else `menu-item`): its class and frame are the row, `data-danger` for a dangerous one; its pieces are `icon`, `label` and `key`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to this menu item row. */
  class?: string | undefined;
  /** Item label text or custom children. */
  children?: any;
}

/** Props accepted by `ContextMenuSeparator`. */
export interface ContextMenuSeparatorProps {
  /** The skin's part it is drawn with (default `menu-rule`). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the horizontal divider. */
  class?: string | undefined;
}

/** Props accepted by `ContextMenuLabel`. */
export interface ContextMenuLabelProps {
  /** The skin's part it is drawn with (default `menu-label`). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the section heading text. */
  class?: string | undefined;
  /** Heading label text. */
  children?: any;
}

interface ContextMenuCtx {
  close: () => void;
  itemPart: () => string | undefined;
}

const ContextMenuContext = createContext<ContextMenuCtx | null>(null);

/**
 * Right-click and keyboard (`ContextMenu` / `Shift+F10`) floating context menu clamped inside the viewport safe area.
 *
 * Also known as: right-click menu, popup menu, dropdown menu, action menu
 */
export function ContextMenu(props: ContextMenuProps): UiChild {
  const look = usePart("menu", () => props.part);
  const viewport = useViewport();
  const open = createSignal(false);
  const anchor = createSignal<{ x: number; y: number }>({ x: 0, y: 0 });
  const menuSize = createSignal<{ width: number; height: number }>({ width: 200, height: 120 });

  const setOpen = (next: boolean) => {
    if (untrack(open) === next) return;
    open.set(next);
    props.onOpenChange?.(next);
  };

  const openAt = (x: number, y: number) => {
    if (props.disabled) return;
    anchor.set({ x, y });
    setOpen(true);
  };

  const close = () => setOpen(false);

  const clampedPos = () => {
    const v = viewport();
    const pos = anchor();
    const sz = menuSize();
    const pad = 8;
    const minX = v.safeArea.left + pad;
    const minY = v.safeArea.top + pad;
    const maxX = Math.max(minX, v.width - v.safeArea.right - pad - sz.width);
    const maxY = Math.max(minY, v.height - v.safeArea.bottom - pad - sz.height);
    return {
      left: `${Math.min(maxX, Math.max(minX, pos.x))}px`,
      top: `${Math.min(maxY, Math.max(minY, pos.y))}px`,
    };
  };

  const ctx: ContextMenuCtx = {
    close,
    itemPart: () => props.itemPart,
  };

  const renderMenu = () => (typeof props.menu === "function" ? props.menu() : props.menu);

  return (
    <View
      agentId={props.id}
      agentActions="open close"
      onAgent={(e) => {
        if (e.key === "open") {
          const b = e.bounds;
          openAt(b ? b.x + b.width / 2 : 0, b ? b.y + b.height / 2 : 0);
        } else if (e.key === "close") {
          close();
        }
      }}
      keys="ContextMenu F10"
      onContextMenu={(e) => {
        openAt(e.x, e.y);
      }}
      onKey={(e) => {
        if (e.key === "ContextMenu" || e.key === "F10") {
          const b = e.bounds;
          openAt(b ? b.x + Math.min(24, b.width / 2) : 0, b ? b.y + Math.min(24, b.height / 2) : 0);
        }
      }}
      class={`relative ${props.class ?? ""}`}
    >
      {props.children}
      <Show when={open()}>
        <Portal layer="popover">
          {provide(ContextMenuContext, ctx, () => (
            <>
              <View
                tabIndex={-1}
                onPress={close}
                onContextMenu={close}
                class="absolute inset-0 pointer-events-auto"
              />
              <View
                role="menu"
                frame={look().frame}
                feedback={look().feedback}
                label={props.label}
                modal
                focusGroup="wrap"
                focusRoving
                focusMemory
                sound="open"
                exitSound="close"
                onAction={{ back: close }}
                onLayout={(e) => {
                  const b = e.bounds;
                  if (b && b.width > 0 && b.height > 0) {
                    const prev = untrack(menuSize);
                    if (Math.abs(prev.width - b.width) > 0.5 || Math.abs(prev.height - b.height) > 0.5) {
                      menuSize.set({ width: b.width, height: b.height });
                    }
                  }
                }}
                style={clampedPos()}
                class={`absolute z-50 min-w-44 flex-col pointer-events-auto ${look().class}`}
              >
                {renderMenu()}
              </View>
            </>
          ))}
        </Portal>
      </Show>
    </View>
  );
}

/** Actionable row inside a `ContextMenu`. */
export function ContextMenuItem(props: ContextMenuItemProps): UiChild {
  const ctx = useContext(ContextMenuContext);
  const look = usePart("menu-item", () => props.part ?? ctx?.itemPart());
  const states = useLit({ disabled: props.disabled });
  const renderChildren = () => {
    const ch = props.children;
    return typeof ch === "string" || typeof ch === "number" ? (
      <Text class={`flex-1 min-w-0 truncate text-trim ${look().piece("label")}`}>{String(ch)}</Text>
    ) : (
      ch
    );
  };
  return (
    <View
      {...states.handlers}
      frame={look().frame}
      feedback={look().feedback}
      data-lit={states.lit() || undefined}
      data-danger={props.danger || undefined}
      data-disabled={props.disabled || undefined}
      role="menuitem"
      agentId={props.id}
      label={props.label ?? (typeof props.children === "string" ? props.children : undefined)}
      tabIndex={props.disabled ? undefined : 0}
      disabled={props.disabled}
      onPress={(e) => {
        if (props.disabled) return;
        props.onSelect?.(e);
        ctx?.close();
      }}
      class={`group/part relative flex-row items-center gap-2 ${look().class} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <Show when={props.icon}>
        <Icon name={props.icon!} class={`shrink-0 ${look().piece("icon")}`} />
      </Show>
      {renderChildren()}
      <Show when={props.shortcut}>
        <Text class={`ms-auto ps-3 whitespace-nowrap ${look().piece("key")}`}>{props.shortcut}</Text>
      </Show>
    </View>
  );
}

/** Horizontal separator between groups in a `ContextMenu`. */
export function ContextMenuSeparator(props: ContextMenuSeparatorProps): UiChild {
  const look = usePart("menu-rule", () => props.part);
  return <View role="separator" class={`my-1 h-px ${look().class} ${props.class ?? ""}`} />;
}

/** Non-interactive section heading inside a `ContextMenu`. */
export function ContextMenuLabel(props: ContextMenuLabelProps): UiChild {
  const look = usePart("menu-label", () => props.part);
  return (
    <Text class={`${look().class} ${props.class ?? ""}`}>
      {props.children}
    </Text>
  );
}
