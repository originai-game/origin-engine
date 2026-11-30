// Zero-trust runtime validator for contract inputs, outputs, notices, and DB columns.

import type { AnySchema, SchemaNode } from "../server-schema.ts";
import { ServerError } from "./error.ts";

const I32_MIN = -2147483648;
const I32_MAX = 2147483647;
const U32_MAX = 4294967295;
const MAX_DEPTH = 64;

function isPlainObject(v: unknown): v is Record<string, unknown> {
  if (typeof v !== "object" || v === null || Array.isArray(v) || ArrayBuffer.isView(v)) return false;
  const proto = Object.getPrototypeOf(v);
  return proto === Object.prototype || proto === null;
}

function fail(path: string, message: string): never {
  throw new ServerError("invalid", `${path}: ${message}`);
}

/** Validates `value` against `schema` and returns a clean, cloned value. Throws ServerError("invalid"). */
export function validateValue<T>(schema: SchemaNode<T>, value: unknown, path = "input", depth = 0): T {
  if (depth > MAX_DEPTH) fail(path, `nesting exceeds ${MAX_DEPTH}`);
  const s = schema as AnySchema;
  switch (s.$ogSchema) {
    case "bool":
      if (typeof value !== "boolean") fail(path, "expected boolean");
      return value as unknown as T;

    case "i32": {
      if (typeof value !== "number" || !Number.isInteger(value) || value < I32_MIN || value > I32_MAX) {
        fail(path, "expected 32-bit signed integer");
      }
      if (s.min !== undefined && value < s.min) fail(path, `must be >= ${s.min}`);
      if (s.max !== undefined && value > s.max) fail(path, `must be <= ${s.max}`);
      return value as unknown as T;
    }

    case "u32": {
      if (typeof value !== "number" || !Number.isInteger(value) || value < 0 || value > U32_MAX) {
        fail(path, "expected 32-bit unsigned integer");
      }
      if (s.min !== undefined && value < s.min) fail(path, `must be >= ${s.min}`);
      if (s.max !== undefined && value > s.max) fail(path, `must be <= ${s.max}`);
      return value as unknown as T;
    }

    case "int": {
      if (typeof value !== "number" || !Number.isSafeInteger(value)) {
        fail(path, "expected safe integer");
      }
      if (s.min !== undefined && value < s.min) fail(path, `must be >= ${s.min}`);
      if (s.max !== undefined && value > s.max) fail(path, `must be <= ${s.max}`);
      return value as unknown as T;
    }

    case "f64": {
      if (typeof value !== "number" || !Number.isFinite(value)) {
        fail(path, "expected finite number");
      }
      if (s.min !== undefined && value < s.min) fail(path, `must be >= ${s.min}`);
      if (s.max !== undefined && value > s.max) fail(path, `must be <= ${s.max}`);
      return value as unknown as T;
    }

    case "str": {
      if (typeof value !== "string") fail(path, "expected string");
      if (s.min !== undefined && value.length < s.min) fail(path, `length must be >= ${s.min}`);
      if (value.length > s.max) fail(path, `length exceeds ${s.max}`);
      if (s.pattern !== undefined) {
        const re = new RegExp(s.pattern);
        if (!re.test(value)) fail(path, `does not match pattern ${s.pattern}`);
      }
      return value as unknown as T;
    }

    case "bytes": {
      if (!(value instanceof Uint8Array)) fail(path, "expected Uint8Array");
      if (value.byteLength > s.max) fail(path, `byte length exceeds ${s.max}`);
      return new Uint8Array(value) as unknown as T;
    }

    case "literal":
      if (value !== s.value) fail(path, `expected ${JSON.stringify(s.value)}`);
      return value as unknown as T;

    case "enum":
      if (typeof value !== "string" || !s.values.includes(value)) {
        fail(path, `expected one of ${s.values.join(", ")}`);
      }
      return value as unknown as T;

    case "optional":
      if (value === undefined) return undefined as unknown as T;
      return validateValue(s.inner, value, path, depth + 1) as unknown as T;

    case "nullable":
      if (value === null) return null as unknown as T;
      return validateValue(s.inner, value, path, depth + 1) as unknown as T;

    case "array": {
      if (!Array.isArray(value)) fail(path, "expected array");
      if (s.min !== undefined && value.length < s.min) fail(path, `length must be >= ${s.min}`);
      if (value.length > s.max) fail(path, `length exceeds ${s.max}`);
      const out = new Array(value.length);
      for (let i = 0; i < value.length; i++) {
        out[i] = validateValue(s.item, value[i], `${path}[${i}]`, depth + 1);
      }
      return out as unknown as T;
    }

    case "object": {
      if (!isPlainObject(value)) fail(path, "expected object");
      const allowed = new Set(Object.keys(s.fields));
      for (const k of Object.keys(value)) {
        if (!allowed.has(k)) fail(`${path}.${k}`, "unknown field");
      }
      const out: Record<string, unknown> = {};
      for (const [k, fieldSchema] of Object.entries(s.fields)) {
        const v = value[k];
        if (v === undefined && (fieldSchema as AnySchema).$ogSchema === "optional") {
          continue;
        }
        out[k] = validateValue(fieldSchema, v, `${path}.${k}`, depth + 1);
      }
      return out as unknown as T;
    }

    case "record": {
      if (!isPlainObject(value)) fail(path, "expected record object");
      const keys = Object.keys(value);
      if (keys.length > s.maxKeys) fail(path, `key count exceeds ${s.maxKeys}`);
      const out: Record<string, unknown> = {};
      for (const k of keys) {
        if (k.length > s.maxKeyLength) fail(`${path}.${k}`, `key length exceeds ${s.maxKeyLength}`);
        out[k] = validateValue(s.value, value[k], `${path}.${k}`, depth + 1);
      }
      return out as unknown as T;
    }

    default:
      fail(path, `unsupported schema kind '${String((schema as { $ogSchema?: unknown }).$ogSchema)}'`);
  }
}
