import { file, ref } from '@origingame/engine/author';
import { images } from './parts.ts';

// Pixel: carved wood frames around parchment (Stardew Valley), a sword
// cursor and gold for the current choice (Blasphemous), whole art pixels
// and stepped motion. Light scheme: the parchment is the ground the text
// reads on, so the inks are its dark browns.
export default file.theme({
  "about": "Retro pixel: carved wood frames around parchment, a sword cursor, gold for the current choice, a pixel face, stepped motion (Stardew Valley, Blasphemous, Sonic Mania).",
  "color": { "source": "#e89a44", "accent": "#ffd23d", "neutral": "#6b3415", "variant": "fidelity", "scheme": "light" },
  "material": "pixel", "shape": "pixel", "type": "pixel", "motion": "stepped", "effects": "pixel-burst", "sound": "chiptune", "icons": "pixel",
  "frame": "flat", "selection": "cursor", "pattern": "scanlines", "heading": "outline", "layout": "compact",
  "params": { "panel-pad": "px-panel-x pt-2 pb-4", "panel-tight": "px-panel-tight-x py-1", "panel-rim": "border-[12px] border-transparent", "prompt-ink": "text-part-night", "chip": "bg-part-fg scheme-dark text-part-on", "row-art": "nine-button-primary", "radio": "bg-part-on inset-ring-regular inset-ring-part-fg group-hover/radio:inset-ring-accent",
    "toggle-pad": "px-4 pb-1", "toggle-art": "nine-button text-part-fg", "toggle-on-art": "aria-pressed:nine-button-primary checked:nine-button-primary" },
  "pack": {
    "images": {
      ...images,
      "celebrate-crest": { "src": ref('@styles/shared/fx/pixel/reward-crest.svg'), "slice": 0 },
      "flourish-rays": { "src": ref('@styles/shared/fx/pixel/flourish-rays.svg'), "slice": 0 },
      "flourish-ring": { "src": ref('@styles/shared/fx/pixel/flourish-ring.svg'), "slice": 0 }
    },
    "materials": { "celebrate-light": ref('@styles/shared/fx/pixel/reward.ui-material.ts') },
    "emitters": {
      "flourish-rays": ref('@styles/shared/fx/pixel/flourish/rays.particles.ts'),
      "flourish-charge": ref('@styles/shared/fx/pixel/flourish/charge.particles.ts'),
      "flourish-light-column": ref('@styles/shared/fx/pixel/flourish/light-column.particles.ts'),
      "flourish-shards": ref('@styles/shared/fx/pixel/flourish/shards.particles.ts'),
      "flourish-coin-glints": ref('@styles/shared/fx/pixel/flourish/coin-glints.particles.ts'),
      "flourish-wash": ref('@styles/shared/fx/pixel/flourish/wash.particles.ts'),
      "flourish-flash": ref('@styles/shared/fx/pixel/flourish/flash.particles.ts'),
      "flourish-twinkle": ref('@styles/shared/fx/pixel/flourish/twinkle.particles.ts'),
      "flourish-glints": ref('@styles/shared/fx/pixel/flourish/glints.particles.ts'),
      "flourish-shock-ring": ref('@styles/shared/fx/pixel/flourish/shock-ring.particles.ts'),
      "flourish-charge-glow": ref('@styles/shared/fx/pixel/flourish/charge-glow.particles.ts'),
      "flourish-coins": ref('@styles/shared/fx/pixel/flourish/coins.particles.ts'),
      "flourish-rise": ref('@styles/shared/fx/pixel/flourish/rise.particles.ts'),
      "flourish-motes": ref('@styles/shared/fx/pixel/flourish/motes.particles.ts'),
      "confetti": ref('@styles/shared/fx/pixel/confetti.particles.ts'), "embers": ref('@styles/shared/fx/pixel/embers.particles.ts'),
      "sparks": ref('@styles/shared/fx/pixel/sparks.particles.ts'), "firework": ref('@styles/shared/fx/pixel/firework.particles.ts')
    },
    "variants": {
      "Flourish.target": "scheme-dark rounded-none bg-part-night text-part-on",
      "Flourish.aura": "rounded-none bg-part-gold opacity-soft animate-pulse",
      "Flourish.edge": "rounded-none",
      "Flourish.pose.purchase": "animate-[beat_280ms]",
      "Celebrate.badge": "animate-[zoom_320ms]",
      "Celebrate.heading": "nine-header px-10 py-3 animate-[zoom_240ms_280ms]",
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase leading-flat text-part-gold text-stroke-2 text-stroke-part-night text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat text-part-gold text-shadow-none -translate-y-2 animate-[fade-out_100ms_1300ms]",
      "Plate.frame": "nine-plate scheme-light px-4 py-3 text-part-fg"
    },
    "theme": {
      "space": { "panel-x": { "compact": 8, "comfortable": 16, "touch": 16, "pad": 16 }, "panel-tight-x": { "compact": 4, "comfortable": 6, "touch": 6, "pad": 6 } },
      "colors": {
        "stage-hi": "#3b2a5e", "stage-lo": "#120c1e", "stage-glow": "#e89a44",
        "fg": { "light": "#2a1206", "dark": "#ffe6b3" }, "fg-muted": { "light": "#4e2e12", "dark": "#e6c08a" }, "fg-subtle": { "light": "#5c3a1c", "dark": "#b38b5c" },
        // A100 Vulkan/WebGPU: the tan row art (#e7ae63) needs darker semantic
        // inks than the generated surface palette; these read at least 4.74:1.
        "danger": { "light": "#930000", "dark": "#ff9599" }, "mythic": { "light": "#930000", "dark": "#ff9599" },
        "warn": { "light": "#862000", "dark": "#ffa53d" }, "legendary": { "light": "#862000", "dark": "#ffa53d" },
        "gold": { "light": "#613c00", "dark": "#ffcf5a" }, "part-fg": "#2a1206", "part-on": "#fff1c2", "part-gold": "#ffd23d", "part-night": "#1d1430",
        "accent": "#25722c", "accent-fg": "#ffffff", "track": "#1d1430", "focus": { "light": "#1d1430", "dark": "#fff1c2" }, "epic": { "light": "#6a2fb0", "dark": "#de85ff" }
      }
    }
  }
});
