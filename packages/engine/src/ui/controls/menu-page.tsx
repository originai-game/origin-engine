import {
  For,
  Portal,
  Scroll,
  Show,
  Text,
  View,
  apiEvent,
  createContext,
  createSignal,
  provide,
  t,
  untrack,
  useContext,
  useViewport,
  useWorld,
  type Accessor,
  type UiChild,
  type UiEvent,
  usePart,
  type PartLook,
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { KeyHints, type KeyHint } from "./key-hints";
import { StateFrames, useLit } from "./plate";
import { Tab, Tabs } from "./tabs";
import "./menu-page.en.strings.ts";

/** One section of a `MenuPage`: a name in its strip and the rows shown while it is chosen. */
export interface MenuSection {
  /** The section's key, as `section` and `onSectionChange` name it. */
  value: string;
  /** Its name in the strip, in the player's language. */
  label: string;
  /** A count or mark beside its name (unread mail, new items). */
  badge?: string | number | undefined;
  /** Shown, not chosen. */
  disabled?: boolean | undefined;
}

/** Props accepted by `MenuPage`. */
export interface MenuPageProps {
  /** The page's name, its heading (`t("menu.settings")`). */
  title: string;
  /** A short line over the heading: where the page belongs (`t("menu.paused")`, a shop's keeper). */
  kicker?: string | undefined;
  /**
   * Given, the page is an overlay over the scene: shown while true, in the
   * modal layer, holding the focus over a dimmed, blurred scene (a shop, an
   * inventory opened in play). Omitted, it is the content of a `Screen`,
   * which shows it, holds the focus and draws what is behind it.
   */
  open?: boolean | undefined;
  /** The player left: the back action (Escape, the pad's B) or a press on the footer's Back. Without it the page shows no Back. */
  onClose?: ((e: UiEvent) => void) | undefined;
  /** Its sections, as a strip under the heading that the tab actions (Q and E, the pad's bumpers) or a press step through; the focus stays in the rows, on the first of the section shown. */
  sections?: readonly MenuSection[] | undefined;
  /** The chosen section, when the game holds it. */
  section?: string | undefined;
  /** The section chosen first, when the page holds it (default: the first). */
  defaultSection?: string | undefined;
  /** The player chose a section. */
  onSectionChange?: ((value: string) => void) | undefined;
  /** At the heading's end: what the player has that the page spends (a `Currency`, a carry weight). */
  status?: UiChild | (() => UiChild) | undefined;
  /** The side column, in place of the focused row's description: an item's card, a preview. */
  aside?: UiChild | (() => UiChild) | undefined;
  /** Input hints in the footer, before Back (`{ action: "details", label: t("hint.compare") }`). */
  hints?: readonly KeyHint[] | undefined;
  /** Stable agent/probe identifier (`agentId`); its Back is `<id>-back`. Agents call `close` and `section`. */
  id?: string | undefined;
  /** The skin's part it is drawn with (default `page`): its class and frame are the page's ground, without margins, which the page has, less on a phone; its pieces are `veil` (behind a page opened over the scene), `kicker`, `title`, `note-title`, `note`, `back` and `back-label`. Its sections are the parts `page-tabs` and `page-tab`, its hints `page-hints`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the page. */
  class?: string | undefined;
  /** The rows: `SettingRow`, `MenuEntry`, `ItemRow`, `BindingList`. A function is given the chosen section, to show its rows: `{(section) => <Show when={section() === "audio"}>…</Show>}`. */
  children?: UiChild | ((section: Accessor<string>) => UiChild);
}

interface MenuPageCtx {
  /** A row took the focus or the pointer: the side column describes it, following what `row` answers (another language, another price). */
  describe: (row: () => { label: string; text: string | undefined }) => void;
}

const MenuPageContext = createContext<MenuPageCtx | null>(null);

const SettingRowContext = createContext(false);

/** True inside a `SettingRow`, which draws the control's name itself: a `Switch` or `Checkbox` there keeps its `label` for screen readers and probes and draws no text. */
export function inSettingRow(): boolean {
  return useContext(SettingRowContext);
}

/** The page a row is on, for a row that describes itself in the page's side column; null outside a `MenuPage`. */
export function useMenuPage(): MenuPageCtx | null {
  return useContext(MenuPageContext);
}

/**
 * A full-screen menu page: a heading, an optional strip of sections, a
 * column of rows, a side column that describes the focused row, and a footer
 * of input hints. It is the form of a settings screen, a shop, an inventory,
 * a journal: the whole screen, not a window over it, with no title bar or
 * close button. Back leaves it. The page and what stands in it (`page`, `row`,
 * `slider`, `switch`, `select`, `key`) look as the game's skin says. The
 * values of a settings screen, applied and kept, are `defineSettings`'.
 *
 * ```tsx
 * <Screen stack={screens} name="settings" scrim onBack={back}>
 *   <MenuPage title={t("menu.settings")} kicker={t("menu.paused")} onClose={back}
 *     sections={[{ value: "audio", label: t("settings.audio") }, { value: "controls", label: t("settings.controls") }]}>
 *     {(section) => (
 *       <>
 *         <Show when={section() === "audio"}>
 *           <SettingRow label={t("settings.music")} description={t("settings.music.about")}>
 *             <Slider label={t("settings.music")} value={music()} max={1} step={0.05} onValueChange={setMusic} />
 *           </SettingRow>
 *         </Show>
 *         <Show when={section() === "controls"}>
 *           <BindingList bindings={bindings()} onRebind={rebind} onReset={resetKeys} />
 *         </Show>
 *       </>
 *     )}
 *   </MenuPage>
 * </Screen>
 * ```
 *
 * Also known as: menu page, settings screen, options screen, shop screen, inventory screen, journal screen, full-screen menu, modal, window, popup, shop window, settings window
 */
export function MenuPage(props: MenuPageProps): UiChild {
  const look = usePart("page", () => props.part);
  const world = useWorld();
  const viewport = useViewport();
  const narrow = () => viewport().width < 900;
  // A phone held sideways has no height to spare: the description goes beside Back.
  const low = () => viewport().height < 550;
  const compact = () => narrow() || low();
  const internal = createSignal(untrack(() => props.section ?? props.defaultSection ?? props.sections?.[0]?.value ?? ""));
  const section = () => props.section ?? internal();
  const told = createSignal<{ row: Parameters<MenuPageCtx["describe"]>[0] } | null>(null);
  const note = () => {
    const row = told()?.row();
    return row?.text ? row : null;
  };
  const choose = (value: string) => {
    if (value === untrack(section)) return;
    told.set(null);
    if (props.section === undefined) internal.set(value);
    props.onSectionChange?.(value);
  };
  const overlay = () => props.open !== undefined;
  const close = (e: UiEvent) => props.onClose?.(e);
  const step = (by: number) => {
    const all = (props.sections ?? []).filter((s) => !s.disabled);
    if (all.length < 2) return;
    const at = all.findIndex((s) => s.value === untrack(section));
    choose(all[((at < 0 ? 0 : at) + by + all.length) % all.length]!.value);
  };
  const ctx: MenuPageCtx = {
    describe: (row) => told.set({ row }),
  };
  const onAgent = (e: UiEvent) => {
    if (e.key === "close") close(e ?? apiEvent(world, "close"));
    else if (e.key === "section" && e.value) choose(e.value);
  };

  const page = () => {
    // Read once per showing, so a slot's nodes are made when the page is.
    const rows = () => {
      const kids = props.children;
      return typeof kids === "function" && kids.length > 0 ? (kids as (s: Accessor<string>) => UiChild)(section) : (kids as UiChild);
    };
    const status = typeof props.status === "function" ? props.status() : props.status;
    const aside = typeof props.aside === "function" ? props.aside() : props.aside;
    const hasAside = aside !== undefined && aside !== null && aside !== false;
    const noteInFooter = () => narrow() && low() && !hasAside;
    return (
      <View
        modal={overlay() || undefined}
        focusGroup="wrap"
        focusMemory
        onAction={{ ...(props.onClose ? { back: close } : {}), tabPrev: () => step(-1), tabNext: () => step(1) }}
        role="group"
        frame={look().frame}
        feedback={look().feedback}
        label={props.title}
        agentId={props.id}
        agentActions="close section"
        onAgent={onAgent}
        sound={overlay() ? "open" : undefined}
        exitSound={overlay() ? "close" : undefined}
        class={`${overlay() ? `absolute inset-0 p-safe ${look().piece("veil")}` : "size-full"} flex-col pointer-events-auto ${look().class} ${props.class ?? ""}`}
      >
        <View class={`flex-1 min-h-0 flex-col ${compact() ? "px-4 py-3" : "px-14 pt-10 pb-5"}`}>
          <View class="flex-none flex-row items-end gap-x-6">
            <View class="flex-1 min-w-0 flex-col gap-y-2">
              <Show when={props.kicker && !compact()}>
                <Text class={`text-trim ${look().piece("kicker")}`}>{props.kicker}</Text>
              </Show>
              <Text role="heading" level={1} class={`text-trim ${compact() ? "text-xl" : "text-4xl"} ${look().piece("title")}`}>
                {props.title}
              </Text>
            </View>
            <View class="flex-none flex-row items-center gap-x-5">{status}</View>
          </View>
          <Show when={props.sections && props.sections.length > 0}>
            <Tabs
              label={props.title}
              part="page-tabs"
              tabPart="page-tab"
              bumpers
              value={section()}
              onValueChange={(value: string) => choose(value)}
              class="flex-none self-start mt-2 -ms-2"
            >
              <For each={props.sections} key={(s) => s.value}>
                {(s) => (
                  <Tab value={s().value} label={s().label} badge={s().badge} disabled={s().disabled} tabIndex={-1} class={compact() ? "px-2 py-2 text-xs" : "px-4 py-2.5"}>
                    {s().label}
                  </Tab>
                )}
              </For>
            </Tabs>
          </Show>
          <View class={`flex-1 min-h-0 ${narrow() ? "flex-col gap-y-2" : "flex-row gap-x-12"} ${compact() ? "pt-2" : "pt-7"}`}>
            {provide(MenuPageContext, ctx, () => (
              <Scroll autofocus={`rows:${section()}`} class={`flex-1 min-w-0 min-h-0 max-w-2xl`} contentClass={`flex-col pe-3 ${compact() ? "" : "gap-y-1"}`}>
                {rows()}
              </Scroll>
            ))}
            <View class={`${noteInFooter() ? "hidden" : narrow() ? "flex-none" : "flex-1 min-w-0 max-w-sm pt-2"} flex-col gap-y-3`}>
              <Show
                when={hasAside}
                fallback={
                  <Show when={!noteInFooter() && note()}>
                    <View class="flex-col gap-y-2.5">
                      <Show when={!narrow()}>
                        <Text class={look().piece("note-title")}>{note()?.label}</Text>
                      </Show>
                      <Text live="polite" class={look().piece("note")}>{note()?.text}</Text>
                    </View>
                  </Show>
                }
              >
                {aside}
              </Show>
            </View>
          </View>
          <View class={`flex-none flex-row items-center justify-end gap-x-5 min-h-9 ${low() ? "pt-2" : "pt-3"}`}>
            <Show when={noteInFooter() && note()}>
              <Text live="polite" class={`flex-1 min-w-0 ${look().piece("note")}`}>{note()?.text}</Text>
            </Show>
            <Show when={props.hints && props.hints.length > 0}>
              <KeyHints hints={props.hints!} part="page-hints" />
            </Show>
            <Show when={props.onClose}>
              <View
                role="button"
                tabIndex={-1}
                agentId={props.id === undefined ? undefined : `${props.id}-back`}
                label={t("control.menuPage.back")}
                onPress={close}
                class={`group/part flex-row items-center gap-x-1.5 min-h-8 px-2 -me-2 ${look().piece("back")}`}
              >
                <InputGlyph action="back" keyLabel="Esc" size="sm" />
                <Text class={look().piece("back-label")}>{t("control.menuPage.back")}</Text>
              </View>
            </Show>
          </View>
        </View>
      </View>
    );
  };

  return (
    <Show when={props.open !== false}>
      {() => (overlay() ? <Portal layer="modal">{page()}</Portal> : page())}
    </Show>
  );
}

/** Props accepted by `MenuGroup`. */
export interface MenuGroupProps {
  /** The group's name over its rows, in the player's language (`t("shop.seeds")`). */
  label: string;
  /** The skin's part it is drawn with (default `menu-group`): its pieces are `label` and `rule`. */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the group. */
  class?: string | undefined;
  /** The group's rows. */
  children?: UiChild;
}

/**
 * A named run of rows on a `MenuPage`: a small heading and a hairline over
 * them. It parts one list (a shop's wares from what the player sells, the
 * display settings from the sound) where sections would hide half of it.
 *
 * Also known as: menu group, settings group, list heading, section header, category header, subheading
 */
export function MenuGroup(props: MenuGroupProps): UiChild {
  const look = usePart("menu-group", () => props.part);
  return (
    <View role="group" label={props.label} class={`flex-none flex-col gap-y-1 pt-3 first:pt-0 ${props.class ?? ""}`}>
      <View class="flex-row items-center gap-x-3 ps-5 pb-1.5">
        <Text role="heading" level={2} class={`flex-none text-trim ${look().piece("label")}`}>{props.label}</Text>
        <View class={`flex-1 ${look().piece("rule")}`} />
      </View>
      {props.children}
    </View>
  );
}

/** @internal Shared focus treatment for settings and bindings, behind the row's content. */
export function RowFocus(props: { look: PartLook }): UiChild {
  return (
    <>
      <View class={`absolute inset-0 pointer-events-none ${props.look.piece("light")}`} />
      <View class={`absolute start-1 pointer-events-none ${props.look.piece("mark")}`} />
    </>
  );
}

/** Props accepted by `SettingRow`. */
export interface SettingRowProps {
  /** What the row sets, in the player's language (`t("settings.music")`). */
  label: string;
  /** What it does, shown in the page's side column while the row has the focus or the pointer; under the label outside a `MenuPage`. */
  description?: string | undefined;
  /** A fact at the row's end, for a row with no control (a version, a save's date). */
  value?: string | undefined;
  /** Stable agent/probe identifier (`agentId`) of the row; the control inside keeps its own. */
  id?: string | undefined;
  /** The skin's part it is drawn with (default `row`), which bindings share: its class and frame are the row, `data-lit` with the pointer or the focus in it, with a frame for each state; its pieces are `label`, `line`, `value`, `light` and `mark` (both while the focus is in it, `group-focus-within/part:`). */
  part?: string | undefined;
  /** Additional Tailwind utility classes applied to the row. */
  class?: string | undefined;
  /** Additional Tailwind classes for the control's slot at the row's end (its width is `w-72`). */
  controlClass?: string | undefined;
  /** The row's control: a `Slider`, `Switch`, `Select`, `KeybindCapture`, `TextField`. */
  children?: UiChild;
}

/**
 * One row of a settings list: its name at the start, its control at the end,
 * lit while the focus is in it. On a `MenuPage` its
 * description shows in the side column while it has the focus or the pointer;
 * on a phone under the rows, and held sideways beside Back.
 *
 * ```tsx
 * <SettingRow label={t("settings.reducedMotion")} description={t("settings.reducedMotion.about")}>
 *   <Switch id="reduced-motion" label={t("settings.reducedMotion")} checked={calm()} onCheckedChange={setCalm} />
 * </SettingRow>
 * ```
 *
 * Also known as: setting row, option row, settings item, options entry, form row, labelled control
 */
export function SettingRow(props: SettingRowProps): UiChild {
  const look = usePart("row", () => props.part);
  const page = useMenuPage();
  const viewport = useViewport();
  // On a phone held upright the control goes under a name it leaves no room for, and the row grows to hold both.
  const upright = () => viewport().width < 600;
  const tell = () => page?.describe(() => ({ label: props.label, text: props.description }));
  const states = useLit({ onFocus: tell, onPointerEnter: tell });
  return (
    <View
      role="group"
      frame={look().frame}
      feedback={look().feedback}
      label={props.label}
      description={props.description}
      agentId={props.id}
      focusCursor
      {...states.handlers}
      data-lit={states.lit() || undefined}
      class={`group/part relative flex-none flex-row items-center gap-x-3 ps-5 pe-2 ${viewport().height < 550 ? "min-h-10" : "min-h-12 py-1"} ${look().class} ${upright() ? "flex-wrap gap-y-1 h-auto" : ""} ${props.class ?? ""}`}
    >
      <StateFrames look={look()} />
      <RowFocus look={look()} />
      <View class={`${upright() ? "flex-auto" : "flex-1"} min-w-0 flex-col gap-y-1`}>
        <Text class={`text-trim ${look().piece("label")}`}>{props.label}</Text>
        <Show when={page === null && props.description}>
          <Text class={look().piece("line")}>{props.description}</Text>
        </Show>
      </View>
      <View class={`${upright() ? "grow shrink basis-40 min-w-0" : "flex-none w-72 max-w-[60%]"} flex-row items-center justify-end ${props.controlClass ?? ""}`}>
        <Show when={props.value !== undefined}>
          <Text class={`text-trim ${look().piece("value")}`}>{props.value}</Text>
        </Show>
        {provide(SettingRowContext, true, () => props.children)}
      </View>
    </View>
  );
}
