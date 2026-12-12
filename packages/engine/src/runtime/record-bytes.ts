import type { PackedLayoutField } from "../../types/index.d.ts";

// Read from globalThis, not the DOM lib's globals: games import this module
// (through @origingame/engine) and are typechecked with lib ES2022 alone,
// which has no TextEncoder.
const utf8 = globalThis as unknown as {
  TextEncoder: new () => { encode(text: string): Uint8Array };
  TextDecoder: new (label?: string, options?: { fatal?: boolean; ignoreBOM?: boolean }) => { decode(bytes: Uint8Array): string };
};
const utf8in = new utf8.TextEncoder();
const utf8out = new utf8.TextDecoder();
/** Throws on bytes that are not UTF-8 and keeps a leading U+FEFF, as the engine reads text. */
const utf8strict = new utf8.TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

export function fitText(text: string, capacity: number): string {
  if (!Number.isInteger(capacity) || capacity < 0 || capacity > 4096) throw new RangeError("fitText expects 0 to 4096 bytes");
  const bytes = utf8in.encode(text.slice(0, capacity + 1));
  const nul = bytes.indexOf(0);
  let end = Math.min(capacity, nul < 0 ? bytes.length : nul);
  while (end < bytes.length && (bytes[end]! & 0xc0) === 0x80) end--;
  return utf8strict.decode(bytes.subarray(0, end));
}

const LANES: Readonly<Record<string, readonly string[]>> = {
  Vector2: ["x", "y"],
  Vector3: ["x", "y", "z"],
  Quaternion: ["x", "y", "z", "w"],
  Color: ["r", "g", "b"],
};

const ALPHA_LANES: Readonly<Record<string, readonly string[]>> = {
  Vector2: ["x", "y"],
  Vector3: ["x", "y", "z"],
  Quaternion: ["w", "x", "y", "z"],
  Color: ["b", "g", "r"],
};

const ALPHA_OFFSETS: Readonly<Record<string, readonly number[]>> = {
  Vector2: [0, 4],
  Vector3: [0, 4, 8],
  Quaternion: [12, 0, 4, 8],
  Color: [8, 4, 0],
};

/** Bytes of one lane of a list's element kind. */
const LANE_SIZE: Readonly<Record<string, number>> = { f32: 4, f64: 8, u32: 4, i32: 4, handle: 8 };

function readLane(v: DataView, o: number, element: string): number {
  switch (element) {
    case "f32": return v.getFloat32(o, true);
    case "f64": return v.getFloat64(o, true);
    case "u32": return v.getUint32(o, true);
    case "i32": return v.getInt32(o, true);
    default: return v.getUint32(o, true) + v.getUint32(o + 4, true) * 4294967296;
  }
}

function writeLane(v: DataView, o: number, element: string, n: number): void {
  switch (element) {
    case "f32": return v.setFloat32(o, n, true);
    case "f64": return v.setFloat64(o, n, true);
    case "u32": return v.setUint32(o, n, true);
    case "i32": return v.setInt32(o, n, true);
    default:
      v.setUint32(o, n % 4294967296, true);
      v.setUint32(o + 4, Math.floor(n / 4294967296), true);
  }
}

/**
 * What a number too large for a u32 is when it is a handle (`generation << 32 | index`, generations below 2^21): the
 * field type that holds it, as og-runtime's codec says it. Empty for any other number.
 */
function handleHint(n: number): string {
  const word = 4294967296;
  if (!Number.isInteger(n) || n < word || n >= word * 2097152) return "";
  return `: it is a handle (generation ${Math.floor(n / word)}, index ${n % word}), which a u32 field cannot hold; declare the field with the handle's own type, such as ClipAsset() for a clip from og.load.animation or og.anim.clip, Entity() for an entity, Asset() for a loaded asset (each handle type has a field of its name)`;
}

function number(value: unknown, what: string): number {
  if (typeof value !== "number" || !Number.isFinite(value)) throw new Error(`${what} is a number, got ${JSON.stringify(value) ?? String(value)}`);
  return value;
}

