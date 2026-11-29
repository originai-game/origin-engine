<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="behavior-definePrimitive"></a>
### `definePrimitive`

Defines a component from behaviors (ui-sdk's `definePrimitive`): its options and `state`, the controlled keys it `sync`s, the `api` its behaviors build, and its `slots`, each one part with a role, focus, keys, attrs, presence, press, events and a bind. Answers a `Root` that makes an instance and one component per slot, PascalCase (`slots.item` is `<X.Item>`), each rendering a host element (`render`, a `View` by default) whose look is the slot's token classes followed by the pack's `@Name.slot[.variant]`.

A loadout picker, say: `state` reads `{ value, focused: null }` from its options and `sync: ["value"]` controls it; `api` makes `change = createChange(ctx)` and `roving = createRovingFocus(ctx.store, { keys })` and answers `{ roving, equip: (id) => change("value", id, { reason: "item-press" }) }`; `slots` gives `root: slot({ role: "listbox", use: [roving.group] })` and `item: slot({ role: "option", focus: "roving", use: [roving.item], attrs: (s, p) => ({ selected: s.value === p.key }), variant: …, press: (_, c) => c.api.equip(c.key) })`; `agent: { actions: ["equip"] }`. A game writes `<Loadout.Root label="Loadout"><For …>{(id) => <Loadout.Item id={id()}>…</Loadout.Item>}</For></Loadout.Root>`.

The author's own handler on a part runs before the slot's and stops it by returning `false`; its other props win over the slot's; its `class` comes last. A part keyed by `id` (else `value`) tells parts of one slot apart. A Root with an `id` checkpoints its uncontrolled state.

`import { definePrimitive } from "@origingame/engine/ui"` (behavior, `packages/engine/src/ui/behaviors/primitive.ts`).

```ts
definePrimitive<O extends object, S extends object, A, Slots extends Record<string, SlotDef<S, A, any>>>( def: PrimitiveDef<O, S, A, Slots>, ): Primitive<O, S, A, Slots>
```

`SlotDef`:

| Field | Type | What |
|---|---|---|
| `role?` | `string \| ((state: S, part: PartInfo<A, P>) => string \| undefined) \| undefined` | Its role, which screen readers and the probe read (`option`, `gridcell`), or a function of state. Never in `attrs`. |
| `focus?` | `SlotFocus \| ((state: S, part: PartInfo<A, P>) => SlotFocus) \| undefined` | How it takes focus. A role that takes focus (button, option, tab, slider, gridcell …) needs one. |
| `keys?` | `readonly string[] \| { none: string } \| undefined` | The keys its `on.key` handles, for a role that moves with keys; `{ none }` when another part handles them. |
| `props?` | `{ [K in keyof P]?: "string" \| "number" \| "boolean" \| "list" \| "value" \| "callback" \| "key" } \| undefined` | Each prop its parts take, with its kind, for tools that read parts (the gallery, the probe). |
| `attrs?` | `((state: S, part: PartInfo<A, P>) => HostOut) \| undefined` | Accessibility states and other host props, from state: `label`, `checked`, `selected`, `expanded`, `valueNow` … |
| `state?` | `((state: S, part: PartInfo<A, P>) => Record<string, string \| number \| boolean \| undefined>) \| undefined` | Public state as `data-*` attributes (`{ highlighted: true }` sets `data-highlighted`), which `data-*:` class variants read. |
| `present?` | `((state: S, part: PartInfo<A, P>) => boolean) \| undefined` | Whether the part's element exists now; defaults to always. |
| `press?` | `SlotHandler<S, A, P> \| { none: string } \| undefined` | Activation: a press, which Enter, Space, `confirm`, a screen reader and the probe's `activate` send too. |
| `class?` | `string \| ((state: S, part: PartInfo<A, P>) => string) \| undefined` | Its default classes, written in theme tokens (`flex-row gap-2 rounded-control bg-surface`), or a function of state and the part (a size's padding). The pack's `@Name.slot[.variant]` follows them, then the author's `class`, so a pack restyles the slot and the author has the last word. Only a literal is what `og check` resolves. |
| `pack?` | `string \| undefined` | The pack slot it is dressed by, when not its key: the `root` of a button is `@Button.plate` with `pack: "plate"`. A dotted name dresses it as another component's slot every pack already draws (`pack: "Slot.frame"`, `"Row.frame"` with variant `selected`), so a composed component takes each pack's look with no slot of its own. A literal, which `og check` and packs read. |
| `variant?` | `((state: S, part: PartInfo<A, P>) => string \| undefined) \| undefined` | The pack variant now (`equipped`, `locked`), or undefined for the slot's base. |
| `variants?` | `readonly string[] \| undefined` | The variants `variant` can answer, for `og check` and the gallery. |
| `use?` | `readonly (SlotPiece<S, any, any> \| undefined)[] \| ((api: A) => readonly (SlotPiece<S, any, any> \| undefined)[]) \| undefined` | Behaviors' pieces, merged under the slot's own props and handlers. A behavior made per instance in `api` is reached through it: `use: (api) => [api.roving.item]`. |
| `render?` | `PartElement \| undefined` | The host element; a `View` by default. |
| `bind?` | `((node: UiNode, part: PartInfo<A, P>) => (() => void) \| void) \| undefined` | Runs once the part's node exists (naming it for an anchor, a spotlight); return a cleanup. |

`PrimitiveDef`:

| Field | Type | What |
|---|---|---|
| `name` | `string` | Its name, a literal: packs override its slots as `@Name.slot`, `og check` reads it. |
| `options?` | `{ [K in keyof NoInfer<O>]?: "string" \| "number" \| "boolean" \| "list" \| "value" \| "callback" } \| undefined` | Its options and their kinds (ui-sdk's `options`): what the Root takes as the primitive's, never forwarded to the root part as host props (a checkbox's `checked` option is not the `checked` its slot reports while indeterminate). Tools read the kinds. |
| `state` | `(options: O) => S` | The state at first, from the options. Checkpoint serialization validates its data at runtime. |
| `sync?` | `readonly (keyof O & keyof S & string)[] \| ((options: O) => Partial<S>) \| undefined` | The controlled options: keys whose option, when given, is the state (`value`, `open`); or a function mapping options onto state (a `disabled` copied for every part). A change to a controlled key reaches `on<Key>Change` and waits for the game to pass the value back. |
| `api` | `(context: PrimitiveContext<O, S>) => A` | Builds the api from the context: behaviors are created here. |
| `slots` | `(slot: SlotFactory<S, A>) => Slots` | The slots, built with `slot`. |
| `agent?` | `AgentSpec<A> \| undefined` | What an agent may do with it. |
