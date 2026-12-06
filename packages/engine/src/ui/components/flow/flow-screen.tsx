import { og, type Entity, type FlowView, type Texture } from "@origingame/engine";
import { Image, Show, Text, View, createMemo, packClass, t, useClock, useWorld, type UiEvent } from "@origingame/engine/ui";
import { Progress } from "../../controls/progress";
import { Button } from "../../controls/button";
import { FlowChoices, type VideoBox } from "./flow-choices";
import { Subtitles } from "../hud/subtitles";
import "./flow-screen.en.strings.ts";

export interface FlowPictureProps {
  /** Classes after its own frame, on its root (which fills the layer). */
  class?: string | undefined;
  /** The footage's picture: FlowView.texture, or a cutscene's og.VideoPlayer.texture (0 before its first frame: nothing drawn). */
  picture: Texture | 0;
  /** The picture dissolving out under it (FlowView.previous; 0: none). */
  previous?: Texture | 0 | undefined;
  /** How far the dissolve is, a 0..1 fraction: the picture's opacity over the previous one (FlowView.mix); used only with `previous`; default 1. */
  mix?: number | undefined;
  /** How the footage fits the surface (`"cover"` crops to fill; `"contain"` letterboxes/pillarboxes cleanly). Default `"cover"`. */
  fit?: "cover" | "contain" | undefined;
  /** Given, a Skip button with the `back` glyph on the lower bar calls it: a cutscene the player has seen (og.flow.skip, or the game's own). */
  onSkip?: ((e: UiEvent) => void) | undefined;
  /** Cinematic bars, a tenth of the height each, over the top and bottom of the picture while it plays (a cutscene's framing); default false. */
  letterbox?: boolean | undefined;
}

/**
 * Computes the rendered image box in normalized surface coordinates (`0..1`)
 * matching CSS `object-cover` or `object-contain`, so hotspots land on exact
 * video features on landscape desktop, ultrawide, and 9:16 mobile portrait.
 */
export function computeVideoBox(
  viewportWidth: number,
  viewportHeight: number,
  videoWidth: number,
  videoHeight: number,
  fit: "cover" | "contain" = "cover",
): VideoBox {
  if (viewportWidth <= 0 || viewportHeight <= 0 || videoWidth <= 0 || videoHeight <= 0) {
    return { left: 0, top: 0, width: 1, height: 1 };
  }
  const scale =
    fit === "contain"
      ? Math.min(viewportWidth / videoWidth, viewportHeight / videoHeight)
      : Math.max(viewportWidth / videoWidth, viewportHeight / videoHeight);
  const width = (videoWidth * scale) / viewportWidth;
  const height = (videoHeight * scale) / viewportHeight;
  return {
    left: (1 - width) * 0.5,
    top: (1 - height) * 0.5,
    width,
    height,
  };
}

/**
 * Shows a video or cutscene's footage with an optional Skip for the player:
 * given the picture, the one dissolving out under it, how it fits and its bars.
 * The footage filling the surface (`object-cover` or `object-contain`), never
 * blocking pointer input to live 3D scenes underneath: the previous picture
 * sits under it while a dissolve runs.
 *
 * Also known as: video player, cutscene, cinematic, fmv, full motion video, movie frame, skip cutscene.
 */
export function FlowPicture(props: FlowPictureProps) {
  const objectFit = () => (props.fit === "contain" ? "object-contain" : "object-cover");
  return (
    <View class={`absolute inset-0 pointer-events-none ${packClass("Screen", "frame")} ${props.class ?? ""}`}>
      <Show when={props.previous}>
        <Image class={`absolute inset-0 size-full pointer-events-none ${objectFit()}`} src={props.previous} />
      </Show>
      <Show when={props.picture}>
        <Image
          class={`absolute inset-0 size-full pointer-events-none ${objectFit()}`}
          src={props.picture}
          style={{ opacity: props.previous ? (props.mix ?? 1) : 1 }}
        />
      </Show>
      <Show when={props.letterbox}>
        <View class={`absolute inset-x-0 top-0 h-1/10 pointer-events-none transition-transform duration-slow ease-out starting:-translate-y-full ${packClass("Flow", "letterbox")}`} />
        <View class={`absolute inset-x-0 bottom-0 h-1/10 pointer-events-none transition-transform duration-slow ease-out starting:translate-y-full ${packClass("Flow", "letterbox")}`} />
      </Show>
      <Show when={props.onSkip}>
        <View class="absolute bottom-0 end-0 pb-hud pe-hud pointer-events-none">
          <Button class="mb-md me-md pointer-events-auto" variant="neutral" action="back" onPress={(e) => props.onSkip?.(e)}>
            <Text>{t("screen.flow-screen.skip")}</Text>
          </Button>
        </View>
      </Show>
    </View>
  );
}

export interface FlowScreenProps {
  /** Classes after its own, on its root (which fills the layer). */
  class?: string | undefined;
  /** The flow it draws; left out, og.flow.current's (project.ts's `flow`). */
  flow?: Entity | undefined;
  /** How the footage fits the play surface (`"cover"` or `"contain"`); given, it is also set on the flow (og.flow.setFit); absent: the flow's own fit, else cover. */
  fit?: "cover" | "contain" | undefined;
  /** Given, a Skip button with the `back` glyph at the bottom end corner calls it; absent: no Skip. */
  onSkip?: ((e: UiEvent) => void) | undefined;
}

