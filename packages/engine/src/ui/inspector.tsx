// The development inspector's panel (crates/og-runtime/src/author/inspector):
// a TSX component mounted on the game's UI at the `system` layer while the
// inspector is open, as a game mounts its own (src/ui/inspector-host.ts). The
// runtime builds its values each frame; what its controls do goes back as
// events, done at the next frame. Only a development bundle imports this
// module (build.ts), which registers the component; a publish build has no
// inspector.

import { For, Input, Line, Scroll, Show, Text, View, createSignal, createVirtualizer, type UiEvent } from "@origingame/engine/ui";
import { inspector } from "@origingame/engine/ui/rt";
import { Button } from "./controls/button";
import { Checkbox } from "./controls/checkbox";
import { Tabs, Tab } from "./controls/tabs";
import { Slider } from "./controls/slider";
import { Select } from "./controls/select";

interface Part { id: string; hint: string; text: string }
interface Field {
  id: string; name: string; mark: boolean; tone: "" | "flash" | "override"; doc: string;
  editor: "slider" | "check" | "pick" | "link" | "value" | "text";
  parts: Part[]; min: number; max: number; step: number; value: number; on: boolean;
  options: string[]; choice: string; text: string; swatch: string; flash: boolean;
}
interface Section { id: string; name: string; open: boolean; fields: Field[] }
interface Row { id: string; label: string; depth: number; fold: "open" | "closed" | "leaf"; selected: boolean; named: boolean; children: number }
interface UiLine { id: string; text: string; kind: "head" | "line" | "muted" }
interface Box { id: string; kind: "bound" | "margin" | "border" | "padding" | "content"; x: number; y: number; w: number; h: number; t: number; r: number; b: number; l: number }

/** What the runtime gives the panel each frame (panel/values.rs). */
export interface InspectorValues {
  key: string; keyTip: string; dirty: number; paused: boolean; picking: boolean;
  canUndo: boolean; canRedo: boolean; tab: "entities" | "resources" | "ui";
  filter: string; hint: string; tree: Row[]; note: string;
  head: { id: string; raw: string }; prefab: { what: string; none: boolean };
  overrides: { id: string; text: string }[]; sections: Section[];
  bounds: boolean; lines: UiLine[]; boxes: Box[];
  mode: "translate" | "rotate" | "scale"; space: string; clock: string; status: string;
}

/** One event back to the runtime (panel/events.rs). */
export interface InspectorEvent { kind: string; name?: string; row?: string; value?: unknown }

export interface InspectorProps {
  class?: string | undefined;
  values: () => InspectorValues;
  send: (e: InspectorEvent) => void;
}

const TABS = [["entities", "Entities"], ["resources", "Resources"], ["ui", "UI"]] as const;

const BOX: Record<Box["kind"], string> = {
  bound: "border-danger",
  margin: "border-warn",
  border: "border-gold",
  padding: "border-success",
  content: "border-transparent bg-info opacity-dim",
};

/** A toolbar button: quiet, or primary while `on`. */
function Tool(props: { label: string; on?: boolean | undefined; quiet?: boolean | undefined; disabled?: boolean | undefined; tip?: string | undefined; class?: string | undefined; onPress: () => void }) {
  return (
    <Button
      size="sm"
      part={props.on ? "button-primary" : props.quiet ? "button-quiet" : "button"}
      label={props.label}
      description={props.tip}
      disabled={props.disabled}
      selected={props.on}
      data-on={props.on}
      data-quiet={props.quiet}
      class={`flex-none ${props.class ?? ""}`}
      onPress={() => props.onPress()}
    >
      <Text class="whitespace-nowrap">{props.label}</Text>
    </Button>
  );
}

/** A disclosure chevron, pointing down when open. */
function Chevron(props: { open: boolean }) {
  return (
    <Line
      class="size-icon-xs flex-none stroke-fg-muted stroke-2"
      viewBox={[14, 14]}
      points={props.open ? [3.4, 5.3, 7, 9, 10.6, 5.3] : [5.3, 3.4, 9, 7, 5.3, 10.6]}
    />
  );
}

/** A check box and its label. */
function Check(props: { label: string; on: boolean; class?: string | undefined; onPress: () => void }) {
  return (
    <Checkbox label={props.label} checked={props.on} class={`min-w-0 shrink text-sm text-fg ${props.class ?? ""}`} onCheckedChange={() => props.onPress()}>
      <Text class="truncate">{props.label}</Text>
    </Checkbox>
  );
}

