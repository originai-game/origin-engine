import { og, type World } from "@origingame/engine";
import { Text, View, mount, setSkin, t, useViewport } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Screen } from "@origingame/engine/ui/controls";
import { SiegeHud } from "./hud.tsx";
import { NewNight } from "./session.ts";
import { screens } from "./screens.ts";
import { SKIN } from "./skin.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

export const gameCommands = { ...screens.commands };
export const uiHelp = { ...screens.commandHelp };

export function startUi(world: World): void {
  og.ui.configure(world, { unitScale: 0 });
  screens.start(world);
}

function Paused(props: { onResume: () => void; onQuit: () => void }) {
  const viewport = useViewport();
  return (
    <View class={`absolute inset-y-0 ${viewport().width < 600 ? "inset-x-[10%]" : "start-[8%] w-80"} justify-center gap-y-5`}>
      <Text part="place">{t("siege.title")}</Text>
      <Text part="heading" role="heading" level={1}>{t("shell.paused")}</Text>
      <MenuList wrap part="order" class="w-full mt-4 gap-2">
        <MenuEntry id="resume" label={t("shell.resume")} autofocus onPress={props.onResume} />
        <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} onPress={props.onQuit} />
      </MenuList>
    </View>
  );
}

/** The title over the captain before the host: the name in the sky, the order under it. */
function Title(props: { onStart: () => void }) {
  const viewport = useViewport();
  const narrow = () => viewport().width < viewport().height;
  return (
    <View class={`absolute inset-y-0 ${narrow() ? "inset-x-0 items-center" : "start-[8%] items-start"} justify-center gap-y-6`}>
      <Text part="mark-title" role="heading" level={1}>{t("siege.title")}</Text>
      <Text part="banner-line">{t("siege.tagline")}</Text>
      <MenuList part="order" class="w-72 mt-2 pointer-events-auto"><MenuEntry id="newgame" label={t("siege.start")} autofocus onPress={props.onStart} /></MenuList>
    </View>
  );
}

export function mountUi(world: World): void {
  setSkin(world, SKIN);
  const play = () => screens.request(world, "go", "playing");
  mount(world, () => <SiegeHud />, {}, { layer: "hud" });
  mount(world, () => (
    <View class="absolute inset-0 overflow-hidden pointer-events-none" focusGroup="wrap" focusMemory label={t("siege.title")}>
      <Screen stack={screens} name="title" backdrop={() => <View part="title-sky" class="absolute inset-0" />}><Title onStart={() => og.input.intent(world, NewNight, { to: "playing" })} /></Screen>
      <Screen stack={screens} name="paused" onBack={play} backdrop={() => (
        <>
          <View part="held" class="absolute inset-0" />
          <View part="held-side" class="absolute inset-0" />
        </>
      )}>
        <Paused onResume={play} onQuit={() => og.input.intent(world, NewNight, { to: "title" })} />
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}
