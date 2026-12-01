import { file, ref } from '@origingame/engine/author';
// Anime action RPG: dusk-violet frosted glass with true GPU 2-corner chamfered
// cuts (`corner-cut`) and top specular rim, an italic display face over a
// rounded text face, and a slanted coral-rose selection ribbon (Honkai: Star
// Rail, Genshin Impact, Persona 5). Full dual-scheme support: luminous
// dusk-violet glass in dark mode and sunlit lavender-pearl glass with vibrant
// coral-rose accents in light mode.
export default file.theme({
  "about": "Anime RPG: dusk-violet frosted glass with GPU chamfered cut corners and specular top rim, italic display face, slanted coral selection ribbon, luminous in both dark and light modes.",
  "color": { "source": "#f2c46d", "accent": "#ff5c8a", "neutral": "#3b2a5c", "variant": "vibrant", "scheme": "dark" },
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
      "Flourish.target": "corner-cut rounded-field bg-raised-pressed text-fg",
      "Flourish.aura": "corner-cut rounded-field bg-accent opacity-dim shadow-glow-lg shadow-accent animate-pulse",
      "Flourish.edge": "corner-cut rounded-field",
      "Flourish.pose.purchase": "animate-[beat_320ms]",
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "scheme-dark animate-[zoom_320ms_240ms]",
      "Celebrate.title": "scheme-dark font-display text-display-3xl phone:text-display-xl font-bold italic uppercase leading-flat text-gold-hi text-stroke-2 text-stroke-raised-lo text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "scheme-dark font-display text-display-4xl phone:text-display-3xl font-bold italic leading-flat text-gold-hi text-shadow-tag animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "size": { "ability": { "compact": 44, "comfortable": 64, "touch": 64, "pad": 64 }, "ultimate": { "compact": 60, "comfortable": 104, "touch": 104, "pad": 104 } },
      "colors": {
        "accent": { "light": "#b8184a", "dark": "#ff8aad" },
        "accent-fg": { "light": "#ffffff", "dark": "#16030c" },
        "accent-hi": { "light": "#c91e54", "dark": "#f5c462" },
        "accent-lo": { "light": "#9e123e", "dark": "#d99b2e" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#180e04" },
        "accent-ink": { "light": "#a8144a", "dark": "#ff99b8" },
        "gold": { "light": "#8c5200", "dark": "#f6ca6c" },
        "gold-fg": { "light": "#ffffff", "dark": "#1a1004" }
      }
    }
  }
});
