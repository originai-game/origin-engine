#!/usr/bin/env bun
/**
 * Enforces the MCP tool surface budgets declared in `scripts/budgets.txt`.
 * The wasm modules have no size budget (scripts/size-gate.sh reports them).
 *
 * Usage:
 *   bun scripts/gate/budgets.ts [--budgets scripts/budgets.txt] [--mcp <og-bin> | --mcp-json <file.json>]
 *
 * Exits non-zero on any budget violation.
 */
import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

export interface Budgets {
  readonly mcp_tools_list_max_count: number;
  readonly mcp_tools_list_max_bytes: number;
}

export interface McpBudgetResult {
  readonly ok: boolean;
  readonly errors: readonly string[];
  readonly count: number;
  readonly bytes: number;
}

const REQUIRED_KEYS: readonly (keyof Budgets)[] = ["mcp_tools_list_max_count", "mcp_tools_list_max_bytes"];

/** Parses and validates `scripts/budgets.txt`. */
export function loadBudgets(path = resolve(import.meta.dir, "..", "budgets.txt")): Budgets {
  if (!existsSync(path)) {
    throw new Error(`budgets file not found: ${path}`);
  }
  const raw = readFileSync(path, "utf8");
  const parsed = new Map<string, number>();
  for (const [idx, line] of raw.split("\n").entries()) {
    const clean = line.replace(/#.*$/, "").trim();
    if (!clean) continue;
    const parts = clean.split(/\s+/);
    if (parts.length !== 2) {
      throw new Error(`${path}:${idx + 1}: expected 'key value', got ${JSON.stringify(clean)}`);
    }
    const val = Number(parts[1]);
    if (!Number.isSafeInteger(val) || val <= 0) {
      throw new Error(`${path}:${idx + 1}: invalid positive integer for ${parts[0]}: ${parts[1]}`);
    }
    parsed.set(parts[0]!, val);
  }
  for (const key of REQUIRED_KEYS) {
    if (!parsed.has(key)) {
      throw new Error(`${path}: missing required budget key '${key}'`);
    }
  }
  return {
    mcp_tools_list_max_count: parsed.get("mcp_tools_list_max_count")!,
    mcp_tools_list_max_bytes: parsed.get("mcp_tools_list_max_bytes")!,
  };
}

/** Checks an MCP `tools/list` payload `{ tools: [...] }` against count and byte hard caps. */
export function checkMcpBudgets(payload: { tools: readonly unknown[] }, budgets: Budgets): McpBudgetResult {
  const errors: string[] = [];
  const count = payload.tools.length;
  const bytes = Buffer.byteLength(JSON.stringify({ tools: payload.tools }), "utf8");

  if (count > budgets.mcp_tools_list_max_count) {
    errors.push(
      `MCP tools/list count hard budget exceeded: ${count} tools (max ${budgets.mcp_tools_list_max_count})`,
    );
  }
  if (bytes > budgets.mcp_tools_list_max_bytes) {
    errors.push(
      `MCP tools/list size hard budget exceeded: ${bytes} B (max ${budgets.mcp_tools_list_max_bytes} B)`,
    );
  }
  return { ok: errors.length === 0, errors, count, bytes };
}

/** Queries `<ogBin> mcp` over stdio for `tools/list`. */
export function queryMcpTools(ogBin: string): { tools: unknown[] } {
  const req = `${JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list", params: {} })}\n`;
  const proc = spawnSync(ogBin, ["mcp"], {
    input: req,
    encoding: "utf8",
    timeout: 30_000,
    maxBuffer: 16 << 20,
  });
  if (proc.error) throw new Error(`failed to spawn '${ogBin} mcp': ${proc.error.message}`);
  if (proc.status !== 0) {
    throw new Error(`'${ogBin} mcp' exited ${proc.status}\n${proc.stderr.slice(-2000)}`);
  }
  const line = proc.stdout.trim().split("\n").filter(Boolean).at(-1);
  if (!line) throw new Error(`'${ogBin} mcp' returned empty stdout`);
  const parsed = JSON.parse(line) as { result?: { tools?: unknown[] }; error?: { message?: string } };
  if (!Array.isArray(parsed.result?.tools)) {
    throw new Error(`'${ogBin} mcp' tools/list returned invalid response: ${line}`);
  }
  return { tools: parsed.result.tools };
}

function main(argv: string[]): number {
  const opt = (name: string): string | undefined => {
    const idx = argv.indexOf(name);
    return idx >= 0 ? argv[idx + 1] : undefined;
  };
  const budgetsPath = opt("--budgets") ?? resolve(import.meta.dir, "..", "budgets.txt");
  const mcpBin = opt("--mcp");
  const mcpJsonPath = opt("--mcp-json");

  const budgets = loadBudgets(budgetsPath);
  if (!mcpBin && !mcpJsonPath) {
    console.log(`budgets: config valid (mcp <= ${budgets.mcp_tools_list_max_count} tools / ${budgets.mcp_tools_list_max_bytes} B)`);
    return 0;
  }
  const payload = mcpJsonPath
    ? (JSON.parse(readFileSync(mcpJsonPath, "utf8")) as { tools: unknown[] })
    : queryMcpTools(mcpBin!);
  const mcp = checkMcpBudgets(payload, budgets);
  console.log(
    `budgets(mcp): ${mcp.count}/${budgets.mcp_tools_list_max_count} tools, ${mcp.bytes}/${budgets.mcp_tools_list_max_bytes} B`,
  );
  for (const e of mcp.errors) console.error(`FAIL budgets: ${e}`);
  return mcp.ok ? 0 : 1;
}

if (import.meta.main) {
  process.exitCode = main(process.argv.slice(2));
}
