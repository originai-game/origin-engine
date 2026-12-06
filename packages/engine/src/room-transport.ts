// The external relay and Player room protocols remain JSON with base64 bytes.
// Convert only at that network edge; providers and the engine carry raw bytes.
import type { WireValue } from "@origingame/engine";
import type { RoomHostEvent, RoomHostOp } from "../types/internal.d.ts";

// This module is also imported by games checked with ES2022, without DOM globals.
declare function btoa(data: string): string;
declare function atob(data: string): string;

export function roomOpToJson(op: RoomHostOp): Record<string, unknown> {
  if (op.op !== "send") return { ...op };
  const { bytes, data, unreliable, ...fields } = op;
  const rest = { ...fields, ...(unreliable ? { unreliable: true } : {}) };
  if (bytes === undefined) return { ...rest, data };
  let text = "";
  for (let i = 0; i < bytes.length; i += 0x8000) text += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  return { ...rest, bytes: btoa(text) };
}

/** Check external JSON and convert a relay/Player event to the typed provider contract. */
export function roomEventFromJson(value: unknown): RoomHostEvent | null {
  if (!value || typeof value !== "object") return null;
  const e = value as Record<string, unknown>;
  const text = (key: string) => typeof e[key] === "string" ? e[key] as string : "";
  const peer = (value: unknown): value is number => typeof value === "number" && Number.isInteger(value) && value >= 0 && value <= 0xffffffff;
  switch (e["type"]) {
    case "joined": {
      if (!peer(e["peer"])) return null;
      const peers = Array.isArray(e["peers"]) ? e["peers"].flatMap((p: unknown) => {
        if (!p || typeof p !== "object") return [];
        const entry = p as Record<string, unknown>;
        return peer(entry["peer"]) ? [{ peer: entry["peer"], name: typeof entry["name"] === "string" ? entry["name"] : "" }] : [];
      }) : [];
      return { type: "joined", room: text("room"), peer: e["peer"], peers };
    }
    case "peer_joined":
      return peer(e["peer"]) ? { type: "peer_joined", peer: e["peer"], name: text("name"), ...(peer(e["was"]) ? { was: e["was"] } : {}) } : null;
    case "peer_left":
      return peer(e["peer"]) ? { type: "peer_left", peer: e["peer"] } : null;
    case "message": {
      if (!peer(e["from"])) return null;
      const message = { type: "message" as const, from: e["from"], ...(typeof e["channel"] === "string" ? { channel: e["channel"] } : {}) };
      if (e["bytes"] === undefined) return { ...message, data: (e["data"] ?? null) as WireValue };
      if (typeof e["bytes"] !== "string") return null;
      try {
        const raw = atob(e["bytes"]);
        return { ...message, data: null, bytes: Uint8Array.from(raw, (c) => c.charCodeAt(0)) };
      } catch {
        return null;
      }
    }
    case "left": return { type: "left", reason: text("reason") };
    case "error": return { type: "error", op: text("op"), code: text("code") || "failed", message: text("message") };
    default: return null;
  }
}
