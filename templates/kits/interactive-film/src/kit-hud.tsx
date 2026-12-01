import { og, type World } from "@origingame/engine";
import { Show, Text, View, packClass, t, useStore } from "@origingame/engine/ui";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { HudDock } from "@origingame/engine/ui/layout/hud-stage.tsx";
import { sendShell } from "./shell-state.ts";

export interface FilmHudState {
  chapter: string;
  trust: number;
  clue: boolean;
  qteGrade: string;
}

export function filmHudStore(world: World) {
  return og.ui.scope(world, "film").writable<FilmHudState>("hud", {
    chapter: "",
    trust: 0,
    clue: false,
    qteGrade: "",
  });
}

function qteLabel(grade: string): string {
  if (grade === "perfect") return t("film.hud.qte.perfect");
  if (grade === "good") return t("film.hud.qte.good");
  if (grade === "miss") return t("film.hud.qte.miss");
  return "";
}

export function renderFilmHud(world: World) {
  const hud = useStore(filmHudStore(world));
  const chapterText = () => {
    const key = hud().chapter;
    if (!key) return "";
    const label = t(key);
    return label !== key ? label : key;
  };
  return (
    <View class="absolute inset-0 pointer-events-none scheme-dark">
      <HudDock slot="film-status" fallbackZone="top-start" class="max-w-pane-sm">
        <View class={`flex-col gap-1 px-3 py-2 rounded-panel ${packClass("Plate", "frame")}`}>
          <Show when={chapterText() !== ""}>
            <Text class="text-sm font-semibold leading-snug text-fg">{chapterText()}</Text>
          </Show>
          <View class="flex-row flex-wrap items-center gap-2">
            <Text class={`text-xs font-semibold ${packClass("Chip", "frame")}`}>
              {t("film.hud.trust", { value: hud().trust })}
            </Text>
            <Text class={`text-xs font-semibold ${packClass("Chip", "frame")}`}>
              {hud().clue ? t("film.hud.clue.found") : t("film.hud.clue.missing")}
            </Text>
            <Show when={hud().qteGrade !== ""}>
              <Text class={`text-xs font-bold uppercase tracking-wide ${packClass("Chip", "frame")}`}>
                {qteLabel(hud().qteGrade)}
              </Text>
            </Show>
          </View>
        </View>
      </HudDock>
      <HudDock slot="film-branches" fallbackZone="top-end" order={-5}>
        <Button onPress={() => sendShell(world, "flowchart")} label={t("film.hud.chart")}>
          <Text>{t("film.hud.chart")}</Text>
        </Button>
      </HudDock>
    </View>
  );
}
