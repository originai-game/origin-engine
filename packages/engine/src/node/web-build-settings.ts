import { readFileSync } from "node:fs";
import { join } from "node:path";
import { ENGINE_ROOT } from "./build.ts";
import { readProject, type CheckedProject } from "./project.ts";

export const ENGINE_VERSION = (JSON.parse(readFileSync(join(ENGINE_ROOT, "package.json"), "utf8")) as { version: string }).version;
/** project.ts's `publish` block as og checked it (crates/og-cli/src/project.rs). */
export interface PublishSettings {
  readonly probe: "player" | "all";
  readonly isolation: "required" | "preferred" | "off";
  readonly orientation: "any" | "landscape" | "portrait";
  readonly fit: "letterbox" | "fill";
  /** `"16:9"` and the like; absent: the screen's own. */
  readonly aspect: string | null;
  /** With `fill`: the narrowest and widest aspects the canvas takes (`"16:10"`, `"21:9"`); past them, bars. Absent: unbounded. */
  readonly aspectMin: string | null;
  readonly aspectMax: string | null;
  readonly dprCap: number;
  readonly fullscreen: "gesture" | "off";
  readonly gate: "tap" | "none";
  readonly madeWith: boolean;
  /** A PNG relative to the project, square, at least 192 px. */
  readonly icon: string | null;
  /** The installed app's short name; absent: the name. */
  readonly shortName: string | null;
  /**
   * Field telemetry (docs/web-export.md §Source maps and telemetry): `on` reports a crash's
   * stack, tick and context, the boot's stages, frame-time and hitch counts
   * and load failures to the Player; `off` measures and sends none of it,
   * only the lifecycle protocol 2 needs (`start`, `ready`, `fail`, `crash`
   * with its name and fingerprint, `end`).
   */
  readonly telemetry: "on" | "off";
  /**
   * How the web page makes the renderer's frame pipelines (docs/web-export.md
   * §Pipelines): `auto` (the default) picks at the adapter, `async` on a
   * mobile GPU and `sync` elsewhere (src/web/worker/device.ts `choose`); `sync`
   * with createRenderPipeline when a pass first needs one; `async` with
   * createRenderPipelineAsync, the frame's draws of one still compiling
   * skipped; `prewarm`, only the warm-up behind the gate's. On a Pixel 10
   * sync left the page without a frame for about 23 s behind the gate; on
   * Chrome/Metal with a cold shader cache async made the first frame of a
   * small game 2.5-5x later (the tables in §Pipelines).
   */
  readonly pipelines: "auto" | "sync" | "async" | "prewarm";
  /**
   * Who draws the loading screen (og.loading, docs/web-export.md §The
   * shell): `engine` (the default) the splash until the first frame;
   * `game` the splash while the engine boots, then the game's own frames
   * until og.loading.done; `page` the hosting page, the canvas hidden
   * until og.loading.done.
   */
  readonly loading: "engine" | "game" | "page";
  /** The splash's caption per boot stage (`fetch`, `transcode`, `prime`, `present`); null: "Loading". */
  readonly loadingLabels: Readonly<Record<string, string>> | null;
  /**
   * The asset base (docs/web-export.md §Asset base): the URL whose
   * `cooked/` the page boots from instead of its own directory, an https
   * origin (a CDN) or http on localhost; `og build --assets`, else
   * project.ts `publish { assets }`, as og checked it. Null: next to the page.
   */
  readonly assets: string | null;
  /**
   * The content base og.load.data reads catalogs from (guide loading §14),
   * an https origin or http on localhost; `og build --content`, else
   * project.ts `publish { content }`. Null: a data load fails `unavailable`.
   */
  readonly content: string | null;
  /**
   * Where a publish build's split engine modules come from (docs/web-export.md
   * §Modules): `cdn` (the default) the engine version's directory on
   * origingame.ai, fetched in CORS mode; `local` copied into the output's
   * `modules/`, for an offline or self-hosted build (`og build --modules local`).
   */
  readonly modules: "cdn" | "local";
}

/** A game's profile, its creation form's as the cook records it (`profile` in cooked/bundle.ogb, og-bundle's look::Profile). */
export type GameProfile = "2d" | "3d";

export interface ProjectSettings {
  readonly name: string;
  readonly id: string;
  /** The engine version og-project.json pins. */
  readonly engine: string;
  readonly startup?: CheckedProject["startup"];
  readonly publish: PublishSettings;
}

export const DEFAULT_PUBLISH: PublishSettings = {
  probe: "player",
  isolation: "preferred",
  orientation: "any",
  fit: "fill",
  aspect: null,
  aspectMin: null,
  aspectMax: null,
  dprCap: 2,
  fullscreen: "off",
  gate: "tap",
  madeWith: true,
  icon: null,
  shortName: null,
  telemetry: "on",
  pipelines: "auto",
  loading: "engine",
  loadingLabels: null,
  assets: null,
  content: null,
  modules: "cdn",
};

/** The checked bootstrap snapshot plus publish defaults; requires matching og. */
export function settingsOf(project: string): ProjectSettings {
  const checked = readProject(project);
  return {
    name: checked?.input.name ?? "Origin Engine game",
    id: checked?.input.id ?? "game",
    engine: checked?.engine ?? ENGINE_VERSION,
    ...(checked ? {startup: checked.startup} : {}),
    publish: {...DEFAULT_PUBLISH, ...checked?.publish},
  };
}
