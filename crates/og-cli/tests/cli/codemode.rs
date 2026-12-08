use super::*;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `og eval` transpiles TypeScript in-process and reuses ONE persistent probe WebSocket
/// across `snapshot -> tablePatch -> advance -> restore`.
#[test]
fn codemode_reuses_persistent_probe_ws_for_table_patch_loop() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let connections = Arc::new(AtomicUsize::new(0));
    let conn_clone = Arc::clone(&connections);

    let server = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        conn_clone.fetch_add(1, Ordering::SeqCst);
        let mut ws = tungstenite::accept(stream).unwrap();
        let mut methods = Vec::new();
        while let Ok(msg) = ws.read() {
            if msg.is_close() {
                break;
            }
            let Ok(text) = msg.to_text() else { continue };
            let call: Value = serde_json::from_str(text).unwrap();
            let method = call["method"].as_str().unwrap().to_owned();
            methods.push(method.clone());
            let result = match method.as_str() {
                "snapshot" => json!("snap-1"),
                "table_patch" => {
                    json!({ "ok": true, "table": call["params"]["table"], "row": call["params"]["row"] })
                }
                "advance" => json!({ "tick": 60 }),
                "restore" => json!(true),
                _ => json!(null),
            };
            ws.send(tungstenite::Message::text(
                json!({"jsonrpc":"2.0","id":call["id"],"result":result}).to_string(),
            ))
            .unwrap();
            if method == "restore" {
                break;
            }
        }
        methods
    });

    let ts_code = r#"
        interface PatchResult { ok: boolean; row: string; }
        const snap = og.probe.snapshot({}) as string;
        const patched = og.probe.tablePatch({
            table: "base/tables/enemies",
            row: "goblin",
            values: { hp: 80 }
        }) as PatchResult;
        const adv = og.probe.advance({ steps: 60 }) as { tick: number };
        const restored = og.probe.restore({ id: snap }) as boolean;
        console.log("done", patched.row);
        export default { snap, patched, tick: adv.tick, restored };
    "#;

    let out = og()
        .args(["eval", ts_code, "--port"])
        .arg(port.to_string())
        .arg("--json")
        .output()
        .unwrap();
    let methods = server.join().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        connections.load(Ordering::SeqCst),
        1,
        "Code Mode must reuse a single WebSocket connection"
    );
    assert_eq!(
        methods,
        vec!["snapshot", "table_patch", "advance", "restore"]
    );
    let resp: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(resp["ok"], true);
    assert_eq!(resp["value"]["tick"], 60);
    assert_eq!(resp["value"]["restored"], true);
    assert_eq!(resp["logs"], json!(["done goblin"]));
}

/// Code Mode enforces wall-clock timeout, 64 MiB memory cap, and write gate.
#[test]
fn codemode_enforces_timeout_memory_limit_and_write_gate() {
    // 1. Infinite loop terminates cleanly with CODEMODE_TIMEOUT.
    let timeout = og()
        .args(["eval", "while (true) {}", "--timeout-ms", "200", "--json"])
        .output()
        .unwrap();
    assert!(!timeout.status.success(), "{}", text(&timeout));
    let val: Value = serde_json::from_slice(&timeout.stdout).unwrap();
    assert_eq!(val["ok"], false);
    assert_eq!(val["error"]["code"], "CODEMODE_TIMEOUT", "{val}");

    // 2. Exceeding 64 MiB memory cap fails cleanly without crashing `og`.
    let oom = og()
        .args([
            "eval",
            "const chunks: Uint8Array[] = []; for (let i = 0; i < 128; i++) chunks.push(new Uint8Array(1024 * 1024)); export default chunks.length;",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!oom.status.success(), "{}", text(&oom));
    let val: Value = serde_json::from_slice(&oom.stdout).unwrap();
    assert_eq!(val["ok"], false);
    assert!(
        matches!(
            val["error"]["code"].as_str(),
            Some("CODEMODE_OOM" | "CODEMODE_RUNTIME_ERROR")
        ),
        "{val}"
    );

    // 3. `og.apply(...)` is blocked unless `--allow-write` is explicitly passed.
    let denied = og()
        .args([
            "eval",
            r#"og.apply({ ops: [{ op: "write", path: "src/x.ts", content: "export const x = 1;" }] })"#,
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!denied.status.success(), "{}", text(&denied));
    let val: Value = serde_json::from_slice(&denied.stdout).unwrap();
    assert_eq!(val["ok"], false);
    assert_eq!(val["error"]["code"], "SANDBOX_WRITE_DISABLED", "{val}");
}

/// Code Mode awaits returned Promises (`export default async () => ...`) and surfaces rejections.
#[test]
fn codemode_unwraps_promises_and_surfaces_rejections() {
    let resolved = og()
        .args([
            "eval",
            "export default async () => { const x = await Promise.resolve(41); return { answer: x + 1 }; };",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(resolved.status.success(), "{}", text(&resolved));
    let val: Value = serde_json::from_slice(&resolved.stdout).unwrap();
    assert_eq!(val["ok"], true, "{val}");
    assert_eq!(val["value"]["answer"], 42, "{val}");

    let rejected = og()
        .args([
            "eval",
            "export default async () => { throw new Error('boom-async'); };",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(!rejected.status.success(), "{}", text(&rejected));
    let err: Value = serde_json::from_slice(&rejected.stdout).unwrap();
    assert_eq!(err["ok"], false, "{err}");
    assert_eq!(err["error"]["code"], "CODEMODE_RUNTIME_ERROR", "{err}");
    assert!(
        err["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("boom-async"),
        "{err}"
    );
}
