import { og, type SfxDesc, type Sound, type World } from "@origingame/engine";

export type FilmAudioCue =
  | "ambient"
  | "clue"
  | "qtePrompt"
  | "qtePerfect"
  | "qteGood"
  | "qteMiss"
  | "choice"
  | "endingVigil"
  | "endingEscape"
  | "endingTruth";

const FILM_CUES: Readonly<Record<FilmAudioCue, SfxDesc>> = {
  ambient: {
    seed: 101,
    volume: 0.16,
    layers: [
      { wave: "sine", freq: 82.41, vibRate: 0.35, vibDepth: 0.015, attack: 0.55, sustain: 2.1, decay: 1.35, lowpass: 240, gain: 0.65 },
      { wave: "triangle", freq: 123.47, vibRate: 0.25, vibDepth: 0.01, attack: 0.7, sustain: 1.9, decay: 1.4, lowpass: 320, gain: 0.32 },
      { wave: "noise", freq: 420, attack: 0.65, sustain: 1.8, decay: 1.3, lowpass: 520, highpass: 140, gain: 0.14 },
    ],
  },
  clue: {
    seed: 211,
    volume: 0.38,
    layers: [
      { wave: "triangle", freq: 587.33, arpAt: 0.06, arp: 1.5, attack: 0.006, sustain: 0.09, decay: 0.36, lowpass: 2600, gain: 0.68 },
      { wave: "sine", freq: 1174.66, attack: 0.015, sustain: 0.06, decay: 0.32, gain: 0.28 },
    ],
  },
  qtePrompt: {
    seed: 307,
    volume: 0.34,
    layers: [
      { wave: "triangle", freq: 740, arpAt: 0.045, arp: 1.25, attack: 0.003, sustain: 0.04, decay: 0.14, lowpass: 2400, gain: 0.65 },
      { wave: "sine", freq: 370, attack: 0.003, sustain: 0.03, decay: 0.12, gain: 0.35 },
    ],
  },
  qtePerfect: {
    seed: 401,
    volume: 0.42,
    layers: [
      { wave: "triangle", freq: 523.25, arpAt: 0.05, arp: 1.5, attack: 0.004, sustain: 0.08, decay: 0.34, lowpass: 3200, gain: 0.62 },
      { wave: "sine", freq: 659.25, arpAt: 0.1, arp: 1.5, attack: 0.01, sustain: 0.09, decay: 0.36, gain: 0.44 },
    ],
  },
  qteGood: {
    seed: 419,
    volume: 0.36,
    layers: [
      { wave: "triangle", freq: 440, arpAt: 0.05, arp: 1.25, attack: 0.005, sustain: 0.07, decay: 0.24, lowpass: 2200, gain: 0.65 },
      { wave: "sine", freq: 220, attack: 0.005, sustain: 0.05, decay: 0.18, gain: 0.3 },
    ],
  },
  qteMiss: {
    seed: 433,
    volume: 0.36,
    layers: [
      { wave: "saw", freq: 185, freqEnd: 110, attack: 0.005, sustain: 0.08, decay: 0.24, lowpass: 480, gain: 0.55 },
      { wave: "sine", freq: 110, freqEnd: 74, attack: 0.005, sustain: 0.08, decay: 0.22, gain: 0.45 },
    ],
  },
  choice: {
    seed: 509,
    volume: 0.3,
    layers: [
      { wave: "triangle", freq: 480, freqEnd: 640, attack: 0.002, sustain: 0.025, decay: 0.08, lowpass: 1800, gain: 0.7 },
    ],
  },
  endingVigil: {
    seed: 601,
    volume: 0.38,
    layers: [
      { wave: "sine", freq: 220, vibRate: 1.8, vibDepth: 0.01, attack: 0.18, sustain: 0.9, decay: 1.4, lowpass: 900, gain: 0.52 },
      { wave: "triangle", freq: 329.63, attack: 0.28, sustain: 0.8, decay: 1.3, lowpass: 1100, gain: 0.34 },
    ],
  },
  endingEscape: {
    seed: 613,
    volume: 0.36,
    layers: [
      { wave: "sine", freq: 246.94, attack: 0.2, sustain: 0.85, decay: 1.35, lowpass: 850, gain: 0.46 },
      { wave: "triangle", freq: 293.66, attack: 0.32, sustain: 0.75, decay: 1.25, lowpass: 1000, gain: 0.3 },
      { wave: "noise", freq: 520, attack: 0.35, sustain: 0.7, decay: 1.1, lowpass: 720, highpass: 180, gain: 0.16 },
    ],
  },
  endingTruth: {
    seed: 631,
    volume: 0.42,
    layers: [
      { wave: "triangle", freq: 261.63, attack: 0.14, sustain: 0.95, decay: 1.45, lowpass: 1800, gain: 0.48 },
      { wave: "sine", freq: 329.63, attack: 0.2, sustain: 0.9, decay: 1.4, gain: 0.36 },
      { wave: "sine", freq: 523.25, arpAt: 0.18, arp: 1.5, attack: 0.18, sustain: 0.85, decay: 1.35, gain: 0.28 },
    ],
  },
};

const CUE_NAMES = Object.keys(FILM_CUES) as readonly FilmAudioCue[];

function audioBankStore(world: World) {
  const scope = og.ui.scope(world, "film-audio");
  return { scope, bank: scope.writable<Partial<Record<FilmAudioCue, number>>>("bank", {}) };
}

/**
 * Pre-synthesise all film audio handles once at startup before the shell reset snapshot
 * so every cue plays with zero latency and identical handles across world restores.
 */
export function warmFilmAudio(world: World): void {
  const { scope, bank } = audioBankStore(world);
  const current = scope.get(bank);
  let next: Record<string, number> | null = null;
  for (const cue of CUE_NAMES) {
    if (current[cue] !== undefined) continue;
    const created = og.audio.createSynthSound(world, FILM_CUES[cue]);
    if (!created.ok) continue;
    if (next === null) next = { ...current };
    next[cue] = created.value as unknown as number;
  }
  if (next !== null) bank.set(next);
}

/** Play a deterministic presentation-only synth cue (never affects world hashes). */
export function playFilmCue(
  world: World,
  cue: FilmAudioCue,
  opts?: { readonly volume?: number; readonly playbackRate?: number },
): void {
  const { scope, bank } = audioBankStore(world);
  const current = scope.get(bank);
  let handle = current[cue] as unknown as Sound | undefined;
  if (handle === undefined) {
    const created = og.audio.createSynthSound(world, FILM_CUES[cue]);
    if (!created.ok) return;
    bank.set({ ...current, [cue]: created.value as unknown as number });
    handle = created.value;
  }
  const volume = Math.max(0, Math.min(2, opts?.volume ?? 1));
  const playbackRate = Math.max(0.25, Math.min(4, opts?.playbackRate ?? 1));
  og.audio.playFeedback(world, handle, { volume, playbackRate });
}
