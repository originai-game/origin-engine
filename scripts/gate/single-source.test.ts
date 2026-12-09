import { describe, expect, test } from "bun:test";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import {
  checkAll,
  checkAntiShim,
  checkAssetLoadersBijection,
  checkCliSpecAndSessionParity,
  checkNoCrossCratePathHacks,
  checkNoMutilatedComments,
  checkPlatformJournalParity,
  checkPlatformNeutrality,
  checkProtocolConstantsParity,
  checkShellNoCompatShims,
  checkSimDeterminismFirewall,
  checkSingleOwnerMechanisms,
  checkUiWireCodecParity,
  checkWebNoNodeImports,
  evalIntExpr,
} from "./single-source.ts";

const REPO_ROOT = resolve(import.meta.dir, "../..");

function withTempRepo(files: Record<string, string>, fn: (root: string) => void): void {
  const dir = mkdtempSync(join(tmpdir(), "og-single-source-test-"));
  try {
    for (const [relPath, content] of Object.entries(files)) {
      const full = join(dir, relPath);
      mkdirSync(dirname(full), { recursive: true });
      writeFileSync(full, content, "utf8");
    }
    fn(dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

describe("single-source gate on real repository", () => {
  test("passes all 13 structural invariants cleanly with zero violations", () => {
    const { failures } = checkAll(REPO_ROOT);
    expect(failures).toEqual([]);
  });

  test("evalIntExpr handles safe integer arithmetic", () => {
    expect(evalIntExpr("16 * 1024")).toBe(16384);
    expect(evalIntExpr("4 * MAX_MESSAGE", { MAX_MESSAGE: 16384 })).toBe(65536);
    expect(evalIntExpr("4 * 16 * 1024")).toBe(65536);
    expect(evalIntExpr("1 << 16")).toBe(65536);
    expect(evalIntExpr("65_536")).toBe(65536);
    expect(evalIntExpr("process.exit(1)")).toBeNull();
  });
});

describe("Rule 1: CLI Action Registry <-> Implementation Parity", () => {
  const validFixture = {
    "crates/og-cli/src/action/registry.rs": `
      pub struct SampleReq {
        pub headless: bool,
        pub port: Option<u16>,
        pub pack: Option<String>,
        pub fast: bool,
      }
    `,
    "crates/og-cli/src/commands/cook.rs": `
      pub fn run(args: &[&str]) {
        for arg in args {
          match *arg {
            "--pack" | "--fast" | "--json" | "--help" => {}
            _ => {}
          }
        }
      }
    `,
    "crates/og-cli/src/device.rs": `
      pub fn parse(arg: Option<&str>) {
        if let Some("--headless") = arg {}
      }
    `,
  };

  test("passes on valid CLI action registry", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkCliSpecAndSessionParity(root)).toEqual([]);
    });
  });

  test("fails when command parses an undeclared CLI flag island", () => {
    withTempRepo(
      {
        ...validFixture,
        "crates/og-cli/src/commands/cook.rs": `
          pub fn run(args: &[&str]) {
            for arg in args {
              match *arg {
                "--pack" | "--secret-island" => {}
                _ => {}
              }
            }
          }
        `,
      },
      (root) => {
        const failures = checkCliSpecAndSessionParity(root);
        expect(failures.some((f) => f.includes("cook.rs:5") && f.includes("--secret-island"))).toBe(true);
      },
    );
  });
});

