// The game's own screens, opened with showScreen(world, name): his notebook,
// the accusation and how it ended.
import { og, type World } from "@origingame/engine";
import { Show, Text, View, t, useRead, useStore, useWorld, type UiChild } from "@origingame/engine/ui";
import { Button, MenuEntry, MenuList, MenuPage, Select, SettingRow } from "@origingame/engine/ui/controls";
import { Case, PARTS, SUSPECTS, foundOf, type Part } from "./case.ts";
import { must } from "./must.ts";
import { Accuse } from "./talk.ts";
import { screens, sendCommand } from "./ui.tsx";

const back = (world: World) => screens.request(world, "back", "playing");

function Notebook() {
  const world = useWorld();
  const facts = useRead((w) => foundOf(must(w.resource(Case)).found));
  return (
    <MenuPage title={t("note.title")} kicker={t("note.kicker")} onClose={() => back(world)}>
      <Show when={!facts()?.length}><Text part="note-text">{t("note.empty")}</Text></Show>
      <View class="flex-col gap-4">{() => (facts() ?? []).map((f) => <Text part="note-text">{t(`fact.${f}`)}</Text>)}</View>
    </MenuPage>
  );
}

function AccuseScreen() {
  const world = useWorld();
  const scope = og.ui.scope(world, "accuse");
  const pick = scope.writable("pick", { who: "", presence: "", alibi: "", motive: "" });
  const chosen = useStore(pick);
  const facts = useRead((w) => foundOf(must(w.resource(Case)).found));
  const options = () => (facts() ?? []).map((f) => ({ value: f as string, label: t(`short.${f}`) }));
  const ready = () => Object.values(chosen()).every((v) => v !== "");
  return (
    <MenuPage title={t("accuse.title")} kicker={t("accuse.kicker")} onClose={() => back(world)}>
      <SettingRow label={t("accuse.who")} description={t("accuse.who.about")}>
        <Select id="accuse-who" class="w-full" label={t("accuse.who")} placeholder={t("accuse.pick")} value={chosen().who} options={SUSPECTS.map((s) => ({ value: s as string, label: t(`name.${s}`) }))} onValueChange={(who) => pick.set({ ...chosen(), who })} />
      </SettingRow>
      {PARTS.map((p: Part) => (
        <SettingRow label={t(`accuse.${p}`)} description={t(`accuse.${p}.about`)}>
          <Select id={`accuse-${p}`} class="w-full" label={t(`accuse.${p}`)} placeholder={t("accuse.pick")} value={chosen()[p]} options={options()} onValueChange={(v) => pick.set({ ...chosen(), [p]: v })} />
        </SettingRow>
      ))}
      <Button id="accuse-go" class="mt-4" disabled={!ready()} label={t("accuse.go")} onPress={() => og.input.intent(world, Accuse, chosen())}>{t("accuse.go")}</Button>
    </MenuPage>
  );
}

function Ending() {
  const world = useWorld();
  const end = useRead((w) => { const c = must(w.resource(Case)); return { ending: c.ending || "wrong", accused: c.accused || "mei" }; });
  return (
    <View class="absolute inset-0 flex-col justify-center items-start px-24 gap-6" part="ending-ground">
      <Text role="heading" level={1} part="title">{t(`end.${end()?.ending ?? "wrong"}.title`)}</Text>
      <Text part="ending" class="max-w-3xl">{t(`end.${end()?.ending ?? "wrong"}`, { name: t(`name.${end()?.accused ?? "mei"}`) })}</Text>
      <MenuList wrap label={t("end.what")}>
        <Show when={end()?.ending !== "solved"}><MenuEntry id="again" label={t("end.back")} autofocus onPress={() => screens.request(world, "go", "playing")} /></Show>
        <MenuEntry id="restart" label={t("end.restart")} onPress={() => sendCommand(world, "start")} />
        <MenuEntry id="title" label={t("game.quit")} minor onPress={() => screens.request(world, "go", "title")} />
      </MenuList>
    </View>
  );
}

export default { notebook: Notebook, accuse: AccuseScreen, ending: Ending } as Record<string, () => UiChild>;
