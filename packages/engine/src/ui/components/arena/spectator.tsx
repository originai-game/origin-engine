import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Button } from "../../controls/button";
import { Toolbar } from "../../controls/toolbar";
import { useDockedHudSlot } from "../../layout/hud-stage";
import "./spectator.en.strings.ts";

export interface SpectatorTarget {
  /** Their stable key, reported back with follow. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** Their side as the game words it; empty hides it. */
  team?: string;
  /** a or b colours their chip and the followed plate; empty (or any other word) for none. */
  side?: string;
  /** Their portrait texture on the followed plate (0 shows the icon); chips always show the icon. */
  portrait?: Texture | 0;
  /** An icon shown while no portrait is set; empty takes a person. */
  icon?: string;
  /** A line about them (Alive, Respawning · 4s, Disconnected); empty hides it. */
  detail?: string;
  /** Their chip cannot be pressed; the game decides which subjects can be followed. Default false. */
  disabled?: boolean;
}

export interface ArenaSpectatorProps {
  /** Classes applied last to the root. */
  class?: string;
  /** Heading; empty uses Spectating. */
  title?: string;
  /** Match status, broadcast delay or disabled reason, as the game words it; empty hides it. */
  detail?: string;
  /** The subjects the game offers. follow reports their stable id. */
  targets?: ReadonlyArray<SpectatorTarget>;
  /** The followed subject id. Empty means no chosen subject; freeCamera takes precedence over its selected state. */
  selected?: string;
  /** Free camera active; choosing a subject only reports follow, leaving the game to change camera mode. Default false. */
  freeCamera?: boolean;
  /** Show and enable the free camera action; false omits it. Default true. */
  canFree?: boolean;
  /** Enable previous and next. The game owns cycling order and wrapping. Default true. */
  canCycle?: boolean;
  /** Enable Leave; false keeps the exit visible but disabled. Default true. */
  canLeave?: boolean;
  /** Waiting for subjects; hides stale chips and disables camera actions, but not Leave. Default false. */
  loading?: boolean;
  /** Fires when the player presses a subject's chip, with the event and its id. */
  onFollow?: (e: UiEvent, id: string) => void;
  /** Fires when the player presses the previous arrow or uses tabPrev, with the event; only while cycling is enabled and there are subjects. */
  onPrevious?: (e: UiEvent) => void;
  /** Fires when the player presses the next arrow or uses tabNext, with the event; only while cycling is enabled and there are subjects. */
  onNext?: (e: UiEvent) => void;
  /** Fires when the player presses Free camera, with the event. */
  onFree?: (e: UiEvent) => void;
  /** Fires when the player presses Leave, with the event. */
  onLeave?: (e: UiEvent) => void;
}

function side(s: string | undefined): "a" | "b" | "none" {
  return s == "a" || s == "b" ? s : "none";
}

/**
 * Lets someone watching a match choose whom to follow or switch to a free
 * camera, from `targets` and the `selected` one, with previous, next and Leave.
 * A spectator's broadcast bar along the foot of the match: a LIVE tag with
 * the mode and the game's status line, the followed player large on a
 * lower-third plate (portrait, name, team, state) between previous and
 * next arrows (tabPrev/tabNext too), a strip of player chips to jump to,
 * and Free camera and Leave. It reports intents; the game moves the camera.
 *
 * Also known as: spectator hud, spectate mode, observer bar, follow camera, broadcast bar, killcam selector.
 */
