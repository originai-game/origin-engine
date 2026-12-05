import { Badge } from "../../controls/badge";
import { InputGlyph } from "../../controls/input-glyph";
import { Panel } from "../../controls/panel";
import { Toolbar } from "../../controls/toolbar";
import { Tooltip } from "../../controls/tooltip";
import { GameTile } from "../base/game-tile";
import { useDockedHudSlot } from "../../layout/hud-stage";
import type { Texture } from "@origingame/engine";
import { For, Image, packClass, Show, t, Text, View, type UiEvent } from "@origingame/engine/ui";
import "./strategy.en.strings.ts";

export interface StrategyCommandItem {
  /** The command's stable key: what focused names and what onCommand passes. */
  id: string;
  /** The command's name, for a reader and the info card's title; empty draws an empty cell. */
  name: string;
  /** The command's picture (og.load.texture); 0 draws glyph. */
  icon: Texture | 0;
  /** An icon of the atlas, drawn when icon is 0; empty with icon 0 draws no face. */
  glyph: string;
  /** The hotkey as the game names it (A), on a key cap; empty falls back to action. Hidden under a touch screen. */
  key: string;
  /** The input action whose bound glyph the cap shows when key is empty (og.input.defineAction); both empty hide the cap. */
  action: string;
  /** The command can be used; false greys it and it sends nothing. */
  enabled: boolean;
  /** The player can pay for it; false greys it, it sends nothing, and the cost is tinted in danger. */
  affordable: boolean;
  /** The price as the game words it (200), on the tile while not cooling down and in the info card; empty none. */
  cost: string;
  /** The paying resource's picture (og.load.texture) before the cost in the info card; 0 none. */
  costIcon: Texture | 0;
  /** The share of the cooldown still to run as a 0..1 fraction, a dark sweep over the art; 0 or less is ready. */
  cooldown: number;
  /** The cooldown's figure as the game words it (18), over the art while cooling down; empty none. */
  time: string;
  /** A toggle that is on or the order in hand: its edge lit. */
  active: boolean;
  /** What the command does, in the game's words, on the info card; empty none. */
  detail: string;
  /** The cooldown's length in the game's words (Cooldown 45 s), on a tag in the info card; empty none. */
  cooldownText: string;
  /** When it is ready again in the game's words (Ready in 18 s), on a gold tag in the info card; empty none. */
  readyText: string;
  /** Why it cannot be used now (Need a Blacksmith), on the info card and read with the tile; empty none. */
  reason: string;
}

export interface StrategyCommandsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The command card in grid order, four to a row, keyed rows of { id, name, icon, glyph, key, action, enabled, affordable, cost, costIcon, cooldown, time, active, detail, cooldownText, readyText, reason }: name for a reader and the info card's title, empty draws an empty cell; icon the command's picture (og.load.texture), 0 draws glyph (an icon of the atlas); key the hotkey as the game names it (A), or action the input action whose bound glyph the cap shows (og.input.defineAction), both empty hide it, hidden under a touch screen; enabled false greys it and it sends nothing; affordable false greys it and tints cost in danger; cost and costIcon the price as the game words it (200, shown on the tile while ready and in the info card) and the resource's picture; cooldown 0 to 1 still to run, a dark sweep over the art, with time its figure (18); active a toggle that is on or the order in hand, its edge lit; detail, cooldownText and readyText the info card's words (Cooldown 45 s, Ready in 18 s); reason why it cannot be used now (Need a Blacksmith), on the info card. */
  commands?: ReadonlyArray<StrategyCommandItem>;
  /** The id of the command whose info card stands over the grid (the one under the pointer, as the game decides); empty shows none and gives each tile a tooltip instead. A phone shows no card. */
  focused: string;
  /** Fires with the event and the command's id when its tile is pressed, unless it is disabled or unaffordable. */
  onCommand?: (e: UiEvent, id: string) => void;
}

