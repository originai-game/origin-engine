import { file } from '@origingame/engine/author';
import { images } from './parts.ts';

// Fantasy: planed walnut boards in a burnished gold rim, an oxblood banner
// for titles, a gilded spearhead at the current choice, a classic serif
// (Divinity: Original Sin 2, Pillars of Eternity, Baldur's Gate 3). Dark
// scheme: the wood is the ground, in a warm cream.
export default file.theme({
  "about": "High fantasy: planed walnut with a carved bevel in a burnished gold rim, an oxblood banner for titles, a gilded spearhead at the current choice, a classic serif, runes on panels (Divinity: Original Sin 2, Pillars of Eternity, Baldur's Gate 3).",
  "color": { "source": "#c8902e", "accent": "#e3b65a", "neutral": "#7a5233", "variant": "tonal", "scheme": "dark" },
  "material": "wood", "shape": "round", "type": "classic-serif", "motion": "standard", "ornament": { "panel": "runes" }, "effects": "dust", "sound": "wood", "icons": "sticker",
  "frame": "flat", "selection": "cursor", "pattern": "grain", "heading": "engraved",
  "params": {
    "primary-ink": "text-part-night", "warning-ink": "text-part-night", "tab-ink": "text-part-fg", "tab-on": "selected:text-part-night", "menu-ink": "text-fg-muted",
    "thumb": "size-6", "check": "size-7", "prompt-ink": "text-part-fg", "ability": "size-16 compact:size-11", "ultimate": "size-24 compact:size-14"
  },
  "pack": {
    "images": images,
    "variants": { "Hold.track": "w-full h-3 shrink-0 rounded-capsule bg-part-well ring-regular ring-part-gold overflow-hidden pointer-events-none" },
    "theme": {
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
