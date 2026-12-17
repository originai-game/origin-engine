import { expect, test } from "bun:test";
import { decodeWire, encodeWire } from "../src/runtime/wire.ts";

test("wire map keys with identical lengths and ends stay distinct across replies", () => {
  const fields = { start: 1, shift: 2, "s中t": 3, ["__proto__"]: 4 };
  for (const reply of [fields, { shift: 5 }, fields]) {
    const bytes = encodeWire(reply);
    const decoded = decodeWire(bytes);
    bytes.fill(0);
    expect(decoded).toEqual(reply);
  }
});
