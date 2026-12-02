import { file, ref } from '@origingame/engine/author';
// Anime action RPG, dark-gold sanctum: indigo-ink velvet glass with true GPU
// 2-corner chamfered cuts (`corner-cut`), a flowing champagne-bronze gradient
// hairline, GPU filigree studs (`surface-filigree`), a warm gold-white metal
// wordmark and a slanted gold selection ribbon (Honkai: Star Rail, Hades II,
// Wuthering Waves). Dark: indigo velvet glass with gold light; light: warm
// ivory porcelain glass with burnished bronze. Danger is vermilion, never pink.
export default file.theme({
  "about": "Anime RPG, dark-gold sanctum: indigo-ink velvet glass with GPU chamfered cuts, champagne-bronze gradient hairlines and filigree studs, a gold-white metal wordmark and a slanted gold ribbon; warm ivory porcelain with burnished bronze in light mode.",
  "color": { "source": "#e5be6a", "accent": "#d8a84e", "neutral": "#1b1c28", "danger": "#d9364a", "variant": "tonal", "scheme": "dark" },
  "material": "glass", "shape": "cut", "type": "anime", "motion": "standard", "ornament": { "panel": "filigree", "plate": "filigree" }, "effects": "glow", "sound": "glass", "icons": "glow", "density": "comfortable",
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
      "Flourish.aura": "corner-cut rounded-field bg-gold opacity-dim shadow-glow-lg shadow-gold animate-pulse",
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
        "bg": { "light": "#f1ede3", "dark": "#0b0c13" },
        "bg-subtle": { "light": "#e9e3d5", "dark": "#10111a" },
        "surface": { "light": "#f8f5ed", "dark": "#151723" },
        "surface-raised": { "light": "#fffdf8", "dark": "#1d1f2e" },
        "layer-1": { "light": "#f8f5ed", "dark": "#151723" },
        "layer-2": { "light": "#f1ece0", "dark": "#1a1c2a" },
        "layer-3": { "light": "#e8e1d1", "dark": "#212436" },
        "layer-4": { "light": "#ddd4c0", "dark": "#292c41" },
        "glass-hi": { "light": "#fffdf7e0", "dark": "#1d1f30cf" },
        "glass-lo": { "light": "#f4efe3d8", "dark": "#0f101ac7" },
        "plate-hi": { "light": "#fffdf8e8", "dark": "#22253ad6" },
        "plate-lo": { "light": "#f2ecdfde", "dark": "#121320cc" },
        "fg": { "light": "#1d1914", "dark": "#f7f1e5" },
        "fg-muted": { "light": "#463e32", "dark": "#cdc4b0" },
        "fg-subtle": { "light": "#5b5244", "dark": "#a39b89" },
        "border": { "light": "#d8cdb6", "dark": "#353244" },
        "border-muted": { "light": "#e6ddca", "dark": "#272636" },
        "border-strong": { "light": "#ae9d7c", "dark": "#5c5240" },
        "raised-hi": { "light": "#fffdf8", "dark": "#2a2c42" },
        "raised-lo": { "light": "#f2ecdf", "dark": "#1e2031" },
        "raised-hover-hi": { "light": "#ffffff", "dark": "#33364f" },
        "raised-hover-lo": { "light": "#f7f2e7", "dark": "#272a3f" },
        "raised-pressed": { "light": "#e6dece", "dark": "#171826" },
        "tile": { "light": "#eee7d8", "dark": "#161826" },
        "tile-pressed": { "light": "#e2dac8", "dark": "#10111b" },
        "track": { "light": "#ddd2bc", "dark": "#272838" },
        "well": { "light": "#ebe4d5f5", "dark": "#0a0b12e6" },
        "accent": { "light": "#684605", "dark": "#e8c274" },
        "accent-fg": { "light": "#ffffff", "dark": "#1a1206" },
        "accent-hi": { "light": "#8a5d0e", "dark": "#f4d58d" },
        "accent-lo": { "light": "#6b4608", "dark": "#c9963b" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#151007" },
        "accent-ink": { "light": "#684605", "dark": "#f0cf85" },
        "accent-surface": { "light": "#8a5d0e1f", "dark": "#e8c2742e" },
        "focus": { "light": "#8a5d0e", "dark": "#f4d58d" },
        "gold": { "light": "#684605", "dark": "#f0c86a" },
        "gold-hi": { "light": "#a87a1e", "dark": "#fbe6b0" },
        "gold-fg": { "light": "#ffffff", "dark": "#1a1206" },
        "gold-surface": { "light": "#8a5d0e1c", "dark": "#f0c86a29" },
        "danger": { "light": "#a51d33", "dark": "#ff8a96" },
        "danger-hi": { "light": "#c42a40", "dark": "#d9364a" },
        "danger-lo": { "light": "#a01d32", "dark": "#ad2238" },
        "danger-fill-fg": { "light": "#ffffff", "dark": "#ffffff" },
        "silver": { "light": "#4a5470", "dark": "#c8d2ec" },
        "hud-accent": { "light": "#c9963b", "dark": "#f0c86a" },
        "hud-accent-hi": { "light": "#fbe6b0", "dark": "#fff3d6" }
      }
    }
  }
});
