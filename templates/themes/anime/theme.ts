import { file } from '@origingame/engine/author';
// Anime action RPG: dusk-violet glass with cut corners, an angled display
// face over a soft rounded text face, and the current choice on a slanted
// ribbon with a coral leading edge (Honkai: Star Rail, Genshin Impact,
// Persona 5's slant in a quieter key). Its frames are the material's own
// glass, so it picks no frame.
export default file.theme({
  "about": "Anime RPG: dusk-violet glass with cut corners and a lit top edge, an angled display face over a rounded text face, the current choice on a slanted ribbon with a coral edge, standard motion (Honkai: Star Rail, Genshin Impact).",
  "color": { "source": "#f2c46d", "accent": "#ff6f91", "neutral": "#3b2a5c", "variant": "tonal", "scheme": "dark" },
  "material": "glass", "shape": "cut", "type": "anime", "motion": "standard", "ornament": { "panel": "hairline" }, "effects": "glow", "sound": "glass", "icons": "glow", "density": "comfortable",
  "selection": "ribbon", "pattern": "speed-lines", "heading": "slant",
  "pack": {
    "variants": {
      "Ability.box": "size-16 compact:size-11", "Ability.box.ultimate": "size-26 compact:size-15",
      "Button.plate.primary": "text-accent-fg bg-linear-to-b from-sheen to-transparent to-48% bg-accent inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-accent active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-accent aria-busy:opacity-100"
    },
    "theme": { "colors": { "stage-hi": "#4a2a6e", "stage-mid": "#22163f", "stage-lo": "#0d0a1c", "stage-glow": "#ff8fab", "accent-fg": { "light": "#ffffff", "dark": "#000000" } } }
  }
});
