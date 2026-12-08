// GSAP-style UI choreography timeline driving native `DirectXf` scalar props
// (`translateX`, `translateY`, `scaleX`, `scaleY`, `rotateRad`, `directOpacity`)
// on `UiNode` handles with zero CSS reparsing and zero layout thrashing.

import type { UiNode } from "./rt.ts";

export type UiEaseName =
  | "linear"
  | "quadIn"
  | "quadOut"
  | "quadInOut"
  | "cubicIn"
  | "cubicOut"
  | "cubicInOut"
  | "backOut"
  | "backInOut"
  | "expoOut"
  | "elasticOut"
  | "bounceOut";

export type UiEaseFn = (t: number) => number;

export interface UiTimelineProps {
  x?: number | undefined;
  y?: number | undefined;
  scale?: number | undefined;
  scaleX?: number | undefined;
  scaleY?: number | undefined;
  rotate?: number | undefined;
  opacity?: number | undefined;
}

export interface UiTweenOptions {
  duration?: number | undefined;
  ease?: UiEaseName | UiEaseFn | undefined;
  delay?: number | undefined;
}

export type UiStaggerFrom = "start" | "end" | "center" | "edges" | "random" | number;

export interface UiStaggerOptions extends UiTweenOptions {
  each?: number | undefined;
  amount?: number | undefined;
  from?: UiStaggerFrom | undefined;
  grid?: readonly [number, number] | undefined;
  staggerEase?: UiEaseName | UiEaseFn | undefined;
  seed?: number | undefined;
}

export type UiTimelineTarget =
  | UiNode
  | ((values: Readonly<Required<Omit<UiTimelineProps, "scale">>>) => void);

export type UiTimelinePosition = number | string;

export interface UiTimelineOptions {
  repeat?: number | undefined;
  yoyo?: boolean | undefined;
  timeScale?: number | undefined;
  paused?: boolean | undefined;
}

export interface UiTimeline {
  to(target: UiTimelineTarget, props: UiTimelineProps, opts?: UiTweenOptions, at?: UiTimelinePosition): UiTimeline;
  from(target: UiTimelineTarget, props: UiTimelineProps, opts?: UiTweenOptions, at?: UiTimelinePosition): UiTimeline;
  fromTo(
    target: UiTimelineTarget,
    fromProps: UiTimelineProps,
    toProps: UiTimelineProps,
    opts?: UiTweenOptions,
    at?: UiTimelinePosition,
  ): UiTimeline;
  stagger(
    targets: readonly UiTimelineTarget[],
    props: UiTimelineProps,
    opts?: UiStaggerOptions,
    at?: UiTimelinePosition,
  ): UiTimeline;
  addLabel(name: string, at?: UiTimelinePosition): UiTimeline;
  call(fn: () => void, at?: UiTimelinePosition): UiTimeline;
  play(): UiTimeline;
  pause(): UiTimeline;
  reverse(): UiTimeline;
  seek(time: number): UiTimeline;
  timeScale(scale?: number): number;
  tick(dt: number): boolean;
  readonly duration: number;
  readonly time: number;
  readonly paused: boolean;
}

type Channel = "x" | "y" | "scaleX" | "scaleY" | "rotate" | "opacity";
const CHANNELS: readonly Channel[] = ["x", "y", "scaleX", "scaleY", "rotate", "opacity"];
const DEFAULTS: Record<Channel, number> = { x: 0, y: 0, scaleX: 1, scaleY: 1, rotate: 0, opacity: 1 };
const PROP_NAME: Record<Channel, string> = {
  x: "translateX",
  y: "translateY",
  scaleX: "scaleX",
  scaleY: "scaleY",
  rotate: "rotateRad",
  opacity: "directOpacity",
};

