import { og, type SfxDesc, type Sound, type World } from "@origingame/engine";
import { STEP_TICKS } from "./chart.ts";
import { clamp } from "./kit-support.ts";

type MusicVoice = "kick" | "snare" | "hatClosed" | "hatOpen" | "bass" | "arp" | "pad" | "tapMuted";

const VOICE_SPECS: Readonly<Record<MusicVoice, SfxDesc>> = {
  kick: {
    seed: 201,
    volume: 0.44,
    layers: [
      { wave: "sine", freq: 156, freqEnd: 46, attack: 0.001, sustain: 0.028, decay: 0.16, punch: 1.25, gain: 0.92 },
      { wave: "triangle", freq: 880, freqEnd: 190, attack: 0.001, sustain: 0.004, decay: 0.018, gain: 0.24 },
    ],
  },
  snare: {
    seed: 202,
    volume: 0.34,
    layers: [
      { wave: "noise", freq: 24000, highpass: 1400, lowpass: 7800, attack: 0.001, sustain: 0.025, decay: 0.135, gain: 0.72 },
      { wave: "triangle", freq: 215, freqEnd: 128, attack: 0.001, sustain: 0.016, decay: 0.065, punch: 0.5, gain: 0.55 },
    ],
  },
  hatClosed: {
    seed: 203,
    volume: 0.20,
    layers: [
      { wave: "noise", freq: 24000, highpass: 6800, attack: 0.001, sustain: 0.006, decay: 0.036, gain: 0.8 },
    ],
  },
  hatOpen: {
    seed: 204,
    volume: 0.22,
    layers: [
      { wave: "noise", freq: 24000, highpass: 6200, attack: 0.002, sustain: 0.04, decay: 0.15, gain: 0.75 },
    ],
  },
  // Tuned to A2 (110 Hz); pitched across the progression with playbackRate.
  bass: {
    seed: 205,
    volume: 0.32,
    layers: [
      { wave: "saw", freq: 110, attack: 0.003, sustain: 0.055, decay: 0.145, lowpass: 640, lpSlide: -2.0, q: 1.8, drive: 1.1, gain: 0.62 },
      { wave: "sine", freq: 110, attack: 0.003, sustain: 0.065, decay: 0.16, gain: 0.55 },
    ],
  },
  // Tuned to A4 (440 Hz); bright synthwave arpeggio pluck.
  arp: {
    seed: 206,
    volume: 0.24,
    layers: [
      { wave: "square", freq: 440, duty: 0.28, attack: 0.002, sustain: 0.022, decay: 0.15, lowpass: 3800, lpSlide: -1.6, gain: 0.48 },
      { wave: "triangle", freq: 880, attack: 0.002, sustain: 0.015, decay: 0.10, gain: 0.26 },
    ],
  },
  // Tuned to A3 (220 Hz) with a warm fifth (330 Hz) for lush bridge/downbeat pads.
  pad: {
    seed: 207,
    volume: 0.22,
    layers: [
      { wave: "saw", freq: 220, attack: 0.016, sustain: 0.26, decay: 0.42, lowpass: 1550, q: 0.8, gain: 0.44 },
      { wave: "triangle", freq: 330, attack: 0.02, sustain: 0.26, decay: 0.44, lowpass: 1900, gain: 0.38 },
    ],
  },
  tapMuted: {
    seed: 208,
    volume: 0.18,
    layers: [
      { wave: "triangle", freq: 340, freqEnd: 170, attack: 0.001, sustain: 0.008, decay: 0.032, gain: 0.7 },
    ],
  },
};

const VOICE_NAMES = Object.keys(VOICE_SPECS) as readonly MusicVoice[];

// Semitone offset from A -> playbackRate multiplier.
function semi(semitones: number): number {
  return Math.pow(2, semitones / 12);
}

// 4-bar synthwave chord progression: Am (0), F (-4), C (+3), G (-2).
const BAR_ROOTS = [0, -4, 3, -2] as const;

// Melodic arpeggio offsets (semitones above each bar's root) across 8 eighth-note steps.
const ARP_GROOVE: readonly (readonly (number | null)[])[] = [
  [0, 3, 7, 12, 7, 3, 10, 7],   // Am7
  [0, 4, 7, 12, 7, 4, 11, 7],   // Fmaj7
  [0, 4, 7, 12, 7, 4, 9, 7],    // C6
  [0, 4, 7, 12, 10, 7, 4, 2],   // Gadd9
];

const ARP_BRIDGE: readonly (readonly (number | null)[])[] = [
  [12, null, 7, 10, 12, null, 15, 12],
  [12, null, 7, 11, 12, null, 16, 12],
  [12, null, 7, 9, 12, null, 16, 12],
  [12, null, 7, 10, 14, 12, 10, 7],
];

function musicBankStore(world: World) {
  const scope = og.ui.scope(world, "rhythm-music");
  return { scope, bank: scope.writable<Partial<Record<MusicVoice, number>>>("bank", {}) };
}

/** Pre-synthesise all 120 BPM backing track voices once at startup (presentation-only). */
export function warmRhythmMusic(world: World): void {
  const { scope, bank } = musicBankStore(world);
  const current = scope.get(bank);
  let next: Record<string, number> | null = null;
  for (const voice of VOICE_NAMES) {
    if (current[voice] !== undefined) continue;
    const created = og.audio.createSynthSound(world, VOICE_SPECS[voice]);
    if (!created.ok) continue;
    if (next === null) next = { ...current };
    next[voice] = created.value as unknown as number;
  }
  if (next !== null) bank.set(next);
}

