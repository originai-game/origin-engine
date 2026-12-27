// The game's own screens, opened with showScreen(world, name): his notebook,
// the accusation, how it ended, and the credits.
import { og, type World } from "@origingame/engine";
import { Image, Scroll, Show, Text, View, t, useRead, useStore, useWorld, type UiChild } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, RadioGroup, RadioItem, Select } from "@origingame/engine/ui/controls";
import { Case, PARTS, SUSPECTS, foundOf, type Fact, type Part } from "./case.ts";
import { must } from "./must.ts";
import { Heading, Paper, Photo, useSmall } from "./paper.tsx";
import { Accuse } from "./talk.ts";
import { screens, sendCommand } from "./ui.tsx";

const back = (world: World) => screens.request(world, "back", "playing");

function Notebook() {
  const world = useWorld(), small = useSmall();
  const facts = useRead((w) => foundOf(must(w.resource(Case)).found));
  // What a person said is named after them; what he saw is not.
  const page = (title: string, of: (f: Fact) => boolean) => (
    <View class="flex-col gap-3">
      <Text role="heading" level={2} part="subheading" class="self-start text-2xl">{t(title)}</Text>
      {() => (facts() ?? []).filter(of).map((f, i) => (
        <View class="flex-row gap-2.5">
          <Text part="number" class="flex-none w-5 text-base">{`${i + 1}`}</Text>
          <Text part="words" class="flex-1 min-w-0 text-base leading-snug">{t(`fact.${f}`)}</Text>
        </View>
      ))}
    </View>
  );
  const seen = () => page("note.seen", (f) => !f.includes("."));
  const heard = () => page("note.heard", (f) => f.includes("."));
  const close = () => <Button id="back" label={t("game.back")} class="flex-none self-end" onPress={() => back(world)}>{t("game.back")}</Button>;
  const title = () => <Heading>{t("note.kicker")}</Heading>;
  const empty = () => <Show when={!facts()?.length}><Text part="words" class="text-lg">{t("note.empty")}</Text></Show>;
  return (
    <View class="size-full flex-col items-center justify-center">
      <Show when={small()} fallback={
        <Paper part="spread" width={1072} height={640} class="flex-row gap-24">
          <View class="flex-1 min-w-0 flex-col gap-5">{title()}{empty()}<Scroll class="flex-1 min-h-0">{seen()}</Scroll></View>
          <View class="flex-1 min-w-0 flex-col gap-3"><Scroll class="flex-1 min-h-0">{heard()}</Scroll>{close()}</View>
        </Paper>
      }>
        <Paper part="form" width={865} height={760} class="flex-col gap-2">
          {title()}{empty()}
          <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-4">{seen()}{heard()}</Scroll>
          {close()}
        </Paper>
      </Show>
    </View>
  );
}

function AccuseScreen() {
  const world = useWorld(), small = useSmall();
  const scope = og.ui.scope(world, "accuse");
  const pick = scope.writable("pick", { who: "", presence: "", alibi: "", motive: "" });
  const chosen = useStore(pick);
  const facts = useRead((w) => foundOf(must(w.resource(Case)).found));
  const options = () => (facts() ?? []).map((f) => ({ value: f as string, label: t(`short.${f}`) }));
  const ready = () => Object.values(chosen()).every((v) => v !== "");
  return (
    <View class="size-full flex-row items-center justify-end pe-6 short:pe-2">
      <Paper part="form" width={800} height={660} class="flex-col gap-4 short:gap-1">
        <Heading>{t("accuse.title")}</Heading>
        <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-5 short:gap-2 pt-3 pe-2">
          <RadioGroup id="accuse-who" part="suspects" itemPart="suspect" orientation="horizontal" label={t("accuse.who")} value={chosen().who} onValueChange={(who) => pick.set({ ...chosen(), who })} class="flex-none justify-around">
            {SUSPECTS.map((s) => (
              <RadioItem value={s} label={t(`name.${s}`)} class="flex-col gap-2">
                <View class="relative">
                  <Photo who={s} width={small() ? 72 : 150} />
                  <Show when={chosen().who === s}><Image hidden src="base/ui/dot" class="absolute -inset-3" /></Show>
                </View>
                <Text part="suspect-name" class="text-xl short:text-base">{t(`name.${s}`)}</Text>
              </RadioItem>
            ))}
          </RadioGroup>
          {PARTS.map((p: Part, i) => (
            <View class="flex-none flex-row phone-portrait:flex-col items-center phone-portrait:items-stretch gap-3 phone-portrait:gap-0">
              <View class="flex-none flex-row gap-3 w-52">
                <Text part="number" class="text-xl short:text-base">{`${i + 1}`}</Text>
                <Text part="words" class="text-xl short:text-base">{t(`accuse.${p}`)}</Text>
              </View>
              <Select id={`accuse-${p}`} class="flex-1" label={t(`accuse.${p}`)} placeholder={t(`accuse.${p}.about`)} value={chosen()[p]} options={options()} onValueChange={(v) => pick.set({ ...chosen(), [p]: v })} />
            </View>
          ))}
        </Scroll>
        <View class="flex-none flex-row items-center justify-between">
          <Button id="back" label={t("game.back")} onPress={() => back(world)}>{t("game.back")}</Button>
          <Button id="accuse-go" part="stamp" class="px-8 py-4 short:py-2" disabled={!ready()} label={t("accuse.go")} onPress={() => og.input.intent(world, Accuse, chosen())}>{t("accuse.go")}</Button>
        </View>
      </Paper>
    </View>
  );
}