describe("Rule 2: Platform Journal Kinds Parity (Rust <-> TS Replay)", () => {
  const validFixture = {
    "crates/og-runtime/src/host/platform.rs": `
      pub(crate) const JOURNAL_KINDS: &[&str] = &[
        "host",
        "answer",
        "notice",
      ];
    `,
    "crates/og-runtime/src/host/platform/host_side.rs": `
      fn record(p: &mut P) {
        p.handed(1, "host", 0, &v);
        journal_handed(0, 1, "answer", 1, &v);
      }
      #[cfg(test)]
      mod tests {
        fn bad() { journal_handed(0, 0, "bogus", 0, &v); }
      }
    `,
    "packages/engine/src/node/replay.ts": `
      export const JOURNAL_KINDS = ["host", "answer", "notice"] as const;
      export function deliverHanded(abi: any, id: number, e: any) {
        switch (e.kind) {
          case "host": return;
          case "answer": return;
          case "notice": return;
          default: throw new Error("unknown kind");
        }
      }
    `,
  };

  test("passes when Rust calls and TS replay match JOURNAL_KINDS", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkPlatformJournalParity(root)).toEqual([]);
    });
  });

  test("fails when Rust emits an unknown journal kind outside #[cfg(test)]", () => {
    withTempRepo(
      {
        ...validFixture,
        "crates/og-runtime/src/host/server.rs": `
          fn emit() {
            journal_handed(0, 1, "mystery_kind", 0, &v);
          }
        `,
      },
      (root) => {
        const failures = checkPlatformJournalParity(root);
        expect(failures.some((f) => f.includes("server.rs:3") && f.includes("mystery_kind"))).toBe(true);
      },
    );
  });

  test("fails when replay.ts misses a kind or falls back silently to og_platform_notify", () => {
    withTempRepo(
      {
        ...validFixture,
        "packages/engine/src/node/replay.ts": `
          export const JOURNAL_KINDS = ["host", "answer", "notice"] as const;
          export function deliverHanded(abi: any, id: number, e: any) {
            switch (e.kind) {
              case "host": return;
              case "answer": return;
              default: abi.og_platform_notify(id, e.value);
            }
          }
        `,
      },
      (root) => {
        const failures = checkPlatformJournalParity(root);
        expect(failures.some((f) => f.includes("notice"))).toBe(true);
        expect(failures.some((f) => f.includes("must throw"))).toBe(true);
        expect(failures.some((f) => f.includes("og_platform_notify"))).toBe(true);
      },
    );
  });
});

describe("Rule 3: Cross-Language Protocol Constants Parity", () => {
  const validFixture = {
    "crates/og-shared/src/protocol.rs": `pub const MAX_MESSAGE: usize = 16 * 1024;`,
    "crates/og-shared/src/wt.rs": `
      pub async fn read_frame() {
        if len > 4 * MAX_MESSAGE { return Err("too long".into()); }
      }
    `,
    "packages/engine/src/web/worker/shared.ts": `export const MAX_FRAME = 4 * 16 * 1024;`,
  };

  test("passes when Rust WebTransport frame cap and TS MAX_FRAME equal 65536", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkProtocolConstantsParity(root)).toEqual([]);
    });
  });

  test("fails when TS MAX_FRAME drifts from Rust 4 * MAX_MESSAGE", () => {
    withTempRepo(
      {
        ...validFixture,
        "packages/engine/src/web/worker/shared.ts": `export const MAX_FRAME = 32 * 1024;`,
      },
      (root) => {
        const failures = checkProtocolConstantsParity(root);
        expect(failures.some((f) => f.includes("shared.ts:1") && f.includes("32768") && f.includes("65536"))).toBe(
          true,
        );
      },
    );
  });
});

describe("Rule 4: Runtime og.load.* <-> Bundle-Release Registry Completeness", () => {
  const validFixture = {
    "crates/og-runtime/src/host/api/loading.rs": `
      pub fn og_load_texture(world: u32, path: String) -> u64 { 0 }
      pub fn og_load_status(world: u32, asset: f64) -> String { String::new() }
    `,
    "crates/og-runtime/src/world/assets/release.rs": `
      pub(crate) const ASSET_LOADERS: &[(&str, &str)] = &[
        ("og_load_texture", "bundle"),
        ("og_load_status", "static:read-only query"),
      ];
    `,
  };

  test("passes on exact bijection", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkAssetLoadersBijection(root)).toEqual([]);
    });
  });

  test("fails on unregistered pub fn og_load_* or stale ASSET_LOADERS entry", () => {
    withTempRepo(
      {
        "crates/og-runtime/src/host/api/loading.rs": `
          pub fn og_load_texture(world: u32, path: String) -> u64 { 0 }
          pub fn og_load_untracked(world: u32, path: String) -> u64 { 0 }
        `,
        "crates/og-runtime/src/world/assets/release.rs": `
          pub(crate) const ASSET_LOADERS: &[(&str, &str)] = &[
            ("og_load_texture", "bundle"),
            ("og_load_deleted_ghost", "bundle"),
          ];
        `,
      },
      (root) => {
        const failures = checkAssetLoadersBijection(root);
        expect(failures.some((f) => f.includes("loading.rs:3") && f.includes("og_load_untracked"))).toBe(true);
        expect(failures.some((f) => f.includes("release.rs:4") && f.includes("og_load_deleted_ghost"))).toBe(true);
      },
    );
  });
});

