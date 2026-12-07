// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/kernel/{primitive,primitive-types,part,store}.ts.
// The design is ui-sdk's (options, state, api, slots; a slot's role, focus,
// keys, attrs, presence, press, events and bind); the DOM is replaced by the
// engine's host elements: a slot writes host props og-ui lays out,
// focuses and hit-tests, and hears the events it fires at the tick boundary.

import type { World } from "@origingame/engine";
import { uiReactor } from "../../runtime/world.ts";
import { RendererContext, element, insert, spread } from "../rt.ts";
import { type Accessor, createContext, createMemo, createSignal, onCleanup, provide, untrack, useContext } from "../signals.ts";
import type { HostProps, UiChild, UiEvent, UiNode } from "../types.ts";
import { type ChangeSource, withSource } from "./change.ts";

/** A primitive's state: read it by calling it (tracked), `peek` untracked, `set` a patch. */
export interface Store<S extends object> {
  (): S;
  /** The state now, without subscribing. */
  peek(): S;
  /** Writes a patch (or a function of the state giving one) to the uncontrolled state. */
  set(patch: Partial<S> | ((state: S) => Partial<S>)): void;
}

/** What a primitive's `api` function receives. */
export interface PrimitiveContext<O extends object, S extends object> {
  /** The instance's id: its `id` option, else the primitive's name and a count. */
  readonly id: string;
  /** The primitive's name. */
  readonly name: string;
  /** The world of the mount. */
  readonly world: World;
  /** The options now (tracked): the Root's props. */
  readonly options: Accessor<O>;
  /** The instance's state. */
  readonly store: Store<S>;
}

/** What a slot's `attrs`, `state`, `present`, `variant`, `role` and pieces' `host` read about a part. */
export interface PartInfo<A, P> {
  /** The instance's id; build ids from it, such as `${id}-list`. */
  readonly id: string;
  /** The part's key: its `id` prop, else its `value`, else "". Tells parts of one slot apart. */
  readonly key: string;
  /** The part's props, as rendered now. */
  readonly props: P;
  /** What `api` returned. */
  readonly api: A;
}

/** What a slot's handlers receive beside the event. */
export interface SlotContext<S extends object, A, P> extends PartInfo<A, P> {
  /** The state as the event finds it (untracked). */
  readonly state: S;
  readonly store: Store<S>;
  /** The part's host node. */
  readonly node: UiNode;
  readonly world: World;
}

/**
 * A slot's handler. Returning `false` stops the handlers after it: the
 * author's own handler on the part runs first, so it can refuse the slot's.
 */
export type SlotHandler<S extends object, A, P> = (e: UiEvent, c: SlotContext<S, A, P>) => void | boolean;

/** The engine events a slot hears, by the host prop they come from (`press` is `onPress`). */
export interface SlotEvents<S extends object, A, P> {
  press?: SlotHandler<S, A, P>;
  tap?: SlotHandler<S, A, P>;
  key?: SlotHandler<S, A, P>;
  focus?: SlotHandler<S, A, P>;
  blur?: SlotHandler<S, A, P>;
  change?: SlotHandler<S, A, P>;
  pointerDown?: SlotHandler<S, A, P>;
  pointerMove?: SlotHandler<S, A, P>;
  pointerEnter?: SlotHandler<S, A, P>;
  pointerLeave?: SlotHandler<S, A, P>;
  pointerUp?: SlotHandler<S, A, P>;
  wheel?: SlotHandler<S, A, P>;
  longPress?: SlotHandler<S, A, P>;
  hold?: SlotHandler<S, A, P>;
  dragStart?: SlotHandler<S, A, P>;
  dragMove?: SlotHandler<S, A, P>;
  dragEnd?: SlotHandler<S, A, P>;
  drop?: SlotHandler<S, A, P>;
  pinch?: SlotHandler<S, A, P>;
  rotate?: SlotHandler<S, A, P>;
  swipe?: SlotHandler<S, A, P>;
  contextMenu?: SlotHandler<S, A, P>;
  scroll?: SlotHandler<S, A, P>;
  layout?: SlotHandler<S, A, P>;
  /** Input actions where focus is (`confirm`, `back`, `details`, a game's own), by name. */
  action?: Record<string, SlotHandler<S, A, P>>;
}

/** Host props a slot or a behavior's piece writes: roles, a11y states, focus groups, `data-*`. */
export type HostOut = { [K in keyof HostProps]?: HostProps[K] } & Record<string, unknown>;

