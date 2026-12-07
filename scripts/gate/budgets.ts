#!/usr/bin/env bun
/**
 * Enforces hard and soft size/surface budgets declared in `scripts/budgets.txt`.
 *
 * Usage:
 *   bun scripts/gate/budgets.ts [--budgets scripts/budgets.txt] [--size-report <size-gate.json>] [--mcp <og-bin> | --mcp-json <file.json>]
 *
 * Exits non-zero on any hard budget violation; prints warnings to stderr on
 * soft threshold crossings without failing the gate.
 */
import { existsSync, readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { resolve } from "node:path";

export interface Budgets {
  readonly wasm_core_brotli_warn_bytes: number;
  readonly wasm_core_brotli_hard_bytes: number;
  readonly wasm_full_brotli_hard_bytes: number;
  readonly mcp_tools_list_max_count: number;
  readonly mcp_tools_list_max_bytes: number;
}

export interface SizeGateFile {
  readonly file: string;
  readonly download?: string;
  readonly bytes: number;
  readonly brotli_bytes: number;
}

export interface SizeGateReport {
  readonly total_brotli_bytes: number;
  readonly max_brotli_bytes: number;
  readonly files: readonly SizeGateFile[];
}

export interface BudgetCheckResult {
  readonly ok: boolean;
  readonly warnings: readonly string[];
  readonly errors: readonly string[];
}

export interface WasmBudgetResult extends BudgetCheckResult {
  readonly coreMaxBytes: number;
  readonly sidecarsBytes: number;
  readonly fullBytes: number;
}

export interface McpBudgetResult extends BudgetCheckResult {
  readonly count: number;
  readonly bytes: number;
}

const REQUIRED_KEYS: readonly (keyof Budgets)[] = [
  "wasm_core_brotli_warn_bytes",
  "wasm_core_brotli_hard_bytes",
  "wasm_full_brotli_hard_bytes",
  "mcp_tools_list_max_count",
  "mcp_tools_list_max_bytes",
];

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
  const budgets: Budgets = {
    wasm_core_brotli_warn_bytes: parsed.get("wasm_core_brotli_warn_bytes")!,
    wasm_core_brotli_hard_bytes: parsed.get("wasm_core_brotli_hard_bytes")!,
    wasm_full_brotli_hard_bytes: parsed.get("wasm_full_brotli_hard_bytes")!,
    mcp_tools_list_max_count: parsed.get("mcp_tools_list_max_count")!,
    mcp_tools_list_max_bytes: parsed.get("mcp_tools_list_max_bytes")!,
  };
  if (budgets.wasm_core_brotli_warn_bytes > budgets.wasm_core_brotli_hard_bytes) {
    throw new Error("budgets.txt: wasm_core_brotli_warn_bytes must be <= wasm_core_brotli_hard_bytes");
  }
  if (budgets.wasm_core_brotli_hard_bytes > budgets.wasm_full_brotli_hard_bytes) {
    throw new Error("budgets.txt: wasm_core_brotli_hard_bytes must be <= wasm_full_brotli_hard_bytes");
  }
  return budgets;
}

const isSidecarWasm = (file: string): boolean => /^(?:og_cap_|og-cap-)/i.test(file);

/** Checks a `size-gate.json` report against WASM core (warn/hard) and full (hard) budgets. */
export function checkWasmBudgets(report: SizeGateReport, budgets: Budgets): WasmBudgetResult {
  const warnings: string[] = [];
  const errors: string[] = [];
  let coreMaxBytes = 0;
  let sidecarsBytes = 0;

  for (const entry of report.files) {
    if (isSidecarWasm(entry.file)) {
      sidecarsBytes += entry.brotli_bytes;
      continue;
    }
    if (entry.brotli_bytes > coreMaxBytes) {
      coreMaxBytes = entry.brotli_bytes;
    }
    if (entry.brotli_bytes > budgets.wasm_core_brotli_hard_bytes) {
      errors.push(
        `WASM core hard budget exceeded: ${entry.file} is ${entry.brotli_bytes} B brotli-11 (hard cap ${budgets.wasm_core_brotli_hard_bytes} B)`,
      );
    } else if (entry.brotli_bytes > budgets.wasm_core_brotli_warn_bytes) {
      warnings.push(
        `WASM core soft budget warning: ${entry.file} is ${entry.brotli_bytes} B brotli-11 (warn ${budgets.wasm_core_brotli_warn_bytes} B, hard ${budgets.wasm_core_brotli_hard_bytes} B)`,
      );
    }
  }

  const fullBytes = coreMaxBytes + sidecarsBytes;
  if (fullBytes > budgets.wasm_full_brotli_hard_bytes) {
    errors.push(
      `WASM full hard budget exceeded: core (${coreMaxBytes} B) + sidecars (${sidecarsBytes} B) = ${fullBytes} B brotli-11 (hard cap ${budgets.wasm_full_brotli_hard_bytes} B)`,
    );
  }

  return {
    ok: errors.length === 0,
    warnings,
    errors,
    coreMaxBytes,
    sidecarsBytes,
    fullBytes,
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
  return { ok: errors.length === 0, warnings: [], errors, count, bytes };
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
  const sizeReportPath = opt("--size-report");
  const mcpBin = opt("--mcp");
  const mcpJsonPath = opt("--mcp-json");

  const budgets = loadBudgets(budgetsPath);
  const warnings: string[] = [];
  const errors: string[] = [];

  if (sizeReportPath) {
    const report = JSON.parse(readFileSync(sizeReportPath, "utf8")) as SizeGateReport;
    const wasm = checkWasmBudgets(report, budgets);
    warnings.push(...wasm.warnings);
    errors.push(...wasm.errors);
    console.log(
      `budgets(wasm): core=${wasm.coreMaxBytes} B (warn ${budgets.wasm_core_brotli_warn_bytes} / hard ${budgets.wasm_core_brotli_hard_bytes}), full=${wasm.fullBytes} B (hard ${budgets.wasm_full_brotli_hard_bytes})`,
    );
  }

  if (mcpBin || mcpJsonPath) {
    const payload = mcpJsonPath
      ? (JSON.parse(readFileSync(mcpJsonPath, "utf8")) as { tools: unknown[] })
      : queryMcpTools(mcpBin!);
    const mcp = checkMcpBudgets(payload, budgets);
    warnings.push(...mcp.warnings);
    errors.push(...mcp.errors);
    console.log(
      `budgets(mcp): ${mcp.count}/${budgets.mcp_tools_list_max_count} tools, ${mcp.bytes}/${budgets.mcp_tools_list_max_bytes} B`,
    );
  }

  for (const w of warnings) console.error(`WARN budgets: ${w}`);
  if (errors.length > 0) {
    for (const e of errors) console.error(`FAIL budgets: ${e}`);
    return 1;
  }
  if (!sizeReportPath && !mcpBin && !mcpJsonPath) {
    console.log(
      `budgets: config valid (core warn ${budgets.wasm_core_brotli_warn_bytes} B / hard ${budgets.wasm_core_brotli_hard_bytes} B, full hard ${budgets.wasm_full_brotli_hard_bytes} B, mcp <= ${budgets.mcp_tools_list_max_count} tools / ${budgets.mcp_tools_list_max_bytes} B)`,
    );
  }
  return 0;
}

if (import.meta.main) {
  process.exitCode = main(process.argv.slice(2));
}
