import { defineResource, defineSystem, f64, og, type World } from "@origingame/engine";
import { Investigation, STUDY_CONSTANTS, StudyRequest } from "./state.ts";

/** The study's languages, in the order the language key cycles them. */
export const STUDY_LOCALES = ["en", "zh-CN", "ar"] as const;

/** The charter's insured value, in pounds: the case header writes it in the player's locale. */
const CHARTER_VALUE = 1_250_000;

/** When the case was opened, by the host's clock (og.platform.now). */
export const CaseClock = defineResource("CaseClock", {
  openedMs: f64(0),
});

/** Loads the study's string tables, starts in English and notes when the case was opened. */
export function startLocale(world: World): void {
  for (const locale of STUDY_LOCALES) {
    const loaded = og.i18n.load(world, `base/strings/game.${locale}`);
    if (!loaded.ok) throw new Error(loaded.reason);
  }
  og.i18n.setLocale(world, "en");
  const clock = world.resource(CaseClock);
  if (clock.ok) clock.value.openedMs = og.platform.now(world);
}

/** Asks the UI's language change through the recorded input path. */
export function requestLocale(world: World, locale: string): void {
  og.input.intent(world, StudyRequest, { action: "locale", value: locale });
}

/** The case header in the active locale: when it opened, how long it has run, the charter's worth. */
export function readCaseHeader(world: World) {
  const clock = world.resource(CaseClock);
  const opened = clock.ok ? clock.value.openedMs : 0;
  const inv = world.resource(Investigation);
  const clues = inv.ok ? inv.value.clueCount : 0;
  return {
    opened: og.i18n.t(world, "study.case.opened", {
      date: og.i18n.formatDate(world, opened, { style: "medium" }),
      time: og.i18n.formatTime(world, opened, { style: "short" }),
    }),
    elapsed: og.i18n.t(world, "study.case.elapsed", { duration: og.i18n.formatDuration(world, world.tick / 60) }),
    charter: og.i18n.t(world, "study.case.charter", {
      amount: og.i18n.formatCurrency(world, CHARTER_VALUE, "GBP"),
      compact: og.i18n.formatCompact(world, CHARTER_VALUE),
    }),
    clues: og.i18n.t(world, "study.clues.count", { count: clues, total: STUDY_CONSTANTS.totalClues }),
    trust: og.i18n.formatNumber(world, inv.ok ? inv.value.rapport : 0, { decimals: 0 }),
  };
}

/** Switches the locale on the UI's request or the language key, cycling en, zh-CN, ar. */
export const LocaleSwitch = defineSystem("LocaleSwitch", { reads: [StudyRequest] }, (_q, _t, world) => {
  let next: string | null = null;
  for (const req of world.events(StudyRequest)) if (req.action === "locale") next = req.value;
  if (next === null && og.input.isActionJustPressed(world, "locale_cycle")) {
    const cur = og.i18n.locale(world).active;
    const i = STUDY_LOCALES.indexOf(cur as (typeof STUDY_LOCALES)[number]);
    next = STUDY_LOCALES[(i + 1) % STUDY_LOCALES.length]!;
  }
  if (next === null) return;
  const info = og.i18n.setLocale(world, next);
  og.assert.always(info.active === next, "every study locale has its own table", { asked: next, active: info.active });
  og.assert.each(info.active, og.i18n.has(world, "study.title"), "each locale titles the study");
  if (info.direction === "rtl") og.assert.reachable("the study reads right to left", { locale: info.active });
});

/** Locale facts for tests. */
export function localeFacts(world: World) {
  const info = og.i18n.locale(world);
  const header = readCaseHeader(world);
  return {
    locale: info.active,
    direction: info.direction,
    localesLoaded: info.locales.length,
    fonts: info.fonts.length,
    cluesLabel: header.clues,
    charter: header.charter,
    opened: header.opened,
  };
}
