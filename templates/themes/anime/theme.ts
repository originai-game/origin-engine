import { file, ref } from '@origingame/engine/author';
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
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/anime/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/anime/reward.ui-material.ts') },
    "emitters": {
      "confetti": ref('@styles/shared/fx/anime/confetti.particles.ts'), "embers": ref('@styles/shared/fx/anime/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/anime/sparks.particles.ts'), "firework": ref('@styles/shared/fx/anime/firework.particles.ts')
    },
    "variants": {
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "scheme-dark animate-[zoom_320ms_240ms]",
      "Celebrate.title": "scheme-dark font-display text-display-3xl compact:text-display-xl font-bold italic uppercase leading-flat text-gold-hi text-stroke-2 text-stroke-raised-lo text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "scheme-dark font-display text-display-4xl compact:text-display-3xl font-bold italic leading-flat text-gold-hi text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Ability.box": "size-16 compact:size-11", "Ability.box.ultimate": "size-26 compact:size-15",
      "Button.plate.primary": "text-accent-fg bg-linear-to-b from-sheen to-transparent to-48% bg-accent inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-accent active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-accent aria-busy:opacity-100"
    },
    "theme": { "colors": { "stage-hi": "#4a2a6e", "stage-mid": "#22163f", "stage-lo": "#0d0a1c", "stage-glow": "#ff8fab", "accent-fg": { "light": "#ffffff", "dark": "#000000" } } }
  }
});
