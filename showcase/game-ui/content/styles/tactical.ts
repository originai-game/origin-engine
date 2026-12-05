import { file } from '@origingame/engine/author';
// Tactical: modern telemetry glass (Valorant, Apex Legends, Halo, Arknights:
// Endfield). Smoked low-tint steel with crisp 45° micro-chamfers
// (`corner-cut4`), GPU corner brackets (`surface-brackets`) and telemetry
// ticks (`surface-ticks`), signal-orange primary and ice-cyan telemetry accent.
export default file.theme({
  "about": "Tactical telemetry glass: smoked steel glass with 45° micro-chamfers, GPU corner brackets and telemetry ticks, a signal-orange primary and ice-cyan telemetry accent, condensed technical capitals and snappy motion.",
  "color": { "source": "#ff6422", "accent": "#38e8ff", "hud": "#ff7a33", "neutral": "#1b222c", "danger": "#ff4757", "variant": "fidelity", "tone": "dark", "neutralChroma": 0.068 },
  "shape": "cut4", "surface": "brushed", "type": "condensed-tech", "motion": "snappy", "effects": "dust", "sound": "mechanical", "icons": "plate", "density": "comfortable",
  "layout": "compact",
  "pack": {
    "variants": {
      "Celebrate.title": "font-display text-display-3xl phone:text-display-xl font-bold uppercase tracking-label leading-flat text-fg text-shadow-tag animate-[fade-out_100ms_1300ms]",
      "Celebrate.value": "font-display text-display-4xl phone:text-display-3xl font-bold leading-flat tabular-nums text-accent-hi text-shadow-tag animate-[fade-out_100ms_1300ms]"
    }
  }
});
