// Event-driven directory watcher with debounce and graceful fallback polling.
import { existsSync, watch } from "node:fs";
import { sep } from "node:path";

interface DirWatcher {
  close(): void;
  on?(event: string, listener: () => void): void;
}

const watchRecursive = watch as unknown as (
  path: string,
  options: { recursive?: boolean },
  listener: (event: string, filename: string | null) => void,
) => DirWatcher;

export interface WatchOptions {
  /** Debounce window in milliseconds before invoking `onDirty` (default 40 ms). */
  readonly debounceMs?: number;
  /** Fallback interval in milliseconds when `fs.watch` is unavailable (default 1000 ms). */
  readonly fallbackMs?: number;
  /** Optional predicate to ignore noisy relative paths (forward-slash separated). */
  readonly ignore?: (relPath: string) => boolean;
}

const DEFAULT_IGNORED = new Set([".git", ".og", "node_modules", "target", "cooked", "og-out", "dist"]);

export function defaultIgnorePath(relPath: string): boolean {
  const parts = relPath.split("/");
  return parts.some((p) => p.startsWith(".") || DEFAULT_IGNORED.has(p));
}

/**
 * Watch `dirs` recursively with OS file events (`fs.watch`) and call `onDirty`
 * after `debounceMs` of quiet. Falls back to a low-frequency timer only if
 * `fs.watch` cannot be installed on a directory. Returns a cleanup handle.
 */
export function watchDirs(
  dirs: readonly string[],
  onDirty: () => void,
  options: WatchOptions = {},
): () => void {
  const debounceMs = options.debounceMs ?? 40;
  const fallbackMs = options.fallbackMs ?? 1000;
  const ignore = options.ignore ?? defaultIgnorePath;
  const watchers: DirWatcher[] = [];
  let timer: ReturnType<typeof setTimeout> | null = null;
  let fallback: ReturnType<typeof setInterval> | null = null;
  let closed = false;

  const schedule = () => {
    if (closed) return;
    if (timer !== null) clearTimeout(timer);
    timer = setTimeout(() => {
      timer = null;
      if (!closed) onDirty();
    }, debounceMs);
  };

  let needsFallback = false;
  for (const dir of dirs) {
    if (!existsSync(dir)) {
      needsFallback = true;
      continue;
    }
    try {
      const w = watchRecursive(dir, { recursive: true }, (_event, filename) => {
        if (typeof filename === "string" && filename.length > 0) {
          const normalized = filename.split(sep).join("/");
          if (ignore(normalized)) return;
        }
        schedule();
      });
      w.on?.("error", () => {
        if (!closed && fallback === null) {
          fallback = setInterval(onDirty, fallbackMs);
        }
      });
      watchers.push(w);
    } catch {
      needsFallback = true;
    }
  }

  if (needsFallback && fallback === null) {
    fallback = setInterval(onDirty, fallbackMs);
  }

  return () => {
    closed = true;
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    if (fallback !== null) {
      clearInterval(fallback);
      fallback = null;
    }
    for (const w of watchers) {
      try {
        w.close();
      } catch {
        // Ignore close errors during shutdown.
      }
    }
  };
}
