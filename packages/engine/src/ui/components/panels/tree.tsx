import { For, Icon, Show, Text, View, createChange, createTree, definePrimitive, focusKey, packClass, type ChangeDetails, type FocusState, type HostOut, type Store, type TreeNode, type UiChild, type UiEvent } from "@origingame/engine/ui";

export interface TreeOptions {
  nodes: readonly TreeNode[];
  /** The open branches. Given, the game owns them: Right, Left, `*` or a press on a branch reports the next list with `onExpandedChange`. Left out, the tree keeps its own, from `defaultExpanded`. */
  expanded?: readonly string[] | undefined;
  defaultExpanded?: readonly string[] | undefined;
  /** The chosen node's value, which `selected:` lights. */
  value?: string | undefined;
  onExpandedChange?: ((expanded: string[], details: ChangeDetails) => void) | undefined;
  /** A node was chosen: a press, Enter or `confirm`. */
  onSelect?: ((value: string, e: UiEvent) => void) | undefined;
}

/**
 * The tree's primitive (ui-sdk's `treePrimitive`, the WAI-ARIA tree):
 * `Root` (role tree) and `Item` (one visible row, keyed by `value`, role
 * treeitem: Up and Down move along the visible rows, Right opens a branch
 * or steps into it, Left closes it or steps to its parent, Home and End go
 * to the ends, `*` opens every sibling; a press opens or closes a branch
 * and chooses the node), on `createTree`. A quest log, a codex, a file of
 * saves by chapter.
 */
export const TreePrimitive = definePrimitive({
  name: "Tree",
  options: { nodes: "list", expanded: "list", defaultExpanded: "list", value: "string", onExpandedChange: "callback", onSelect: "callback" },
  state: (o: TreeOptions) => ({ expanded: [...(o.expanded ?? o.defaultExpanded ?? [])], focused: null as string | null, focusAsk: null as { key: string; ask: string } | null }),
  sync: (o) => (o.expanded === undefined ? {} : { expanded: [...o.expanded] }),
  api: (ctx) => {
    const change = createChange(ctx);
    const tree = createTree(ctx.store, {
      nodes: () => ctx.options().nodes,
      setExpanded: (v, why) => change("expanded", v, why),
      focus: (v) => focusKey(ctx.store as unknown as Store<FocusState>, v),
    });
    return {
      ...tree,
      choose: (value: string, e: UiEvent) => ctx.options().onSelect?.(value, e),
      expandNode: (value: string) => tree.expand(value, true, { reason: "imperative" }),
      collapseNode: (value: string) => tree.expand(value, false, { reason: "imperative" }),
    };
  },
  slots: (slot) => ({
    root: slot({ role: "tree", render: "scroll" }),
    item: slot<{ value: string }>({
      use: (api) => [api.item],
      attrs: (s, p): HostOut => {
        const row = p.api.rows().find((r) => r.node.value === p.key);
        return {
          selected: (p.props as { selected?: boolean }).selected,
          disabled: row?.node.disabled,
          autofocus: (s.focusAsk && s.focusAsk.key === p.key ? s.focusAsk.ask : undefined) as unknown as boolean,
          level: row ? row.depth + 1 : undefined,
        };
      },
      state: (_s, p) => {
        const row = p.api.rows().find((r) => r.node.value === p.key);
        return { branch: row?.branch, open: row?.expanded, leaf: !row?.branch, selected: (p.props as { selected?: boolean }).selected };
      },
      press: (e, c) => {
        const row = c.api.rows().find((r) => r.node.value === c.key);
        if (row?.branch) c.api.expand(c.key, !row.expanded, { reason: "trigger-press", event: e });
        c.api.choose(c.key, e);
      },
    }),
  }),
  agent: { actions: ["expandNode", "collapseNode"], items: (api) => api.rows().map((r) => ({ value: r.node.value, label: r.node.label })) },
});

export interface TreeProps extends TreeOptions {
  /** A stable id: the probe's `#id`, and with no `expanded` its own open branches are checkpointed. */
  id?: string | undefined;
  /** The tree's accessible name. */
  label: string;
  /** Classes after its own. */
  class?: string | undefined;
}

/**
 * A HUD plate of rows (ui-sdk's `Tree`), the `TreePrimitive`: each row
 * indented by its depth with a faint guide down from its parent; the
 * chosen row is washed in the accent from its leading edge. A leaf has no
 * twisty and keeps its room, so its name lines up with its siblings' that
 * open. A name longer than its row wraps inside it, at any word.
 */
export function Tree(props: TreeProps): UiChild {
  const inst = TreePrimitive.use(() => props);
  return inst.part("root", {
    id: props.id,
    label: props.label,
    class: `w-full h-auto max-h-full self-start py-1 ${packClass("Panel", "frame", "flush")} ${props.class ?? ""}`,
    children: (
      <For each={inst.api.rows()} key={(r) => r.node.value}>
        {(r) =>
          inst.part("item", {
            value: r().node.value,
            label: r().node.label,
            selected: props.value === r().node.value,
            class: "group/row relative flex-row items-center gap-xs py-xs ps-2 pe-md w-full text-fg-muted hover:bg-surface-hover focus:bg-surface-hover data-selected:text-fg data-selected:bg-surface-hover data-selected:inset-shadow-bar data-selected:inset-shadow-accent",
            children: [
              <Show when={r().depth > 0}>
                <View class="shrink-0" style={{ width: `${r().depth * 20}px` }} />
              </Show>,
              <Show when={r().depth > 0}>
                <View class="absolute top-0 bottom-0 w-line bg-border" style={{ left: `${r().depth * 20}px` }} />
              </Show>,
              <View class="flex size-icon @Layout.content items-center justify-center">
                <Show when={r().branch}>
                  <Icon class={`size-icon-xs transition duration-control rtl:-scale-x-100 ${r().expanded ? "rotate-90" : ""}`} name="chevronRight" />
                </Show>
              </View>,
              <Text class="@Layout.fill text-start py-1.5 group-data-selected/row:font-semibold">{r().node.label}</Text>,
            ],
          })
        }
      </For>
    ),
  });
}

const SCENE: TreeNode[] = [
  { value: "w", label: "World", children: [{ value: "p", label: "Player" }, { value: "c", label: "Camera", children: [{ value: "cl", label: "Lens" }] }] },
];
const DEEP: TreeNode[] = [
  {
    value: "t0",
    label: "World",
    children: [
      { value: "t1", label: "Region of the Ninefold Gate", children: [{ value: "t2", label: "Lighthouse", children: [{ value: "t3", label: "Lantern_03 (the one on the north stair)" }] }] },
      { value: "t4", label: "Player" },
      { value: "t5", label: "Camera", children: [{ value: "t6", label: "Light", children: [{ value: "t7", label: "Particles" }] }] },
      { value: "t8", label: "Audio", children: [{ value: "t9", label: "Music" }] },
    ],
  },
];

export const fixtures: Record<string, Partial<TreeProps>> = {
  default: { label: "Scene", nodes: SCENE, defaultExpanded: ["w"], value: "p" },
  overflow: { label: "Scene", nodes: DEEP, defaultExpanded: ["t0", "t1", "t2", "t5", "t6"], value: "t3" },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"confirm":"Open or select"} as const;