function CommandDetails(props: { command: StrategyCommandItem }) {
  const c = () => props.command;
  return (
    <View class="flex-col gap-y-1 max-w-pane-xs">
      <View class="flex-row items-center justify-between gap-x-2 @Layout.text">
        <Text class={`@Layout.text ${packClass("StrategyCommands", "name")} whitespace-nowrap truncate`}>
          {c().name}
        </Text>
        <Show when={c().key || c().action}>
          <InputGlyph
            class="pointer-coarse:hidden @Layout.content"
            size="sm"
            keyLabel={c().key || undefined}
            action={c().key ? undefined : c().action}
          />
        </Show>
      </View>
      <Show when={c().detail}>
        <Text class={`${packClass("StrategyCommands", "detail")} whitespace-normal`}>
          {c().detail}
        </Text>
      </Show>
      <Show when={c().cost || c().cooldownText || c().readyText}>
        <View class="flex-row flex-wrap items-center gap-x-2 gap-y-1 @Layout.text">
          <Show when={c().cost}>
            <View class="flex-row items-center gap-x-1">
              <Show when={c().costIcon}>
                <Image class="size-icon-xs" src={c().costIcon} />
              </Show>
              <Text class={`whitespace-nowrap ${packClass("StrategyCommands", "cost", c().affordable ? "affordable" : "unaffordable")}`}>
                {c().cost}
              </Text>
            </View>
          </Show>
          <Show when={c().cooldownText}>
            <Badge tone="neutral" variant="soft">{c().cooldownText}</Badge>
          </Show>
          <Show when={c().readyText}>
            <Badge tone="gold" variant="soft">{c().readyText}</Badge>
          </Show>
        </View>
      </Show>
      <Show when={c().reason}>
        <Text class={`${packClass("StrategyCommands", "reason")} whitespace-normal`} role="status">
          {c().reason}
        </Text>
      </Show>
    </View>
  );
}

/**
 * The commands the player can give: abilities, orders and buildings with
 * their hotkeys, costs, cooldowns and why one cannot be used, from
 * `commands`. At the bottom right as GameTile cells four to a row on the
 * pack's low HUD tray (`Hud.tray`), with Tooltip inspection and an optional
 * pinned focused info card.
 *
 * Also known as: command card, ability grid, build menu, action bar, order panel, unit commands, hotkey grid.
 */
export function StrategyCommands(props: StrategyCommandsProps) {
  const dock = useDockedHudSlot();
  return (
    <View class={`group/dock-strategy-commands @container/strategy-commands w-fit max-w-full @Layout.text flex-col items-stretch ${packClass("StrategyCommands", "frame")} gap-y-2 ${props.class ?? ""}`} data-compact={dock?.().compact}>
      <For each={props.commands ?? []} key={(c) => c.id}>
        {(c) => (
          <Show when={c().id === props.focused && c().name}>
            <Panel
              variant="tight"
              class="w-5xl max-w-full @Layout.text group-data-compact/dock-strategy-commands:hidden"
            >
              <CommandDetails command={c()} />
            </Panel>
          </Show>
        )}
      </For>
      <Toolbar
        class={`group/grid @Layout.grid grid-cols-4 gap-2 justify-start self-end group-data-compact/dock-strategy-commands:self-stretch ${packClass("Hud", "tray")}`}
        label={t("strategy.commands.name")}
      >
        <For each={props.commands ?? []} key={(c) => c.id}>
          {(c) => {
            const tile = () => (
              <GameTile
                size="md"
                name={c().name}
                image={c().icon}
                icon={c().glyph}
                hotkey={c().key || undefined}
                action={c().key ? undefined : c().action || undefined}
                cost={c().cooldown <= 0 && c().cost ? c().cost : undefined}
                unaffordable={!c().affordable}
                active={c().active}
                disabled={!c().enabled || !c().affordable}
                valueText={c().reason || c().readyText || c().detail || undefined}
                onPress={(e) => props.onCommand?.(e, c().id)}
              >
                <Show when={c().cooldown > 0}>
                  <View
                    class={`absolute inset-0 pointer-events-none ${packClass("Tile", "cooldown")} ${packClass("Ability", "sweep")}`}
                    wipe={Math.min(Math.max(c().cooldown, 0), 1)}
                    wipeCcw
                  />
                </Show>
                <Show when={c().cooldown > 0 && c().time}>
                  <View class="absolute inset-0 flex items-center justify-center pointer-events-none">
                    <Text class={`${packClass("StrategyCommands", "count")} whitespace-nowrap ${packClass("Tile", "count")}`}>
                      {c().time}
                    </Text>
                  </View>
                </Show>
              </GameTile>
            );
            return (
              <Show when={c().name} fallback={<GameTile size="md" empty />}>
                <Show when={!props.focused} fallback={tile()}>
                  <Tooltip
                    placement="top"
                    content={() => <CommandDetails command={c()} />}
                  >
                    {tile()}
                  </Tooltip>
                </Show>
              </Show>
            );
          }}
        </For>
      </Toolbar>
    </View>
  );
}

