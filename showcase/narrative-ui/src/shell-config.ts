export const shellConfig = {
  name: "The Archivist's Study",
  platform: "desktop",
  input: "keyboard-mouse",
  lang: ["en", "ar", "zh-CN"] as const,
  genre: "adventure",
  languageNames: {
    en: "English",
    ar: "العربية",
    "zh-CN": "简体中文",
  } as Record<string, string>,
};
