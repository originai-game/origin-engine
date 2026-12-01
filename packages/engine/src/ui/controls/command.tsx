import { For, Icon, Scroll, Show, Text, apiEvent, createListbox, definePrimitive, type ListItem, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface CommandItem extends ListItem {
  /** An icon name before its label. */
  icon?: string | undefined;
  /** A hint after its label: a key, a cost, a count. */
  hint?: string | undefined;
}

export interface CommandOptions {
  items: readonly CommandItem[];
  /** An item was chosen: Enter or `confirm` on the highlighted one, or a press. */
  onSelect?: ((value: string, e: UiEvent) => void) | undefined;
  /** How the query filters: `fuzzy` (the default, ranked), `prefix` or `contains`. */
  filter?: "fuzzy" | "prefix" | "contains" | undefined;
  /** The search it opens with ("" by default). */
  defaultQuery?: string | undefined;
}

/**
 * The command palette's primitive (ui-sdk's `commandPrimitive`): wires
 * `Command.frame`, `Field.frame`, `Command.label`, `Command.item`, and
 * `Command.empty` directly on its slots, and shows the empty state whenever
 * zero items are visible (including `items={[]}` with an empty query).
 */
export const CommandPrimitive = definePrimitive({
  name: "Command",
  options: { items: "list", onSelect: "callback", filter: "string", defaultQuery: "string" },
  state: (o: CommandOptions) => ({ highlighted: null as string | null, query: o.defaultQuery ?? "" }),
  api: (ctx) => {
    const box = createListbox(ctx.store, {
      items: () => ctx.options().items,
      filter: ctx.options().filter,
      onPick: (value, why) => ctx.options().onSelect?.(value, why.event ?? apiEvent(ctx.world, "select")),
      loop: () => true,
    });
    /** The visible items under their group headings, in order. */
    const groups = () => {
      const out: { group: string; items: CommandItem[] }[] = [];
      for (const item of box.visible() as CommandItem[]) {
        const g = item.group ?? "";
        const last = out[out.length - 1];
        if (last && last.group === g) last.items.push(item);
        else out.push({ group: g, items: [item] });
      }
      return out;
    };
    return { ...box, groups, select: (value: string) => { box.highlight(value); box.pick(); } };
  },
  slots: (slot) => ({
    root: slot({ pack: "frame" }),
    input: slot({ render: "input", pack: "Field.frame", class: "w-full focus-visible:@Focus.ring", attrs: () => ({ type: "search" }), use: (api) => [api.input] }),
    list: slot({ role: "listbox", class: "flex-col" }),
    group: slot({ render: "text", pack: "label" }),
    item: slot<{ value: string; disabled?: boolean | undefined }>({ pack: "item", class: "py-xs data-highlighted:inset-ring-hairline data-highlighted:inset-ring-accent transition duration-instant active:scale-nudge", use: (api) => [api.option] }),
    empty: slot({ render: "text", pack: "empty", class: "transition-opacity duration-instant starting:opacity-0", present: (_s, p) => p.api.visible().length === 0 }),
  }),
  agent: { actions: ["setQuery", "select"], items: (api) => api.visible().map((i) => ({ value: i.value, label: i.label })) },
});

export interface CommandProps extends CommandOptions {
  /** A stable id: the probe's `#id`. */
  id?: string | undefined;
  /** What screen readers call the search ("Search items"). */
  label?: string | undefined;
  placeholder?: string | undefined;
  /** What it says when nothing matches or the list is empty. */
  empty?: string | undefined;
  autofocus?: boolean | undefined;
  /** Classes of the document that uses it, on its frame. */
  class?: string | undefined;
}

/**
 * A searchable list of actions or items (ui-sdk's `Command`), dressed by
 * `Command.frame`, `Field.frame`, `Command.label`, `Command.item`, and
 * `Command.empty`.
 */
export function Command(props: CommandProps): UiChild {
  const inst = CommandPrimitive.use(() => props);
  return inst.part("root", {
    id: props.id,
    class: props.class,
    children: [
      inst.part("input", { label: props.label, placeholder: props.placeholder, autofocus: props.autofocus }),
      <Scroll class="mask-scroll-y">
        {inst.part("list", {
          label: props.label,
          children: (
            <For each={inst.api.groups()} key={(g) => g.group}>
              {(g) => [
                <Show when={g().group}>{inst.part("group", { children: g().group })}</Show>,
                <For each={g().items} key={(i) => i.value}>
                  {(i) =>
                    inst.part("item", {
                      value: i().value,
                      disabled: i().disabled,
                      label: i().label,
                      children: [
                        <Show when={i().icon}>
                          <Icon name={i().icon!} class="size-icon @Layout.content" />
                        </Show>,
                        <Text class="@Layout.viewport truncate">{i().label}</Text>,
                        <Show when={i().hint}>
                          <Text class="@Layout.content text-xs text-fg-muted tabular-nums">{i().hint}</Text>
                        </Show>,
                      ],
                    })
                  }
                </For>,
              ]}
            </For>
          ),
        })}
        {inst.part("empty", { children: props.empty ?? "No items" })}
      </Scroll>,
    ],
  });
}

const select = () => {};

const ITEMS: CommandItem[] = [
  { value: "potion", label: "Health potion", group: "Consumables", icon: "heart", hint: "×12", keywords: ["heal"] },
  { value: "elixir", label: "Mana elixir", group: "Consumables", icon: "gem", hint: "×3" },
  { value: "bomb", label: "Smoke bomb", group: "Consumables", icon: "star", hint: "×5" },
  { value: "bow", label: "Longbow", group: "Weapons", icon: "star", hint: "Lv 12" },
  { value: "sword", label: "Iron sword", group: "Weapons", icon: "star", hint: "Lv 9" },
  { value: "key", label: "Rusty key", group: "Quest", icon: "lock", disabled: true },
];

/** The gallery mounts it inside a panel, where a game puts it. */
export const ground = "panel";

export const fixtures: Record<string, Partial<CommandProps>> = {
  default: { label: "Search items", placeholder: "Search items", items: ITEMS, onSelect: select },
  filtered: { label: "Search items", placeholder: "Search items", items: ITEMS, defaultQuery: "bo", onSelect: select },
  "no match": { label: "Search items", placeholder: "Search items", items: ITEMS, defaultQuery: "zzz", empty: "Nothing matches", onSelect: select },
  empty: { label: "Search items", placeholder: "Search items", items: [], empty: "No commands available", onSelect: select },
};
