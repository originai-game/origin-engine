import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Candy: toy plastic. Fat white pills with a deep lavender lip and a soft
// shadow, a pink primary, a yellow pill under a white rim for the current
// choice, fat rounded lettering (Fall Guys, Astro's Playroom). Light scheme:
// the white plastic is the ground, in deep navy.
export default file.theme({
  "about": "Candy: glossy toy plastic pills with a deep lip and a soft shadow, a pink primary, a yellow pill under a white rim for the current choice, fat rounded lettering, bouncy motion (Fall Guys, Astro's Playroom).",
  "color": { "source": "#e0185f", "accent": "#ffd23a", "neutral": "#5b3fb0", "variant": "vibrant", "scheme": "light" },
  "material": "plastic", "shape": "round", "type": "bubble", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "stripes", "heading": "drop", "layout": "centered",
  "params": {
    "outline-down": "active:nine-button-down", "toggle-on": "aria-pressed:text-part-on aria-pressed:text-stroke-2 aria-pressed:text-stroke-part-fg checked:text-part-on checked:text-stroke-2 checked:text-stroke-part-fg",
    "heading-ink": "text-part-on", "heading-stroke": "text-stroke-part-pink", "wordmark-stroke": "4",
    "primary-ink": "text-part-on text-stroke-2 text-stroke-part-fg active:text-part-night active:text-stroke-part-on", "danger-ink": "text-part-on text-stroke-2 text-stroke-part-fg active:text-part-night active:text-stroke-part-on",
    "tab-on": "selected:text-part-on selected:text-stroke-2 selected:text-stroke-part-fg", "outline": "nine-button", "bar": "h-5 px-1 pt-1 pb-1.5", "row": "nine-entry",
    "field": "rounded-field bg-well text-fg inset-ring-hairline inset-ring-well-rim data-readonly:bg-transparent data-readonly:inset-ring-border", "field-pad": "px-4 py-2"
  },
  "pack": {
    "images": { ...images, "celebrate-crest": { "src": ref('@styles/shared/fx/candy/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/candy/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/candy/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/candy/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/candy/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/candy/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/candy/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/candy/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/candy/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/candy/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/candy/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/candy/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/candy/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/candy/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/candy/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/candy/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/candy/confetti.particles.ts'), "embers": ref('@styles/shared/fx/candy/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/candy/sparks.particles.ts'), "firework": ref('@styles/shared/fx/candy/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "scheme-light rounded-capsule bg-part-on text-part-fg",
      "Flourish.aura": "rounded-capsule bg-part-pink opacity-soft shadow-glow-lg shadow-part-pink animate-pulse",
      "Flourish.edge": "rounded-capsule",
      "Flourish.pose.purchase": "animate-[beat_440ms]",
      "Celebrate.badge": "animate-[zoom_440ms]",
      "Celebrate.heading": "animate-[zoom_400ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase leading-flat text-part-on text-stroke-3 text-stroke-part-pink text-shadow-wordmark animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-part-pink text-shadow-pop animate-[fade-out_100ms_1300ms]",
    },
    "theme": {
      "size": { "ultimate": { "compact": 64, "comfortable": 108, "touch": 108, "pad": 108 } },
      "colors": {
        "stage-hi": "#7b5cf0", "stage-lo": "#3a1f8c", "stage-glow": "#ff9ad5",
        "fg": { "light": "#2a1f5c", "dark": "#ffffff" }, "fg-muted": { "light": "#4e4486", "dark": "#d9d6f2" }, "fg-subtle": { "light": "#5d5691", "dark": "#a8a3d0" },
        "part-fg": "#2a1f5c", "part-on": "#ffffff", "part-gold": "#ffd23a", "part-pink": "#c80f50", "part-night": "#100b26",
        "accent": "#c80f50", "accent-fg": "#ffffff", "track": "#b4bae6", "focus": { "light": "#9c1068", "dark": "#ffd23a" }
      },
      "textShadow": { "wordmark": "0 4px 0 #98093c, 0 7px 0 #2a1f5c", "pop": "0 3px 0 #2a1f5c" },
      "duration": { "ready-pulse": 900, "flash": 320, "damage": 1000, "damage-stagger": 80, "trail-hold": 400, "trail": 700, "hit": 500, "arc": 800 },
      "scale": { "ready-pulse": 1.1, "damage-pop": 1.7, "combo-pop": 1.4, "press": 0.86 }, "opacity": { "sweep": 0.55, "flash": 0.6 }, "stroke": { "arc": 16 }
    }
  }
});
