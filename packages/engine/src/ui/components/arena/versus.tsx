import { For, Icon, Image, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import "./arena.en.strings.ts";

export interface VersusFighter {
  /** The fighter's key. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** The fighter's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set; empty: none. */
  icon?: string;
  /** The champion's name (empty hides). */
  character?: string;
  /** The rank as the game words it (Gold II, 1840 SR; empty hides). */
  rank?: string;
  /** Marks the local player (You): the card is lit. Default false. */
  local?: boolean;
}

export interface ArenaVersusProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The first side's team name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second side's team name; empty takes the kit's (Red team). */
  nameB?: string;
  /** The first side's fighters in the game's order. An empty side reads Waiting for opponents. */
  sideA?: ReadonlyArray<VersusFighter>;
  /** The second side's fighters, keyed as sideA. An empty side reads Waiting for opponents. */
  sideB?: ReadonlyArray<VersusFighter>;
  /** The reveal's id: a new value replays the sides' entrance. Default 0. */
  at?: number;
  /** Its place is narrow (under about 300 px): the cards and portraits tighten. The place decides, not the screen. Default false. */
  compact?: boolean;
}

const PORTRAIT = "@Layout.content size-art p-1 group-data-compact/versus:size-xl";
const NAME = `@Layout.text text-start ${packClass("ArenaVersus", "name")}`;
const CAPTION = `@Layout.text text-start ${packClass("ArenaVersus", "caption")}`;

function Side(props: { name?: string | undefined; team: "a" | "b"; fighters?: ReadonlyArray<VersusFighter>; at: number }) {
  const heading = () => (props.name ?? "") != "" ? props.name : props.team == "a" ? t("arena.team.a") : t("arena.team.b");
  const fighters = () => props.fighters ?? [];
  const ink = () => props.team == "a" ? packClass("ArenaVersus", "ink", "a") : packClass("ArenaVersus", "ink", "b");
  const glow = () => props.team == "a" ? packClass("ArenaVersus", "rule", "a") : packClass("ArenaVersus", "rule", "b");
  const row = () => props.team == "a"
    ? packClass("ArenaVersus", "row", "a")
    : `flex-row-reverse ${packClass("ArenaVersus", "row", "b")}`;
  return (
    <View class="@Layout.fill flex-col gap-y-2 @max-reflow/versus-body:@Layout.content" role="group" label={heading()}>
      <Text role="heading" level={3} class={`px-3 pt-1 pb-2 max-w-full ${props.team == "b" ? "text-end " : "text-start "}${ink()} ${glow()} ${packClass("ArenaVersus", "team")} whitespace-normal`} cue="nudge" cueKey={props.at}>{heading()}</Text>
      <Show when={fighters().length} fallback={
        <Text class={`p-4 text-center ${packClass("ArenaVersus", "waiting")}`} role="status">{t("arena.versus.waiting")}</Text>
      }>
        <View class={`flex-col gap-y-2 ${packClass("List", "cascade")}`} role="list" label={heading()}>
          <For each={fighters()} key={(f) => f.id}>
            {(f) => (
              <View
                class={`group/fighter flex-row items-center justify-start gap-x-4 py-2 px-3 ${row()} ${packClass("ArenaVersus", "card")} ${f().local ? packClass("ArenaVersus", "card", "local") : ""} ${packClass("List", "item")} @max-reflow/versus-body:gap-x-2 @max-reflow/versus-body:py-1 @max-reflow/versus-body:px-2`}
                role="listitem"
                data-local={f().local === true}
              >
                <View class={`${PORTRAIT} ${packClass("ArenaVersus", "portrait", props.team)}`}>
                  <View class={`size-full ${packClass("ArenaVersus", "portrait-ground")} flex-row items-center justify-center overflow-hidden`}>
                    <Show when={(f().portrait ?? 0) != 0} fallback={
                      <Icon class={`size-icon-display group-data-compact/versus:size-icon-xl ${packClass("ArenaVersus", "portrait-icon")}`} name={f().icon ?? ""} />
                    }>
                      <Image class="size-full object-cover" src={f().portrait ?? 0} />
                    </Show>
                  </View>
                </View>
                <View class="@Layout.fill flex-col gap-y-0.5">
                  <Text class={`${NAME} ${props.team == "b" ? "text-end" : ""}`}>{f().name}</Text>
                  <Show when={(f().character ?? "") != ""}>
                    <Text class={`${CAPTION} ${props.team == "b" ? "text-end" : ""} ${packClass("ArenaVersus", "character")}`}>{f().character}</Text>
                  </Show>
                  <Show when={(f().rank ?? "") != ""}>
                    <Text class={`@Layout.text text-start ${packClass("ArenaVersus", "rank")} ${props.team == "b" ? "text-end" : ""} ${packClass("ArenaVersus", "rank-local")}`}>{f().rank}</Text>
                  </Show>
                  <Show when={f().local}>
                    <Text class={`${props.team == "b" ? "self-end" : "self-start"} ${packClass("ArenaVersus", "you")}`}>{t("arena.you")}</Text>
                  </Show>
                </View>
              </View>
            )}
          </For>
        </View>
      </Show>
    </View>
  );
}

