// Development-only native reload. Keep the SDL/display loop and when to
// drive a frame in the host. Both a game window and og dev use these steps.
import { beginBundle, type Engine, type GameToken, type Result } from "../runtime.ts";
import { decodeWire } from "../runtime/wire.ts";
import type { HostDevRefresh } from "../../types/internal.d.ts";
import { hot } from "../ui/hot.ts";
import type { NativeExtras } from "./index.ts";

export type GameRevision =
  | { kind: "assets" }
  | { kind: "code" | "ui"; preserveFields?: boolean; load: () => Promise<{ default?: GameToken }> };

export type AppliedRevision =
  | { kind: "assets"; report: HostDevRefresh }
  | { kind: "ui"; report: { components: number } }
  | { kind: "code"; report: NonNullable<ReturnType<Engine["probe"]["reload"]>> };

export async function declareRevision(load: () => Promise<GameToken | undefined>): Promise<void> {
  beginBundle();
  try {
    if (!(await load())) throw new Error("the revision has no default og.game export");
  } catch (error) {
    hot.abort();
    throw error;
  }
}

export function publishRevision(engine: Engine, uiOnly: boolean, preserveFields = false): AppliedRevision | null {
  if (uiOnly) {
    const components = hot.commit();
    if (components) return { kind: "ui", report: { components } };
  }
  // Do not publish a mixed edit's pending components if migration failed.
  let report: ReturnType<Engine["probe"]["reload"]>;
  if (preserveFields) {
    const frame = engine.call(JSON.stringify({ jsonrpc: "2.0", id: 1, method: "reload", params: { preserveFields } }));
    const response = JSON.parse(frame);
    if (response.error) throw new Error(response.error.message);
    report = response.result;
  } else {
    report = engine.probe.reload();
  }
  if (!report) { hot.abort(); return null; }
  if (!uiOnly) hot.commit();
  return { kind: "code", report };
}

export function refreshAssets(engine: Engine, extras: NativeExtras): Result<HostDevRefresh> {
  const refresh = extras.og_node_dev_refresh;
  if (!refresh) return { ok: false, reason: "this native build does not support development asset refresh" };
  return decodeWire<Result<HostDevRefresh>>(refresh(engine.id));
}

let applying = false;
export async function apply(engine: Engine, extras: NativeExtras, change: GameRevision): Promise<Result<AppliedRevision>> {
  // The binding's declaration table is shared by the engines on this JS thread.
  if (applying) return { ok: false, reason: "another native revision is in progress" };
  applying = true;
  try {
    if (change.kind === "assets") {
      const r = refreshAssets(engine, extras);
      return r.ok ? { ok: true, value: { kind: "assets", report: r.value } } : r;
    }
    await declareRevision(async () => (await change.load()).default);
    const value = publishRevision(engine, change.kind === "ui", change.preserveFields);
    return value ? { ok: true, value } : { ok: false, reason: "the running world refused the new game declarations" };
  } catch (error) {
    hot.abort();
    return { ok: false, reason: error instanceof Error ? error.message : String(error) };
  } finally {
    applying = false;
  }
}
