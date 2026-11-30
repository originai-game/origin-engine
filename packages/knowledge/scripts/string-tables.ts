// Host tools ask the restricted Rust reader, never import author TS in Bun.
import { spawnSync } from "node:child_process";
import { readOgJson } from "./project-output.ts";

export interface StringTable {
  readonly id: string;
  readonly path: string;
  readonly locale: string;
  readonly base: boolean;
  readonly direction: "ltr" | "rtl";
  readonly fallback: string | null;
  readonly fonts: readonly string[];
  readonly entries: Readonly<Record<string, string>>;
}

export function readStringTables(root: string, builtins: boolean, og: string): readonly StringTable[] {
  const result = spawnSync(og, ["inspect", "i18n", "--tables", "--project", root, "--json", ...(builtins ? ["--builtins"] : [])], { encoding: "utf8", maxBuffer: Infinity });
  return readOgJson<{tables: StringTable[]}>(result).tables;
}

// Bundling registers identities only; do not evaluate every locale or transfer
// every message merely to intercept a runtime import in a large content tree.
export function readStringTableIndex(root: string, og: string): readonly Pick<StringTable, "id" | "path">[] {
  const result = spawnSync(og, ["inspect", "i18n", "--tables", "--project", root, "--index", "--json"], { encoding: "utf8", maxBuffer: Infinity });
  return readOgJson<{tables: Pick<StringTable, "id" | "path">[]}>(result).tables;
}