/**
 * Reveals who is fighting whom before a match, from the fighters of
 * `sideA` and `sideB` with their names, characters and ranks, replayed for a
 * new `at`.
 *
 * The match reveal: the two sides facing each other across a VS seal, each
 * fighter a card with a large portrait (or icon) in its team's rim, name,
 * champion and rank as the game words it; the local player's card is lit
 * and tagged You. A side the game has not filled reads Waiting for
 * opponents. A new reveal id (at) replays it: the cards enter one after
 * another, the team names nudge in and the seal stamps down with a sound;
 * reduced motion keeps only the fades. A phone stacks the sides with the
 * seal between them. Read only.
 *
 * Also known as: versus screen, vs screen, match intro, loading versus, face off, matchup reveal.
 */
export function ArenaVersus(props: ArenaVersusProps) {
  return (
    <View class={`@container/versus-body @Layout.pane max-w-full group/versus w-full max-h-full flex-row items-stretch ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={t("arena.versus.name")} data-compact={props.compact === true}>
      <View class="w-full @Layout.text flex-row items-stretch gap-x-4 @max-reflow/versus-body:flex-col @max-reflow/versus-body:items-stretch @max-reflow/versus-body:gap-x-0 @max-reflow/versus-body:gap-y-2">
        <Side name={props.nameA || undefined} team="a" fighters={props.sideA ?? []} at={props.at ?? 0} />
        <View class={`@Layout.content self-center w-auto min-w-xxl p-0.75 ${packClass("ArenaVersus", "badge")} @max-reflow/versus-body:min-w-xl @max-reflow/versus-body:self-center`} aria-hidden="true" cue="stamp" cueKey={props.at ?? 0} sound="open">
          <View class={`relative w-full min-h-xxl px-4 py-2 ${packClass("ArenaVersus", "badge-face")} flex-row items-center justify-center @max-reflow/versus-body:min-h-xl @max-reflow/versus-body:px-3`}>
            <View class={`absolute inset-0 ${packClass("ArenaVersus", "badge-clip")} overflow-hidden pointer-events-none`}>
              <View class={`absolute -inset-x-lg -top-panel bottom-0 ${packClass("ArenaVersus", "badge-glow")}`} />
            </View>
            <Text class={`px-1 ${packClass("ArenaVersus", "vs")} whitespace-nowrap`}>{t("arena.versus.vs")}</Text>
          </View>
        </View>
        <Side name={props.nameB || undefined} team="b" fighters={props.sideB ?? []} at={props.at ?? 0} />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaVersusProps>> = {
  default: {"nameA":"","nameB":"","at":1,"sideA":[{"id":"you","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Gold II","local":true}],"sideB":[{"id":"rook","name":"Rook","portrait":0,"icon":"shield","character":"Brenna","rank":"Gold I","local":false}]},
  teams: {"nameA":"Iron Wolves","nameB":"Ember Court","at":2,"sideA":[{"id":"kai","name":"Kai","portrait":0,"icon":"shield","character":"Brenna","rank":"Platinum III","local":false},{"id":"you","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Gold II","local":true},{"id":"ana","name":"Ana","portrait":0,"icon":"heart","character":"Sela","rank":"Gold IV","local":false}],"sideB":[{"id":"rook","name":"Rook","portrait":0,"icon":"bolt","character":"Idris","rank":"Gold I","local":false},{"id":"wren","name":"Wren","portrait":0,"icon":"leaf","character":"Maren","rank":"","local":false},{"id":"quill","name":"Quill","portrait":0,"icon":"star","character":"Quill","rank":"Silver I","local":false}]},
  overflow: {"nameA":"The Unbroken Wardens of the Ninefold Gate","nameB":"Ember Court Invitational Reserve","at":4,"sideA":[{"id":"a1","name":"Maximilian Vandenberghe-Okonkwo","portrait":0,"icon":"crown","character":"Ysolde the Unbroken, Warden of the Ninefold Gate","rank":"Grandmaster · 3,912 SR · Top 0.1%","local":false},{"id":"a2","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Diamond I","local":true},{"id":"a3","name":"Ana","portrait":0,"icon":"heart","character":"Sela","rank":"Diamond II","local":false},{"id":"a4","name":"Kai","portrait":0,"icon":"shield","character":"Brenna","rank":"Diamond III","local":false},{"id":"a5","name":"Jo","portrait":0,"icon":"music","character":"Tamsin","rank":"Master","local":false}],"sideB":[{"id":"b1","name":"Abernathy-Whitcombe","portrait":0,"icon":"bolt","character":"Idris","rank":"Grandmaster","local":false},{"id":"b2","name":"Wren","portrait":0,"icon":"leaf","character":"Maren","rank":"Master","local":false},{"id":"b3","name":"Rook","portrait":0,"icon":"flag","character":"Kestrel","rank":"Diamond I","local":false},{"id":"b4","name":"Moreau","portrait":0,"icon":"fire","character":"Ashen Pyre","rank":"Diamond IV","local":false},{"id":"b5","name":"Laurent","portrait":0,"icon":"gem","character":"Hollow","rank":"","local":false}]},
};
