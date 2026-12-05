import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Cartoon: glossy rounded plastic, bold outlines, thick lipped controls, rounded display type, bouncy motion (Brawl Stars, Clash Royale).",
  "color": { "source": "#ff8a3d", "accent": "#2ec4a6", "neutral": "#8a7560", "variant": "vibrant", "tone": "light", "neutralChroma": 0.058 },
  "shape": "round",
  "surface": "lipped",
  "type": "rounded-display",
  "motion": "bouncy",
  "effects": "sheen",
  "sound": "cute",
  "icons": "sticker",
  "density": "touch",
  "pack": {
    "variants": {
      "Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"
    },
    "theme": {
      "size": {"ability":{"compact":48,"comfortable":72,"touch":72,"pad":72},"ultimate":{"compact":60,"comfortable":104,"touch":104,"pad":104}},
      "duration": {"ready-pulse": 950, "flash": 280, "damage": 950, "damage-stagger": 70, "trail-hold": 350, "trail": 650, "hit": 480, "arc": 750},
      "scale": {"ready-pulse": 1.09, "damage-pop": 1.65, "combo-pop": 1.38, "press": 0.88},
      "opacity": {"sweep": 0.58, "flash": 0.72},
      "stroke": {"arc": 15}
    }
  }
});