function playVoice(world: World, voice: MusicVoice, playbackRate = 1, volume = 1): void {
  const { scope, bank } = musicBankStore(world);
  const current = scope.get(bank);
  let handle = current[voice] as unknown as Sound | undefined;
  if (handle === undefined) {
    const created = og.audio.createSynthSound(world, VOICE_SPECS[voice]);
    if (!created.ok) return;
    handle = created.value;
    bank.set({ ...current, [voice]: handle as unknown as number });
  }
  og.audio.playFeedback(world, handle, {
    playbackRate: clamp(playbackRate, 0.25, 4),
    volume: clamp(volume, 0, 2),
  });
}

/** Play subtle tactile click on an empty lane tap. */
export function playEmptyLaneTap(world: World, lanePitch: number): void {
  playVoice(world, "tapMuted", lanePitch, 0.85);
}

/**
 * Advance the deterministic 120 BPM multi-layer synthesized backing track on the
 * exact 8th-note grid (`songTick % 15 === 0`). Presentation-only audio via
 * `og.audio.playFeedback` — zero ECS entities or world-hash perturbation.
 */
export function stepRhythmMusic(
  world: World,
  songTick: number,
  durationTicks: number,
  feverActive: boolean,
): void {
  if (songTick > durationTicks || songTick % STEP_TICKS !== 0) return;

  const step = Math.floor(songTick / STEP_TICKS);
  const bar = Math.floor(step / 8);
  const beatStep = step % 8; // 0..7 eighth-note slots per 4/4 bar
  const chordIdx = bar % 4;
  const root = BAR_ROOTS[chordIdx]!;

  // Outro resolve at final chord (tick 1800, bar 15 step 0) — ring out cleanly afterward.
  if (bar >= 15 && beatStep > 0) return;
  if (bar === 15 && beatStep === 0) {
    playVoice(world, "kick", 1.0, 1.0);
    playVoice(world, "bass", semi(0), 1.0);
    playVoice(world, "pad", semi(0), 1.15);
    playVoice(world, "arp", semi(12), 0.95);
    return;
  }

  const isIntro = bar < 4;
  const isPulse = bar >= 4 && bar < 8;
  const isBridge = bar >= 8 && bar < 12;
  const isClimax = bar >= 12;

  // 1. Kick drum
  const kickHit = isIntro
    ? beatStep === 0 || beatStep === 4
    : isBridge
      ? beatStep === 0 || beatStep === 3 || beatStep === 4
      : beatStep % 2 === 0; // 4-on-the-floor in Pulse & Climax
  if (kickHit) {
    playVoice(world, "kick", 1.0, feverActive ? 1.05 : 0.92);
  }

  // 2. Snare / Clap (beats 2 & 4 + turnaround fill at end of phrases)
  const snareHit = (!isIntro || bar >= 1) && (beatStep === 2 || beatStep === 6);
  const fillSnare = (bar % 4 === 3) && (beatStep === 7);
  if (snareHit) {
    playVoice(world, "snare", 1.0, isBridge ? 0.72 : 0.95);
  } else if (fillSnare) {
    playVoice(world, "snare", 1.12, 0.68);
  }

  // 3. Hi-hats (closed 8ths + offbeat open hats for forward motion)
  if (beatStep % 2 === 1) {
    const openHat = (isPulse || isClimax) && (beatStep === 3 || beatStep === 7);
    playVoice(world, openHat ? "hatOpen" : "hatClosed", openHat ? 1.0 : 1.08, openHat ? 0.85 : 0.75);
  } else if (isClimax || feverActive) {
    playVoice(world, "hatClosed", 0.96, 0.48);
  }

  // 4. Driving synth bassline (octave bounce on 8th notes)
  const bassHit = isIntro
    ? beatStep === 0 || beatStep === 2 || beatStep === 4 || beatStep === 6
    : isBridge
      ? beatStep === 0 || beatStep === 4 || beatStep === 6
      : true;
  if (bassHit) {
    const octaveUp = (beatStep % 2 === 1) ? 12 : 0;
    const accent = beatStep === 0 ? 1.0 : 0.78;
    playVoice(world, "bass", semi(root + octaveUp), accent);
  }

  // 5. Lush pad stabs on phrase downbeats and throughout Sustain Bridge
  if (beatStep === 0 && (isBridge || isClimax || (isPulse && chordIdx % 2 === 0) || bar === 0)) {
    playVoice(world, "pad", semi(root), isBridge ? 1.05 : 0.78);
  } else if (isBridge && beatStep === 4) {
    playVoice(world, "pad", semi(root + 7), 0.65);
  }

  // 6. Melodic synth arpeggio / lead motif
  const pattern = isBridge ? ARP_BRIDGE[chordIdx]! : ARP_GROOVE[chordIdx]!;
  const arpSemi = pattern[beatStep] ?? null;
  if (arpSemi !== null) {
    const playArp = !isIntro || bar >= 2 || beatStep % 2 === 0;
    if (playArp) {
      const octaveBoost = isClimax ? 12 : 0;
      const gain = isClimax ? 0.92 : isBridge ? 0.82 : 0.72;
      playVoice(world, "arp", semi(root + arpSemi + octaveBoost), gain);
    }
    // Fever sparkle: high harmonic shimmer on offbeats while Fever Overdrive is active!
    if (feverActive && beatStep % 2 === 1) {
      playVoice(world, "arp", semi(root + arpSemi + 12), 0.55);
    }
  }
}