/**
 * What a behavior hands a slot (ui-sdk's slot pieces): host props as a
 * function of the state, and handlers. A slot lists pieces in `use`; their
 * props merge in order under the slot's own, their handlers run in order
 * before the slot's.
 */
export interface SlotPiece<S extends object, A, P> {
  host?: ((state: S, part: PartInfo<A, P>) => HostOut) | undefined;
  on?: SlotEvents<S, A, P> | undefined;
}

/** The host element a part renders. */
export type PartElement = "view" | "text" | "scroll" | "image" | "icon" | "input";

/** How a part takes focus: `self` (a Tab stop of its own), `roving` (a member of its group's one stop), or `{ none }` with the reason another part takes it. */
export type SlotFocus = "self" | "roving" | { none: string };

/** One part of a primitive (ui-sdk's `SlotDefinition`): how its element renders, reacts and binds. Every field is optional. */
export interface SlotDef<S extends object, A, P> extends SlotPiece<S, A, P> {
  /** Its role, which screen readers and the probe read (`option`, `gridcell`), or a function of state. Never in `attrs`. */
  role?: string | ((state: S, part: PartInfo<A, P>) => string | undefined) | undefined;
  /** How it takes focus. A role that takes focus (button, option, tab, slider, gridcell …) needs one. */
  focus?: SlotFocus | ((state: S, part: PartInfo<A, P>) => SlotFocus) | undefined;
  /** The keys its `on.key` handles, for a role that moves with keys; `{ none }` when another part handles them. */
  keys?: readonly string[] | { none: string } | undefined;
  /** Each prop its parts take, with its kind, for tools that read parts (the gallery, the probe). */
  props?: { [K in keyof P]?: "string" | "number" | "boolean" | "list" | "value" | "callback" | "key" } | undefined;
  /** Accessibility states and other host props, from state: `label`, `checked`, `selected`, `expanded`, `valueNow` … */
  attrs?: ((state: S, part: PartInfo<A, P>) => HostOut) | undefined;
  /** Public state as `data-*` attributes (`{ highlighted: true }` sets `data-highlighted`), which `data-*:` class variants read. */
  state?: ((state: S, part: PartInfo<A, P>) => Record<string, string | number | boolean | undefined>) | undefined;
  /** Whether the part's element exists now; defaults to always. */
  present?: ((state: S, part: PartInfo<A, P>) => boolean) | undefined;
  /** Activation: a press, which Enter, Space, `confirm`, a screen reader and the probe's `activate` send too. */
  press?: SlotHandler<S, A, P> | { none: string } | undefined;
  /**
   * Its default classes, written in theme tokens (`flex-row gap-2
   * rounded-control bg-layer-1`), or a function of state and the part (a
   * size's padding). The pack's `@Name.slot[.variant]` follows them, then
   * the author's `class`, so a pack restyles the slot and the author has
   * the last word. Only a literal is what `og check` resolves.
   */
  class?: string | ((state: S, part: PartInfo<A, P>) => string) | undefined;
  /**
   * The pack slot it is dressed by, when not its key: the `root` of a
   * button is `@Button.plate` with `pack: "plate"`. A dotted name dresses
   * it as another component's slot every pack already draws
   * (`pack: "Slot.frame"`, `"Row.frame"` with variant `selected`), so a
   * composed component takes each pack's look with no slot of its own. A
   * literal, which `og check` and packs read.
   */
  pack?: string | undefined;
  /** The pack variant now (`equipped`, `locked`), or undefined for the slot's base. */
  variant?: ((state: S, part: PartInfo<A, P>) => string | undefined) | undefined;
  /** The variants `variant` can answer, for `og check` and the gallery. */
  variants?: readonly string[] | undefined;
  /**
   * Behaviors' pieces, merged under the slot's own props and handlers. A
   * behavior made per instance in `api` is reached through it:
   * `use: (api) => [api.roving.item]`.
   */
  use?: readonly (SlotPiece<S, any, any> | undefined)[] | ((api: A) => readonly (SlotPiece<S, any, any> | undefined)[]) | undefined;
  /** The host element; a `View` by default. */
  render?: PartElement | undefined;
  /** Runs once the part's node exists (naming it for an anchor, a spotlight); return a cleanup. */
  bind?: ((node: UiNode, part: PartInfo<A, P>) => (() => void) | void) | undefined;
}

