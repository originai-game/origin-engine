import { For, Icon, Image, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Badge } from "../../controls/badge";
import { EmptyState } from "../base/empty-state";
import { HudTimer } from "../hud/hud-timer";
import { Button } from "../../controls/button";
import "./arena.en.strings.ts";

export interface DraftSlot {
  /** The slot's key. */
  id: string;
  /** a or b. */
  team?: string;
  /** ban or pick. */
  kind?: string;
  /** The character placed (empty: the slot is open). */
  name?: string;
  /** The character's portrait texture (0 shows the icon). */
  portrait?: Texture | 0;
  /** An icon name, shown while no portrait is set. */
  icon?: string;
  /** Who the pick belongs to (empty hides). */
  player?: string;
  /** The slot being filled now (Banning, Picking). */
  active?: boolean;
}

export interface ArenaDraftProps {
  class?: string;
  /** The draft's heading; empty takes the kit's (Draft). */
  title?: string;
  /** The phase the game is in: ban, pick or done (each named in words in the band). */
  phase?: string;
  /** The team choosing now: a, b, or empty for neither (its column is marked current and named in the band). */
  active?: string;
  /** The first team's name; empty takes the kit's (Blue team). */
  nameA?: string;
  /** The second team's name; empty takes the kit's (Red team). */
  nameB?: string;
  /** Both teams' ban and pick slots in the game's order. */
  slots?: ReadonlyArray<DraftSlot>;
  /** Seconds left in the turn as the game counts them (a HudTimer); negative hides it. Default -1. */
  timeLeft?: number;
  /** The turn's whole time, for the timer's ring (0: no ring). */
  timeTotal?: number;
  /** Lock in is offered (false: disabled; the game decides when the local player may lock in). */
  canConfirm?: boolean;
  /** Lock in. */
  onConfirm?: (e: UiEvent) => void;
}

/**
 * A ban and pick draft between two teams on a smoked cut card: the band
 * names the phase (Ban phase, Pick phase, Draft complete) and the team to
 * choose, with the turn's countdown as the game counts it (HudTimer); a
 * column per team holds its bans (struck, Banned) and its picks (the
 * character and its player, or Open), the slot being filled marked
 * Banning or Picking and lit white. Lock in (confirm; also the details
 * action, X or pad Y) reports once and is disabled when the game refuses.
 * The draft decides no turn, legality or timing. Approximations: the
 * portraits' octagon edges are rounded, a banned portrait's greying
 * filter is an opacity, the active slot's glow filter is dropped (its rim
 * is kept), the team inks are the default blue and red (the game's
 * seed-team colours have no class surface), the figures' condensed
 * stretch is dropped, and the scroll fade at the teams' foot is dropped,
 * and a long word wraps without breaking.
 */
const CARD = `w-full max-h-full flex-col gap-y-3 ${packClass("Panel", "frame")}`;
const KEYCAP = `@Layout.content pointer-coarse:hidden ${packClass("ArenaDraft", "keycap")}`;
const CONFIRM = `flex-row flex-wrap items-center justify-center gap-x-1 min-w-action max-w-full ${packClass("ArenaDraft", "confirm")} @max-reflow/draft-body:@Layout.action`;

function Portrait(props: { slot: () => DraftSlot; small?: boolean }) {
  const s = props.slot;
  const banned = () => (s().name ?? "") != "" && s().kind === "ban";
  return (
    <View
      class={`relative @Layout.content ${props.small ? "size-control" : "size-touch"} @max-reflow/draft-body:size-control overflow-hidden flex-row items-center justify-center ${packClass("Tile", "frame")}`}
    >
      <Show when={(s().portrait ?? 0) != 0} fallback={
        <Show when={(s().icon ?? "") != ""}>
          <Icon class={`size-icon-sm ${banned() ? packClass("ArenaDraft", "portrait-icon", "banned") : packClass("ArenaDraft", "portrait-icon", "open")}`} name={s().icon ?? ""} />
        </Show>
      }>
        <Image class={`size-full object-cover ${banned() ? packClass("ArenaDraft", "portrait-image", "banned") : ""}`} src={s().portrait ?? 0} />
      </Show>
      <Show when={banned()}>
        <Icon class={`absolute inset-0 size-full ${packClass("ArenaDraft", "ban-mark")}`} name="close" />
      </Show>
    </View>
  );
}