describe("Rule 5: Single-Owner Mechanism Guards", () => {
  const validFixture = {
    "crates/og-runtime/src/author/describe.rs": `
      fn hide(frame: &mut IdFrame, k: usize) {
        frame.depth[k] = og_render::IdFrame::EMPTY_DEPTH;
      }
      #[cfg(all(test, not(feature = "publish")))]
      mod tests {
        fn t() { assert_eq!(frame.depth[0], 0.5); }
      }
    `,
    "crates/og-render/src/renderer/uploads/materials.rs": `
      fn enc(g: G) { material::NormalEncoding::of(g.format, g.normal_ra); }
    `,
    "crates/og-tilemap/src/lib.rs": `pub fn build_colliders() {}`,
    "crates/og-shape-tools/src/surface.rs": `pub fn corner_normals() {}`,
    "crates/og-core/src/base64.rs": `pub fn base64() {}`,
    "crates/og-audio/src/resample.rs": `pub fn sin_pi() {} pub fn bessel_i0() {}`,
    "crates/og-core/src/marching_tets.rs": `pub const KUHN_TETS: usize = 6; pub fn smin() {}`,
    "crates/og-worldgen/src/volume.rs": `use og_core::marching_tets::{KUHN_TETS, partition_tet, smin};`,
    "crates/og-runtime/src/host/platform/system.rs": `
      pub(crate) fn dump(engine: u32) -> Value {
        let x = v.to_json();
        x
      }
    `,
    "crates/og-ecs/src/state.rs": `
      pub mod trailer {
        pub fn write(out: &mut Vec<u8>, sections: &[(u16, Vec<u8>)]) {
          if sections.is_empty() { return; }
          assert!(sections.windows(2).all(|w| w[0].0 < w[1].0));
        }
      }
    `,
  };

  test("passes on valid single-owner mechanisms", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkSingleOwnerMechanisms(root)).toEqual([]);
    });
  });

  test("catches every single-owner mechanism violation", () => {
    withTempRepo(
      {
        "crates/og-runtime/src/author/describe.rs": `
          fn check(frame: &IdFrame, k: usize, z: f32) -> bool {
            frame.depth[k] < z
          }
        `,
        "crates/og-render/src/renderer/uploads/textures.rs": `
          fn check(fmt: Fmt) -> bool { fmt.two_channel() }
        `,
        "crates/og-tilemap/src/collide.rs": `
          fn map_regions() {}
          fn map_colliders() {}
          fn collision_rects() {}
        `,
        "crates/og-shape-tools/src/preview/shade.rs": `
          const CREASE_DEGREES: f64 = 35.0;
          fn corner_normals() {}
        `,
        "crates/og-net/src/protocol/ognt.rs": `pub struct Header;`,
        "crates/og-net/src/rollback_ring.rs": `pub struct RollbackRing;`,
        "crates/og-cook/src/tiled.rs": `fn base64(s: &str) {}`,
        "crates/og-cook/src/audio.rs": `fn sin_pi(x: f64) -> f64 { x }\nfn bessel_i0(x: f64) -> f64 { x }`,
        "crates/og-worldgen/src/volume.rs": `const KUHN_TETS: usize = 6;\nfn smin(a: f64, b: f64) -> f64 { a }`,
        "crates/og-audio/src/rt/ring.rs": `pub struct SpscRing<T>(Vec<T>);`,
        "crates/og-ai/src/system.rs": `fn splitmix64(x: u64) -> u64 { x }`,
        "crates/og-bake/src/lightmap.rs": `fn closest_on_triangle(p: Vec2, t: [Vec2; 3]) -> Vec2 { p }`,
        "crates/og-runtime/src/host/platform/host_side.rs": `
          fn save(v: WireValue) { let _ = v.to_json(); }
        `,
        "crates/og-ecs/src/state.rs": `
          pub mod trailer {
            pub fn write(out: &mut Vec<u8>, sections: &[(u16, Vec<u8>)]) {
              debug_assert!(sections.windows(2).all(|w| w[0].0 < w[1].0));
            }
          }
        `,
      },
      (root) => {
        const failures = checkSingleOwnerMechanisms(root);
        expect(failures.some((f) => f.includes("describe.rs:3") && f.includes(".depth[...]"))).toBe(true);
        expect(failures.some((f) => f.includes("textures.rs:2") && f.includes(".two_channel()"))).toBe(true);
        expect(failures.some((f) => f.includes("collide.rs:2") && f.includes("map_regions"))).toBe(true);
        expect(failures.some((f) => f.includes("collide.rs:3") && f.includes("map_colliders"))).toBe(true);
        expect(failures.some((f) => f.includes("collide.rs:4") && f.includes("collision_rects"))).toBe(true);
        expect(failures.some((f) => f.includes("shade.rs:2") && f.includes("CREASE_DEGREES"))).toBe(true);
        expect(failures.some((f) => f.includes("shade.rs:3") && f.includes("corner_normals"))).toBe(true);
        expect(failures.some((f) => f.includes("ognt.rs"))).toBe(true);
        expect(failures.some((f) => f.includes("rollback_ring.rs"))).toBe(true);
        expect(failures.some((f) => f.includes("tiled.rs:1") && f.includes("fn base64("))).toBe(true);
        expect(failures.some((f) => f.includes("audio.rs:1") && f.includes("sin_pi"))).toBe(true);
        expect(failures.some((f) => f.includes("audio.rs:2") && f.includes("bessel_i0"))).toBe(true);
        expect(failures.some((f) => f.includes("volume.rs:1") && f.includes("KUHN_TETS"))).toBe(true);
        expect(failures.some((f) => f.includes("volume.rs:2") && f.includes("fn smin"))).toBe(true);
        expect(failures.some((f) => f.includes("ring.rs:1") && f.includes("SpscRing"))).toBe(true);
        expect(failures.some((f) => f.includes("system.rs:1") && f.includes("splitmix64"))).toBe(true);
        expect(failures.some((f) => f.includes("lightmap.rs:1") && f.includes("closest_on_triangle"))).toBe(true);
        expect(failures.some((f) => f.includes("host_side.rs:2") && f.includes(".to_json()"))).toBe(true);
        expect(failures.some((f) => f.includes("state.rs:4") && f.includes("debug_assert!"))).toBe(true);
      },
    );
  });
});

