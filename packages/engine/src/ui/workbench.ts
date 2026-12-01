// Development host for isolated UI fixtures. No game entry or simulation systems run here.
import type { World } from "@origingame/engine";
import { color, og } from "../index.ts";
import { uiReactor } from "../runtime/world.ts";
import { boundHost } from "../runtime/host.ts";
import { rt } from "../runtime/state.ts";
import { encodeWire } from "../runtime/wire.ts";
import { batch, createMemo, createSignal, mount, untrack, type UiChild } from "./index.ts";

type Data = Record<string, any>;
export interface FixtureModule extends Data { fixtures?: Data; mocks?: Data }
export interface WorkbenchEntry { name: string; file: string; mock_file?: string; props: Array<{ name: string; ty: string; optional: boolean; doc: string }>; fixtures: string[]; mocks: string[] }
interface State { component: number; fixture: string; mock: string; props: Data }
let entries: WorkbenchEntry[] = [];
let modules: FixtureModule[] = [];
let world: World | undefined;
let device = "keyboardMouse";
let viewport: { width: number; height: number; safeArea: { top: number; right: number; bottom: number; left: number } } | undefined;
const selection = createSignal<State>({ component: 0, fixture: "", mock: "", props: {} });
const actions: Array<{ name: string; args: unknown[] }> = [];
function log(name: string, ...args: unknown[]): void {
  actions.push({ name, args: args.map(value => {
    try { return JSON.parse(JSON.stringify(value)); } catch { return String(value); }
  }) });
  if (actions.length > 200) actions.shift();
}
function stores(values: Data): void {
  if (!world) return;
  const reactor = uiReactor(world as World & { id: number });
  batch(() => {
    for (const [path, value] of Object.entries(values)) {
      const slash = path.lastIndexOf("/");
      if (slash < 1) throw new Error(`mock store must be scope/id: ${path}`);
      const scope = path.slice(0, slash), id = path.slice(slash + 1);
      const store = reactor.scopes.get(scope)?.stores.get(id);
      if (store) {
        const result = reactor.write(store, value);
        if (!result.ok) throw new Error(result.reason);
      } else reactor.scope(scope).writable(id, value);
    }
  });
}
function choose(next: Partial<State>): void {
  const value = { ...selection(), ...next };
  const entry = entries[value.component];
  if (!entry) throw new Error("unknown workbench component");
  if (next.component !== undefined) {
    value.fixture = entry.fixtures[0] ?? "";
    value.mock = "";
    value.props = {};
  }
  const module = modules[value.component]!;
  const mock = module.mocks?.[value.mock] ?? {};
  if (next.component !== undefined || next.mock !== undefined) device = mock.device ?? device;
  if (next.component !== undefined || next.mock !== undefined) stores(mock.stores ?? {});
  selection.set(value);
}
export function defineWorkbench(catalogue: WorkbenchEntry[], loaded: FixtureModule[]): void {
  const selected = selection(), previous = entries[selected.component];
  const at = previous ? catalogue.findIndex(e => e.file === previous.file && e.name === previous.name) : 0;
  entries = catalogue;
  modules = loaded;
  selection.set(at < 0 ? { component: 0, fixture: catalogue[0]?.fixtures[0] ?? "", mock: "", props: {} } : { ...selected, component: at });
}
function Preview(): UiChild {
  const selected = createMemo(() => { const e = entries[selection().component]; return e ? `${e.file}:${e.name}` : ""; });
  // selection remains reactive while each fixture's own controls keep ordinary local signals.
  const supplied = () => {
    const state = selection(), module = modules[state.component];
    return { ...module?.fixtures?.[state.fixture], ...module?.mocks?.[state.mock]?.props, ...state.props };
  };
  const props = new Proxy({}, { get(_, key) {
    if (key === "world") return mockedWorld;
    if (typeof key === "string" && key.startsWith("on")) return (...args: unknown[]) => {
      log(key, ...args.map(arg => arg && typeof arg === "object" && "world" in arg ? { ...arg, world: undefined } : arg));
      const callback = supplied()[key];
      return typeof callback === "function" ? callback(...args) : undefined;
    };
    return supplied()[key as string];
  }, ownKeys() {
    return [...new Set([...Object.keys(supplied()), "world", ...(entries[selection().component]?.props.filter(p => p.name.startsWith("on")).map(p => p.name) ?? [])])];
  }, getOwnPropertyDescriptor() {
    return { enumerable: true, configurable: true };
  } });
  return createMemo(() => {
    selected();
    return untrack(() => {
      const at = selection().component, entry = entries[at], Component = entry && modules[at]?.[entry.name];
      return Component ? Component(props) : null;
    });
  }) as UiChild;
}
let mockedWorld: World;
export function startWorkbench(real: World): void {
  world = real;
  const host = boundHost()!;
  // Install a mock Host ABI, not a second UI renderer. Glyphs still use the engine's resolver.
  rt.host = { ...host, abi: new Proxy(host.abi, { get(target, key) {
    if (key === "og_input_intent") return (...args: unknown[]) => { log("input.intent", ...args.slice(1)); return encodeWire({ ok: true, value: null }); };
    if (key === "og_input_device") return () => device;
    if (key === "og_input_glyph") return (id: number, action: string) => target.og_input_glyph(id, action, device);
    if (key === "og_input_glyphs") return (id: number, action: string) => target.og_input_glyphs(id, action, device);
    return Reflect.get(target, key, target);
  } }) };
  mockedWorld = new Proxy(real, { get(target, key) {
    if (key === "send") return (...args: unknown[]) => { log("world.send", ...args); return { ok: true, value: undefined }; };
    const value = Reflect.get(target, key, target);
    return typeof value === "function" ? value.bind(target) : value;
  } });
  if (entries.length) choose({ component: 0 });
  mount(mockedWorld, Preview, {});
}
/** Called only through the development probe RPC, never through the game event queue. */
export function workbenchCall(method: string, args: Data = {}): unknown {
  if (!world) throw new Error("UI workbench is not running");
  switch (method) {
    case "select": choose(args); break;
    case "stores": stores(args); break;
    case "presentation": {
      const style = args.theme ? og.load.style(world, args.theme) : { ok: true as const, value: null };
      const layout = args.layout ? og.load.layout(world, args.layout) : { ok: true as const, value: null };
      if (!style.ok) throw new Error(style.reason);
      if (!layout.ok) throw new Error(layout.reason);
      const result = og.ui.configure(world, { style: style.value, layout: layout.value });
      if (!result.ok) throw new Error(result.reason);
      break;
    }
    case "environment": {
      const { locale, device: selectedDevice, primary, ...ui } = args;
      if (selectedDevice !== undefined) device = selectedDevice;
      if (primary !== undefined) ui.seeds = { primary: color.fromHex(Number.parseInt(String(primary).replace(/^#/, ""), 16)) };
      if (ui.viewport) viewport = ui.viewport;
      delete ui.viewport;
      if (viewport) og.ui.previewViewport(world, { ...og.ui.viewport(world), ...viewport, coarsePointer: device === "touch" });
      if (locale !== undefined) og.i18n.setLocale(world, locale);
      const result = og.ui.configure(world, ui);
      if (!result.ok) throw new Error(result.reason);
      break;
    }
    case "clearActions": actions.length = 0; break;
    case "state": break;
    default: throw new Error(`unknown workbench method: ${method}`);
  }
  const reactor = uiReactor(world as World & { id: number });
  const selected = selection(), module = modules[selected.component];
  const propValues = JSON.parse(JSON.stringify({ ...module?.fixtures?.[selected.fixture], ...module?.mocks?.[selected.mock]?.props, ...selected.props }));
  return { entries, selection: selected, propValues, device, actions, stores: Object.fromEntries([...reactor.scopes].flatMap(([scope, value]) => [...value.stores].map(([id, store]) => [`${scope}/${id}`, reactor.read(store)]))) };
}
