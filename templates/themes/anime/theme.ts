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
  "selection": "ribbon", "pattern": "speed-lines", "heading": "slant", "layout": "rail",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/anime/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/anime/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/anime/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/anime/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/anime/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/anime/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/anime/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/anime/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/anime/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/anime/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/anime/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/anime/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/anime/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/anime/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/anime/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/anime/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/anime/confetti.particles.ts'), "embers": ref('@styles/shared/fx/anime/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/anime/sparks.particles.ts'), "firework": ref('@styles/shared/fx/anime/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "rounded-field bg-raised-pressed text-fg",
      "Flourish.aura": "rounded-field bg-accent opacity-dim shadow-glow-lg shadow-accent animate-pulse",
      "Flourish.edge": "rounded-field",
      "Flourish.pose.purchase": "animate-[beat_320ms]",
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "scheme-dark animate-[zoom_320ms_240ms]",
      "Celebrate.title": "scheme-dark font-display text-display-3xl phone:text-display-xl font-bold italic uppercase leading-flat text-gold-hi text-stroke-2 text-stroke-raised-lo text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "scheme-dark font-display text-display-4xl phone:text-display-3xl font-bold italic leading-flat text-gold-hi text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Button.plate.primary": "text-accent-fg bg-linear-to-b from-sheen to-transparent to-48% bg-accent inset-shadow-none inset-ring-0 hover:bg-linear-to-b hover:from-sheen hover:to-lit hover:to-60% hover:bg-accent active:bg-linear-to-b active:from-shade active:to-transparent active:to-60% active:bg-accent aria-pressed:bg-linear-to-b aria-pressed:from-shade aria-pressed:to-transparent aria-pressed:to-60% aria-pressed:bg-accent selected:bg-linear-to-b selected:from-shade selected:to-transparent selected:to-60% selected:bg-accent aria-busy:opacity-100"
    },
    "theme": {
      "size": { "ability": { "compact": 44, "comfortable": 64, "touch": 64, "pad": 64 }, "ultimate": { "compact": 60, "comfortable": 104, "touch": 104, "pad": 104 } },
      "colors": { "stage-hi": "#4a2a6e", "stage-mid": "#22163f", "stage-lo": "#0d0a1c", "stage-glow": "#ff8fab", "accent": { "light": "#4c2600", "dark": "#f2c46d" }, "accent-fg": { "light": "#ffffff", "dark": "#000000" } }
    }
  }
});