/** The `slot` helper `slots` receives: it types a slot's props from its definition. */
export type SlotFactory<S extends object, A> = <P extends object = {}>(def: SlotDef<S, A, P>) => SlotDef<S, A, P>;

/** What `og check` and the style gallery read of a primitive's slot. */
export interface SlotInfo {
  /** Its pack slot: `pack`, else its key; with a dot, another component's slot it is dressed as. */
  readonly slot: string;
  /** Its default classes. */
  readonly default: string;
  /** The variants it declares. */
  readonly variants: readonly string[];
  readonly role: string | undefined;
}

/** What agents may do with a primitive (ui-sdk's `agent` key), published as the root's semantic actions. */
export interface AgentSpec<A> {
  /** The api methods an agent may call, as a person would; an accessor publishes only those available now. */
  actions?: readonly (keyof A & string)[] | ((api: A) => readonly (keyof A & string)[]) | undefined;
  /** Its value is always one of its items: a step naming another is refused. */
  closed?: boolean | undefined;
  /** Its items, when they are not its parts: `{ value, label }`. */
  items?: ((api: A) => readonly { value: string; label: string }[]) | undefined;
  /** Its value must never be read back (a PIN). */
  secret?: boolean | undefined;
  /**
   * The api method the probe's `select` calls when no option inside it
   * has the asked name (a closed list): given the item's value, matched
   * by `items`' label or value ignoring case. Default `"select"`.
   */
  select?: (keyof A & string) | undefined;
  /** The argument's kind when not text: `number`, `boolean`, or `point` (two finite numbers, `"x y"`, passed as `[x, y]`). Invalid arguments call no method. */
  args?: Readonly<Record<string, "number" | "boolean" | "point">> | undefined;
}

/** The options every primitive's Root takes beside its own. */
export interface RootOptions<A> {
  /**
   * A stable id. With one, the uncontrolled state is a checkpointed
   * presentation store (scope `og.primitive`), so a snapshot, a restore
   * and a replay carry it; the probe's `#<id>` selector names its root.
   */
  id?: string | undefined;
  /** A controller from `createController`, to call the api from outside. */
  controller?: { connect(api: A | undefined): void } | undefined;
}

/** Props every part takes beside its slot's: classes after the pack's, children, and any host prop or handler, which runs before the slot's. */
export type PartProps = HostProps & { id?: string | undefined; value?: unknown };

/** A mounted primitive (what `use` returns): its api, state, and each slot's host props for a host element of the author's own. */
export interface Instance<S extends object, A> {
  readonly id: string;
  readonly api: A;
  readonly state: Accessor<S>;
  /** A part as a component of the author's: `<View {...inst.part("item", { id })}>`. */
  part(slot: string, props?: PartProps & Record<string, unknown>): UiChild;
}

type PropsOfSlot<D> = D extends SlotDef<any, any, infer P> ? P : {};

type PartComponents<Slots> = {
  [K in Exclude<keyof Slots & string, "root"> as Capitalize<K>]: (props: PropsOfSlot<Slots[K]> & PartProps) => UiChild;
};

/** What `definePrimitive` answers: its Root, one component per slot (PascalCase), and what tools read. */
export type Primitive<O extends object, S extends object, A, Slots> = PartComponents<Slots> & {
  readonly name: string;
  /** Every slot, its default classes and variants: what `og check` resolves and a pack overrides. */
  readonly slots: readonly SlotInfo[];
  readonly agent: AgentSpec<A> | undefined;
  /** Makes the instance and renders the `root` slot around its children (or only them, without one). */
  readonly Root: (props: O & RootOptions<A> & PartProps) => UiChild;
  /** Makes the instance headless, for parts rendered with `instance.part`. */
  use(options: Accessor<O & RootOptions<A>>): Instance<S, A>;
};

