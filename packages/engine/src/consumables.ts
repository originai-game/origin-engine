import { og, type PurchaseReceipt, type World } from "@origingame/engine";

export function consumables(world: World, product: string): PurchaseReceipt[] {
  const seen = new Map<string, PurchaseReceipt>();
  function accept(row: unknown, entitlement: boolean) {
    if (!row || typeof row !== "object") return;
    const r = row as Record<string, unknown>;
    if (r.product !== product || (entitlement ? r.kind !== "consumable" : r.state !== "completed")) return;
    const { purchase, quantity } = r;
    if (typeof purchase !== "string" || !/^[\w.:-]{1,128}$/.test(purchase)) return;
    if (typeof quantity !== "number" || !Number.isInteger(quantity) || quantity < 1 || quantity > 99) return;
    seen.set(purchase, { purchase, quantity });
  }
  function entitlements(data: unknown) {
    const rows = (data as { entitlements?: unknown } | null)?.entitlements;
    if (Array.isArray(rows)) for (const row of rows) accept(row, true);
  }
  for (const ev of world.events(og.PlatformAnswered)) {
    const r = og.platform.result(world, ev.request);
    if (!r?.ok) continue;
    if (r.method === "purchase.buy") accept(r.data, false);
    if (r.method === "purchase.entitlements") entitlements(r.data);
  }
  for (const ev of world.events(og.PlatformNotice)) {
    const n = og.platform.notice(world, ev.notice);
    if (n?.kind === "purchase") accept(n.data, false);
    if (n?.kind === "entitlements") entitlements(n.data);
  }
  return [...seen.values()];
}
