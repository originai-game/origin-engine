import { file, ref } from '@origingame/engine/author';
// Neon: cyberpunk luminous lines on frosted cyber glass. Coherent 45° chamfered
// corners (`corner-cut4`) across panels, dialogs, cards, inputs, AND buttons,
// wide technical capitals, glowing cyan/magenta linework in dark mode and deep
// electric teal/magenta ink on crisp ice-crystal glass in light mode.
export default file.theme({
  "about": "Neon: coherent 45° chamfered luminous cyan/magenta linework over dark cyber glass (and crisp electric ice glass in light mode), wide technical capitals, snappy motion.",
  "color": { "source": "#36f1ff", "accent": "#ff2bd6", "neutral": "#1a1830", "variant": "vibrant", "scheme": "dark" },
  "material": "glass", "shape": "cut4", "type": "techno", "motion": "snappy", "ornament": "none", "effects": "glow", "sound": "arcade", "icons": "glow",
  "frame": "line", "selection": "underline", "pattern": "grid", "heading": "glow", "layout": "arcade",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/neon/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/neon/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/neon/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/neon/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/neon/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/neon/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/neon/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/neon/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/neon/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/neon/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/neon/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/neon/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/neon/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/neon/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/neon/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/neon/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/neon/confetti.particles.ts'), "embers": ref('@styles/shared/fx/neon/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/neon/sparks.particles.ts'), "firework": ref('@styles/shared/fx/neon/firework.particles.ts')
    },
    "variants": {
      "Flourish.rays": "emitter-flourish-rays text-accent",
      "Flourish.column": "emitter-flourish-light-column text-accent",
      "Flourish.target": "corner-cut4 rounded-card bg-surface text-fg inset-ring-regular inset-ring-accent",
      "Flourish.aura": "corner-cut4 rounded-card bg-accent opacity-soft shadow-glow-lg shadow-accent animate-pulse",
      "Flourish.edge": "corner-cut4 rounded-card",
      "Flourish.pose.purchase": "animate-[beat_240ms]",
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "corner-cut4 rounded-card bg-surface px-6 py-2 inset-ring-regular inset-ring-accent animate-[zoom_280ms_260ms]",
      "Celebrate.title": "scheme-dark font-display text-display-3xl phone:text-display-xl font-black uppercase leading-flat text-accent text-shadow-glow animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "scheme-dark font-display text-display-4xl phone:text-display-3xl font-black leading-flat text-fg text-shadow-glow animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "colors": {
        "bg": { "light": "#e4f0fa", "dark": "#050712" },
        "bg-subtle": { "light": "#d7e7f6", "dark": "#0a0e1f" },
        "surface": { "light": "#f2f8fd", "dark": "#0d1226" },
        "surface-raised": { "light": "#ffffff", "dark": "#151c38" },
        "glass-hi": { "light": "#f8fcffe8", "dark": "#141b36cc" },
        "glass-lo": { "light": "#e6f2fadd", "dark": "#080c1dcc" },
        "plate-hi": { "light": "#fafdffeb", "dark": "#182142d4" },
        "plate-lo": { "light": "#eaf4fcde", "dark": "#0c1126cc" },
        "fg": { "light": "#0a1124", "dark": "#e8fbff" },
        "fg-muted": { "light": "#243854", "dark": "#9bc6d4" },
        "fg-subtle": { "light": "#3d5270", "dark": "#7aa8b8" },
        "accent": { "light": "#006980", "dark": "#36f1ff" },
        "accent-fg": { "light": "#ffffff", "dark": "#041118" },
        "accent-hi": { "light": "#007c96", "dark": "#2be8f7" },
        "accent-lo": { "light": "#005a6e", "dark": "#00b5cf" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#041118" },
        "accent-ink": { "light": "#92007a", "dark": "#52f4ff" },
        "hud-accent-ink": { "light": "#92007a", "dark": "#52f4ff" },
        "focus": { "light": "#b0008a", "dark": "#ff4de0" },
        "gold": { "light": "#7d4f00", "dark": "#ffe94a" },
        "gold-fg": { "light": "#ffffff", "dark": "#1a1400" }
      }
    }
  }
});
