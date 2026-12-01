import { file, ref } from '@origingame/engine/author';
// Candy: glossy toy plastic. Juicy squircle pills with crisp 3D lip (`surface-lip`)
// and specular rim (`surface-rim`), berry-pink primary, sunny gold highlights,
// bouncy spring motion (Fall Guys, Astro's Playroom). Supports BOTH sunlit
// sugar-lavender light mode AND deep berry-plum toy plastic dark mode!
export default file.theme({
  "about": "Candy: glossy squircle toy plastic with 3D lip and top catchlight, berry-pink primary, sunny gold accents, bouncy motion — crisp in both light and dark modes.",
  "color": { "source": "#e0185f", "accent": "#ffd23a", "neutral": "#5b3fb0", "variant": "vibrant", "scheme": "light" },
  "material": "plastic", "shape": "round", "type": "bubble", "motion": "bouncy", "ornament": "none", "effects": "sheen", "sound": "cute", "icons": "sticker", "density": "touch",
  "frame": "lipped", "selection": "sticker", "pattern": "stripes", "heading": "drop", "layout": "centered",
  "pack": {
    "images": { "celebrate-crest": { "src": ref('@styles/shared/fx/candy/reward-crest.svg'), "slice": 0 } },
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
        "bg": { "light": "#efeafd", "dark": "#130d29" },
        "bg-subtle": { "light": "#e3dbfa", "dark": "#1a1236" },
        "surface": { "light": "#faf8ff", "dark": "#221845" },
        "surface-raised": { "light": "#ffffff", "dark": "#2d2059" },
        "fg": { "light": "#241852", "dark": "#fdf7ff" },
        "fg-muted": { "light": "#473b7d", "dark": "#d4cbf0" },
        "fg-subtle": { "light": "#5a4f8c", "dark": "#aba0d4" },
        "accent": { "light": "#b50c47", "dark": "#ff85b3" },
        "accent-fg": { "light": "#ffffff", "dark": "#1a030d" },
        "accent-hi": { "light": "#cc1255", "dark": "#cc1255" },
        "accent-lo": { "light": "#a30940", "dark": "#a30940" },
        "accent-fill-fg": { "light": "#ffffff", "dark": "#ffffff" },
        "accent-ink": { "light": "#a80b42", "dark": "#ff94bc" },
        "gold": { "light": "#855200", "dark": "#ffd84d" },
        "gold-fg": { "light": "#ffffff", "dark": "#211400" },
        "focus": { "light": "#9c1068", "dark": "#ffd84d" }
      },
      "duration": { "ready-pulse": 900, "flash": 320, "damage": 1000, "damage-stagger": 80, "trail-hold": 400, "trail": 700, "hit": 500, "arc": 800 },
      "scale": { "ready-pulse": 1.1, "damage-pop": 1.7, "combo-pop": 1.4, "press": 0.88 },
      "opacity": { "sweep": 0.55, "flash": 0.6 },
      "stroke": { "arc": 16 }
    }
  }
});
