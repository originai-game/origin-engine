import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { EmptyState } from "../base/empty-state";
import { HudTimer } from "../hud/hud-timer";
import { Button } from "../../controls/button";
import "./arena.en.strings.ts";

export interface DraftSlot {
  /** The slot's key. */
  id: string;
  /** a or b: the column it stands in; any other value is not shown. */
  team?: string;
  /** ban or pick; any other value is not shown. */
  kind?: string;
  /** The character placed (empty: the slot is open). */
  name?: string;
  /** The character's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set. */
  icon?: string;
  /** Who the pick belongs to (empty hides); a ban shows no player. */
  player?: string;
  /** The slot being filled now (Banning, Picking). Default false. */
  active?: boolean;
  /** The local player's pick, marked when it is not the active slot. Default false. */
  local?: boolean;
}

export interface DraftHero {
  /** The character's key, reported back with choose. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** The character's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set. Default "person". */
  icon?: string;
  /** open, banned, picked (by either team) or locked (not owned): the game's verdict; empty or any other word is open. */
  state?: string;
}

export interface ArenaDraftProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The draft's heading; empty takes the kit's (Draft). */
  title?: string;
  /** The phase the game is in: ban, pick or done (each named in words in the band); done disables the grid and hides Lock in; empty names none. */
  phase?: string;
  /** The team choosing now: a, b, or empty for neither (its column is lit and named in the band). */
  active?: string;
  /** The first team's name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second team's name; empty takes the kit's (Red team). */
  nameB?: string;
  /** Both teams' ban and pick slots in the game's order. */
  slots?: ReadonlyArray<DraftSlot>;
  /** The champion pool in the game's order; empty hides the grid (the columns stand alone). */
  pool?: ReadonlyArray<DraftHero>;
  /** The champion the local player is hovering to ban or pick (marked in the grid); empty is none. */
  selected?: string;
  /** Seconds left in the turn as the game counts them (a HudTimer); negative hides it. Default -1. */
  timeLeft?: number;
  /** The turn's whole time in seconds, for the timer's ring (0: no ring). Default 0. */
  timeTotal?: number;
  /** Lock in is offered (false: disabled; the game decides when the local player may lock in). Default false. */
  canConfirm?: boolean;
  /** Fires when the player presses an open champion in the grid, with the event and the champion's id; taken ones, and all in a done draft, are disabled. */
  onChoose?: (e: UiEvent, id: string) => void;
  /** Fires when the player presses Lock in or uses the details action (X, pad Y), with the event; only while canConfirm and not done. */
  onConfirm?: (e: UiEvent) => void;
}

const KEYCAP = `@Layout.content pointer-coarse:hidden ${packClass("ArenaDraft", "keycap")}`;

function Face(props: { portrait: Texture | 0; icon: string; iconClass: string; imageClass?: string; stampKey?: string }) {
  // The stamp plays on the leaf: a faded subtree would cost a layer.
  return (
    <Show when={props.portrait != 0} fallback={
      <View class="size-full flex-row items-center justify-center">
        <Show when={props.icon != ""}>
          <Icon class={props.iconClass} name={props.icon} cue={props.stampKey === undefined ? undefined : "stamp"} cueKey={props.stampKey} />
        </Show>
      </View>
    }>
      <Image class={`size-full object-cover ${props.imageClass ?? ""}`} src={props.portrait} cue={props.stampKey === undefined ? undefined : "stamp"} cueKey={props.stampKey} />
    </Show>
  );
}