/** The inspector's panel over the game: its tools, the hierarchy, the detail and the UI view's boxes. */
export function Inspector(props: InspectorProps) {
  const collapsed = createSignal(false);
  const v = props.values;
  // A world's entities and a screen's nodes run to thousands: only the tree rows near the view are made.
  const tree = createVirtualizer({ count: () => v().tree.length, size: 28, overscan: 8 });
  const send = props.send;
  const click = (name: string, row = "") => send({ kind: "click", name, row });
  const changed = (name: string, value: unknown, row = "") => send({ kind: "changed", name, row, value });
  // A text box: its text as typed, committed on Enter or when it loses the keyboard.
  const typing = (row: string) => ({
    onFocus: () => send({ kind: "focus" }),
    onBlur: () => { send({ kind: "commit", row }); send({ kind: "blur" }); },
    onKey: (e: UiEvent) => {
      if (e.key === "Enter") send({ kind: "commit", row });
      else if (e.key === "Escape") send({ kind: "cancel" });
    },
  });
  return (
    <View class={`absolute inset-0 flex-row justify-end p-safe-md pointer-events-none ${props.class ?? ""}`}>
      <View class="absolute inset-0">
        <For each={v().boxes} key={(b) => b.id}>
          {(b) => (
            <View
              class={`absolute ${BOX[b().kind]}`}
              style={{
                left: `${b().x}px`, top: `${b().y}px`, width: `${b().w}px`, height: `${b().h}px`,
                "border-top-width": `${b().t}px`, "border-right-width": `${b().r}px`, "border-bottom-width": `${b().b}px`, "border-left-width": `${b().l}px`,
              }}
            />
          )}
        </For>
      </View>
      <View
        ref={(node) => send({ kind: "panel", value: node.id })}
        role="dialog"
        label="Inspector"
        class="@container/inspector relative w-pane-sm max-w-full h-full flex-initial min-w-0 min-h-0 phone-portrait:h-auto phone-landscape:h-auto phone-portrait:max-h-2/3 phone-landscape:max-h-full self-end flex-col gap-sm p-md rounded-panel bg-linear-to-b from-layer-3 to-layer-1 inset-ring-hairline inset-ring-border shadow-panel text-fg pointer-events-auto data-collapsed:h-auto"
        data-collapsed={collapsed()}
      >
        <View class="flex-row flex-wrap items-center gap-xs">
          <Text class="text-base font-semibold whitespace-nowrap">Inspector</Text>
          <Tool label={v().key} quiet tip={v().keyTip} onPress={() => click("Key")} />
          <View class="flex-auto min-w-0 min-h-0" />
          <Text class="text-xs text-fg-muted">Memory only</Text>
          <Tool label={collapsed() ? "Expand" : "Collapse"} quiet onPress={() => collapsed.set(!collapsed())} />
          <Tool label="Close" quiet onPress={() => click("Close")} />
        </View>
        <Show when={!collapsed()}>
        <Scroll contentClass="gap-sm">
        <View class="flex-row flex-wrap items-center gap-xs">
          <Tool label={v().paused ? "Play" : "Pause"} onPress={() => click("Clock")} />
          <Tool label="Step" disabled={!v().paused} tip="Advance one tick while paused" onPress={() => click("Step")} />
          <Tool label={v().picking ? "Picking…" : "Pick"} on={v().picking} tip="Select what is under the next click in the game" onPress={() => click("Pick")} />
          <View class="flex-auto min-w-0 min-h-0" />
          <Tool label="Undo" disabled={!v().canUndo} tip="Undo the last edit (Ctrl+Z)" onPress={() => click("Undo")} />
          <Tool label="Redo" disabled={!v().canRedo} tip="Redo (Ctrl+Shift+Z)" onPress={() => click("Redo")} />
        </View>
        <Tabs label="Inspector view" value={v().tab} onValueChange={(value) => changed("current", value)} class="flex-row flex-wrap">
          <For each={TABS}>
            {(tab) => (
              <Tab
                value={tab()[0]}
                label={tab()[1]}
                class="flex-1 min-w-0 min-h-0"
              >
                <Text>{tab()[1]}</Text>
              </Tab>
            )}
          </For>
        </Tabs>
        <Input
          class="py-1.5 px-2 rounded-field bg-well inset-ring-hairline inset-ring-border text-sm text-fg"
          label={v().hint}
          placeholder={v().hint}
          value={v().filter}
          onChange={(e) => changed("input", e.value)}
        />
        <Show when={v().tab === "entities" || v().tab === "ui"}>
          <Scroll role="tree" label={v().tab === "ui" ? "UI nodes" : "Entities"} class="max-h-art flex-initial min-w-0 min-h-0" contentClass="flex-col" onScroll={tree.onScroll}>
            <View class="flex-none" onLayout={tree.lead} style={{ height: `${tree.range().padStart}px` }} />
            <For each={v().tree.slice(tree.range().start, tree.range().end)} key={(r) => r.id}>
              {(r, localIndex) => (
                <View onLayout={tree.measure(() => tree.range().start + localIndex())} class="flex-row items-center gap-xs flex-none" style={{ paddingStart: `${r().depth}em` }}>
                  <Show when={r().fold !== "leaf"} fallback={<View class="size-icon flex-none" />}>
                    <Button part="button-quiet" size="sm" label={r().label} class="flex-none px-xs" onPress={() => click("Fold", r().id)}>
                      <Chevron open={r().fold === "open"} />
                    </Button>
                  </Show>
                  <Button part="button-quiet" size="sm"
                    role="treeitem"
                    label={r().label}
                    selected={r().selected}
                    data-on={r().selected}
                    data-unnamed={!r().named}
                    class="flex-auto min-w-0 min-h-0 justify-start text-start data-unnamed:text-fg-muted data-on:bg-layer-3 data-on:border-s-thick data-on:border-accent"
                    onPress={() => click("Label", r().id)}
                  >
                    <Text class="truncate">{r().label}</Text>
                  </Button>
                  <Show when={r().children > 0}>
                    <Text class="flex-none px-1 text-xs text-fg-subtle">{r().children}</Text>
                  </Show>
                </View>
              )}
            </For>
            <View class="flex-none" style={{ height: `${tree.range().padEnd}px` }} />
          </Scroll>
          <View class="h-line flex-none bg-border" />
        </Show>
        <Show when={v().tab === "ui"}>
          <View class="flex-col gap-xs">
            <View class="flex-row items-center justify-between gap-xs">
              <Check label="Layout bounds" on={v().bounds} onPress={() => changed("checked", !v().bounds)} />
              <Text class="text-xs font-mono text-fg-subtle whitespace-nowrap">{`${v().tree.length} nodes`}</Text>
            </View>
            <View class="flex-row flex-wrap items-center gap-xs">
              {(["bound", "margin", "border", "padding", "content"] as const).map((kind) => (
                <View class="flex-row items-center gap-1 px-1.5 py-0.5 rounded-sm bg-well">
                  <View class={`size-2 rounded-xs border-2 ${BOX[kind]}`} />
                  <Text class="text-xs text-fg-muted whitespace-nowrap">{kind}</Text>
                </View>
              ))}
            </View>
          </View>
        </Show>
        <Scroll class="pe-md" contentClass="flex-col gap-xs">
          <Show when={v().note !== ""}>
            <Text class="text-sm text-fg-muted">{v().note}</Text>
          </Show>
          <Show when={v().tab === "entities"}>
            <Show when={v().head.id !== ""}>
              <View class="flex-row items-center gap-1">
                <Text class="flex-auto min-w-0 min-h-0 truncate text-sm">{v().head.id}</Text>
                <Text class="text-xs text-fg-subtle">{v().head.raw}</Text>
              </View>
            </Show>
            <Show when={v().prefab.what !== ""}>
              <View class="flex-row items-center gap-1">
                <Text class="flex-auto min-w-0 min-h-0 truncate text-xs text-info">{v().prefab.what}</Text>
                <Tool label="Revert all" quiet disabled={v().prefab.none} tip="Reset live fields to the cooked prefab; source files stay unchanged" onPress={() => click("RevertAll")} />
              </View>
            </Show>
            <For each={v().overrides} key={(o) => o.id}>
              {(o) => (
                <View class="flex-row items-center gap-xs ps-md">
                  <Text class="flex-auto min-w-0 min-h-0 truncate text-sm text-fg-muted">{o().text}</Text>
                  <Tool label="Revert" quiet tip="Reset this live field only; source files stay unchanged" onPress={() => click("Revert", o().id)} />
                </View>
              )}
            </For>
          </Show>
          <For each={v().sections} key={(s) => s.id}>
            {(s) => (
              <View class="flex-col gap-1 flex-none">
                <Button part="button-quiet" size="sm" label={s().name} expanded={s().open} class="justify-start bg-well" onPress={() => click("Section", s().id)}>
                  <Chevron open={s().open} />
                  <Text class="flex-auto min-w-0 min-h-0 truncate">{s().name}</Text>
                </Button>
                <For each={s().fields} key={(f) => f.id}>
                  {(f) => (
                    <View class="flex-col flex-none">
                      <View class="flex-row flex-wrap items-center gap-xs min-h-row">
                        <View data-on={f().mark} class="size-dot-lg flex-none rounded-capsule data-on:bg-fg" />
                        <Text
                          data-override={f().tone === "override"}
                          data-flash={f().tone === "flash"}
                          class="w-action flex-none @max-md/inspector:w-full whitespace-normal text-xs text-fg-muted data-override:text-info data-flash:text-warn"
                          description={f().doc}
                        >
                          {f().name}
                        </Text>
                        <Show when={f().editor === "slider"}>
                          <Slider class="flex-auto" label={f().name} value={f().value} min={f().min} max={f().max} step={f().step} onValueChange={(value) => changed("value", value, f().id)} />
                        </Show>
                        <Show when={f().editor === "check"}>
                          <Check class="flex-auto" label={f().name} on={f().on} onPress={() => changed("checked", !f().on, f().id)} />
                        </Show>
                        <Show when={f().editor === "pick"}>
                          <Select class="flex-auto" label={f().name} value={f().choice} options={f().options.map((value) => ({ value, label: value }))} onValueChange={(value) => changed("current", value, f().id)} />
                        </Show>
                        <Show when={f().editor === "link"}>
                          <Button part="button-quiet" size="sm" role="link" label={f().text} description="Select this entity" class="flex-auto justify-start text-info" onPress={() => click("Link", f().id)}>
                            <Text class="truncate">{f().text}</Text>
                          </Button>
                        </Show>
                        <Show when={f().editor === "value"}>
                          <Text class="flex-auto min-w-0 min-h-0 truncate text-xs text-fg-subtle">{f().text}</Text>
                        </Show>
                        <Show when={f().swatch !== ""}>
                          <View class="size-icon flex-none rounded-control inset-ring-hairline inset-ring-border" style={{ backgroundColor: f().swatch }} />
                        </Show>
                        <For each={f().parts} key={(p) => p.id}>
                          {(p) => (
                            <Input
                              data-narrow={f().editor === "slider"}
                              class="flex-1 min-w-0 min-h-0 py-1 px-1.5 rounded-control bg-well inset-ring-hairline inset-ring-border text-sm text-fg data-narrow:flex-initial min-w-0 min-h-0 data-narrow:w-lg"
                              label={`${f().name} ${p().hint}`}
                              placeholder={p().hint}
                              value={p().text}
                              onChange={(e) => changed("input", e.value, p().id)}
                              {...typing(p().id)}
                            />
                          )}
                        </For>
                      </View>
                      <Show when={f().flash}>
                        <Text class="ps-md text-xs text-warn">changed by the game: a system writes it every tick</Text>
                      </Show>
                    </View>
                  )}
                </For>
              </View>
            )}
          </For>
          <For each={v().lines} key={(l) => l.id}>
            {(l) => (
              <Text data-head={l().kind === "head"} data-muted={l().kind === "muted"} class="flex-none text-xs text-fg data-head:text-sm data-muted:text-fg-muted">{l().text}</Text>
            )}
          </For>
        </Scroll>
        <Show when={v().tab === "entities"}>
          <View class="flex-row flex-wrap items-center gap-xs">
            <Tool label="Move" on={v().mode === "translate"} tip="Move along an axis or a plane (W); Ctrl snaps to 0.5" onPress={() => click("Move")} />
            <Tool label="Rotate" on={v().mode === "rotate"} tip="Turn about an axis or the view (E); Ctrl snaps to 15°" onPress={() => click("Rotate")} />
            <Tool label="Scale" on={v().mode === "scale"} tip="Scale along the entity's own axes, or all from the centre (R); Ctrl snaps to 0.1" onPress={() => click("Scale")} />
            <View class="flex-auto min-w-0 min-h-0" />
            <Tool label={v().space} quiet tip="Move and rotate along the world's axes or the entity's own" onPress={() => click("Space")} />
          </View>
        </Show>
        <View class="flex-row items-center gap-2">
          <Text class="flex-none text-xs text-fg-subtle">{v().clock}</Text>
          <Text class="flex-auto min-w-0 min-h-0 truncate text-sm text-fg-muted">{v().status}</Text>
        </View>
        </Scroll>
        </Show>
      </View>
    </View>
  );
}

inspector.panel = Inspector;