function DraftTeam(props: { team: "a" | "b"; name: string; active: boolean; slots: ReadonlyArray<DraftSlot> }) {
  const blue = props.team == "a";
  const ink = blue ? packClass("ArenaDraft", "ink", "a") : packClass("ArenaDraft", "ink", "b");
  const rule = blue ? packClass("ArenaDraft", "rule", "a") : packClass("ArenaDraft", "rule", "b");
  const wash = blue ? packClass("ArenaDraft", "edge", "a") : packClass("ArenaDraft", "edge", "b");
  const bans = () => (props.slots ?? []).filter((s) => s.kind == "ban");
  const picks = () => (props.slots ?? []).filter((s) => s.kind == "pick");
  return (
    <View class="@Layout.fill flex-col gap-y-1.5 @max-reflow/draft-body:@Layout.content" role="group" label={props.name} current={props.active === true}>
      <Text role="heading" level={3} class={`pb-1 ${packClass("ArenaDraft", "team")} ${ink} ${rule}`}>{props.name}</Text>
      <Text class={`${packClass("ArenaDraft", "section")} whitespace-nowrap`}>{t("arena.draft.bans")}</Text>
      <View class="flex-row flex-wrap gap-1.5" role="list" label={t("arena.draft.bans")}>
        <For each={bans()} key={(s) => s.id}>
          {(s) => (
            <View class="@Layout.pane min-w-xl max-w-full flex-col items-center gap-y-0.5" role="listitem" current={s().active === true}>
              <Portrait slot={s} small={true} />
              <Badge
                tone={s().active ? "accent" : (s().name ?? "") != "" ? "danger" : "neutral"}
                variant={s().active ? "solid" : "soft"}
              >
                {s().active ? t("arena.draft.banning") : (s().name ?? "") != "" ? t("arena.draft.banned") : t("arena.draft.open")}
              </Badge>
              <Show when={(s().name ?? "") != ""}>
                <Text class={`max-w-full text-center ${packClass("ArenaDraft", "ban-name")}`}>{s().name}</Text>
              </Show>
            </View>
          )}
        </For>
      </View>
      <Text class={`${packClass("ArenaDraft", "section")} whitespace-nowrap`}>{t("arena.draft.picks")}</Text>
      <View class={`flex-col gap-y-1.5 ${packClass("List", "cascade")}`} role="list" label={t("arena.draft.picks")}>
        <For each={picks()} key={(s) => s.id}>
          {(s) => (
            <View
              class={`flex-row items-center gap-x-sm min-h-control py-1 px-sm @max-reflow/draft-body:py-0.5 ${wash} ${s().active ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} ${packClass("List", "item")}`}
              role="listitem"
              current={s().active === true}
            >
              <Portrait slot={s} />
              <View class="@Layout.fill flex-col">
                <Text
                  class={`@Layout.text text-start ${packClass("ArenaDraft", "pick-name")} ${(s().name ?? "") == "" ? packClass("ArenaDraft", "pick-name", "open") : packClass("ArenaDraft", "pick-name", "chosen")}`}
                >
                  {(s().name ?? "") != "" ? s().name : t("arena.draft.open")}
                </Text>
                <View class="@Layout.text flex-row flex-wrap items-center gap-x-1.5">
                  <Show when={(s().player ?? "") != ""}>
                    <Text class={`@Layout.text text-start ${packClass("ArenaDraft", "player")}`}>{s().player}</Text>
                  </Show>
                  <Show when={s().active === true}>
                    <Badge tone="accent" variant="solid">{t("arena.draft.picking")}</Badge>
                  </Show>
                </View>
              </View>
            </View>
          )}
        </For>
      </View>
    </View>
  );
}

/**
 * A ban-and-pick draft: both teams' ban and pick slots in columns, the team
 * choosing now marked current, the phase named in a band, the turn's timer
 * and Lock in. The game owns the order, the turn and when the local player
 * may lock in; it reports onConfirm.
 */
