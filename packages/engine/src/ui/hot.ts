// Development-only component replacement, shared by the native and Worker hosts.
import { batch, createMemo, createSignal, hotSlot, untrack, withHotState, type HotState, type Signal } from "./signals.ts";
import { refreshRenderers } from "./rt.ts";

type Component = (props: any) => any;
interface Entry {
  fn: Component;
  signature: string;
  changed: Signal<number>;
  proxy: Component;
}
const entries = new Map<string, Entry>();
const contexts = new Map<string, unknown>();
const kept = new Map<string, { signature: string; value: unknown }>();
const pending = new Map<Entry, { fn: Component; signature: string }>();

export const hot = {
  component(module: string, name: string, fn: Component, signature: string): Component {
    const key = `${module}:${name}`;
    let entry = entries.get(key);
    if (entry) {
      if (entry.signature !== signature) pending.set(entry, { fn, signature });
      return entry.proxy;
    }
    const changed = untrack(() => createSignal(0));
    entry = { fn, signature, changed, proxy: props => {
      const state = hotSlot<HotState>(`component:${key}`, () => ({ slots: [] }));
      return createMemo(() => {
        changed();
        return untrack(() => withHotState(state, () => entry!.fn(props)));
      });
    } };
    entries.set(key, entry);
    return entry.proxy;
  },
  context(module: string, name: string, value: unknown): unknown {
    const key = `${module}:${name}`;
    if (!contexts.has(key)) contexts.set(key, value);
    return contexts.get(key);
  },
  keep(module: string, name: string, signature: string, value: unknown): unknown {
    const key = `${module}:${name}`;
    if (kept.get(key)?.signature !== signature) kept.set(key, { signature, value });
    return kept.get(key)!.value;
  },
  /** Publish only after the whole updated bundle imported successfully. */
  commit(): number {
    const count = pending.size;
    refreshRenderers(() => batch(() => {
      for (const [entry, next] of pending) {
        entry.fn = next.fn;
        entry.signature = next.signature;
        entry.changed.update(n => n + 1);
      }
      pending.clear();
    }));
    return count;
  },
  abort(): void { pending.clear(); },
};

(globalThis as typeof globalThis & { __nsh_hot?: typeof hot }).__nsh_hot = hot;
