/** Semantic or rarity colour tone accepted by `RichSpan` and `<tone>` rich markup tags. */
export type RichTone =
  | "fg"
  | "muted"
  | "accent"
  | "success"
  | "warn"
  | "danger"
  | "info"
  | "gold"
  | "common"
  | "uncommon"
  | "rare"
  | "epic"
  | "legendary"
  | "mythic";

/** Per-character kinetic animation effect accepted by `RichSpan` and rich markup tags. */
export type RichCharFx = "wave" | "shake" | "jitter" | "pop" | "rainbow";

/** One run of a RichText: words in one style, an icon, a key prompt, or a glossary keyword. */
export interface RichSpan {
  /** Its words (empty with `icon` or `action` alone). */
  text?: string | undefined;
  /** Its colour: `fg`, `muted`, `accent`, `success`, `warn`, `danger`, `info`, `gold`, or a rarity (`common` … `mythic`); `fg` (the default) reads in the ground's ink, and a keyword defaults to `accent`. */
  tone?: RichTone | undefined;
  /** Arbitrary hex colour (e.g. `#ffaa00`) from `<c=#ffaa00>` markup. */
  color?: string | undefined;
  /** Its words in bold. Default false; a keyword is semi-bold unless this is `false`. */
  bold?: boolean | undefined;
  /** Its words in italics (not a keyword's). Default false. */
  italic?: boolean | undefined;
  /** Its words underlined (`<u>`). Default false. */
  underline?: boolean | undefined;
  /** Its words struck through (`<s>`). Default false. */
  strike?: boolean | undefined;
  /** Per-character kinetic effect (`wave`, `shake`, `jitter`, `pop`, `rainbow`). */
  charFx?: RichCharFx | undefined;
  /** An atlas icon drawn inline, one em square, before the words. */
  icon?: string | undefined;
  /** An inline input keycap prompt (`<key=action/>`). */
  action?: string | undefined;
  /** A keyword the game explains: underlined, focusable, and its `gloss` shown in a tooltip on hover or focus. Its words are `text` when given, else the keyword. */
  keyword?: string | undefined;
  /** What the keyword means (Burn: 4 damage a second for 3 s). */
  gloss?: string | undefined;
  /** When true, RichText preserves exact whitespace without inserting automatic inter-span spaces. */
  noSpace?: boolean | undefined;
}

/** Typewriter pause marker emitted by `<pause=s/>` in rich markup. */
export interface RichPause {
  /** Character index where the pause fires. */
  at: number;
  /** Pause duration in seconds. */
  seconds: number;
}

/** Typewriter speed multiplier marker emitted by `<speed=k>` in rich markup. */
export interface RichSpeed {
  /** Character index where the speed multiplier takes effect. */
  at: number;
  /** Typewriter rate multiplier (`1` = normal). */
  scale: number;
}

/** Parsed result of `parseRichMarkup`, containing styled spans and typewriter timing cues. */
export interface ParsedRichMarkup {
  /** Ordered styled text, icon, keycap, and keyword spans. */
  spans: RichSpan[];
  /** Character-indexed pauses emitted by `<pause=s/>` tags. */
  pauses: RichPause[];
  /** Character-indexed speed multipliers emitted by `<speed=k>` tags. */
  speeds: RichSpeed[];
  /** Total visible character count across all spans. */
  totalChars: number;
  /** Flattened plain-text string with markup tags stripped. */
  plainText: string;
}

const VALID_TONES = new Set<string>([
  "fg",
  "muted",
  "accent",
  "success",
  "warn",
  "danger",
  "info",
  "gold",
  "common",
  "uncommon",
  "rare",
  "epic",
  "legendary",
  "mythic",
]);

const VALID_FX = new Set<string>(["wave", "shake", "jitter", "pop", "rainbow"]);

interface MarkupState {
  bold: boolean;
  italic: boolean;
  underline: boolean;
  strike: boolean;
  tone?: RichTone | undefined;
  color?: string | undefined;
  charFx?: RichCharFx | undefined;
  speed: number;
}

function defaultState(): MarkupState {
  return {
    bold: false,
    italic: false,
    underline: false,
    strike: false,
    speed: 1,
  };
}

/**
 * Parses inline game dialogue/card markup into structured `RichSpan`s plus
 * typewriter pause/speed schedules:
 * `<b>`, `<i>`, `<u>`, `<s>`, `<c=tone|#hex>`, `<wave>`, `<shake>`, `<jitter>`,
 * `<pop>`, `<rainbow>`, `<icon=name/>`, `<key=action/>`, `<kw=Name gloss="tooltip text">`,
 * `<pause=s/>`, and `<speed=k>`.
 */
