// Time-ordered UUIDv7 generator for col.id() primary keys.

import { randomBytes } from "node:crypto";

let lastMs = 0;
let seq = 0;

/** Generate a monotonic time-ordered UUIDv7 string (36 ASCII chars). */
export function generateId(nowMs = Date.now()): string {
  const ms = Math.max(0, Math.floor(nowMs));
  if (ms === lastMs) {
    seq = (seq + 1) & 0x0fff;
  } else {
    lastMs = ms;
    seq = 0;
  }
  const rand = randomBytes(10);
  const bytes = new Uint8Array(16);
  // 48-bit big-endian Unix timestamp in ms
  bytes[0] = Math.floor(ms / 0x10000000000) & 0xff;
  bytes[1] = Math.floor(ms / 0x100000000) & 0xff;
  bytes[2] = (ms >>> 24) & 0xff;
  bytes[3] = (ms >>> 16) & 0xff;
  bytes[4] = (ms >>> 8) & 0xff;
  bytes[5] = ms & 0xff;
  // Version 7 (0111) + 12-bit monotonic sequence
  bytes[6] = 0x70 | ((seq >>> 8) & 0x0f);
  bytes[7] = seq & 0xff;
  // Variant 10xx + 62 random bits
  bytes[8] = 0x80 | (rand[0]! & 0x3f);
  for (let i = 1; i < 8; i++) bytes[8 + i] = rand[i]!;

  let hex = "";
  for (let i = 0; i < 16; i++) {
    hex += bytes[i]!.toString(16).padStart(2, "0");
    if (i === 3 || i === 5 || i === 7 || i === 9) hex += "-";
  }
  return hex;
}
