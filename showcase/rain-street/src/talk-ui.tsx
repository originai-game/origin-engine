// What is on screen while he walks and speaks: the prompt on what he faces, the
// record sheet he takes the talk down on, and a note of what he found.
import { og, type World } from "@origingame/engine";
import { Image, Scroll, Show, Text, View, mount, t, useRead, useStore, useViewport } from "@origingame/engine/ui";
import { Button, ChoiceList, Prompt, RichText, TextField, WorldAnchor } from "@origingame/engine/ui/controls";
import { CHOICES, Case, THINGS, type Who } from "./case.ts";
import { must } from "./must.ts";
import { Paper, useSmall } from "./paper.tsx";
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
    const viewport = useViewport(), small = useSmall();
    const upright = () => viewport().height > viewport().width;
    const playing = useRead((w) => screens.top(w) === "playing");
    const talk = useRead((w) => ({ ...must(w.resource(Talk)) }));
    const known = useRead((w) => { const c = must(w.resource(Case)); return { found: c.found, latest: c.latest, fresh: c.latest !== "" && w.tick - c.latestTick < NOTE, at: c.latestTick }; });
    const focus = useRead((w) => { const me = w.find("detective"); const i = me === null ? null : w.get(me, og.Interactor); return i?.ok && i.value.focus ? { entity: i.value.focus, ...promptOf(w, i.value.focus) } : null; });
    const text = useStore(draft);
    const speaking = () => playing() && talk()?.with ? (talk()!.with as Who) : null;
    const line = () => { const k = talk(); return !k ? "" : k.line || (k.key ? t(k.key) : ""); };
    const choices = () => { const who = speaking(); return who ? topicsOf(who, known()?.found ?? 0).map((q, index) => ({ index, text: t(`q.${q.fact}`), visited: q.known, kind: q.known ? "asked" : "", enabled: !talk()?.request, fact: q.fact })) : []; };
    const say = () => { if (text().trim() && !talk()?.request) { og.input.intent(world, Say, { text: text() }); draft.set(""); } };
    const Noted = () => (
      <View part="strip" class="relative flex-none flex-col gap-1">
        <Image hidden src="base/ui/pin" class="absolute -top-2 start-1/2 size-5" />
        <Text part="note-kicker" class="text-base">{t("note.new")}</Text>
        <Text part="words" class="text-lg leading-snug short:text-sm">{t(`fact.${known()?.latest || "clock"}`)}</Text>
      </View>
    );
    return (
      <View class="absolute inset-0 pointer-events-none">
        <Show when={playing() && !speaking() && focus() !== null}>
          <WorldAnchor target={focus()!.entity} offset={[0, focus()!.high, 0]} clamp="edge"><Prompt action="use" label={focus()!.label} /></WorldAnchor>
        </Show>
        <Show when={playing() && known()?.fresh && !(speaking() && !small())}>
          <View class={`absolute z-10 ${speaking() ? "start-3 bottom-3 w-72 phone-portrait:top-3 phone-portrait:bottom-auto phone-portrait:w-80" : "start-4 top-20 w-96 max-w-full"}`}><Noted /></View>
        </Show>
        <Show when={speaking() !== null}>
          <View class={`absolute inset-0 p-2 ${upright() ? "flex-col items-center justify-end" : "flex-row items-center justify-end pe-6 short:pe-2"}`}>
            <Paper part="sheet" width={small() ? 460 : 606} height={upright() ? 480 : 690} class="flex-col gap-2 short:gap-1 pointer-events-auto">
              <Text part="name" class="absolute start-17 top-17.5 short:start-10 short:top-7 text-4xl short:text-2xl phone-portrait:text-2xl">{speaking() ? t(`name.${speaking()}`) : ""}</Text>
              <Scroll class="flex-1 min-h-0" contentClass="flex-col gap-1.5 pt-2.5 short:pt-1">
                <Show when={!!talk()?.asked}><Text part="asked" class="text-base short:text-sm">{t("talk.asked", { words: talk()?.asked ?? "" })}</Text></Show>
                <RichText part="words" text={line()} charsPerSecond={38} class="text-2xl leading-relaxed short:text-base short:leading-snug phone-portrait:text-base" />
              </Scroll>
              <Show when={known()?.fresh && !small()}><View class="flex-none ps-6 -rotate-1"><Noted /></View></Show>
              <ChoiceList choices={choices()} label={t("talk.questions")} actions={CHOICES} kindLabel={(kind) => (kind === "asked" ? "✓" : undefined)} class="flex-none gap-y-0" onChoose={(index) => og.input.intent(world, Ask, { fact: choices()[index]!.fact })} />
              <View class="relative flex-none">
                <TextField id="say" label={t("talk.own")} placeholder={t("talk.say")} value={text()} maxLength={PROMPT_MAX} onValueChange={(v) => draft.set(v)} onSubmit={say} />
                <Show when={text() === "" && !small()}><Image hidden src="base/ui/pen" class="absolute end-0 -top-2 w-52 h-5.5 rotate-6 pointer-events-none" /></Show>
              </View>
              <View class="flex-none flex-row gap-4 justify-end">
                <Show when={speaking() === "officer"}><Button id="accuse" label={t("accuse.open")} onPress={() => showScreen(world, "accuse")}>{t("accuse.open")}</Button></Show>
                <Button id="leave" label={t("talk.leave")} onPress={() => og.input.intent(world, Leave, { ok: true })}>{t("talk.leave")}</Button>
              </View>
            </Paper>
          </View>
        </Show>
      </View>
    );
  }, {}, { layer: "hud" });
}
