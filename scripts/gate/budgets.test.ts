import { expect, test } from "bun:test";
import { checkMcpBudgets, loadBudgets } from "./budgets.ts";

test("scripts/budgets.txt defines the MCP caps and no wasm size budget", () => {
  expect(loadBudgets()).toEqual({ mcp_tools_list_max_count: 5, mcp_tools_list_max_bytes: 5_120 });
});

test("MCP budgets enforce tool count and serialized byte hard caps", () => {
  const b = loadBudgets();

  const ok = checkMcpBudgets({ tools: Array.from({ length: 5 }, (_, i) => ({ name: `tool_${i}` })) }, b);
  expect(ok.ok).toBe(true);
  expect(ok.errors).toHaveLength(0);

  const tooMany = checkMcpBudgets({ tools: Array.from({ length: 6 }, (_, i) => ({ name: `tool_${i}` })) }, b);
  expect(tooMany.ok).toBe(false);
  expect(tooMany.errors[0]).toContain("MCP tools/list count hard budget exceeded");

  const tooBig = checkMcpBudgets({ tools: [{ name: "huge", description: "x".repeat(6_000) }] }, b);
  expect(tooBig.ok).toBe(false);
  expect(tooBig.errors[0]).toContain("MCP tools/list size hard budget exceeded");
});