export function parseRichMarkup(markup: string): ParsedRichMarkup {
  const spans: RichSpan[] = [];
  const pauses: RichPause[] = [];
  const speeds: RichSpeed[] = [];
  const stack: Array<{ tag: string; prev: MarkupState }> = [];
  let state: MarkupState = defaultState();
  let plain = "";
  let totalChars = 0;

  const pushText = (raw: string) => {
    if (!raw) return;
    const span: RichSpan = { text: raw, noSpace: true };
    if (state.bold) span.bold = true;
    if (state.italic) span.italic = true;
    if (state.underline) span.underline = true;
    if (state.strike) span.strike = true;
    if (state.tone) span.tone = state.tone;
    if (state.color) span.color = state.color;
    if (state.charFx) span.charFx = state.charFx;
    spans.push(span);
    plain += raw;
    totalChars += Array.from(raw).length;
  };

  let i = 0;
  const n = markup.length;
  while (i < n) {
    const lt = markup.indexOf("<", i);
    if (lt < 0) {
      pushText(markup.slice(i));
      break;
    }
    if (lt > i) {
      pushText(markup.slice(i, lt));
    }
    const gt = markup.indexOf(">", lt + 1);
    if (gt < 0) {
      pushText(markup.slice(lt));
      break;
    }
    const rawTag = markup.slice(lt + 1, gt).trim();
    if (!rawTag) {
      pushText("<>");
      i = gt + 1;
      continue;
    }

    // Closing tag `</tag>`
    if (rawTag.startsWith("/")) {
      const closeName = rawTag.slice(1).trim().toLowerCase();
      let matched = -1;
      for (let k = stack.length - 1; k >= 0; k--) {
        if (stack[k]!.tag === closeName) {
          matched = k;
          break;
        }
      }
      if (matched >= 0) {
        const prevSpeed = state.speed;
        state = { ...stack[matched]!.prev };
        stack.length = matched;
        if (state.speed !== prevSpeed) {
          speeds.push({ at: totalChars, scale: state.speed });
        }
      }
      i = gt + 1;
      continue;
    }

    const selfClosing = rawTag.endsWith("/");
    const body = (selfClosing ? rawTag.slice(0, -1) : rawTag).trim();
    const spaceIdx = body.search(/\s/);
    const head = spaceIdx >= 0 ? body.slice(0, spaceIdx) : body;
    const attrs = spaceIdx >= 0 ? body.slice(spaceIdx + 1).trim() : "";
    const eqIdx = head.indexOf("=");
    const tag = (eqIdx >= 0 ? head.slice(0, eqIdx) : head).toLowerCase();
    const arg = eqIdx >= 0 ? head.slice(eqIdx + 1).trim().replace(/^["']|["']$/g, "") : "";

    if (tag === "pause") {
      const sec = Number.parseFloat(arg);
      if (Number.isFinite(sec) && sec > 0) {
        pauses.push({ at: totalChars, seconds: sec });
      }
      i = gt + 1;
      continue;
    }

    if (tag === "icon" && arg) {
      const span: RichSpan = { icon: arg, noSpace: true };
      if (state.tone) span.tone = state.tone;
      if (state.color) span.color = state.color;
      spans.push(span);
      totalChars += 1;
      i = gt + 1;
      continue;
    }

    if (tag === "key" && arg) {
      spans.push({ action: arg, noSpace: true });
      totalChars += 1;
      i = gt + 1;
      continue;
    }

    if (tag === "kw" && arg) {
      const glossMatch = attrs.match(/gloss\s*=\s*(?:"([^"]*)"|'([^']*)'|(\S+))/i);
      const gloss = glossMatch?.[1] ?? glossMatch?.[2] ?? glossMatch?.[3];
      let text = arg;
      let nextIdx = gt + 1;
      if (!selfClosing) {
        const closeTag = "</kw>";
        const closePos = markup.toLowerCase().indexOf(closeTag, nextIdx);
        if (closePos >= 0) {
          const inner = markup.slice(nextIdx, closePos);
          if (inner) text = inner;
          nextIdx = closePos + closeTag.length;
        }
      }
      const span: RichSpan = {
        keyword: arg,
        text,
        gloss,
        noSpace: true,
      };
      if (state.tone) span.tone = state.tone;
      if (state.color) span.color = state.color;
      if (state.charFx) span.charFx = state.charFx;
      spans.push(span);
      plain += text;
      totalChars += Array.from(text).length;
      i = nextIdx;
      continue;
    }

    if (tag === "b" || tag === "i" || tag === "u" || tag === "s") {
      stack.push({ tag, prev: { ...state } });
      if (tag === "b") state.bold = true;
      if (tag === "i") state.italic = true;
      if (tag === "u") state.underline = true;
      if (tag === "s") state.strike = true;
      i = gt + 1;
      continue;
    }

    if (tag === "c" && arg) {
      stack.push({ tag: "c", prev: { ...state } });
      if (VALID_TONES.has(arg)) {
        state.tone = arg as RichTone;
        state.color = undefined;
      } else if (/^#[0-9a-fA-F]{3,8}$/.test(arg)) {
        state.color = arg;
        state.tone = undefined;
      }
      i = gt + 1;
      continue;
    }

    if (VALID_FX.has(tag)) {
      stack.push({ tag, prev: { ...state } });
      state.charFx = tag as RichCharFx;
      i = gt + 1;
      continue;
    }

    if (tag === "speed" && arg) {
      const k = Number.parseFloat(arg);
      if (Number.isFinite(k) && k > 0) {
        stack.push({ tag: "speed", prev: { ...state } });
        state.speed = Math.max(0.1, Math.min(20, k));
        speeds.push({ at: totalChars, scale: state.speed });
      }
      i = gt + 1;
      continue;
    }

    // Unknown tag: keep literal text so authoring errors never silently drop words.
    pushText(markup.slice(lt, gt + 1));
    i = gt + 1;
  }

  return { spans, pauses, speeds, totalChars, plainText: plain };
}
