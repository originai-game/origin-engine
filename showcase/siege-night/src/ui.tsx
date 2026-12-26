import { og, type World } from "@origingame/engine";
import { Effect, Text, View, mount, setSkin, t, useViewport } from "@origingame/engine/ui";
import { MenuEntry, MenuList, Opening, Plate, Screen } from "@origingame/engine/ui/controls";
import { SiegeHud } from "./hud.tsx";
import { must } from "./must.ts";
import { NewNight } from "./session.ts";
import { screens } from "./screens.ts";
import { ICON, SKIN } from "./skin.ts";
import "../content/strings/game.en.ts";
import "../content/strings/game.zh-CN.ts";

export const gameCommands = { ...screens.commands };
export const uiHelp = { ...screens.commandHelp };

export function startUi(world: World): void {
  og.ui.configure(world, { unitScale: 0 });
  screens.start(world);
}

function PauseGate(props: { onResume: () => void; onQuit: () => void }) {
  const viewport = useViewport();
  return (
    <Plate part="pause" width={viewport().width * 0.96} height={viewport().height * 1.03} class={`absolute top-0 ${viewport().width < 600 ? "self-center" : "start-[5%]"}`}>
      <Opening name="place" class="place-items-center"><Text part="pause-place" class="text-trim text-fit">{t("siege.title")}</Text></Opening>
      <Opening name="title" class="place-items-center"><Text part="pause-title" role="heading" level={1} class="text-trim text-fit">{t("shell.paused")}</Text></Opening>
      <Opening name="orders" class="items-start">
        <MenuList wrap part="order" class="w-full gap-3">
          <MenuEntry id="resume" label={t("shell.resume")} autofocus onPress={props.onResume} />
          <MenuEntry id="quit" label={t("shell.quitToMenu.confirm")} onPress={props.onQuit} />
        </MenuList>
      </Opening>
    </Plate>
  );
}

/** The title over the captain before the host: the name in the sky, the order under it. */
function Title(props: { onStart: () => void }) {
  const viewport = useViewport();
  const narrow = () => viewport().width < viewport().height;
  return (
    <View class={`absolute inset-y-0 ${narrow() ? "inset-x-0 items-center" : "start-[5%] items-start"} justify-center gap-y-6`}>
      <Text part="mark-title" role="heading" level={1}>{t("siege.title")}</Text>
      <Text part="banner-line">{t("siege.tagline")}</Text>
      <MenuList part="banner-order" class="w-[30rem] pointer-events-auto"><MenuEntry id="newgame" label={t("siege.start")} autofocus onPress={props.onStart} /></MenuList>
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
          <Effect effect={must(og.load.emitter(world, ICON.embers))} class="absolute start-0 bottom-0 w-1/2 h-3/4" />
        </>
      )}>
        <PauseGate onResume={play} onQuit={() => og.input.intent(world, NewNight, { to: "title" })} />
      </Screen>
    </View>
  ), {}, { layer: "menu" });
}