/** A primitive's definition (ui-sdk's `definePrimitive` argument). */
export interface PrimitiveDef<O extends object, S extends object, A, Slots extends Record<string, SlotDef<S, A, any>>> {
  /** Its name, a literal: packs override its slots as `@Name.slot`, `og check` reads it. */
  name: string;
  /**
   * Its options and their kinds (ui-sdk's `options`): what the Root takes
   * as the primitive's, never forwarded to the root part as host props
   * (a checkbox's `checked` option is not the `checked` its slot reports
   * while indeterminate). Tools read the kinds.
   */
  options?: { [K in keyof NoInfer<O>]?: "string" | "number" | "boolean" | "list" | "value" | "callback" } | undefined;
  /** The state at first, from the options. Checkpoint serialization validates its data at runtime. */
  state: (options: O) => S;
  /**
   * The controlled options: keys whose option, when given, is the state
   * (`value`, `open`); or a function mapping options onto state (a
   * `disabled` copied for every part). A change to a controlled key reaches
   * `on<Key>Change` and waits for the game to pass the value back.
   */
  sync?: readonly (keyof O & keyof S & string)[] | ((options: O) => Partial<S>) | undefined;
  /** Builds the api from the context: behaviors are created here. */
  api: (context: PrimitiveContext<O, S>) => A;
  /** The slots, built with `slot`. */
  slots: (slot: SlotFactory<S, A>) => Slots;
  /** What an agent may do with it. */
  agent?: AgentSpec<A> | undefined;
}

const EVENT_PROPS: Record<Exclude<keyof SlotEvents<object, unknown, unknown>, "action">, string> = {
  press: "onPress", tap: "onTap", key: "onKey", focus: "onFocus", blur: "onBlur", change: "onChange",
  pointerDown: "onPointerDown", pointerMove: "onPointerMove", pointerUp: "onPointerUp", wheel: "onWheel",
  pointerEnter: "onPointerEnter", pointerLeave: "onPointerLeave",
  longPress: "onLongPress", hold: "onHold", dragStart: "onDragStart", dragMove: "onDragMove", dragEnd: "onDragEnd",
  drop: "onDrop", pinch: "onPinch", rotate: "onRotate", swipe: "onSwipe", contextMenu: "onContextMenu", scroll: "onScroll",
  layout: "onLayout",
};

/** The host props a part forwards from its author's props; others (a slot's own props, the Root's options) stay out of the tree. */
const HOST_KEYS = new Set(("class material classList style ref onPress onTap onPointerDown onPointerMove onPointerEnter onPointerLeave onPointerUp onWheel onFocus onBlur onKey keys onChange " +
  "onLongPress onHold hold autofocus focusGroup focusMemory focusRoving focusCursor focusNextUp focusNextDown focusNextLeft focusNextRight draggable dropTarget dropAccept onDragStart onDragMove onDragEnd onDrop onPinch " +
  "onRotate onSwipe onContextMenu onScroll onLayout onArrive onCue onAgent agentActions agentId scrollbar touchStick floatingStick touchLook touchPad touchButton touchAim touchCancel deadZone knob onAction disabled required " +
  "tabIndex glyph sound exitSound haptic cue cueKey trauma revealChars charFx role label description checked pressed selected expanded busy invalid current hidden modal level live " +
  "valueMin valueMax valueNow valueText wipe wipeStart wipeCcw anchor anchorPin anchorPlacement anchorOffset anchorFlip anchorMatchWidth anchorConstrainSize anchorSafeArea flyTo flyTime flyDelay flyArc lift occlusion worldSize worldNormal declutter priority clamp clampMargin edgeRotate scaleAt scaleMin " +
  "scaleMax maxDistance lod name spotlight src ruby placeholder type inputMode autoComplete secret multiline rows maxLength readOnly").split(" "));

const counts = new WeakMap<object, Map<string, number>>();

/** The source a slot's handler runs its changes as. */
function sourceOf(e: UiEvent): ChangeSource {
  return (e as { agent?: boolean }).agent ? "agent" : "input";
}

const kebab = (s: string) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

function keyOf(props: Record<string, unknown>): string {
  const id = props.id ?? props.value;
  return id === undefined || id === null ? "" : String(id);
}

interface Built<S extends object, A> {
  id: string;
  name: string;
  agent: AgentSpec<A> | undefined;
  api: A;
  store: Store<S>;
  world: World;
  slots: Record<string, SlotDef<S, A, any>>;
}