/**
 * Plays an interactive video flow and lets the player choose, inspect
 * hotspots, answer quick-time events and skip: given the flow, or the current one.
 * A flow as the player sees it, what the engine mounts for project.ts's
 * `flow`: its picture with dissolve, subtitles lifted clear of active choices,
 * aspect-accurate hotspots (choice & inspect), swipe/drag touch gestures,
 * rich QTEs, and a subtle buffering badge while waiting on network chunks.
 *
 * Also known as: interactive movie, interactive video, branching video, choose your path, quick time events, visual novel player.
 */
export function FlowScreen(props: FlowScreenProps) {
  const world = useWorld();
  const clock = useClock();
  const view = createMemo((): FlowView | null => {
    clock();
    const flow = props.flow ?? og.flow.current(world);
    return flow === null ? null : og.flow.view(world, flow);
  });
  let appliedFitFlow: Entity | null = null;
  let appliedFit: "cover" | "contain" | null = null;
  const syncFit = (v: FlowView | null): "cover" | "contain" => {
    if (v && props.fit !== undefined && (v.flow !== appliedFitFlow || props.fit !== appliedFit)) {
      appliedFitFlow = v.flow;
      appliedFit = props.fit;
      void og.flow.setFit(world, v.flow, props.fit);
    }
    return props.fit ?? v?.fit ?? "cover";
  };
  const captions = createMemo(() => (clock(), og.timeline.captions(world)));
  const videoBox = createMemo((): VideoBox => {
    const v = view();
    const fit = syncFit(v);
    if (!v || v.videoWidth <= 0 || v.videoHeight <= 0) {
      return { left: 0, top: 0, width: 1, height: 1 };
    }
    const vp = og.ui.viewport(world);
    return computeVideoBox(vp.width, vp.height, v.videoWidth, v.videoHeight, fit);
  });
  const wantsGesture = createMemo(() =>
    Boolean(view()?.qtes.some((q) => (q.kind === "swipe" || q.kind === "drag") && !q.done)),
  );

  // Ephemeral pointer drag state (presentation-only; feeds deterministic `og.flow.gesture`).
  let dragStart: { x: number; y: number } | null = null;
  const onDragStart = (e: UiEvent) => {
    dragStart = { x: e.x, y: e.y };
  };
  const onDragMove = (e: UiEvent) => {
    const v = view();
    if (!dragStart || !v) return;
    const dx = e.x - dragStart.x;
    const dy = e.y - dragStart.y;
    const dist = Math.hypot(dx, dy);
    if (dist < 12) return;
    const direction = Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? "right" : "left") : (dy > 0 ? "down" : "up");
    const progress = Math.min(1, dist / 160);
    void og.flow.gesture(e.world, v.flow, { kind: "drag", direction, progress });
  };
  const onDragEnd = () => {
    dragStart = null;
  };

  return (
    <View class={`absolute inset-0 pointer-events-none ${props.class ?? ""}`}>
      {/* Footage itself draws in the main render pipeline before Tonemap and Stylise
          so the project's look styles video and live scenes alike; FlowPicture keeps
          the Skip overlay (and standalone callers may still pass `picture`). */}
      <FlowPicture
        picture={0}
        fit={props.fit}
        onSkip={props.onSkip}
      />
      <Show when={wantsGesture()}>
        <View
          class="absolute inset-0 pointer-events-auto"
          onSwipe={(e) => {
            const v = view();
            if (v && (e.key === "up" || e.key === "down" || e.key === "left" || e.key === "right")) {
              void og.flow.gesture(e.world, v.flow, { kind: "swipe", direction: e.key, progress: 1 });
            }
          }}
          onPointerDown={onDragStart}
          onPointerMove={onDragMove}
          onPointerUp={onDragEnd}
        />
      </Show>
      <Subtitles captions={captions()} raised={Boolean(view()?.window)} />
      <FlowChoices
        view={view()}
        videoBox={videoBox()}
        onChoose={(e, index) => {
          const v = view();
          if (v) void og.flow.choose(e.world, v.flow, index);
        }}
        onInspect={(e, hotspot) => {
          const v = view();
          if (v) void og.flow.inspect(e.world, v.flow, hotspot);
        }}
      />
      <Show when={view()?.buffering}>
        <View class="absolute inset-0 items-center justify-center pointer-events-none">
          <View class={`items-center gap-sm ${packClass("Plate", "frame")}`}>
            <Text class={packClass("Flow", "buffering")}>{t("screen.flow-screen.buffering")}</Text>
            <Progress value={(view()?.bufferProgress ?? 0) * 100} class="w-3xl" />
          </View>
        </View>
      </Show>
    </View>
  );
}

export const ground = "screen";

export const fixtures: Record<string, Partial<FlowPictureProps>> = {
  default: { picture: 0, previous: 0, mix: 1, letterbox: true, onSkip: () => {} },
  bare: { picture: 0, previous: 0, mix: 1 },
  contain: { picture: 0, previous: 0, mix: 1, fit: "contain" },
  skip: { picture: 0, onSkip: () => {} },
};
