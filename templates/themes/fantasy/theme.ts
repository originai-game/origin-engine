import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Fantasy: planed walnut boards in a burnished gold rim, an oxblood banner
// for titles, a gilded spearhead at the current choice, a classic serif
// (Divinity: Original Sin 2, Pillars of Eternity, Baldur's Gate 3). Dark
// scheme: the wood is the ground, in a warm cream.
export default file.theme({
  "about": "High fantasy: planed walnut with a carved bevel in a burnished gold rim, an oxblood banner for titles, a gilded spearhead at the current choice, a classic serif, runes on panels (Divinity: Original Sin 2, Pillars of Eternity, Baldur's Gate 3).",
  "color": { "source": "#c8902e", "accent": "#e3b65a", "neutral": "#7a5233", "variant": "tonal", "scheme": "dark" },
  "material": "wood", "shape": "round", "type": "classic-serif", "motion": "standard", "ornament": { "panel": "runes" }, "effects": "dust", "sound": "wood", "icons": "sticker",
  "frame": "flat", "selection": "cursor", "pattern": "grain", "heading": "engraved", "layout": "rail",
  "params": {
    "toggle-on": "aria-pressed:text-part-night checked:text-part-night", "radio-dot": "size-3.5",
    "primary-ink": "text-part-night", "warning-ink": "text-part-night", "tab-ink": "text-part-fg", "tab-on": "selected:text-part-night", "menu-ink": "text-fg-muted",
    "thumb": "size-6", "check": "size-7", "prompt-ink": "text-part-fg"
  },
  "pack": {
    "images": { ...images, "celebrate-crest": { "src": ref('@styles/shared/fx/fantasy/reward-crest.svg'), "slice": 0 } },
    "materials": { "celebrate-light": ref('@styles/shared/fx/fantasy/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/fantasy/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/fantasy/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/fantasy/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/fantasy/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/fantasy/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/fantasy/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/fantasy/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/fantasy/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/fantasy/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/fantasy/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/fantasy/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/fantasy/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/fantasy/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/fantasy/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/fantasy/confetti.particles.ts'), "embers": ref('@styles/shared/fx/fantasy/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/fantasy/sparks.particles.ts'), "firework": ref('@styles/shared/fx/fantasy/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "scheme-dark rounded-field bg-part-night text-part-fg",
      "Flourish.aura": "rounded-field bg-part-gold opacity-muted shadow-glow-lg shadow-part-gold animate-pulse",
      "Flourish.edge": "rounded-field",
      "Flourish.pose.purchase": "animate-[beat_420ms]",
      "Celebrate.badge": "animate-[zoom_440ms]",
      "Celebrate.heading": "nine-header px-10 py-3 animate-[zoom_360ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase leading-flat text-part-gold text-stroke-1 text-stroke-part-night text-shadow-wordmark animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-part-gold text-shadow-wordmark -translate-y-2 animate-[fade-out_100ms_1300ms]",
      "Hold.track": "w-full h-3 shrink-0 rounded-capsule bg-part-well ring-regular ring-part-gold overflow-hidden pointer-events-none"
    },
    "theme": {
      "size": { "ability": { "compact": 44, "comfortable": 64, "touch": 64, "pad": 64 }, "ultimate": { "compact": 56, "comfortable": 96, "touch": 96, "pad": 96 } },
      "colors": {
        "stage-hi": "#3d2818", "stage-lo": "#0d0805", "stage-glow": "#b8782c",
        "fg": { "light": "#2b1a0e", "dark": "#f3e3bf" }, "fg-muted": { "light": "#5a3f26", "dark": "#e3cea4" }, "fg-subtle": { "light": "#6e553a", "dark": "#d0b68c" },
        "part-fg": "#f3e3bf", "part-on": "#ffe7b0", "part-gold": "#f0c463", "part-night": "#1e1208", "part-well": "#6d5131",
        "accent": "#e3b65a", "accent-fg": "#1e1208", "track": "#1a0f08"
      },
      "textShadow": { "wordmark": "0 3px 0 #1e1208, 0 6px 14px #000000d9", "pop": "0 2px 0 #1e1208" },
      "duration": { "ready-pulse": 1700, "flash": 240, "damage": 950, "damage-stagger": 55, "trail-hold": 320, "trail": 580, "hit": 460, "arc": 720 },
      "scale": { "ready-pulse": 1.05, "damage-pop": 1.48, "combo-pop": 1.24, "press": 0.94 }, "opacity": { "sweep": 0.68, "flash": 0.78 }, "stroke": { "arc": 12 }
    }
  }
});
