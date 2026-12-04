import { For, Icon, Show, Text, View, formatDuration, packClass, t, useLayout, type UiEvent } from "@origingame/engine/ui";
import { Badge } from "../controls/badge";
import { InputGlyph } from "../controls/input-glyph";
import { MenuEntry, MenuList } from "../controls/menu-list";
import { ScreenFooter } from "../layout/screen-chrome";
import { ScreenStage } from "../layout/screen-stage";
import "./pause.en.strings.ts";

export interface PauseObjectiveStep {
  id: string;
  text: string;
  done?: boolean;
}

export interface PauseControlHint {
  action: string;
  label: string;
}

export interface PauseScreenProps {
  /** Classes after the screen's own (a placement, an inset): the root fills the layer it is mounted in by default. */
  class?: string | undefined;
  /** The current objective (empty: none). */
  objective: string;
  /** Optional list of active quest/objective steps shown in the right-hand summary panel. */
  objectives?: ReadonlyArray<PauseObjectiveStep> | undefined;
  /** Optional controls summary entries shown in the right-hand summary panel. */
  controls?: ReadonlyArray<PauseControlHint> | undefined;
  /** Seconds played this run. */
  played: number;
  /** Saving is allowed here. */
  canSave?: boolean;
  /** The game's own rows (Restart stage). */
  rows?: ReadonlyArray<PauseRow>;
  /** A row of the game's (props.rows) pressed, with its key. */
  onRow?: ((e: UiEvent, key: string) => void) | undefined;
  /** Content the caller supplies (overrides default structured right-hand summary panel). */
  side?: (() => JSX.Element) | undefined;
  /** The controls event. */
  onControls?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The load event. */
  onLoad?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The quit event. */
  onQuit?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The quitToMenu event. */
  onQuitToMenu?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The resume event. */
  onResume?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The save event. */
  onSave?: ((e: UiEvent, key?: string) => void) | undefined;
  /** The settings event. */
  onSettings?: ((e: UiEvent, key?: string) => void) | undefined;
}

/** A row of the pause menu: a game's own (PauseScreenProps.rows), drawn as the built-in ones are. */
export interface PauseRow {
  key: string;
  label: string;
  after?: string;
  minor?: boolean;
  danger?: boolean;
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
 * Commercial pause menu: left menu rail paired with a structured right-hand
 * summary panel (active quest objectives, session duration, and quick controls
 * reference) so the right side of the viewport carries clear, actionable game context.
 */
export function PauseScreen(props: PauseScreenProps) {
  const defaultControls = (): ReadonlyArray<PauseControlHint> => [
    { action: "confirm", label: t("screen.common.select") },
    { action: "back", label: t("screen.pause.resume") },
    { action: "interact", label: t("screen.pause.interact") },
  ];
  const controlHints = () => (props.controls && props.controls.length > 0 ? props.controls : defaultControls());
  const hasObjectiveContent = () => props.objective !== "" || (props.objectives?.length ?? 0) > 0 || props.played > 0;

  const summary = () =>
    props.side ? (
      props.side()
    ) : (
      <View class="flex-col w-pane-md max-w-full gap-md transition duration-90 ease-out starting:opacity-0 starting:translate-x-sm">
        <Show when={hasObjectiveContent()}>
          <View class={`flex-col gap-md p-lg ${packClass("Panel", "frame")}`}>
            <View class="flex-row items-center justify-between gap-sm border-b border-border-muted pb-sm">
              <View class="flex-row items-center gap-xs">
                <Icon class="size-icon-sm text-gold" name="compass" />
                <Text class="font-display text-lg font-bold text-fg">
                  {t("screen.pause.sessionTitle")}
                </Text>
              </View>
              <Show when={props.played > 0}>
                <Badge tone="neutral" variant="soft">
                  <Icon class="size-icon-xxs" name="clock" />
                  <Text class="tabular-nums whitespace-nowrap">
                    {t("screen.pause.Played", { played: formatDuration(props.played) })}
                  </Text>
                </Badge>
              </Show>
            </View>

            <Show when={props.objective !== ""}>
              <View class="flex-col gap-xs">
                <Text class="text-sm font-bold text-gold">
                  {t("screen.pause.objectiveLabel")}
                </Text>
                <Text class="font-display text-xl leading-snug font-bold text-fg">
                  {props.objective}
                </Text>
              </View>
            </Show>

            <Show when={(props.objectives ?? []).length > 0}>
              <View class="flex-col gap-xs pt-xs">
                <For each={props.objectives ?? []} key={(step) => step.id}>
                  {(step) => (
                    <View class={`flex-row items-center gap-sm py-xs px-sm rounded-control ${packClass("Well", "frame")}`}>
                      <Icon
                        class={`size-icon-xs @Layout.content ${step().done ? "text-success" : "text-gold"}`}
                        name={step().done ? "check" : "star"}
                      />
                      <Text class={`text-sm @Layout.text ${step().done ? "line-through text-fg-muted" : "text-fg font-medium"}`}>
                        {step().text}
                      </Text>
                    </View>
                  )}
                </For>
              </View>
            </Show>
          </View>
        </Show>

        <View class={`flex-col gap-sm p-lg ${packClass("Panel", "frame")}`}>
          <View class="flex-row items-center gap-xs border-b border-border-muted pb-sm">
            <Icon class="size-icon-sm text-accent" name="gamepad" />
            <Text class="font-display text-lg font-bold text-fg">
              {t("screen.pause.controlsTitle")}
            </Text>
          </View>
          <View class="@Layout.grid grid-cols-2 gap-sm">
            <For each={controlHints()} key={(h) => `${h.action}-${h.label}`}>
              {(h) => (
                <View class={`flex-row items-center gap-sm px-sm py-xs rounded-control ${packClass("Well", "frame")}`}>
                  <InputGlyph action={h().action} size="sm" />
                  <Text class="text-sm font-semibold text-fg truncate">{h().label}</Text>
                </View>
              )}
            </For>
          </View>
        </View>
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