describe("Rule 6: Anti-Shim / Anti-Backward-Compat Guard", () => {
  test("catches #[deprecated] and backward-compat shim markers in Rust and TS production sources", () => {
    withTempRepo(
      {
        "crates/og-foo/src/lib.rs": `
          #[deprecated(note = "old")]
          pub fn old_api() {}
          fn backward_compat_loader() {}
        `,
        "packages/engine/src/shim.ts": `
          export function legacy_fallback() {}
          export const compat_shim = true;
        `,
        // Ignored files must not fail.
        "packages/engine/src/types.d.ts": `export declare const legacy_fallback: boolean;`,
        "packages/engine/src/api.generated.ts": `export const compat_shim = 1;`,
      },
      (root) => {
        const failures = checkAntiShim(root);
        expect(failures.some((f) => f.includes("crates/og-foo/src/lib.rs:2") && f.includes("#[deprecated]"))).toBe(
          true,
        );
        expect(
          failures.some((f) => f.includes("crates/og-foo/src/lib.rs:4") && f.includes("backward_compat")),
        ).toBe(true);
        expect(
          failures.some((f) => f.includes("packages/engine/src/shim.ts:2") && f.includes("legacy_fallback")),
        ).toBe(true);
        expect(
          failures.some((f) => f.includes("packages/engine/src/shim.ts:3") && f.includes("compat_shim")),
        ).toBe(true);
        expect(failures.some((f) => f.includes("types.d.ts") || f.includes("api.generated.ts"))).toBe(false);
      },
    );
  });

  test("catches both standalone and snake_case shim markers", () => {
    withTempRepo(
      {
        "crates/og-foo/src/lib.rs": `
          #[deprecated]
          pub fn old_api() {}
          // backward_compat shim
          const backwards_compat: bool = true;
        `,
        "packages/engine/src/shim.ts": `
          export const compat_shim = 1;
          export const legacy_fallback = 2;
        `,
      },
      (root) => {
        const failures = checkAntiShim(root);
        expect(failures.length).toBe(5);
        expect(failures.some((f) => f.includes("lib.rs:2"))).toBe(true);
        expect(failures.some((f) => f.includes("lib.rs:4") && f.includes("backward_compat"))).toBe(true);
        expect(failures.some((f) => f.includes("lib.rs:5") && f.includes("backwards_compat"))).toBe(true);
        expect(failures.some((f) => f.includes("shim.ts:2") && f.includes("compat_shim"))).toBe(true);
        expect(failures.some((f) => f.includes("shim.ts:3") && f.includes("legacy_fallback"))).toBe(true);
      },
    );
  });
});

