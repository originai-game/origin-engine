import { For, Icon, Image, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import "./arena.en.strings.ts";

export interface VersusFighter {
  /** The fighter's key. */
  id: string;
  /** What a reader calls them. */
  name: string;
  /** The fighter's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set. */
  icon?: string;
  /** The champion's name (empty hides). */
  character?: string;
  /** The rank as the game words it (Gold II, 1840 SR; empty hides). */
  rank?: string;
  /** Marks the local player (You). */
  local?: boolean;
}

export interface ArenaVersusProps {
  class?: string;
  /** The first side's team name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second side's team name; empty takes the kit's (Red team). */
  nameB?: string;
  /** The first side's fighters in the game's order. */
  sideA?: ReadonlyArray<VersusFighter>;
  /** The second side's fighters, keyed as sideA. An empty side reads Waiting for opponents. */
  sideB?: ReadonlyArray<VersusFighter>;
  /** The reveal's id: a new value replays the sides' entrance. */
  at?: number;
  /** Its place is narrow (under about 300 px): the cards and portraits tighten. The place decides, not the screen. */
  compact?: boolean;
}

/**
 * The match reveal: the two sides facing each other across a VS seal, each
 * fighter a card with portrait (or icon), name, champion and rank as the
 * game words it; the local player is marked You. A side the game has not
 * filled reads Waiting for opponents. A new reveal id (at) replays the
 * entrance, which reduced motion skips. Read only. Approximations: the
 * seal's hexagon is rounded and its face a flat gold gradient, the reveal
 * and seal entrances are dropped (the replay with the reveal's id with
 * them), the local row's layered wash is a flat tint, the team inks are
 * the default blue and red (the game's seed-team colours have no class
 * surface), the headings' and fighter names' size clamps to their side,
 * the condensed stretch and the fit-down of a too-long team name are
 * dropped, and a phone stacks the sides with the seal between them.
 */
const PORTRAIT = `@Layout.content size-portrait p-0.75 group-data-compact/versus:size-control ${packClass("Avatar", "frame")}`;
const NAME = "@Layout.text text-start text-lg leading-tight font-bold text-fg";
const CAPTION = "@Layout.text text-start text-caption leading-snug font-semibold text-fg-muted";

function Side(props: { name?: string | undefined; team: "a" | "b"; fighters?: ReadonlyArray<VersusFighter> }) {
  const heading = () => (props.name ?? "") != "" ? props.name : props.team == "a" ? t("arena.team.a") : t("arena.team.b");
  const fighters = () => props.fighters ?? [];
  const ink = () => props.team == "a" ? "text-team1" : "text-team2";
  const glow = () => props.team == "a" ? "inset-shadow-underline inset-shadow-team1" : "inset-shadow-underline inset-shadow-team2";
  const row = () => props.team == "a"
    ? "border-s-thick border-team1"
    : "flex-row-reverse border-e-thick border-team2";
  return (
    <View class="@Layout.fill flex-col gap-y-2 @max-reflow/versus-body:@Layout.content" role="group" label={heading()}>
      <Text class={`px-3 pt-1 pb-2 max-w-full ${props.team == "b" ? "text-end " : "text-start "}${ink()} ${glow()} text-display-md leading-tight font-bold uppercase tracking-sm group-data-compact/versus:text-title whitespace-normal`}>{heading()}</Text>
      <Show when={fighters().length} fallback={
        <Text class="p-4 text-center text-base text-fg-muted" role="status">{t("arena.versus.waiting")}</Text>
      }>
        <View class="flex-col gap-y-1.5" role="list" label={heading()}>
          <For each={fighters()} key={(f) => f.id}>
            {(f) => (
              <View
                class={`group/fighter flex-row items-center justify-start gap-x-3 py-1.5 px-3 ${row()} ${f().local ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} @max-reflow/versus-body:gap-x-2 @max-reflow/versus-body:py-1 @max-reflow/versus-body:px-2`}
                role="listitem"
                data-local={f().local === true}
              >
                <View class={PORTRAIT}>
                  <View class="size-full rounded-card flex-row items-center justify-center overflow-hidden bg-well">
                    <Show when={(f().portrait ?? 0) != 0} fallback={
                      <Icon class="size-icon-xl text-fg" name={f().icon ?? ""} />
                    }>
                      <Image class="size-full object-cover" src={f().portrait ?? 0} />
                    </Show>
                  </View>
                </View>
                <View class="@Layout.fill flex-col gap-y-0.5">
                  <Text class={`${NAME} ${props.team == "b" ? "text-end" : ""}`}>{f().name}</Text>
                  <Show when={(f().character ?? "") != ""}>
                    <Text class={`${CAPTION} ${props.team == "b" ? "text-end" : ""} group-data-local/fighter:text-fg`}>{f().character}</Text>
                  </Show>
                  <Show when={(f().rank ?? "") != ""}>
                    <Text class={`@Layout.text text-start text-caption leading-snug font-semibold text-gold ${props.team == "b" ? "text-end" : ""} group-data-local/fighter:text-fg`}>{f().rank}</Text>
                  </Show>
                  <Show when={f().local}>
                    <Badge tone="accent" variant="soft" class={props.team == "b" ? "self-end" : "self-start"}>{t("arena.you")}</Badge>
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
 * A versus reveal: each side's team name and fighters facing each other,
 * replayed when its id changes. An empty side reads Waiting for opponents.
 * Read only.
 */
export function ArenaVersus(props: ArenaVersusProps) {
  return (
    <View class={`@container/versus-body @Layout.pane max-w-full group/versus w-full max-h-full flex-row items-stretch ${packClass("Panel", "frame")} ${props.class ?? ""}`} label={t("arena.versus.name")} data-compact={props.compact === true}>
      <View class="w-full @Layout.text flex-row items-stretch gap-x-4 @max-reflow/versus-body:flex-col @max-reflow/versus-body:items-stretch @max-reflow/versus-body:gap-x-0 @max-reflow/versus-body:gap-y-2">
        <Side name={props.nameA || undefined} team="a" fighters={props.sideA ?? []} />
        <View class="@Layout.content self-center w-auto min-w-xxl p-0.75 rounded-panel bg-gold shadow-glow-lg shadow-gold @max-reflow/versus-body:min-w-xl @max-reflow/versus-body:self-center" aria-hidden="true">
          <View class="relative w-full min-h-xxl px-4 py-2 rounded-card bg-gold-fg flex-row items-center justify-center @max-reflow/versus-body:min-h-xl @max-reflow/versus-body:px-3">
            <View class="absolute inset-0 rounded-card overflow-hidden pointer-events-none">
              <View class="absolute -inset-x-lg -top-panel bottom-0 nine-glow bg-gold opacity-dim" />
            </View>
            <Text class="px-1 text-display-lg leading-none font-bold italic text-gold whitespace-nowrap @max-reflow/versus-body:text-display-sm">{t("arena.versus.vs")}</Text>
          </View>
        </View>
        <Side name={props.nameB || undefined} team="b" fighters={props.sideB ?? []} />
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaVersusProps>> = {
  default: {"nameA":"","nameB":"","at":1,"sideA":[{"id":"you","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Gold II","local":true}],"sideB":[{"id":"rook","name":"Rook","portrait":0,"icon":"shield","character":"Brenna","rank":"Gold I","local":false}]},
  teams: {"nameA":"Iron Wolves","nameB":"Ember Court","at":2,"sideA":[{"id":"kai","name":"Kai","portrait":0,"icon":"shield","character":"Brenna","rank":"Platinum III","local":false},{"id":"you","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Gold II","local":true},{"id":"ana","name":"Ana","portrait":0,"icon":"heart","character":"Sela","rank":"Gold IV","local":false}],"sideB":[{"id":"rook","name":"Rook","portrait":0,"icon":"bolt","character":"Idris","rank":"Gold I","local":false},{"id":"wren","name":"Wren","portrait":0,"icon":"leaf","character":"Maren","rank":"","local":false},{"id":"quill","name":"Quill","portrait":0,"icon":"star","character":"Quill","rank":"Silver I","local":false}]},
  overflow: {"nameA":"The Unbroken Wardens of the Ninefold Gate","nameB":"Ember Court Invitational Reserve","at":4,"sideA":[{"id":"a1","name":"Maximilian Vandenberghe-Okonkwo","portrait":0,"icon":"crown","character":"Ysolde the Unbroken, Warden of the Ninefold Gate","rank":"Grandmaster · 3,912 SR · Top 0.1%","local":false},{"id":"a2","name":"Rhea","portrait":0,"icon":"sword","character":"Vex","rank":"Diamond I","local":true},{"id":"a3","name":"Ana","portrait":0,"icon":"heart","character":"Sela","rank":"Diamond II","local":false},{"id":"a4","name":"Kai","portrait":0,"icon":"shield","character":"Brenna","rank":"Diamond III","local":false},{"id":"a5","name":"Jo","portrait":0,"icon":"music","character":"Tamsin","rank":"Master","local":false}],"sideB":[{"id":"b1","name":"Abernathy-Whitcombe","portrait":0,"icon":"bolt","character":"Idris","rank":"Grandmaster","local":false},{"id":"b2","name":"Wren","portrait":0,"icon":"leaf","character":"Maren","rank":"Master","local":false},{"id":"b3","name":"Rook","portrait":0,"icon":"flag","character":"Kestrel","rank":"Diamond I","local":false},{"id":"b4","name":"Moreau","portrait":0,"icon":"fire","character":"Ashen Pyre","rank":"Diamond IV","local":false},{"id":"b5","name":"Laurent","portrait":0,"icon":"gem","character":"Hollow","rank":"","local":false}]},
};
