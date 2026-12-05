import { For, Show, Text, View, createMemo, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { CheckView, FlowView, QteView, TextSpan } from "@origingame/engine";
import { Badge } from "../controls/badge";
import { Progress } from "../controls/progress";
import { Button } from "../controls/button";
import "./flow-choices.en.strings.ts";

/** Rendered video rectangle in normalized surface fractions (`0..1`), as returned by `computeVideoBox`. */
export interface VideoBox {
  /** Left edge of the rendered video in surface width fractions. */
  left: number;
  /** Top edge of the rendered video in surface height fractions. */
  top: number;
  /** Width of the rendered video in surface width fractions. */
  width: number;
  /** Height of the rendered video in surface height fractions. */
  height: number;
}

export interface FlowChoicesProps {
  /** Classes after its own frame, on its root (which fills the layer). */
  class?: string | undefined;
  /** What the flow shows now (og.flow.view's value, set each tick); null or a view without a window/hotspots hides the screen. */
  view: FlowView | null;
  /** Rendered video rect in normalized surface fractions so hotspots align on any aspect ratio (16:9, 21:9, 9:16); default the whole surface. */
  videoBox?: VideoBox | undefined;
  /** Fires when an enabled choice's row or a choice hotspot is pressed while the window is not locked: pass `index` (ChoiceView.index) to og.flow.choose. */
  onChoose?: ((e: UiEvent, index: number) => void) | undefined;
  /** Fires when a non-cutting `inspect` hotspot is pressed (even while locked): pass the `hotspot` id to og.flow.inspect. */
  onInspect?: ((e: UiEvent, hotspot: string) => void) | undefined;
}

interface Row {
  index: number;
  text: string;
  spans: readonly TextSpan[];
  enabled: boolean;
  reason: string;
  visited: boolean;
  isDefault: boolean;
  check: CheckView | null;
  chosen: boolean;
  qte: QteView | null;
}

interface Spot {
  key: string;
  id: string;
  kind: "choice" | "inspect";
  shape: "rect" | "circle";
  index: number | null;
  left: number;
  top: number;
  width: number;
  height: number;
  label: string;
  inspected: boolean;
}

const DIR_ARROW: Record<string, string> = {
  up: "↑",
  down: "↓",
  left: "←",
  right: "→",
};

function qtePromptKey(kind: string): string {
  switch (kind) {
    case "press": return "screen.flow-choices.qte.press";
    case "hold": return "screen.flow-choices.qte.hold";
    case "mash": return "screen.flow-choices.qte.mash";
    case "timing": return "screen.flow-choices.qte.timing";
    case "sequence": return "screen.flow-choices.qte.sequence";
    case "swipe": return "screen.flow-choices.qte.swipe";
    case "drag": return "screen.flow-choices.qte.drag";
    default: return "screen.flow-choices.qte";
  }
}

function qteKeyVariant(c: Row, locked: boolean): string | undefined {
  const q = c.qte;
  if (!q) return undefined;
  if (q.grade === "perfect" || q.grade === "good" || q.done) return "success";
  if (q.grade === "miss") return "failure";
  if (!c.enabled || locked) return "disabled";
  return undefined;
}

function buildState(view: FlowView | null, box?: VideoBox) {
  const win = view?.window ?? null;
  const vb = box ?? { left: 0, top: 0, width: 1, height: 1 };
  const spots: Spot[] = (view?.hotspots ?? []).map((h) => ({
    key: `${h.kind}:${h.id}:${h.choice}`,
    id: h.id,
    kind: h.kind === "inspect" ? "inspect" : "choice",
    shape: h.shape === "circle" ? "circle" : "rect",
    index: h.choice,
    left: vb.left + h.x * vb.width,
    top: vb.top + h.y * vb.height,
    width: h.width * vb.width,
    height: h.height * vb.height,
    label: h.label || view?.choices.find((c) => c.index === h.choice)?.text || h.id,
    inspected: h.inspected,
  }));
  if (!view || !win) {
    return { open: false, hasSpots: spots.length > 0, left: 0, locked: false, held: false, choices: [] as Row[], spots };
  }
  return {
    open: true,
    hasSpots: spots.length > 0,
    left: win.ticksTotal > 0 ? win.ticksLeft / win.ticksTotal : 0,
    locked: win.locked,
    held: win.held,
    choices: view.choices.map((c) => ({
      index: c.index,
      text: c.text,
      spans: c.spans ?? [],
      enabled: c.enabled,
      reason: c.reason ?? "",
      visited: Boolean(c.visited),
      isDefault: win.pending === null && c.index === win.defaultChoice,
      check: c.check ?? null,
      chosen: c.index === win.pending,
      qte: view.qtes.find((q) => q.choice === c.index) ?? null,
    })),
    spots,
  };
}

/**
 * Lets the player make a timed choice, press hotspots on the picture or answer
 * quick-time events in an interactive film: given the flow's current view.
 * An interactive film's choice window, hotspots, and rich QTE prompts over its
 * footage:
 * - Choice & non-cutting inspect hotspots align to `videoBox` (landscape or 9:16 portrait),
 *   supporting both `rect` and `circle` shapes.
 * - The countdown bar hides automatically when `window.held` (held or looping segments).
 * - Choice plates surface `reason`, `visited`, `check`, `defaultChoice`, and all QTE
 *   types (`press`, `hold`, `mash`, `timing` zone bar, `sequence`, `swipe`, `drag`),
 *   styled through the active UI pack's Button, Chip, Plate, Qte, Hold and Flow slots.
 *
 * Also known as: dialogue choices, branching choices, decision timer, quick time event, qte prompt, hotspots, timed choice.
 */
export function FlowChoices(props: FlowChoicesProps) {
  const now = createMemo(() => buildState(props.view, props.videoBox));
  return (
    <Show when={now().open || now().hasSpots}>
      <View class={`@container/flow-choices absolute inset-0 pointer-events-none ${packClass("Screen", "frame")} ${props.class ?? ""}`}>
        <Show when={now().hasSpots}>
          <View class="absolute inset-0 pointer-events-none">
            <For each={now().spots} key={(s) => s.key}>
              {(s) => (
                <Button
                  variant="ghost"
                  class={`flex-row items-center justify-center gap-1 absolute min-w-control min-h-control pointer-events-auto ${
                    s().shape === "circle" ? "rounded-full" : "rounded-control"
                  } ${packClass("Flow", "hotspot")} ${
                    s().kind === "inspect"
                      ? packClass("Flow", "hotspot", s().inspected ? "inspected" : "inspect")
                      : ""
                  }`}
                  label={s().label}
                  disabled={s().kind === "choice" && now().locked}
                  style={{
                    left: `${s().left * 100}%`,
                    top: `${s().top * 100}%`,
                    width: `${s().width * 100}%`,
                    height: `${s().height * 100}%`,
                  }}
                  onPress={(e) => {
                    if (s().kind === "inspect") {
                      props.onInspect?.(e, s().id);
                    } else if (!now().locked && s().index !== null) {
                      props.onChoose?.(e, s().index!);
                    }
                  }}
                >
                  <Show when={s().kind === "inspect" && s().label}>
                    <Text class={`text-sm font-semibold ${packClass("Plate", "frame", "tag")}`}>
                      {s().label}
                    </Text>
                  </Show>
                </Button>
              )}
            </For>
          </View>
        </Show>
        <Show when={now().open}>
          <View class="absolute inset-x-0 bottom-0 items-center pointer-events-none bg-linear-to-t from-shade-deep to-transparent pt-12 pb-hud px-hud">
            <View class="w-full items-center pb-xl px-12 @max-md/flow-choices:px-4 pointer-events-none">
              <View class="w-full max-w-pane-lg gap-2 pointer-events-none" role="group" label={t("screen.flow-choices.label")}>
                <Show when={!now().held}>
                  <Progress value={now().left * 100} />
                </Show>
                <View class="flex-row flex-wrap gap-2 @max-md/flow-choices:flex-col @max-md/flow-choices:flex-nowrap pointer-events-none">
                  <For each={now().choices} key={(c) => c.index}>
                    {(c) => (
                      <Button
                        variant={c().chosen ? "primary" : "neutral"}
                        class={`@Layout.viewport flex-col w-action min-h-control-lg items-center justify-center gap-1 py-2 px-3 pointer-events-auto transition-transform duration-control active:scale-press disabled:opacity-100 disabled:grayscale disabled:brightness-75 @max-md/flow-choices:@Layout.pane ${c().isDefault ? "ring-regular ring-gold" : ""}`}
                        current={c().chosen}
                        disabled={!c().enabled || now().locked}
                        onPress={(e) => {
                          if (c().enabled && !now().locked) props.onChoose?.(e, c().index);
                        }}
                      >
                        <View class="flex-row flex-wrap items-center justify-center gap-2">
                          <Show when={c().qte && c().qte!.action}>
                            <View class={`${packClass("Qte", "key")} ${packClass("Qte", "key", qteKeyVariant(c(), now().locked))}`}>
                              <Show when={c().enabled && !now().locked && !now().held && !c().qte!.done && c().qte!.grade === ""}>
                                <View class={packClass("Qte", "key-track")} />
                                <View class={packClass("Qte", "key-fill")} wipe={now().left} />
                              </Show>
                              <Text class="text-caption font-bold whitespace-nowrap" glyph={c().qte!.action} />
                            </View>
                          </Show>
                          <Show when={c().qte && (c().qte!.kind === "swipe" || c().qte!.kind === "drag")}>
                            <Text class="text-sm font-bold text-gold">
                              {`${t(qtePromptKey(c().qte!.kind))} ${DIR_ARROW[c().qte!.direction] ?? c().qte!.direction}`}
                            </Text>
                          </Show>
                          <Text class="text-lg font-semibold leading-snug text-center">{c().text}</Text>
                          <Show when={c().check}>
                            <Badge tone="accent" variant="soft">
                              {`${c().check!.stat} ${Math.round(c().check!.chance * 100)}%`}
                            </Badge>
                          </Show>
                          <Show when={c().visited}>
                            <Badge tone="neutral" variant="soft">
                              {t("screen.flow-choices.visited")}
                            </Badge>
                          </Show>
                        </View>
                        <Show when={!c().enabled && c().reason}>
                          <Text class="text-xs leading-snug text-center text-fg-muted">{c().reason}</Text>
                        </Show>
                        <Show when={c().qte !== null}>
                          <Show
                            when={c().qte!.kind === "timing"}
                            fallback={
                              <Show
                                when={c().qte!.kind === "hold"}
                                fallback={
                                  <View class="w-full gap-0.5">
                                    <Progress
                                      value={c().qte!.progress * 100}
                                      label={t(qtePromptKey(c().qte!.kind))}
                                      class="w-full"
                                    />
                                  </View>
                                }
                              >
                                <View class={packClass("Hold", "track")}>
                                  <View class={packClass("Hold", "fill")} style={{ width: `${c().qte!.progress * 100}%` }} />
                                </View>
                              </Show>
                            }
                          >
                            <View class={`relative w-full h-meter overflow-hidden ${packClass("Flow", "timing-track")}`}>
                              <View
                                class={`absolute inset-y-0 ${packClass("Flow", "timing-zone")}`}
                                style={{
                                  left: `${c().qte!.zoneStart * 100}%`,
                                  width: `${Math.max(0.04, c().qte!.zoneEnd - c().qte!.zoneStart) * 100}%`,
                                }}
                              />
                              <View
                                class={`absolute inset-y-0 w-indicator ${packClass("Flow", "timing-cursor")}`}
                                style={{ left: `${c().qte!.progress * 100}%` }}
                              />
                            </View>
                          </Show>
                          <Show when={c().qte!.grade}>
                            <Text class="text-sm font-bold text-gold">
                              {c().qte!.grade}
                            </Text>
                          </Show>
                        </Show>
                      </Button>
                    )}
                  </For>
                </View>
              </View>
            </View>
          </View>
        </Show>
      </View>
    </Show>
  );
}

const view = (pending: number | null, locked = false) => ({
  flow: 1, dialogue: "film", node: "Kitchen", segment: "base/segments/kitchen", texture: 0, time: 9, cut: 14,
  speed: 1, videoWidth: 1920, videoHeight: 1080,
  choices: [
    { index: 0, text: "Take the knife", enabled: true, reason: "", visited: false, spans: [] },
    { index: 1, text: "Open the door", enabled: true, reason: "", visited: true, spans: [] },
    { index: 2, text: "Hold to dodge", enabled: true, reason: "", visited: false, spans: [] },
    { index: 3, text: "Wait in the dark", enabled: false, reason: "Requires key", visited: false, spans: [] },
  ],
  window: { ticksLeft: 180, ticksTotal: 300, defaultChoice: 1, pending, locked, held: false },
  hotspots: [
    { choice: 0, id: "knife", kind: "choice", shape: "rect", x: 0.58, y: 0.3, width: 0.14, height: 0.22, label: "Knife", inspected: false },
    { choice: -1, id: "note", kind: "inspect", shape: "circle", x: 0.25, y: 0.45, width: 0.1, height: 0.1, label: "Read note", inspected: false },
  ],
  qtes: [{ choice: 2, kind: "hold", action: "confirm", direction: "", progress: 0.45, zoneStart: 0, zoneEnd: 0, grade: "", done: false }],
  previous: 0, mix: 1, paused: false, held: false, looping: false, buffering: false, bufferProgress: 1, fit: "cover", chapter: "", ending: "", ended: false,
}) as unknown as FlowView;

export const fixtures: Record<string, Partial<FlowChoicesProps>> = {
  default: { view: view(1) },
  locked: { view: view(1, true) },
  closed: { view: null },
};