export function ArenaSpectator(props: ArenaSpectatorProps) {
  const slot = useDockedHudSlot();
  const heading = () => (props.title ?? "") != "" ? props.title : t("spectator.title");
  const targets = () => props.targets ?? [];
  const followed = (id: string) => !props.freeCamera && props.selected == id;
  const current = () => props.freeCamera ? undefined : targets().find((p) => p.id == props.selected);
  const cycle = () => !props.loading && (props.canCycle ?? true) && targets().length > 0;
  return (
    <View
      class={`@container/spectator-body group/spectator w-full max-w-full flex-col gap-y-2 ${packClass("ArenaSpectator", "root")} ${props.class ?? ""}`}
      label={heading()}
      busy={props.loading}
      data-compact={slot?.().compact}
      onAction={{ tabPrev: (e) => { if (cycle()) props.onPrevious?.(e); }, tabNext: (e) => { if (cycle()) props.onNext?.(e); } }}
    >
      <View class="flex-row flex-wrap items-center gap-x-3 gap-y-1 w-full">
        <View class={`@Layout.content flex-row items-center gap-x-1.5 ${packClass("ArenaSpectator", "live")}`}>
          <View class={`size-dot ${packClass("ArenaSpectator", "live-dot")}`} aria-hidden="true" />
          <Text>{t("spectator.live")}</Text>
        </View>
        <Text class={`@Layout.content ${packClass("ArenaSpectator", "heading")}`}>{heading()}</Text>
        <Show when={(props.detail ?? "") != ""}>
          <Text class={`@Layout.text truncate ${packClass("ArenaSpectator", "detail")}`}>{props.detail}</Text>
        </Show>
      </View>
      <View class={`flex-row items-center gap-x-3 w-full @max-reflow/spectator-body:flex-wrap @max-reflow/spectator-body:gap-y-2 ${packClass("ArenaSpectator", "bar")}`}>
        <Button variant="ghost" class={`@Layout.content size-control-lg p-0 ${packClass("ArenaSpectator", "step")}`} label={t("spectator.previous")} disabled={!cycle()} onPress={(e) => props.onPrevious?.(e)}>
          <Icon class="size-icon-xl" name="chevronLeft" />
        </Button>
        <View class={`@Layout.fill flex-row items-center gap-x-3 min-w-0 ${packClass("ArenaSpectator", "focus", side(current()?.side))}`} role="status" label={props.freeCamera ? t("spectator.free") : current() ? t("spectator.following") : t("spectator.choose")}>
          <View class={`@Layout.content size-xxl overflow-hidden flex-row items-center justify-center ${packClass("ArenaSpectator", "portrait", side(current()?.side))}`} cue="pop" cueKey={props.freeCamera ? "free" : props.selected}>
            <Show when={(current()?.portrait ?? 0) != 0} fallback={<Icon class="size-icon-art" name={props.freeCamera ? "eye" : (current()?.icon || "person")} />}>
              <Image class="size-full object-cover" src={current()?.portrait ?? 0} />
            </Show>
          </View>
          <View class="@Layout.fill flex-col min-w-0">
            <Text class={`@Layout.text truncate ${packClass("ArenaSpectator", "target")}`}>
              {props.freeCamera ? t("spectator.free") : current()?.name ?? t("spectator.choose")}
            </Text>
            <Show when={current()}>
              <Text class={`@Layout.text truncate ${packClass("ArenaSpectator", "player-detail")}`}>
                {[current()?.team ?? "", current()?.detail ?? ""].filter((s) => s != "").join(" · ")}
              </Text>
            </Show>
          </View>
        </View>
        <Button variant="ghost" class={`@Layout.content size-control-lg p-0 ${packClass("ArenaSpectator", "step")}`} label={t("spectator.next")} disabled={!cycle()} onPress={(e) => props.onNext?.(e)}>
          <Icon class="size-icon-xl" name="chevronRight" />
        </Button>
        <Toolbar class="@Layout.content flex-row items-center gap-2" label={heading()}>
          <Show when={props.canFree ?? true}>
            <Button variant="neutral" leadingIcon="eye" label={t("spectator.free")} pressed={props.freeCamera} disabled={props.loading} onPress={(e) => props.onFree?.(e)} data-selected={props.freeCamera === true}>
              <Text>{t("spectator.free")}</Text>
            </Button>
          </Show>
          <Button variant="ghost" leadingIcon="back" label={t("spectator.leave")} disabled={!(props.canLeave ?? true)} onPress={(e) => props.onLeave?.(e)}>
            <Text>{t("spectator.leave")}</Text>
          </Button>
        </Toolbar>
      </View>
      <Show when={props.loading} fallback={
        <Show when={targets().length} fallback={<Text class={packClass("ArenaSpectator", "note")} role="status">{t("spectator.empty")}</Text>}>
          <Scroll class={`w-full ${packClass("ArenaSpectator", "strip")}`} contentClass="@Layout.content p-0.5">
            <Toolbar class="flex-row flex-nowrap items-stretch gap-2 p-0 bg-none bg-transparent shadow-none inset-ring-0 border-0" label={t("spectator.targets")}>
              <For each={targets()} key={(p) => p.id}>
                {(p) => (
                  <Button variant="ghost"
                    class={`@Layout.content flex-row items-center gap-x-2 min-w-5xl max-w-6xl min-h-control-lg py-1.5 px-3 normal-case tracking-normal ${packClass("ArenaSpectator", "chip", side(p().side))} ${followed(p().id) ? packClass("ArenaSpectator", "chip", "on") : ""}`}
                    label={p().name}
                    description={p().detail}
                    pressed={followed(p().id)}
                    disabled={p().disabled}
                    onPress={(e) => props.onFollow?.(e, p().id)}
                    data-selected={followed(p().id)}
                  >
                    <Icon class="@Layout.content size-icon-xl" name={p().icon || "person"} />
                    <View class="@Layout.fill flex-col items-start min-w-0">
                      <Text class={`max-w-full truncate ${packClass("ArenaSpectator", "name")}`}>{p().name}</Text>
                      <Show when={(p().detail ?? "") != ""}>
                        <Text class={`max-w-full truncate ${packClass("ArenaSpectator", "chip-detail")}`}>{p().detail}</Text>
                      </Show>
                    </View>
                  </Button>
                )}
              </For>
            </Toolbar>
          </Scroll>
        </Show>
      }>
        <Text class={packClass("ArenaSpectator", "note")} role="status">{t("spectator.loading")}</Text>
      </Show>
    </View>
  );
}

