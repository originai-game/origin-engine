// The few host globals the loaders touch, declared here so the runtime
// type-checks without @types/node (game code never sees them). `bun:test` is
// the vendored bun-types (tsconfig.runtime.json `paths`), the file games see.

declare module "node:module" {
  export function createRequire(url: string): ((id: string) => unknown) & { resolve(id: string): string };
}

declare module "node:child_process" {
  export interface ChildProcess {
    readonly exitCode: number | null;
    readonly stdin: {
      write(data: Uint8Array, done: (error?: Error | null) => void): boolean;
      end(): void;
      on(event: "error", listener: (error: Error) => void): void;
    } | null;
    readonly stderr: { on(event: "data", listener: (data: Uint8Array) => void): void } | null;
    on(event: "error", listener: (error: Error) => void): void;
    once(event: "close", listener: (code: number | null) => void): void;
    on(event: "exit", listener: (code: number | null, signal: string | null) => void): void;
    kill(signal?: string): boolean;
  }
  export function spawn(
    command: string,
    args: string[],
    options: {
      stdio?: readonly ("ignore" | "pipe" | "inherit")[];
      env?: Record<string, string | undefined>;
    },
  ): ChildProcess;
  export function spawnSync(command: string, args: string[], options: { encoding: "utf8"; input?: string; maxBuffer?: number; timeout?: number; cwd?: string; env?: Record<string, string | undefined> }): {
    status: number | null;
    signal: string | null;
    error?: Error;
    stdout: string;
    stderr: string;
  };
}

declare module "node:url" {
  export function pathToFileURL(path: string): URL;
  export function fileURLToPath(url: string | URL): string;
}

declare module "node:timers/promises" {
  export function setImmediate(): Promise<void>;
}

declare module "node:path" {
  export function resolve(...parts: string[]): string;
  export function dirname(path: string): string;
  export function basename(path: string, suffix?: string): string;
  export function join(...parts: string[]): string;
}

declare module "node:fs" {
  export function existsSync(path: string): boolean;
  export function readFileSync(path: string | URL): Uint8Array;
  export function readFileSync(path: string | URL | number, encoding: string): string;
  export function writeFileSync(path: string, data: string | Uint8Array, options?: string | { encoding?: string; mode?: number; flag?: string }): void;
  export function chmodSync(path: string, mode: number): void;
  export function realpathSync(path: string): string;
  export function linkSync(existing: string, path: string): void;
  export function symlinkSync(target: string, path: string): void;
  export function truncateSync(path: string, length?: number): void;
  export function appendFileSync(path: string, data: string): void;
  export function writeSync(fd: number, data: Uint8Array, offset?: number, length?: number): number;
  export function rmSync(path: string, options?: { recursive?: boolean; force?: boolean }): void;
  export function mkdtempSync(prefix: string): string;
  export function mkdirSync(path: string, options?: { recursive?: boolean }): void;
  export const constants: { COPYFILE_FICLONE: number; COPYFILE_FICLONE_FORCE: number };
  export function copyFileSync(from: string, to: string, mode?: number): void;
  export function renameSync(from: string, to: string): void;
  interface Stats { mode: number; mtimeMs: number; ctimeMs: number; ino: number; size: number; isDirectory(): boolean; isFile(): boolean; isSymbolicLink(): boolean }
  export function statSync(path: string): Stats;
  export function lstatSync(path: string): Stats;
  export function watch(path: string, listener: (event: string, file: string | null) => void): { close(): void };
}

declare module "node:os" {
  export const devNull: string;
  export function networkInterfaces(): Record<string, Array<{ address: string; family: string | number; internal: boolean }> | undefined>;
  export function tmpdir(): string;
  export function homedir(): string;
  export function totalmem(): number;
  export function freemem(): number;
}

