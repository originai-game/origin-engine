import { file } from '@origingame/engine/author';
export default file.theme({
  "about": "Military instrument: brushed metal, cut corners, stencil display type, snappy motion.",
  "color": { "source": "#d9a531", "accent": "#e8c25a", "neutral": "#4c5643", "variant": "tonal", "scheme": "dark" },
  "material": "metal",
  "shape": "cut",
  "type": "condensed-stencil",
  "motion": "snappy",
  "ornament": { "panel": "brackets", "plate": "studs" },
  "effects": "spark",
  "sound": "mechanical",
  "icons": "plate",
  "pack": {
    "variants": {"Ability.box": "size-ability", "Ability.box.ultimate": "size-ultimate"},
    "theme": {
      "size": {"ability":{"compact":40,"comfortable":60,"touch":60,"pad":60},"ultimate":{"compact":52,"comfortable":88,"touch":88,"pad":88}},
      "duration": {"ready-pulse": 1400, "flash": 160, "damage": 700, "damage-stagger": 40, "trail-hold": 200, "trail": 400, "hit": 350, "arc": 600},
      "scale": {"ready-pulse": 1.0, "damage-pop": 1.3, "combo-pop": 1.15, "press": 0.96},
      "opacity": {"sweep": 0.75, "flash": 0.7},
      "stroke": {"arc": 10}
    }
  }
});