function makeStore<O extends object, S extends object>(
  def: PrimitiveDef<O, S, any, any>,
  options: Accessor<O & RootOptions<unknown>>,
  world: World,
  id: string,
  persist: boolean,
): Store<S> {
  const initial = untrack(() => def.state(options()));
  const local = createSignal<S>(initial, { equals: false });
  if (persist) {
    const stored = uiReactor(world as unknown as { readonly id: number }).scope("og.primitive").writable<S>(id, initial);
    let writing = false;
    onCleanup(stored.subscribe((value) => {
      if (!writing && value !== undefined) local.set(value);
    }));
    const set = local.set;
    local.set = (value: S) => {
      set(value);
      writing = true;
      try { stored.set(value); } finally { writing = false; }
    };
  }
  const sync = def.sync;
  const merged = createMemo<S>(() => {
    const own = local();
    if (!sync) return own;
    const o = options();
    if (typeof sync === "function") return { ...own, ...sync(o) };
    let out: S | undefined;
    for (const key of sync) {
      const v = (o as Record<string, unknown>)[key];
      if (v !== undefined) (out ??= { ...own })[key as keyof S] = v as S[keyof S];
    }
    return out ?? own;
  });
  const store = (() => merged()) as Store<S>;
  store.peek = () => untrack(merged);
  store.set = (patch) => {
    const now = untrack(local);
    const p = typeof patch === "function" ? patch(store.peek()) : patch;
    let changed = false;
    for (const k of Object.keys(p) as (keyof S)[]) if (!Object.is(now[k], p[k])) changed = true;
    if (changed) local.set({ ...now, ...p });
  };
  return store;
}