const TARGETS: SpectatorTarget[] = [
  { id: "rhea", name: "Rhea", team: "Blue", side: "a", icon: "sword", detail: "Alive · 9 / 5 / 11" },
  { id: "kai", name: "Kai", team: "Blue", side: "a", icon: "shield", detail: "Alive · 12 / 4 / 6" },
  { id: "ana", name: "Ana", team: "Blue", side: "a", icon: "heart", detail: "Disconnected", disabled: true },
  { id: "rook", name: "Rook", team: "Red", side: "b", icon: "bolt", detail: "Respawning · 4s" },
  { id: "wren", name: "Wren", team: "Red", side: "b", icon: "leaf", detail: "Alive · 6 / 9 / 7" },
];

export const fixtures: Record<string, Partial<ArenaSpectatorProps>> = {
  default: { title: "", detail: "Ranked · Round 3 · Broadcast delay 10s", targets: TARGETS, selected: "rook", freeCamera: false, canFree: true, canCycle: true, canLeave: true, loading: false },
  free: { targets: TARGETS, freeCamera: true, detail: "Ranked · Round 3" },
  disabled: { targets: TARGETS, selected: "kai", canFree: false, canCycle: false, canLeave: false, detail: "Camera controls locked during replay transition" },
  loading: { loading: true },
  empty: { targets: [], selected: "", detail: "Waiting for players to join" },
  overflow: { title: "Championship Series · Grand Final spectator view", detail: "Map 5 of 5 · Overtime · Broadcast delay 120s · Caster audio on", targets: [{ id: "long", name: "Maximilian Vandenberghe-Okonkwo", team: "The Northern Champions", side: "a", icon: "crown", detail: "Respawning at the eastern forward base in 12 seconds" }, ...TARGETS], selected: "long" },
};