export function ArenaDraft(props: ArenaDraftProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("arena.draft.title");
  const slots = () => props.slots ?? [];
  const nameA = () => props.nameA || t("arena.team.a");
  const nameB = () => props.nameB || t("arena.team.b");
  return (
    <View class={`@container/draft-body @Layout.pane max-w-full ${CARD} ${props.class ?? ""}`} label={heading()}>
      <View class="@Layout.content flex-row flex-wrap items-start justify-between gap-x-3 gap-y-1 w-full">
        <View class="@Layout.fill flex-row flex-wrap items-center gap-x-3 gap-y-1">
          <Text class={`@Layout.text ${packClass("ArenaDraft", "heading")}`}>{heading()}</Text>
          <Show when={props.phase == "ban" || props.phase == "pick" || props.phase == "done"}>
            <Badge tone="gold" variant="solid">
              {props.phase == "ban" ? t("arena.draft.ban") : props.phase == "pick" ? t("arena.draft.pick") : t("arena.draft.done")}
            </Badge>
          </Show>
          <Show when={props.active == "a" || props.active == "b"}>
            <Text class={`@Layout.text ${packClass("ArenaDraft", "turn")}`} role="status">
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
      <Show when={slots().length} fallback={
        <EmptyState icon="shield" title={t("arena.draft.empty")} />
      }>
        <Scroll class={packClass("ArenaDraft", "list")}>
          <View class="flex-row items-start gap-x-3 w-full @max-reflow/draft-body:flex-col @max-reflow/draft-body:items-stretch">
            <DraftTeam team="a" name={nameA()} active={props.active == "a"} slots={slots().filter((s) => s.team == "a")} />
            <DraftTeam team="b" name={nameB()} active={props.active == "b"} slots={slots().filter((s) => s.team == "b")} />
          </View>
        </Scroll>
      </Show>
      <Show when={props.phase != "done"}>
        <View class="@Layout.content flex-row justify-end w-full">
          <Button variant="primary"
            class={CONFIRM}
            label={t("arena.draft.confirm")}
            disabled={!(props.canConfirm ?? false) || props.phase == "done"}
            onPress={(e) => props.onConfirm?.(e)}
          >
            <Text class={KEYCAP} glyph="details" />
            <Text class={packClass("ArenaDraft", "confirm-label")}>{t("arena.draft.confirm")}</Text>
          </Button>
        </View>
      </Show>
    </View>
  );
}

