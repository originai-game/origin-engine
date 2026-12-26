import { Show, Text, View, t, useRead, useResource, useWorld, type UiChild } from "@origingame/engine/ui";
import { MenuEntry, MenuList } from "@origingame/engine/ui/controls";
import { stopwatch } from "./hud.tsx";
import { Rally, medals } from "./rally.ts";
import { screens, sendCommand } from "./ui.tsx";

const MEDAL = ["gold", "silver", "bronze"] as const;

/** The end of a run: the time and its medal, or where the clock ran out. */
const Result = () => {
  const world = useWorld(), r = useResource(Rally);
  const won = () => r()?.phase === 2;
  const medal = useRead((w) => { const run = w.resource(Rally); return run.ok ? medals(w).findIndex((m) => run.value.splitTime <= m) : -1; });
  const line = (label: string, value: string, part: string) => (
    <View class="flex-row justify-between items-baseline gap-12"><Text part="result-label">{label}</Text><Text part={part}>{value}</Text></View>
  );
  return (
    <View class="absolute inset-0 flex-col justify-center items-start px-14 gap-8">
      <View class="flex-col gap-1">
        <Text role="heading" level={1} part="title">{won() ? stopwatch(r()?.splitTime ?? 0) : t("result.out")}</Text>
        <Show when={won()}><Text part={`medal-${MEDAL[medal() ?? -1] ?? "none"}`}>{t(`result.${MEDAL[medal() ?? -1] ?? "none"}`)}</Text></Show>
        <Show when={won() && r()?.record === 1}><Text part="split">{t("result.record")}</Text></Show>
      </View>
      <View part="result" class="flex-col gap-2 w-96 p-5">
        {[0, 1, 2, 3].map((i) => line(t("result.split", { n: i + 1 }), (r()?.times.length ?? 0) > i ? stopwatch(r()!.times[i]!) : "–", "result-value"))}
        <Show when={(r()?.penalty ?? 0) > 0}>{line(t("result.penalty"), `+${r()?.penalty ?? 0} s`, "result-value")}</Show>
        <Show when={won()}>{line(t("result.best"), stopwatch(r()?.best ?? 0), "result-value")}</Show>
      </View>
      <MenuList label={t("result.menu")} wrap>
        <MenuEntry id="retry" label={t("result.retry")} autofocus onPress={() => sendCommand(world, "start")} />
        <MenuEntry id="quit" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
      </MenuList>
    </View>
  );
};

// Project-owned screen routes opened with showScreen(world, name).
export default { result: Result } as Record<string, () => UiChild>;