function Team(props: { team: "a" | "b"; name: string; active: boolean; slots: ReadonlyArray<DraftSlot> }) {
  const bans = () => props.slots.filter((s) => s.kind == "ban");
  const picks = () => props.slots.filter((s) => s.kind == "pick");
  const end = props.team == "b";
  return (
    <View class={`@Layout.content w-6xl max-w-full flex-col gap-y-2 @max-reflow/draft-body:w-full ${packClass("ArenaDraft", "column", props.team)}`} role="group" label={props.name} current={props.active} data-active={props.active}>
      <Text role="heading" level={3} class={`${end ? "text-end" : "text-start"} ${packClass("ArenaDraft", "team", props.team)}`}>{props.name}</Text>
      <View class={`flex-col gap-y-1.5 ${packClass("List", "cascade")}`} role="list" label={t("arena.draft.picks")}>
        <For each={picks()} key={(s) => s.id}>
          {(s) => {
            const filled = () => (s().name ?? "") != "";
            return (
              <View
                class={`flex-row items-center gap-x-2 min-w-0 ${end ? "flex-row-reverse" : ""} ${packClass("ArenaDraft", "pick")} ${s().active ? packClass("ArenaDraft", "pick", "active") : s().local ? packClass("ArenaDraft", "pick", "local") : ""} ${packClass("List", "item")}`}
                role="listitem"
                label={filled() ? s().name : t("arena.draft.open")}
                description={s().player}
                current={s().active === true}
              >
                <View class={`@Layout.content size-xl overflow-hidden ${packClass("ArenaDraft", "pick-portrait", props.team)}`}>
                  <Face portrait={s().portrait ?? 0} icon={filled() ? (s().icon ?? "") : ""} iconClass={`size-icon-xl ${packClass("ArenaDraft", "portrait-icon", "open")}`} stampKey={s().name ?? ""} />
                </View>
                <View class={`@Layout.fill flex-col min-w-0 ${end ? "items-end" : "items-start"}`}>
                  <Text class={`@Layout.text max-w-full truncate ${packClass("ArenaDraft", "pick-name")} ${filled() ? packClass("ArenaDraft", "pick-name", "chosen") : packClass("ArenaDraft", "pick-name", "open")}`}>
                    {filled() ? s().name : s().active ? t("arena.draft.picking") : t("arena.draft.open")}
                  </Text>
                  <Show when={(s().player ?? "") != ""}>
                    <Text class={`@Layout.text max-w-full truncate ${packClass("ArenaDraft", "player")}`}>{s().player}</Text>
                  </Show>
                </View>
              </View>
            );
          }}
        </For>
      </View>
      <Show when={bans().length > 0}>
        <View class={`flex-row flex-wrap gap-1.5 ${end ? "justify-end" : "justify-start"}`} role="list" label={t("arena.draft.bans")}>
          <For each={bans()} key={(s) => s.id}>
            {(s) => (
              <View
                class={`relative size-lg overflow-hidden ${packClass("ArenaDraft", "ban")} ${s().active ? packClass("ArenaDraft", "ban", "active") : ""}`}
                role="listitem"
                label={(s().name ?? "") != "" ? s().name : s().active ? t("arena.draft.banning") : t("arena.draft.open")}
                description={(s().name ?? "") != "" ? t("arena.draft.banned") : ""}
                current={s().active === true}
              >
                <Face portrait={s().portrait ?? 0} icon={s().icon ?? ""} iconClass={`size-icon-lg ${packClass("ArenaDraft", "portrait-icon", "banned")}`} imageClass={packClass("ArenaDraft", "portrait-image", "banned")} />
                <Show when={(s().name ?? "") != ""}>
                  <View class={`absolute inset-0 flex-row items-center justify-center ${packClass("ArenaDraft", "ban-veil")}`}>
                    <Icon class={`size-icon-lg ${packClass("ArenaDraft", "ban-mark")}`} name="close" cue="stamp" cueKey={s().name} />
                  </View>
                </Show>
              </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

/**
 * Lets players ban and pick characters before a match, team by team, from
 * `slots` for both teams, a `pool` of characters, the `phase` and the turn's time.
 * A ban-and-pick draft as a game shows it: the band over the top names the
 * phase and the team to choose with the turn's countdown (HudTimer); the
 * two teams' pick slots stand either side (portrait, champion, player, the
 * slot being filled lit, a pick stamping in as the game fills it) with
 * their bans struck below; the champion pool fills the middle as a grid of
 * portraits, banned ones struck, picked and locked ones dimmed, the
 * hovered one ringed. A big gold Lock in (also the details action, X or
 * pad Y). The draft decides no turn, legality or timing.
 *
 * Also known as: hero draft, champion select, pick ban, ban phase, character draft, draft phase, moba draft.
 */
export function ArenaDraft(props: ArenaDraftProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.draft.title");
  const slots = () => props.slots ?? [];
  const pool = () => props.pool ?? [];
  const nameA = () => props.nameA || t("arena.team.a");
  const nameB = () => props.nameB || t("arena.team.b");
  const phaseWord = () => props.phase == "ban" ? t("arena.draft.ban") : props.phase == "pick" ? t("arena.draft.pick") : props.phase == "done" ? t("arena.draft.done") : "";
  const lockIn = (e: UiEvent) => { if (props.canConfirm && props.phase != "done") props.onConfirm?.(e); };
  return (
    <View class={`@container/draft-body w-full h-full max-w-full flex-col gap-y-3 ${packClass("ArenaDraft", "root")} ${props.class ?? ""}`} label={heading()}>
      <View class={`@Layout.content relative flex-row items-center justify-center gap-x-4 w-full ${packClass("ArenaDraft", "band")}`}>
        <View class="@Layout.fill flex-col items-center gap-y-0.5 min-w-0">
          <Text role="heading" level={2} class={`@Layout.text text-center ${packClass("ArenaDraft", "heading")}`}>{heading()}</Text>
          <Show when={phaseWord() != ""}>
            <Text class={`@Layout.text text-center ${packClass("ArenaDraft", "phase", props.phase == "ban" ? "ban" : "pick")}`} cue="stamp" cueKey={props.phase}>{phaseWord()}</Text>
          </Show>
          <Show when={props.active == "a" || props.active == "b"}>
            <Text class={`@Layout.text text-center ${packClass("ArenaDraft", "turn", props.active == "a" ? "a" : "b")}`} role="status">
              {t("arena.draft.turn", { team: props.active == "a" ? nameA() : nameB() })}
            </Text>
          </Show>
        </View>
        <Show when={(props.timeLeft ?? -1) >= 0}>
          <View class="@Layout.content">
            <HudTimer seconds={Math.max(props.timeLeft ?? 0, 0)} total={props.timeTotal ?? 0} countdown={true} warnAt={10} paused={false} label={t("arena.draft.timeLeft")} />
          </View>
        </Show>
      </View>
      <Show when={slots().length || pool().length} fallback={<EmptyState icon="shield" title={t("arena.draft.empty")} />}>
        <View class="@Layout.fill flex-row items-stretch gap-x-4 min-h-0 w-full @max-reflow/draft-body:flex-col @max-reflow/draft-body:gap-y-3">
          <Team team="a" name={nameA()} active={props.active == "a"} slots={slots().filter((s) => s.team == "a")} />
          <Show when={pool().length > 0} fallback={<View class="@Layout.fill" />}>
            <Scroll class={`@Layout.fill ${packClass("ArenaDraft", "list")}`} contentClass="w-full p-1 pb-4">
              <View class={`@Layout.grid grid-cols-fill-card gap-2 ${packClass("List", "cascade")}`} role="listbox" label={t("arena.draft.pool")}>
                <For each={pool()} key={(h) => h.id}>
                  {(h) => {
                    const state = () => h().state == "banned" || h().state == "picked" || h().state == "locked" ? h().state! : "open";
                    return (
                      <View
                        class={`relative flex-col overflow-hidden ${packClass("ArenaDraft", "hero")} ${packClass("ArenaDraft", "hero", state())}`}
                        role="option"
                        label={h().name}
                        description={state() == "banned" ? t("arena.draft.banned") : state() == "picked" ? t("arena.draft.pickedBy") : state() == "locked" ? t("arena.roster.locked") : ""}
                        selected={props.selected == h().id}
                        disabled={state() != "open" || props.phase == "done"}
                        onPress={(e) => props.onChoose?.(e, h().id)}
                      >
                        <View class="relative w-full aspect-4/3 overflow-hidden">
                          <Face portrait={h().portrait ?? 0} icon={h().icon || "person"} iconClass={`size-icon-art ${packClass("ArenaDraft", "hero-icon", state() == "open" ? "open" : "taken")}`} />
                          <Show when={state() == "picked"}>
                            <View class={`absolute inset-0 ${packClass("ArenaDraft", "hero-veil")}`} />
                          </Show>
                          <Show when={state() == "banned"}>
                            <View class={`absolute inset-0 flex-row items-center justify-center ${packClass("ArenaDraft", "hero-ban")}`}>
                              <Icon class={`size-icon-xl ${packClass("ArenaDraft", "ban-mark")}`} name="close" />
                            </View>
                          </Show>
                          <Show when={state() == "locked"}>
                            <View class={`absolute top-xs end-xs flex-row items-center justify-center ${packClass("ArenaDraft", "lock-veil")}`}>
                              <Icon class="size-icon-sm" name="lock" />
                            </View>
                          </Show>
                        </View>
                        <Text class={`w-full px-1 py-0.5 text-center truncate ${packClass("ArenaDraft", "hero-name")} ${state() == "open" ? "" : packClass("ArenaDraft", "hero-name", "taken")}`}>{h().name}</Text>
                      </View>
                    );
                  }}
                </For>
              </View>
            </Scroll>
          </Show>
          <Team team="b" name={nameB()} active={props.active == "b"} slots={slots().filter((s) => s.team == "b")} />
        </View>
      </Show>
      <Show when={props.phase != "done"}>
        <View class="@Layout.content flex-row justify-center w-full">
          <Button size="lg" variant="primary" class="min-w-6xl max-w-full @max-reflow/draft-body:@Layout.action" label={t("arena.draft.confirm")} disabled={!(props.canConfirm ?? false)} onPress={lockIn} onAction={{ details: lockIn }}>
            <Text class={KEYCAP} glyph="details" />
            <Text class={packClass("ArenaDraft", "confirm-label")}>{t("arena.draft.confirm")}</Text>
          </Button>
        </View>
      </Show>
    </View>
  );
}

const POOL: DraftHero[] = [
  { id: "brenna", name: "Brenna", icon: "shield", state: "picked" },
  { id: "vex", name: "Vex", icon: "sword", state: "picked" },
  { id: "sela", name: "Sela", icon: "heart", state: "banned" },
  { id: "idris", name: "Idris", icon: "bolt", state: "banned" },
  { id: "maren", name: "Maren", icon: "leaf", state: "picked" },
  { id: "oarsman", name: "Oarsman", icon: "skull", state: "banned" },
  { id: "lurker", name: "Lurker", icon: "drop", state: "banned" },
  { id: "ashen", name: "Ashen Pyre", icon: "fire" },
  { id: "tamsin", name: "Tamsin", icon: "music" },
  { id: "gorrum", name: "Gorrum", icon: "bomb" },
  { id: "quill", name: "Quill", icon: "star" },
  { id: "rook", name: "Rook", icon: "key" },
  { id: "hollow", name: "Hollow", icon: "gem", state: "locked" },
  { id: "wren", name: "Wren", icon: "apple" },
  { id: "kestrel", name: "Kestrel", icon: "flag" },
  { id: "ysolde", name: "Ysolde", icon: "crown" },
];

export const fixtures: Record<string, Partial<ArenaDraftProps>> = {
  default: { title: "", phase: "pick", active: "a", nameA: "", nameB: "", timeLeft: 21, timeTotal: 30, canConfirm: true, selected: "tamsin", pool: POOL, slots: [
    { id: "ab1", team: "a", kind: "ban", name: "Oarsman", icon: "skull" },
    { id: "ab2", team: "a", kind: "ban", name: "Lurker", icon: "drop" },
    { id: "ap1", team: "a", kind: "pick", name: "Brenna", icon: "shield", player: "Kai" },
    { id: "ap2", team: "a", kind: "pick", name: "", player: "Rhea", active: true, local: true },
    { id: "ap3", team: "a", kind: "pick", name: "", player: "Ana" },
    { id: "bb1", team: "b", kind: "ban", name: "Sela", icon: "heart" },
    { id: "bb2", team: "b", kind: "ban", name: "Idris", icon: "bolt" },
    { id: "bp1", team: "b", kind: "pick", name: "Vex", icon: "sword", player: "Rook" },
    { id: "bp2", team: "b", kind: "pick", name: "Maren", icon: "leaf", player: "Wren" },
    { id: "bp3", team: "b", kind: "pick", name: "", player: "Quill" },
  ] },
  ban: { title: "", phase: "ban", active: "b", timeLeft: 6, timeTotal: 20, canConfirm: false, selected: "", pool: POOL.map((h) => ({ ...h, state: h.id == "oarsman" ? "banned" : h.state == "locked" ? "locked" : "open" })), slots: [
    { id: "ab1", team: "a", kind: "ban", name: "Oarsman", icon: "skull" },
    { id: "ab2", team: "a", kind: "ban", name: "" },
    { id: "ap1", team: "a", kind: "pick", player: "Kai" },
    { id: "ap2", team: "a", kind: "pick", player: "Rhea", local: true },
    { id: "bb1", team: "b", kind: "ban", name: "", active: true },
    { id: "bb2", team: "b", kind: "ban", name: "" },
    { id: "bp1", team: "b", kind: "pick", player: "Rook" },
    { id: "bp2", team: "b", kind: "pick", player: "Wren" },
  ] },
  done: { title: "", phase: "done", active: "", nameA: "Iron Wolves", nameB: "Ember Court", timeLeft: -1, canConfirm: false, pool: [], slots: [
    { id: "ab1", team: "a", kind: "ban", name: "Oarsman", icon: "skull" },
    { id: "ap1", team: "a", kind: "pick", name: "Brenna", icon: "shield", player: "Kai" },
    { id: "ap2", team: "a", kind: "pick", name: "Vex", icon: "sword", player: "Rhea", local: true },
    { id: "bb1", team: "b", kind: "ban", name: "Sela", icon: "heart" },
    { id: "bp1", team: "b", kind: "pick", name: "Idris", icon: "bolt", player: "Rook" },
    { id: "bp2", team: "b", kind: "pick", name: "Maren", icon: "leaf", player: "Wren" },
  ] },
  overflow: { title: "Championship Series · Grand Finals · Deciding match draft", phase: "pick", active: "b", nameA: "The Unbroken Wardens of the Ninefold Gate", nameB: "Ember Court Invitational Reserve", timeLeft: 3, timeTotal: 30, canConfirm: false, pool: POOL, slots: [
    { id: "ab1", team: "a", kind: "ban", name: "Ysolde the Unbroken, Warden of the Ninefold Gate", icon: "crown" },
    { id: "ab2", team: "a", kind: "ban", name: "Lurker", icon: "drop" },
    { id: "ab3", team: "a", kind: "ban", name: "Hollow", icon: "gem" },
    { id: "ap1", team: "a", kind: "pick", name: "Brenna", icon: "shield", player: "Maximilian Vandenberghe-Okonkwo" },
    { id: "ap2", team: "a", kind: "pick", name: "Vex", icon: "sword", player: "Rhea", local: true },
    { id: "ap3", team: "a", kind: "pick", name: "Tamsin", icon: "music", player: "Ana" },
    { id: "ap4", team: "a", kind: "pick", name: "Gorrum", icon: "bomb", player: "Kai" },
    { id: "ap5", team: "a", kind: "pick", name: "Quill", icon: "star", player: "Jo" },
    { id: "bb1", team: "b", kind: "ban", name: "Sela", icon: "heart" },
    { id: "bb2", team: "b", kind: "ban", name: "Idris", icon: "bolt" },
    { id: "bb3", team: "b", kind: "ban", name: "Ashen Pyre", icon: "fire" },
    { id: "bp1", team: "b", kind: "pick", name: "Maren", icon: "leaf", player: "Rook" },
    { id: "bp2", team: "b", kind: "pick", name: "Kestrel", icon: "flag", player: "Wren" },
    { id: "bp3", team: "b", kind: "pick", name: "Wren", icon: "apple", player: "Abernathy-Whitcombe" },
    { id: "bp4", team: "b", kind: "pick", name: "", player: "Moreau", active: true },
    { id: "bp5", team: "b", kind: "pick", name: "", player: "Laurent" },
  ] },
};
