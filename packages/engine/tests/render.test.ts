import { gpuTest } from "./support/gpu.ts";
// What game code draws, read from frames the native host renders offscreen
// and the probe captures: immediate-mode sprites last exactly the ticks that
// submit them, screen-space sprites and text land in the overlay over the
// finished frame, and the effects games declare from TypeScript reach the
// renderer (each compared with the same scene without the effect).
import { afterEach, beforeAll, expect, test } from "bun:test";
import { og, defineSystem } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { loadNativeHost, native } from "../src/node/index.ts";
import { createEngine, type Engine, type GameToken } from "../src/runtime.ts";
import { decodeCapture, pixel, type Image } from "./support/png.ts";
import { decodeWire } from "../src/runtime/wire.ts";

beforeAll(() => {
  loadNativeHost();
});

const W = 160;
const H = 90;

const renderers = new Set<Engine>();
afterEach(() => {
  for (const engine of renderers) engine.destroy();
  renderers.clear();
});

function start(game: unknown): Engine {
  const r = createEngine(game as GameToken);
  if (!r.ok) throw new Error(r.reason);
  renderers.add(r.value);
  const attached = decodeWire<{ ok: boolean; reason?: string }>(native().og_node_attach_offscreen(r.value.id, W, H));
  if (!attached.ok) throw new Error(`no renderer: ${attached.reason}`);
  return r.value;
}

function capture(engine: Engine): Image {
  return decodeCapture(engine.probe.capture(W, H));
}

const isWhite = (p: number[]) => p.every((c) => c > 160);

