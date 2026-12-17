// og api list --json | bun -i scripts/showcase-api.ts [showcase directory]
// Direct references only. A hit does not prove execution; indirect uses can be missed.
import ts from "typescript@5.9.3";
import { readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import * as engine from "@origingame/engine";

const root = resolve(process.argv[2] ?? "showcase");
const api = await Bun.stdin.json();
const games = readdirSync(root).filter(g => Bun.file(join(root, g, "project.ts")).size > 0).sort();
if (!games.length) throw Error(`No projects in ${root}`);
const rows = new Map<string, { kind: string; name: string; games: Set<string> }>();
const missing: string[] = [];
for (const kind of ["fns", "records", "systems", "members", "files", "controls", "ui", "behaviors"]) {
  for (const { name } of api[kind]) {
    const key = `${kind}:${name}`;
    if (rows.has(key)) continue;
    rows.set(key, { kind, name, games: new Set() });
    if (["fns", "records", "systems"].includes(kind) && name.split(".").reduce((o, k) => o?.[k], engine) == null) missing.push(name);
  }
}
const sources = new Map<string, string>();
for (const game of games) {
  for (const file of new Bun.Glob("**/*.{ts,tsx}").scanSync({ cwd: join(root, game) })) {
    if (!/(^|\/)(tests|node_modules|dist|cooked|og-out)\//.test(file) && !file.endsWith(".d.ts")) sources.set(join(root, game, file), game);
  }
}
const program = ts.createProgram([...sources.keys()], {
  target: ts.ScriptTarget.Latest, module: ts.ModuleKind.ESNext, moduleResolution: ts.ModuleResolutionKind.Bundler,
  jsx: ts.JsxEmit.Preserve, allowImportingTsExtensions: true, skipLibCheck: true,
});
const checker = program.getTypeChecker();
const decl = program.getSourceFiles().find(f => f.fileName.endsWith("/engine/types/index.d.ts"));
if (!decl) throw Error("Cannot resolve @origingame/engine declarations");
const listed = new Set(Object.values(api).flat().map(item => item.name));
const unlisted: string[] = [];
function check(symbol: ts.Symbol, name: string) {
  if (symbol.flags & ts.SymbolFlags.Module) {
    for (const child of checker.getExportsOfModule(symbol)) check(child, `${name}.${child.name}`);
  } else if ((symbol.flags & ts.SymbolFlags.Value) && !listed.has(name)) unlisted.push(name);
}
check(checker.getExportsOfModule(checker.getSymbolAtLocation(decl)!).find(s => s.name === "og")!, "og");
for (const [file, game] of sources) {
  const hit = (kind: string, name: string) => rows.get(`${kind}:${name}`)?.games.add(game);
  if (file.endsWith("/project.ts")) hit("files", "file:project");
  if (file.endsWith(".tsx")) hit("files", "file:tsx");
  function visit(node: ts.Node) {
    if (ts.isImportDeclaration(node)) return;
    if (ts.isIdentifier(node) || (ts.isStringLiteral(node) && ts.isElementAccessExpression(node.parent))) {
      let symbol = checker.getSymbolAtLocation(node);
      if (symbol && symbol.flags & ts.SymbolFlags.Alias) symbol = checker.getAliasedSymbol(symbol);
      if (symbol) {
        const src = symbol.declarations?.[0]?.getSourceFile();
        if (src === decl) {
          const name = checker.getFullyQualifiedName(symbol).replace(/^".*"\./, "");
          for (const kind of ["fns", "systems", "records", "members"]) hit(kind, name);
        }
        if (src?.fileName.includes("/ui/controls/")) {
          hit("controls", symbol.name);
          hit("members", symbol.name);
        }
        if (src?.fileName.includes("/engine/types/ui")) {
          hit("ui", symbol.name);
          hit("behaviors", symbol.name);
        }
      }
    }
    if (ts.isCallExpression(node)) {
      const e = node.expression;
      if ((ts.isPropertyAccessExpression(e) || ts.isElementAccessExpression(e)) && e.expression.getText() === "file") {
        const key = ts.isPropertyAccessExpression(e) ? e.name : e.argumentExpression;
        if (ts.isStringLiteral(key) || ts.isIdentifier(key)) hit("files", `file:${key.text}`);
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(program.getSourceFile(file)!);
}
console.log(JSON.stringify({ games, missing, unlisted, directReferences: [...rows.values()].map(r => ({ ...r, games: [...r.games] })) }));
if (missing.length || unlisted.length) process.exitCode = 1;
