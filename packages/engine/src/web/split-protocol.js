// The split-wasm placeholder protocol (docs/web-export.md §Modules), one
// module both readers share: the engine Worker's loader (src/web/split.ts)
// and the lanes pool Workers' installer (scripts/og-pool-split.js, copied
// beside wasm-bindgen-rayon's Worker helper by scripts/rayon-worker.sh,
// which imports this file beside itself). A split primary imports a
// placeholder for each function a module holds (namespace
// `placeholder.<module>`, field the function's slot in the primary's
// placeholder table, exported as `%table_<n>` beside the function table
// `%table`); a module, once instantiated against the primary's exports,
// writes its functions into those slots. A placeholder called before its
// module arrived loads the module there and then (`load`) and calls the
// function it stood for in `table`, so a module that loads late changes no
// result: the split moves code, never what it does.

/** The primary's exports of the placeholders' tables (wasm-split's name, with scripts/wasm-split.ts's export prefix `%`). */
export const PLACEHOLDERS = /^%table_\d+$/;
/** The namespace a split primary imports a module's placeholders under. */
export const NAMESPACE = "placeholder.";

/** The placeholder table of a split primary's exports, or null for an unsplit wasm. */
export function placeholderTable(exports) {
  for (const [k, v] of Object.entries(exports)) if (PLACEHOLDERS.test(k) && v instanceof WebAssembly.Table) return v;
  return null;
}

/**
 * The placeholder namespace of module `name`: each field (a slot) loads the
 * module (`load`) and calls the slot's function in `table`. The functions
 * made are kept, so the same slot answers the same function.
 */
export function placeholderNamespace(name, load, table) {
  const fns = new Map();
  return new Proxy(
    {},
    {
      get(_t, slot) {
        if (typeof slot !== "string") return undefined;
        let f = fns.get(slot);
        if (!f) {
          const index = Number(slot);
          f = (...args) => {
            load(name);
            return table().get(index)(...args);
          };
          fns.set(slot, f);
        }
        return f;
      },
    },
  );
}

/**
 * `given` (an instantiate call's imports, or undefined) with the placeholder
 * namespaces a split primary asks for added; everything else as given.
 */
export function withPlaceholderNamespaces(given, load, table) {
  const base = given ?? {};
  const spaces = new Map();
  return new Proxy(base, {
    get(t, key) {
      if (typeof key === "string" && !(key in t) && key.startsWith(NAMESPACE)) {
        let ns = spaces.get(key);
        if (!ns) spaces.set(key, (ns = placeholderNamespace(key.slice(NAMESPACE.length), load, table)));
        return ns;
      }
      return Reflect.get(t, key);
    },
  });
}

/** Where module `name`'s file is: `files[name]`, else `modules/<name>.wasm`, under `base`. */
export function moduleUrl(name, files, base) {
  return new URL(files[name] ?? `modules/${name}.wasm`, base);
}

const SHA256_K = new Uint32Array([
  0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
  0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
  0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
  0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
  0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
  0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
  0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
  0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
]);

/** Synchronous SHA-256 hex digest (FIPS 180-4) for synchronous Worker/pool wasm module verification. */
function sha256Hex(source) {
  const bytes = ArrayBuffer.isView(source)
    ? new Uint8Array(source.buffer, source.byteOffset, source.byteLength)
    : new Uint8Array(source);
  const len = bytes.length;
  const total = ((len + 9 + 63) & ~63);
  const buf = new Uint8Array(total);
  buf.set(bytes);
  buf[len] = 0x80;
  const view = new DataView(buf.buffer);
  const hi = Math.floor((len * 8) / 0x100000000);
  const lo = (len * 8) >>> 0;
  view.setUint32(total - 8, hi, false);
  view.setUint32(total - 4, lo, false);
  let h0 = 0x6a09e667, h1 = 0xbb67ae85, h2 = 0x3c6ef372, h3 = 0xa54ff53a;
  let h4 = 0x510e527f, h5 = 0x9b05688c, h6 = 0x1f83d9ab, h7 = 0x5be0cd19;
  const w = new Uint32Array(64);
  for (let off = 0; off < total; off += 64) {
    for (let i = 0; i < 16; i++) w[i] = view.getUint32(off + i * 4, false);
    for (let i = 16; i < 64; i++) {
      const s0 = ((w[i - 15] >>> 7) | (w[i - 15] << 25)) ^ ((w[i - 15] >>> 18) | (w[i - 15] << 14)) ^ (w[i - 15] >>> 3);
      const s1 = ((w[i - 2] >>> 17) | (w[i - 2] << 15)) ^ ((w[i - 2] >>> 19) | (w[i - 2] << 13)) ^ (w[i - 2] >>> 10);
      w[i] = (w[i - 16] + s0 + w[i - 7] + s1) >>> 0;
    }
    let a = h0, b = h1, c = h2, d = h3, e = h4, f = h5, g = h6, h = h7;
    for (let i = 0; i < 64; i++) {
      const S1 = ((e >>> 6) | (e << 26)) ^ ((e >>> 11) | (e << 21)) ^ ((e >>> 25) | (e << 7));
      const ch = (e & f) ^ (~e & g);
      const t1 = (h + S1 + ch + SHA256_K[i] + w[i]) >>> 0;
      const S0 = ((a >>> 2) | (a << 30)) ^ ((a >>> 13) | (a << 19)) ^ ((a >>> 22) | (a << 10));
      const maj = (a & b) ^ (a & c) ^ (b & c);
      const t2 = (S0 + maj) >>> 0;
      h = g; g = f; f = e; e = (d + t1) >>> 0;
      d = c; c = b; b = a; a = (t1 + t2) >>> 0;
    }
    h0 = (h0 + a) >>> 0; h1 = (h1 + b) >>> 0; h2 = (h2 + c) >>> 0; h3 = (h3 + d) >>> 0;
    h4 = (h4 + e) >>> 0; h5 = (h5 + f) >>> 0; h6 = (h6 + g) >>> 0; h7 = (h7 + h) >>> 0;
  }
  return [h0, h1, h2, h3, h4, h5, h6, h7].map((x) => x.toString(16).padStart(8, "0")).join("");
}

/** Verifies `bytes` against a 64-hex-char SHA-256 digest when `expectedHex` is provided. */
export function verifySha256Hex(bytes, expectedHex, label) {
  if (!expectedHex) return;
  const want = expectedHex.toLowerCase();
  if (!/^[0-9a-f]{64}$/.test(want)) throw new Error(`${label}: invalid sha256 pin '${expectedHex}'`);
  const actual = sha256Hex(bytes);
  if (actual !== want) throw new Error(`${label}: sha256 mismatch (got ${actual}, expected ${want})`);
}
