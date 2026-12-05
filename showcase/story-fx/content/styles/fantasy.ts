import { file } from '@origingame/engine/author';
// High Fantasy: carved walnut boards (`surface-wood surface-bevel`), scalloped
// ornate panel corners (`corner-scoop`), burnished antique gold rims, classic
// serif display typography, in a rich dark walnut tavern.
export default file.theme({
  "about": "High fantasy: carved walnut with burnished gold rims and scalloped corners, classic serif typography, themed HintBar & keycaps in dark walnut.",
  "color": { "source": "#c8902e", "accent": "#e3b65a", "neutral": "#7a5233", "success": "#6ec47e", "variant": "fidelity", "tone": "dark", "neutralChroma": 0.088 },
  "shape": "soft", "surface": "wood", "type": "classic-serif", "motion": "standard", "effects": "dust", "sound": "wood", "icons": "sticker",
  "layout": "rail",
  "pack": {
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
      "duration": { "ready-pulse": 1700, "flash": 240, "damage": 950, "damage-stagger": 55, "trail-hold": 320, "trail": 580, "hit": 460, "arc": 720 },
      "scale": { "ready-pulse": 1.05, "damage-pop": 1.48, "combo-pop": 1.24, "press": 0.94 },
      "opacity": { "sweep": 0.68, "flash": 0.78 },
      "stroke": { "arc": 12 }
    }
  }
});