describe("Rule 7: Platform Neutrality Guard", () => {
  test("catches platform brand names and internal runner hostnames in engine code and shaders", () => {
    withTempRepo(
      {
        "crates/og-foo/src/lib.rs": `
          // OriginGame specific path
          pub const CURRENCY: &str = "Origin Point";
        `,
        "packages/engine/src/host.ts": `
          // observed on studio-win
          export const x = 1;
        `,
        "crates/og-render-data/shaders/test.wgsl": `
          // macrunner workaround
        `,
      },
      (root) => {
        const failures = checkPlatformNeutrality(root);
        expect(failures.length).toBe(4);
        expect(failures.some((f) => f.includes("lib.rs:2") && f.includes("OriginGame"))).toBe(true);
        expect(failures.some((f) => f.includes("lib.rs:3") && f.includes("Origin Point"))).toBe(true);
        expect(failures.some((f) => f.includes("host.ts:2") && f.includes("studio-win"))).toBe(true);
        expect(failures.some((f) => f.includes("test.wgsl:2") && f.includes("macrunner"))).toBe(true);
      },
    );
  });
});

describe("Rule 8: UI Binary Wire Codec Parity (ops_codec.rs <-> ui-sync.ts)", () => {
  const validFixture = {
    "crates/og-ui/src/ops_codec.rs": `
      pub enum ScalarProp { Opacity = 0, ScrollLeft = 1 }
      pub enum BoolProp { Disabled = 0, Modal = 1 }
      impl BoolProp {
        pub fn prop_name(self) -> &'static str {
          match self { Self::Disabled => "disabled", Self::Modal => "modal" }
        }
      }
      fn tag_to_u8(t: UiHostTag) -> u8 { match t { UiHostTag::View => 0, UiHostTag::Path => 1 } }
      fn event_to_u8(e: UiEventKind) -> u8 { match e { UiEventKind::Press => 0 } }
      pub fn to_wire_op(op: PatchOp) -> UiOp {
        match op {
          PatchOp::SetScalar { id, prop, value } => {
            let name = match prop {
              ScalarProp::Opacity => "directOpacity",
              ScalarProp::ScrollLeft => "scrollLeft",
            };
          }
        }
      }
    `,
    "packages/engine/src/runtime/ui-sync.ts": `
      const TAG_CODE = { view: 0, path: 1 };
      const EVENT_CODE = { press: 0 };
      const SCALAR_PROP_CODE = { directOpacity: 0, scrollLeft: 1 };
      const BOOL_PROP_CODE = { disabled: 0, modal: 1 };
    `,
  };

  test("passes on matching Rust ops_codec.rs and TS ui-sync.ts tables", () => {
    withTempRepo(validFixture, (root) => {
      expect(checkUiWireCodecParity(root)).toEqual([]);
    });
  });

  test("catches drifted codes or phantom props between Rust and TS", () => {
    withTempRepo(
      {
        ...validFixture,
        "packages/engine/src/runtime/ui-sync.ts": `
          const TAG_CODE = { view: 0, path: 1 };
          const EVENT_CODE = { press: 0 };
          const SCALAR_PROP_CODE = { directOpacity: 0, scrollToX: 1 };
          const BOOL_PROP_CODE = { disabled: 0, modal: 2, scrollbar: 3 };
        `,
      },
      (root) => {
        const failures = checkUiWireCodecParity(root);
        expect(failures.some((f) => f.includes("SCALAR_PROP_CODE") && f.includes("scrollLeft"))).toBe(true);
        expect(failures.some((f) => f.includes("SCALAR_PROP_CODE") && f.includes("scrollToX"))).toBe(true);
        expect(failures.some((f) => f.includes("BOOL_PROP_CODE['modal']"))).toBe(true);
        expect(failures.some((f) => f.includes("BOOL_PROP_CODE") && f.includes("scrollbar"))).toBe(true);
      },
    );
  });
});

