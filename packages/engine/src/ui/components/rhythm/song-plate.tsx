import type { Texture } from "@origingame/engine";
import { For, Icon, Image, Show, Text, View, packClass, t } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import "./rhythm.en.strings.ts";
import { useDockedHudSlot } from "../../layout/hud-stage";
import { HudPlate } from "../hud/hud-plate";

function tierTone(tier: string): BadgeTone {
  switch (tier) {
    case "easy": return "success";
    case "hard": return "warn";
    case "expert": return "danger";
    case "master":
    case "special": return "accent";
    default: return "info";
  }
}

export interface RhythmSongPlateProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The song's title. */
  title: string;
  /** The artist as the game words it; empty hides it. */
  artist: string;
  /** The tempo as the game words it (174, 90–180), read with BPM after it; empty hides it. */
  bpm: string;
  /** The cover art texture (og.load.texture); 0 shows the music glyph in its place. */
  jacket: Texture | 0;
  /** The chart's family (easy, normal, hard, expert, master, special): the colour of its chip, never alone; normal or any other word takes the info colour. */
  tier: string;
  /** The chart's name as the game words it (Expert); empty hides the chip. */
  chart: string;
  /** The chart's level number, beside its name; 0 or less hides it. */
  rating: number;
  /** The modifiers in play, keyed rows of { id, label } in the game's order, each on a tag (×1.0, Mirror). Empty shows none. */
  modifiers: ReadonlyArray<{ id: string; label: string }>;
}

/**
 * The song the player is playing: its title, artist, tempo and cover art,
 * the chart and level, and the modifiers in play. At the screen's top corner: the jacket with a lit
 * edge, the title, the artist and tempo, the chart's chip in its tier's
 * colour with its level, and the modifiers in play. Read only.
 *
 * Also known as: now playing, song info, track info, song banner, song title card, jacket.
 */
export function RhythmSongPlate(props: RhythmSongPlateProps) {
  const slot = useDockedHudSlot();
  return (
    <View
      class={`@container/song-plate-body group/song-plate @Layout.content w-full flex-row max-w-pane-sm ${packClass("RhythmSongPlate", "frame")} ${props.class ?? ""}`}
      data-compact={slot?.().compact}
      role="group"
      label={t("rhythm.plate.name", { title: props.title })}
    >
      <HudPlate variant="emblem" accent="top" class="w-full gap-x-4 group-data-compact/song-plate:gap-x-2">
      <View class={`@Layout.content size-art max-w-full group-data-compact/song-plate:size-lg overflow-hidden ${packClass("Tile", "frame")}`}>
        <Show when={props.jacket} fallback={
          <View class="size-full flex-row items-center justify-center">
            <Icon class={`size-11/25 ${packClass("RhythmSongPlate", "icon")}`} name="music" />
          </View>
        }>
          <Image class="size-full object-cover" src={props.jacket} />
        </Show>
      </View>
      <View class={`flex-col gap-0.5 @Layout.viewport`}>
        <Text class={`${packClass("RhythmSongPlate", "title")} whitespace-nowrap text-ellipsis overflow-hidden ${packClass("Hud", "text")}`}>
          {props.title}
        </Text>
        <Show when={props.artist !== "" || props.bpm !== ""}>
          <Text class={`${packClass("RhythmSongPlate", "artist")} whitespace-nowrap text-ellipsis overflow-hidden ${packClass("Hud", "text")}`}>
            {props.artist !== "" && props.bpm !== "" ? t("rhythm.plate.byline", { artist: props.artist, bpm: props.bpm }) : (props.artist !== "" ? props.artist : t("rhythm.songs.bpm", { bpm: props.bpm }))}
          </Text>
        </Show>
        <Show when={props.chart !== "" || (props.modifiers ?? []).length}>
          <View class="flex flex-row flex-wrap gap-1 mt-0.5">
            <Show when={props.chart !== ""}>
              <Badge tone={tierTone(props.tier)} variant="solid" class="max-w-full">
                {props.rating > 0 ? t("rhythm.plate.chart", { chart: props.chart, rating: props.rating }) : props.chart}
              </Badge>
            </Show>
            <For each={props.modifiers ?? []} key={(m) => m.id}>
              {(m) => (
                <Badge tone="neutral" variant="soft" class="max-w-full">
                  {m().label}
                </Badge>
              )}
            </For>
          </View>
        </Show>
      </View>
      </HudPlate>
    </View>
  );
}

export const fixtures: Record<string, Partial<RhythmSongPlateProps>> = {
  default: {"title":"Neon Tidal","artist":"Halcyon Array","bpm":"174","jacket":0,"tier":"expert","chart":"Expert","rating":27,"modifiers":[{"id":"speed","label":"×1.0"},{"id":"mirror","label":"Mirror"}]},
  plain: {"title":"Skyline Drive","artist":"","bpm":"","jacket":0,"tier":"normal","chart":"","rating":0,"modifiers":[]},
  master: {"title":"Glasswing","artist":"Teleport Choir","bpm":"200","jacket":0,"tier":"master","chart":"Master","rating":31,"modifiers":[{"id":"hidden","label":"Hidden"}]},
  special: {"title":"Final Ascent","artist":"Orchid Unit","bpm":"90–240","jacket":0,"tier":"special","chart":"Special","rating":99,"modifiers":[]},
  overflow: {"title":"The Unbearably Long Extended Twelve-Minute Midnight Orchestral Remix of a Song","artist":"The Philharmonic Synthesizer Ensemble of the Northern Coast featuring Everyone","bpm":"60–240","jacket":0,"tier":"special","chart":"Remaster Ultimate Challenge","rating":16.5,"modifiers":[{"id":"speed","label":"×10.5"},{"id":"mirror","label":"Mirror"},{"id":"hidden","label":"Hidden"},{"id":"sudden","label":"Sudden death"}]},
};