export const fixtures: Record<string, Partial<ArenaDraftProps>> = {
  default: {"title":"","phase":"pick","active":"a","nameA":"","nameB":"","timeLeft":21,"timeTotal":30,"canConfirm":true,"slots":[{"id":"ab1","team":"a","kind":"ban","name":"Oarsman","portrait":0,"icon":"skull","player":"","active":false},{"id":"ab2","team":"a","kind":"ban","name":"Lurker","portrait":0,"icon":"drop","player":"","active":false},{"id":"ap1","team":"a","kind":"pick","name":"Brenna","portrait":0,"icon":"shield","player":"Kai","active":false},{"id":"ap2","team":"a","kind":"pick","name":"","portrait":0,"icon":"","player":"You","active":true},{"id":"ap3","team":"a","kind":"pick","name":"","portrait":0,"icon":"","player":"Ana","active":false},{"id":"bb1","team":"b","kind":"ban","name":"Sela","portrait":0,"icon":"heart","player":"","active":false},{"id":"bb2","team":"b","kind":"ban","name":"Idris","portrait":0,"icon":"bolt","player":"","active":false},{"id":"bp1","team":"b","kind":"pick","name":"Vex","portrait":0,"icon":"sword","player":"Rook","active":false},{"id":"bp2","team":"b","kind":"pick","name":"Maren","portrait":0,"icon":"leaf","player":"Wren","active":false},{"id":"bp3","team":"b","kind":"pick","name":"","portrait":0,"icon":"","player":"Quill","active":false}]},
  ban: {"title":"","phase":"ban","active":"b","nameA":"","nameB":"","timeLeft":6,"timeTotal":20,"canConfirm":false,"slots":[{"id":"ab1","team":"a","kind":"ban","name":"Oarsman","portrait":0,"icon":"skull","player":"","active":false},{"id":"ab2","team":"a","kind":"ban","name":"","portrait":0,"icon":"","player":"","active":false},{"id":"ap1","team":"a","kind":"pick","name":"","portrait":0,"icon":"","player":"Kai","active":false},{"id":"ap2","team":"a","kind":"pick","name":"","portrait":0,"icon":"","player":"You","active":false},{"id":"bb1","team":"b","kind":"ban","name":"","portrait":0,"icon":"","player":"","active":true},{"id":"bb2","team":"b","kind":"ban","name":"","portrait":0,"icon":"","player":"","active":false},{"id":"bp1","team":"b","kind":"pick","name":"","portrait":0,"icon":"","player":"Rook","active":false},{"id":"bp2","team":"b","kind":"pick","name":"","portrait":0,"icon":"","player":"Wren","active":false}]},
  done: {"title":"","phase":"done","active":"","nameA":"Iron Wolves","nameB":"Ember Court","timeLeft":-1,"timeTotal":0,"canConfirm":false,"slots":[{"id":"ab1","team":"a","kind":"ban","name":"Oarsman","portrait":0,"icon":"skull","player":"","active":false},{"id":"ap1","team":"a","kind":"pick","name":"Brenna","portrait":0,"icon":"shield","player":"Kai","active":false},{"id":"ap2","team":"a","kind":"pick","name":"Vex","portrait":0,"icon":"sword","player":"You","active":false},{"id":"bb1","team":"b","kind":"ban","name":"Sela","portrait":0,"icon":"heart","player":"","active":false},{"id":"bp1","team":"b","kind":"pick","name":"Idris","portrait":0,"icon":"bolt","player":"Rook","active":false},{"id":"bp2","team":"b","kind":"pick","name":"Maren","portrait":0,"icon":"leaf","player":"Wren","active":false}]},
  overflow: {"title":"Championship Series · Grand Finals · Deciding match draft","phase":"pick","active":"b","nameA":"The Unbroken Wardens of the Ninefold Gate","nameB":"Ember Court Invitational Reserve","timeLeft":3,"timeTotal":30,"canConfirm":false,"slots":[{"id":"ab1","team":"a","kind":"ban","name":"Ysolde the Unbroken, Warden of the Ninefold Gate","portrait":0,"icon":"crown","player":"","active":false},{"id":"ab2","team":"a","kind":"ban","name":"Lurker","portrait":0,"icon":"drop","player":"","active":false},{"id":"ab3","team":"a","kind":"ban","name":"Hollow","portrait":0,"icon":"gem","player":"","active":false},{"id":"ap1","team":"a","kind":"pick","name":"Brenna","portrait":0,"icon":"shield","player":"Maximilian Vandenberghe-Okonkwo","active":false},{"id":"ap2","team":"a","kind":"pick","name":"Vex","portrait":0,"icon":"sword","player":"You","active":false},{"id":"ap3","team":"a","kind":"pick","name":"Tamsin","portrait":0,"icon":"music","player":"Ana","active":false},{"id":"ap4","team":"a","kind":"pick","name":"Gorrum","portrait":0,"icon":"bomb","player":"Kai","active":false},{"id":"ap5","team":"a","kind":"pick","name":"Quill","portrait":0,"icon":"star","player":"Jo","active":false},{"id":"bb1","team":"b","kind":"ban","name":"Sela","portrait":0,"icon":"heart","player":"","active":false},{"id":"bb2","team":"b","kind":"ban","name":"Idris","portrait":0,"icon":"bolt","player":"","active":false},{"id":"bb3","team":"b","kind":"ban","name":"Ashen Pyre","portrait":0,"icon":"fire","player":"","active":false},{"id":"bp1","team":"b","kind":"pick","name":"Maren","portrait":0,"icon":"leaf","player":"Rook","active":false},{"id":"bp2","team":"b","kind":"pick","name":"Kestrel","portrait":0,"icon":"flag","player":"Wren","active":false},{"id":"bp3","team":"b","kind":"pick","name":"Wren","portrait":0,"icon":"apple","player":"Abernathy-Whitcombe","active":false},{"id":"bp4","team":"b","kind":"pick","name":"","portrait":0,"icon":"","player":"Moreau","active":true},{"id":"bp5","team":"b","kind":"pick","name":"","portrait":0,"icon":"","player":"Laurent","active":false}]},
};
