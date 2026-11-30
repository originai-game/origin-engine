import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Neon: luminous lines on black. Chamfered frames drawn only as glowing
// cyan lines over dark glass (Octahedron), wide technical capitals, the
// current choice lit magenta with a yellow chevron (Thumper, RUINER).
export default file.theme({
  "about": "Neon: glowing cyan line frames over dark glass, wide technical capitals, a magenta underline and a yellow chevron for the current choice, snappy motion (Thumper, Octahedron, RUINER).",
  "color": { "source": "#36f1ff", "accent": "#ff2bd6", "neutral": "#1a1830", "variant": "vibrant", "scheme": "dark" },
  "material": "glass", "shape": "cut4", "type": "techno", "motion": "snappy", "ornament": "none", "effects": "glow", "sound": "arcade", "icons": "glow",
  "frame": "line", "selection": "underline", "pattern": "grid", "heading": "glow", "layout": "arcade",
  "params": {
    "lit": "text-shadow-neon", "row-art": "nine-row-on", "lit-hot": "text-shadow-neon-hot", "switch-art": "nine-track", "switch-fill": "nine-button-primary",
    "dialog-title": "font-display font-bold text-xl leading-tight uppercase tracking-label text-part-magenta text-shadow-neon-hot"
  },
  "pack": {
    "images": { ...images, "celebrate-crest": { "src": ref('@styles/shared/fx/neon/reward-crest.svg'), "slice": 0 } },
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
      "Flourish.rays": "emitter-flourish-rays text-part-cyan",
      "Flourish.column": "emitter-flourish-light-column text-part-cyan",
      "Flourish.target": "scheme-dark rounded-none bg-part-on text-part-fg",
      "Flourish.aura": "rounded-none bg-part-magenta opacity-soft shadow-glow-lg shadow-part-magenta animate-pulse",
      "Flourish.edge": "rounded-none",
      "Flourish.pose.purchase": "animate-[beat_240ms]",
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "nine-plate px-6 py-2 animate-[zoom_280ms_260ms]",
      "Celebrate.title": "bg-part-on font-display text-display-3xl compact:text-display-xl font-bold uppercase leading-flat text-part-magenta text-stroke-1 text-stroke-part-on text-shadow-neon-hot animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl compact:text-display-3xl font-bold leading-flat text-part-fg text-shadow-neon animate-[fade-out_100ms_1300ms]",
      "Plate.frame": "nine-plate scheme-dark px-4 py-3 text-part-fg"
    },
    "theme": {
      "colors": {
        "stage-hi": "#2a0b3d", "stage-lo": "#04040a", "stage-glow": "#ff2bd6",
        "fg": { "light": "#0b0a18", "dark": "#e8fbff" }, "fg-muted": { "light": "#2f3c52", "dark": "#9fc7d0" }, "fg-subtle": { "light": "#56627a", "dark": "#7fa9b3" },
        "part-fg": "#e8fbff", "part-on": "#04040a", "part-gold": "#ffe94a", "part-cyan": "#36f1ff", "part-magenta": "#ff2bd6",
        "accent": "#36f1ff", "accent-fg": "#04040a", "track": "#0c6f7a"
      },
      "textShadow": { "wordmark": "0 0 6px #36f1ff, 0 0 18px #36f1ff, 0 0 36px #ff2bd6", "neon": "0 0 8px #36f1ffcc", "neon-hot": "0 0 10px #ff2bd6" }
    }
  }
});
