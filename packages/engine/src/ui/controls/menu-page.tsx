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
} from "@origingame/engine/ui";
import { InputGlyph } from "./input-glyph";
import { KeyHints, type KeyHint } from "./key-hints";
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
  /** Additional Tailwind utility classes applied to the page. */
  class?: string | undefined;
  /** Classes for the heading, in place of its look (`text-4xl font-semibold tracking-wide text-fg-strong`). */
  titleClass?: string | undefined;
  /** Additional Tailwind classes for the column the rows are in (its width is `max-w-2xl`). */
  bodyClass?: string | undefined;
  /** The rows: `SettingRow`, `MenuEntry`, `ItemRow`, `BindingList`. A function is given the chosen section, to show its rows: `{(section) => <Show when={section() === "audio"}>…</Show>}`. */
  children?: UiChild | ((section: Accessor<string>) => UiChild);
}

interface MenuPageCtx {
  /** A row took the focus or the pointer: the side column describes it. */
  describe: (label: string, text: string | undefined) => void;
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
 * close button. Back leaves it.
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
  const world = useWorld();
  const viewport = useViewport();
  const narrow = () => viewport().width < 900;
  const compact = () => narrow() || viewport().height < 550;
  const internal = createSignal(untrack(() => props.section ?? props.defaultSection ?? props.sections?.[0]?.value ?? ""));
  const section = () => props.section ?? internal();
  const note = createSignal<{ label: string; text: string } | null>(null);
  const choose = (value: string) => {
    if (value === untrack(section)) return;
    note.set(null);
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
    describe: (label, text) => {
      const next = text ? { label, text } : null;
      const now = untrack(note);
      if (now?.label !== next?.label || now?.text !== next?.text) note.set(next);
    },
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
    return (
      <View
        modal={overlay() || undefined}
        focusGroup="wrap"
        focusMemory
        onAction={{ ...(props.onClose ? { back: close } : {}), tabPrev: () => step(-1), tabNext: () => step(1) }}
        role="group"
        label={props.title}
        agentId={props.id}
        agentActions="close section"
        onAgent={onAgent}
        sound={overlay() ? "open" : undefined}
        exitSound={overlay() ? "close" : undefined}
        class={`${overlay() ? "absolute inset-0 p-safe bg-shade/80 backdrop-blur-md transition-opacity duration-150 ease-out starting:opacity-0 exit:opacity-0" : "size-full"} flex-col pointer-events-auto text-fg ${props.class ?? ""}`}
      >
        <View class={`flex-1 min-h-0 flex-col ${compact() ? "px-4 py-3" : "px-14 pt-10 pb-5"}`}>
          <View class="flex-none flex-row items-end gap-x-6">
            <View class="flex-1 min-w-0 flex-col gap-y-2">
              <Show when={props.kicker && !compact()}>
                <Text class="text-xs font-semibold tracking-[0.28em] uppercase text-accent-ink text-trim">{props.kicker}</Text>
              </Show>
              <Text role="heading" level={1} class={`text-trim ${props.titleClass ?? `font-title font-semibold tracking-wide text-fg-strong ${compact() ? "text-xl" : "text-4xl"}`}`}>
                {props.title}
              </Text>
            </View>
            <View class="flex-none flex-row items-center gap-x-5">{status}</View>
          </View>
          <Show when={props.sections && props.sections.length > 0}>
            <Tabs
              label={props.title}
              variant="underline"
              tabClass="selected:bg-transparent selected:text-accent-ink uppercase tracking-wider"
              bumpers
              value={section()}
              onValueChange={(value: string) => choose(value)}
              class="flex-none self-start mt-2 -ms-2 border-b-0"
            >
              <For each={props.sections} key={(s) => s.value}>
                {(s) => (
                  <Tab value={s().value} label={s().label} badge={s().badge} disabled={s().disabled} tabIndex={-1} class={compact() ? "px-2 py-2 text-xs" : "px-4 py-2.5 text-base"}>
                    {s().label}
                  </Tab>
                )}
              </For>
            </Tabs>
          </Show>
          <View class={`flex-1 min-h-0 ${narrow() ? "flex-col gap-y-2" : "flex-row gap-x-12"} ${compact() ? "pt-2" : "pt-7"}`}>
            {provide(MenuPageContext, ctx, () => (
              <Scroll autofocus={`rows:${section()}`} class={`flex-1 min-w-0 min-h-0 max-w-2xl ${props.bodyClass ?? ""}`} contentClass={`flex-col pe-3 ${compact() ? "" : "gap-y-1"}`}>
                {rows()}
              </Scroll>
            ))}
            <View class={`${narrow() ? "flex-none" : "flex-1 min-w-0 max-w-sm pt-2"} flex-col gap-y-3`}>
              <Show
                when={hasAside}
                fallback={
                  <Show when={note()}>
                    <View class="flex-col gap-y-2.5">
                      <Show when={!narrow()}>
                        <Text class="text-sm font-semibold tracking-widest uppercase text-accent-ink">{note()?.label}</Text>
                      </Show>
                      <Text live="polite" class="text-sm leading-relaxed text-fg-muted">{note()?.text}</Text>
                    </View>
                  </Show>
                }
              >
                {aside}
              </Show>
            </View>
          </View>
          <View class="flex-none flex-row items-center justify-end gap-x-5 pt-3 min-h-9">
            <Show when={props.hints && props.hints.length > 0}>
              <KeyHints hints={props.hints!} labelClass="font-medium text-fg-muted" />
            </Show>
            <Show when={props.onClose}>
              <View
                role="button"
                tabIndex={-1}
                agentId={props.id === undefined ? undefined : `${props.id}-back`}
                label={t("control.menuPage.back")}
                onPress={close}
                class="group/back flex-row items-center gap-x-1.5 min-h-8 px-2 -me-2 rounded-control hover:bg-tint/10 active:bg-tint/15 transition duration-100"
              >
                <InputGlyph action="back" keyLabel="Esc" size="sm" />
                <Text class="text-xs font-medium text-fg-muted group-hover/back:text-fg-strong">{t("control.menuPage.back")}</Text>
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
  return (
    <View role="group" label={props.label} class={`flex-none flex-col gap-y-1 pt-3 first:pt-0 ${props.class ?? ""}`}>
      <View class="flex-row items-center gap-x-3 ps-5 pb-1.5">
        <Text role="heading" level={2} class="flex-none text-xs font-semibold tracking-[0.22em] uppercase text-trim text-fg-subtle">{props.label}</Text>
        <View class="flex-1 h-px bg-gradient-to-r rtl:bg-gradient-to-l from-tint/20 to-tint/0" />
      </View>
      {props.children}
    </View>
  );
}

/** Shared focus treatment for settings and bindings, behind the row's content. */
export function RowFocus(): UiChild {
  return (
    <>
      <View class="absolute inset-0 bg-gradient-to-r rtl:bg-gradient-to-l from-accent/20 to-transparent opacity-0 group-hover/row:opacity-50 group-focus-within/row:opacity-100 pointer-events-none transition duration-100" />
      <View class="absolute start-1 size-2 rotate-45 bg-accent opacity-0 group-focus-within/row:opacity-100 pointer-events-none" />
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
  /** Additional Tailwind utility classes applied to the row. */
  class?: string | undefined;
  /** Classes for the label, in place of its look (`text-base font-medium tracking-wide`). */
  labelClass?: string | undefined;
  /** Additional Tailwind classes for the control's slot at the row's end (its width is `w-72`). */
  controlClass?: string | undefined;
  /** The row's control: a `Slider`, `Switch`, `Select`, `KeybindCapture`, `TextField`. */
  children?: UiChild;
}

/**
 * One row of a settings list: its name at the start, its control at the end,
 * lit with an accent bar while the focus is in it. On a `MenuPage` its
 * description shows in the side column while it has the focus or the pointer.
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
  const page = useMenuPage();
  const viewport = useViewport();
  const tell = () => page?.describe(props.label, props.description);
  return (
    <View
      role="group"
      label={props.label}
      description={props.description}
      agentId={props.id}
      focusCursor
      onFocus={tell}
      onPointerEnter={tell}
      class={`group/row relative flex-none flex-row items-center gap-x-3 ps-5 pe-2 ${viewport().height < 550 ? "min-h-10" : "min-h-12 py-1"} ${props.class ?? ""}`}
    >
      <RowFocus />
      <View class="flex-1 min-w-0 flex-col gap-y-1">
        <Text class={`text-trim text-fg-soft group-focus-within/row:text-fg-strong ${props.labelClass ?? "text-base font-medium tracking-wide"}`}>{props.label}</Text>
        <Show when={page === null && props.description}>
          <Text class="text-xs leading-snug text-fg-subtle">{props.description}</Text>
        </Show>
      </View>
      <View class={`flex-none w-72 max-w-[60%] flex-row items-center justify-end ${props.controlClass ?? ""}`}>
        <Show when={props.value !== undefined}>
          <Text class="text-base font-mono text-fg-muted text-trim">{props.value}</Text>
        </Show>
        {provide(SettingRowContext, true, () => props.children)}
      </View>
    </View>
  );
}