/** The host props, handlers and classes of one part, followed. */
function renderPart<S extends object, A>(inst: Built<S, A>, slotName: string, user: Record<string, unknown>, options?: object): UiChild {
  const def = inst.slots[slotName];
  if (!def) throw new Error(`og.ui: ${inst.name} has no slot "${slotName}"`);
  const info: PartInfo<A, Record<string, unknown>> = {
    id: inst.id,
    get key() { return keyOf(user); },
    props: user,
    api: inst.api,
  };
  const pieces = (typeof def.use === "function" ? def.use(inst.api) : (def.use ?? [])).filter((p): p is SlotPiece<S, A, any> => p !== undefined);
  const build = (): UiNode => {
    const node = element(def.render ?? "view");
    const ctx = (): SlotContext<S, A, Record<string, unknown>> => ({
      id: inst.id, key: keyOf(user), props: user, api: inst.api, state: inst.store.peek(), store: inst.store, node, world: inst.world,
    });
    const run = (e: UiEvent, userHandler: unknown, handlers: (SlotHandler<S, A, any> | undefined)[]) => {
      withSource(sourceOf(e), () => {
        if (typeof userHandler === "function" && (userHandler as (e: UiEvent) => unknown)(e) === false) return;
        const c = ctx();
        for (const h of handlers) if (h && h(e, c) === false) return;
      });
    };
    // Stable handlers: one per event, reading the slot's and the author's at dispatch.
    const handlers: Record<string, (e: UiEvent) => void> = {};
    for (const [event, propName] of Object.entries(EVENT_PROPS) as [keyof typeof EVENT_PROPS, string][]) {
      const own = [...pieces.map((p) => p.on?.[event]), def.on?.[event], event === "press" && typeof def.press === "function" ? def.press : undefined];
      if (own.some(Boolean)) handlers[propName] = (e) => run(e, user[propName], own);
    }
    const ownActions = new Map<string, (SlotHandler<S, A, any> | undefined)[]>();
    for (const p of [...pieces, def]) {
      for (const [name, h] of Object.entries(p.on?.action ?? {})) {
        let list = ownActions.get(name);
        if (!list) ownActions.set(name, (list = []));
        list.push(h);
      }
    }
    // The root publishes what an agent may call; the probe's semantic actions reach the api as the agent's.
    const spec = inst.agent;
    const actions = (): readonly string[] => typeof spec?.actions === "function" ? spec.actions(inst.api) : spec?.actions ?? [];
    const agentNames = () => slotName === "root" && spec ? [...new Set([...actions(), ...(spec.select || spec.items ? ["select"] : [])])] : [];
    const onAgent = (e: UiEvent) => withSource("agent", () => {
      if (!agentNames().includes(e.key)) return;
      const api = inst.api as Record<string, unknown>;
      let method = e.key;
      const kind = spec?.args?.[e.key];
      let arg: unknown = kind === "number" ? Number(e.value) : kind === "boolean" ? e.value === "true" : e.value;
      if (kind === "number" && (e.value.trim() === "" || !Number.isFinite(arg))) return;
      if (kind === "boolean" && e.value !== "true" && e.value !== "false") return;
      if (kind === "point") {
        const [x, y, ...rest] = e.value.trim().split(/\s+/).map(Number);
        if (x === undefined || y === undefined || rest.length || !Number.isFinite(x) || !Number.isFinite(y)) return;
        arg = [x, y];
      }
      if (e.key === "select" && !actions().includes("select")) {
        method = spec?.select ?? "select";
        const want = e.value.toLowerCase();
        const item = spec?.items?.(inst.api).find((i) => i.label.toLowerCase() === want || i.value.toLowerCase() === want);
        if (!item) return;
        arg = item.value;
      }
      const fn = api[method];
      if (typeof fn === "function") (fn as (...a: unknown[]) => unknown).call(api, ...(e.value === "" && method === e.key ? [] : [arg]));
    });
    const actionCache = new Map<string, (e: UiEvent) => void>();
    const actionOf = (name: string) => {
      let h = actionCache.get(name);
      if (!h) {
        h = (e) => run(e, (user.onAction as Record<string, unknown> | undefined)?.[name], ownActions.get(name) ?? []);
        actionCache.set(name, h);
      }
      return h;
    };
    const host = createMemo<Record<string, unknown>>(() => {
      const s = inst.store();
      const out: Record<string, unknown> = {};
      const classes: unknown[] = [];
      const merge = (props: Record<string, unknown>) => {
        const { class: c, ...rest } = props;
        if (c) classes.push(c);
        Object.assign(out, rest);
      };
      for (const p of pieces) if (p.host) merge(p.host(s, info));
      const role = typeof def.role === "function" ? def.role(s, info) : def.role;
      if (role !== undefined) out.role = role;
      const focus = typeof def.focus === "function" ? def.focus(s, info) : def.focus;
      if (focus === "self" || focus === "roving") out.tabIndex ??= 0;
      if (Array.isArray(def.keys)) out.keys = [...new Set([...String(out.keys ?? "").split(" ").filter(Boolean), ...def.keys])].join(" ");
      if (def.attrs) merge(def.attrs(s, info));
      if (def.state) {
        for (const [k, v] of Object.entries(def.state(s, info))) out[`data-${kebab(k)}`] = v === false ? undefined : v;
      }
      // The author's props win over the slot's, except the handlers (composed) and the class (appended).
      // By key, never Object.entries: reading `children` would build the author's JSX children again, a copy never inserted.
      for (const k of Object.keys(user)) {
        if (k === "children" || k === "class" || k === "onAction" || handlers[k] || (options && k in options)) continue;
        const v = user[k];
        const host = HOST_KEYS.has(k) || k.startsWith("data-") || (k === "value" && def.render === "input");
        if (host && v !== undefined) out[k] = v;
      }
      const variant = def.variant?.(s, info);
      const packSlot = def.pack ?? slotName;
      const base = packSlot.includes(".") ? packSlot : `${inst.name}.${packSlot}`;
      const token = variant ? `@${base}.${variant}` : `@${base}`;
      const own = typeof def.class === "function" ? def.class(s, info) : def.class;
      out.class = [own, token, ...classes, user.class].filter(Boolean).join(" ");
      for (const [k, h] of Object.entries(handlers)) out[k] = h;
      if (slotName === "root") out.agentId = inst.id;
      const namesNow = agentNames();
      if (slotName === "root" && spec) {
        out.agentActions = namesNow.join(" ");
        out.onAgent = onAgent;
      }
      const names = new Set([...ownActions.keys(), ...Object.keys((user.onAction as object | undefined) ?? {})]);
      if (names.size) out.onAction = Object.fromEntries([...names].map((n) => [n, actionOf(n)]));
      return out;
    });
    spread(node, new Proxy({} as Record<string, unknown>, {
      get: (_, k) => host()[k as string],
      has: (_, k) => k in host(),
      ownKeys: () => Reflect.ownKeys(host()),
      getOwnPropertyDescriptor: (_, k) => (k in host() ? { enumerable: true, configurable: true } : undefined),
    }), true);
    insert(node, () => user.children);
    if (def.bind) {
      const done = untrack(() => def.bind!(node, info));
      if (done) onCleanup(done);
    }
    return node;
  };
  if (!def.present) return untrack(build);
  const present = createMemo(() => def.present!(inst.store(), info));
  return createMemo(() => (present() ? untrack(build) : null)) as unknown as UiChild;
}

