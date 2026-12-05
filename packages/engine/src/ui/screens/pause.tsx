import { For, Icon, Show, Text, View, formatDuration, packClass, t, useLayout, type UiEvent } from "@origingame/engine/ui";
import { InputGlyph } from "../controls/input-glyph";
import { MenuEntry, MenuList } from "../controls/menu-list";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./pause.en.strings.ts";

export interface PauseObjectiveStep {
  /** Stable key of the step in the list. */
  id: string;
  /** The step's words. */
  text: string;
  /** Completed: a check and the words struck through; default false (a star). */
  done?: boolean;
}

export interface PauseControlHint {
  /** The input action whose bound glyph is shown (jump, interact). */
  action: string;
  /** What the action does, beside its glyph. */
  label: string;
}

export interface PauseScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The current objective (empty: none). */
  objective: string;
  /** The objective's steps, as lines under it in the summary panel; empty or absent: none. */
  objectives?: ReadonlyArray<PauseObjectiveStep> | undefined;
  /** The game's own controls, shown beside the menu as glyph and word; left out, none (the footer's hints say how to choose and resume). */
  controls?: ReadonlyArray<PauseControlHint> | undefined;
  /** Time played this run, in seconds, under the objective; 0 or less: hidden. */
  played: number;
  /** Saving is allowed here; otherwise Save is shown disabled. Default false. */
  canSave?: boolean;
  /** The game's own rows (Restart stage), placed among the built-in ones; absent: none. */
  rows?: ReadonlyArray<PauseRow>;
  /** Fires when one of the game's own rows (`rows`) is pressed, with its `key`. */
  onRow?: ((e: UiEvent, key: string) => void) | undefined;
  /** Content that replaces the summary panel (objective, steps, time played, controls); absent: that panel. */
  side?: (() => JSX.Element) | undefined;
  /** Fires on Controls; the key is never given. Absent: no Controls row. */
  onControls?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Load; the key is never given. Absent: no Load row. */
  onLoad?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Quit (the game), a danger row after the separator; the key is never given. Absent: no Quit row. */
  onQuit?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Quit to menu, after the separator; the key is never given. Absent: no row. */
  onQuitToMenu?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Resume or the `back` action; the key is never given. Absent: no Resume row. */
  onResume?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Save; the key is never given. Absent: no Save row. */
  onSave?: ((e: UiEvent, key?: string) => void) | undefined;
  /** Fires on Settings; the key is never given. Absent: no Settings row. */
  onSettings?: ((e: UiEvent, key?: string) => void) | undefined;
}

/** A row of the pause menu: a game's own (PauseScreenProps.rows), drawn as the built-in ones are. */
export interface PauseRow {
  /** Stable key, given to `onRow` when the row is pressed. */
  key: string;
  /** The row's words. */
  label: string;
  /** Key of the row in the same group it follows (resume, settings, controls, save, load; quitToMenu, quit, or one of the game's); empty, absent or not found: the group's end. */
  after?: string;
  /** In the lesser group after the separator, with Quit to menu and Quit; default false. */
  minor?: boolean;
  /** Drawn as a destructive choice; default false. */
  danger?: boolean;
  /** Shown but not pressable; default false. */
  disabled?: boolean;
}

type Entry = PauseRow & { name: string; apart: boolean; press: (e: UiEvent) => void };

function pauseRows(props: PauseScreenProps): Entry[] {
  const own = (key: string, label: string, handler: ((e: UiEvent) => void) | undefined, more: Partial<PauseRow> = {}) =>
    handler ? [{ key, label, name: key.charAt(0).toUpperCase() + key.slice(1), apart: false, press: handler, ...more }] : [];
  const main: Entry[] = [
    ...own("resume", t("screen.pause.resume"), props.onResume && ((e) => props.onResume!(e))),
    ...own("settings", t("screen.pause.settings"), props.onSettings && ((e) => props.onSettings!(e))),
    ...own("controls", t("screen.pause.controls"), props.onControls && ((e) => props.onControls!(e))),
    ...own("save", t("screen.pause.save"), props.onSave && ((e) => props.onSave!(e)), { disabled: !props.canSave }),
    ...own("load", t("screen.pause.load"), props.onLoad && ((e) => props.onLoad!(e))),
  ];
  const minor: Entry[] = [
    ...own("quitToMenu", t("screen.pause.quitToMenu"), props.onQuitToMenu && ((e) => props.onQuitToMenu!(e)), { minor: true }),
    ...own("quit", t("screen.pause.quit"), props.onQuit && ((e) => props.onQuit!(e)), { minor: true, danger: true }),
  ];
  for (const row of props.rows ?? []) {
    const group = row.minor ? minor : main;
    const entry: Entry = { ...row, name: row.key, apart: false, press: (e) => props.onRow?.(e, row.key) };
    const at = row.after ? group.findIndex((r) => r.key === row.after) : -1;
    if (at < 0) group.push(entry);
    else group.splice(at + 1, 0, entry);
  }
  if (main.length > 0 && minor.length > 0) minor[0] = { ...minor[0]!, apart: true };
  return [...main, ...minor];
}

