import { expect, test } from "bun:test";
import { checkMcpBudgets, checkWasmBudgets, loadBudgets } from "./budgets.ts";

test("scripts/budgets.txt defines all required hard and warning thresholds", () => {
  const b = loadBudgets();
  expect(b.wasm_core_brotli_warn_bytes).toBe(1_310_720);
  expect(b.wasm_core_brotli_hard_bytes).toBe(1_572_864);
  expect(b.wasm_full_brotli_hard_bytes).toBe(4_194_304);
  expect(b.mcp_tools_list_max_count).toBe(26);
  expect(b.mcp_tools_list_max_bytes).toBe(49_152);
});

test("WASM budgets pass below warn, warn between warn and hard, and fail above hard", () => {
  const b = loadBudgets();

  const ok = checkWasmBudgets(
    {
      total_brotli_bytes: 1_900_000,
      max_brotli_bytes: 1_100_000,
      files: [
        { file: "og_host_web-publish.wasm", download: "publish", bytes: 4_000_000, brotli_bytes: 1_100_000 },
        { file: "og_cap_physics3d.wasm", bytes: 2_000_000, brotli_bytes: 800_000 },
      ],
    },
    b,
  );
  expect(ok.ok).toBe(true);
  expect(ok.warnings).toHaveLength(0);
  expect(ok.errors).toHaveLength(0);
  expect(ok.fullBytes).toBe(1_900_000);

  const warned = checkWasmBudgets(
    {
      total_brotli_bytes: 1_400_000,
      max_brotli_bytes: 1_400_000,
      files: [{ file: "og_host_web-publish.wasm", download: "publish", bytes: 5_000_000, brotli_bytes: 1_400_000 }],
    },
    b,
  );
  expect(warned.ok).toBe(true);
  expect(warned.warnings).toHaveLength(1);
  expect(warned.errors).toHaveLength(0);

  const coreHardFail = checkWasmBudgets(
    {
      total_brotli_bytes: 1_600_000,
      max_brotli_bytes: 1_600_000,
      files: [{ file: "og_host_web-publish.wasm", download: "publish", bytes: 6_000_000, brotli_bytes: 1_600_000 }],
    },
    b,
  );
  expect(coreHardFail.ok).toBe(false);
  expect(coreHardFail.errors[0]).toContain("WASM core hard budget exceeded");

  const fullHardFail = checkWasmBudgets(
    {
      total_brotli_bytes: 4_300_000,
      max_brotli_bytes: 1_200_000,
      files: [
        { file: "og_host_web-publish.wasm", download: "publish", bytes: 4_000_000, brotli_bytes: 1_200_000 },
        { file: "og_cap_physics3d.wasm", bytes: 6_000_000, brotli_bytes: 2_100_000 },
        { file: "og_cap_procgen.wasm", bytes: 3_000_000, brotli_bytes: 1_000_000 },
      ],
    },
    b,
  );
  expect(fullHardFail.ok).toBe(false);
  expect(fullHardFail.errors[0]).toContain("WASM full hard budget exceeded");
});

test("MCP budgets enforce tool count and serialized byte hard caps", () => {
  const b = loadBudgets();

  const ok = checkMcpBudgets({ tools: Array.from({ length: 24 }, (_, i) => ({ name: `tool_${i}` })) }, b);
  expect(ok.ok).toBe(true);
  expect(ok.errors).toHaveLength(0);

  const tooMany = checkMcpBudgets({ tools: Array.from({ length: 27 }, (_, i) => ({ name: `tool_${i}` })) }, b);
  expect(tooMany.ok).toBe(false);
  expect(tooMany.errors[0]).toContain("MCP tools/list count hard budget exceeded");

  const tooBig = checkMcpBudgets({ tools: [{ name: "huge", description: "x".repeat(50_000) }] }, b);
  expect(tooBig.ok).toBe(false);
  expect(tooBig.errors[0]).toContain("MCP tools/list size hard budget exceeded");
});