/** A plain record, leaving class instances and custom conversions to the reflected path. */
function plain(value: unknown): value is Record<string, unknown> {
  if (typeof value !== "object" || value === null) return false;
  const proto = Object.getPrototypeOf(value);
  return (proto === Object.prototype || proto === null) && (value as { toJSON?: unknown }).toJSON === undefined;
}

function finiteNumber(value: unknown): value is number {
  return typeof value === "number" && value - value === 0;
}

/** Whether `value` is a lane of a list of `element`s as the engine takes it. */
function laneValue(value: unknown, element: string): value is number {
  if (!finiteNumber(value)) return false;
  switch (element) {
    case "f32": case "f64": return true;
    case "u32": return Number.isInteger(value) && value >= 0 && value <= 4294967295;
    case "i32": return Number.isInteger(value) && value >= -2147483648 && value <= 2147483647;
    default: return Number.isSafeInteger(value) && value >= 0;
  }
}

/** A list element checked as the engine's packed layout checks it; throws what it refuses. */
function listElement(value: unknown, element: string, i: number): number {
  const n = number(value, `element ${i}`);
  const whole = (lo: number, hi: number, what: string) => {
    if (!Number.isInteger(n) || n < lo || n > hi) throw new Error(`element ${i}: ${n} is not ${what}${element === "u32" ? handleHint(n) : ""}`);
  };
  if (element === "u32") whole(0, 4294967295, "a u32");
  else if (element === "i32") whole(-2147483648, 2147483647, "an i32");
  else if (element === "handle") whole(0, 9007199254740991, "a handle");
  return n;
}

function decodePackedField(v: DataView, bytes: Uint8Array, f: PackedLayoutField, component: boolean): unknown {
  const o = f.offset;
  switch (f.kind) {
    case "f32": return v.getFloat32(o, true);
    case "f64": return v.getFloat64(o, true);
    case "u32": return v.getUint32(o, true);
    case "i32": return v.getInt32(o, true);
    case "bool": return bytes[o] !== 0;
    case "handle": return readLane(v, o, "handle");
    case "enum": {
      const i = v.getUint32(o, true);
      return f.variants?.[i] ?? i;
    }
    case "str": {
      const stop = o + f.size;
      let end = o;
      let ascii = true;
      for (; end < stop; end++) {
        const c = bytes[end]!;
        if (c === 0) break;
        if (c > 127) ascii = false;
      }
      if (ascii) return String.fromCharCode.apply(null, bytes.subarray(o, end) as unknown as number[]);
      if (!component) return utf8out.decode(bytes.subarray(o, end));
      try {
        return utf8strict.decode(bytes.slice(o, end));
      } catch {
        return undefined;
      }
    }
    case "Matrix4": {
      const elements: number[] = [];
      for (let i = 0; i < 16; i++) elements.push(v.getFloat32(o + i * 4, true));
      return { elements };
    }
    case "list": {
      const element = f.element ?? "f32";
      const lane = LANE_SIZE[element] ?? 4;
      const n = readLane(v, o, element);
      const cap = f.capacity ?? 0;
      const count = component
        ? (Number.isInteger(n) && n >= 0 && n <= cap ? n : 0)
        : Math.min(n, cap);
      const out: number[] = [];
      for (let i = 0; i < count; i++) out.push(readLane(v, o + lane * (i + 1), element));
      return component ? out : Object.freeze(out);
    }
    case "Vector2":
    case "Vector3":
    case "Quaternion":
    case "Color": {
      const out: Record<string, number> = {};
      if (component) {
        const keys = ALPHA_LANES[f.kind]!;
        const offs = ALPHA_OFFSETS[f.kind]!;
        for (let i = 0; i < keys.length; i++) out[keys[i]!] = v.getFloat32(o + offs[i]!, true);
      } else {
        const keys = LANES[f.kind]!;
        for (let i = 0; i < keys.length; i++) out[keys[i]!] = v.getFloat32(o + i * 4, true);
      }
      return out;
    }
    case "ease":
    default:
      return undefined;
  }
}

