// Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate.
import type * as Api from "@origingame/engine";
import { encodeWire, decodeWire } from "../runtime/wire.ts";
export const encodeUiPatch = (value: Api.UiPatch): Uint8Array => encodeWire(value);
export const decodeUiPatch = (bytes: Uint8Array): Api.UiPatch => decodeWire<Api.UiPatch>(bytes);
export const encodeUiPatchReply = (value: Api.UiPatchReply): Uint8Array => encodeWire(value);
export const decodeUiPatchReply = (bytes: Uint8Array): Api.UiPatchReply => decodeWire<Api.UiPatchReply>(bytes);
export const encodeUiStoreCheckpoint = (value: Api.UiStoreCheckpoint): Uint8Array => encodeWire(value);
export const decodeUiStoreCheckpoint = (bytes: Uint8Array): Api.UiStoreCheckpoint => decodeWire<Api.UiStoreCheckpoint>(bytes);