function Ending() {
  const world = useWorld(), small = useSmall();
  const end = useRead((w) => { const c = must(w.resource(Case)); return { ending: c.ending || "wrong", accused: c.accused || "mei" }; });
  const ending = () => end()?.ending ?? "wrong", accused = () => end()?.accused ?? "mei";
  return (
    <View class="size-full flex-row items-center justify-end pe-14 short:pe-2 phone:pe-2">
      <Paper part="form" width={780} height={580} class="flex-col gap-5 short:gap-2">
        <View class="flex-none flex-row items-center justify-between">
          <Heading>{t(`end.${ending()}.title`)}</Heading>
          <View part="sealed" class="px-6 py-3 short:px-4 short:py-1"><Text part="sealed-word" class="text-3xl short:text-xl phone:text-xl">{t(`end.${ending()}.stamp`)}</Text></View>
        </View>
        <Scroll class="flex-1 min-h-0" contentClass="flex-row gap-7 pt-3">
          {() => <Photo who={accused()} width={small() ? 80 : 168} />}
          <Text part="words" class="flex-1 min-w-0 text-xl leading-relaxed short:text-base short:leading-snug phone:text-base">{t(`end.${ending()}`, { name: t(`name.${accused()}`) })}</Text>
        </Scroll>
        <MenuList wrap label={t("end.what")} class="flex-none gap-0 short:flex-row short:w-full">
          <Show when={ending() !== "solved"}><MenuEntry id="again" label={t("end.back")} autofocus onPress={() => screens.request(world, "go", "playing")} /></Show>
          <MenuEntry id="restart" label={t("end.restart")} autofocus={ending() === "solved"} onPress={() => sendCommand(world, "start")} />
          <MenuEntry id="title" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
        </MenuList>
      </Paper>
    </View>
  );
}

/** Whose work the game carries, as their licences ask. */
function Credits() {
  const world = useWorld();
  return (
    <View class="size-full flex-col items-center justify-center">
      <Paper part="form" width={865} height={620} class="flex-col gap-3 short:gap-1">
        <Heading>{t("game.credits")}</Heading>
        <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-5 short:gap-3 pt-3 pe-2">
          {["walk", "motion", "fonts"].map((id) => (
            <View class="flex-col gap-1">
              <Text role="heading" level={2} part="subheading" class="self-start text-2xl short:text-xl">{t(`credits.${id}`)}</Text>
              <Text part="words" class="text-lg leading-snug short:text-base">{t(`credits.${id}.about`)}</Text>
            </View>
          ))}
        </Scroll>
        <Button id="back" class="flex-none self-end" label={t("game.back")} onPress={() => back(world)}>{t("game.back")}</Button>
      </Paper>
    </View>
  );
}

export default { credits: Credits, notebook: Notebook, accuse: AccuseScreen, ending: Ending } as Record<string, () => UiChild>;
