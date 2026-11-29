import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Neon: luminous lines on black. Chamfered frames drawn only as glowing
// cyan lines over dark glass (Octahedron), wide technical capitals, the
// current choice lit magenta with a yellow chevron (Thumper, RUINER).
export default file.theme({
  "about": "Neon: glowing cyan line frames over dark glass, wide technical capitals, a magenta underline and a yellow chevron for the current choice, snappy motion (Thumper, Octahedron, RUINER).",
  "color": { "source": "#36f1ff", "accent": "#ff2bd6", "neutral": "#1a1830", "variant": "vibrant", "scheme": "dark" },
  "material": "glass", "shape": "cut4", "type": "techno", "motion": "snappy", "ornament": "none", "effects": "glow", "sound": "arcade", "icons": "glow",
  "frame": "line", "selection": "underline", "pattern": "grid", "heading": "glow",
  "params": {
    "lit": "text-shadow-neon", "lit-hot": "text-shadow-neon-hot", "switch-art": "nine-track checked:nine-button-primary",
    "dialog-title": "font-display font-bold text-xl leading-tight uppercase tracking-label text-part-magenta text-shadow-neon-hot"
  },
  "pack": {
    "images": { ...images, "celebrate-crest": { "src": ref('@styles/shared/fx/neon/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/neon/reward.ui-material.ts') },
    "emitters": {
      "confetti": ref('@styles/shared/fx/neon/confetti.particles.ts'), "embers": ref('@styles/shared/fx/neon/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/neon/sparks.particles.ts'), "firework": ref('@styles/shared/fx/neon/firework.particles.ts')
    },
    "variants": {
      "Celebrate.badge": "animate-[zoom_360ms]",
      "Celebrate.heading": "animate-[zoom_280ms_260ms]",
      "Celebrate.title": "font-display text-display-3xl compact:text-display-xl font-bold uppercase leading-flat text-part-magenta text-stroke-1 text-stroke-part-on text-shadow-neon-hot animate-[fade-out_100ms_1300ms]",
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
