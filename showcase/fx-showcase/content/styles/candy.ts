import { file, ref } from '@origingame/engine/author';
// Candy: glossy toy plastic. Juicy squircle pills with crisp 3D lip (`surface-lip`)
// and specular rim (`surface-rim`), berry-pink primary, sunny gold highlights,
// bouncy spring motion (Fall Guys, Astro's Playroom), on sunlit sugar-lavender
// grounds.
export default file.theme({
  "about": "Candy: glossy squircle toy plastic with 3D lip and top catchlight, berry-pink primary, sunny gold accents, bouncy motion on sunlit sugar-lavender grounds.",
  "color": { "source": "#e0185f", "accent": "#ffd23a", "neutral": "#5b3fb0", "variant": "vibrant", "tone": "light" },
  "material": "plastic", "shape": "round", "type": "bubble", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "stripes", "heading": "drop", "layout": "centered",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('base/styles/fx/reward-crest'), "slice": 0 } },
    "materials": { "celebrate-light": ref('base/styles/fx/reward') },
    "emitters": {
      "flourish-rays": ref('base/styles/fx/flourish/rays'),
      "flourish-charge": ref('base/styles/fx/flourish/charge'),
      "flourish-light-column": ref('base/styles/fx/flourish/light-column'),
      "flourish-shards": ref('base/styles/fx/flourish/shards'),
      "flourish-coin-glints": ref('base/styles/fx/flourish/coin-glints'),
      "flourish-wash": ref('base/styles/fx/flourish/wash'),
      "flourish-flash": ref('base/styles/fx/flourish/flash'),
      "flourish-twinkle": ref('base/styles/fx/flourish/twinkle'),
      "flourish-glints": ref('base/styles/fx/flourish/glints'),
      "flourish-shock-ring": ref('base/styles/fx/flourish/shock-ring'),
      "flourish-charge-glow": ref('base/styles/fx/flourish/charge-glow'),
      "flourish-coins": ref('base/styles/fx/flourish/coins'),
      "flourish-rise": ref('base/styles/fx/flourish/rise'),
      "flourish-motes": ref('base/styles/fx/flourish/motes'),
      "confetti": ref('base/styles/fx/confetti'), "embers": ref('base/styles/fx/embers'),
      "sparks": ref('base/styles/fx/sparks'), "firework": ref('base/styles/fx/firework')
    },
    "variants": {
      "Flourish.target": "corner-squircle rounded-capsule bg-surface-raised text-fg",
      "Flourish.aura": "corner-squircle rounded-capsule bg-accent opacity-soft shadow-glow-lg shadow-accent animate-pulse",
      "Flourish.edge": "corner-squircle rounded-capsule",
      "Flourish.pose.purchase": "animate-[beat_440ms]",
      "Celebrate.badge": "animate-[zoom_440ms]",
      "Celebrate.heading": "animate-[zoom_400ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-black uppercase leading-flat text-fg text-shadow-soft animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-black leading-flat text-accent text-shadow-soft animate-[fade-out_100ms_1300ms]"
    },
    "theme": {
      "size": { "ultimate": { "compact": 64, "comfortable": 108, "touch": 108, "pad": 108 } },
      "colors": {
        "bg": "#efeafd",
        "bg-subtle": "#e3dbfa",
        "surface": "#faf8ff",
        "surface-raised": "#ffffff",
        "layer-1": "#faf8ff",
        "layer-2": "#f0ebff",
        "layer-3": "#e4dcfa",
        "layer-4": "#d6cbf5",
        "raised-hi": "#ffffff",
        "raised-lo": "#ece5ff",
        "raised-hover-hi": "#ffffff",
        "raised-hover-lo": "#f4efff",
        "raised-pressed": "#dcd1fa",
        "tile": "#ebe3fc",
        "tile-pressed": "#dcd0f7",
        "fg": "#241852",
        "fg-muted": "#473b7d",
        "fg-subtle": "#5a4f8c",
        "accent": "#a60a55",
        "accent-fg": "#ffffff",
        "accent-hi": "#bd0e62",
        "accent-lo": "#99094e",
        "accent-fill-fg": "#ffffff",
        "accent-ink": "#a80b58",
        "danger-hi": "#bd1e19",
        "danger-lo": "#991511",
        "danger-fill-fg": "#ffffff",
        "gold": "#754600",
        "gold-fg": "#ffffff",
        "gold-fill": "#ffd23a",
        "gold-fill-fg": "#241852",
        "legendary-fill": "#ffb21a",
        "legendary-fill-fg": "#241852",
        "boss-hi": "#c91641",
        "boss-lo": "#9c0f32",
        "boss-fill-fg": "#ffffff",
        "focus": "#9c1068"
      },
      "duration": { "ready-pulse": 900, "flash": 320, "damage": 1000, "damage-stagger": 80, "trail-hold": 400, "trail": 700, "hit": 500, "arc": 800 },
      "scale": { "ready-pulse": 1.1, "damage-pop": 1.7, "combo-pop": 1.4, "press": 0.88 },
      "opacity": { "sweep": 0.55, "flash": 0.6 },
      "stroke": { "arc": 16 }
    }
  }
});
