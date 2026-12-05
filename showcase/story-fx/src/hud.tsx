// The film's HUD over the flow: the vigil's dialogue box and quest tracker,
// and the Archive's reading plate (volume, pack, spell) with its page controls.
import { og, type World } from "@origingame/engine";
import { Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { FlowScreen, HudDivider, HudLabel, HudPlate, LoadingScreen, Conversation, QuestTracker } from "@origingame/engine/ui/components";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { archiveOf, sendArchive, stageProgress } from "./archive.ts";
import { filmFlow } from "./film.ts";
import { VOLUMES } from "../lib/volumes.ts";

interface Reply {
  readonly id: string;
  readonly number: number;
  readonly text: string;
  readonly used: boolean;
  readonly tag?: string;
  readonly tagTone?: "danger";
}

export interface HudState {
  readonly talking: boolean;
  readonly seq: number;
  readonly speaker: string;
  readonly portrait: number;
  readonly line: string;
  readonly replies: readonly Reply[];
  readonly quest: string;
  readonly steps: ReadonlyArray<{ id: string; text: string; done: boolean }>;
  readonly gallery: boolean;
  readonly volume: number;
  readonly pack: string;
  readonly bundled: boolean;
  readonly layered: boolean;
  readonly credit: string;
  readonly spell: string;
  readonly exhibit: number;
  readonly exhibits: number;
  readonly turning: boolean;
  readonly loading: boolean;
  readonly loaded: number;
  /** The string key naming where the loading screen leads. */
  readonly place: string;
  readonly keyArt: number;
  /** The film's flow entity (0 before it starts), which FlowScreen draws. */
  readonly flow: number;
}

const EMPTY: HudState = {
  talking: false, seq: 0, speaker: "", portrait: 0, line: "", replies: [], quest: "", steps: [],
  gallery: false, volume: 0, pack: "", bundled: false, layered: false, credit: "", spell: "", exhibit: 0, exhibits: 0, turning: true,
  loading: false, loaded: 0, place: "flow.node.vigil", keyArt: 0, flow: 0,
};

/** Where each live node takes place, for the loading screen. */
const PLACES: Readonly<Record<string, string>> = {
  rite_flame: "flow.node.flame",
  rite_storm: "flow.node.storm",
  rite_frost: "flow.node.frost",
  archive: "flow.node.archive",
};

export function hudStore(world: World) {
  return og.ui.scope(world, "archive").writable<HudState>("hud", EMPTY);
}

const pretty = (id: string) => id.replace(/[_-]+/g, " ").replace(/([a-z])([A-Z0-9])/g, "$1 $2").replace(/\b\w/g, (c) => c.toUpperCase());

const PORTRAITS = "base/portraits/";

/** A speaker's portrait, named under base/portraits/ so the publish build keeps that folder alone. */
function portraitOf(world: World, path: string): number {
  if (!path.startsWith(PORTRAITS)) return 0;
  const tex = og.load.texture(world, `base/portraits/${path.slice(PORTRAITS.length)}`);
  return tex.ok ? (tex.value as unknown as number) : 0;
}

function keyArtOf(world: World): number {
  const tex = og.load.texture(world, "base/ui/key-art");
  return tex.ok ? (tex.value as unknown as number) : 0;
}

/** Mirror the conversation, the quest and the gallery into the HUD's store (presentation only). */
export function syncHud(world: World) {
  const a = archiveOf(world);
  const flow = filmFlow(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  const line = a.conversation !== 0 ? og.story.view(world, a.conversation) : null;
  const quest = og.story.quest(world, "rekindle");
  const v = VOLUMES[a.volume]!;
  const talking = line !== null && !line.ended && view?.node === "vigil";
  const next: HudState = {
    talking,
    seq: line?.seq ?? 0,
    speaker: line?.speaker.name ?? "",
    portrait: talking ? portraitOf(world, line!.speaker.portrait) : 0,
    line: line?.text ?? "",
    replies: (line?.choices ?? []).map((c, i) => ({
      id: c.id,
      number: i + 1,
      text: c.enabled ? c.text : `${c.text}`,
      used: c.visited || !c.enabled,
      ...(c.enabled ? {} : { tag: c.reason, tagTone: "danger" as const }),
    })),
    quest: quest && view?.node === "vigil" ? quest.title : "",
    steps: (quest?.objectives ?? []).map((o) => ({ id: o.id, text: o.text, done: o.done })),
    gallery: view?.node === "archive" && a.open === 1,
    volume: a.volume,
    pack: v.pack,
    bundled: v.bundled,
    layered: v.layered === true,
    credit: v.credit,
    spell: pretty(v.exhibits[a.exhibit]?.id ?? ""),
    exhibit: a.exhibit,
    exhibits: v.exhibits.length,
    turning: a.turning === 1,
    loading: a.loading === 1,
    place: PLACES[view?.node ?? ""] ?? "flow.node.vigil",
    loaded: a.loading === 1 ? Math.round(stageProgress(world) * 100) / 100 : 0,
    keyArt: a.loading === 1 ? keyArtOf(world) : 0,
    flow: (flow ?? 0) as number,
  };
  const store = hudStore(world);
  const prev = og.ui.scope(world, "archive").get(store);
  if (JSON.stringify(prev) !== JSON.stringify(next)) must(store.set(next));
}

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export function renderHud(world: World) {
  const hud = useStore(hudStore(world));
  return (
    <View class="absolute inset-0 pointer-events-none">
      <Show when={hud().flow !== 0}>
        <FlowScreen class="absolute inset-0" flow={hud().flow as never} />
      </Show>
      <Show when={hud().loading}>
        <LoadingScreen class="pointer-events-auto" keyArt={hud().keyArt as never} place={t(hud().place)} tip={t("loading.tip")} progress={hud().loaded} />
      </Show>
      <Show when={hud().quest !== ""}>
        <HudDock slot="objectives" fallbackZone="top-start" class="max-w-pane-sm">
          <QuestTracker label={t("quest.label")} name={hud().quest} steps={hud().steps} distance="" />
        </HudDock>
      </Show>
      <Show when={hud().talking}>
        <HudDock slot="dialogue" fallbackZone="bottom-center" class="w-full max-w-pane-lg pointer-events-auto">
          <Conversation
            speaker={hud().speaker}
            portrait={hud().portrait as never}
            line={hud().line}
            rate={40}
            replies={hud().replies}
            selected=""
            onNext={() => sendArchive(world, "next")}
            onReply={(_, key) => {
              if (key) sendArchive(world, "reply", key);
            }}
          />
        </HudDock>
      </Show>
      <Show when={hud().gallery}>
        <HudDock slot="gallery" fallbackZone="top-start" class="max-w-pane-sm">
          <HudPlate variant="tactical" accent="start" tone="gold" class="gap-y-1.5">
            <HudLabel class="text-gold">{t("gallery.title")}</HudLabel>
            <Text class="text-xl font-semibold leading-snug text-fg">{hud().pack}</Text>
            <View class="flex-row flex-wrap items-center gap-x-2.5 gap-y-1">
              <HudLabel class="tabular-nums">{t("gallery.volume", { n: hud().volume + 1, total: VOLUMES.length })}</HudLabel>
              <HudDivider />
              <HudLabel class={hud().bundled ? "text-success" : "text-fg"}>{hud().bundled ? t("gallery.bundled") : t("gallery.downloadable")}</HudLabel>
              <HudDivider />
              <HudLabel>{hud().layered ? t("gallery.2d") : t("gallery.3d")}</HudLabel>
            </View>
            <Text class="text-sm text-fg-muted">{hud().credit}</Text>
          </HudPlate>
        </HudDock>
        <HudDock slot="spell" fallbackZone="bottom-start" class="max-w-pane-sm">
          <HudPlate variant="ribbon" accent="start" tone="gold" class="gap-x-3 items-center">
            <Text class="text-2xl font-semibold text-fg">{hud().spell}</Text>
            <HudLabel class="tabular-nums">{t("gallery.effect", { n: hud().exhibit + 1, total: hud().exhibits })}</HudLabel>
          </HudPlate>
        </HudDock>
        <HudDock slot="pages" fallbackZone="bottom-end" class="pointer-events-auto">
          <View class="flex-row gap-x-2">
            <Button onPress={() => sendArchive(world, "prev")} label={t("gallery.prev")}><Text>{t("gallery.prev")}</Text></Button>
            <Button onPress={() => sendArchive(world, "replay")} label={t("gallery.replay")}><Text>{t("gallery.replay")}</Text></Button>
            <Button onPress={() => sendArchive(world, "turning")} label={hud().turning ? t("gallery.auto") : t("gallery.manual")}>
              <Text>{hud().turning ? t("gallery.auto") : t("gallery.manual")}</Text>
            </Button>
            <Button onPress={() => sendArchive(world, "next-volume")} label={t("gallery.next")}><Text>{t("gallery.next")}</Text></Button>
            <Button onPress={() => sendArchive(world, "leave")} label={t("flow.leave")}><Text>{t("flow.leave")}</Text></Button>
          </View>
        </HudDock>
      </Show>
    </View>
  );
}
