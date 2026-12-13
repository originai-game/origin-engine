// The launcher reads only the engine pin, without evaluating project.ts.
import { readFileSync } from "node:fs";
import { join } from "node:path";

export const METADATA = "og-project.json";
export const ENGINE_PIN_RE = /^\d+\.\d+\.\d+(?:\+[0-9a-f]{40})?$/;
export type ProjectErrorCode = "project_metadata_invalid" | "no_pin";
export class ProjectMetadataError extends Error {
  readonly retryable = false;
  readonly code: ProjectErrorCode;
  constructor(code: ProjectErrorCode, message: string) { super(message); this.code = code; }
}
export interface ProjectMetadata {
  readonly engine: string;
}
const invalid = (message: string): never => { throw new ProjectMetadataError("project_metadata_invalid", `og-project.json: ${message}`); };

export function parseProjectMetadata(text: string): ProjectMetadata {
  let value: unknown;
  try { value = JSON.parse(text); } catch (e) { return invalid((e as Error).message); }
  if (typeof value !== "object" || value === null || Array.isArray(value)) return invalid("expected an object");
  const v = value as Record<string, unknown>;
  if (typeof v.engine !== "string" || !ENGINE_PIN_RE.test(v.engine)) {
    throw new ProjectMetadataError("no_pin", "og-project.json: engine must name a concrete engine version");
  }
  if (Object.keys(v).some((key) => key !== "engine")) invalid("unknown project field; author configuration in project.ts");
  return v as unknown as ProjectMetadata;
}

export function readProjectMetadata(root: string): ProjectMetadata {
  try { return parseProjectMetadata(readFileSync(join(root, METADATA), "utf8")); }
  catch (e) {
    if (e instanceof ProjectMetadataError) throw e;
    return invalid((e as Error).message);
  }
}
