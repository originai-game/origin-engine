// The loading screen on the game's UI (crates/og-runtime/src/present/loading.rs):
// the game's component (mountLoading), else the engine's (./loading-screen.tsx),
// mounted over everything. What it is handed is read at each platform pump, so it
// moves on while the clock stands still and no tick runs.

import type { LoadingStatus, World } from "@origingame/engine";
import { abi } from "../runtime/host.ts";
import { decodeWire } from "../runtime/wire.ts";
import { worldFor } from "../runtime/world.ts";
import { mount } from "./index.ts";
import { cond, element, insert, spread } from "./rt.ts";
import { type Signal, createMemo, createSignal } from "./signals.ts";
import type { UiChild } from "./types.ts";

/** What a loading screen is handed (mountLoading): read its fields where they are drawn, and they follow. */
export interface LoadingView {
  /** How far everything is, 0 to 1: an estimate between two counts. It never goes back, and is 1 only once everything is there. */
  readonly progress: number;
  /** What is being done, as the game said it (og.loading.stage); empty without. */
  readonly stage: string;
  /** The scene or level the game is going to; empty as it opens. */
  readonly to: string;
  /** Everything is there, and a web page waits for the player's first press, anywhere. */
  readonly waiting: boolean;
  /** Why it cannot go on, in a developer's terms: tell the player in your own words. Empty while it can. */
  readonly error: string;
  /** Asks again for what did not load. */
  retry(): void;
}

/** @internal What the engine's own screen also reads: the game's name, picture and color. */
export interface LoadingLook {
  readonly name: string;
  readonly image: string;
  readonly color: string;
  /** The color is a light one. */
  readonly light: boolean;
}

type Component = (view: LoadingView) => UiChild;
type Default = (view: LoadingView, look: LoadingLook) => UiChild;
interface Screen {
  readonly status: Signal<LoadingStatus>;
  readonly unmount: () => void;
}

const screens = new Map<number, Screen>();
let fallback: Default | null = null;

/** @internal The engine's own screen, for a game that mounts none (./loading-screen.tsx). */
export function setDefaultLoading(component: Default): void {
  fallback = component;
}

const read = (engine: number) => decodeWire<LoadingStatus>(abi().og_loading_status(engine));
const same = (a: LoadingStatus, b: LoadingStatus) =>
  a.covered === b.covered && a.progress === b.progress && a.stage === b.stage && a.to === b.to && a.waiting === b.waiting && a.error === b.error;

function put(world: World, engine: number, component: Component): () => void {
  screens.get(engine)?.unmount();
  const status = createSignal<LoadingStatus>(read(engine), { equals: same });
  const view: LoadingView = {
    get progress() { return status().progress; },
    get stage() { return status().stage; },
    get to() { return status().to; },
    get waiting() { return status().waiting; },
    get error() { return status().error; },
    retry: () => abi().og_loading_retry(engine),
  };
  const Cover = (): UiChild => {
    const covered = createMemo(() => status().covered);
    return cond(covered, () => {
      const root = element("view");
      // It takes every press, so none reaches what is under it, and stands on the game's ground, opaque. It fades in
      // over the scene it covers (crates/og-runtime/src/present/loading.rs FADE_MS) and out over the one it was up for.
      const fades = `transition-opacity duration-200 exit:opacity-0${status().cut ? "" : " starting:opacity-0"}`;
      spread(root, { class: `absolute inset-0 grid grid-cols-1 grid-rows-1 pointer-events-auto ${fades}`, style: { "background-color": status().color } });
      insert(root, component(view));
      return root;
    }, () => null) as UiChild;
  };
  const off = mount(world, Cover, {}, { layer: "system" });
  const unmount = () => {
    if (screens.get(engine)?.unmount === unmount) screens.delete(engine);
    off();
  };
  screens.set(engine, { status, unmount });
  return unmount;
}

function lookOf(s: LoadingStatus): LoadingLook {
  const n = Number.parseInt(s.color.slice(1), 16);
  // Rec. 709 luma, past which black reads better than white.
  const luma = (0.2126 * (n >> 16) + 0.7152 * ((n >> 8) & 255) + 0.0722 * (n & 255)) / 255;
  return { name: s.name, image: s.image, color: s.color, light: luma > 0.55 };
}

/**
 * Makes `Component` the game's loading screen: as it opens, as `og.scene.change`
 * goes to another scene and as the game builds a level (`og.loading.cover`). Call
 * it once, in GameDesc.ui. It fills the screen, over
 * the ground of `publish.loading`; when it goes up, fades and comes off is the engine's. Its first look is the image and
 * color of project.ts `publish.loading`, which show before any game code runs:
 * draw the image the same way (`object-cover`, centred) and the two are one.
 *
 * ```tsx
 * // content/ui/harbour.ts: file.import({ kind: "texture", source: "assets/ui/harbour.png" }), the image of publish.loading.
 * // src/skin.ts, parts: place: { class: "font-display text-[#f4e9d2]" }, line: { class: "text-[#f4e9d2]" }, bar: { class: "bg-[#f4b860]" }
 * function Loading(view: LoadingView) {
 *   return (
 *     <View class="absolute inset-0 flex-col justify-end">
 *       <Image src="base/ui/harbour" class="absolute inset-0 w-full h-full object-cover" />
 *       <View class="flex-col gap-4 pl-safe-12 pb-safe-12">
 *         <Text part="place" class="text-5xl">{t(view.to ? `place.${view.to}` : "title.name")}</Text>
 *         <Show when={!view.waiting} fallback={<Text part="line">{t("loading.press")}</Text>}>
 *           <View class="w-64 h-0.5"><View part="bar" class="h-full" style={{ width: `${view.progress * 100}%` }} /></View>
 *           <Text part="line">{view.stage}</Text>
 *         </Show>
 *         <Show when={view.error}><View onPress={() => view.retry()}><Text part="line">{t("loading.retry")}</Text></View></Show>
 *       </View>
 *     </View>
 *   );
 * }
 * // GameDesc.ui: (world) => { setSkin(world, SKIN); mountLoading(world, Loading); … }
 * ```
 */
export function mountLoading(world: World, Component: Component): () => void {
  return put(world, (world as unknown as { readonly id: number }).id, Component);
}

/** @internal At each platform pump: the screen is handed what changed; a game without one gets the engine's. */
export function pumpLoading(engine: number): void {
  const screen = screens.get(engine);
  if (screen) {
    const now = read(engine);
    // While it fades out it says what it said.
    screen.status.set(now.covered ? now : { ...screen.status(), covered: false });
    return;
  }
  const screenless = fallback;
  if (!screenless) return;
  const status = read(engine);
  if (!status.covered) return;
  const look = lookOf(status);
  put(worldFor(engine) as unknown as World, engine, (view) => screenless(view, look));
}

/** @internal The engine is gone. */
export function disposeLoading(engine: number): void {
  const screen = screens.get(engine);
  screens.delete(engine);
  try { screen?.unmount(); } catch { /* engine is being torn down */ }
}
