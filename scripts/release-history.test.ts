import { expect, test } from "bun:test";
import { added, features } from "./release-history.ts";

const sha = (c: string) => c.repeat(40);

test("a build lists its feat commits, with their scope and whether they break", () => {
  const log = [
    `${sha("a")}\tfeat(places)!: Climb by straight stairs: in half the taverns`,
    `${sha("b")}\tfix(sky): Take a new sky's light`,
    `${sha("c")}\tfeat: Draw a map`,
    `${sha("d")}\tfeature(x): not one`,
  ].join("\n");
  expect(features(log)).toEqual([
    { scope: "places", summary: "Climb by straight stairs: in half the taverns", breaking: true, revision: sha("a") },
    { scope: "", summary: "Draw a map", breaking: false, revision: sha("c") },
  ]);
});

test("added entries are new by name and kind, once each, without fields and members", () => {
  const e = (name: string, kind: string, module = "town") => ({ name, kind, module });
  expect(added([e("og.town", "module"), e("open", "fn")], [
    e("og.town", "module"), e("open", "fn"), e("open", "type"), e("Desc", "type"), e("Desc", "type", "other"), e("Desc", "column"), e("World.town", "member"),
  ])).toEqual([e("open", "type"), e("Desc", "type")]);
});