declare module "node:crypto" {
  export function createHash(algorithm: string): { update(data: Uint8Array | string): { digest(encoding: "hex"): string } };
  export function createHmac(algorithm: string, key: Uint8Array | string): { update(data: Uint8Array | string): { digest(): Uint8Array; digest(encoding: "hex" | "base64" | "base64url"): string } };
  export function randomBytes(size: number): Uint8Array;
  export function timingSafeEqual(a: Uint8Array, b: Uint8Array): boolean;
}

declare module "bun:sqlite" {
  export interface SqliteStatement {
    all(...params: unknown[]): Record<string, unknown>[];
    get(...params: unknown[]): Record<string, unknown> | null;
    run(...params: unknown[]): { changes: number; lastInsertRowid: number | bigint };
    finalize(): void;
  }
  export class Database {
    constructor(filename?: string, options?: { readonly?: boolean; create?: boolean; readwrite?: boolean; strict?: boolean });
    exec(sql: string): void;
    query(sql: string): SqliteStatement;
    prepare(sql: string): SqliteStatement;
    close(throwOnError?: boolean): void;
  }
}

declare module "node:zlib" {
  export function inflateSync(data: Uint8Array): Uint8Array;
  export function deflateSync(data: Uint8Array, options?: { level?: number }): Uint8Array;
  export function brotliCompressSync(data: Uint8Array | string, options?: { params?: Record<number, number> }): Uint8Array;
  export const constants: { BROTLI_PARAM_QUALITY: number; BROTLI_MAX_QUALITY: number; BROTLI_PARAM_SIZE_HINT: number };
}

declare module "node:readline" {
  export function createInterface(options: { input: typeof process.stdin }): AsyncIterable<string>;
}

declare module "node:stream" {
  export class Writable {
    constructor(options: { write(chunk: Uint8Array, encoding: string, done: () => void): void });
  }
}

declare module "node:console" {
  export const Console: {
    new(options: { stdout: import("node:stream").Writable; stderr: import("node:stream").Writable; ignoreErrors: boolean }): typeof globalThis.console;
  };
}

declare module "node:net" {
  interface Socket {
    readonly writableLength: number;
    readonly destroyed: boolean;
    setEncoding(encoding: "utf8"): void;
    setTimeout(ms: number, listener?: () => void): void;
    pause(): void;
    resume(): void;
    on(event: "data", listener: (data: string) => void): void;
    on(event: "error", listener: (error: Error) => void): void;
    on(event: "end" | "close", listener: () => void): void;
    write(data: string): boolean;
    end(data?: string): void;
    destroy(): void;
  }
  export function createConnection(path: string, listener: () => void): Socket;
  export function createServer(listener: (socket: Socket) => void): {
    maxConnections: number;
    listen(path: string, listener: () => void): void;
    on(event: "error", listener: (error: Error) => void): void;
    close(callback?: () => void): void;
  };
}

declare const process: {
  readonly env: Record<string, string | undefined>;
  readonly platform: string;
  readonly arch: string;
  readonly argv: string[];
  readonly execPath: string;
  readonly version: string;
  readonly pid: number;
  /** POSIX only: the user id (0 is root). */
  getuid?(): number;
  readonly ppid: number;
  exitCode?: number;
  exit(code?: number): never;
  cwd(): string;
  chdir(path: string): void;
  on(event: "exit" | "SIGUSR2" | "SIGTERM" | "SIGINT", listener: () => void): unknown;
  off(event: "exit" | "SIGUSR2" | "SIGTERM" | "SIGINT", listener: () => void): unknown;
  readonly stdin: AsyncIterable<Uint8Array>;
  readonly stdout: { write(text: string): boolean };
  readonly stderr: { write(text: string): boolean };
};

declare const Bun: { readonly version: string } | undefined;

interface ImportMeta {
  readonly dir?: string;
  /** bun: whether this module is the process's entry. */
  readonly main?: boolean;
}

declare function atob(data: string): string;
declare function btoa(data: string): string;
