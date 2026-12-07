// The review matrix composes real built-in UI components over each look's scene.
import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { mount, Text, useStore, View } from "@origingame/engine/ui";
import { ScreenStage } from "@origingame/engine/ui/layout/screen-stage.tsx";
import { Wordmark } from "@origingame/engine/ui/components/base/wordmark.tsx";
import { Badge } from "@origingame/engine/ui/controls/badge.tsx";
import { Button } from "@origingame/engine/ui/controls/button.tsx";
import { Panel } from "@origingame/engine/ui/controls/panel.tsx";

const press = () => {};
const page = (world: World) => og.ui.scope(world, "look-review").writable("page", "play");

export function screen(world: World, args: readonly string[]) {
  page(world).set(args[0] ?? "play");
}

export function reviewUi(world: World) {
  mount(world, () => {
    const shown = useStore(page(world));
    return (
      <View class="absolute inset-0">
        {shown() === "title" ? (
          <ScreenStage stageClass="@container/stage" screen="title" arrangement="center" keyArt={0}>
            <View class="@Layout.fill items-center justify-center gap-y-2xl">
              <Wordmark name="Lantern Valley" tagline="A journey through light and colour" size="hero" />
              <Button variant="primary" size="lg" onPress={press}><Text>Press any button</Text></Button>
            </View>
          </ScreenStage>
        ) : shown() === "results" ? (
          <ScreenStage stageClass="@container/stage" screen="results" arrangement="center" measure="md" glass>
            <Panel
              class="w-full"
              title="Valley explored"
              icon="crown"
              footer={() => (
                <View class="flex-row gap-sm ms-auto">
                  <Button variant="neutral" onPress={press}><Text>Play again</Text></Button>
                  <Button variant="primary" onPress={press}><Text>Continue</Text></Button>
                </View>
              )}
            >
              <View class="flex-col gap-md">
                <View class="flex-row items-center gap-sm">
                  <Badge tone="gold">Grade A</Badge>
                </View>
                <View class="flex-row justify-between"><Text class="text-fg-muted">Lantern shards</Text><Text class="font-bold text-fg">7</Text></View>
                <View class="flex-row justify-between"><Text class="text-fg-muted">Paths discovered</Text><Text class="font-bold text-fg">3</Text></View>
              </View>
            </Panel>
          </ScreenStage>
        ) : (
          <>
            <View class="absolute top-xl start-xl rounded-panel bg-layer-1 border border-rim px-5 py-3 gap-1">
              <Text class="font-display text-xl font-bold text-fg">Lantern Valley</Text>
              <Text class="text-sm text-fg-muted">Find the path through the valley</Text>
            </View>
            <View class="absolute bottom-xl end-xl"><Button onPress={press} label="Journal"><Text>Journal · 7 shards</Text></Button></View>
          </>
        )}
      </View>
    );
  }, {}, { layer: "hud" });
}
