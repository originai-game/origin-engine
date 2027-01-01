// What covers the street until it can be shown: the night, the sign, and how
// much of it is there.
import { Text, View, t, type LoadingView, type UiChild } from "@origingame/engine/ui";
import { Progress } from "@origingame/engine/ui/controls";
import { Neon } from "./paper.tsx";

export function LoadingCover(view: LoadingView): UiChild {
  return (
    <View part="loading-night" class="absolute inset-0 flex-col justify-center items-start px-14 gap-6 short:px-6 short:gap-3 phone:px-6">
      <Neon />
      <View class="w-96 short:w-64 phone:w-64 flex-col gap-3">
        <Progress part="loading" value={100 * view.progress} label={t("title.name")} />
        <Text part="loading-line" class="text-xl short:text-base">{view.stage || t("load.dark")}</Text>
      </View>
    </View>
  );
}
