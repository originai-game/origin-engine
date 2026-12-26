// What is on screen while he walks and speaks: the prompt on what he faces, the
// line of the one he speaks to with his questions, and a note of what he found.
import { og, type World } from "@origingame/engine";
import { Show, Text, View, mount, t, useRead, useStore } from "@origingame/engine/ui";
import { Button, ChoiceList, DialogueBox, Prompt, TextField, WorldAnchor } from "@origingame/engine/ui/controls";
import { CHOICES, Case, THINGS, type Who } from "./case.ts";
import { must } from "./must.ts";
import { POSTS } from "./people.ts";
import { Ask, Leave, PROMPT_MAX, Say, Talk, topicsOf } from "./talk.ts";
import { screens, showScreen } from "./ui.tsx";

/** How long a new note stays on screen, in ticks. */
const NOTE = 60 * 6;

function promptOf(world: World, focus: number): { label: string; high: number } {
  const name = [...Object.keys(POSTS), ...Object.keys(THINGS), "door/pawn", "door/pharmacy", "door/noodle"].find((n) => world.find(n) === focus) ?? "";
  if (name in POSTS) return { label: t(`talk.to.${name}`), high: 1.45 };
  if (name.startsWith("door/")) return { label: t("use.door"), high: 1.25 };
  return { label: t(`look.${THINGS[name] ?? "clock"}`), high: 0.4 };
}

export function mountTalk(world: World): void {
  const scope = og.ui.scope(world, "talk");
  const draft = scope.writable("draft", "");
  mount(world, () => {
    const playing = useRead((w) => screens.top(w) === "playing");
    const talk = useRead((w) => ({ ...must(w.resource(Talk)) }));
    const known = useRead((w) => { const c = must(w.resource(Case)); return { found: c.found, latest: c.latest, fresh: c.latest !== "" && w.tick - c.latestTick < NOTE, at: c.latestTick }; });
    const focus = useRead((w) => { const me = w.find("detective"); const i = me === null ? null : w.get(me, og.Interactor); return i?.ok && i.value.focus ? { entity: i.value.focus, ...promptOf(w, i.value.focus) } : null; });
    const text = useStore(draft);
    const speaking = () => playing() && talk()?.with ? (talk()!.with as Who) : null;
    const line = () => { const k = talk(); return !k ? "" : k.line || (k.key ? t(k.key) : ""); };
    const choices = () => { const who = speaking(); return who ? topicsOf(who, known()?.found ?? 0).map((q, index) => ({ index, text: t(`q.${q.fact}`), visited: q.known, enabled: !talk()?.request, fact: q.fact })) : []; };
    const say = () => { if (text().trim() && !talk()?.request) { og.input.intent(world, Say, { text: text() }); draft.set(""); } };
    return (
      <View class="absolute inset-0 pointer-events-none">
        <Show when={playing() && !speaking() && focus() !== null}>
          <WorldAnchor target={focus()!.entity} offset={[0, focus()!.high, 0]} clamp="edge"><Prompt action="use" label={focus()!.label} /></WorldAnchor>
        </Show>
        <Show when={playing() && known()?.fresh}>
          <View part="note" class={`absolute left-5 w-96 flex-col gap-1 ${speaking() ? "bottom-[27%]" : "top-20"}`}>
            <Text part="note-kicker">{t("note.new")}</Text>
            <Text part="note-text">{t(`fact.${known()?.latest || "clock"}`)}</Text>
          </View>
        </Show>
        <Show when={speaking() !== null}>
          <DialogueBox speaker={speaking() ? t(`name.${speaking()}`) : ""} text={line()} charsPerSecond={38}>
            <View class="flex-col gap-3 w-[30rem] pointer-events-auto">
              <Show when={!!talk()?.asked}><Text part="asked">{`“${talk()?.asked ?? ""}”`}</Text></Show>
              <ChoiceList choices={choices()} label={t("talk.questions")} actions={CHOICES} onChoose={(index) => og.input.intent(world, Ask, { fact: choices()[index]!.fact })} />
              <View part="own" class="flex-col"><TextField id="say" label={t("talk.own")} placeholder={t("talk.say")} value={text()} maxLength={PROMPT_MAX} onValueChange={(v) => draft.set(v)} onSubmit={say} /></View>
              <View class="flex-row gap-3 justify-end">
                <Show when={speaking() === "officer"}><Button id="accuse" label={t("accuse.open")} onPress={() => showScreen(world, "accuse")}>{t("accuse.open")}</Button></Show>
                <Button id="leave" part="button-quiet" label={t("talk.leave")} onPress={() => og.input.intent(world, Leave, { ok: true })}>{t("talk.leave")}</Button>
              </View>
            </View>
          </DialogueBox>
        </Show>
      </View>
    );
  }, {}, { layer: "hud" });
}