export const fixtures: Record<string, Partial<StrategyCommandsProps>> = {
  default: {"focused":"rally","commands":[{"id":"attack","name":"Attack move","icon":0,"glyph":"sword","key":"A","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":true,"detail":"Move, attacking enemies on the way.","cooldownText":"","readyText":"","reason":""},{"id":"hold","name":"Hold ground","icon":0,"glyph":"shield","key":"H","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"Stand and fight where you are.","cooldownText":"","readyText":"","reason":""},{"id":"rally","name":"Rally banner","icon":0,"glyph":"flag","key":"R","action":"","enabled":true,"affordable":true,"cost":"250","costIcon":0,"cooldown":0.6,"time":"18","active":false,"detail":"Nearby troops move 15% faster and hold formation for 20 s.","cooldownText":"Cooldown 45 s","readyText":"Ready in 18 s","reason":""},{"id":"upgrade","name":"Forge upgrade","icon":0,"glyph":"gear","key":"U","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"Better weapons for every Man-at-Arms.","cooldownText":"","readyText":"","reason":""},{"id":"barracks","name":"Barracks","icon":0,"glyph":"home","key":"B","action":"","enabled":true,"affordable":true,"cost":"150","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"Trains infantry.","cooldownText":"","readyText":"","reason":""},{"id":"tower","name":"Watchtower","icon":0,"glyph":"flag","key":"T","action":"","enabled":true,"affordable":false,"cost":"200","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"Shoots at enemies in range.","cooldownText":"","readyText":"","reason":"Need 200 stone"},{"id":"archer","name":"Archer","icon":0,"glyph":"bolt","key":"E","action":"","enabled":true,"affordable":true,"cost":"60","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"A ranged soldier.","cooldownText":"","readyText":"","reason":""},{"id":"blank","name":"","icon":0,"glyph":"","key":"","action":"","enabled":false,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""}]},
  unaffordable: {"focused":"castle","commands":[{"id":"castle","name":"Castle","icon":0,"glyph":"crown","key":"C","action":"","enabled":true,"affordable":false,"cost":"650","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"A stronghold that trains knights.","cooldownText":"","readyText":"","reason":"Need 650 stone"},{"id":"wall","name":"Stone wall","icon":0,"glyph":"shield","key":"W","action":"","enabled":true,"affordable":false,"cost":"40","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":"Need 40 stone"},{"id":"house","name":"House","icon":0,"glyph":"home","key":"Q","action":"","enabled":true,"affordable":true,"cost":"50","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"age","name":"Next age","icon":0,"glyph":"star","key":"","action":"","enabled":false,"affordable":true,"cost":"800","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":"Needs two Castle Age buildings"}]},
  cooling: {"focused":"charge","commands":[{"id":"charge","name":"Charge","icon":0,"glyph":"bolt","key":"C","action":"","enabled":false,"affordable":true,"cost":"","costIcon":0,"cooldown":0.95,"time":"57","active":false,"detail":"Run at the enemy, knocking them down.","cooldownText":"Cooldown 60 s","readyText":"Ready in 57 s","reason":""},{"id":"heal","name":"Mend","icon":0,"glyph":"potion","key":"M","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0.25,"time":"4","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"stop","name":"Stop","icon":0,"glyph":"pause","key":"S","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""}]},
  overflow: {"focused":"banner","commands":[{"id":"move","name":"Move","icon":0,"glyph":"play","key":"M","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"stop","name":"Stop","icon":0,"glyph":"pause","key":"S","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"hold","name":"Hold position","icon":0,"glyph":"shield","key":"H","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"attack","name":"Attack move","icon":0,"glyph":"sword","key":"Left Shoulder + A","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":true,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"patrol","name":"Patrol","icon":0,"glyph":"map","key":"P","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"banner","name":"Raise the Banner of the Old Kingdom over the Northern Expeditionary Host","icon":0,"glyph":"flag","key":"B","action":"","enabled":false,"affordable":false,"cost":"12,800,000","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"Every unit within forty paces of the banner fights as if it were at full health for as long as the banner stands, and routed units return to the field.","cooldownText":"Cooldown 10 min","readyText":"","reason":"Requires the Hall of Ancestors and 400 renown"},{"id":"rally","name":"Rally","icon":0,"glyph":"crown","key":"R","action":"","enabled":false,"affordable":true,"cost":"","costIcon":0,"cooldown":0.95,"time":"1:54","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"heal","name":"Mend","icon":0,"glyph":"potion","key":"Z","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"form","name":"Formation","icon":0,"glyph":"gear","key":"F","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"split","name":"Split","icon":0,"glyph":"plus","key":"X","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"garrison","name":"Garrison","icon":0,"glyph":"home","key":"G","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""},{"id":"delete","name":"Delete","icon":0,"glyph":"close","key":"Del","action":"","enabled":true,"affordable":true,"cost":"","costIcon":0,"cooldown":0,"time":"","active":false,"detail":"","cooldownText":"","readyText":"","reason":""}]},
};
