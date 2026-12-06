import { For, Show, Text, View, useStore, useWorld, packClass, t } from "@origingame/engine/ui";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { Panel } from "@origingame/engine/ui/controls/panel.tsx";
import { Badge } from "@origingame/engine/ui/controls/badge.tsx";
import { ScreenStage } from "@origingame/engine/ui/layout/screen-stage.tsx";
import { sendShell } from "./shell-state.ts";
import { kitOutcome } from "./kit-outcome.ts";

function resolveCopy(keyOrText: string, fallbackKey: string): string {
  if (!keyOrText) return t(fallbackKey);
  const localized = t(keyOrText);
  return localized !== keyOrText ? localized : keyOrText;
}

export function KitResultsScreen() {
  const world = useWorld();
  const outcome = useStore(kitOutcome(world));
  return (
    <ScreenStage stageClass="@container/stage" screen="results" arrangement="center" measure="md" glass>
      <Panel
        class="w-full"
        title={resolveCopy(outcome().title, "kit.outcome.victory")}
        icon={outcome().won ? "crown" : "skull"}
        footer={() => (
          <View class="flex-row gap-sm ms-auto">
            <Button variant="neutral" onPress={() => sendShell(world, "menu")}><Text>{t("screen.results.continue")}</Text></Button>
            <Button variant="primary" autofocus onPress={() => sendShell(world, "new")}><Text>{t("screen.results.again")}</Text></Button>
          </View>
        )}
      >
        <View class="flex-col gap-md">
          <Show when={outcome().grade !== ""}>
            <View class="flex-row items-center gap-sm">
              <Badge tone="gold">{outcome().grade}</Badge>
            </View>
          </Show>
          <View class="flex-col gap-xs">
            <For each={outcome().stats}>
              {(row) => (
                <View class={`flex-row items-center justify-between px-sm py-xs ${packClass("Surface", "row")}`}>
                  <Text class="text-fg-muted">{resolveCopy(row().name, row().name)}</Text>
                  <Text class="font-bold tabular-nums text-fg">{String(row().value)}</Text>
                </View>
              )}
            </For>
          </View>
        </View>
      </Panel>
    </ScreenStage>
  );
}

export function KitGameOverScreen() {
  const world = useWorld();
  const outcome = useStore(kitOutcome(world));
  return (
    <ScreenStage stageClass="@container/stage" screen="game-over" arrangement="center" measure="sm" glass>
      <Panel
        class="w-full"
        title={resolveCopy(outcome().title, "kit.outcome.defeat")}
        icon="skull"
        footer={() => (
          <View class="flex-row gap-sm ms-auto">
            <Button variant="neutral" onPress={() => sendShell(world, "menu")}><Text>{t("screen.game-over.quit")}</Text></Button>
            <Button variant="primary" autofocus onPress={() => sendShell(world, "new")}><Text>{t("screen.game-over.retry")}</Text></Button>
          </View>
        )}
      >
        <View class="flex-row items-center justify-between px-sm py-xs">
          <Text class="text-fg-muted">{`${outcome().score}`}</Text>
          <Text class="text-accent-ink font-bold">{`${outcome().best}`}</Text>
        </View>
      </Panel>
    </ScreenStage>
  );
}