/**
 * Stops play and lets the player resume, change settings, save, load or quit:
 * given the objective and its steps, time played, controls and the game's own rows.
 * Commercial pause menu: left menu rail paired with a structured right-hand
 * summary panel (active quest objectives, session duration, and quick controls
 * reference) so the right side of the viewport carries clear, actionable game context.
 * A built-in row shows only when its handler is given; Resume has first focus.
 * On a narrow screen the summary panel is hidden and the objective and time
 * played sit on a plate above the menu.
 *
 * Also known as: pause menu, escape menu, in-game menu, game paused, options overlay, esc menu.
 */
export function PauseScreen(props: PauseScreenProps) {
  const controlHints = () => props.controls ?? [];
  // The time played stands under an objective, never alone on the scene.
  const hasObjectiveContent = () => props.objective !== "" || (props.objectives?.length ?? 0) > 0;

  // What the paused game is about, set straight on the held scene: no cards,
  // no chips. The objective reads as a title, its steps as lines, the game's
  // own controls as glyph and word.
  const summary = () =>
    props.side ? (
      props.side()
    ) : (
      <View class="flex-col w-pane-md max-w-full gap-xl transition duration-90 ease-out starting:opacity-0 starting:translate-x-sm">
        <Show when={hasObjectiveContent()}>
          <View class="flex-col gap-sm">
            <Show when={props.objective !== ""}>
              <Text class="text-sm font-bold text-gold text-shadow-lift">
                {t("screen.pause.objectiveLabel")}
              </Text>
              <Text class="font-display text-display-sm leading-snug font-bold text-stage-fg text-shadow-lift">
                {props.objective}
              </Text>
            </Show>
            <Show when={(props.objectives ?? []).length > 0}>
              <View class="flex-col gap-xs pt-xs">
                <For each={props.objectives ?? []} key={(step) => step.id}>
                  {(step) => (
                    <View class="flex-row items-center gap-sm">
                      <Icon
                        class={`size-icon-xs @Layout.content ${step().done ? "text-success" : "text-gold"}`}
                        name={step().done ? "check" : "star"}
                      />
                      <Text class={`text-base @Layout.text text-shadow-lift ${step().done ? "line-through text-stage-muted" : "text-stage-fg font-medium"}`}>
                        {step().text}
                      </Text>
                    </View>
                  )}
                </For>
              </View>
            </Show>
            <Show when={props.played > 0}>
              <Text class="text-caption tabular-nums text-stage-muted text-shadow-lift">
                {t("screen.pause.Played", { played: formatDuration(props.played) })}
              </Text>
            </Show>
          </View>
        </Show>

        <Show when={controlHints().length > 0}>
          <View class="flex-col gap-xs">
            <For each={controlHints()} key={(h) => `${h.action}-${h.label}`}>
              {(h) => (
                <View class="flex-row items-center gap-sm">
                  <InputGlyph action={h().action} size="sm" />
                  <Text class="text-base font-semibold text-stage-fg text-shadow-lift truncate">{h().label}</Text>
                </View>
              )}
            </For>
          </View>
        </Show>
      </View>
    );

  const menu = () => (
    <>
      <Text class={`${packClass("Screen", "heading")} @max-md/pause-body:self-center @max-md/pause-body:text-center @max-md/pause-body:text-display-xl phone-landscape:text-display-md`}>
        {t("screen.pause.title")}
      </Text>
      <Show when={props.objective !== "" || props.played > 0}>
        <View class={`hidden @max-md/pause-stage:flex flex-col gap-y-xs w-full phone-landscape:hidden ${packClass("Plate", "frame")}`}>
          <Show when={props.objective !== ""}>
            <Text class="font-display text-lg font-bold text-fg">
              {t("screen.pause.objectiveLabel")}
            </Text>
            <Text class="text-base leading-snug font-semibold line-clamp-2">
              {props.objective}
            </Text>
          </Show>
          <Show when={props.played > 0}>
            <Text class="text-caption tabular-nums text-fg-muted">
              {t("screen.pause.Played", { played: formatDuration(props.played) })}
            </Text>
          </Show>
        </View>
      </Show>
      <MenuList wrap label={t("screen.pause.title")} class="w-full stagger-0/0 phone-landscape:@Layout.grid phone-landscape:grid-cols-2 phone-landscape:gap-x-md phone-landscape:gap-y-xs">
        <For each={pauseRows(props)} key={(r) => r.key}>
          {(r) => (
            <>
              <Show when={r().apart}>
                <View class="col-span-full h-line bg-border-muted my-md phone-landscape:my-xs" role="separator" />
              </Show>
              <MenuEntry
                id={r().name}
                size="md"
                label={r().label}
                minor={r().minor}
                danger={r().danger}
                autofocus={r().key === "resume"}
                disabled={r().disabled === true}
                onPress={(e) => r().press(e)}
              />
            </>
          )}
        </For>
      </MenuList>
    </>
  );

  // A centred layout (a pack's `center` pause rule) stacks main over aside; the menu and the
  // summary sit side by side in one centred row instead.
  const layout = useLayout();
  const centered = () => layout().screens["pause"]?.arrangement === "center";

  return (
    <ScreenStage
      stageClass="@container/pause-stage"
      screen="pause"
      veil="full"
      sound="open"
      class={props.class}
      measure={centered() ? "xl" : undefined}
      onAction={{ back: (e) => props.onResume?.(e) }}
      mainClass="@container/pause-body justify-center-safe gap-xl transition duration-90 ease-out starting:opacity-0 starting:-translate-x-sm phone-landscape:gap-sm"
      asideClass="items-end justify-center-safe p-md @max-md/pause-stage:hidden"
      aside={centered() ? undefined : summary}
      footer={() => (
        <ScreenFooter
          hints={[
            { action: "confirm", label: t("screen.common.select") },
            { action: "back", label: t("screen.pause.resume") },
          ]}
        />
      )}
    >
      <Show when={centered()} fallback={menu()}>
        <View class="flex-row items-center justify-center gap-xl w-full min-h-0 max-h-full">
          <View class="@container/pause-body flex-col justify-center-safe gap-xl w-pane-sm max-w-full min-w-0 shrink-0 phone-landscape:gap-sm">{menu()}</View>
          <View class="flex-col min-w-0 @max-lg/pause-stage:hidden">{summary()}</View>
        </View>
      </Show>
    </ScreenStage>
  );
}

