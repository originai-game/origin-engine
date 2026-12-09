// The farm's languages: English and Simplified Chinese, each a cooked
// string table (content/strings/) loaded through og.i18n.load, which
// negotiates the locale; Chinese draws in the engine's own pack. `lang`
// switches, and the choice is kept in the platform's settings
// (src/platform.ts reads it back at launch).
import { og, type World } from "@origingame/engine";
import { must, type Command } from "./state.ts";

const LOCALES = ["en", "zh-CN"] as const;

export function startLocale(world: World): void {
  for (const locale of LOCALES) {
    const loaded = og.i18n.load(world, `base/strings/game.${locale}`);
    if (!loaded.ok) throw new Error(loaded.reason);
  }
  og.i18n.setLocale(world, "en");
}

export const localeCommands: Record<string, Command> = {
  lang: {
    usage: "<en|zh-CN>",
    doc: "Speak another language, kept in the platform's settings (og.platform.saveSettings).",
    run: (world, [locale = "en"]) => {
      og.i18n.setLocale(world, locale);
      must(og.platform.saveSettings(world, { locale }));
    },
  },
};