/**
 * Defines a component from behaviors (ui-sdk's `definePrimitive`): its
 * options and `state`, the controlled keys it `sync`s, the `api` its
 * behaviors build, and its `slots`, each one part with a role, focus,
 * keys, attrs, presence, press, events and a bind. Answers a `Root` that
 * makes an instance and one component per slot, PascalCase
 * (`slots.item` is `<X.Item>`), each rendering a host element (`render`,
 * a `View` by default) whose look is the slot's token classes followed by
 * the pack's `@Name.slot[.variant]`.
 *
 * A loadout picker, say: `state` reads `{ value, focused: null }` from its
 * options and `sync: ["value"]` controls it; `api` makes `change =
 * createChange(ctx)` and `roving = createRovingFocus(ctx.store, { keys })`
 * and answers `{ roving, equip: (id) => change("value", id, { reason:
 * "item-press" }) }`; `slots` gives `root: slot({ role: "listbox", use:
 * [roving.group] })` and `item: slot({ role: "option", focus: "roving",
 * use: [roving.item], attrs: (s, p) => ({ selected: s.value === p.key }),
 * variant: …, press: (_, c) => c.api.equip(c.key) })`; `agent: { actions:
 * ["equip"] }`. A game writes `<Loadout.Root label="Loadout"><For …>{(id)
 * => <Loadout.Item id={id()}>…</Loadout.Item>}</For></Loadout.Root>`.
 *
 * The author's own handler on a part runs before the slot's and stops it
 * by returning `false`; its other props win over the slot's; its `class`
 * comes last. A part keyed by `id` (else `value`) tells parts of one slot
 * apart. A Root with an `id` checkpoints its uncontrolled state.
 */
export function definePrimitive<O extends object, S extends object, A, Slots extends Record<string, SlotDef<S, A, any>>>(
  def: PrimitiveDef<O, S, A, Slots>,
): Primitive<O, S, A, Slots> {
  const slotFactory: SlotFactory<S, A> = (d) => d;
  const slots = def.slots(slotFactory) as Record<string, SlotDef<S, A, any>>;
  const InstanceContext = createContext<Built<S, A> | null>(null);
  const make = (options: Accessor<O & RootOptions<A>>): Built<S, A> => {
    const ui = useContext(RendererContext);
    if (!ui) throw new Error(`og.ui: <${def.name}.Root> is made inside a mount`);
    const world = ui.world;
    const given = untrack(() => options().id);
    let id = given;
    if (!id) {
      let map = counts.get(ui);
      if (!map) counts.set(ui, (map = new Map()));
      const n = (map.get(def.name) ?? 0) + 1;
      map.set(def.name, n);
      id = `${def.name}-${n}`;
    }
    const store = makeStore(def, options, world, id, given !== undefined);
    const api = untrack(() => def.api({ id: id!, name: def.name, world, options, store }));
    const controller = untrack(() => options().controller);
    if (controller) {
      controller.connect(api);
      onCleanup(() => controller.connect(undefined));
    }
    return { id, name: def.name, agent: def.agent, api, store, world, slots };
  };
  const partOf = (slot: string) => (props: Record<string, unknown>): UiChild => {
    const inst = useContext(InstanceContext);
    if (!inst) throw new Error(`og.ui: <${def.name}.${slot[0]!.toUpperCase()}${slot.slice(1)}> is used inside <${def.name}.Root>`);
    return renderPart(inst, slot, props);
  };
  const Root = (props: O & RootOptions<A> & PartProps): UiChild => {
    const inst = make(() => props);
    return provide(InstanceContext, inst, () => (slots.root ? renderPart(inst, "root", props as Record<string, unknown>, def.options) : props.children));
  };
  const out: Record<string, unknown> = {
    name: def.name,
    agent: def.agent,
    slots: Object.entries(slots).map(([slot, d]) => ({
      slot: d.pack ?? slot,
      default: typeof d.class === "string" ? d.class : "",
      variants: d.variants ?? [],
      role: typeof d.role === "string" ? d.role : undefined,
    })),
    Root,
    use(options: Accessor<O & RootOptions<A>>): Instance<S, A> {
      const inst = make(options);
      return {
        id: inst.id,
        api: inst.api,
        state: inst.store,
        part: (slot, props) => provide(InstanceContext, inst, () => renderPart(inst, slot, (props ?? {}) as Record<string, unknown>)),
      };
    },
  };
  for (const slot of Object.keys(slots)) {
    if (slot === "root") continue;
    out[slot[0]!.toUpperCase() + slot.slice(1)] = partOf(slot);
  }
  return out as Primitive<O, S, A, Slots>;
}
