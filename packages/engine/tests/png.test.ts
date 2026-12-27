// The pictures a project keeps, read as the tools read them.
import { expect, test } from "bun:test";
import { decodePng } from "../src/node/png.ts";

declare function atob(data: string): string;

test("a PNG of a palette is read, its packed pixels and see-through entries too", () => {
  // Five pixels of two bits each, so the last starts a new byte: entries 0 1 2 3 1. The first two have an alpha.
  const png = "iVBORw0KGgoAAAANSUhEUgAAAAUAAAABAgMAAABrkIxgAAAADFBMVEUKFB4oMjxGUFpkbnjGSHffAAAAAnRSTlMAgJsrThgAAAALSURBVHicY5B2AAAAeQBcD3RHEgAAAABJRU5ErkJggg==";
  const image = decodePng(Uint8Array.from(atob(png), (c) => c.charCodeAt(0)));
  expect([image.width, image.height]).toEqual([5, 1]);
  expect([...image.rgba]).toEqual([10, 20, 30, 0, 40, 50, 60, 128, 70, 80, 90, 255, 100, 110, 120, 255, 40, 50, 60, 128]);
});