/** The fixtures' handler: a row is drawn only where the game passes one. */
const press = () => {};

export const fixtures: Record<string, Partial<PauseScreenProps>> = {
  default: {
    canSave: true,
    objective: "Reach the lighthouse before dusk",
    objectives: [
      { id: "s1", text: "Cross the flooded causeway", done: true },
      { id: "s2", text: "Light the three coastal braziers (2/3)", done: false },
      { id: "s3", text: "Confront the Harbor Warden", done: false },
    ],
    played: 4520,
    onResume: press,
    onSettings: press,
    onControls: press,
    onSave: press,
    onLoad: press,
    onQuitToMenu: press,
    onQuit: press,
  },
  ownRows: {
    canSave: false,
    objective: "",
    played: 0,
    onResume: press,
    onSettings: press,
    onQuitToMenu: press,
    onControls: undefined,
    onSave: undefined,
    onLoad: undefined,
    onQuit: undefined,
    rows: [{ key: "restart", label: "Restart stage", after: "resume" }],
    onRow: press,
  },
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = { confirm: "Select", back: "Resume" } as const;

/** How the screen mounts: its layer, first focus, what lies under it, input, pause and back. */
export const screen = { name: "pause", layer: "menu", focus: "Panel/Menu/Resume", under: "blur", input: "menu", pause: true, capture: true, remember: true, back: "resume" } as const;