function resolveEase(ease: UiEaseName | UiEaseFn | undefined): UiEaseFn {
  if (typeof ease === "function") return ease;
  switch (ease) {
    case "linear":
      return (t) => t;
    case "quadIn":
      return (t) => t * t;
    case "quadOut":
      return (t) => 1 - (1 - t) * (1 - t);
    case "quadInOut":
      return (t) => (t < 0.5 ? 2 * t * t : 1 - Math.pow(-2 * t + 2, 2) / 2);
    case "cubicIn":
      return (t) => t * t * t;
    case "cubicInOut":
      return (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
    case "backOut": {
      const c1 = 1.70158;
      const c3 = c1 + 1;
      return (t) => 1 + c3 * Math.pow(t - 1, 3) + c1 * Math.pow(t - 1, 2);
    }
    case "backInOut": {
      const c1 = 1.70158;
      const c2 = c1 * 1.525;
      return (t) =>
        t < 0.5
          ? (Math.pow(2 * t, 2) * ((c2 + 1) * 2 * t - c2)) / 2
          : (Math.pow(2 * t - 2, 2) * ((c2 + 1) * (t * 2 - 2) + c2) + 2) / 2;
    }
    case "expoOut":
      return (t) => (t >= 1 ? 1 : 1 - Math.pow(2, -10 * t));
    case "elasticOut":
      return (t) => {
        if (t <= 0 || t >= 1) return t;
        const c4 = (2 * Math.PI) / 3;
        return Math.pow(2, -10 * t) * Math.sin((t * 10 - 0.75) * c4) + 1;
      };
    case "bounceOut":
      return (t) => {
        const n1 = 7.5625;
        const d1 = 2.75;
        if (t < 1 / d1) return n1 * t * t;
        if (t < 2 / d1) {
          const u = t - 1.5 / d1;
          return n1 * u * u + 0.75;
        }
        if (t < 2.5 / d1) {
          const u = t - 2.25 / d1;
          return n1 * u * u + 0.9375;
        }
        const u = t - 2.625 / d1;
        return n1 * u * u + 0.984375;
      };
    case "cubicOut":
    default:
      return (t) => 1 - Math.pow(1 - t, 3);
  }
}

function expandProps(p: UiTimelineProps): Partial<Record<Channel, number>> {
  const out: Partial<Record<Channel, number>> = {};
  if (p.x !== undefined) out.x = p.x;
  if (p.y !== undefined) out.y = p.y;
  if (p.scale !== undefined) {
    out.scaleX = p.scale;
    out.scaleY = p.scale;
  }
  if (p.scaleX !== undefined) out.scaleX = p.scaleX;
  if (p.scaleY !== undefined) out.scaleY = p.scaleY;
  if (p.rotate !== undefined) out.rotate = p.rotate;
  if (p.opacity !== undefined) out.opacity = p.opacity;
  return out;
}

function staggerOffsets(count: number, opts: UiStaggerOptions): number[] {
  if (count <= 0) return [];
  const from = opts.from ?? "start";
  let distances: number[];
  if (from === "random") {
    const order = Array.from({ length: count }, (_, i) => i);
    let s = ((opts.seed ?? 0x9e3779b9) >>> 0) || 1;
    for (let i = count - 1; i > 0; i--) {
      s ^= s << 13;
      s ^= s >>> 17;
      s ^= s << 5;
      const j = (s >>> 0) % (i + 1);
      const tmp = order[i]!;
      order[i] = order[j]!;
      order[j] = tmp;
    }
    distances = new Array<number>(count).fill(0);
    for (let r = 0; r < count; r++) distances[order[r]!] = r;
  } else {
    const cols = opts.grid ? Math.max(1, opts.grid[1]) : count;
    const rows = opts.grid ? Math.max(1, opts.grid[0]) : 1;
    const cell = (i: number): [number, number] => [i % cols, Math.floor(i / cols)];
    let ox = 0;
    let oy = 0;
    if (from === "end") {
      ox = cols - 1;
      oy = rows - 1;
    } else if (from === "center" || from === "edges") {
      ox = (cols - 1) * 0.5;
      oy = (rows - 1) * 0.5;
    } else if (typeof from === "number") {
      [ox, oy] = cell(Math.max(0, Math.min(count - 1, Math.floor(from))));
    }
    distances = Array.from({ length: count }, (_, i) => {
      const [cx, cy] = cell(i);
      return Math.hypot(cx - ox, cy - oy);
    });
    if (from === "edges") {
      const max = Math.max(...distances, 0);
      distances = distances.map((d) => Math.max(0, max - d));
    }
  }
  const maxD = Math.max(...distances, 0);
  if (maxD <= 0) return distances.map(() => 0);
  const total = opts.amount !== undefined ? opts.amount : (opts.each ?? 0.04) * maxD;
  const ease = resolveEase(opts.staggerEase ?? "linear");
  return distances.map((d) => ease(Math.max(0, Math.min(1, d / maxD))) * total);
}

interface Segment {
  target: UiTimelineTarget;
  start: number;
  duration: number;
  ease: UiEaseFn;
  from: Partial<Record<Channel, number>>;
  to: Partial<Record<Channel, number>>;
  mode: "to" | "from" | "fromTo";
}

interface CueCall {
  at: number;
  fn: () => void;
}

function isUiNode(t: UiTimelineTarget): t is UiNode {
  return typeof t === "object" && t !== null && "ui" in t && "id" in t;
}

/**
 * Creates a GSAP-style UI choreography timeline that writes directly to native
 * `DirectXf` scalar properties (`translateX/Y`, `scaleX/Y`, `rotateRad`,
 * `directOpacity`), keeping multi-element UI choreography on the zero-clone
 * GPU `retable()` fast path.
 */
export function createUiTimeline(options: UiTimelineOptions = {}): UiTimeline {
  const segments: Segment[] = [];
  const calls: CueCall[] = [];
  const labels = new Map<string, number>();
  const state = new Map<UiTimelineTarget, Record<Channel, number>>();
  const lastApplied = new Map<UiTimelineTarget, Record<Channel, number>>();

  let cursor = 0;
  let lastStart = 0;
  let totalDuration = 0;
  let playhead = 0;
  let scale = options.timeScale ?? 1;
  let isPaused = options.paused ?? false;
  let direction = 1;
  const maxRepeats = options.repeat ?? 0;
  const yoyo = options.yoyo ?? false;
  let cycle = 0;
  let prevCycleTime = -1;

  function ensureState(target: UiTimelineTarget): Record<Channel, number> {
    let s = state.get(target);
    if (!s) {
      s = { ...DEFAULTS };
      state.set(target, s);
    }
    return s;
  }

  function resolvePos(pos: UiTimelinePosition | undefined): number {
    if (pos === undefined) return cursor;
    if (typeof pos === "number") return Math.max(0, pos);
    const trimmed = pos.trim();
    if (trimmed === "<") return lastStart;
    if (trimmed === ">") return cursor;
    const rel = trimmed.match(/^([<>])([+-]=)?([0-9.]+)$/);
    if (rel) {
      const base = rel[1] === "<" ? lastStart : cursor;
      const sign = rel[2] === "-=" ? -1 : 1;
      return Math.max(0, base + sign * Number(rel[3]));
    }
    if (trimmed.startsWith("+=")) return Math.max(0, cursor + Number(trimmed.slice(2)));
    if (trimmed.startsWith("-=")) return Math.max(0, cursor - Number(trimmed.slice(2)));
    const labelRel = trimmed.match(/^([a-zA-Z0-9_-]+)([+-]=)([0-9.]+)$/);
    if (labelRel) {
      const base = labels.get(labelRel[1]!) ?? cursor;
      const sign = labelRel[2] === "-=" ? -1 : 1;
      return Math.max(0, base + sign * Number(labelRel[3]));
    }
    return labels.get(trimmed) ?? cursor;
  }

  function addSegment(seg: Segment): void {
    ensureState(seg.target);
    segments.push(seg);
    lastStart = seg.start;
    const end = seg.start + seg.duration;
    if (end > cursor) cursor = end;
    if (end > totalDuration) totalDuration = end;
  }

  function applyAt(t: number): void {
    // Reset each target's evaluated pose to its resting defaults, then layer active/passed segments in order.
    for (const [target, cur] of state) {
      cur.x = DEFAULTS.x;
      cur.y = DEFAULTS.y;
      cur.scaleX = DEFAULTS.scaleX;
      cur.scaleY = DEFAULTS.scaleY;
      cur.rotate = DEFAULTS.rotate;
      cur.opacity = DEFAULTS.opacity;
      // Apply `from` / `fromTo` starting pose before the segment starts.
      for (const seg of segments) {
        if (seg.target !== target) continue;
        if ((seg.mode === "from" || seg.mode === "fromTo") && t < seg.start) {
          for (const ch of CHANNELS) {
            const v = seg.from[ch];
            if (v !== undefined) cur[ch] = v;
          }
        }
      }
    }

    for (const seg of segments) {
      if (t < seg.start) continue;
      const cur = ensureState(seg.target);
      const raw = seg.duration <= 1e-6 ? 1 : Math.max(0, Math.min(1, (t - seg.start) / seg.duration));
      const p = seg.ease(raw);
      for (const ch of CHANNELS) {
        const toV = seg.to[ch];
        const fromV = seg.from[ch];
        if (toV === undefined && fromV === undefined) continue;
        const a = fromV ?? cur[ch];
        const b = toV ?? DEFAULTS[ch];
        cur[ch] = a + (b - a) * p;
      }
    }

    for (const [target, cur] of state) {
      if (isUiNode(target)) {
        let prev = lastApplied.get(target);
        if (!prev) {
          prev = { x: NaN, y: NaN, scaleX: NaN, scaleY: NaN, rotate: NaN, opacity: NaN };
          lastApplied.set(target, prev);
        }
        for (const ch of CHANNELS) {
          const val = cur[ch];
          if (Math.abs(val - prev[ch]) > 1e-5 || Number.isNaN(prev[ch])) {
            prev[ch] = val;
            target.ui.setProp(target, PROP_NAME[ch], String(val));
          }
        }
      } else {
        target({ ...cur });
      }
    }
  }

  function fireCalls(fromT: number, toT: number): void {
    const lo = Math.min(fromT, toT);
    const hi = Math.max(fromT, toT);
    for (const c of calls) {
      if (c.at > lo && c.at <= hi) c.fn();
      else if (fromT < 0 && c.at === 0 && toT >= 0) c.fn();
    }
  }

  const api: UiTimeline = {
    to(target, props, opts = {}, at) {
      const start = resolvePos(at) + (opts.delay ?? 0);
      addSegment({
        target,
        start,
        duration: Math.max(0, opts.duration ?? 0.3),
        ease: resolveEase(opts.ease),
        from: {},
        to: expandProps(props),
        mode: "to",
      });
      return api;
    },
    from(target, props, opts = {}, at) {
      const start = resolvePos(at) + (opts.delay ?? 0);
      const from = expandProps(props);
      const to: Partial<Record<Channel, number>> = {};
      for (const ch of CHANNELS) {
        if (from[ch] !== undefined) to[ch] = DEFAULTS[ch];
      }
      addSegment({
        target,
        start,
        duration: Math.max(0, opts.duration ?? 0.3),
        ease: resolveEase(opts.ease),
        from,
        to,
        mode: "from",
      });
      return api;
    },
    fromTo(target, fromProps, toProps, opts = {}, at) {
      const start = resolvePos(at) + (opts.delay ?? 0);
      addSegment({
        target,
        start,
        duration: Math.max(0, opts.duration ?? 0.3),
        ease: resolveEase(opts.ease),
        from: expandProps(fromProps),
        to: expandProps(toProps),
        mode: "fromTo",
      });
      return api;
    },
    stagger(targets, props, opts = {}, at) {
      const base = resolvePos(at) + (opts.delay ?? 0);
      const offsets = staggerOffsets(targets.length, opts);
      const duration = Math.max(0, opts.duration ?? 0.3);
      const ease = resolveEase(opts.ease);
      const to = expandProps(props);
      let maxEnd = base;
      for (let i = 0; i < targets.length; i++) {
        const start = base + offsets[i]!;
        addSegment({ target: targets[i]!, start, duration, ease, from: {}, to, mode: "to" });
        if (start + duration > maxEnd) maxEnd = start + duration;
      }
      lastStart = base;
      if (maxEnd > cursor) cursor = maxEnd;
      if (maxEnd > totalDuration) totalDuration = maxEnd;
      return api;
    },
    addLabel(name, at) {
      labels.set(name, resolvePos(at));
      return api;
    },
    call(fn, at) {
      const t = resolvePos(at);
      calls.push({ at: t, fn });
      if (t > totalDuration) totalDuration = t;
      return api;
    },
    play() {
      direction = 1;
      isPaused = false;
      return api;
    },
    pause() {
      isPaused = true;
      return api;
    },
    reverse() {
      direction = -1;
      isPaused = false;
      return api;
    },
    seek(time) {
      playhead = Math.max(0, Math.min(totalDuration, time));
      applyAt(playhead);
      prevCycleTime = playhead;
      return api;
    },
    timeScale(next?: number) {
      if (next !== undefined && Number.isFinite(next) && next > 0) scale = next;
      return scale;
    },
    tick(dt) {
      if (isPaused || totalDuration <= 0) return false;
      const step = Math.max(0, dt) * scale * direction;
      const prev = playhead;
      playhead += step;
      let active = true;
      if (direction > 0 && playhead >= totalDuration) {
        if (maxRepeats < 0 || cycle < maxRepeats) {
          cycle += 1;
          if (yoyo) {
            direction = -1;
            playhead = totalDuration - (playhead - totalDuration);
          } else {
            playhead = playhead - totalDuration;
          }
        } else {
          playhead = totalDuration;
          isPaused = true;
          active = false;
        }
      } else if (direction < 0 && playhead <= 0) {
        if (maxRepeats < 0 || cycle < maxRepeats) {
          cycle += 1;
          if (yoyo) {
            direction = 1;
            playhead = -playhead;
          } else {
            playhead = totalDuration + playhead;
          }
        } else {
          playhead = 0;
          isPaused = true;
          active = false;
        }
      }
      fireCalls(prevCycleTime < 0 ? -1 : prev, playhead);
      prevCycleTime = playhead;
      applyAt(playhead);
      return active;
    },
    get duration() {
      return totalDuration;
    },
    get time() {
      return playhead;
    },
    get paused() {
      return isPaused;
    },
  };

  return api;
}
