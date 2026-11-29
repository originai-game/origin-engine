import { file } from '@origingame/engine/author';
import { images } from './parts.ts';

// Pixel: carved wood frames around parchment (Stardew Valley), a sword
// cursor and gold for the current choice (Blasphemous), whole art pixels
// and stepped motion. Light scheme: the parchment is the ground the text
// reads on, so the inks are its dark browns.
export default file.theme({
  "about": "Retro pixel: carved wood frames around parchment, a sword cursor, gold for the current choice, a pixel face, stepped motion (Stardew Valley, Blasphemous, Sonic Mania).",
  "color": { "source": "#e89a44", "accent": "#ffd23d", "neutral": "#6b3415", "variant": "fidelity", "scheme": "light" },
  "material": "pixel", "shape": "pixel", "type": "pixel", "motion": "stepped", "effects": "pixel-burst", "sound": "chiptune", "icons": "pixel",
  "frame": "flat", "selection": "cursor", "pattern": "scanlines", "heading": "outline",
  "params": { "prompt-ink": "text-part-night", "chip": "bg-part-fg text-part-on", "row-art": "nine-button-primary" },
  "pack": {
    "images": images,
    "variants": {
      "Plate.frame": "nine-plate scheme-light px-4 py-3 text-part-fg"
    },
    "theme": {
      "colors": {
        "stage-hi": "#3b2a5e", "stage-lo": "#120c1e", "stage-glow": "#e89a44",
        "fg": { "light": "#2a1206", "dark": "#ffe6b3" }, "fg-muted": { "light": "#6e3d18", "dark": "#e6c08a" }, "fg-subtle": { "light": "#7a4e28", "dark": "#b38b5c" },
        "part-fg": "#2a1206", "part-on": "#fff1c2", "part-gold": "#ffd23d", "part-night": "#1d1430",
        "accent": "#25722c", "accent-fg": "#ffffff", "track": "#1d1430", "epic": { "light": "#6a2fb0", "dark": "#de85ff" }
      }
    }
  }
});