describe("Rule 9: Simulation Determinism Firewall", () => {
  test("catches ui.viewport() reads in simulation systems and passes when clean", () => {
    withTempRepo(
      {
        "packages/engine/src/systems/cam.ts": `
          export function step(ui: { viewport(): { height: number } }) {
            return ui.viewport().height;
          }
        `,
      },
      (root) => {
        const failures = checkSimDeterminismFirewall(root);
        expect(failures.length).toBe(1);
        expect(failures[0]).toContain("cam.ts:3");
      },
    );
    withTempRepo(
      {
        "packages/engine/src/systems/cam.ts": `
          const CANONICAL_HEIGHT = 720;
          export const step = () => CANONICAL_HEIGHT;
        `,
      },
      (root) => {
        expect(checkSimDeterminismFirewall(root)).toEqual([]);
      },
    );
  });
});

describe("Rule 10: No Mutilated Comments", () => {
  test("catches 'the former test sample' residue and passes when clean", () => {
    withTempRepo(
      {
        "crates/og-foo/src/lib.rs": "// broken (the former test sample\npub fn x() {}\n",
        "packages/engine/src/foo.ts": "// ok comment\nexport const x = 1;\n",
      },
      (root) => {
        const failures = checkNoMutilatedComments(root);
        expect(failures.length).toBe(1);
        expect(failures[0]).toContain("lib.rs:1");
      },
    );
    withTempRepo(
      { "crates/og-foo/src/lib.rs": "// clean comment\npub fn x() {}\n" },
      (root) => {
        expect(checkNoMutilatedComments(root)).toEqual([]);
      },
    );
  });
});

describe("Rule 11: No Cross-Crate Path Hacks", () => {
  test("catches sibling src #[path] and build.rs shader/src reach-ins while allowing IDL api/ reads", () => {
    withTempRepo(
      {
        "crates/og-audio/src/lib.rs": `#[path = "../../og-bundle/src/qoa.rs"]\nmod qoa;\n`,
        "crates/og-render-data/build.rs": `fn main() { let _ = "../og-render/shaders"; }\n`,
        "crates/og-author/build.rs": `fn main() { let _ = "../og-api/api"; }\n`,
      },
      (root) => {
        const failures = checkNoCrossCratePathHacks(root);
        expect(failures.length).toBe(2);
        expect(failures.some((f) => f.includes("og-audio/src/lib.rs:1"))).toBe(true);
        expect(failures.some((f) => f.includes("og-render-data/build.rs:1"))).toBe(true);
      },
    );
  });
});

describe("Rule 12: Web Host Never Imports Node Modules", () => {
  test("catches src/web importing src/node and passes on src/runtime imports", () => {
    withTempRepo(
      {
        "packages/engine/src/web/worker/calls.ts": `import { readNativeUiFrame } from "../../node/ui-frame.ts";\n`,
      },
      (root) => {
        const failures = checkWebNoNodeImports(root);
        expect(failures.length).toBe(1);
        expect(failures[0]).toContain("calls.ts:1");
      },
    );
    withTempRepo(
      {
        "packages/engine/src/web/worker/calls.ts": `import { readNativeUiFrame } from "../../runtime/ui-frame.ts";\n`,
      },
      (root) => {
        expect(checkWebNoNodeImports(root)).toEqual([]);
      },
    );
  });
});

describe("Rule 13: Shell Carries Zero Backward-Compat Shims", () => {
  test("catches savedStore and older Player fallback in packages/engine/shell", () => {
    withTempRepo(
      {
        "packages/engine/shell/platform.ts": `// older Player fallback\nconst x = savedStore();\n`,
      },
      (root) => {
        const failures = checkShellNoCompatShims(root);
        expect(failures.length).toBe(2);
      },
    );
    withTempRepo(
      {
        "packages/engine/shell/platform.ts": `export const ok = true;\n`,
      },
      (root) => {
        expect(checkShellNoCompatShims(root)).toEqual([]);
      },
    );
  });
});