gpuTest("a sprite submitted on some ticks is drawn after those ticks only", () => {
  // Sprites on ticks 0 and 1, none after: the queue must not outlive them.
  const Draw = defineSystem("RtDraw", {}, (_q, _t, world: World) => {
    if (world.tick < 2) og.render.sprite(world, { position: { x: 0, y: 0, z: -5 }, width: 3, height: 3 });
  });
  const engine = start(og.game({ systems: [Draw] }));
  expect(engine.advance(1).ok).toBeTrue();
  expect(isWhite(pixel(capture(engine), W / 2, H / 2))).toBeTrue();
  expect(engine.advance(1).ok).toBeTrue();
  expect(isWhite(pixel(capture(engine), W / 2, H / 2))).toBeTrue();
  expect(engine.advance(3).ok).toBeTrue();
  expect(isWhite(pixel(capture(engine), W / 2, H / 2))).toBeFalse();
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

test("sprite stacks keep atlas holes, row order and part transforms in their drawn surface", () => {
  const engine = must(createEngine(og.game({})));
  const w = engine.world;
  const rgba = new Uint8Array(6 * 4 * 4);
  // Four 3×2 cells. The first two touch vertically, the third is offset, the last is padding.
  for (const i of [0, 3, 20, 15]) rgba.set([120, 40, 10, 1], 4 * i);
  rgba[4] = 255; // Red but fully transparent.
  const atlas = { width: 6, height: 4, cellWidth: 3, cellHeight: 2, layers: 3, rgba, pixelSize: 2, layerHeight: 0.5 };
  const geometry = must(og.render.spriteStackGeometry(w, atlas));
  const info = must(og.render.geometryInfo(w, geometry));
  expect(info.min).toEqual({ x: -3, y: 0, z: -2 });
  expect(info.max).toEqual({ x: 3, y: 1.5, z: 2 });
  expect(info.triangles).toBe(24);
  const material = must(og.render.standardMaterial(w, {}));
  const part = must(w.spawn({ position: { x: 5, y: 0, z: 0 } }));
  must(w.insert(part, og.Mesh, { geometry, material }));
  const top = (x: number, z: number) => must(og.render.raycast(w, { origin: { x, y: 5, z }, direction: { x: 0, y: -1, z: 0 } }, { first: true }))[0];
  expect(top(3, -1)?.point.y).toBe(1);
  expect(top(5, -1)).toBeUndefined();
  expect(top(7, 1)?.point.y).toBe(1.5);
  must(w.set(part, og.Transform, { position: { x: 1, y: 0, z: 0 } }));
  expect(top(7, 1)).toBeUndefined();
  expect(top(3, 1)?.normal.y).toBe(1);
  for (const change of [{ cellWidth: 4 }, { layers: 5 }, { layerHeight: 0 }, { rgba: rgba.slice(4) }, { rgba: new Uint8Array(rgba.length) }]) {
    expect(og.render.spriteStackGeometry(w, { ...atlas, ...change }).ok).toBeFalse();
  }
  engine.destroy();
});

test("a geometry says how deep it lies: where its outline nears its widest, not where it is widest", () => {
  const engine = must(createEngine(og.game({})));
  // Half a metre across at its foot, a metre at its top: 85% of that is 0.7 of the way up.
  const geometry = must(og.render.cylinderGeometry(engine.world, { radiusTop: 1, radiusBottom: 0.5, height: 2 }));
  const info = must(og.render.geometryInfo(engine.world, geometry));
  expect(info.girth).toBeCloseTo(1, 5);
  expect(info.bed).toBeCloseTo(-1 + 0.7 * 2, 5);
  engine.destroy();
});

/** Renders a game for `ticks` and captures it. */
function frameOf(game: unknown, ticks = 1): Image {
  const engine = start(game);
  const stepped = engine.advance(ticks);
  if (!stepped.ok) throw new Error(stepped.reason);
  const image = capture(engine);
  engine.destroy();
  renderers.delete(engine);
  return image;
}

const lum = (p: number[]) => 0.2126 * p[0]! + 0.7152 * p[1]! + 0.0722 * p[2]!;
/** How many pixels differ by more than `by` in any channel. */
function changed(a: Image, b: Image, by = 24): number {
  let n = 0;
  for (let i = 0; i < a.rgba.length; i += 4) {
    if (Math.abs(a.rgba[i]! - b.rgba[i]!) > by || Math.abs(a.rgba[i + 1]! - b.rgba[i + 1]!) > by || Math.abs(a.rgba[i + 2]! - b.rgba[i + 2]!) > by) n++;
  }
  return n;
}

gpuTest("trails, beams and ribbons draw strips", () => {
  const dark = (w: World) => {
    must(w.resource(og.Environment)).intensity = 0;
    must(w.resource(og.RenderSettings)).sky = false;
  };
  const plain = frameOf(og.game({ start: dark }), 30);
  // A beam across the view.
  const beam = frameOf(
    og.game({
      start: (w: World) => {
        dark(w);
        const e = must(w.spawn({ name: "emitter", position: { x: -3, y: 0, z: -5 } }));
        w.insert(e, og.Beam, { end: { x: 3, y: 0, z: -5 }, width: 0.3, color: { r: 2, g: 2, b: 2 } });
      },
    }),
  );
  expect(lum(pixel(beam, W / 2, H / 2))).toBeGreaterThan(lum(pixel(plain, W / 2, H / 2)) + 80);
  // A trail behind an entity moved left to right between 30 ticks.
  const comet = start(
    og.game({
      start: (w: World) => {
        dark(w);
        const e = must(w.spawn({ name: "comet", position: { x: -1.5, y: 0, z: -5 } }));
        w.insert(e, og.Trail, { lifetime: 2, widthStart: 0.4, widthEnd: 0.4, opacityEnd: 1, color: { r: 2, g: 2, b: 2 }, colorEnd: { r: 2, g: 2, b: 2 } });
      },
    }),
  );
  const head = comet.world.find("comet")!;
  for (let i = 1; i <= 30; i++) {
    expect(comet.advance(1).ok).toBeTrue();
    must(comet.world.set(head, og.Transform, { position: { x: -1.5 + i * 0.1, y: 0, z: -5 } }));
    comet.frame(0);
  }
  const trail = capture(comet);
  expect(changed(trail, plain)).toBeGreaterThan(200);
  // A ribbon through three points, submitted every tick.
  const Ribbon = defineSystem("RtRibbon", {}, (_q, _t, world: World) => {
    must(
      og.render.ribbon(world, {
        points: [
          { position: { x: -2, y: -1, z: -5 }, width: 0.3, color: { r: 2, g: 0, b: 0 } },
          { position: { x: 0, y: 1, z: -5 }, width: 0.3, color: { r: 2, g: 0, b: 0 } },
          { position: { x: 2, y: -1, z: -5 }, width: 0.3, color: { r: 2, g: 0, b: 0 } },
        ],
      }),
    );
  });
  const ribbon = frameOf(og.game({ systems: [Ribbon], start: dark }));
  expect(changed(ribbon, plain)).toBeGreaterThan(200);
  expect(og.render.ribbon(comet.world, { points: [] }).ok).toBeFalse();
});
