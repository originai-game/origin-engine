// What covers the street until it can be shown: the night, the sign, and how
// much of it is there. Alone on the screen and opaque from its first quad, so a
// browser shows it while the pipelines behind it still compile.
import { og } from "@origingame/engine";
import { Show, Text, View, t, useRead, type UiChild } from "@origingame/engine/ui";
import { Progress } from "@origingame/engine/ui/controls";
import { Neon } from "./paper.tsx";

/** Half the bar is the street being built, half the pipelines that draw it. */
export function LoadingCover(): UiChild {
  let shown = 0;
  const status = useRead((world) => {
    const s = og.loading.status(world);
    const drawn = s.fraction < 1 || !s.pipelinesRequested ? 0 : s.pipelinesReady / s.pipelinesRequested;
    // More pipelines are asked for as others finish; the bar does not go back.
    shown = Math.max(shown, Math.round(50 * s.fraction + 50 * drawn));
    return { shown, stage: s.stage };
  });
  return (
    <View part="loading-night" class="absolute inset-0 pointer-events-auto flex-col justify-center items-start px-14 gap-6 short:px-6 short:gap-3 phone:px-6">
      <Neon />
      <View class="w-96 short:w-64 phone:w-64 flex-col gap-3">
        <Progress part="loading" value={status()?.shown ?? 0} label={t("title.name")} />
        <Show when={status()?.stage}><Text part="loading-line" class="text-xl short:text-base">{t(`load.${status()!.stage}`)}</Text></Show>
      </View>
    </View>
  );
}
