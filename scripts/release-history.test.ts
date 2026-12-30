import { expect, test } from "bun:test";
import { added, features, told } from "./release-history.ts";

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

test("a model's notes go to their own commits, leads first in its order, and an answer that misses one is refused", () => {
  const commits = features(["a", "b", "c"].map(c => `${sha(c)}\tfeat(x): Subject ${c}`).join("\n"));
  const note = (id: number) => ({ id, en: `English ${id}`, zh: `中文 ${id}` });
  const answer = (notes: unknown[], leads: number[]) => JSON.stringify({ notes, leads });
  const out = told(commits, `\`\`\`json\n${answer([note(2), note(0), note(1)], [2, 1])}\n\`\`\``);
  expect(out.map(f => [f.revision[0], f.text?.zh, f.lead])).toEqual([["c", "中文 2", true], ["b", "中文 1", true], ["a", "中文 0", undefined]]);
  expect(() => told(commits, answer([note(0), note(1)], []))).toThrow();
  expect(() => told(commits, answer([note(0), note(1), { id: 2, en: "English", zh: "English" }], []))).toThrow();
  expect(() => told(commits, answer([note(0), note(1), note(2)], [7]))).toThrow();
});
