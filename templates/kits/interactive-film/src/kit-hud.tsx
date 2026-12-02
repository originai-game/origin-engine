import { og, type World } from "@origingame/engine";
import { Show, Text, View, t, useStore } from "@origingame/engine/ui";
import { HudDivider, HudLabel, HudPlate } from "@origingame/engine/ui/components";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { sendShell } from "./shell-state.ts";

export type FilmToastTone = "" | "clue" | "good" | "miss";

export interface FilmHudState {
  chapter: string;
  trust: number;
  clue: boolean;
  steady: boolean;
  qteGrade: string;
  toastTitle: string;
  toastDetail: string;
  toastTone: FilmToastTone;
}

export function filmHudStore(world: World) {
  return og.ui.scope(world, "film").writable<FilmHudState>("hud", {
    chapter: "",
    trust: 0,
    clue: false,
    steady: false,
    qteGrade: "",
    toastTitle: "",
    toastDetail: "",
    toastTone: "",
  });
}

function qteLabel(grade: string): string {
  if (grade === "perfect") return t("film.hud.qte.perfect");
  if (grade === "good") return t("film.hud.qte.good");
  if (grade === "miss") return t("film.hud.qte.miss");
  return "";
}

function resolveKey(key: string): string {
  if (!key) return "";
  const label = t(key);
  return label !== key ? label : key;
}

function qteToneClass(grade: string): string {
  if (grade === "perfect") return "text-gold";
  if (grade === "good") return "text-success";
  if (grade === "miss") return "text-danger";
  return "";
}

function toastToneClass(tone: FilmToastTone): string {
  if (tone === "clue") return "text-gold";
  if (tone === "good") return "text-success";
  if (tone === "miss") return "text-danger";
  return "text-fg";
}

export function renderFilmHud(world: World) {
  const hud = useStore(filmHudStore(world));
  const chapterText = () => resolveKey(hud().chapter);
  const toastTitle = () => resolveKey(hud().toastTitle);
  const toastDetail = () => resolveKey(hud().toastDetail);
  return (
    <View class="absolute inset-0 pointer-events-none">
      <HudDock slot="film-status" fallbackZone="top-start" class="max-w-pane-sm">
        <HudPlate variant="tactical" accent="start" tone="gold" class="scheme-dark gap-y-1.5">
          <Show when={chapterText() !== ""}>
            <Text class="text-base font-semibold leading-snug text-fg">{chapterText()}</Text>
          </Show>
          <View class="flex-row flex-wrap items-center gap-x-2.5 gap-y-1">
            <HudLabel class="text-fg tabular-nums">
              {t("film.hud.trust", { value: hud().trust })}
            </HudLabel>
            <HudDivider />
            <HudLabel class={hud().clue ? "text-gold" : ""}>
              {hud().clue ? t("film.hud.clue.found") : t("film.hud.clue.missing")}
            </HudLabel>
            <Show when={hud().steady}>
              <HudDivider />
              <HudLabel class="text-success">
                {t("film.hud.steady")}
              </HudLabel>
            </Show>
            <Show when={hud().qteGrade !== ""}>
              <HudDivider />
              <HudLabel class={qteToneClass(hud().qteGrade)}>
                {qteLabel(hud().qteGrade)}
              </HudLabel>
            </Show>
          </View>
        </HudPlate>
      </HudDock>
      <Show when={toastTitle() !== ""}>
        <HudDock slot="film-feedback" fallbackZone="top-center" class="max-w-pane-xs">
          <HudPlate variant="minimal" side="center" class="scheme-dark gap-y-0.5 items-center">
            <Text class={`text-sm font-bold uppercase tracking-label text-center ${toastToneClass(hud().toastTone)}`}>
              {toastTitle()}
            </Text>
            <Show when={toastDetail() !== ""}>
              <Text class="text-xs text-fg-muted text-center">{toastDetail()}</Text>
            </Show>
          </HudPlate>
        </HudDock>
      </Show>
      <HudDock slot="film-branches" fallbackZone="top-end" order={-5}>
        <View class="scheme-dark">
          <Button onPress={() => sendShell(world, "flowchart")} label={t("film.hud.chart")}>
            <Text>{t("film.hud.chart")}</Text>
          </Button>
        </View>
      </HudDock>
    </View>
  );
}
