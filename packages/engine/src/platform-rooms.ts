// og.platform's room messages: OGWire carries raw bytes or structured data directly.

import type { Custom } from "./generated/calls.ts";
import { abi } from "./runtime/host.ts";
import { decodeWire, encodeWire } from "./runtime/wire.ts";

export const platformCustom: Custom["platform"] = {
  roomSend: (world, data, to) =>
    decodeWire(abi().og_platform_room_send(world.id, encodeWire(data ?? null), to)),
  roomMessage: (world, message) => decodeWire(abi().og_platform_room_message(world.id, message)),
};
