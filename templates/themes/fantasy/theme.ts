import { file, ref } from '@origingame/engine/author';
// High Fantasy: carved walnut boards (`surface-wood surface-bevel`), scalloped
// ornate panel corners (`corner-scoop`), burnished antique gold rims, classic
// serif display typography, and themed carved/parchment HintBar & InputGlyph.
// Coherent in BOTH rich dark walnut tavern mode AND warm illuminated-manuscript
// parchment light mode (zero scheme-dark lock-in clash!).
export default file.theme({
  "about": "High fantasy: carved walnut with burnished gold rims and scalloped corners, classic serif typography, themed HintBar & keycaps — coherent in both dark walnut and parchment light modes.",
  "color": { "source": "#c8902e", "accent": "#e3b65a", "neutral": "#7a5233", "variant": "fidelity", "scheme": "dark" },
  "material": "wood", "shape": "soft", "type": "classic-serif", "motion": "standard", "ornament": { "panel": "runes" }, "effects": "dust", "sound": "wood", "icons": "sticker",
  "frame": "flat", "selection": "cursor", "pattern": "grain", "heading": "engraved", "layout": "rail",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/fantasy/reward-crest.svg'), "slice": 0 } },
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
      "Flourish.target": "corner-round rounded-field bg-surface text-fg border-hairline border-gold/60",
      "Flourish.aura": "corner-round rounded-field bg-gold opacity-muted shadow-glow-lg shadow-gold animate-pulse",
      "Flourish.edge": "corner-round rounded-field",
      "Flourish.pose.purchase": "animate-[beat_420ms]",
      "Celebrate.badge": "animate-[zoom_440ms]",
      "Celebrate.heading": "corner-scoop rounded-card bg-surface surface-wood border-regular border-gold px-10 py-3 animate-[zoom_360ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase leading-flat text-gold text-shadow-soft animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-gold text-shadow-soft -translate-y-2 animate-[fade-out_100ms_1300ms]",
      "Hold.track": "w-full h-3 shrink-0 rounded-capsule bg-well ring-regular ring-gold overflow-hidden pointer-events-none"
    },
    "theme": {
      "size": { "ability": { "compact": 44, "comfortable": 64, "touch": 64, "pad": 64 }, "ultimate": { "compact": 56, "comfortable": 96, "touch": 96, "pad": 96 } },
      "colors": {
        "bg": { "light": "#eadcc2", "dark": "#150e08" },
        "bg-subtle": { "light": "#dfd0b2", "dark": "#1e140c" },
        "surface": { "light": "#f4ead6", "dark": "#26190f" },
        "surface-raised": { "light": "#fbf5e8", "dark": "#332215" },
        "layer-1": { "light": "#f4ead6", "dark": "#26190f" },
        "layer-2": { "light": "#ede0c7", "dark": "#2d1e12" },
        "layer-3": { "light": "#e3d2b3", "dark": "#362417" },
        "layer-4": { "light": "#d8c39d", "dark": "#402b1c" },
        "fg": { "light": "#2b1a0e", "dark": "#f5e6c8" },
        "fg-muted": { "light": "#563a21", "dark": "#dec89f" },
        "fg-subtle": { "light": "#6b4d32", "dark": "#c4aa80" },
        "gold": { "light": "#3d2300", "dark": "#f0c463" },
        "gold-hi": { "light": "#593502", "dark": "#fff0b8" },
        "gold-fg": { "light": "#ffffff", "dark": "#1c1106" },
        "accent": { "light": "#734600", "dark": "#edc468" },
        "accent-fg": { "light": "#ffffff", "dark": "#1a1004" },
        "accent-hi": { "light": "#804d04", "dark": "#e8b954" },
        "accent-lo": { "light": "#633a02", "dark": "#c9962e" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#1a1004" },
        "key-hi": { "light": "#f5ebd6", "dark": "#3b2819" },
        "key-lo": { "light": "#e2d1b1", "dark": "#281b10" },
        "key-fg": { "light": "#2b1a0e", "dark": "#f5e6c8" }
      },
      "duration": { "ready-pulse": 1700, "flash": 240, "damage": 950, "damage-stagger": 55, "trail-hold": 320, "trail": 580, "hit": 460, "arc": 720 },
      "scale": { "ready-pulse": 1.05, "damage-pop": 1.48, "combo-pop": 1.24, "press": 0.94 },
      "opacity": { "sweep": 0.68, "flash": 0.78 },
      "stroke": { "arc": 12 }
    }
  }
});