function encodePackedField(v: DataView, bytes: Uint8Array, f: PackedLayoutField, value: unknown, strict: boolean): boolean {
  const o = f.offset;
  switch (f.kind) {
    case "f32":
      if (strict) { v.setFloat32(o, number(value, "the value"), true); return true; }
      if (!finiteNumber(value)) return false;
      v.setFloat32(o, value, true);
      return true;
    case "f64":
      if (strict) { v.setFloat64(o, number(value, "the value"), true); return true; }
      if (!finiteNumber(value)) return false;
      v.setFloat64(o, value, true);
      return true;
    case "u32":
      if (strict) {
        const n = number(value, "the value");
        if (!Number.isInteger(n) || n < 0 || n > 4294967295) throw new Error(`${n} is not a u32${handleHint(n)}`);
        v.setUint32(o, n, true);
        return true;
      }
      if (!laneValue(value, "u32")) return false;
      v.setUint32(o, value, true);
      return true;
    case "i32":
      if (strict) {
        const n = number(value, "the value");
        if (!Number.isInteger(n) || n < -2147483648 || n > 2147483647) throw new Error(`${n} is not an i32`);
        v.setInt32(o, n, true);
        return true;
      }
      if (!laneValue(value, "i32")) return false;
      v.setInt32(o, value, true);
      return true;
    case "bool":
      if (strict) {
        if (value !== null && value !== undefined && typeof value !== "boolean") throw new Error(`expected true or false, got ${JSON.stringify(value)}`);
        bytes[o] = value === true ? 1 : 0;
        return true;
      }
      if (typeof value !== "boolean") return false;
      bytes[o] = value ? 1 : 0;
      return true;
    case "handle":
      if (strict) {
        const n = number(value, "a handle");
        if (!Number.isInteger(n) || n < 0 || n >= 9007199254740992) throw new Error(`${n} is not a handle`);
        writeLane(v, o, "handle", n);
        return true;
      }
      if (!laneValue(value, "handle")) return false;
      writeLane(v, o, "handle", value);
      return true;
    case "enum": {
      const variants = f.variants ?? [];
      if (strict) {
        let i: number;
        if (value === null || value === undefined) i = 0;
        else if (typeof value === "string") {
          i = variants.indexOf(value);
          if (i < 0) throw new Error(`'${value}' is not one of ${JSON.stringify(variants)}`);
        } else {
          i = number(value, "an enum index");
          if (!Number.isInteger(i) || i < 0 || i >= variants.length) throw new Error(`enum index ${i}, but there are ${variants.length} variants`);
        }
        v.setUint32(o, i, true);
        return true;
      }
      const i = typeof value === "string" ? variants.indexOf(value) : Number.isInteger(value) ? (value as number) : -1;
      if (i < 0 || i >= variants.length) return false;
      v.setUint32(o, i, true);
      return true;
    }
    case "str":
      if (strict) {
        if (value !== null && value !== undefined && typeof value !== "string") throw new Error(`expected a string, got ${JSON.stringify(value)}`);
        const text = (value ?? "") as string;
        const encoded = utf8in.encode(text);
        if (encoded.length > f.size) {
          const shown = [...text].slice(0, 24).join("");
          const more = shown.length < text.length ? "..." : "";
          const fix = encoded.length <= 4096
            ? `shorten the text, or declare the field str(${encoded.length}) or larger`
            : "shorten the text: a string field holds at most 4096 bytes";
          throw new Error(`'${shown}${more}' is ${encoded.length} bytes of UTF-8 and the field holds ${f.size}: ${fix}`);
        }
        if (encoded.includes(0)) throw new Error("a string field cannot hold a NUL character (\\0)");
        bytes.fill(0, o, o + f.size);
        bytes.set(encoded, o);
        return true;
      }
      if (typeof value !== "string" || value.length > f.size) return false;
      {
        let i = 0;
        for (; i < value.length; i++) {
          const c = value.charCodeAt(i);
          if (c === 0) return false;
          if (c > 127) break;
          bytes[o + i] = c;
        }
        if (i < value.length) {
          const wellFormed = (value as { isWellFormed?: () => boolean }).isWellFormed;
          if (typeof wellFormed !== "function" || !wellFormed.call(value) || value.includes("\0")) return false;
          const encoded = utf8in.encode(value);
          if (encoded.length > f.size) return false;
          bytes.set(encoded, o);
          i = encoded.length;
        }
        bytes.fill(0, o + i, o + f.size);
      }
      return true;
    case "Matrix4":
      if (strict) {
        const elements = (value as { elements?: unknown } | null)?.elements;
        if (!Array.isArray(elements) || elements.length !== 16) throw new Error(`expected { elements: [16 numbers] }, got ${JSON.stringify(value)}`);
        const lanes = elements.map((e) => number(e, "an element"));
        for (let i = 0; i < 16; i++) v.setFloat32(o + i * 4, lanes[i]!, true);
        return true;
      }
      if (!plain(value)) return false;
      {
        const elements = value.elements;
        if (!Array.isArray(elements) || elements.length !== 16 || !elements.every(finiteNumber)) return false;
        for (let i = 0; i < 16; i++) v.setFloat32(o + i * 4, elements[i]!, true);
      }
      return true;
    case "list": {
      const element = f.element ?? "f32";
      const capacity = f.capacity ?? 0;
      const lane = LANE_SIZE[element] ?? 4;
      if (strict) {
        const items = value === null || value === undefined ? [] : value;
        if (!Array.isArray(items)) throw new Error(`a list is written whole, as an array, got ${JSON.stringify(value)}`);
        if (items.length > capacity) {
          const kind = element === "handle" ? "Asset" : element;
          throw new Error(`${items.length} elements and the field holds ${capacity}: remove ${items.length - capacity}, or declare the field list(${kind}(), ${items.length}) or larger`);
        }
        const lanes = items.map((x, i) => listElement(x, element, i));
        bytes.fill(0, o, o + f.size);
        writeLane(v, o, element, lanes.length);
        for (let i = 0; i < lanes.length; i++) writeLane(v, o + lane * (i + 1), element, lanes[i]!);
        return true;
      }
      if (!Array.isArray(value) || value.length > capacity) return false;
      bytes.fill(0, o, o + f.size);
      writeLane(v, o, element, value.length);
      for (let i = 0; i < value.length; i++) {
        const x: unknown = value[i];
        if (!laneValue(x, element)) return false;
        writeLane(v, o + lane * (i + 1), element, x);
      }
      return true;
    }
    case "Vector2":
    case "Vector3":
    case "Quaternion":
    case "Color": {
      const keys = LANES[f.kind]!;
      if (strict) {
        if (typeof value !== "object" || value === null) throw new Error(`expected { ${keys.join(", ")} }, got ${JSON.stringify(value)}`);
        const lanes = keys.map((k) => number((value as Record<string, unknown>)[k] ?? null, k));
        for (let i = 0; i < lanes.length; i++) v.setFloat32(o + i * 4, lanes[i]!, true);
        return true;
      }
      if (!plain(value)) return false;
      for (let i = 0; i < keys.length; i++) {
        const x = value[keys[i]!];
        if (!finiteNumber(x)) return false;
        v.setFloat32(o + i * 4, x, true);
      }
      return true;
    }
    case "ease":
      if (strict) throw new Error("ease fields must use the reflected path, not packed resource bytes");
      return false;
    default:
      if (strict) throw new Error(`unsupported packed field kind '${f.kind}'`);
      return false;
  }
}

function decodeField(v: DataView, bytes: Uint8Array, f: PackedLayoutField): unknown {
  return decodePackedField(v, bytes, f, false);
}

function encodeField(v: DataView, bytes: Uint8Array, f: PackedLayoutField, value: unknown): void {
  encodePackedField(v, bytes, f, value, true);
}

function decodeComponentField(v: DataView, bytes: Uint8Array, f: PackedLayoutField): unknown {
  return decodePackedField(v, bytes, f, true);
}

function encodeComponentField(v: DataView, bytes: Uint8Array, f: PackedLayoutField, value: unknown): boolean {
  return encodePackedField(v, bytes, f, value, false);
}

export { decodeField, encodeField, decodeComponentField, encodeComponentField, plain };
